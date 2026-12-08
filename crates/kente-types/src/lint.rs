//! Warnings: code that runs, but that some people can't use. They don't
//! stop `kente check`, `kente dev` or a build.
//!
//! - W0701: a component tapped as a whole with nothing to say (only icons
//!   inside), so a screen reader calls it "button" and nothing more.
//! - W0702: theme colors too close for text to be read (WCAG AA, 4.5:1).

use kente_diagnostics::{Diagnostic, Edit, Fix, Severity, Span};
use kente_hir::hir::{Expr, ExprId, FileId, ItemKind, MemberKind, Res, StrPart, UiKind};
use kente_hir::{File, Program};

/// Views that show words a screen reader reads.
const WORDS: &[&str] = &[
    "Text",
    "RichText",
    "Button",
    "Link",
    "Badge",
    "Toggle",
    "Stepper",
    "Picker",
    "DatePicker",
    "TextField",
    "TextArea",
    "Banner",
    "Menu",
    "Spinner",
    "Toast",
];

/// Warnings by file.
pub fn lints(p: &Program, std: FileId) -> Vec<Vec<Diagnostic>> {
    let mut out: Vec<Vec<Diagnostic>> = p.files.iter().map(|_| Vec::new()).collect();
    for (i, f) in p.files.iter().enumerate() {
        if FileId(i as u32) == std {
            continue;
        }
        unnamed_taps(p, std, FileId(i as u32), f, &mut out[i]);
        contrast(f, &mut out[i]);
    }
    out
}

fn warning(code: &'static str, message: String, span: Span) -> Diagnostic {
    let mut d = Diagnostic::error(code, message, span);
    d.severity = Severity::Warning;
    d
}

// ------------------------------------------------------------- W0701

fn unnamed_taps(p: &Program, std: FileId, id: FileId, f: &File, out: &mut Vec<Diagnostic>) {
    let m = &f.module;
    for (k, item) in m.items.iter().enumerate() {
        let ItemKind::Ui(u) = &item.kind else {
            continue;
        };
        if u.kind != UiKind::Component {
            continue;
        }
        let Some(name) = &item.name else { continue };
        let tap = u.members.iter().find_map(|mm| match &mm.kind {
            MemberKind::On { event, .. } if event.text == "tap" => Some(mm.span),
            _ => None,
        });
        let view = u.members.iter().find_map(|mm| match &mm.kind {
            MemberKind::View(e) => Some(*e),
            _ => None,
        });
        let (Some(tap), Some(view)) = (tap, view) else {
            continue;
        };
        if speaks(f, view) || named_where_used(p, std, id, k as u32) {
            continue;
        }
        let mut d = warning(
            "W0701",
            format!("a screen reader can't say what `{}` does", name.text),
            tap,
        )
        .with_label("tapped as a whole, with no words inside")
        .with_secondary(name.span, "this component")
        .with_note("VoiceOver and TalkBack call it \"button\" and nothing more")
        .with_note(format!(
            "give it words: `says:` on its view, or where it's used: `{}(says: \"Delete\")`",
            name.text
        ));
        if let Some(fix) = says_fix(f, view) {
            d = d.with_fix(fix);
        }
        out.push(d);
    }
}

/// Whether the view shows words: a text, a labelled control, a described
/// picture, a `says:`, or another component or function (assumed to).
fn speaks(f: &File, e: ExprId) -> bool {
    let m = &f.module;
    if let Expr::Call { callee, args, .. } = m.expr(e) {
        if args
            .iter()
            .any(|a| a.name.as_ref().is_some_and(|n| n.text == "says"))
        {
            return true;
        }
        if let Expr::Name { res, .. } = m.expr(*callee) {
            match res {
                Res::Builtin(b) if WORDS.contains(&b.name) => return true,
                Res::Builtin(b) if b.name == "Image" => {
                    if args
                        .iter()
                        .any(|a| a.name.as_ref().is_some_and(|n| n.text == "description"))
                    {
                        return true;
                    }
                }
                Res::Item(..) | Res::UiMember(..) => return true,
                _ => {}
            }
        }
    }
    m.expr(e).children().into_iter().any(|c| speaks(f, c))
}

/// Some use of the component gives it `says:`.
fn named_where_used(p: &Program, std: FileId, file: FileId, item: u32) -> bool {
    p.files.iter().enumerate().any(|(i, f)| {
        FileId(i as u32) != std
            && f.module.exprs.iter().any(|e| match e {
                Expr::Call { callee, args, .. } => {
                    matches!(f.module.expr(*callee), Expr::Name { res: Res::Item(fi, it), .. }
                        if *fi == file && it.index() as u32 == item)
                        && args
                            .iter()
                            .any(|a| a.name.as_ref().is_some_and(|n| n.text == "says"))
                }
                _ => false,
            })
    })
}

