//! How long errors take to show after a keystroke (`twila lsp --bench`).
//!
//! Writes a generated project of about `lines` lines, starts the server on
//! its own thread behind real pipes, opens a file, then types: one
//! character that breaks a name, one that mends it, over and over. Each
//! time it waits for the diagnostics the edit should give and records how
//! long they took to arrive.

use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::json::{Json, obj};
use crate::text::path_to_uri;
use crate::{read_message, write_message};

pub struct Report {
    pub lines: usize,
    pub files: usize,
    /// From opening the file to its first diagnostics.
    pub open_ms: f64,
    /// From each keystroke to its diagnostics.
    pub edit_ms: Vec<f64>,
}

impl Report {
    fn sorted(&self) -> Vec<f64> {
        let mut v = self.edit_ms.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v
    }

    pub fn median(&self) -> f64 {
        let v = self.sorted();
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    }

    pub fn p95(&self) -> f64 {
        let v = self.sorted();
        let i = ((v.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
        v.get(i).copied().unwrap_or(0.0)
    }

    pub fn max(&self) -> f64 {
        self.sorted().last().copied().unwrap_or(0.0)
    }
}

/// One module of the generated project: ten types, each with a method, a
/// function that builds it and a component that shows it (32 lines each).
fn module(n: usize) -> String {
    let mut out = String::new();
    for t in 0..10 {
        let name = format!("T{n}_{t}");
        out.push_str(&format!(
            "pub type {name} {{
  pub name: String
  pub amount: Int

  pub fn total(extra: Int) -> Int {{
    let base = amount + extra
    if base > 10 {{
      return base * 2
    }}
    base
  }}
}}

pub fn make{name}(name: String) -> {name} {{
  let t = {name}(name: name, amount: name.count)
  let words = name.split(\" \")
  var sum = 0
  for w in words {{
    sum += w.count
  }}
  {name}(name: t.name.trim(), amount: sum + t.total(extra: 1))
}}

pub component View{name}(item: {name}) {{
  view {{
    Row(gap: 8, padding: 12) {{
      Text(item.name)
      Text(\"{{item.amount}}\")
    }}
  }}
}}

"
        ));
    }
    out
}

/// Write a project of about `lines` lines into `dir`: `main.twl` and the
/// modules it imports. Returns the files, `main.twl` first.
pub fn generate(dir: &Path, lines: usize) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let per = module(0).lines().count();
    let count = lines.div_ceil(per).max(1);
    let mut files = vec![dir.join("main.twl")];
    let mut main = String::new();
    for n in 0..count {
        main.push_str(&format!("use \"./m{n}\" {{ makeT{n}_0, ViewT{n}_0 }}\n"));
    }
    main.push_str(
        "\napp Big {\n  state count = 0\n\n  view {\n    Column {\n      Text(\"{count}\")\n",
    );
    for n in 0..count {
        main.push_str(&format!(
            "      ViewT{n}_0(item: makeT{n}_0(name: \"a\"))\n"
        ));
    }
    main.push_str("    }\n  }\n}\n");
    std::fs::write(&files[0], main)?;
    for n in 0..count {
        let p = dir.join(format!("m{n}.twl"));
        std::fs::write(&p, module(n))?;
        files.push(p);
    }
    Ok(files)
}

fn send(w: &mut impl Write, msg: Json) -> std::io::Result<()> {
    write_message(w, &msg.to_string())
}

fn note(method: &str, params: Json) -> Json {
    obj([
        ("jsonrpc", "2.0".into()),
        ("method", method.into()),
        ("params", params),
    ])
}

/// Run the benchmark: a project of about `lines` lines, `edits` keystrokes.
pub fn run(lines: usize, edits: usize) -> std::io::Result<Report> {
    let dir = std::env::temp_dir().join(format!("twila-lsp-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let files = generate(&dir, lines)?;
    let total: usize = files
        .iter()
        .map(|f| std::fs::read_to_string(f).map(|t| t.lines().count()))
        .sum::<std::io::Result<usize>>()?;

    let (server_in, mut to_server) = std::io::pipe()?;
    let (from_server, server_out) = std::io::pipe()?;
    let thread = std::thread::spawn(move || crate::serve(server_in, server_out));
    let mut from = BufReader::new(from_server);

    // Edit a module in the middle of the project.
    let file = files[files.len() / 2 + 1].clone();
    let uri = path_to_uri(&file);
    let text = std::fs::read_to_string(&file)?;
    let at = text.find("amount + extra").expect("generated") + "amount + extra".len();
    let line = text[..at].matches('\n').count() as u32;
    let col = (at - text[..at].rfind('\n').map_or(0, |i| i + 1)) as u32;

    // Wait for this file's diagnostics, `broken` saying whether to expect
    // an error. Returns when they came.
    let wait =
        |from: &mut BufReader<std::io::PipeReader>, broken: bool| -> std::io::Result<Instant> {
            loop {
                let body = read_message(from).ok_or(std::io::ErrorKind::UnexpectedEof)?;
                let now = Instant::now();
                let Some(msg) = crate::json::parse(&body) else {
                    continue;
                };
                if msg.get("method").str() == Some("textDocument/publishDiagnostics")
                    && msg.at(&["params", "uri"]).str() == Some(uri.as_str())
                    && msg.at(&["params", "diagnostics"]).arr().is_empty() != broken
                {
                    return Ok(now);
                }
            }
        };

    send(
        &mut to_server,
        obj([
            ("jsonrpc", "2.0".into()),
            ("id", 1u32.into()),
            ("method", "initialize".into()),
            ("params", obj([("capabilities", obj([]))])),
        ]),
    )?;
    send(&mut to_server, note("initialized", obj([])))?;
    let start = Instant::now();
    send(
        &mut to_server,
        note(
            "textDocument/didOpen",
            obj([(
                "textDocument",
                obj([
                    ("uri", uri.as_str().into()),
                    ("languageId", "twila".into()),
                    ("version", 1u32.into()),
                    ("text", text.as_str().into()),
                ]),
            )]),
        ),
    )?;
    let open_ms = wait(&mut from, false)?.duration_since(start).as_secs_f64() * 1000.0;

    let mut edit_ms = Vec::new();
    for i in 0..edits {
        let broken = i % 2 == 0;
        let (range_end, insert) = if broken { (col, "x") } else { (col + 1, "") };
        let change = obj([
            (
                "range",
                obj([
                    (
                        "start",
                        obj([("line", line.into()), ("character", col.into())]),
                    ),
                    (
                        "end",
                        obj([("line", line.into()), ("character", range_end.into())]),
                    ),
                ]),
            ),
            ("text", insert.into()),
        ]);
        let start = Instant::now();
        send(
            &mut to_server,
            note(
                "textDocument/didChange",
                obj([
                    (
                        "textDocument",
                        obj([
                            ("uri", uri.as_str().into()),
                            ("version", (i as u32 + 2).into()),
                        ]),
                    ),
                    ("contentChanges", Json::Arr(vec![change])),
                ]),
            ),
        )?;
        let done = wait(&mut from, broken)?;
        edit_ms.push(done.duration_since(start).as_secs_f64() * 1000.0);
    }

    send(
        &mut to_server,
        obj([
            ("jsonrpc", "2.0".into()),
            ("id", 2u32.into()),
            ("method", "shutdown".into()),
        ]),
    )?;
    send(&mut to_server, note("exit", Json::Null))?;
    drop(to_server);
    let _ = thread.join();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(Report {
        lines: total,
        files: files.len(),
        open_ms,
        edit_ms,
    })
}
