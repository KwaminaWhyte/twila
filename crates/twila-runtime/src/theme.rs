//! The app's `theme { }`, applied to props before they reach a host, so
//! hosts and layout see plain values: a color token becomes the color for
//! the current mode, `space` and `radius` tokens become numbers, and a
//! `text` token in `style:` becomes `fontSize`, `fontWeight` and `italic`.
//! Tokens the theme doesn't set pass through: hosts give them platform
//! defaults (docs/02 "Theming").

use std::collections::{BTreeMap, HashMap};

use twila_ui_proto::Prop;
use twila_vm::mir::ThemeToken;

/// A `text` token: `text title = 28 bold Fraunces`.
#[derive(Clone)]
struct TextToken {
    size: f64,
    weight: Option<String>,
    italic: bool,
    /// A font file in the app's `assets` folder (`Fraunces` is
    /// `assets/Fraunces.ttf` or `.otf`).
    family: Option<String>,
}

#[derive(Default, Clone)]
pub struct Theme {
    /// Light, and dark if it differs.
    colors: HashMap<String, (String, Option<String>)>,
    numbers: HashMap<String, f64>,
    texts: HashMap<String, TextToken>,
    /// Colors the person picked (`Appearance.setColor`), over the theme's.
    changed: BTreeMap<String, (String, Option<String>)>,
}

impl Theme {
    pub fn new(tokens: &[ThemeToken]) -> Theme {
        let mut t = Theme::default();
        for tok in tokens {
            let vals: Vec<&str> = tok.values.iter().map(String::as_str).collect();
            match tok.kind.as_str() {
                "color" => {
                    let mut parts = vals.split(|v| *v == "/");
                    let light = parts.next().and_then(|p| p.first()).map(|c| c.to_string());
                    let dark = parts.next().and_then(|p| p.first()).map(|c| c.to_string());
                    if let Some(light) = light {
                        t.colors.insert(tok.name.clone(), (light, dark));
                    }
                }
                "space" | "radius" => {
                    if let Some(n) = vals.first().and_then(|v| v.parse().ok()) {
                        t.numbers.insert(tok.name.clone(), n);
                    }
                }
                "text" => {
                    if let Some(size) = vals.first().and_then(|v| v.parse().ok()) {
                        let weight = vals
                            .iter()
                            .find(|v| matches!(**v, "regular" | "medium" | "semibold" | "bold"))
                            .map(|w| w.to_string());
                        let family = vals
                            .iter()
                            .skip(1)
                            .find(|v| {
                                !matches!(
                                    **v,
                                    "regular" | "medium" | "semibold" | "bold" | "italic"
                                )
                            })
                            .map(|f| f.trim_matches('"').to_string());
                        t.texts.insert(
                            tok.name.clone(),
                            TextToken {
                                size,
                                weight,
                                italic: vals.contains(&"italic"),
                                family,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        t
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
            && self.numbers.is_empty()
            && self.texts.is_empty()
            && self.changed.is_empty()
    }

    /// The person's own color for a token; true if that's a change.
    pub fn change(&mut self, name: &str, light: &str, dark: Option<String>) -> bool {
        let pair = (light.to_string(), dark);
        if self.changed.get(name) == Some(&pair) {
            return false;
        }
        self.changed.insert(name.to_string(), pair);
        true
    }

    pub fn is_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    /// The theme's own colors again.
    pub fn unchange(&mut self) {
        self.changed.clear();
    }

    /// `<token> <light> [dark]`, a line each, to keep.
    pub fn changes(&self) -> Vec<String> {
        self.changed
            .iter()
            .map(|(name, (light, dark))| match dark {
                Some(d) => format!("{name} {light} {d}"),
                None => format!("{name} {light}"),
            })
            .collect()
    }

    pub fn color(&self, name: &str, dark: bool) -> Option<&str> {
        self.changed
            .get(name)
            .or_else(|| self.colors.get(name))
            .map(|(l, d)| if dark { d.as_deref().unwrap_or(l) } else { l })
    }

    /// A `text` token's size.
    pub fn text_size(&self, name: &str) -> Option<f64> {
        self.texts.get(name).map(|t| t.size)
    }

    /// Resolve the theme's tokens in a node's props.
    pub fn apply(&self, props: &mut BTreeMap<String, Prop>, dark: bool) {
        if self.is_empty() {
            return;
        }
        let mut add = Vec::new();
        for (key, p) in props.iter_mut() {
            // `gradient(.primary, .gold)`: its theme colors.
            if let Prop::Color(g) = p
                && g.starts_with("gradient ")
            {
                let words: Vec<String> = g
                    .split(' ')
                    .map(
                        |w| match w.strip_prefix('.').and_then(|t| self.color(t, dark)) {
                            Some(c) => c.to_string(),
                            None => w.to_string(),
                        },
                    )
                    .collect();
                *g = words.join(" ");
                continue;
            }
            let Prop::Token(name) = p else { continue };
            if key == "style" {
                // A text style; `style: .primary` on a button stays a style.
                if let Some(t) = self.texts.get(name.as_str()) {
                    add.push(("fontSize", Prop::Num(t.size)));
                    if let Some(w) = &t.weight {
                        add.push(("fontWeight", Prop::Str(w.clone())));
                    }
                    if t.italic {
                        add.push(("italic", Prop::Bool(true)));
                    }
                    if let Some(f) = &t.family {
                        add.push(("fontFamily", Prop::Str(f.clone())));
                    }
                }
                continue;
            }
            if let Some(c) = self.color(name, dark) {
                *p = Prop::Color(c.to_string());
            } else if let Some(n) = self.numbers.get(name.as_str()) {
                *p = Prop::Num(*n);
            }
        }
        for (k, v) in add {
            props.insert(k.to_string(), v);
        }
    }

    /// Every color for this mode, "name #hex" per line: hosts use them for
    /// their own parts (a primary button, the screen's background).
    pub fn palette(&self, dark: bool) -> String {
        let mut names: Vec<&String> = self.colors.keys().chain(self.changed.keys()).collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .filter_map(|n| Some(format!("{n} {}", self.color(n, dark)?)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
