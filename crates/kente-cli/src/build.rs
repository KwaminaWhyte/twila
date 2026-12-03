//! From `.kn` files to a dev build (bytecode), shared by `run`, `drive`,
//! `dev` and `test`.

use std::path::{Path, PathBuf};

use kente_diagnostics::{Style, render};
use kente_runtime::Mock;
use kente_vm::Value;
use kente_vm::bytecode::Module;

pub struct Build {
    pub module: Module,
    /// Every file the program is made of, to watch for changes.
    pub files: Vec<PathBuf>,
}

/// Check and compile; on errors, give them rendered as `kente check` would.
pub fn build(path: &Path, color: bool) -> Result<Build, String> {
    let checked = kente_types::check_files(&[path.to_path_buf()]);
    let mut errors = String::new();
    let mut files = Vec::new();
    for (id, file) in checked.user_files() {
        files.push(file.path.clone());
        for d in checked.diagnostics(id) {
            errors.push_str(&render(
                d,
                &file.path.to_string_lossy(),
                &file.text,
                Style { color },
            ));
            errors.push('\n');
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let module = kente_vm::bytecode::compile(kente_mir::lower(&checked));
    Ok(Build { module, files })
}

/// Canned HTTP responses for headless runs, from a JSON file:
/// `[{"method": "POST", "url": "https://api.example.com/pay",
///    "status": 200, "body": {"id": "r-1"}, "delay": 1}]`
pub fn mocks(path: &Path) -> Result<Vec<Mock>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("can't read `{}`: {e}", path.display()))?;
    let bad = || {
        format!(
            "`{}` isn't a list of mocks (see `kente help`)",
            path.display()
        )
    };
    let Some(Value::List(items)) = kente_vm::json::parse(&text) else {
        return Err(bad());
    };
    let mut out = Vec::new();
    for item in items.iter() {
        let Value::Map(kv) = item else {
            return Err(bad());
        };
        let get = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
        out.push(Mock {
            method: get("method")
                .and_then(Value::as_str)
                .unwrap_or("GET")
                .to_uppercase(),
            url: get("url")
                .and_then(Value::as_str)
                .ok_or_else(bad)?
                .to_string(),
            status: get("status").and_then(Value::as_int).unwrap_or(200),
            body: match get("body") {
                Some(Value::Str(s)) => s.to_string(),
                Some(v) => json(v),
                None => String::new(),
            },
            delay: get("delay").and_then(Value::as_f64).unwrap_or(0.5),
        });
    }
    Ok(out)
}

/// Write parsed JSON back out.
fn json(v: &Value) -> String {
    match v {
        Value::None => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(x) => x.to_string(),
        Value::Str(s) => quote(s),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Map(kv) => {
            let parts: Vec<String> = kv
                .iter()
                .map(|(k, v)| format!("{}:{}", quote(&k.to_string()), json(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        v => quote(&v.to_string()),
    }
}

pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