/// `Icon("trash")` → `Icon("trash", says: "trash")`: the first icon,
/// named after itself, to be put in the person's words.
fn says_fix(f: &File, e: ExprId) -> Option<Fix> {
    let m = &f.module;
    if let Expr::Call {
        callee,
        args,
        trailing: None,
        ..
    } = m.expr(e)
        && let Expr::Name {
            res: Res::Builtin(b),
            ..
        } = m.expr(*callee)
        && b.name == "Icon"
    {
        let span = m.expr_spans[e.index()];
        let text = &f.text[span.start as usize..span.end as usize];
        if text.ends_with(')') {
            let said = match args.first().map(|a| m.expr(a.value)) {
                Some(Expr::Str(parts)) => parts
                    .iter()
                    .map(|p| match p {
                        StrPart::Text(t) => t.clone(),
                        StrPart::Expr(_) => String::new(),
                    })
                    .collect::<String>(),
                _ => String::new(),
            };
            let said = if said.is_empty() {
                "what it does".into()
            } else {
                said
            };
            return Some(Fix {
                title: "say what it does".into(),
                confidence: kente_diagnostics::Confidence::Medium,
                edits: vec![Edit {
                    span: Span::at(span.end - 1),
                    insert: format!(", says: \"{said}\""),
                }],
            });
        }
    }
    m.expr(e)
        .children()
        .into_iter()
        .find_map(|c| says_fix(f, c))
}

// ------------------------------------------------------------- W0702

/// What the phones use for a color the theme doesn't set (light, dark):
/// UIKitRenderer.swift's and ViewRenderer.kt's palettes.
const DEFAULTS: &[(&str, &str, &str)] = &[
    ("text", "#1D1D1B", "#ECEAE4"),
    ("muted", "#6B6A66", "#A8A6A0"),
    ("background", "#FFFFFF", "#121212"),
    ("surface", "#F7F6F3", "#232322"),
    ("primary", "#0B6E4F", "#3DDC97"),
    ("onPrimary", "#FFFFFF", "#00311B"),
    ("danger", "#B3261E", "#F2B8B5"),
];

/// Text color, what's behind it.
const PAIRS: &[(&str, &str)] = &[
    ("text", "background"),
    ("text", "surface"),
    ("muted", "background"),
    ("muted", "surface"),
    ("onPrimary", "primary"),
    ("danger", "background"),
];

/// Another name the hosts take for the same color.
fn role(name: &str) -> &str {
    match name {
        "ink" => "text",
        "secondary" => "muted",
        "error" => "danger",
        n => n,
    }
}

/// A color: light, dark, and the theme's token if the theme sets it.
type Shade<'a> = (String, String, Option<&'a Token>);

struct Token {
    name_span: Span,
    light: String,
    dark: String,
}

fn contrast(f: &File, out: &mut Vec<Diagnostic>) {
    let mut set: Vec<(String, Token)> = Vec::new();
    let mut last_color: Option<Span> = None;
    for item in &f.module.items {
        let ItemKind::Theme(tokens) = &item.kind else {
            continue;
        };
        for t in tokens {
            if t.kind.text != "color" {
                continue;
            }
            last_color = Some(t.name.span);
            let mut parts = t.values.split(|v| v == "/");
            let Some(light) = parts
                .next()
                .and_then(|p| p.first())
                .filter(|v| v.starts_with('#'))
            else {
                continue;
            };
            let dark = parts
                .next()
                .and_then(|p| p.first())
                .filter(|v| v.starts_with('#'))
                .unwrap_or(light);
            set.push((
                role(&t.name.text).to_string(),
                Token {
                    name_span: t.name.span,
                    light: light.clone(),
                    dark: dark.clone(),
                },
            ));
        }
    }
    if set.is_empty() {
        return;
    }
    let get = |r: &str| -> Option<Shade> {
        if let Some((_, t)) = set.iter().rev().find(|(n, _)| n == r) {
            return Some((t.light.clone(), t.dark.clone(), Some(t)));
        }
        DEFAULTS
            .iter()
            .find(|d| d.0 == r)
            .map(|d| (d.1.to_string(), d.2.to_string(), None))
    };
    let mut fgs: Vec<&str> = PAIRS.iter().map(|p| p.0).collect();
    fgs.dedup();
    for fg in fgs {
        let Some(a) = get(fg) else { continue };
        let bgs: Vec<(&str, Shade)> = PAIRS
            .iter()
            .filter(|p| p.0 == fg)
            .filter_map(|p| Some((p.1, get(p.1)?)))
            .collect();
        // Only what the theme sets: the phones' own colors read.
        let Some(at) = a.2.or_else(|| bgs.iter().find_map(|b| b.1.2)) else {
            continue;
        };
        // The worst place it's read, in each mode.
        let mut worst: Option<(f64, &str, &str)> = None;
        let mut fixed = Vec::new();
        for (mode, fg_hex, pick) in [
            ("light", &a.0, (|b: &Shade| b.0.clone()) as fn(&_) -> String),
            ("dark", &a.1, |b| b.1.clone()),
        ] {
            let Some(x) = rgb(fg_hex) else { continue };
            let behind: Vec<(&str, Rgb)> = bgs
                .iter()
                .filter_map(|(n, b)| Some((*n, rgb(&pick(b))?)))
                .collect();
            for (n, y) in &behind {
                let r = ratio(x, *y);
                if r < 4.5 && worst.is_none_or(|w| r < w.0) {
                    worst = Some((r, n, mode));
                }
            }
            let ys: Vec<Rgb> = behind.iter().map(|b| b.1).collect();
            fixed.push(readable(x, &ys));
        }
        let Some((r, bg, mode)) = worst else { continue };
        let shown = format!("{:.1}", (r * 10.0).floor() / 10.0);
        let mut d = warning(
            "W0702",
            format!("`{fg}` text on `{bg}` is hard to read in {mode} mode ({shown}:1)"),
            at.name_span,
        )
        .with_label(format!("{shown}:1 against `{bg}`"))
        .with_note("text needs at least 4.5:1 against what's behind it to be read in sunlight or with low vision (WCAG AA)");
        if let Some(b) = bgs.iter().find(|b| b.0 == bg).and_then(|b| b.1.2)
            && !std::ptr::eq(b, at)
        {
            d = d.with_secondary(b.name_span, format!("`{bg}` is set here"));
        }
        if let [light, dark] = &fixed[..] {
            let value = if light == dark {
                light.clone()
            } else {
                format!("{light} / {dark}")
            };
            let fix = match a.2 {
                Some(t) => replace_value(f, t, &value),
                None => last_color.map(|after| {
                    let line_end = f.text[after.end as usize..]
                        .find('\n')
                        .map_or(f.text.len(), |i| after.end as usize + i);
                    Fix::insert(
                        format!("set `{fg}` to {value}"),
                        line_end as u32,
                        format!("\n  color {fg} = {value}"),
                    )
                    .medium()
                }),
            };
            if let Some(fix) = fix {
                d = d.with_fix(fix);
            }
        }
        out.push(d);
    }
}

