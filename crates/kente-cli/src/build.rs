//! From `.kn` files to a dev build (bytecode), shared by `run`, `drive`,
//! `dev` and `test`.

use std::path::{Path, PathBuf};

use kente_diagnostics::{Style, render};
use kente_runtime::Mock;
use kente_vm::bytecode::Module;

pub struct Build {
    pub module: Module,
    /// Every file the program is made of, to watch for changes: its `.kn`
    /// files, entry first, then its translations and kente.toml.
    pub files: Vec<PathBuf>,
    /// `env.<name>` for the environment built for (a phone's dev bundle
    /// carries them: [`kente_types::env::BUNDLE_PATH`]).
    pub env: Vec<kente_types::env::EnvValue>,
}

/// Check and compile for `dev`; on errors, give them rendered as `kente
/// check` would.
pub fn build(path: &Path, color: bool) -> Result<Build, String> {
    build_all(&[path.to_path_buf()], color)
}

/// [`build`] for a program with several entry files.
pub fn build_all(roots: &[PathBuf], color: bool) -> Result<Build, String> {
    build_env(roots, color, "dev", false)
}

/// Check and compile for environment `env` (ADR-028). A `release` build
/// refuses to go without a secret; a dev build runs with "" and says so.
pub fn build_env(
    roots: &[PathBuf],
    color: bool,
    env: &str,
    release: bool,
) -> Result<Build, String> {
    // Packages kente.lock pins that this computer hasn't fetched (ADR-035).
    if let Some(entry) = roots.first() {
        crate::pkg::ensure(entry).map_err(|e| format!("{e}\n"))?;
    }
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
    let dir = roots
        .first()
        .and_then(|e| e.parent())
        .unwrap_or(Path::new(""))
        .to_path_buf();
    let toml = dir.join("kente.toml");
    if toml.exists() {
        files.push(toml.clone());
    }
    if dir.join(kente_types::packages::LOCK).exists() {
        files.push(dir.join(kente_types::packages::LOCK));
    }
    let spec = &checked.env;
    if !spec.errors.is_empty() {
        return Err(format!(
            "error: kente.toml's environments aren't right\n{}\n",
            spec.errors
                .iter()
                .map(|e| format!("  {}: {e}", toml.display()))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    if !checked.auth.errors.is_empty() {
        return Err(format!(
            "error: kente.toml's sign-in providers aren't right\n{}\n",
            checked
                .auth
                .errors
                .iter()
                .map(|e| format!("  {}: {e}", toml.display()))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    if !checked.pay.errors.is_empty() {
        return Err(format!(
            "error: kente.toml's `[pay]` isn't right\n{}\n",
            checked
                .pay
                .errors
                .iter()
                .map(|e| format!("  {}: {e}", toml.display()))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    let (env, missing) = kente_types::env::resolve(spec, env, &|var| secret(&dir, env, var))
        .map_err(|e| format!("error: {e}\n"))?;
    if !missing.is_empty() {
        let list = missing.join(", ");
        if release {
            return Err(format!(
                "error: a release build needs every secret, and {list} has no value: set the variable, or add a line `NAME=value` to `.env` beside kente.toml (keep that file out of git)\n"
            ));
        }
        eprintln!("warning: no value for the secret {list}: `env` gives \"\" for it");
    }
    let mut program = kente_mir::lower(&checked);
    program.set_env(&env);
    let module = kente_vm::bytecode::compile(program);
    Ok(Build { module, files, env })
}

/// A secret's value: the environment variable `var`, else its line in
/// `.env.<env>` or `.env` beside kente.toml (`NAME=value`, `#` comments).
pub fn secret(dir: &Path, env: &str, var: &str) -> Option<String> {
    if let Ok(v) = std::env::var(var) {
        return Some(v);
    }
    for file in [format!(".env.{env}"), ".env".to_string()] {
        let Ok(text) = std::fs::read_to_string(dir.join(file)) else {
            continue;
        };
        if let Some(v) = dotenv(&text, var) {
            return Some(v);
        }
    }
    None
}

/// `var`'s value in a `.env` file's text.
fn dotenv(text: &str, var: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let l = l.trim();
        let l = l.strip_prefix("export ").unwrap_or(l);
        let (k, v) = l.split_once('=')?;
        if l.starts_with('#') || k.trim() != var {
            return None;
        }
        let v = v.trim();
        let unquoted = v
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| v.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(v);
        Some(unquoted.to_string())
    })
}

/// Canned HTTP responses for headless runs, from a JSON file (see
/// [`Mock::parse_list`]).
pub fn mocks(path: &Path) -> Result<Vec<Mock>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("can't read `{}`: {e}", path.display()))?;
    Mock::parse_list(&text).map_err(|e| format!("`{}` {e}", path.display()))
}

/// The mock files an app answers its requests from, when no `--mocks`
/// names one: `<app>.mocks.json` beside it, then every `.json` file in a
/// `mocks/` folder beside it, by name, so a big app splits them by area.
pub fn mock_files(app: &Path) -> Vec<std::path::PathBuf> {
    let beside = app.with_extension("mocks.json");
    let mut files: Vec<_> = beside.exists().then_some(beside).into_iter().collect();
    let dir = app.parent().unwrap_or(Path::new(".")).join("mocks");
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut more: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        more.sort();
        files.extend(more);
    }
    files
}

/// The requests these files answer, in order, and their JSON as one list
/// for device hosts.
pub fn mocks_from(files: &[std::path::PathBuf]) -> Result<(Vec<Mock>, String), String> {
    let mut all = Vec::new();
    let mut parts = Vec::new();
    for f in files {
        all.extend(mocks(f)?);
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let inner = text
            .trim()
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'));
        if let Some(inner) = inner.map(str::trim).filter(|t| !t.is_empty()) {
            parts.push(inner.to_string());
        }
    }
    Ok((all, format!("[{}]", parts.join(",\n"))))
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

/// Whether the program sells anything in the app (ADR-036): a release
/// build leaves the store's billing library out when it doesn't.
pub fn sells(m: &kente_vm::bytecode::Module) -> bool {
    ["products", "buy", "entitlements", "restore"]
        .iter()
        .any(|f| calls(m, "store", f))
}

/// Whether the program takes Apple Pay or Google Pay (ADR-043): a release
/// build adds the wallet's library and entitlement only then.
pub fn pays(m: &kente_vm::bytecode::Module) -> bool {
    calls(m, "pay", "request") || calls(m, "pay", "available")
}

/// What a release build for `platform` ("ios", "android") of a program
/// that calls `Pay` needs from kente.toml's `[pay]`, or what's missing.
pub fn pay_ready(m: &kente_vm::bytecode::Module, platform: &str) -> Result<(), String> {
    if !pays(m) {
        return Ok(());
    }
    let Some(c) = &m.program.pay else {
        return Err(
            "the app calls `Pay`, but kente.toml has no `[pay]`: add it with the merchant's `country`, Apple Pay's `merchant` and Google Pay's `[pay.gateway]`".into(),
        );
    };
    match platform {
        "ios" if c.merchant.is_empty() => Err(
            "the app calls `Pay`, and Apple Pay needs the app's merchant id: add `merchant = \"merchant.com.example\"` to kente.toml's `[pay]` (Apple Developer > Identifiers > Merchant IDs)".into(),
        ),
        "android" if c.gateway.is_empty() => Err(
            "the app calls `Pay`, and Google Pay needs the gateway that makes its token: add `[pay.gateway]` to kente.toml with `gateway = \"...\"` and the values your payment provider gives".into(),
        ),
        _ => Ok(()),
    }
}

/// Whether the program's `app` handles `event` (`on push`): a release
/// build adds what the phone needs for it only then (ADR-034).
pub fn app_handles(m: &kente_vm::bytecode::Module, event: &str) -> bool {
    m.program
        .app
        .is_some_and(|a| m.program.ui(a).handler(event).is_some())
}

/// The app takes push notifications: `on push` or `on pushToken`.
pub fn uses_push(m: &kente_vm::bytecode::Module) -> bool {
    app_handles(m, "push") || app_handles(m, "pushToken")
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
    /// A build picks its environment's values and seals them: the secret
    /// is in the program, but not as plain text in its bytes.
    #[test]
    fn builds_in_an_environment() {
        let dir = std::env::temp_dir().join(format!("kente-env-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("app.kn"),
            "use env\n\napp Demo {\n  view {\n    Text(\"{env.apiBase} {env.mapsKey} {env.tries}\")\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("kente.toml"),
            "[env]\napiBase = \"https://api.example\"\ntries = 2\n[env.staging]\napiBase = \"https://staging.example\"\n[secrets]\nmapsKey = \"KENTE_TEST_MAPS_KEY_UNSET\"\n",
        )
        .unwrap();
        let roots = [dir.join("app.kn")];
        let e = super::build_env(&roots, false, "staging", true)
            .err()
            .unwrap();
        assert!(e.contains("needs every secret"), "{e}");
        std::fs::write(
            dir.join(".env"),
            "KENTE_TEST_MAPS_KEY_UNSET=sk-live-1234567890\n",
        )
        .unwrap();
        let b = super::build_env(&roots, false, "staging", true).unwrap();
        let env = &b.module.program.env;
        let get = |k: &str| {
            let e = env.iter().find(|e| e.name == k).unwrap();
            kente_vm::mir::unseal(e.nonce, &e.sealed)
        };
        assert_eq!(get("apiBase"), "https://staging.example");
        assert_eq!(get("mapsKey"), "sk-live-1234567890");
        assert_eq!(get("tries"), "2");
        let bytes = b.module.to_bytes();
        for plain in ["sk-live-1234567890", "https://staging.example"] {
            assert!(
                !bytes.windows(plain.len()).any(|w| w == plain.as_bytes()),
                "`{plain}` is in the bundle as plain text"
            );
        }
        assert!(b.files.contains(&dir.join("kente.toml")));
        let e = super::build_env(&roots, false, "qa", true).err().unwrap();
        assert!(e.contains("there's no environment `qa`"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_a_dotenv_file() {
        let text = "# keys\nexport RIDGE_KEY=\"k-1\"\nOTHER = two words\nQ='x'\n";
        assert_eq!(super::dotenv(text, "RIDGE_KEY").as_deref(), Some("k-1"));
        assert_eq!(super::dotenv(text, "OTHER").as_deref(), Some("two words"));
        assert_eq!(super::dotenv(text, "Q").as_deref(), Some("x"));
        assert_eq!(super::dotenv(text, "keys"), None);
    }

    #[test]
    fn finds_the_built_ins_a_program_calls() {
        let src = "app A {\n  view {\n    Button(\"Rate\") { Store.askForReview() }\n  }\n}\n";
        let c = kente_types::check_single(src);
        let m = kente_vm::bytecode::compile(kente_mir::lower(&c));
        assert!(super::calls(&m, "store", "askForReview"));
        assert!(!super::sells(&m));
        assert!(!super::calls(&m, "phone", "call"));
        assert!(!super::makes_view(&m, "Lottie"));
        let src = "app A {\n  view {\n    Lottie(\"done.json\")\n  }\n}\n";
        let c = kente_types::check_single(src);
        let m = kente_vm::bytecode::compile(kente_mir::lower(&c));
        assert!(super::makes_view(&m, "Lottie"));
        let src = "app A {\n  view {\n    Button(\"Restore\") {\n      let owned = await Store.restore()\n      log(\"{owned.count}\")\n    }\n  }\n}\n";
        let c = kente_types::check_single(src);
        let m = kente_vm::bytecode::compile(kente_mir::lower(&c));
        assert!(super::sells(&m));
        // Android builds carry ZXing only for apps that scan (ADR-032).
        let src = "app A {\n  view {\n    Button(\"Scan\") { await Scanner.scan() }\n  }\n}\n";
        let c = kente_types::check_single(src);
        let m = kente_vm::bytecode::compile(kente_mir::lower(&c));
        assert!(super::calls(&m, "scanner", "scan"));
    }
}

#[cfg(test)]
mod mock_file_tests {
    use super::*;

    /// `<app>.mocks.json` comes first, then `mocks/*.json` by name, merged
    /// into one list for device hosts.
    #[test]
    fn mocks_come_from_beside_the_app_and_the_mocks_folder() {
        let dir = std::env::temp_dir().join(format!("kente-mocks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mocks")).unwrap();
        let app = dir.join("app.kn");
        std::fs::write(&app, "").unwrap();
        let one = |u: &str| format!(r#"[{{"url":"https://a.example/{u}","body":{{}}}}]"#);
        std::fs::write(dir.join("app.mocks.json"), one("first")).unwrap();
        std::fs::write(dir.join("mocks/b.json"), one("third")).unwrap();
        std::fs::write(dir.join("mocks/a.json"), one("second")).unwrap();
        std::fs::write(dir.join("mocks/notes.txt"), "not a mock").unwrap();
        let files = mock_files(&app);
        let names: Vec<_> = files
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["app.mocks.json", "a.json", "b.json"]);
        let (ms, json) = mocks_from(&files).unwrap();
        assert_eq!(ms.len(), 3);
        let urls: Vec<_> = ["first", "second", "third"]
            .iter()
            .map(|u| json.find(u).unwrap())
            .collect();
        assert!(urls.windows(2).all(|w| w[0] < w[1]), "{json}");
        assert_eq!(Mock::parse_list(&json).unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
