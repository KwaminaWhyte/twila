//! Typed HIR to MIR.

use std::collections::HashMap;

use twila_hir::hir::{self, Cond, ExprId, FileId, ItemId, ItemKind, LocalId, MemberRef, Res};
use twila_types::{Checked, Def, Ty};

use crate::*;

/// Lower every user file of a checked program. Call only when it has no
/// errors: anything broken becomes [`Expr::Trap`]. The words views show
/// are looked up in the app's translations when it has any (ADR-024).
pub fn lower(c: &Checked) -> Program {
    lower_with(c, !c.translations.is_empty())
}

/// [`lower`], with `words` saying whether the words views show go through
/// the translations (`twila i18n extract` wants them, translations or not).
pub fn lower_with(c: &Checked, words: bool) -> Program {
    lower_marked(c, words, false)
}

/// [`lower`] for the debugger (ADR-066): each statement, view and `match`
/// arm says where it is first ([`Expr::Stop`]). It runs as the same code
/// without them does.
pub fn lower_to_debug(c: &Checked) -> Program {
    lower_marked(c, !c.translations.is_empty(), true)
}

fn lower_marked(c: &Checked, words: bool, marks: bool) -> Program {
    let mut l = Lower {
        c,
        out: Program::default(),
        types: HashMap::new(),
        uis: HashMap::new(),
        fns: HashMap::new(),
        consts: HashMap::new(),
        stack: Vec::new(),
        file: FileId(0),
        words,
        shown: false,
        tails: false,
        marks: marks.then(HashMap::new),
    };
    l.declare();
    l.define();
    l.std_natives();
    l.out.auth = c.auth.providers.iter().map(Into::into).collect();
    l.out.pay = c.pay.config.as_ref().map(Into::into);
    l.out.translations = c
        .translations
        .iter()
        .map(|t| (t.locale.clone(), t.text.clone()))
        .collect();
    l.out
}

/// The arguments of the built-in views that are words on screen, looked
/// up in the translations as shown (ADR-024). Every view's `says:` and
/// `hint:` are too.
const SHOWN: &[(&str, &[&str])] = &[
    ("Text", &["value"]),
    ("Button", &["label"]),
    ("Link", &["value"]),
    ("Badge", &["value"]),
    ("Spinner", &["label"]),
    ("Progress", &["label"]),
    ("Widget", &["title", "description"]),
    ("Banner", &["message"]),
    ("TextField", &["placeholder", "error"]),
    ("TextArea", &["placeholder"]),
    ("Toggle", &["label"]),
    ("Stepper", &["label"]),
    ("Picker", &["label"]),
    ("DatePicker", &["label"]),
    ("Screen", &["title", "subtitle", "confirmLeave"]),
    ("Tab", &["title"]),
    ("Alert", &["title", "message"]),
    ("Menu", &["label"]),
    ("Image", &["description"]),
];

/// `view` shows its argument `param` as words.
pub fn shows(view: &str, param: &str) -> bool {
    param == "says"
        || param == "hint"
        || SHOWN
            .iter()
            .any(|(v, ps)| *v == view && ps.contains(&param))
}

/// What a call's arguments are, for translation.
#[derive(Clone, Copy, PartialEq)]
enum WordsIn<'a> {
    /// A built-in view: some arguments are words (see [`SHOWN`]).
    View(&'a str),
    /// `toast(message)`, `confirm(title, yes:, no:)`.
    Toast,
    /// `plural(count, one:, other:, zero:)`: each form is a template.
    Plural,
    /// A component: its `says:` and `hint:`.
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Local(FileId, LocalId),
    /// The instance or value a member function runs on.
    This,
}

struct FnCx {
    locals: Vec<LocalInfo>,
    map: HashMap<Key, Slot>,
    /// Captured keys, in capture-slot order, with the enclosing function's
    /// slot for each.
    captures: Vec<(Key, Slot)>,
    n_params: u32,
    /// In a `view` or a block that draws views.
    builder: bool,
    /// Slots declared after the captures were fixed: remapped at the end.
    body_slots: Vec<Slot>,
}

struct Lower<'c> {
    c: &'c Checked,
    out: Program,
    types: HashMap<Def, TypeId>,
    uis: HashMap<Def, UiId>,
    /// Top-level functions, and member functions by (item, member index).
    fns: HashMap<(Def, u32), FnId>,
    consts: HashMap<Def, ConstId>,
    stack: Vec<FnCx>,
    file: FileId,
    /// Views' words go through the translations.
    words: bool,
    /// The next expression lowered is words a view shows.
    shown: bool,
    /// The `if`, `match` or block lowered next is words a view shows: so
    /// is each value it can end with.
    tails: bool,
    /// To be debugged: where each line of the files seen so far starts.
    marks: Option<HashMap<FileId, (u32, Vec<u32>)>>,
}

const TOP: u32 = u32::MAX;

/// Methods that change the collection they're called on (docs/02 §1).
const MUTATING: &[&str] = &["append", "insert", "remove", "removeWhere", "clear", "set"];

/// Common view arguments, by name.
type Extra = Vec<(String, Expr)>;

