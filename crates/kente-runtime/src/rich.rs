//! `RichText(html)` (ADR-040): an article's blocks ([`crate::html`]) as
//! the views every host already draws. A paragraph is a `Text` whose
//! `runs` prop holds its bold, italic and linked words; a heading is a
//! `Text` in a heading's size with the header role; a list is rows of a
//! marker and the item; an image is an `Image`; a table is a sideways
//! `Scroll` of rows; an embedded video is a card that opens it. So the
//! layout measures it, tests see its words and hosts need only `runs`.

use std::collections::BTreeMap;

use kente_ui_proto::Prop;
use kente_ui_proto::runs::{self, Run};
use kente_vm::{Value, ViewNode};

use crate::html::{self, Block, Cell, Embed};
use crate::render::RNode;
use crate::theme::Theme;
use crate::{Runtime, is_fn};

/// The props a `RichText` hands on to its paragraphs: `color:` and the
/// size and face `style:` gives.
const TEXT_LOOK: &[&str] = &["color", "fontSize", "fontWeight", "italic", "fontFamily"];

/// How the article's views look and what its links do.
struct Look<'a> {
    base: Option<String>,
    /// The app's `open:`, or none: the phone opens links.
    open: Value,
    /// What body text takes from the `RichText`.
    body: BTreeMap<String, Prop>,
    theme: &'a Theme,
    dark: bool,
}

impl Runtime {
    /// The views inside `RichText` `node`, whose own props (after the
    /// theme) are `props`.
    pub(crate) fn rich_children(
        &mut self,
        node: &ViewNode,
        props: &BTreeMap<String, Prop>,
    ) -> Vec<RNode> {
        let html = self.rich_arg(node, "html");
        let base = self.rich_arg(node, "base");
        let open = node
            .prop("open")
            .filter(|f| is_fn(f))
            .cloned()
            .unwrap_or(Value::Unit);
        let mut body: BTreeMap<String, Prop> = props
            .iter()
            .filter(|(k, _)| TEXT_LOOK.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if body.is_empty() && self.theme.text_size("body").is_some() {
            body.insert("style".into(), Prop::Token("body".into()));
        }
        let look = Look {
            base: base.as_ref().and_then(Value::as_str).map(str::to_string),
            open,
            body,
            theme: &self.theme,
            dark: self.dark,
        };
        let blocks = html::parse(html.as_ref().and_then(Value::as_str).unwrap_or(""));
        look.blocks(&blocks, "rich", 0)
    }

    /// Argument `name` of `node`, computed if it's a spot.
    fn rich_arg(&mut self, node: &ViewNode, name: &str) -> Option<Value> {
        let v = node.prop(name)?.clone();
        let vm = self.vm.clone();
        match &v {
            Value::Closure(c) if vm.module.program.func(c.func).spot => {
                vm.call(&v, Vec::new(), self).ok()
            }
            _ => Some(v),
        }
    }
}

impl Look<'_> {
    fn node(&self, kind: &str, key: String, props: Vec<(&str, Prop)>) -> RNode {
        let mut n = RNode::new(kind, key);
        for (k, v) in props {
            n.props.insert(k.to_string(), v);
        }
        self.theme.apply(&mut n.props, self.dark);
        n
    }

    fn blocks(&self, blocks: &[Block], key: &str, depth: usize) -> Vec<RNode> {
        blocks
            .iter()
            .enumerate()
            .map(|(i, b)| self.block(b, format!("{key}.{i}"), depth))
            .collect()
    }

