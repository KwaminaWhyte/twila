//! `kente i18n extract`: write every string an app's views show into its
//! translation files, `locales/<code>.json` beside the app (ADR-024).
//! Translations already there are kept; new strings come in empty, which
//! shows the text as written until someone translates it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kente_mir::i18n::{Entry, categories};
use kente_vm::Value;
use kente_vm::json::quote;

pub fn run(args: &[&str]) -> ExitCode {
    let ["extract", rest @ ..] = args else {
        return crate::usage_error(
            "`kente i18n` has one command so far: extract",
            "kente i18n extract app.kn --locale fr",
        );
    };
    let mut roots = Vec::new();
    let mut add = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--locale" => {
                let Some(code) = rest.get(i + 1) else {
                    eprintln!("error: `--locale` needs a language code, like `fr` or `ar`");
                    return ExitCode::FAILURE;
                };
                add.push(code.to_string());
                i += 1;
            }
            a if a.starts_with('-') => {
                eprintln!("error: `kente i18n extract` doesn't take `{a}`");
                return ExitCode::FAILURE;
            }
            a => roots.push(a),
        }
        i += 1;
    }
    if roots.is_empty() {
        roots.push(".");
    }
    let files = match crate::check::gather(&roots) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut any = false;
    for program in crate::check::programs(&files.all) {
        let checked = kente_types::check_files(&program);
        if checked
            .user_files()
            .any(|(id, _)| !checked.diagnostics(id).is_empty())
        {
            eprintln!(
                "error: `{}` has errors: `kente check` shows them",
                program[0].display()
            );
            return ExitCode::FAILURE;
        }
        let strings = kente_mir::i18n::strings(&kente_mir::lower_with(&checked, true));
        let dir = program[0].parent().unwrap_or(Path::new("")).join("locales");
        let mut targets: Vec<(String, PathBuf, String)> = checked
            .translations
            .iter()
            .map(|t| (t.locale.clone(), t.path.clone(), t.text.clone()))
            .collect();
        for code in &add {
            if !targets.iter().any(|t| t.0 == *code) {
                targets.push((
                    code.clone(),
                    dir.join(format!("{code}.json")),
                    String::new(),
                ));
            }
        }
        if targets.is_empty() {
            continue;
        }
        any = true;
        for (code, path, old) in targets {
            let (text, report) = match update(&code, &old, &strings) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("error: `{}` {e}", path.display());
                    return ExitCode::FAILURE;
                }
            };
            if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, text))
            {
                eprintln!("error: can't write `{}`: {e}", path.display());
                return ExitCode::FAILURE;
            }
            println!("{}: {report}", path.display());
        }
    }
    if !any {
        eprintln!(
            "error: no translations yet: `kente i18n extract {} --locale fr` starts `locales/fr.json`",
            roots[0]
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The file for `code` with `strings`: its translations kept, new
/// strings empty, ones no longer shown kept at the end. And what changed.
pub fn update(code: &str, old: &str, strings: &[Entry]) -> Result<(String, String), String> {
    let old: Vec<(String, Value)> = if old.trim().is_empty() {
        Vec::new()
    } else {
        match kente_vm::json::parse(old) {
            Some(Value::Map(kv)) => kv.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
            _ => return Err("isn't a JSON object of translations".into()),
        }
    };
    let find = |k: &str| old.iter().find(|e| e.0 == k).map(|e| &e.1);
    let mut out = String::from("{\n");
    let mut lines = Vec::new();
    let (mut new, mut empty) = (0, 0);
    for e in strings {
        let value = match find(&e.key) {
            Some(v) => v.clone(),
            None => {
                new += 1;
                if e.plural {
                    Value::Map(std::rc::Rc::new(
                        categories(code)
                            .iter()
                            .map(|c| (Value::str(c), Value::str("")))
                            .collect(),
                    ))
                } else {
                    Value::str("")
                }
            }
        };
        if untranslated(&value) {
            empty += 1;
        }
        lines.push(format!("  {}: {}", quote(&e.key), show(&value)));
    }
    let unused: Vec<&(String, Value)> = old
        .iter()
        .filter(|(k, _)| !strings.iter().any(|e| e.key == *k))
        .collect();
    for (k, v) in &unused {
        lines.push(format!("  {}: {}", quote(k), show(v)));
    }
    out.push_str(&lines.join(",\n"));
    out.push_str("\n}\n");
    let mut report = format!("{} strings", strings.len());
    if new > 0 {
        report.push_str(&format!(", {new} new"));
    }
    if empty > 0 {
        report.push_str(&format!(", {empty} to translate"));
    }
    if !unused.is_empty() {
        report.push_str(&format!(
            ", {} no longer shown (kept at the end: delete them when you're sure)",
            unused.len()
        ));
    }
    Ok((out, report))
}

/// A translation not yet written: empty, or a plural with an empty form.
fn untranslated(v: &Value) -> bool {
    match v {
        Value::Str(s) => s.is_empty(),
        Value::Map(forms) => forms.iter().any(|(_, f)| f.to_string().is_empty()),
        _ => true,
    }
}

fn show(v: &Value) -> String {
    match v {
        Value::Map(forms) => {
            let parts: Vec<String> = forms
                .iter()
                .map(|(c, f)| format!("{}: {}", quote(&c.to_string()), quote(&f.to_string())))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        v => quote(&v.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_translations_and_adds_new_strings() {
        let strings = vec![
            Entry {
                key: "Sign in".into(),
                plural: false,
            },
            Entry {
                key: "{n} accounts".into(),
                plural: true,
            },
        ];
        let old = r#"{"Sign in": "Se connecter", "Gone": "Parti"}"#;
        let (text, report) = update("fr", old, &strings).unwrap();
        assert_eq!(
            text,
            "{\n  \"Sign in\": \"Se connecter\",\n  \"{n} accounts\": {\"one\": \"\", \"other\": \"\"},\n  \"Gone\": \"Parti\"\n}\n"
        );
        assert!(report.contains("1 new"), "{report}");
        assert!(report.contains("1 no longer shown"), "{report}");
        let (ar, _) = update("ar", "", &strings).unwrap();
        assert!(ar.contains("\"zero\": \"\", \"one\""), "{ar}");
        assert!(update("fr", "[1]", &strings).is_err());
    }
}
