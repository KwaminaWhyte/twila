//! The server driven as an editor drives it: JSON-RPC messages in, the
//! responses and notifications it sends back checked.

use std::path::{Path, PathBuf};

use crate::Server;
use crate::json::{self, Json, obj};
use crate::text::{self, path_to_uri};

/// A project on disk and a server for it.
struct Session {
    dir: PathBuf,
    server: Server,
    next_id: u32,
    /// Notifications the server sent, newest last.
    notes: Vec<Json>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const MODELS: &str = "\
// A thing to do.
pub type Todo {
  // What it says.
  pub title: String
  pub done: Bool = false
}

pub enum Filter {
  all
  open
  finished
}
";

const MAIN: &str = "\
use \"./models\" { Todo, Filter }

app Todos {
  state todos: List<Todo> = []
  state filter: Filter = .all

  view {
    Column {
      Text(\"{todos.count} to do\")
    }
  }

  fn add(title: String) {
    let todo = Todo(title: title)
    todos.append(todo)
  }
}
";

impl Session {
    fn new(name: &str, files: &[(&str, &str)]) -> Session {
        let dir = std::env::temp_dir().join(format!("twila-lsp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("twila.toml"), "[app]\nname = \"Todos\"\n").unwrap();
        for (f, t) in files {
            std::fs::write(dir.join(f), t).unwrap();
        }
        let mut s = Session {
            dir,
            server: Server::new(),
            next_id: 1,
            notes: Vec::new(),
        };
        let caps = s.request("initialize", obj([("capabilities", obj([]))]));
        assert_eq!(
            caps.at(&["capabilities", "textDocumentSync", "change"])
                .u32(),
            Some(2),
            "incremental sync"
        );
        s.notify("initialized", obj([]));
        s
    }

    fn path(&self, f: &str) -> PathBuf {
        // As the server sees it: through a URI and back.
        text::uri_to_path(&path_to_uri(&self.dir.join(f))).unwrap()
    }

    fn uri(&self, f: &str) -> String {
        path_to_uri(&self.dir.join(f))
    }

    fn send(&mut self, msg: Json) -> Vec<Json> {
        // Through text, as it comes over the wire.
        let msg = json::parse(&msg.to_string()).unwrap();
        let mut out = self.server.handle(&msg);
        out.extend(self.server.idle());
        let (notes, rest): (Vec<Json>, Vec<Json>) =
            out.into_iter().partition(|m| m.get("id").is_null());
        self.notes.extend(notes);
        rest
    }

    fn request(&mut self, method: &str, params: Json) -> Json {
        let id = self.next_id;
        self.next_id += 1;
        let out = self.send(obj([
            ("jsonrpc", "2.0".into()),
            ("id", id.into()),
            ("method", method.into()),
            ("params", params),
        ]));
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(out[0].get("error").is_null(), "{}", out[0]);
        out[0].get("result").clone()
    }

    fn notify(&mut self, method: &str, params: Json) {
        let out = self.send(obj([
            ("jsonrpc", "2.0".into()),
            ("method", method.into()),
            ("params", params),
        ]));
        assert!(out.is_empty(), "{out:?}");
    }

    fn open(&mut self, f: &str) {
        let text = std::fs::read_to_string(self.dir.join(f)).unwrap();
        let uri = self.uri(f);
        self.notify(
            "textDocument/didOpen",
            obj([(
                "textDocument",
                obj([
                    ("uri", uri.into()),
                    ("languageId", "twila".into()),
                    ("version", 1u32.into()),
                    ("text", text.into()),
                ]),
            )]),
        );
    }

    /// Replace the first `from` in `f` with `to`, as one incremental change.
    fn edit(&mut self, f: &str, text: &str, from: &str, to: &str) -> String {
        let at = text.find(from).unwrap_or_else(|| panic!("no `{from}`"));
        let range = text::range_json(
            text,
            twila_diagnostics::Span::new(at as u32, (at + from.len()) as u32),
        );
        let uri = self.uri(f);
        self.notify(
            "textDocument/didChange",
            obj([
                (
                    "textDocument",
                    obj([("uri", uri.into()), ("version", 2u32.into())]),
                ),
                (
                    "contentChanges",
                    Json::Arr(vec![obj([("range", range), ("text", to.into())])]),
                ),
            ]),
        );
        text.replacen(from, to, 1)
    }

    /// The diagnostics last published for `f`.
    fn diagnostics(&self, f: &str) -> Vec<Json> {
        let uri = self.uri(f);
        self.notes
            .iter()
            .rev()
            .find(|n| {
                n.get("method").str() == Some("textDocument/publishDiagnostics")
                    && n.at(&["params", "uri"]).str() == Some(uri.as_str())
            })
            .map(|n| n.at(&["params", "diagnostics"]).arr().to_vec())
            .unwrap_or_default()
    }

    /// A position request at the first `find` in `text`, `ahead` bytes in.
    fn at(&mut self, method: &str, f: &str, text: &str, find: &str, ahead: usize) -> Json {
        let offset = text.find(find).unwrap_or_else(|| panic!("no `{find}`")) + ahead;
        let pos = text::pos_json(text, offset);
        let uri = self.uri(f);
        self.request(
            method,
            obj([
                ("textDocument", obj([("uri", uri.into())])),
                ("position", pos),
            ]),
        )
    }
}

fn labels(completion: &Json) -> Vec<String> {
    completion
        .get("items")
        .arr()
        .iter()
        .filter_map(|i| i.get("label").str().map(str::to_string))
        .collect()
}

/// Apply a `WorkspaceEdit`'s edits for one URI to `text`.
fn apply(text: &str, edits: &[Json]) -> String {
    let mut edits: Vec<(usize, usize, String)> = edits
        .iter()
        .map(|e| {
            let (a, b) = text::range_offsets(text, e.get("range"));
            (a, b, e.get("newText").str().unwrap().to_string())
        })
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = text.to_string();
    for (a, b, t) in edits {
        out.replace_range(a..b, &t);
    }
    out
}

#[test]
fn a_broken_edit_shows_its_error_and_the_quick_fix_mends_it() {
    let mut s = Session::new("fix", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    assert!(
        s.diagnostics("main.twl").is_empty(),
        "{:?}",
        s.diagnostics("main.twl")
    );
    assert!(s.diagnostics("models.twl").is_empty());

    // A typo: `title` written `titel`.
    let text = s.edit("main.twl", MAIN, "Todo(title: title)", "Todo(title: titel)");
    let ds = s.diagnostics("main.twl");
    assert_eq!(ds.len(), 1, "{ds:?}");
    let d = &ds[0];
    assert_eq!(d.get("source").str(), Some("twila"));
    assert_eq!(d.get("severity").u32(), Some(1));
    let code = d.get("code").str().unwrap().to_string();
    assert!(code.starts_with('E'), "{code}");
    let at = text.find("titel").unwrap();
    assert_eq!(
        *d.get("range"),
        text::range_json(
            &text,
            twila_diagnostics::Span::new(at as u32, at as u32 + 5)
        )
    );

    // The fix-it, as a quick fix.
    let uri = s.uri("main.twl");
    let actions = s.request(
        "textDocument/codeAction",
        obj([
            ("textDocument", obj([("uri", uri.as_str().into())])),
            ("range", d.get("range").clone()),
            ("context", obj([("diagnostics", Json::Arr(ds.clone()))])),
        ]),
    );
    let action = actions
        .arr()
        .iter()
        .find(|a| a.get("title").str().is_some_and(|t| t.contains("`title`")))
        .unwrap_or_else(|| panic!("{actions}"));
    assert_eq!(action.get("kind").str(), Some("quickfix"));
    assert_eq!(
        action.at(&["diagnostics"]).arr()[0].get("code").str(),
        Some(code.as_str())
    );
    let edits = action.at(&["edit", "changes"]).get(&uri).arr();
    let fixed = apply(&text, edits);
    assert_eq!(fixed, MAIN, "{}", action.get("title"));

    // Applying it is one more edit, and the error goes.
    s.edit("main.twl", &text, "titel", "title");
    assert!(s.diagnostics("main.twl").is_empty());
}

#[test]
fn diagnostics_are_those_of_twila_check() {
    let broken = MAIN
        .replace("Text(\"{todos.count} to do\")", "Text(todos.count)")
        .replace(
            "state filter: Filter = .all",
            "state filter: Filter = .everything",
        );
    let mut s = Session::new("same", &[("models.twl", MODELS), ("main.twl", &broken)]);
    s.open("main.twl");
    let path = s.path("main.twl");
    let checked = twila_types::check_files(std::slice::from_ref(&path));
    let (id, f) = checked.user_files().find(|(_, f)| f.path == path).unwrap();
    let want: Vec<(String, Json, String)> = checked
        .diagnostics(id)
        .iter()
        .map(|d| {
            (
                d.code.to_string(),
                text::range_json(&f.text, d.span),
                d.message.clone(),
            )
        })
        .collect();
    assert_eq!(want.len(), 2, "{want:?}");
    let got: Vec<(String, Json, String)> = s
        .diagnostics("main.twl")
        .iter()
        .map(|d| {
            (
                d.get("code").str().unwrap().to_string(),
                d.get("range").clone(),
                d.get("message")
                    .str()
                    .unwrap()
                    .lines()
                    .next()
                    .unwrap()
                    .to_string(),
            )
        })
        .collect();
    assert_eq!(got, want);
}

#[test]
fn completion_after_a_dot() {
    let mut s = Session::new("dot", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    // Members of a value whose type is known: `todo.` is a Todo.
    let text = s.edit(
        "main.twl",
        MAIN,
        "todos.append(todo)",
        "todos.append(todo)\n    todo.",
    );
    let items = s.at("textDocument/completion", "main.twl", &text, "todo.\n", 5);
    let got = labels(&items);
    assert!(got.contains(&"title".to_string()), "{got:?}");
    assert!(got.contains(&"done".to_string()), "{got:?}");
    assert!(!got.contains(&"let".to_string()), "{got:?}");

    // Methods of a built-in type: `todos` is a List.
    let items = s.at(
        "textDocument/completion",
        "main.twl",
        &text,
        "todos.append",
        6,
    );
    let got = labels(&items);
    assert!(got.contains(&"append".to_string()), "{got:?}");
    assert!(got.contains(&"count".to_string()), "{got:?}");

    // Enum cases after a leading `.`, where the type is known.
    let text = s.edit("main.twl", &text, "Filter = .all", "Filter = .");
    let items = s.at(
        "textDocument/completion",
        "main.twl",
        &text,
        "Filter = .",
        10,
    );
    let got = labels(&items);
    assert_eq!(got, ["all", "open", "finished"]);
}

#[test]
fn completion_of_names_and_view_arguments() {
    let mut s = Session::new("names", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    // Names in scope: a parameter, a local, state, the file's imports, views.
    let text = s.edit(
        "main.twl",
        MAIN,
        "todos.append(todo)",
        "todos.append(todo)\n    ti",
    );
    let items = s.at("textDocument/completion", "main.twl", &text, "    ti\n", 6);
    let got = labels(&items);
    for want in [
        "title", "todo", "todos", "filter", "Todo", "Text", "Column", "if",
    ] {
        assert!(got.contains(&want.to_string()), "{want} in {got:?}");
    }

    // A view's named arguments, its own and those every view takes.
    let text = s.edit("main.twl", MAIN, "to do\")", "to do\", )");
    let items = s.at(
        "textDocument/completion",
        "main.twl",
        &text,
        "to do\", )",
        8,
    );
    let got = labels(&items);
    for want in ["strike:", "lines:", "padding:", "gap:"] {
        assert!(got.contains(&want.to_string()), "{want} in {got:?}");
    }
    let strike = items
        .get("items")
        .arr()
        .iter()
        .find(|i| i.get("label").str() == Some("strike:"))
        .unwrap();
    assert_eq!(strike.get("insertText").str(), Some("strike: "));
}

#[test]
fn hover_shows_the_type_and_the_comment() {
    let mut s = Session::new("hover", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    let h = s.at(
        "textDocument/hover",
        "main.twl",
        MAIN,
        "todos.append(todo)",
        14,
    );
    let v = h.at(&["contents", "value"]).str().unwrap();
    assert!(v.contains("let todo = Todo(title: title)"), "{v}");
    assert!(v.contains("`Todo`"), "{v}");

    // Where it's declared too, not only where it's used.
    let h = s.at("textDocument/hover", "main.twl", MAIN, "todo = Todo", 1);
    let v = h.at(&["contents", "value"]).str().unwrap();
    assert!(v.contains("`Todo`"), "{v}");

    let h = s.at(
        "textDocument/hover",
        "main.twl",
        MAIN,
        "Todo(title: title)",
        1,
    );
    let v = h.at(&["contents", "value"]).str().unwrap();
    assert!(v.contains("pub type Todo"), "{v}");
    assert!(v.contains("A thing to do."), "{v}");

    // A built-in view, with its comment from std/core.twl.
    let h = s.at("textDocument/hover", "main.twl", MAIN, "Text(", 1);
    let v = h.at(&["contents", "value"]).str().unwrap();
    assert!(v.contains("fn Text(value: String"), "{v}");
}

#[test]
fn definition_goes_across_files() {
    let mut s = Session::new("def", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    let loc = s.at(
        "textDocument/definition",
        "main.twl",
        MAIN,
        "Todo(title:",
        0,
    );
    assert_eq!(loc.get("uri").str(), Some(s.uri("models.twl").as_str()));
    let at = MODELS.find("Todo {").unwrap();
    assert_eq!(
        *loc.get("range"),
        text::range_json(
            MODELS,
            twila_diagnostics::Span::new(at as u32, at as u32 + 4)
        )
    );
    // A named argument goes to the field it sets.
    let loc = s.at(
        "textDocument/definition",
        "main.twl",
        MAIN,
        "title: title)",
        0,
    );
    let at = MODELS.find("title: String").unwrap();
    assert_eq!(
        *loc.get("range"),
        text::range_json(
            MODELS,
            twila_diagnostics::Span::new(at as u32, at as u32 + 5)
        )
    );
    // The quoted path of an import opens the file.
    let loc = s.at("textDocument/definition", "main.twl", MAIN, "./models", 2);
    assert_eq!(loc.get("uri").str(), Some(s.uri("models.twl").as_str()));
}

#[test]
fn rename_changes_every_file() {
    let mut s = Session::new("rename", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    let ready = s.at(
        "textDocument/prepareRename",
        "main.twl",
        MAIN,
        "Todo(title:",
        0,
    );
    assert!(!ready.is_null());
    // `Text` is built in: it can't be renamed.
    assert!(
        s.at("textDocument/prepareRename", "main.twl", MAIN, "Text(", 0)
            .is_null()
    );

    let offset = MAIN.find("Todo(title:").unwrap();
    let uri = s.uri("main.twl");
    let edit = s.request(
        "textDocument/rename",
        obj([
            ("textDocument", obj([("uri", uri.as_str().into())])),
            ("position", text::pos_json(MAIN, offset)),
            ("newName", "Task".into()),
        ]),
    );
    let changes = edit.get("changes");
    let main = apply(MAIN, changes.get(&uri).arr());
    let models = apply(MODELS, changes.get(&s.uri("models.twl")).arr());
    let want = MAIN
        .replace("{ Todo,", "{ Task,")
        .replace("<Todo>", "<Task>")
        .replace("Todo(", "Task(");
    assert_eq!(main, want);
    assert_eq!(models, MODELS.replace("type Todo", "type Task"));

    // The renamed project still checks.
    std::fs::write(s.dir.join("main.twl"), &main).unwrap();
    std::fs::write(s.dir.join("models.twl"), &models).unwrap();
    let checked = twila_types::check_files(&[s.path("main.twl")]);
    for (id, f) in checked.user_files() {
        assert!(checked.diagnostics(id).is_empty(), "{}", f.path.display());
    }

    // A field renamed renames the named arguments that set it.
    let edit = s.request(
        "textDocument/rename",
        obj([
            ("textDocument", obj([("uri", uri.as_str().into())])),
            (
                "position",
                text::pos_json(MAIN, MAIN.find("title: title").unwrap()),
            ),
            ("newName", "name".into()),
        ]),
    );
    let main = apply(MAIN, edit.at(&["changes"]).get(&uri).arr());
    assert!(main.contains("Todo(name: title)"), "{main}");
    let models = apply(
        MODELS,
        edit.at(&["changes"]).get(&s.uri("models.twl")).arr(),
    );
    assert!(models.contains("pub name: String"), "{models}");

    // Not to a keyword.
    let none = s.request(
        "textDocument/rename",
        obj([
            ("textDocument", obj([("uri", uri.as_str().into())])),
            ("position", text::pos_json(MAIN, offset)),
            ("newName", "match".into()),
        ]),
    );
    assert!(none.is_null());
}

#[test]
fn formatting_is_twila_fmt() {
    let messy = "app A {\n    state n = 0\n  view {\n Text(\"{n}\")\n  }\n}\n";
    let mut s = Session::new("fmt", &[("main.twl", messy)]);
    s.open("main.twl");
    let uri = s.uri("main.twl");
    let edits = s.request(
        "textDocument/formatting",
        obj([
            ("textDocument", obj([("uri", uri.into())])),
            (
                "options",
                obj([("tabSize", 4u32.into()), ("insertSpaces", true.into())]),
            ),
        ]),
    );
    let out = apply(messy, edits.arr());
    assert_eq!(Some(out), twila_syntax::fmt::format(messy));
}

#[test]
fn outline_and_references() {
    let mut s = Session::new("refs", &[("models.twl", MODELS), ("main.twl", MAIN)]);
    s.open("main.twl");
    let uri = s.uri("models.twl");
    s.open("models.twl");
    let syms = s.request(
        "textDocument/documentSymbol",
        obj([("textDocument", obj([("uri", uri.into())]))]),
    );
    let names: Vec<&str> = syms
        .arr()
        .iter()
        .filter_map(|s| s.get("name").str())
        .collect();
    assert_eq!(names, ["Todo", "Filter"]);

    let refs = s.at(
        "textDocument/references",
        "main.twl",
        MAIN,
        "Todo(title:",
        0,
    );
    // The import, `List<Todo>`, the call, and the declaration.
    assert_eq!(refs.arr().len(), 4, "{refs}");
}

#[test]
fn unknown_requests_get_an_error_and_exit_stops() {
    let mut s = Session::new("misc", &[("main.twl", MAIN)]);
    let out = s.send(obj([
        ("jsonrpc", "2.0".into()),
        ("id", 99u32.into()),
        ("method", "textDocument/unheardOf".into()),
    ]));
    assert_eq!(out[0].at(&["error", "code"]).num(), Some(-32601.0));
    assert!(s.request("shutdown", Json::Null).is_null());
    s.notify("exit", Json::Null);
    assert!(s.server.exit);
}

#[test]
fn serve_speaks_over_streams() {
    let dir = std::env::temp_dir().join(format!("twila-lsp-io-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("main.twl"),
        "app A {\n  view {\n    Text(nope)\n  }\n}\n",
    )
    .unwrap();
    let uri = path_to_uri(&dir.join("main.twl"));
    let mut input = Vec::new();
    let text = std::fs::read_to_string(dir.join("main.twl")).unwrap();
    for m in [
        obj([
            ("jsonrpc", "2.0".into()),
            ("id", 1u32.into()),
            ("method", "initialize".into()),
            ("params", obj([])),
        ]),
        obj([
            ("jsonrpc", "2.0".into()),
            ("method", "textDocument/didOpen".into()),
            (
                "params",
                obj([(
                    "textDocument",
                    obj([("uri", uri.as_str().into()), ("text", text.into())]),
                )]),
            ),
        ]),
        obj([
            ("jsonrpc", "2.0".into()),
            ("id", 2u32.into()),
            ("method", "shutdown".into()),
        ]),
        obj([("jsonrpc", "2.0".into()), ("method", "exit".into())]),
    ] {
        crate::write_message(&mut input, &m.to_string()).unwrap();
    }
    let mut output = Vec::new();
    crate::serve(std::io::Cursor::new(input), &mut output).unwrap();
    let mut r = std::io::BufReader::new(&output[..]);
    let mut got = Vec::new();
    while let Some(body) = crate::read_message(&mut r) {
        got.push(json::parse(&body).unwrap());
    }
    assert_eq!(got[0].get("id").u32(), Some(1));
    let published = got
        .iter()
        .find(|m| m.get("method").str() == Some("textDocument/publishDiagnostics"))
        .expect("diagnostics");
    assert_eq!(published.at(&["params", "diagnostics"]).arr().len(), 1);
    assert!(got.iter().any(|m| m.get("id").u32() == Some(2)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn errors_show_within_budget_on_a_10k_line_project() {
    let r = crate::bench::run(10_000, 10).unwrap();
    assert!(r.lines >= 10_000, "{}", r.lines);
    // docs/04 §7: under 100 ms after a keystroke. Debug builds check far
    // slower than release ones, which `twila lsp --bench` measures.
    let budget = if cfg!(debug_assertions) {
        1500.0
    } else {
        100.0
    };
    assert!(r.max() < budget, "{:?}", r.edit_ms);
}

#[test]
fn generated_project_checks() {
    let dir = std::env::temp_dir().join(format!("twila-lsp-gen-{}", std::process::id()));
    let files = crate::bench::generate(&dir, 1000).unwrap();
    let checked = twila_types::check_files(&files[..1]);
    for (id, f) in checked.user_files() {
        assert!(checked.diagnostics(id).is_empty(), "{}", f.path.display());
    }
    assert_eq!(checked.user_files().count(), files.len());
    let _ = std::fs::remove_dir_all(Path::new(&dir));
}
