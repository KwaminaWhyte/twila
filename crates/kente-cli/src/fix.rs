//! `kente fix`: applies the fix-its `kente check` suggests (docs/04 §4).
//! Every `high` confidence fix goes in; `--all` also applies `medium` ones
//! and shows what each changed.

use std::process::ExitCode;

use kente_diagnostics::{Confidence, Edit, LineIndex, apply_edits, quote};

use crate::check::{gather, normalize, programs};

/// One fix that went in.
pub struct Applied {
    pub file: String,
    pub line: usize,
    pub code: &'static str,
    pub title: String,
    pub confidence: Confidence,
    /// The lines it changed, before and after (for `medium` fixes).
    pub before: String,
    pub after: String,
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let json = args.contains(&"--json");
    let all = args.contains(&"--all");
    let roots: Vec<&str> = args
        .iter()
        .copied()
        .filter(|a| !matches!(*a, "--json" | "--all"))
        .collect();
    if let Some(flag) = roots.iter().find(|a| a.starts_with('-')) {
        eprintln!("error: `kente fix` doesn't take `{flag}`");
        eprintln!();
        eprintln!("help: for example");
        eprintln!("  │ kente fix app.kn --all");
        return ExitCode::FAILURE;
    }
    match report(&roots, all, json, color) {
        Ok((text, ok)) => {
            print!("{text}");
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// What `kente fix` prints, and whether the files check clean afterwards.
pub fn report(
    roots: &[&str],
    all: bool,
    json: bool,
    color: bool,
) -> Result<(String, bool), String> {
    let applied = fix(roots, all)?;
    let (checked, ok) = crate::check::report(roots, json, color)?;
    if json {
        let items: Vec<String> = applied
            .iter()
            .map(|a| {
                format!(
                    "{{\"file\":{},\"line\":{},\"code\":\"{}\",\"title\":{},\"confidence\":\"{}\"}}",
                    quote(&a.file),
                    a.line,
                    a.code,
                    quote(&a.title),
                    a.confidence.as_str()
                )
            })
            .collect();
        return Ok((
            format!(
                "{{\"command\":\"fix\",\"applied\":[{}],\"check\":{}}}\n",
                items.join(","),
                checked.trim_end()
            ),
            ok,
        ));
    }
    let mut out = String::new();
    for a in &applied {
        out.push_str(&format!(
            "fixed {}:{}: {} ({})\n",
            a.file, a.line, a.title, a.code
        ));
        if a.confidence == Confidence::Medium {
            for l in a.before.lines() {
                out.push_str(&format!("  - {l}\n"));
            }
            for l in a.after.lines() {
                out.push_str(&format!("  + {l}\n"));
            }
        }
    }
    if applied.is_empty() {
        out.push_str("Nothing to fix automatically.\n");
    }
    out.push_str(&checked);
    Ok((out, ok))
}

/// Apply the first fix of every diagnostic that has one, `high` only
/// unless `all`, and check again: one fix can uncover the next (a syntax
/// error hides the type errors after it). Writes the files.
pub fn fix(roots: &[&str], all: bool) -> Result<Vec<Applied>, String> {
    let roots: Vec<&str> = if roots.is_empty() {
        vec!["."]
    } else {
        roots.to_vec()
    };
    let mut applied = Vec::new();
    for _round in 0..10 {
        let files = gather(&roots).map_err(|e| format!("error: {e}"))?.all;
        if files.is_empty() {
            return Err(format!("error: no `.kn` files in {}", roots.join(", ")));
        }
        let mut changed = false;
        let mut seen = std::collections::HashSet::new();
        for program in programs(&files) {
            if let Some(entry) = program.first() {
                crate::pkg::ensure(entry)?;
            }
            let checked = kente_types::check_files(&program);
            for (id, file) in checked.user_files() {
                if !seen.insert(normalize(&file.path)) {
                    continue;
                }
                let mut edits: Vec<Edit> = Vec::new();
                let mut these = Vec::new();
                let found = checked.diagnostics(id);
                let warned = checked.warnings(id);
                for d in found.into_iter().chain(warned) {
                    let Some(f) = d.fixes.first() else {
                        continue;
                    };
                    if f.confidence == Confidence::Medium && !all {
                        continue;
                    }
                    // Fixes that touch the same code wait for the next round.
                    let overlaps = f.edits.iter().any(|e| {
                        edits.iter().any(|o| {
                            e.span.start < o.span.end.max(o.span.start + 1)
                                && o.span.start < e.span.end.max(e.span.start + 1)
                        })
                    });
                    if overlaps || f.edits.is_empty() {
                        continue;
                    }
                    edits.extend(f.edits.iter().cloned());
                    these.push((d.code, d.span.start, f));
                }
                if edits.is_empty() {
                    continue;
                }
                let text = apply_edits(&file.text, &edits);
                if text == file.text {
                    continue;
                }
                std::fs::write(&file.path, &text)
                    .map_err(|e| format!("error: can't write `{}`: {e}", file.path.display()))?;
                changed = true;
                let lines = LineIndex::new(&file.text);
                for (code, at, f) in these {
                    let first = f.edits.iter().map(|e| e.span.start).min().unwrap_or(at);
                    let last = f.edits.iter().map(|e| e.span.end).max().unwrap_or(at);
                    let (before, after) = changed_lines(&file.text, first, last, &f.edits);
                    applied.push(Applied {
                        file: shown(&file.path),
                        line: lines.line(at) + 1,
                        code,
                        title: f.title.clone(),
                        confidence: f.confidence,
                        before,
                        after,
                    });
                }
            }
        }
        if !changed {
            break;
        }
    }
    Ok(applied)
}

/// The whole lines from `start` to `end` in `src`, and the same lines once
/// `edits` are applied.
fn changed_lines(src: &str, start: u32, end: u32, edits: &[Edit]) -> (String, String) {
    let from = src[..start as usize].rfind('\n').map_or(0, |i| i + 1);
    let to = src[end as usize..]
        .find('\n')
        .map_or(src.len(), |i| end as usize + i);
    let before = &src[from..to];
    let shifted: Vec<Edit> = edits
        .iter()
        .map(|e| Edit {
            span: kente_diagnostics::Span::new(
                e.span.start - from as u32,
                e.span.end - from as u32,
            ),
            insert: e.insert.clone(),
        })
        .collect();
    (before.to_string(), apply_edits(before, &shifted))
}

fn shown(p: &std::path::Path) -> String {
    p.to_string_lossy().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_fixes_go_in_and_the_file_checks() {
        let dir = std::env::temp_dir().join(format!("kente-fix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.kn");
        std::fs::write(
            &file,
            "app A {\n  state x = .5\n  view {\n    Text(\"{x}\")\n  }\n}\n",
        )
        .unwrap();
        let path = file.to_string_lossy().to_string();
        let applied = fix(&[&path], false).unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].code, "E0129");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("state x = 0.5"), "{text}");
        let (_, ok) = crate::check::report(&[&path], true, false).unwrap();
        assert!(ok);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
