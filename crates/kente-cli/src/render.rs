//! Turns `kente doctor` results into text for people or JSON for tools.

use std::fmt::Write;

use crate::doctor::{Check, Group, Outcome};

/// ANSI styling, off when output isn't a terminal or `NO_COLOR` is set.
#[derive(Clone, Copy)]
pub struct Style {
    pub color: bool,
}

impl Style {
    fn paint(self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
    fn green(self, t: &str) -> String {
        self.paint("32", t)
    }
    fn red(self, t: &str) -> String {
        self.paint("31", t)
    }
    fn bold(self, t: &str) -> String {
        self.paint("1", t)
    }
    fn dim(self, t: &str) -> String {
        self.paint("2", t)
    }
    fn cyan(self, t: &str) -> String {
        self.paint("36", t)
    }
}

pub fn text(checks: &[Check], version: &str, style: Style) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}",
        style.bold(&format!(
            "kente {version} doctor: checking the tools for Android and iOS builds"
        ))
    );

    let mut group: Option<Group> = None;
    for check in checks {
        if group != Some(check.group) {
            group = Some(check.group);
            let _ = writeln!(out, "\n{}", style.bold(check.group.title()));
        }
        match &check.outcome {
            Outcome::Ok { detail } => {
                let _ = writeln!(out, "  {} {} {detail}", style.green("✓"), check.label);
            }
            Outcome::Skipped { reason } => {
                let _ = writeln!(
                    out,
                    "  {} {}",
                    style.dim("-"),
                    style.dim(&format!("{}: skipped, {reason}", check.label))
                );
            }
            Outcome::Fail(p) => {
                let _ = writeln!(out, "  {} {}", style.red("✗"), check.label);
                let _ = writeln!(
                    out,
                    "      {}{}",
                    style.red(&format!("error[{}]", p.code)),
                    style.bold(&format!(": {}", p.headline))
                );
                if let Some(why) = &p.why {
                    let _ = writeln!(out, "      {why}");
                }
                let _ = writeln!(out, "      {}: {}", style.cyan("help"), p.help);
                for cmd in &p.commands {
                    let _ = writeln!(out, "        {} {cmd}", style.cyan("│"));
                }
                let _ = writeln!(out, "      = more: kente explain {}", p.code);
            }
        }
    }

    let failed = checks.iter().filter(|c| c.is_fail()).count();
    let _ = writeln!(out);
    if failed == 0 {
        let _ = writeln!(
            out,
            "{} Everything Kente needs is installed.",
            style.green("✓")
        );
    } else {
        let noun = if failed == 1 { "problem" } else { "problems" };
        let _ = writeln!(
            out,
            "{} {failed} {noun}. Run the commands under each ✗, then `kente doctor` again.",
            style.red("✗")
        );
    }
    out
}

pub fn json(checks: &[Check], version: &str) -> String {
    let ok = !checks.iter().any(Check::is_fail);
    let items: Vec<String> = checks.iter().map(check_json).collect();
    format!(
        "{{\"command\":\"doctor\",\"version\":{},\"ok\":{ok},\"checks\":[{}]}}\n",
        q(version),
        items.join(",")
    )
}

fn check_json(c: &Check) -> String {
    let head = format!("\"group\":{},\"name\":{}", q(c.group.key()), q(c.label));
    match &c.outcome {
        Outcome::Ok { detail } => format!("{{{head},\"status\":\"ok\",\"detail\":{}}}", q(detail)),
        Outcome::Skipped { reason } => {
            format!("{{{head},\"status\":\"skipped\",\"reason\":{}}}", q(reason))
        }
        Outcome::Fail(p) => {
            let why = p.why.as_deref().map_or("null".to_string(), q);
            let cmds: Vec<String> = p.commands.iter().map(|c| q(c)).collect();
            format!(
                "{{{head},\"status\":\"error\",\"code\":{},\"severity\":\"error\",\"message\":{},\"why\":{why},\"fixes\":[{{\"title\":{},\"commands\":[{}]}}],\"explain\":{}}}",
                q(p.code),
                q(&p.headline),
                q(&p.help),
                cmds.join(","),
                q(&format!("kente explain {}", p.code))
            )
        }
    }
}

/// A JSON string literal.
pub fn q(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