impl<'c> Lower<'c> {
    fn m(&self) -> &'c hir::Module {
        &self.c.program.files[self.file.index()].module
    }

    fn item(&self, d: Def) -> &'c hir::Item {
        &self.c.program.files[d.file.index()].module.items[d.item.index()]
    }

    /// The app's member called `name`: its index, as in the app's
    /// [`UiDef::members`]. From the app's declaration, so a screen lowered
    /// before the app (declared above it) finds it too.
    fn app_member(&self, name: &str) -> Option<u32> {
        let app = self.out.app?;
        let (d, _) = self.uis.iter().find(|(_, u)| **u == app)?;
        let ItemKind::Ui(u) = &self.item(*d).kind else {
            return None;
        };
        u.members
            .iter()
            .position(|m| m.kind.name().is_some_and(|n| n.text == name))
            .map(|k| k as u32)
    }

    /// `app.follow(path)`: the app's own `fn`.
    fn app_fn(&self, name: &str) -> Option<FnId> {
        let app = self.out.app?;
        let (d, _) = self.uis.iter().find(|(_, u)| **u == app)?;
        let k = self.app_member(name)?;
        self.fns.get(&(*d, k)).copied()
    }

    fn user_items(&self) -> Vec<(Def, &'c hir::Item)> {
        let c = self.c;
        c.user_files()
            .flat_map(|(f, file)| {
                file.module.items.iter().enumerate().map(move |(i, it)| {
                    (
                        Def {
                            file: f,
                            item: ItemId(i as u32),
                        },
                        it,
                    )
                })
            })
            .collect()
    }

    fn ty(&self, e: ExprId) -> Option<&'c Ty> {
        self.c.expr_tys.get(&(self.file, e))
    }

    fn reserve(&mut self, name: String) -> FnId {
        self.out.fns.push(Func {
            name,
            params: Vec::new(),
            captures: 0,
            locals: Vec::new(),
            is_async: false,
            body: Expr::unit(),
            at: String::new(),
            reads: None,
            spot: false,
        });
        FnId(self.out.fns.len() as u32 - 1)
    }

    /// Where `e` is, for the debugger, before it runs.
    fn mark(&mut self, e: ExprId, view: bool) -> Option<Expr> {
        let marks = self.marks.as_mut()?;
        let src = &self.c.program.files[self.file.index()];
        let files = &mut self.out.files;
        let (file, starts) = marks.entry(self.file).or_insert_with(|| {
            files.push(src.path.to_string_lossy().into_owned());
            let breaks = src.text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
            let starts = std::iter::once(0).chain(breaks.map(|(i, _)| i as u32 + 1));
            (files.len() as u32 - 1, starts.collect())
        });
        let at = src.module.expr_spans[e.index()].start;
        Some(Expr::Stop {
            file: *file,
            line: starts.partition_point(|s| *s <= at) as u32,
            view,
        })
    }

    /// Record where `f` is written: the file's name and the line of `span`.
    fn locate(&mut self, f: FnId, file: FileId, span: twila_diagnostics::Span) {
        let src = &self.c.program.files[file.index()];
        let line = src.text[..(span.start as usize).min(src.text.len())]
            .bytes()
            .filter(|b| *b == b'\n')
            .count()
            + 1;
        let name = src
            .path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.out.fns[f.index()].at = format!("{name}:{line}");
    }

    fn expr_span(&self, file: FileId, e: ExprId) -> twila_diagnostics::Span {
        self.c.program.files[file.index()].module.expr_spans[e.index()]
    }

    // ------------------------------------------------------------ items

    /// Give every declaration its id first, so bodies can refer to any.
    fn declare(&mut self) {
        for (d, it) in self.user_items() {
            let name = it.name.as_ref().map(|n| n.text.clone()).unwrap_or_default();
            match &it.kind {
                ItemKind::Adt(a) => {
                    self.types.insert(d, TypeId(self.out.types.len() as u32));
                    self.out.types.push(TypeDef {
                        name: name.clone(),
                        kind: match a.kind {
                            hir::AdtKind::Type => TypeKind::Type,
                            hir::AdtKind::Entity => TypeKind::Entity,
                            hir::AdtKind::Enum => TypeKind::Enum,
                        },
                        fields: Vec::new(),
                        cases: a
                            .cases
                            .iter()
                            .map(|c| CaseDef {
                                name: c.name.text.clone(),
                                fields: c.fields.iter().map(|f| f.0.text.clone()).collect(),
                                // Filled in with the fields, once every type has an id.
                                shapes: Vec::new(),
                            })
                            .collect(),
                        methods: Vec::new(),
                        stored: a.stored,
                    });
                    for (k, m) in a.methods.iter().enumerate() {
                        let f = self.reserve(format!("{name}.{}", m.name.text));
                        self.locate(f, d.file, m.name.span);
                        self.fns.insert((d, k as u32), f);
                    }
                }
                ItemKind::Ui(u) => {
                    let id = UiId(self.out.uis.len() as u32);
                    self.uis.insert(d, id);
                    if u.kind == hir::UiKind::App && self.out.app.is_none() {
                        self.out.app = Some(id);
                    }
                    self.out.uis.push(UiDef {
                        name: name.clone(),
                        kind: match u.kind {
                            hir::UiKind::App => UiKind::App,
                            hir::UiKind::Screen => UiKind::Screen,
                            hir::UiKind::Component => UiKind::Component,
                            hir::UiKind::Game => UiKind::Game,
                        },
                        widget: u.widget,
                        params: Vec::new(),
                        members: Vec::new(),
                        view: None,
                        on: Vec::new(),
                        watches: Vec::new(),
                        start: None,
                        canvas: None,
                    });
                    for (k, m) in u.members.iter().enumerate() {
                        if let hir::MemberKind::Fn(m) = &m.kind {
                            let f = self.reserve(format!("{name}.{}", m.name.text));
                            self.locate(f, d.file, m.name.span);
                            self.fns.insert((d, k as u32), f);
                        }
                    }
                }
                ItemKind::Fn(_) => {
                    let f = self.reserve(name);
                    self.locate(f, d.file, it.span);
                    self.fns.insert((d, TOP), f);
                }
                ItemKind::Const { .. } => {
                    self.consts.insert(d, ConstId(self.out.consts.len() as u32));
                    let init = self.reserve(name.clone());
                    self.out.consts.push(ConstDef { name, init });
                }
                _ => {}
            }
        }
    }

    fn define(&mut self) {
        for (d, it) in self.user_items() {
            self.file = d.file;
            let name = it.name.as_ref().map(|n| n.text.clone()).unwrap_or_default();
            match &it.kind {
                ItemKind::Fn(func) => {
                    let f = self.fns[&(d, TOP)];
                    self.function(f, func, None);
                }
                ItemKind::Const { value, .. } => {
                    let init = self.out.consts[self.consts[&d].index()].init;
                    let value = *value;
                    self.body(init, Vec::new(), false, false, |l| l.opt_expr(value));
                }
                ItemKind::Adt(a) => self.adt(d, a, &name),
                ItemKind::Ui(u) => self.ui(d, u, &name),
                ItemKind::Theme(tokens) => {
                    self.out.theme.extend(tokens.iter().map(|t| ThemeToken {
                        kind: t.kind.text.clone(),
                        name: t.name.text.clone(),
                        values: t.values.clone(),
                    }));
                }
                ItemKind::Extern(x) => self.natives(d, x, &name, false),
                ItemKind::Test(body, title) => {
                    let name = title.clone();
                    let f = self.reserve(format!("test \"{name}\""));
                    self.locate(f, d.file, it.span);
                    let body = *body;
                    self.body(f, Vec::new(), true, false, |l| l.expr(body));
                    let file = self.c.program.files[d.file.index()]
                        .path
                        .display()
                        .to_string();
                    self.out.tests.push(TestDef {
                        name,
                        func: f,
                        file,
                    });
                }
                _ => {}
            }
        }
    }

    /// The built-in modules the hosts answer (`sound`, `haptics`, ...).
    fn std_natives(&mut self) {
        let std = self.c.std;
        let items = &self.c.program.files[std.index()].module.items;
        for (i, it) in items.iter().enumerate() {
            let (Some(name), ItemKind::Extern(x)) = (&it.name, &it.kind) else {
                continue;
            };
            let module = name.text.as_str();
            let whole = NATIVE_STD.contains(&module);
            let one = |f: &str| NATIVE_STD.contains(&format!("{module}.{f}").as_str());
            if whole || x.fns.iter().any(|f| one(&f.name.text)) {
                let d = Def {
                    file: std,
                    item: ItemId(i as u32),
                };
                self.file = std;
                self.natives(d, x, module, true);
                if !whole {
                    // Only the functions named: the runtime answers the rest.
                    self.out
                        .natives
                        .retain(|n| !n.std || n.module != module || one(&n.name));
                }
            }
        }
    }

    /// Record what native code answers for `extern module` or
    /// `extern component` `name` (ADR-017).
    fn natives(&mut self, d: Def, x: &'c hir::Extern, name: &str, std: bool) {
        let m = &self.c.program.files[d.file.index()].module;
        for f in &x.fns {
            let ty = |t: Option<hir::TypeId>| t.and_then(|t| self.c.type_tys.get(&(d.file, t)));
            let params = f
                .func
                .params
                .iter()
                .map(|p| {
                    let t = ty(p.ty);
                    NativeParam {
                        name: m.local(p.local).name.text.clone(),
                        shape: t.map_or(Shape::Any, |t| self.shape(t)),
                        event: match t {
                            Some(Ty::Fn(f)) => {
                                Some(f.params.iter().map(|a| self.shape(a)).collect())
                            }
                            _ => None,
                        },
                        default: p.default.and_then(|e| literal_json(m, m.expr(e))),
                    }
                })
                .collect();
            let ret = ty(f.func.ret).filter(|t| !matches!(t, Ty::Unit)).map(|t| {
                if std {
                    self.reply_shape(t)
                } else {
                    self.shape(t)
                }
            });
            self.out.natives.push(NativeDef {
                module: name.to_string(),
                name: f.name.text.clone(),
                component: x.component,
                std,
                params,
                ret,
                is_async: f.func.is_async,
            });
        }
    }

    fn adt(&mut self, d: Def, a: &'c hir::Adt, name: &str) {
        let t = self.types[&d];
        let mut fields = Vec::new();
        for f in &a.fields {
            let default = f.default.map(|e| {
                let id = self.reserve(format!("{name}.{} default", f.name.text));
                self.body(id, Vec::new(), false, false, |l| l.expr(e));
                id
            });
            fields.push(FieldDef {
                name: f.name.text.clone(),
                default,
                shape: self.declared_shape(d.file, f.ty),
                indexed: f.indexed.is_some(),
                was: f.was.as_ref().map(|w| w.text.clone()),
            });
        }
        for (k, c) in a.cases.iter().enumerate() {
            let shapes = c
                .fields
                .iter()
                .map(|f| self.declared_shape(d.file, f.1))
                .collect();
            self.out.types[t.index()].cases[k].shapes = shapes;
        }
        let mut methods = Vec::new();
        for (k, m) in a.methods.iter().enumerate() {
            let f = self.fns[&(d, k as u32)];
            self.function(f, &m.func, Some(Key::This));
            methods.push((m.name.text.clone(), f));
        }
        let td = &mut self.out.types[t.index()];
        td.fields = fields;
        td.methods = methods;
    }

    fn ui(&mut self, d: Def, u: &'c hir::Ui, name: &str) {
        let id = self.uis[&d];
        let m = self.m();
        let params = u
            .params
            .iter()
            .map(|p| {
                let pname = m.local(p.local).name.text.clone();
                let default = p.default.map(|e| {
                    let f = self.reserve(format!("{name}.{pname} default"));
                    self.body(f, Vec::new(), false, false, |l| l.expr(e));
                    f
                });
                Param {
                    name: pname,
                    default,
                    bind: p.bind,
                    shape: Shape::Any,
                }
            })
            .collect();
        let this = || {
            vec![(
                Some(Key::This),
                Param {
                    name: "self".into(),
                    default: None,
                    bind: false,
                    shape: Shape::Any,
                },
            )]
        };
        let mut members = Vec::new();
        let (mut view, mut on, mut start, mut canvas) = (None, Vec::new(), None, None);
        let mut watches = Vec::new();
        for (k, mem) in u.members.iter().enumerate() {
            let member = match &mem.kind {
                hir::MemberKind::State {
                    stored,
                    secure,
                    name: n,
                    value,
                    ..
                } => {
                    let init = value.map(|v| {
                        let f = self.reserve(format!("{name}.{} init", n.text));
                        self.body(f, this(), false, false, |l| l.expr(v));
                        f
                    });
                    let ty = value
                        .and_then(|v| self.c.expr_tys.get(&(self.file, v)))
                        .map(|t| self.c.show(t))
                        .unwrap_or_default();
                    UiMember::State {
                        name: n.text.clone(),
                        ty,
                        stored: *stored,
                        secure: *secure,
                        init,
                    }
                }
                hir::MemberKind::Derived { name: n, value, .. } => {
                    let f = self.reserve(format!("{name}.{}", n.text));
                    self.locate(f, d.file, n.span);
                    let v = *value;
                    self.body(f, this(), false, false, |l| l.opt_expr(v));
                    UiMember::Derived {
                        name: n.text.clone(),
                        compute: f,
                    }
                }
                hir::MemberKind::Let { name: n, value, .. } => {
                    let f = self.reserve(format!("{name}.{}", n.text));
                    self.locate(f, d.file, n.span);
                    let v = *value;
                    self.body(f, this(), false, false, |l| l.opt_expr(v));
                    UiMember::Let {
                        name: n.text.clone(),
                        init: f,
                    }
                }
                hir::MemberKind::Fn(method) => {
                    let f = self.fns[&(d, k as u32)];
                    self.function(f, &method.func, Some(Key::This));
                    UiMember::Fn {
                        name: method.name.text.clone(),
                        func: f,
                    }
                }
                hir::MemberKind::View(e) => {
                    let f = self.reserve(format!("{name}.view"));
                    let e = *e;
                    self.locate(f, d.file, self.expr_span(d.file, e));
                    self.body(f, this(), false, true, |l| l.expr(e));
                    view = Some(f);
                    UiMember::Other
                }
                hir::MemberKind::On {
                    event,
                    params,
                    body,
                } => {
                    let f = self.reserve(format!("{name}.on {}", event.text));
                    self.locate(f, d.file, event.span);
                    let mut ps = this();
                    for p in params {
                        ps.push((
                            Some(Key::Local(self.file, *p)),
                            Param {
                                name: m.local(*p).name.text.clone(),
                                default: None,
                                bind: false,
                                shape: Shape::Any,
                            },
                        ));
                    }
                    let body = *body;
                    self.body(f, ps, true, false, |l| l.expr(body));
                    on.push((event.text.clone(), f));
                    UiMember::Other
                }
                hir::MemberKind::Change {
                    event,
                    values,
                    body,
                } => {
                    let n = watches.len();
                    let mut reads = Vec::new();
                    for (j, v) in values.iter().enumerate() {
                        let f = self.reserve(format!("{name}.on change {n}.{j}"));
                        let v = *v;
                        self.locate(f, d.file, self.expr_span(d.file, v));
                        self.body(f, this(), false, false, |l| l.expr(v));
                        reads.push(f);
                    }
                    let f = self.reserve(format!("{name}.on change {n}"));
                    self.locate(f, d.file, event.span);
                    let body = *body;
                    self.body(f, this(), true, false, |l| l.expr(body));
                    watches.push(Watch {
                        values: reads,
                        handler: f,
                    });
                    UiMember::Other
                }
                hir::MemberKind::Start(r) => {
                    let f = self.reserve(format!("{name}.start"));
                    self.body(f, this(), false, false, |l| l.screen(r));
                    start = Some(f);
                    UiMember::Other
                }
                hir::MemberKind::Canvas(args) => {
                    let f = self.reserve(format!("{name}.canvas"));
                    self.body(f, this(), false, false, |l| {
                        // In `stage.canvas`'s order (std/core.twl).
                        let order = ["width", "height", "fit", "tick"];
                        let mut by_pos: Vec<Option<Expr>> = vec![None, None, None, None];
                        for (i, a) in args.iter().enumerate() {
                            let at = match &a.name {
                                Some(n) => order.iter().position(|o| *o == n.text),
                                None => Some(i),
                            };
                            if let Some(at) = at.filter(|at| *at < order.len()) {
                                by_pos[at] = Some(l.expr(a.value));
                            }
                        }
                        Expr::Call {
                            callee: Callee::Builtin("stage".into(), "canvas".into()),
                            args: by_pos,
                            extra: Vec::new(),
                        }
                    });
                    canvas = Some(f);
                    UiMember::Other
                }
                hir::MemberKind::Missing => UiMember::Other,
            };
            members.push(member);
        }
        let ud = &mut self.out.uis[id.index()];
        ud.params = params;
        ud.members = members;
        ud.view = view;
        ud.on = on;
        ud.watches = watches;
        ud.start = start;
        ud.canvas = canvas;
    }

    fn function(&mut self, f: FnId, func: &'c hir::Function, this: Option<Key>) {
        let m = self.m();
        let fname = self.out.fns[f.index()].name.clone();
        let mut params = Vec::new();
        if let Some(k) = this {
            params.push((
                Some(k),
                Param {
                    name: "self".into(),
                    default: None,
                    bind: false,
                    shape: Shape::Any,
                },
            ));
        }
        for p in &func.params {
            let pname = m.local(p.local).name.text.clone();
            let default = p.default.map(|e| {
                let id = self.reserve(format!("{fname}.{pname} default"));
                self.body(id, Vec::new(), false, false, |l| l.expr(e));
                id
            });
            params.push((
                Some(Key::Local(self.file, p.local)),
                Param {
                    name: pname,
                    default,
                    bind: p.bind,
                    shape: self.local_shape(self.file, p.local),
                },
            ));
        }
        let body = func.body;
        self.body(f, params, func.is_async, false, |l| l.opt_expr(body));
    }

    /// Lower a function body into `f`.
    fn body(
        &mut self,
        f: FnId,
        params: Vec<(Option<Key>, Param)>,
        is_async: bool,
        builder: bool,
        lower: impl FnOnce(&mut Self) -> Expr,
    ) {
        let mut cx = FnCx {
            locals: Vec::new(),
            map: HashMap::new(),
            captures: Vec::new(),
            n_params: params.len() as u32,
            builder,
            body_slots: Vec::new(),
        };
        let mut ps = Vec::new();
        for (i, (k, p)) in params.into_iter().enumerate() {
            cx.locals.push(LocalInfo {
                name: p.name.clone(),
                boxed: false,
            });
            if let Some(k) = k {
                cx.map.insert(k, i as Slot);
            }
            ps.push(p);
        }
        self.stack.push(cx);
        let body = lower(self);
        let cx = self.stack.pop().expect("pushed above");
        let (locals, body, captures) = finish(cx, body);
        assert!(captures.is_empty(), "a top-level function captures nothing");
        let func = &mut self.out.fns[f.index()];
        func.params = ps;
        func.locals = locals;
        func.is_async = is_async;
        func.body = body;
    }

    // ------------------------------------------------------------ locals

    fn cx(&mut self) -> &mut FnCx {
        self.stack.last_mut().expect("inside a function")
    }

    /// A slot for a value the lowering itself names (`x?.m()`'s `x`).
    fn temp_slot(&mut self, name: &str) -> Slot {
        let cx = self.cx();
        let s = cx.locals.len() as Slot;
        cx.locals.push(LocalInfo {
            name: name.into(),
            boxed: false,
        });
        cx.body_slots.push(s);
        s
    }

    fn declare_local(&mut self, l: LocalId) -> Slot {
        let name = self.m().local(l).name.text.clone();
        let key = Key::Local(self.file, l);
        let cx = self.cx();
        let s = cx.locals.len() as Slot;
        cx.locals.push(LocalInfo { name, boxed: false });
        cx.map.insert(key, s);
        cx.body_slots.push(s);
        s
    }

    /// The slot of `key` in the innermost function, capturing it through
    /// every closure in between.
    fn lookup(&mut self, key: Key) -> Option<Slot> {
        let depth = self.stack.len();
        let found = (0..depth)
            .rev()
            .find(|&i| self.stack[i].map.contains_key(&key))?;
        let mut slot = self.stack[found].map[&key];
        if depth - 1 > found {
            // A `var` shared with a closure lives in a box.
            if let Key::Local(f, l) = key
                && self.c.program.files[f.index()].module.local(l).mutable
            {
                self.stack[found].locals[slot as usize].boxed = true;
            }
        }
        // Capture slots share the box, so they read through it too.
        let outer = self.stack[found].locals[slot as usize].clone();
        for i in found + 1..depth {
            let cx = &mut self.stack[i];
            let s = cx.locals.len() as Slot;
            cx.locals.push(outer.clone());
            cx.captures.push((key, slot));
            cx.map.insert(key, s);
            slot = s;
        }
        Some(slot)
    }

    fn this(&mut self) -> Expr {
        match self.lookup(Key::This) {
            Some(s) => Expr::Local(s),
            None => Expr::Trap("`self` used outside a member".into()),
        }
    }

    fn local(&mut self, l: LocalId) -> Expr {
        let Some(s) = self.lookup(Key::Local(self.file, l)) else {
            return Expr::Trap(format!("unknown local `{}`", self.m().local(l).name.text));
        };
        if self.m().local(l).binding {
            Expr::Deref(Box::new(Expr::Local(s)))
        } else {
            Expr::Local(s)
        }
    }

    // ------------------------------------------------------------ expressions

    fn opt_expr(&mut self, e: Option<ExprId>) -> Expr {
        match e {
            Some(e) => self.expr(e),
            None => Expr::Trap("missing".into()),
        }
    }

    fn with_builder<T>(&mut self, on: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let was = std::mem::replace(&mut self.cx().builder, on);
        let out = f(self);
        self.cx().builder = was;
        out
    }

    fn expr(&mut self, e: ExprId) -> Expr {
        if std::mem::take(&mut self.shown) {
            return self.words(e);
        }
        self.expr_plain(e)
    }

    /// Words a view shows (ADR-024): text written here is a template
    /// looked up by how it's written; any other text is looked up as it
    /// is when shown.
    fn words(&mut self, e: ExprId) -> Expr {
        let m = self.m();
        match m.expr(e) {
            hir::Expr::Str(parts) => {
                let (key, mut vals) = self.template(parts);
                vals.insert(0, Expr::Lit(Lit::Str(key)));
                i18n_call("text", vals)
            }
            hir::Expr::If { else_: Some(_), .. }
            | hir::Expr::Match { .. }
            | hir::Expr::Block(_) => {
                self.tails = true;
                self.expr_plain(e)
            }
            hir::Expr::Literal(_) => self.expr_plain(e),
            _ if self.words_in(e) == Some(WordsIn::Plural) => self.expr_plain(e),
            _ => {
                let x = self.expr_plain(e);
                i18n_call("shown", vec![x])
            }
        }
    }

    /// `"Send to {name}"` as its key, as written between the quotes (`{`
    /// and `}` in the text itself as `\{` and `\}`), and the values of
    /// its holes in order.
    fn template(&mut self, parts: &[hir::StrPart]) -> (String, Vec<Expr>) {
        let key = self.key(parts);
        let mut vals = Vec::new();
        for p in parts {
            if let hir::StrPart::Expr(x) = p {
                vals.push(self.with_builder(false, |l| l.expr(*x)));
            }
        }
        (key, vals)
    }

    /// The key of text with holes: as written between the quotes.
    fn key(&self, parts: &[hir::StrPart]) -> String {
        let mut key = String::new();
        for p in parts {
            match p {
                hir::StrPart::Text(t) => {
                    for c in t.chars() {
                        if c == '{' || c == '}' {
                            key.push('\\');
                        }
                        key.push(c);
                    }
                }
                hir::StrPart::Expr(x) => {
                    let span = self.expr_span(self.file, *x);
                    let text = &self.c.program.files[self.file.index()].text;
                    key.push('{');
                    key.push_str(
                        text.get(span.start as usize..span.end as usize)
                            .unwrap_or("")
                            .trim(),
                    );
                    key.push('}');
                }
            }
        }
        key
    }

    /// A form of `plural(...)`: `[key, hole values...]`, or `[text]` for
    /// text that isn't written there.
    fn plural_form(&mut self, e: ExprId) -> Expr {
        let m = self.m();
        match m.expr(e) {
            hir::Expr::Str(parts) => {
                let (key, mut vals) = self.template(parts);
                vals.insert(0, Expr::Lit(Lit::Str(key)));
                Expr::List(vals)
            }
            hir::Expr::Literal(hir::Literal::None) => Expr::Lit(Lit::None),
            _ => {
                let x = self.expr(e);
                Expr::List(vec![x])
            }
        }
    }

    /// What the call `e` does with words, if it's a call.
    fn words_in(&self, e: ExprId) -> Option<WordsIn<'static>> {
        let m = self.m();
        let hir::Expr::Call { callee, .. } = m.expr(e) else {
            return None;
        };
        Some(match m.expr(*callee) {
            hir::Expr::Name {
                res: Res::Builtin(b),
                ..
            } => {
                if b.is_view() && self.ty(e).is_some_and(|t| self.is_std(t, "View")) {
                    WordsIn::View(b.name)
                } else if b.kind == twila_hir::prelude::BuiltinKind::Function && b.name == "plural"
                {
                    WordsIn::Plural
                } else if b.kind == twila_hir::prelude::BuiltinKind::Function
                    && matches!(b.name, "toast" | "confirm")
                {
                    WordsIn::Toast
                } else {
                    WordsIn::Other
                }
            }
            _ => WordsIn::Other,
        })
    }

    fn expr_plain(&mut self, e: ExprId) -> Expr {
        let m = self.m();
        match m.expr(e) {
            hir::Expr::Missing => Expr::Trap("this code didn't parse".into()),
            hir::Expr::Literal(lit) => Expr::Lit(self.lit(lit, e)),
            hir::Expr::Str(parts) => {
                if let [hir::StrPart::Text(t)] = parts.as_slice() {
                    return Expr::Lit(Lit::Str(t.clone()));
                }
                if parts.is_empty() {
                    return Expr::Lit(Lit::Str(String::new()));
                }
                if self.words {
                    let key = self.key(parts);
                    self.out.templates.push(key);
                }
                Expr::Concat(
                    parts
                        .iter()
                        .map(|p| match p {
                            hir::StrPart::Text(t) => Expr::Lit(Lit::Str(t.clone())),
                            hir::StrPart::Expr(x) => self.expr(*x),
                        })
                        .collect(),
                )
            }
            hir::Expr::Name { name, res } => self.name(&name.text, res),
            hir::Expr::SelfRef => self.this(),
            hir::Expr::AppRef => Expr::App,
            hir::Expr::Field {
                base,
                name,
                optional,
            } => self.field(*base, &name.text, *optional),
            hir::Expr::ImplicitMember(name) => self.implicit(e, &name.text, Vec::new()),
            hir::Expr::Call {
                callee,
                args,
                trailing,
                ..
            } => self.call(e, *callee, args, *trailing),
            hir::Expr::Index { base, index } => {
                Expr::Index(Box::new(self.expr(*base)), Box::new(self.expr(*index)))
            }
            hir::Expr::Binary { op, lhs, rhs } => Expr::Binary(
                bin(*op),
                Box::new(self.with_builder(false, |l| l.expr(*lhs))),
                Box::new(self.with_builder(false, |l| l.expr(*rhs))),
            ),
            hir::Expr::Range {
                lhs,
                rhs,
                inclusive,
            } => Expr::Range {
                lo: Box::new(self.expr(*lhs)),
                hi: Box::new(self.expr(*rhs)),
                inclusive: *inclusive,
            },
            hir::Expr::Unary { op, expr } => Expr::Unary(
                match op {
                    hir::UnOp::Neg => UnOp::Neg,
                    hir::UnOp::Not => UnOp::Not,
                },
                Box::new(self.expr(*expr)),
            ),
            hir::Expr::Try(x) => Expr::Try(Box::new(self.expr(*x))),
            hir::Expr::Await(x) => {
                let inner = match (self.expr(*x), m.expr(*x)) {
                    (Expr::Nav(Nav::Go, ops), hir::Expr::Go(..)) => Expr::Nav(Nav::GoWait, ops),
                    (inner, _) => inner,
                };
                Expr::Await(Box::new(inner))
            }
            hir::Expr::Catch {
                expr,
                binding,
                handler,
            } => {
                let x = self.expr(*expr);
                let slot = binding.map(|b| self.declare_local(b));
                let h = self.with_builder(false, |l| l.expr(*handler));
                Expr::Catch {
                    expr: Box::new(x),
                    slot,
                    handler: Box::new(h),
                }
            }
            hir::Expr::Closure { params, body, .. } => self.closure(e, params, *body),
            hir::Expr::Block(stmts) => {
                let tails = std::mem::take(&mut self.tails);
                self.block(stmts, tails)
            }
            hir::Expr::If { cond, then, else_ } => {
                let tails = std::mem::take(&mut self.tails);
                let builder = self.cx().builder;
                let otherwise = |l: &mut Self| match else_ {
                    Some(x) => {
                        l.shown = tails;
                        l.expr(*x)
                    }
                    None if builder => Expr::Views(Vec::new()),
                    None => Expr::unit(),
                };
                match cond {
                    Cond::Expr(c) => {
                        let c = self.with_builder(false, |l| l.expr(*c));
                        self.shown = tails;
                        let t = self.expr(*then);
                        let f = otherwise(self);
                        Expr::If(Box::new(c), Box::new(t), Box::new(f))
                    }
                    Cond::Let { local, value } => {
                        let v = self.with_builder(false, |l| l.expr(*value));
                        let s = self.declare_local(*local);
                        self.shown = tails;
                        let t = self.expr(*then);
                        let f = otherwise(self);
                        Expr::IfLet(s, Box::new(v), Box::new(t), Box::new(f))
                    }
                }
            }
            hir::Expr::Match { scrutinee, arms } => {
                let tails = std::mem::take(&mut self.tails);
                self.match_(*scrutinee, arms, tails)
            }
            hir::Expr::List(items) => {
                let list = Expr::List(items.iter().map(|x| self.expr(*x)).collect());
                // `[1, 1, 2]` where a `Set` goes: a set of two.
                if self.is_set(e) {
                    Expr::Call {
                        callee: Callee::Method("toSet".into()),
                        args: vec![Some(list)],
                        extra: Vec::new(),
                    }
                } else {
                    list
                }
            }
            hir::Expr::Map(kv) => Expr::Map(
                kv.iter()
                    .map(|(k, v)| (self.expr(*k), self.expr(*v)))
                    .collect(),
            ),
            hir::Expr::Point(x, y) => Expr::Point(Box::new(self.expr(*x)), Box::new(self.expr(*y))),
            hir::Expr::Binding(p) => Expr::Binding(self.place(*p)),
            hir::Expr::Background(body) => {
                let f = self.reserve("background".into());
                let body = *body;
                let caps = self.closure_body(f, Vec::new(), false, false, |l| l.expr(body));
                Expr::Background(Box::new(Expr::Closure(f, caps)))
            }
            hir::Expr::Fail(args) => Expr::Fail(args.iter().map(|a| self.expr(a.value)).collect()),
            hir::Expr::Let { local, value, .. } => {
                let v = match value {
                    Some(v) => self.with_builder(false, |l| l.expr(*v)),
                    None => Expr::Trap("missing".into()),
                };
                let s = self.declare_local(*local);
                Expr::Let(s, Box::new(v))
            }
            hir::Expr::Assign { op, target, value } => {
                let p = self.place(*target);
                let v = self.with_builder(false, |l| l.expr(*value));
                Expr::Assign(
                    p,
                    match op {
                        hir::AssignOp::Set => AssignOp::Set,
                        hir::AssignOp::Add => AssignOp::Add,
                        hir::AssignOp::Sub => AssignOp::Sub,
                        hir::AssignOp::Mul => AssignOp::Mul,
                        hir::AssignOp::Div => AssignOp::Div,
                    },
                    Box::new(v),
                )
            }
            hir::Expr::For {
                local,
                second,
                iter,
                body,
            } => self.for_(*local, *second, *iter, *body, false),
            hir::Expr::While { cond, body } => {
                Expr::While(Box::new(self.expr(*cond)), Box::new(self.expr(*body)))
            }
            hir::Expr::Break => Expr::Break,
            hir::Expr::Continue => Expr::Continue,
            // The function gives back the error as its failure.
            hir::Expr::Throw(v) => Expr::Return(Box::new(Expr::Call {
                callee: Callee::Builtin("error".into(), "throw".into()),
                args: vec![Some(self.expr(*v))],
                extra: Vec::new(),
            })),
            hir::Expr::Return(v) => Expr::Return(Box::new(match v {
                Some(v) => self.expr(*v),
                None => Expr::unit(),
            })),
            hir::Expr::Go(r, how) => {
                let mut ops = vec![self.screen(r)];
                ops.extend(how.map(|h| self.expr(h)));
                Expr::Nav(Nav::Go, ops)
            }
            hir::Expr::Replace(r) => Expr::Nav(Nav::Replace, vec![self.screen(r)]),
            hir::Expr::Back(None) => Expr::Nav(Nav::Back, Vec::new()),
            hir::Expr::BackWith(v) => Expr::Nav(Nav::Back, vec![self.expr(*v)]),
            hir::Expr::Back(Some(r)) => match &r.res {
                Res::Item(f, i) => match self.uis.get(&Def { file: *f, item: *i }) {
                    Some(u) => Expr::BackTo(*u),
                    None => Expr::Trap("`back to` needs a screen".into()),
                },
                _ => Expr::Trap("`back to` needs a screen".into()),
            },
            hir::Expr::Draw(x) => Expr::Draw(Box::new(self.expr(*x))),
        }
    }

    fn lit(&self, lit: &hir::Literal, e: ExprId) -> Lit {
        let float = self.ty(e).is_some_and(|t| self.is_std(t, "Float"));
        match lit {
            hir::Literal::Int(s) => {
                let s = s.replace('_', "");
                if float {
                    Lit::Float(s.parse().unwrap_or(0.0))
                } else {
                    let n = if let Some(h) = s.strip_prefix("0x") {
                        i64::from_str_radix(h, 16)
                    } else if let Some(b) = s.strip_prefix("0b") {
                        i64::from_str_radix(b, 2)
                    } else {
                        s.parse()
                    };
                    n.map(Lit::Int).unwrap_or(Lit::Int(i64::MAX))
                }
            }
            hir::Literal::Float(s) => Lit::Float(s.replace('_', "").parse().unwrap_or(0.0)),
            hir::Literal::Bool(b) => Lit::Bool(*b),
            hir::Literal::None => Lit::None,
            hir::Literal::Color(c) => Lit::Color(c.clone()),
        }
    }

    fn local_shape(&self, file: FileId, l: hir::LocalId) -> Shape {
        (self.c.local_tys.get(&(file, l))).map_or(Shape::Any, |t| self.shape(t))
    }

    /// `t` is the built-in type called `name` (or an optional of one).
    fn declared_shape(&self, file: FileId, t: Option<hir::TypeId>) -> Shape {
        t.and_then(|t| self.c.type_tys.get(&(file, t)))
            .map_or(Shape::Any, |t| self.shape(t))
    }

    /// What decoding JSON into `t` means.
    fn shape(&self, t: &Ty) -> Shape {
        match t {
            Ty::Optional(t) => Shape::Optional(Box::new(self.shape(t))),
            Ty::Named(d, args) if d.file == self.c.std => {
                let arg = |i: usize| Box::new(args.get(i).map_or(Shape::Any, |a| self.shape(a)));
                match self.def_name(*d) {
                    "Int" => Shape::Int,
                    "Float" => Shape::Float,
                    "Bool" => Shape::Bool,
                    "String" => Shape::Str,
                    "Id" => Shape::Id,
                    "Date" => Shape::Date,
                    "Duration" => Shape::Duration,
                    "Money" => Shape::Money,
                    "List" => Shape::List(arg(0)),
                    "Set" => Shape::Set(arg(0)),
                    "Map" => Shape::Map(arg(1)),
                    "Location" => Shape::Location,
                    _ if matches!(
                        &self.item(*d).kind,
                        ItemKind::Adt(a) if a.kind == hir::AdtKind::Enum
                    ) =>
                    {
                        Shape::Token
                    }
                    _ => Shape::Any,
                }
            }
            Ty::Named(d, _) => self.types.get(d).map_or(Shape::Any, |t| Shape::Type(*t)),
            _ => Shape::Any,
        }
    }

    /// What a built-in module's native reply is decoded into: as
    /// [`Self::shape`], but a built-in interface of plain fields
    /// (`Purchase`, `Transaction`) is filled in field by field, so its
    /// dates are dates and its enums cases (ADR-036).
    fn reply_shape(&self, t: &Ty) -> Shape {
        match t {
            Ty::Optional(t) => Shape::Optional(Box::new(self.reply_shape(t))),
            Ty::Named(d, args) if d.file == self.c.std => {
                match (self.def_name(*d), &self.item(*d).kind) {
                    ("List", _) => Shape::List(Box::new(
                        args.first().map_or(Shape::Any, |a| self.reply_shape(a)),
                    )),
                    (_, ItemKind::Interface(i))
                        if i.generics.is_empty() && i.fns.is_empty() && !i.fields.is_empty() =>
                    {
                        Shape::Fields(
                            i.fields
                                .iter()
                                .map(|f| {
                                    let shape =
                                        f.ty.and_then(|t| self.c.type_tys.get(&(d.file, t)))
                                            .map_or(Shape::Any, |t| self.reply_shape(t));
                                    (f.name.text.clone(), shape)
                                })
                                .collect(),
                        )
                    }
                    _ => self.shape(t),
                }
            }
            _ => self.shape(t),
        }
    }

    fn is_std(&self, t: &Ty, name: &str) -> bool {
        match t {
            Ty::Named(d, _) => d.file == self.c.std && self.def_name(*d) == name,
            Ty::Optional(t) => self.is_std(t, name),
            _ => false,
        }
    }

    fn def_name(&self, d: Def) -> &'c str {
        self.item(d)
            .name
            .as_ref()
            .map(|n| n.text.as_str())
            .unwrap_or("")
    }

    fn name(&mut self, text: &str, res: &Res) -> Expr {
        match res {
            Res::Local(l) => self.local(*l),
            Res::Item(f, i) => {
                let d = Def { file: *f, item: *i };
                if let Some(f) = self.fns.get(&(d, TOP)) {
                    Expr::FnRef(*f)
                } else if let Some(c) = self.consts.get(&d) {
                    Expr::Const(*c)
                } else {
                    Expr::Trap(format!("`{text}` isn't a value"))
                }
            }
            Res::UiMember(f, i, r) => {
                let d = Def { file: *f, item: *i };
                let this = self.this();
                match r {
                    MemberRef::Param(k) => {
                        let bind = match &self.item(d).kind {
                            ItemKind::Ui(u) => u.params.get(*k as usize).is_some_and(|p| p.bind),
                            _ => false,
                        };
                        let v = Expr::UiParam(Box::new(this), *k);
                        if bind { Expr::Deref(Box::new(v)) } else { v }
                    }
                    MemberRef::Member(k) => match self.fns.get(&(d, *k)) {
                        Some(f) => Expr::Bound(*f, Box::new(this)),
                        None => Expr::Member(Box::new(this), *k),
                    },
                }
            }
            Res::AdtMember(f, i, n) => {
                let d = Def { file: *f, item: *i };
                let this = self.this();
                let ItemKind::Adt(a) = &self.item(d).kind else {
                    return Expr::Trap(format!("`{text}`"));
                };
                if let Some(k) = a.methods.iter().position(|m| m.name.text == *n) {
                    return Expr::Bound(self.fns[&(d, k as u32)], Box::new(this));
                }
                if let Some(k) = a.cases.iter().position(|c| c.name.text == *n) {
                    return Expr::Case(self.types[&d], k as u32, Vec::new());
                }
                Expr::Field {
                    base: Box::new(this),
                    name: n.clone(),
                    optional: false,
                }
            }
            Res::Builtin(b) => Expr::Global(b.name.to_string()),
            Res::Module(m) => Expr::Global(m.to_string()),
            Res::Generic(_) | Res::Error => Expr::Trap(format!("`{text}` isn't a value")),
        }
    }

    fn field(&mut self, base: ExprId, name: &str, optional: bool) -> Expr {
        let m = self.m();
        match m.expr(base) {
            hir::Expr::AppRef => {
                if self.out.app.is_none() {
                    return Expr::Trap("there's no app".into());
                }
                match self.app_member(name) {
                    Some(k) => Expr::Member(Box::new(Expr::App), k),
                    None => Expr::Trap(format!("the app has no `{name}`")),
                }
            }
            // `env.apiBase`: the value for the environment built for.
            hir::Expr::Name {
                res: Res::Module("env"),
                ..
            } => Expr::Call {
                callee: Callee::Builtin("env".into(), name.into()),
                args: Vec::new(),
                extra: Vec::new(),
            },
            hir::Expr::Name {
                res: Res::Module(md),
                ..
            } => Expr::BuiltinFn(md.to_string(), name.into()),
            // `Payee.all`, `Payee.count`, `Payee.isEmpty` (ADR-027).
            _ if self.stored_table(base).is_some() => {
                let t = self.stored_table(base).expect("checked above");
                Expr::Call {
                    callee: Callee::Builtin("table".into(), name.into()),
                    args: vec![Some(Expr::Lit(Lit::Int(t.0 as i64)))],
                    extra: Vec::new(),
                }
            }
            hir::Expr::Name {
                res: Res::Builtin(b),
                ..
            } if b.is_type() => Expr::Call {
                callee: Callee::Builtin(b.name.to_lowercase(), name.into()),
                args: Vec::new(),
                extra: Vec::new(),
            },
            hir::Expr::Name {
                res: Res::Item(f, i),
                ..
            } if self.case_of(Def { file: *f, item: *i }, name).is_some() => {
                let (t, k) = self
                    .case_of(Def { file: *f, item: *i }, name)
                    .expect("checked above");
                Expr::Case(t, k, Vec::new())
            }
            _ => Expr::Field {
                base: Box::new(self.with_builder(false, |l| l.expr(base))),
                name: name.into(),
                optional,
            },
        }
    }

    /// The table `e` names, if it's a `stored entity`'s name (ADR-027).
    fn stored_table(&self, e: ExprId) -> Option<TypeId> {
        let hir::Expr::Name {
            res: Res::Item(f, i),
            ..
        } = self.m().expr(e)
        else {
            return None;
        };
        let d = Def { file: *f, item: *i };
        match &self.item(d).kind {
            ItemKind::Adt(a) if a.stored => self.types.get(&d).copied(),
            _ => None,
        }
    }

    /// `Payee.filter { ... }`: a `table` built-in with the table first.
    /// A test of a record (`filter`, `find`, `count`, `removeWhere`) also
    /// gets the conditions SQLite can check first (see [`Lower::plan`]).
    fn table_call(
        &mut self,
        e: ExprId,
        t: TypeId,
        name: &str,
        mut args: Vec<Option<Expr>>,
        extra: Vec<(String, Expr)>,
    ) -> Expr {
        args.insert(0, Some(Expr::Lit(Lit::Int(t.0 as i64))));
        if matches!(name, "filter" | "find" | "count" | "removeWhere") {
            let test = self
                .c
                .call_args
                .get(&(self.file, e))
                .and_then(|ca| ca.given.first().copied().flatten());
            let conds = test.map(|x| self.plan(t, x)).unwrap_or_default();
            args.push(Some(Expr::List(conds)));
        }
        Expr::Call {
            callee: Callee::Builtin("table".into(), name.into()),
            args,
            extra,
        }
    }

    /// The parts of a test like `{ it.name == q && it.age > 3 }` that
    /// compare an `indexed` field with a value that doesn't depend on the
    /// record: `[field, op, value]` each, the value worked out here, where
    /// the query is made. SQLite narrows the rows with them; the test
    /// itself still decides, so what isn't here is checked in memory.
    fn plan(&mut self, t: TypeId, test: ExprId) -> Vec<Expr> {
        let m = self.m();
        let hir::Expr::Closure { params, body, .. } = m.expr(test) else {
            return Vec::new();
        };
        let [it] = params[..] else {
            return Vec::new();
        };
        let mut body = *body;
        while let hir::Expr::Block(stmts) = m.expr(body)
            && let [one] = stmts[..]
        {
            body = one;
        }
        let mut out = Vec::new();
        self.conds(t, it, body, &mut out);
        out
    }

    fn conds(&mut self, t: TypeId, it: LocalId, e: ExprId, out: &mut Vec<Expr>) {
        let m = self.m();
        let cond = |field: String, op: &str, value: Expr| {
            Expr::List(vec![
                Expr::Lit(Lit::Str(field)),
                Expr::Lit(Lit::Str(op.into())),
                value,
            ])
        };
        match m.expr(e) {
            hir::Expr::Binary {
                op: hir::BinOp::And,
                lhs,
                rhs,
            } => {
                self.conds(t, it, *lhs, out);
                self.conds(t, it, *rhs, out);
            }
            hir::Expr::Binary { op, lhs, rhs } => {
                let ops = match op {
                    hir::BinOp::Eq => ("==", "=="),
                    hir::BinOp::Ne => ("!=", "!="),
                    hir::BinOp::Lt => ("<", ">"),
                    hir::BinOp::Le => ("<=", ">="),
                    hir::BinOp::Gt => (">", "<"),
                    hir::BinOp::Ge => (">=", "<="),
                    _ => return,
                };
                let (field, value, op) =
                    match (self.key_field(t, it, *lhs), self.key_field(t, it, *rhs)) {
                        (Some(f), None) => (f, *rhs, ops.0),
                        (None, Some(f)) => (f, *lhs, ops.1),
                        _ => return,
                    };
                if self.pure(it, value) {
                    let v = self.with_builder(false, |l| l.expr(value));
                    out.push(cond(field, op, v));
                }
            }
            // `it.name.contains(q)`, `it.name.startsWith(q)`
            hir::Expr::Call {
                callee,
                args,
                trailing: None,
                ..
            } if args.len() == 1 => {
                let hir::Expr::Field {
                    base,
                    name,
                    optional: false,
                } = m.expr(*callee)
                else {
                    return;
                };
                let op = name.text.as_str();
                if !matches!(op, "contains" | "startsWith")
                    || !self.ty(*base).is_some_and(|b| self.is_std(b, "String"))
                {
                    return;
                }
                if let Some(f) = self.key_field(t, it, *base)
                    && self.pure(it, args[0].value)
                {
                    let v = self.with_builder(false, |l| l.expr(args[0].value));
                    out.push(cond(f, op, v));
                }
            }
            // `it.favourite`, `!it.favourite`
            hir::Expr::Unary {
                op: hir::UnOp::Not,
                expr,
            } => {
                if let Some(f) = self.key_field(t, it, *expr) {
                    out.push(cond(f, "==", Expr::Lit(Lit::Bool(false))));
                }
            }
            hir::Expr::Field { .. } => {
                if let Some(f) = self.key_field(t, it, e)
                    && self.ty(e).is_some_and(|b| self.is_std(b, "Bool"))
                {
                    out.push(cond(f, "==", Expr::Lit(Lit::Bool(true))));
                }
            }
            _ => {}
        }
    }

    /// `it.name`, where `name` is an `indexed` field of table `t`.
    fn key_field(&self, t: TypeId, it: LocalId, e: ExprId) -> Option<String> {
        let hir::Expr::Field {
            base,
            name,
            optional: false,
        } = self.m().expr(e)
        else {
            return None;
        };
        let hir::Expr::Name {
            res: Res::Local(l), ..
        } = self.m().expr(*base)
        else {
            return None;
        };
        let f = self.out.ty(t).fields.iter().find(|f| f.name == name.text)?;
        (*l == it && f.indexed).then(|| f.name.clone())
    }

    /// `e` gives the same value wherever it's worked out, and doesn't
    /// read the record: a literal, a name, a field, a case.
    fn pure(&self, it: LocalId, e: ExprId) -> bool {
        let m = self.m();
        match m.expr(e) {
            hir::Expr::Literal(_) | hir::Expr::ImplicitMember(_) => true,
            hir::Expr::Str(parts) => parts.iter().all(|p| match p {
                hir::StrPart::Text(_) => true,
                hir::StrPart::Expr(x) => self.pure(it, *x),
            }),
            hir::Expr::Name { res, .. } => match res {
                Res::Local(l) => *l != it,
                Res::UiMember(_, _, MemberRef::Param(_)) => true,
                Res::UiMember(f, i, MemberRef::Member(k)) => {
                    !self.fns.contains_key(&(Def { file: *f, item: *i }, *k))
                }
                Res::Item(..) => true,
                _ => false,
            },
            hir::Expr::Field { base, .. } => {
                matches!(m.expr(*base), hir::Expr::AppRef) || self.pure(it, *base)
            }
            hir::Expr::Unary {
                op: hir::UnOp::Neg,
                expr,
            } => self.pure(it, *expr),
            _ => false,
        }
    }

    fn case_of(&self, d: Def, name: &str) -> Option<(TypeId, u32)> {
        let t = *self.types.get(&d)?;
        let k = self.out.ty(t).cases.iter().position(|c| c.name == name)?;
        Some((t, k as u32))
    }

    /// The user enum a type names, if it is one.
    fn enum_ty(&self, t: &Ty) -> Option<TypeId> {
        match t {
            Ty::Named(d, _) => self
                .types
                .get(d)
                .copied()
                .filter(|t| self.out.ty(*t).kind == TypeKind::Enum),
            Ty::Optional(t) => self.enum_ty(t),
            _ => None,
        }
    }

    /// `.name` where the type of `e` says what it means.
    fn implicit(&mut self, e: ExprId, name: &str, args: Vec<Expr>) -> Expr {
        let Some(t) = self.ty(e) else {
            return Expr::Token(name.into());
        };
        if matches!(t, Ty::Fn(_)) {
            return Expr::KeyPath(name.into());
        }
        if let Some(t) = self.enum_ty(t)
            && let Some(k) = self.out.ty(t).cases.iter().position(|c| c.name == name)
        {
            return Expr::Case(t, k as u32, args);
        }
        // `padding: .gutter`: the theme's number, known now.
        if (self.is_std(t, "Float") || self.is_std(t, "Int"))
            && let Some(n) = twila_types::theme_number(&self.c.program, self.c.std, name)
        {
            return if self.is_std(t, "Int") {
                Expr::Lit(Lit::Int(n as i64))
            } else {
                Expr::Lit(Lit::Float(n))
            };
        }
        Expr::Token(name.into())
    }

    fn args(&mut self, e: ExprId) -> Option<(Vec<Option<Expr>>, Extra)> {
        let ca = self.c.call_args.get(&(self.file, e))?;
        let kind = self.words_in(e).unwrap_or(WordsIn::Other);
        let words = self.words;
        let args = self.with_builder(false, |l| {
            ca.given
                .iter()
                .zip(&ca.params)
                .map(|(g, p)| {
                    g.map(|x| match kind {
                        WordsIn::Plural if ["one", "other", "zero"].contains(&p.as_str()) => {
                            l.plural_form(x)
                        }
                        WordsIn::View(v) if words && shows(v, p) => {
                            l.shown = true;
                            l.expr(x)
                        }
                        WordsIn::Toast if words => {
                            l.shown = true;
                            l.expr(x)
                        }
                        _ => l.expr(x),
                    })
                })
                .collect::<Vec<_>>()
        });
        let extra = self.with_builder(false, |l| {
            ca.extras
                .iter()
                .map(|(n, x)| {
                    l.shown = words && shows("", n);
                    (n.clone(), l.expr(*x))
                })
                .collect()
        });
        Some((args, extra))
    }

    fn call(
        &mut self,
        e: ExprId,
        callee: ExprId,
        _args: &[hir::Arg],
        _trailing: Option<ExprId>,
    ) -> Expr {
        let m = self.m();
        let Some((mut args, extra)) = self.args(e) else {
            return Expr::Trap("this call didn't type-check".into());
        };
        let callee = match m.expr(callee) {
            hir::Expr::Name { name, res } => match res {
                Res::Item(f, i) => {
                    let d = Def { file: *f, item: *i };
                    if let Some(f) = self.fns.get(&(d, TOP)) {
                        Callee::Fn(*f)
                    } else if matches!(&self.item(d).kind, ItemKind::Extern(x) if x.component) {
                        // A native view (ADR-017): `+Stars`, never a built-in's kind.
                        let params = self.c.call_args[&(self.file, e)].params.clone();
                        Callee::View(format!("+{}", name.text), params)
                    } else if let Some(t) = self.types.get(&d) {
                        Callee::Ctor(*t)
                    } else if let Some(u) = self.uis.get(&d) {
                        Callee::Ui(*u)
                    } else {
                        Callee::Value(Box::new(self.name(&name.text, res)))
                    }
                }
                Res::UiMember(f, i, MemberRef::Member(k))
                    if self.fns.contains_key(&(Def { file: *f, item: *i }, *k)) =>
                {
                    let func = self.fns[&(Def { file: *f, item: *i }, *k)];
                    args.insert(0, Some(self.this()));
                    Callee::Fn(func)
                }
                Res::AdtMember(f, i, n) => {
                    let d = Def { file: *f, item: *i };
                    let ItemKind::Adt(a) = &self.item(d).kind else {
                        return Expr::Trap("not a type".into());
                    };
                    if let Some(k) = a.methods.iter().position(|m| m.name.text == *n) {
                        args.insert(0, Some(self.this()));
                        Callee::Fn(self.fns[&(d, k as u32)])
                    } else if let Some(k) = a.cases.iter().position(|c| c.name.text == *n) {
                        return Expr::Case(
                            self.types[&d],
                            k as u32,
                            args.into_iter().flatten().collect(),
                        );
                    } else {
                        Callee::Value(Box::new(self.name(&name.text, res)))
                    }
                }
                Res::Builtin(b) => {
                    if b.is_view() && self.ty(e).is_some_and(|t| self.is_std(t, "View")) {
                        let params = self.c.call_args[&(self.file, e)].params.clone();
                        Callee::View(b.name.into(), params)
                    } else if b.kind == twila_hir::prelude::BuiltinKind::Function {
                        Callee::Builtin("global".into(), b.name.into())
                    } else if let Some(md) = twila_hir::prelude::STD
                        .iter()
                        .find(|m| m.types.iter().any(|t| t.name == b.name))
                    {
                        Callee::Builtin(md.name.into(), b.name.into())
                    } else {
                        Callee::Builtin(b.name.to_lowercase(), "init".into())
                    }
                }
                _ => Callee::Value(Box::new(self.name(&name.text, res))),
            },
            hir::Expr::Field {
                base,
                name,
                optional,
            } => {
                let base = *base;
                if let Some(t) = self.stored_table(base) {
                    return self.table_call(e, t, &name.text, args, extra);
                }
                match m.expr(base) {
                    hir::Expr::AppRef if self.app_fn(&name.text).is_some() => {
                        args.insert(0, Some(Expr::App));
                        Callee::Fn(self.app_fn(&name.text).expect("checked above"))
                    }
                    hir::Expr::Name {
                        res: Res::Module(md),
                        ..
                    } => Callee::Builtin(md.to_string(), name.text.clone()),
                    // An app's own `extern module` (ADR-017).
                    hir::Expr::Name {
                        name: module,
                        res: Res::Item(f, i),
                    } if matches!(
                        &self.item(Def { file: *f, item: *i }).kind,
                        ItemKind::Extern(x) if !x.component
                    ) =>
                    {
                        Callee::Builtin(module.text.clone(), name.text.clone())
                    }
                    hir::Expr::Name {
                        res: Res::Builtin(b),
                        ..
                    } if b.is_type() => Callee::Builtin(b.name.to_lowercase(), name.text.clone()),
                    hir::Expr::Name {
                        res: Res::Item(f, i),
                        ..
                    } if self
                        .case_of(Def { file: *f, item: *i }, &name.text)
                        .is_some() =>
                    {
                        let (t, k) = self
                            .case_of(Def { file: *f, item: *i }, &name.text)
                            .expect("checked above");
                        return Expr::Case(t, k, args.into_iter().flatten().collect());
                    }
                    _ if MUTATING.contains(&name.text.as_str()) && self.is_collection(base) => {
                        let place = self.with_builder(false, |l| l.place(base));
                        // A `Set` can be held as a list (a `[...]` literal
                        // given where a Set goes): its type says which
                        // `insert` and `remove` these are.
                        let op = match name.text.as_str() {
                            "insert" if self.is_set(base) => "setInsert".to_string(),
                            "remove" if self.is_set(base) => "setRemove".to_string(),
                            n => n.to_string(),
                        };
                        return Expr::Mutate(place, op, args);
                    }
                    _ => {
                        let recv = self.with_builder(false, |l| l.expr(base));
                        // `user.with(name: "Ama")`: a new `User`, each field
                        // given or else the old one's.
                        if name.text == "with"
                            && let Some(Ty::Named(d, _)) = self.ty(base).cloned()
                            && let Some(t) = self.types.get(&d).copied()
                            && let ItemKind::Adt(a) = &self.item(d).kind
                            && a.kind == hir::AdtKind::Type
                            && !a.methods.iter().any(|m| m.name.text == "with")
                        {
                            let fields: Vec<String> =
                                a.fields.iter().map(|f| f.name.text.clone()).collect();
                            let old = self.temp_slot("with");
                            let args = fields
                                .iter()
                                .zip(args.into_iter().chain(std::iter::repeat(None)))
                                .map(|(f, a)| {
                                    Some(a.unwrap_or_else(|| Expr::Field {
                                        base: Box::new(Expr::Local(old)),
                                        name: f.clone(),
                                        optional: false,
                                    }))
                                })
                                .collect();
                            return Expr::Block(vec![
                                Expr::Let(old, Box::new(recv)),
                                Expr::Call {
                                    callee: Callee::Ctor(t),
                                    args,
                                    extra,
                                },
                            ]);
                        }
                        // `x?.m(a)`: `if let t = x { t.m(a) } else { none }`.
                        if *optional && self.has_method(base, &name.text) {
                            let t = self.temp_slot("?.");
                            args.insert(0, Some(Expr::Local(t)));
                            let call = Expr::Call {
                                callee: Callee::Method(name.text.clone()),
                                args,
                                extra,
                            };
                            return Expr::IfLet(
                                t,
                                Box::new(recv),
                                Box::new(call),
                                Box::new(Expr::Lit(Lit::None)),
                            );
                        }
                        if self.has_method(base, &name.text) {
                            args.insert(0, Some(recv));
                            if name.text == "json"
                                && self.ty(base).is_some_and(|t| {
                                    self.is_std(t, "Response") || self.is_std(t, "Message")
                                })
                            {
                                args.push(Some(self.decode_shape(e)));
                            }
                            // An empty list's sum is a `Float`'s zero when
                            // the sum is a `Float`: `0.0`, not `0`.
                            // A `Duration`'s is no time, and a `Money`'s
                            // a zero with no currency yet, which takes the
                            // currency of what it meets: `share - paid`.
                            if name.text == "sum" {
                                let zero = |module: &str, f: &str| Expr::Call {
                                    callee: Callee::Builtin(module.into(), f.into()),
                                    args: vec![Some(Expr::Lit(Lit::Float(0.0)))],
                                    extra: Vec::new(),
                                };
                                match self.ty(e) {
                                    Some(t) if self.is_std(t, "Float") => {
                                        args.push(Some(Expr::Lit(Lit::Float(0.0))));
                                    }
                                    Some(t) if self.is_std(t, "Duration") => {
                                        args.push(Some(zero("time", "seconds")));
                                    }
                                    Some(t) if self.is_std(t, "Money") => {
                                        args.push(Some(zero("money", "")));
                                    }
                                    _ => {}
                                }
                            }
                            Callee::Method(name.text.clone())
                        } else {
                            Callee::Value(Box::new(Expr::Field {
                                base: Box::new(recv),
                                name: name.text.clone(),
                                optional: *optional,
                            }))
                        }
                    }
                }
            }
            hir::Expr::ImplicitMember(name) => {
                let name = name.text.clone();
                return self.implicit(e, &name, args.into_iter().flatten().collect());
            }
            _ => Callee::Value(Box::new(self.with_builder(false, |l| l.expr(callee)))),
        };
        if matches!(&callee, Callee::Builtin(m, n) if m == "json" && n == "decode") {
            args.push(Some(self.decode_shape(e)));
        }
        if matches!(&callee, Callee::Builtin(m, n) if m == "global" && n == "forAll") {
            // What its block takes: the type of the values to make.
            let block = (self.c.call_args.get(&(self.file, e)))
                .and_then(|a| a.given.get(1).copied().flatten());
            let shape = match block.and_then(|b| self.ty(b)) {
                Some(Ty::Fn(f)) => f.params.first().map_or(Shape::Any, |t| self.shape(t)),
                _ => Shape::Any,
            };
            args.push(Some(self.shape_index(shape)));
        }
        Expr::Call {
            callee,
            args,
            extra,
        }
    }

    /// The hidden last argument of a decoding call `e`: the index of the
    /// shape of what it gives.
    fn decode_shape(&mut self, e: ExprId) -> Expr {
        let shape = self.ty(e).map_or(Shape::Any, |t| self.shape(t));
        self.shape_index(shape)
    }

    fn shape_index(&mut self, shape: Shape) -> Expr {
        let i = match self.out.shapes.iter().position(|s| *s == shape) {
            Some(i) => i,
            None => {
                self.out.shapes.push(shape);
                self.out.shapes.len() - 1
            }
        };
        Expr::Lit(Lit::Int(i as i64))
    }

    /// `base` is a `List`, `Map` or `Set` (or a binding to one).
    fn is_collection(&self, base: ExprId) -> bool {
        let Some(t) = self.ty(base) else {
            return false;
        };
        let t = match t {
            Ty::Named(_, args) if self.is_std(t, "Binding") => match args.first() {
                Some(t) => t,
                None => return false,
            },
            t => t,
        };
        ["List", "Map", "Set"].iter().any(|n| self.is_std(t, n))
    }

    /// `base` is a `Set` (or a binding to one).
    /// A `for` loop; with `views`, one that draws its body once per item.
    /// `for i, x in list` goes through the places, `for k, v in map` the
    /// keys, each taking its item or value first.
    fn for_(
        &mut self,
        local: hir::LocalId,
        second: Option<hir::LocalId>,
        iter: ExprId,
        body: ExprId,
        views: bool,
    ) -> Expr {
        let it = self.with_builder(false, |l| l.expr(iter));
        // `key` is the item, or a map's key: which one it is, in a view.
        let make = |slot, over, key: Expr, whole, body| {
            if views {
                Expr::ForViews(slot, Box::new(over), Box::new(key), whole, Box::new(body))
            } else {
                Expr::For(slot, Box::new(over), Box::new(body))
            }
        };
        let Some(second) = second else {
            let s = self.declare_local(local);
            let b = self.expr(body);
            return make(s, it, Expr::Local(s), false, b);
        };
        let map = self.is_std_of(iter, "Map");
        let items = self.temp_slot("items");
        let first = self.declare_local(local);
        let other = self.declare_local(second);
        let b = self.expr(body);
        let get = Expr::Index(Box::new(Expr::Local(items)), Box::new(Expr::Local(first)));
        let over = if map {
            Expr::Local(items)
        } else {
            Expr::Range {
                lo: Box::new(Expr::Lit(Lit::Int(0))),
                hi: Box::new(Expr::Field {
                    base: Box::new(Expr::Local(items)),
                    name: "count".into(),
                    optional: false,
                }),
                inclusive: false,
            }
        };
        let key = if map { Expr::Local(first) } else { get.clone() };
        let body = Expr::Block(vec![Expr::Let(other, Box::new(get)), b]);
        Expr::Block(vec![
            Expr::Let(items, Box::new(it)),
            make(first, over, key, map, body),
        ])
    }

    fn is_set(&self, base: ExprId) -> bool {
        self.is_std_of(base, "Set")
    }

    /// `base` is a `name` from the standard library, or a binding of one.
    fn is_std_of(&self, base: ExprId, name: &str) -> bool {
        let Some(t) = self.ty(base) else {
            return false;
        };
        let t = match t {
            Ty::Named(_, args) if self.is_std(t, "Binding") => match args.first() {
                Some(t) => t,
                None => return false,
            },
            t => t,
        };
        self.is_std(t, name)
    }

    /// Calling `.name(...)` on `base` calls a method (not a function-valued field).
    fn has_method(&self, base: ExprId, name: &str) -> bool {
        let Some(t) = self.ty(base) else {
            return true;
        };
        let t = match t {
            Ty::Named(d, args) if self.is_std(t, "Binding") => {
                let _ = d;
                match args.first() {
                    Some(t) => t,
                    None => return true,
                }
            }
            t => t,
        };
        match t {
            Ty::Named(d, _) => match &self.item(*d).kind {
                ItemKind::Adt(a) => {
                    a.methods.iter().any(|m| m.name.text == name)
                        || (name == "with" && !a.fields.iter().any(|f| f.name.text == name))
                }
                ItemKind::Interface(i) => i.fns.iter().any(|m| m.name.text == name),
                _ => true,
            },
            _ => true,
        }
    }

    fn screen(&mut self, r: &'c hir::ScreenRef) -> Expr {
        let Res::Item(f, i) = &r.res else {
            return Expr::Trap(format!("`{}` isn't a screen", r.name.text));
        };
        let d = Def { file: *f, item: *i };
        let (Some(u), ItemKind::Ui(ui)) = (self.uis.get(&d).copied(), &self.item(d).kind) else {
            return Expr::Trap(format!("`{}` isn't a screen", r.name.text));
        };
        let pm = &self.c.program.files[d.file.index()].module;
        let mut args: Vec<Option<Expr>> = vec![None; ui.params.len()];
        for (k, a) in r.args.iter().enumerate() {
            let slot = match &a.name {
                None if k == 0 => Some(0),
                None => None,
                Some(n) => ui.params.iter().position(|p| {
                    twila_hir::member_name(pm.local(p.local).name.clone()).text == n.text
                }),
            };
            if let Some(s) = slot
                && s < args.len()
            {
                args[s] = Some(self.with_builder(false, |l| l.expr(a.value)));
            }
        }
        Expr::Call {
            callee: Callee::Ui(u),
            args,
            extra: Vec::new(),
        }
    }

    fn closure(&mut self, e: ExprId, params: &[LocalId], body: ExprId) -> Expr {
        let (builder, is_async) = match self.ty(e) {
            Some(Ty::Fn(f)) => (self.is_std(&f.ret, "View"), f.is_async),
            Some(Ty::Optional(t)) => match &**t {
                Ty::Fn(f) => (self.is_std(&f.ret, "View"), f.is_async),
                _ => (false, false),
            },
            _ => (false, false),
        };
        let f = self.reserve("closure".into());
        self.locate(f, self.file, self.expr_span(self.file, e));
        let file = self.file;
        let m = self.m();
        let ps = params
            .iter()
            .map(|p| {
                (
                    Some(Key::Local(file, *p)),
                    Param {
                        name: m.local(*p).name.text.clone(),
                        default: None,
                        bind: m.local(*p).binding,
                        shape: self.local_shape(file, *p),
                    },
                )
            })
            .collect();
        let caps = self.closure_body(f, ps, is_async, builder, |l| l.expr(body));
        Expr::Closure(f, caps)
    }

    /// Like `body`, for a function nested in the current one: gives the
    /// slots it captures.
    fn closure_body(
        &mut self,
        f: FnId,
        params: Vec<(Option<Key>, Param)>,
        is_async: bool,
        builder: bool,
        lower: impl FnOnce(&mut Self) -> Expr,
    ) -> Vec<Slot> {
        let mut cx = FnCx {
            locals: Vec::new(),
            map: HashMap::new(),
            captures: Vec::new(),
            n_params: params.len() as u32,
            builder,
            body_slots: Vec::new(),
        };
        let mut ps = Vec::new();
        for (i, (k, p)) in params.into_iter().enumerate() {
            cx.locals.push(LocalInfo {
                name: p.name.clone(),
                boxed: false,
            });
            if let Some(k) = k {
                cx.map.insert(k, i as Slot);
            }
            ps.push(p);
        }
        self.stack.push(cx);
        let body = lower(self);
        let cx = self.stack.pop().expect("pushed above");
        let (locals, body, captures) = finish(cx, body);
        let func = &mut self.out.fns[f.index()];
        func.params = ps;
        func.captures = captures.len() as u32;
        func.locals = locals;
        func.is_async = is_async;
        func.body = body;
        captures
    }

    /// With `tails`, the block's value is words a view shows.
    fn block(&mut self, stmts: &[ExprId], tails: bool) -> Expr {
        if self.cx().builder {
            let m = self.m();
            let mut items = Vec::with_capacity(stmts.len());
            for s in stmts {
                items.extend(self.mark(*s, !is_statement(m.expr(*s))));
                items.push(
                    // `for` draws its body once per item.
                    if let hir::Expr::For {
                        local,
                        second,
                        iter,
                        body,
                    } = m.expr(*s)
                    {
                        self.for_(*local, *second, *iter, *body, true)
                    } else if is_statement(m.expr(*s)) {
                        self.with_builder(false, |l| l.expr(*s))
                    } else {
                        self.expr(*s)
                    },
                );
            }
            Expr::Views(items)
        } else {
            let m = self.m();
            let last = stmts.len().wrapping_sub(1);
            let mut items = Vec::with_capacity(stmts.len());
            for (i, s) in stmts.iter().enumerate() {
                items.extend(self.mark(*s, false));
                self.shown = tails && i == last && !is_statement(m.expr(*s));
                items.push(self.expr(*s));
            }
            Expr::Block(items)
        }
    }

    /// With `tails`, each arm's value is words a view shows.
    fn match_(&mut self, scrutinee: ExprId, arms: &[hir::Arm], tails: bool) -> Expr {
        let s = self.with_builder(false, |l| l.expr(scrutinee));
        let enum_t = self.ty(scrutinee).and_then(|t| self.enum_ty(t));
        let m = self.m();
        let mut out = Vec::new();
        for arm in arms {
            let mut pats = Vec::new();
            for p in &arm.pats {
                pats.push(match m.pat(*p) {
                    hir::Pat::Missing => Pat::Wild,
                    hir::Pat::Wildcard => Pat::Wild,
                    hir::Pat::Literal(lit) => {
                        let lit = match lit {
                            hir::Literal::Int(s) => {
                                Lit::Int(s.replace('_', "").parse().unwrap_or(0))
                            }
                            hir::Literal::Float(s) => {
                                Lit::Float(s.replace('_', "").parse().unwrap_or(0.0))
                            }
                            hir::Literal::Bool(b) => Lit::Bool(*b),
                            hir::Literal::None => Lit::None,
                            hir::Literal::Color(c) => Lit::Color(c.clone()),
                        };
                        Pat::Lit(lit)
                    }
                    hir::Pat::Str(s) => Pat::Lit(Lit::Str(s.clone())),
                    hir::Pat::Text(parts) => {
                        let mut pieces = vec![String::new()];
                        let mut binds = Vec::new();
                        for part in parts {
                            match part {
                                hir::TextPat::Text(t) => pieces.last_mut().unwrap().push_str(t),
                                hir::TextPat::Bind(l) => {
                                    binds.push(self.declare_local(*l));
                                    pieces.push(String::new());
                                }
                            }
                        }
                        Pat::Text(pieces, binds)
                    }
                    hir::Pat::Case { name, subs } => match enum_t {
                        Some(t) => {
                            let td = self.out.ty(t);
                            let Some(k) = td.cases.iter().position(|c| c.name == name.text) else {
                                pats.push(Pat::Wild);
                                continue;
                            };
                            let fields = td.cases[k].fields.clone();
                            let mut binds: Vec<Option<Slot>> = vec![None; fields.len()];
                            for (i, sp) in subs.iter().enumerate() {
                                let pos = match &sp.label {
                                    Some(lb) => fields.iter().position(|f| *f == lb.text),
                                    None => Some(i),
                                };
                                if let (Some(pos), Some(l)) = (pos, sp.local)
                                    && pos < binds.len()
                                {
                                    binds[pos] = Some(self.declare_local(l));
                                }
                            }
                            Pat::Case(k as u32, binds)
                        }
                        None => Pat::Token(name.text.clone()),
                    },
                });
            }
            // `.empty => 0`: a block marks its own lines.
            let mark = match m.expr(arm.body) {
                hir::Expr::Block(_) => None,
                _ => self.mark(arm.body, self.stack.last().is_some_and(|c| c.builder)),
            };
            self.shown = tails;
            let mut body = self.expr(arm.body);
            if let Some(mark) = mark {
                body = if self.cx().builder {
                    Expr::Views(vec![mark, body])
                } else {
                    Expr::Block(vec![mark, body])
                };
            }
            out.push(Arm { pats, body });
        }
        Expr::Match(Box::new(s), out)
    }

    fn place(&mut self, e: ExprId) -> Place {
        let m = self.m();
        match m.expr(e) {
            hir::Expr::Name {
                res: Res::Local(l), ..
            } => match self.lookup(Key::Local(self.file, *l)) {
                Some(s) if m.local(*l).binding => Place::Deref(s),
                Some(s) => Place::Local(s),
                None => Place::Value(Box::new(Expr::Trap("unknown local".into()))),
            },
            hir::Expr::Name {
                res: Res::UiMember(f, i, r),
                ..
            } => {
                let this = Box::new(self.this());
                match r {
                    MemberRef::Member(k) => Place::Member(this, *k),
                    MemberRef::Param(k) => {
                        let d = Def { file: *f, item: *i };
                        let bind = match &self.item(d).kind {
                            ItemKind::Ui(u) => u.params.get(*k as usize).is_some_and(|p| p.bind),
                            _ => false,
                        };
                        if bind {
                            Place::UiParam(this, *k)
                        } else {
                            Place::Value(Box::new(Expr::UiParam(this, *k)))
                        }
                    }
                }
            }
            hir::Expr::Name {
                res: Res::AdtMember(_, _, n),
                ..
            } => Place::Field(Box::new(Place::Value(Box::new(self.this()))), n.clone()),
            hir::Expr::Field { base, name, .. } => {
                if matches!(m.expr(*base), hir::Expr::AppRef) {
                    return match self.app_member(&name.text) {
                        Some(k) => Place::Member(Box::new(Expr::App), k),
                        None => Place::Value(Box::new(Expr::Trap("no such app state".into()))),
                    };
                }
                Place::Field(Box::new(self.place(*base)), name.text.clone())
            }
            hir::Expr::Index { base, index } => {
                let p = self.place(*base);
                Place::Index(Box::new(p), Box::new(self.expr(*index)))
            }
            _ => Place::Value(Box::new(self.expr(e))),
        }
    }
}