    fn block(&self, b: &Block, key: String, depth: usize) -> RNode {
        match b {
            Block::Para(r) => self.text(r, key, self.body.clone()),
            Block::Heading(level, r) => {
                let mut look = BTreeMap::new();
                let token = format!("h{level}");
                if self.theme.text_size(&token).is_some() {
                    look.insert("style".into(), Prop::Token(token));
                } else {
                    match level {
                        1 => {
                            look.insert("style".into(), Prop::Token("title".into()));
                        }
                        3 => {
                            look.insert("style".into(), Prop::Token("headline".into()));
                        }
                        _ => {
                            let size = match level {
                                2 => 22.0,
                                4 => 17.0,
                                _ => 15.0,
                            };
                            look.insert("fontSize".into(), Prop::Num(size));
                            look.insert("fontWeight".into(), Prop::Str("bold".into()));
                        }
                    }
                }
                if let Some(c) = self.body.get("color") {
                    look.insert("color".into(), c.clone());
                }
                look.insert("role".into(), Prop::Token("header".into()));
                self.text(r, key, look)
            }
            Block::Quote(inner) => {
                // A bar in the theme's main color beside the quoted words.
                let bar = self.node(
                    "Column",
                    format!("{key}.bar"),
                    vec![
                        ("width", Prop::Num(3.0)),
                        ("radius", Prop::Num(2.0)),
                        ("background", Prop::Token("primary".into())),
                        ("role", Prop::Token("decoration".into())),
                    ],
                );
                let mut words = self.node(
                    "Column",
                    format!("{key}.words"),
                    vec![("gap", Prop::Num(8.0)), ("grow", Prop::Num(1.0))],
                );
                let quoted = Look {
                    base: self.base.clone(),
                    open: self.open.clone(),
                    body: {
                        let mut b = self.body.clone();
                        b.insert("italic".into(), Prop::Bool(true));
                        b
                    },
                    theme: self.theme,
                    dark: self.dark,
                };
                words.children = quoted.blocks(inner, &format!("{key}.q"), depth);
                let mut row = self.node(
                    "Row",
                    key,
                    vec![
                        ("gap", Prop::Num(12.0)),
                        ("align", Prop::Token("stretch".into())),
                    ],
                );
                row.children = vec![bar, words];
                row
            }
            Block::List {
                ordered,
                start,
                items,
            } => {
                let mut list = self.node("Column", key.clone(), vec![("gap", Prop::Num(6.0))]);
                for (i, item) in items.iter().enumerate() {
                    let k = format!("{key}.{i}");
                    let marker = if *ordered {
                        format!("{}.", start + i as i64)
                    } else {
                        ["\u{2022}", "\u{25e6}", "\u{25aa}"][depth.min(2)].to_string()
                    };
                    let mut m = self.body.clone();
                    m.insert("value".into(), Prop::Str(marker));
                    m.insert(
                        "minWidth".into(),
                        Prop::Num(if *ordered { 22.0 } else { 14.0 }),
                    );
                    if !ordered {
                        m.insert("role".into(), Prop::Token("decoration".into()));
                    }
                    let mut marker = RNode::new("Text", format!("{k}.m"));
                    marker.props = m;
                    self.theme.apply(&mut marker.props, self.dark);
                    let mut body = self.node(
                        "Column",
                        format!("{k}.b"),
                        vec![("gap", Prop::Num(6.0)), ("grow", Prop::Num(1.0))],
                    );
                    body.children = self.blocks(item, &format!("{k}.b"), depth + 1);
                    let mut row = self.node(
                        "Row",
                        k,
                        vec![
                            ("gap", Prop::Num(8.0)),
                            ("align", Prop::Token("start".into())),
                        ],
                    );
                    row.children = vec![marker, body];
                    list.children.push(row);
                }
                list
            }
            Block::Image {
                src,
                alt,
                width,
                height,
            } => self.image(src, alt, *width, *height, key),
            Block::Figure { body, caption } => {
                let mut fig = self.node("Column", key.clone(), vec![("gap", Prop::Num(6.0))]);
                fig.children = self.blocks(body, &format!("{key}.f"), depth);
                if !caption.is_empty() {
                    let mut look = BTreeMap::new();
                    look.insert("style".into(), Prop::Token("caption".into()));
                    fig.children
                        .push(self.text(caption, format!("{key}.cap"), look));
                }
                fig
            }
            Block::Rule => self.node("Divider", key, vec![]),
            Block::Code(text) => {
                let mut boxed = self.node(
                    "Column",
                    key.clone(),
                    vec![
                        ("padding", Prop::Num(12.0)),
                        ("radius", Prop::Num(8.0)),
                        ("background", Prop::Token("surface".into())),
                    ],
                );
                let run = Run {
                    text: text.clone(),
                    code: true,
                    ..Run::default()
                };
                boxed.children = vec![self.text(&[run], format!("{key}.code"), BTreeMap::new())];
                boxed
            }
            Block::Table { caption, rows } => self.table(caption, rows, key),
            Block::Embed(e) => self.embed(e, key),
        }
    }

