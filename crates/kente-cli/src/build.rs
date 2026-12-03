//! From `.kn` files to a dev build (bytecode), shared by `run`, `drive`,
//! `dev` and `test`.

use std::path::{Path, PathBuf};

use kente_diagnostics::{Style, render};
use kente_runtime::Mock;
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

/// Canned HTTP responses for headless runs, from a JSON file (see
/// [`Mock::parse_list`]).
pub fn mocks(path: &Path) -> Result<Vec<Mock>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("can't read `{}`: {e}", path.display()))?;
    Mock::parse_list(&text).map_err(|e| format!("`{}` {e}", path.display()))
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
