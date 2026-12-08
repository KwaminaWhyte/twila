//! From `.kn` files to a dev build (bytecode), shared by `run`, `drive`,
//! `dev` and `test`.

use std::path::{Path, PathBuf};

use kente_diagnostics::{Style, render};
use kente_runtime::Mock;
use kente_vm::bytecode::Module;

pub struct Build {
    pub module: Module,
    /// Every file the program is made of, to watch for changes: its `.kn`
    /// files, entry first, then its translations.
    pub files: Vec<PathBuf>,
}

/// Check and compile; on errors, give them rendered as `kente check` would.
pub fn build(path: &Path, color: bool) -> Result<Build, String> {
    build_all(&[path.to_path_buf()], color)
}

/// [`build`] for a program with several entry files.
pub fn build_all(roots: &[PathBuf], color: bool) -> Result<Build, String> {
    let checked = kente_types::check_files(roots);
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
    // Translations are part of the program: watched, and sent to phones.
    files.extend(checked.translations.iter().map(|t| t.path.clone()));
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

/// The `assets` folder beside the app's file, if it has one.
pub fn assets_dir(app: &Path) -> Option<std::path::PathBuf> {
    let dir = app.parent().unwrap_or(Path::new(".")).join("assets");
    dir.is_dir().then_some(dir)
}

/// The program has a `game` (so release builds carry the canvas).
pub fn has_game(m: &kente_vm::bytecode::Module) -> bool {
    m.program
        .uis
        .iter()
        .any(|u| u.kind == kente_vm::mir::UiKind::Game)
}

/// Whether the program calls the built-in `module.name` anywhere
/// (`Store.askForReview`): a release build leaves out what it doesn't use.
pub fn calls(m: &kente_vm::bytecode::Module, module: &str, name: &str) -> bool {
    use kente_vm::bytecode::Op;
    m.code.iter().flat_map(|c| &c.ops).any(|op| match op {
        Op::CallBuiltin(a, b, _) | Op::BuiltinFn(a, b) => {
            m.name(*a) == module && m.name(*b) == name
        }
        _ => false,
    })
}

/// Whether the program draws the built-in view `kind` anywhere (`Lottie`):
/// a release build leaves out the library it needs when it doesn't.
pub fn makes_view(m: &kente_vm::bytecode::Module, kind: &str) -> bool {
    use kente_vm::bytecode::Op;
    m.code
        .iter()
        .flat_map(|c| &c.ops)
        .any(|op| matches!(op, Op::MakeView(n, ..) if m.name(*n) == kind))
}

/// Copy the files of `from` (not hidden ones) into `to`, folders too.
pub fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("can't create `{}`: {e}", to.display()))?;
    let entries =
        std::fs::read_dir(from).map_err(|e| format!("can't read `{}`: {e}", from.display()))?;
    for e in entries.flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let (src, dst) = (e.path(), to.join(&name));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)
                .map_err(|e| format!("can't copy `{}`: {e}", src.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_the_built_ins_a_program_calls() {
        let src = "app A {\n  view {\n    Button(\"Rate\") { Store.askForReview() }\n  }\n}\n";
        let c = kente_types::check_single(src);
        let m = kente_vm::bytecode::compile(kente_mir::lower(&c));
        assert!(super::calls(&m, "store", "askForReview"));
        assert!(!super::calls(&m, "phone", "call"));
        assert!(!super::makes_view(&m, "Lottie"));
        let src = "app A {\n  view {\n    Lottie(\"done.json\")\n  }\n}\n";
        let c = kente_types::check_single(src);
        let m = kente_vm::bytecode::compile(kente_mir::lower(&c));
        assert!(super::makes_view(&m, "Lottie"));
    }
}