/// Replace a token's value (`#AAA` or `#AAA / #BBB`) on its line.
fn replace_value(f: &File, t: &Token, value: &str) -> Option<Fix> {
    let start = t.name_span.end as usize;
    let end = f.text[start..]
        .find('\n')
        .map_or(f.text.len(), |i| start + i);
    let line = &f.text[start..end];
    let from = line.find(t.light.as_str())?;
    let to = line.rfind(t.dark.as_str())? + t.dark.len();
    let (s, e) = (
        (start + from) as u32,
        (start + to.max(from + t.light.len())) as u32,
    );
    Some(
        Fix {
            title: format!("use {value}"),
            confidence: kente_diagnostics::Confidence::Medium,
            edits: vec![Edit {
                span: Span::new(s, e),
                insert: value.into(),
            }],
        }
        .medium(),
    )
}

type Rgb = (f64, f64, f64);

fn rgb(hex: &str) -> Option<Rgb> {
    let h = hex.strip_prefix('#')?;
    let h = &h[..6.min(h.len())];
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some((
        ((n >> 16) & 255) as f64 / 255.0,
        ((n >> 8) & 255) as f64 / 255.0,
        (n & 255) as f64 / 255.0,
    ))
}

fn hex((r, g, b): Rgb) -> String {
    let c = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    format!("#{:02X}{:02X}{:02X}", c(r), c(g), c(b))
}

fn luminance((r, g, b): Rgb) -> f64 {
    let l = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * l(r) + 0.7152 * l(g) + 0.0722 * l(b)
}

/// WCAG's contrast ratio, 1 to 21.
pub fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a) + 0.05, luminance(b) + 0.05);
    x.max(y) / x.min(y)
}

/// `fg` as it is if it reads on every `bg`; else moved toward black or
/// white, whichever they're far from, just far enough to reach 4.5:1.
fn readable(fg: Rgb, bgs: &[Rgb]) -> String {
    let reads = |c: Rgb| bgs.iter().all(|b| ratio(c, *b) >= 4.5);
    if reads(fg) {
        return hex(fg);
    }
    let light = bgs.iter().map(|b| luminance(*b)).sum::<f64>() / bgs.len().max(1) as f64 > 0.18;
    let toward = if light {
        (0.0, 0.0, 0.0)
    } else {
        (1.0, 1.0, 1.0)
    };
    let mix = |t: f64| {
        (
            fg.0 + (toward.0 - fg.0) * t,
            fg.1 + (toward.1 - fg.1) * t,
            fg.2 + (toward.2 - fg.2) * t,
        )
    };
    (0..=100)
        .map(|i| mix(i as f64 / 100.0))
        .find(|c| reads(*c))
        .map(hex)
        .unwrap_or_else(|| hex(toward))
}