fn is_statement(e: &hir::Expr) -> bool {
    matches!(
        e,
        hir::Expr::Let { .. }
            | hir::Expr::Assign { .. }
            | hir::Expr::For { .. }
            | hir::Expr::While { .. }
            | hir::Expr::Break
            | hir::Expr::Continue
            | hir::Expr::Return(_)
            | hir::Expr::Throw(_)
            | hir::Expr::Go(..)
            | hir::Expr::Replace(_)
            | hir::Expr::Back(_)
            | hir::Expr::BackWith(_)
    )
}

fn bin(op: hir::BinOp) -> BinOp {
    use hir::BinOp as H;
    match op {
        H::Add => BinOp::Add,
        H::Sub => BinOp::Sub,
        H::Mul => BinOp::Mul,
        H::Div => BinOp::Div,
        H::Rem => BinOp::Rem,
        H::Eq => BinOp::Eq,
        H::Ne => BinOp::Ne,
        H::Lt => BinOp::Lt,
        H::Le => BinOp::Le,
        H::Gt => BinOp::Gt,
        H::Ge => BinOp::Ge,
        H::And => BinOp::And,
        H::Or => BinOp::Or,
        H::Coalesce => BinOp::Coalesce,
    }
}

/// Order the slots as [`Func`] promises (parameters, captures, the rest),
/// renumbering the body to match. Gives the locals, the body and, for each
/// capture, the enclosing function's slot.
fn finish(cx: FnCx, body: Expr) -> (Vec<LocalInfo>, Expr, Vec<Slot>) {
    let n = cx.locals.len();
    let mut order: Vec<Slot> = (0..cx.n_params).collect();
    let cap_slots: Vec<Slot> = cx.captures.iter().map(|(k, _)| cx.map[k]).collect();
    order.extend(&cap_slots);
    order.extend(&cx.body_slots);
    debug_assert_eq!(order.len(), n);
    let mut new_of = vec![0; n];
    for (new, old) in order.iter().enumerate() {
        new_of[*old as usize] = new as Slot;
    }
    let locals = order
        .iter()
        .map(|o| cx.locals[*o as usize].clone())
        .collect();
    let body = renumber(body, &new_of);
    (locals, body, cx.captures.iter().map(|c| c.1).collect())
}

