//! The HIR: one `Module` per file, with every name already resolved.
//! Expressions, types and patterns live in arenas and refer to each other by
//! id. Statements are expressions too (`Expr::Let`, `Expr::Assign`, ...).
//!
//! Desugarings done here (docs/03 §2):
//! - `it` becomes the closure's one parameter (`Expr::Closure::implicit_it`)
//! - a trailing block becomes the call's last argument (`Call::trailing`)
//! - `$x` becomes `Expr::Binding(x)`
//! - `(e)` becomes `e`

use twila_diagnostics::Span;

use crate::prelude::Builtin;

macro_rules! id {
    ($($name:ident),*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u32);
        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )*};
}
id!(FileId, ItemId, ExprId, TypeId, PatId, LocalId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// What a name refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Res {
    Local(LocalId),
    /// A top-level item, in this file or another one.
    Item(FileId, ItemId),
    /// A `state`, `derived`, `let`, `fn` or parameter of an app, screen,
    /// component or game.
    UiMember(FileId, ItemId, MemberRef),
    /// A field, case or method of the type whose method we're in.
    AdtMember(FileId, ItemId, String),
    /// A type parameter like the `T` in `fn total<T>(...)`.
    Generic(String),
    /// A standard-library module brought in with `use`.
    Module(&'static str),
    Builtin(&'static Builtin),
    /// Couldn't be resolved; a diagnostic was already reported.
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberRef {
    Param(u32),
    Member(u32),
}

#[derive(Debug, Default)]
pub struct Module {
    pub items: Vec<Item>,
    pub exprs: Vec<Expr>,
    pub expr_spans: Vec<Span>,
    pub types: Vec<TypeRef>,
    pub type_spans: Vec<Span>,
    pub pats: Vec<Pat>,
    pub locals: Vec<Local>,
}

impl Module {
    pub fn expr(&self, id: ExprId) -> &Expr {
        &self.exprs[id.index()]
    }
    pub fn ty(&self, id: TypeId) -> &TypeRef {
        &self.types[id.index()]
    }
    pub fn pat(&self, id: PatId) -> &Pat {
        &self.pats[id.index()]
    }
    pub fn local(&self, id: LocalId) -> &Local {
        &self.locals[id.index()]
    }
    pub fn item(&self, id: ItemId) -> &Item {
        &self.items[id.index()]
    }
}

#[derive(Debug)]
pub struct Local {
    pub name: Name,
    pub mutable: bool,
    /// A `$todo` closure parameter: a binding to the row, not a copy.
    pub binding: bool,
}

// ------------------------------------------------------------------ items

#[derive(Debug)]
pub struct Item {
    pub name: Option<Name>,
    pub public: bool,
    pub span: Span,
    pub kind: ItemKind,
}

#[derive(Debug)]
pub enum ItemKind {
    Use(Use),
    /// A top-level `let` (or a rejected `var`).
    Const {
        ty: Option<TypeId>,
        value: Option<ExprId>,
    },
    Fn(Function),
    Adt(Adt),
    Interface(Interface),
    Extern(Extern),
    Theme(Vec<ThemeToken>),
    /// `test "title" { ... }`: the body and the title.
    Test(ExprId, String),
    Ui(Ui),
}

impl ItemKind {
    /// "a screen", "a type", ... for messages.
    pub fn describe(&self) -> &'static str {
        match self {
            ItemKind::Use(_) => "an import",
            ItemKind::Const { .. } => "a constant",
            ItemKind::Fn(_) => "a function",
            ItemKind::Adt(a) => match a.kind {
                AdtKind::Type => "a type",
                AdtKind::Entity => "an entity",
                AdtKind::Enum => "an enum",
            },
            ItemKind::Interface(_) => "an interface",
            ItemKind::Extern(_) => "an extern module",
            ItemKind::Theme(_) => "the theme",
            ItemKind::Test(..) => "a test",
            ItemKind::Ui(u) => match u.kind {
                UiKind::App => "the app",
                UiKind::Screen => "a screen",
                UiKind::Component => "a component",
                UiKind::Game => "a game",
            },
        }
    }

    pub fn is_type(&self) -> bool {
        matches!(
            self,
            ItemKind::Adt(_) | ItemKind::Interface(_) | ItemKind::Extern(_) | ItemKind::Ui(_)
        )
    }
}

#[derive(Debug)]
pub struct Use {
    pub target: UseTarget,
}

#[derive(Debug)]
pub enum UseTarget {
    /// `use http`, `use charts.bar`
    Module(Vec<Name>),
    /// `use "./models" { User, Order }`
    File {
        path: String,
        path_span: Span,
        names: Vec<Name>,
        /// The file it reads, once loaded.
        file: Option<FileId>,
    },
}

#[derive(Debug, Default)]
pub struct Function {
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub is_async: bool,
    pub ret: Option<TypeId>,
    pub err: Option<TypeId>,
    pub body: Option<ExprId>,
}

#[derive(Debug)]
pub struct GenericParam {
    pub name: Name,
    pub bounds: Vec<TypeId>,
}

#[derive(Debug)]
pub struct Param {
    pub local: LocalId,
    pub ty: Option<TypeId>,
    pub default: Option<ExprId>,
    /// `bind todo: Todo` in a component.
    pub bind: bool,
}

#[derive(Debug)]
pub struct Method {
    pub name: Name,
    pub public: bool,
    pub span: Span,
    pub func: Function,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdtKind {
    Type,
    Entity,
    Enum,
}

#[derive(Debug)]
pub struct Adt {
    pub kind: AdtKind,
    /// `stored entity`: its records are kept on the phone (ADR-027).
    pub stored: bool,
    pub generics: Vec<GenericParam>,
    pub conforms: Vec<TypeId>,
    pub fields: Vec<Field>,
    pub cases: Vec<Case>,
    pub methods: Vec<Method>,
}

#[derive(Debug)]
pub struct Field {
    pub name: Name,
    pub public: bool,
    pub ty: Option<TypeId>,
    pub default: Option<ExprId>,
    /// `var` (true) or `let` (false) in an entity; `None` for a plain field.
    pub mutable: Option<bool>,
    /// `indexed name: String` in a `stored entity`.
    pub indexed: Option<Span>,
    /// `name: String was fullName`: what a `stored entity` called it before.
    pub was: Option<Name>,
}

#[derive(Debug)]
pub struct Case {
    pub name: Name,
    pub fields: Vec<(Name, Option<TypeId>)>,
}

#[derive(Debug)]
pub struct Interface {
    pub generics: Vec<GenericParam>,
    pub fields: Vec<Field>,
    pub fns: Vec<Method>,
}

#[derive(Debug)]
pub struct Extern {
    pub component: bool,
    pub fns: Vec<Method>,
}

#[derive(Debug)]
pub struct ThemeToken {
    pub kind: Name,
    pub name: Name,
    pub values: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiKind {
    App,
    Screen,
    Component,
    Game,
}

impl UiKind {
    pub fn keyword(self) -> &'static str {
        match self {
            UiKind::App => "app",
            UiKind::Screen => "screen",
            UiKind::Component => "component",
            UiKind::Game => "game",
        }
    }
}

#[derive(Debug)]
pub struct Ui {
    pub kind: UiKind,
    /// `widget DataLeft(...)`: a component the phone also shows on the
    /// home screen and in Live Activities (ADR-045).
    pub widget: bool,
    pub params: Vec<Param>,
    /// `screen PickPayee returns Payee`: what `back with` hands back.
    pub returns: Option<TypeId>,
    pub members: Vec<Member>,
}

#[derive(Debug)]
pub struct Member {
    pub span: Span,
    pub kind: MemberKind,
}

#[derive(Debug)]
pub enum MemberKind {
    State {
        stored: bool,
        /// `secure stored state`: kept in the Keychain / Keystore.
        secure: bool,
        name: Name,
        ty: Option<TypeId>,
        value: Option<ExprId>,
    },
    Derived {
        name: Name,
        ty: Option<TypeId>,
        value: Option<ExprId>,
    },
    Let {
        name: Name,
        ty: Option<TypeId>,
        value: Option<ExprId>,
    },
    View(ExprId),
    On {
        event: Name,
        params: Vec<LocalId>,
        body: ExprId,
    },
    /// `on change(query, app.filter) { ... }`: runs when any of `values`
    /// differs after an event (ADR-048).
    Change {
        event: Name,
        values: Vec<ExprId>,
        body: ExprId,
    },
    Fn(Method),
    Start(ScreenRef),
    Canvas(Vec<Arg>),
    /// A member too broken to lower (already reported by the parser).
    Missing,
}

impl MemberKind {
    pub fn name(&self) -> Option<&Name> {
        match self {
            MemberKind::State { name, .. }
            | MemberKind::Derived { name, .. }
            | MemberKind::Let { name, .. } => Some(name),
            MemberKind::Fn(m) => Some(&m.name),
            _ => None,
        }
    }
}

/// The target of `start`, `go` and `replace`: `Checkout(cart: cart)`.
#[derive(Debug)]
pub struct ScreenRef {
    pub name: Name,
    pub res: Res,
    pub args: Vec<Arg>,
}

// ------------------------------------------------------------------ types

#[derive(Debug)]
pub enum TypeRef {
    Missing,
    /// `Int`, `List<Id>`, `charts.Bar`
    Path {
        path: Vec<Name>,
        res: Res,
        args: Vec<TypeId>,
    },
    Optional(TypeId),
    Fn {
        params: Vec<TypeId>,
        is_async: bool,
        ret: Option<TypeId>,
        err: Option<TypeId>,
    },
}

// ------------------------------------------------------------------ expressions

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Int(String),
    Float(String),
    Bool(bool),
    None,
    Color(String),
}

#[derive(Debug)]
pub enum StrPart {
    Text(String),
    Expr(ExprId),
}

#[derive(Debug)]
pub struct Arg {
    pub name: Option<Name>,
    pub value: ExprId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Coalesce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug)]
pub enum Cond {
    Expr(ExprId),
    /// `if let e = user.email`
    Let {
        local: LocalId,
        value: ExprId,
    },
}

#[derive(Debug)]
pub struct Arm {
    pub pats: Vec<PatId>,
    pub body: ExprId,
}

#[derive(Debug)]
pub enum Expr {
    /// Left out or unparsable; the parser already reported it.
    Missing,
    Literal(Literal),
    Str(Vec<StrPart>),
    Name {
        name: Name,
        res: Res,
    },
    SelfRef,
    AppRef,
    Field {
        base: ExprId,
        name: Name,
        optional: bool,
    },
    /// `.idle`, `.title`, or a key path like the `.price` in `sum(.price)`.
    ImplicitMember(Name),
    Call {
        callee: ExprId,
        generic_args: Vec<TypeId>,
        args: Vec<Arg>,
        trailing: Option<ExprId>,
    },
    Index {
        base: ExprId,
        index: ExprId,
    },
    Binary {
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
    },
    Range {
        lhs: ExprId,
        rhs: ExprId,
        inclusive: bool,
    },
    Unary {
        op: UnOp,
        expr: ExprId,
    },
    Try(ExprId),
    Await(ExprId),
    Catch {
        expr: ExprId,
        binding: Option<LocalId>,
        handler: ExprId,
    },
    Closure {
        params: Vec<LocalId>,
        /// No parameters were written, and the body uses `it`.
        implicit_it: bool,
        body: ExprId,
    },
    Block(Vec<ExprId>),
    If {
        cond: Cond,
        then: ExprId,
        else_: Option<ExprId>,
    },
    Match {
        scrutinee: ExprId,
        arms: Vec<Arm>,
    },
    List(Vec<ExprId>),
    Map(Vec<(ExprId, ExprId)>),
    Point(ExprId, ExprId),
    Binding(ExprId),
    Background(ExprId),
    Fail(Vec<Arg>),
    // statements
    Let {
        local: LocalId,
        ty: Option<TypeId>,
        value: Option<ExprId>,
    },
    Assign {
        op: AssignOp,
        target: ExprId,
        value: ExprId,
    },
    /// `for x in xs`, `for i, x in xs` (each place and item), `for k, v in
    /// map` (each key and value): `local` is the first name, `second` the other.
    For {
        local: LocalId,
        second: Option<LocalId>,
        iter: ExprId,
        body: ExprId,
    },
    While {
        cond: ExprId,
        body: ExprId,
    },
    Break,
    Continue,
    Return(Option<ExprId>),
    /// `throw .notFound`: the function fails with this error.
    Throw(ExprId),
    /// `go Screen(...)`, and how to show it (`as .sheet`) if not as the
    /// screen says.
    Go(ScreenRef, Option<ExprId>),
    Replace(ScreenRef),
    Back(Option<ScreenRef>),
    /// `back with value`: the screen closes and hands the value to the
    /// `await go` that opened it.
    BackWith(ExprId),
    Draw(ExprId),
}

#[derive(Debug)]
pub enum Pat {
    Missing,
    /// `.paid(receipt)`, `.failed(message: msg)`
    Case {
        name: Name,
        subs: Vec<SubPat>,
    },
    Wildcard,
    Literal(Literal),
    Str(String),
    /// `"card/{last4}"`: text with names that take what's there.
    Text(Vec<TextPat>),
}

/// A piece of a text pattern.
#[derive(Debug)]
pub enum TextPat {
    Text(String),
    /// `{name}`: takes the text between the pieces around it.
    Bind(LocalId),
}

#[derive(Debug)]
pub struct SubPat {
    pub label: Option<Name>,
    /// `None` for `_`.
    pub local: Option<LocalId>,
}

impl Expr {
    /// The expressions directly inside this one, in source order.
    pub fn children(&self) -> Vec<ExprId> {
        let args = |a: &[Arg]| a.iter().map(|a| a.value).collect::<Vec<_>>();
        match self {
            Expr::Missing
            | Expr::Literal(_)
            | Expr::Name { .. }
            | Expr::SelfRef
            | Expr::AppRef
            | Expr::ImplicitMember(_)
            | Expr::Break
            | Expr::Continue
            | Expr::Back(None) => Vec::new(),
            Expr::Str(parts) => parts
                .iter()
                .filter_map(|p| match p {
                    StrPart::Expr(e) => Some(*e),
                    StrPart::Text(_) => None,
                })
                .collect(),
            Expr::Field { base, .. } => vec![*base],
            Expr::Call {
                callee,
                args: a,
                trailing,
                ..
            } => {
                let mut out = vec![*callee];
                out.extend(args(a));
                out.extend(*trailing);
                out
            }
            Expr::Index { base, index } => vec![*base, *index],
            Expr::Binary { lhs, rhs, .. } | Expr::Range { lhs, rhs, .. } => vec![*lhs, *rhs],
            Expr::Unary { expr, .. } => vec![*expr],
            Expr::Try(e)
            | Expr::Await(e)
            | Expr::Binding(e)
            | Expr::Background(e)
            | Expr::BackWith(e)
            | Expr::Draw(e) => vec![*e],
            Expr::Catch { expr, handler, .. } => vec![*expr, *handler],
            Expr::Closure { body, .. } => vec![*body],
            Expr::Block(items) | Expr::List(items) => items.clone(),
            Expr::If { cond, then, else_ } => {
                let mut out = vec![match cond {
                    Cond::Expr(e) => *e,
                    Cond::Let { value, .. } => *value,
                }];
                out.push(*then);
                out.extend(*else_);
                out
            }
            Expr::Match { scrutinee, arms } => {
                let mut out = vec![*scrutinee];
                out.extend(arms.iter().map(|a| a.body));
                out
            }
            Expr::Map(entries) => entries.iter().flat_map(|(k, v)| [*k, *v]).collect(),
            Expr::Point(x, y) => vec![*x, *y],
            Expr::Fail(a) => args(a),
            Expr::Let { value, .. } => value.iter().copied().collect(),
            Expr::Assign { target, value, .. } => vec![*target, *value],
            Expr::For { iter, body, .. } => vec![*iter, *body],
            Expr::While { cond, body } => vec![*cond, *body],
            Expr::Return(e) => e.iter().copied().collect(),
            Expr::Throw(e) => vec![*e],
            Expr::Go(r, how) => {
                let mut v = args(&r.args);
                v.extend(how.iter().copied());
                v
            }
            Expr::Replace(r) | Expr::Back(Some(r)) => args(&r.args),
        }
    }

    /// The locals this expression declares itself (not those of its children).
    pub fn declares(&self, m: &Module) -> Vec<LocalId> {
        match self {
            Expr::Let { local, .. } => vec![*local],
            Expr::For { local, second, .. } => std::iter::once(*local).chain(*second).collect(),
            Expr::Closure { params, .. } => params.clone(),
            Expr::Catch { binding, .. } => binding.iter().copied().collect(),
            Expr::If {
                cond: Cond::Let { local, .. },
                ..
            } => vec![*local],
            Expr::Match { arms, .. } => arms
                .iter()
                .flat_map(|a| &a.pats)
                .flat_map(|p| match m.pat(*p) {
                    Pat::Case { subs, .. } => subs.iter().filter_map(|s| s.local).collect(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}