    /// A paragraph: its words in `value`, and in `runs` when some are
    /// styled or linked. Links are read from the page at `base:`.
    fn text(&self, runs_in: &[Run], key: String, look: BTreeMap<String, Prop>) -> RNode {
        let runs: Vec<Run> = runs_in
            .iter()
            .map(|r| Run {
                link: r
                    .link
                    .as_ref()
                    .map(|l| html::resolve(l, self.base.as_deref())),
                ..r.clone()
            })
            .collect();
        let mut n = RNode::new("Text", key);
        n.props = look;
        n.props
            .insert("value".into(), Prop::Str(runs::plain(&runs)));
        if runs.iter().any(|r| !r.is_plain()) {
            n.props
                .insert("runs".into(), Prop::Str(runs::encode(&runs)));
        }
        if runs.iter().any(|r| r.link.is_some()) {
            n.handlers.push(("link", self.open.clone()));
        }
        self.theme.apply(&mut n.props, self.dark);
        n
    }

    fn image(
        &self,
        src: &str,
        alt: &str,
        width: Option<f64>,
        height: Option<f64>,
        key: String,
    ) -> RNode {
        // Its own shape when the page says; else 16:9, all of it showing.
        let (ratio, fit) = match (width, height) {
            (Some(w), Some(h)) => (w / h, "cover"),
            _ => (16.0 / 9.0, "contain"),
        };
        let mut props = vec![
            (
                "source",
                Prop::Str(html::resolve(src, self.base.as_deref())),
            ),
            ("fit", Prop::Token(fit.into())),
            ("aspectRatio", Prop::Num(ratio)),
            ("radius", Prop::Num(8.0)),
        ];
        if alt.is_empty() {
            props.push(("role", Prop::Token("decoration".into())));
        } else {
            props.push(("description", Prop::Str(alt.to_string())));
        }
        self.node("Image", key, props)
    }