fn renumber(e: Expr, new_of: &[Slot]) -> Expr {
    let s = |x: Slot| new_of[x as usize];
    let r = |e: Box<Expr>| Box::new(renumber(*e, new_of));
    let rv = |v: Vec<Expr>| v.into_iter().map(|e| renumber(e, new_of)).collect();
    match e {
        Expr::Local(x) => Expr::Local(s(x)),
        Expr::Let(x, v) => Expr::Let(s(x), r(v)),
        Expr::Closure(f, caps) => Expr::Closure(f, caps.into_iter().map(s).collect()),
        Expr::IfLet(x, v, t, f) => Expr::IfLet(s(x), r(v), r(t), r(f)),
        Expr::For(x, i, b) => Expr::For(s(x), r(i), r(b)),
        Expr::ForViews(x, i, k, w, b) => Expr::ForViews(s(x), r(i), r(k), w, r(b)),
        Expr::Catch {
            expr,
            slot,
            handler,
        } => Expr::Catch {
            expr: r(expr),
            slot: slot.map(s),
            handler: r(handler),
        },
        Expr::Match(x, arms) => Expr::Match(
            r(x),
            arms.into_iter()
                .map(|a| Arm {
                    pats: a
                        .pats
                        .into_iter()
                        .map(|p| match p {
                            Pat::Case(k, binds) => {
                                Pat::Case(k, binds.into_iter().map(|b| b.map(s)).collect())
                            }
                            p => p,
                        })
                        .collect(),
                    body: renumber(a.body, new_of),
                })
                .collect(),
        ),
        Expr::Assign(p, op, v) => Expr::Assign(renumber_place(p, new_of), op, r(v)),
        Expr::Binding(p) => Expr::Binding(renumber_place(p, new_of)),
        Expr::Mutate(p, n, args) => Expr::Mutate(
            renumber_place(p, new_of),
            n,
            args.into_iter()
                .map(|a| a.map(|a| renumber(a, new_of)))
                .collect(),
        ),
        Expr::Deref(x) => Expr::Deref(r(x)),
        Expr::Bound(f, x) => Expr::Bound(f, r(x)),
        Expr::Member(x, k) => Expr::Member(r(x), k),
        Expr::UiParam(x, k) => Expr::UiParam(r(x), k),
        Expr::Field {
            base,
            name,
            optional,
        } => Expr::Field {
            base: r(base),
            name,
            optional,
        },
        Expr::Index(a, b) => Expr::Index(r(a), r(b)),
        Expr::Call {
            callee,
            args,
            extra,
        } => Expr::Call {
            callee: match callee {
                Callee::Value(v) => Callee::Value(r(v)),
                c => c,
            },
            args: args
                .into_iter()
                .map(|a| a.map(|a| renumber(a, new_of)))
                .collect(),
            extra: extra
                .into_iter()
                .map(|(n, e)| (n, renumber(e, new_of)))
                .collect(),
        },
        Expr::Case(t, k, v) => Expr::Case(t, k, rv(v)),
        Expr::Binary(op, a, b) => Expr::Binary(op, r(a), r(b)),
        Expr::Unary(op, a) => Expr::Unary(op, r(a)),
        Expr::Range { lo, hi, inclusive } => Expr::Range {
            lo: r(lo),
            hi: r(hi),
            inclusive,
        },
        Expr::Concat(v) => Expr::Concat(rv(v)),
        Expr::List(v) => Expr::List(rv(v)),
        Expr::Map(kv) => Expr::Map(
            kv.into_iter()
                .map(|(k, v)| (renumber(k, new_of), renumber(v, new_of)))
                .collect(),
        ),
        Expr::Point(a, b) => Expr::Point(r(a), r(b)),
        Expr::Block(v) => Expr::Block(rv(v)),
        Expr::Views(v) => Expr::Views(rv(v)),
        Expr::If(a, b, c) => Expr::If(r(a), r(b), r(c)),
        Expr::While(a, b) => Expr::While(r(a), r(b)),
        Expr::Return(a) => Expr::Return(r(a)),
        Expr::Try(a) => Expr::Try(r(a)),
        Expr::Await(a) => Expr::Await(r(a)),
        Expr::Background(a) => Expr::Background(r(a)),
        Expr::Fail(v) => Expr::Fail(rv(v)),
        Expr::Nav(n, x) => Expr::Nav(n, rv(x)),
        Expr::Draw(a) => Expr::Draw(r(a)),
        e @ (Expr::Lit(_)
        | Expr::FnRef(_)
        | Expr::BuiltinFn(..)
        | Expr::Global(_)
        | Expr::Const(_)
        | Expr::App
        | Expr::Token(_)
        | Expr::KeyPath(_)
        | Expr::Break
        | Expr::Continue
        | Expr::BackTo(_)
        | Expr::Stop { .. }
        | Expr::Trap(_)) => e,
    }
}

fn renumber_place(p: Place, new_of: &[Slot]) -> Place {
    let r = |e: Box<Expr>| Box::new(renumber(*e, new_of));
    match p {
        Place::Local(x) => Place::Local(new_of[x as usize]),
        Place::Deref(x) => Place::Deref(new_of[x as usize]),
        Place::Member(e, k) => Place::Member(r(e), k),
        Place::UiParam(e, k) => Place::UiParam(r(e), k),
        Place::Field(p, n) => Place::Field(Box::new(renumber_place(*p, new_of)), n),
        Place::Index(p, i) => Place::Index(Box::new(renumber_place(*p, new_of)), r(i)),
        Place::Value(e) => Place::Value(r(e)),
    }
}

/// A default argument that is a plain literal, as JSON: what a native
/// call sends when the argument is left out (ADR-017).
fn literal_json(m: &hir::Module, e: &hir::Expr) -> Option<String> {
    let quote = |s: &str| format!("{:?}", s);
    Some(match e {
        hir::Expr::Literal(hir::Literal::Int(n) | hir::Literal::Float(n)) => n.replace('_', ""),
        hir::Expr::Literal(hir::Literal::Bool(b)) => b.to_string(),
        hir::Expr::Literal(hir::Literal::None) => "null".into(),
        hir::Expr::Literal(hir::Literal::Color(c)) => quote(c),
        hir::Expr::ImplicitMember(n) => quote(&n.text),
        hir::Expr::Str(parts) => {
            let mut s = String::new();
            for p in parts {
                match p {
                    hir::StrPart::Text(t) => s.push_str(t),
                    _ => return None,
                }
            }
            quote(&s)
        }
        hir::Expr::List(items) => {
            let items: Option<Vec<String>> =
                items.iter().map(|i| literal_json(m, m.expr(*i))).collect();
            format!("[{}]", items?.join(","))
        }
        _ => return None,
    })
}

/// A call to the translations' built-in `name` (ADR-024).
fn i18n_call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call {
        callee: Callee::Builtin("i18n".into(), name.into()),
        args: args.into_iter().map(Some).collect(),
        extra: Vec::new(),
    }
}