    fn table(&self, caption: &[Run], rows: &[Vec<Cell>], key: String) -> RNode {
        // Each column as wide as its longest words want, within reason:
        // a wide table scrolls sideways.
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let widths: Vec<f64> = (0..columns)
            .map(|c| {
                let chars = rows
                    .iter()
                    .filter_map(|r| r.get(c))
                    .map(|cell| runs::plain(&cell.runs).chars().count())
                    .max()
                    .unwrap_or(0);
                (chars as f64 * 8.0 + 24.0).clamp(72.0, 220.0)
            })
            .collect();
        let mut grid = self.node(
            "Column",
            format!("{key}.t"),
            vec![
                ("radius", Prop::Num(8.0)),
                ("border", Prop::Token("line".into())),
            ],
        );
        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                grid.children
                    .push(self.node("Divider", format!("{key}.d{i}"), vec![]));
            }
            let header = row.iter().all(|c| c.header);
            let mut props = vec![("align", Prop::Token("stretch".into()))];
            if header {
                props.push(("background", Prop::Token("surface".into())));
            }
            let mut r = self.node("Row", format!("{key}.r{i}"), props);
            for (c, cell) in row.iter().enumerate() {
                let mut look = self.body.clone();
                if cell.header {
                    look.insert("fontWeight".into(), Prop::Str("bold".into()));
                }
                let mut box_ = self.node(
                    "Column",
                    format!("{key}.r{i}.{c}"),
                    vec![("width", Prop::Num(widths[c])), ("padding", Prop::Num(8.0))],
                );
                box_.children = vec![self.text(&cell.runs, format!("{key}.r{i}.{c}.t"), look)];
                r.children.push(box_);
            }
            grid.children.push(r);
        }
        let mut scroll = self.node(
            "Scroll",
            format!("{key}.s"),
            vec![("axis", Prop::Token("horizontal".into()))],
        );
        scroll.children = vec![grid];
        let mut out = self.node("Column", key.clone(), vec![("gap", Prop::Num(6.0))]);
        if !caption.is_empty() {
            let mut look = BTreeMap::new();
            look.insert("style".into(), Prop::Token("caption".into()));
            out.children
                .push(self.text(caption, format!("{key}.cap"), look));
        }
        out.children.push(scroll);
        out
    }

    /// A video, or another site's widget, as a card a tap opens.
    fn embed(&self, e: &Embed, key: String) -> RNode {
        let label = match e.provider {
            Some(p) => format!("Watch on {p}"),
            None => {
                let host = e
                    .url
                    .split("://")
                    .nth(1)
                    .and_then(|r| r.split('/').next())
                    .unwrap_or(&e.url);
                format!("Open {host}")
            }
        };
        let mut card = self.node(
            "Column",
            key.clone(),
            vec![
                ("radius", Prop::Num(12.0)),
                ("background", Prop::Token("surface".into())),
                ("gestures", Prop::Str("tap".into())),
            ],
        );
        card.handlers.push(("tap", Value::Token("link".into())));
        card.handlers.push(("link", self.open.clone()));
        card.handlers.push(("url", Value::str(&e.url)));
        if let Some(t) = &e.thumbnail {
            let mut still = self.node(
                "Stack",
                format!("{key}.still"),
                vec![
                    ("aspectRatio", Prop::Num(16.0 / 9.0)),
                    ("background", Prop::Color("#000000".into())),
                ],
            );
            still.children = vec![
                self.node(
                    "Image",
                    format!("{key}.img"),
                    vec![
                        ("source", Prop::Str(t.clone())),
                        ("fit", Prop::Token("cover".into())),
                        ("role", Prop::Token("decoration".into())),
                    ],
                ),
                self.node(
                    "Icon",
                    format!("{key}.play"),
                    vec![
                        ("name", Prop::Str("play".into())),
                        ("size", Prop::Num(40.0)),
                        ("color", Prop::Color("#FFFFFF".into())),
                        ("background", Prop::Color("#00000099".into())),
                        ("radius", Prop::Num(32.0)),
                        ("padding", Prop::Num(12.0)),
                        ("place", Prop::Token("center".into())),
                        ("role", Prop::Token("decoration".into())),
                    ],
                ),
            ];
            card.children.push(still);
        }
        let mut row = self.node(
            "Row",
            format!("{key}.label"),
            vec![("gap", Prop::Num(8.0)), ("padding", Prop::Num(12.0))],
        );
        let icon = if e.provider.is_some() { "play" } else { "link" };
        row.children.push(self.node(
            "Icon",
            format!("{key}.icon"),
            vec![
                ("name", Prop::Str(icon.into())),
                ("size", Prop::Num(18.0)),
                ("color", Prop::Token("primary".into())),
                ("role", Prop::Token("decoration".into())),
            ],
        ));
        let mut words = self.node(
            "Column",
            format!("{key}.words"),
            vec![("grow", Prop::Num(1.0))],
        );
        if !e.title.is_empty() {
            let mut look = self.body.clone();
            look.insert("fontWeight".into(), Prop::Str("semibold".into()));
            words.children.push(self.text(
                &[Run {
                    text: e.title.clone(),
                    ..Run::default()
                }],
                format!("{key}.title"),
                look,
            ));
        }
        let mut look = BTreeMap::new();
        look.insert("style".into(), Prop::Token("caption".into()));
        words.children.push(self.text(
            &[Run {
                text: label,
                ..Run::default()
            }],
            format!("{key}.what"),
            look,
        ));
        row.children.push(words);
        card.children.push(row);
        card
    }
}
