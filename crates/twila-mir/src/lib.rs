//! MIR: the checked program, lowered for the backends (docs/03 §1).
//!
//! It is structured (blocks, `if`, `match` and loops stay trees, so the Rust
//! backend can print them back as Rust) and fully resolved:
//! - every local is a numbered slot in its function; closures are separate
//!   functions that list the slots they capture
//! - named arguments are in parameter order; a left-out one is `None`, and
//!   the callee fills in its default
//! - string interpolation is `Concat`, `$x` is `Binding(place)`, a builder
//!   block in a `view` is `Views`, and `.idle` is the case it names
//!
//! [`lower`] builds it from a [`twila_types::Checked`] program with no errors.

pub mod i18n;
mod lower;

#[cfg(test)]
mod tests;

pub use lower::{lower, lower_to_debug, lower_with};

macro_rules! id {
    ($($name:ident),*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        pub struct $name(pub u32);
        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )*};
}

id!(FnId, TypeId, UiId, ConstId);

/// A local's number within its function. Parameters come first, then
/// captured values, then everything declared in the body.
pub type Slot = u32;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Program {
    pub fns: Vec<Func>,
    pub types: Vec<TypeDef>,
    pub uis: Vec<UiDef>,
    /// The files [`Expr::Stop`] names, by index: only in a program lowered
    /// to be debugged (ADR-066).
    #[serde(default)]
    pub files: Vec<String>,
    pub consts: Vec<ConstDef>,
    pub tests: Vec<TestDef>,
    /// The `app`, if there is one.
    pub app: Option<UiId>,
    /// What `json.decode` and `Response.json` decode into, one per call;
    /// the call passes its index as a last, hidden argument.
    pub shapes: Vec<Shape>,
    /// The `theme { }` tokens, in the order written.
    pub theme: Vec<ThemeToken>,
    /// What views read, by [`Func::reads`] (`twila-reactive` fills it in).
    #[serde(default)]
    pub reads: Vec<Reads>,
    /// Functions native code answers: an app's `extern module`s and
    /// `extern component`s, and the built-in modules only a phone can do
    /// (ADR-017).
    #[serde(default)]
    pub natives: Vec<NativeDef>,
    /// The app's translations (ADR-024): (locale code, the JSON text of
    /// `locales/<code>.json`), by code.
    #[serde(default)]
    pub translations: Vec<(String, String)>,
    /// With words on ([`lower_with`]): every text with holes the program
    /// writes outside a view, by how it's written (`{total} this week`),
    /// so `twila i18n extract` can name what reaches a view built.
    #[serde(skip)]
    pub templates: Vec<String>,
    /// `env.<name>` for the environment the program was built for
    /// (ADR-028), each value sealed so the bundle doesn't carry it as
    /// plain text ([`seal`]). The build fills it in; lowering leaves it
    /// empty.
    #[serde(default)]
    pub env: Vec<EnvEntry>,
    /// twila.toml's sign-in providers (ADR-033): what `Auth.signIn` uses.
    #[serde(default)]
    pub auth: Vec<AuthProvider>,
    /// twila.toml's `[pay]` (ADR-043): what `Pay.request` asks the
    /// phone's wallet for. None when it has no `[pay]`.
    #[serde(default)]
    pub pay: Option<PayConfig>,
}

/// Apple Pay and Google Pay as twila.toml's `[pay]` sets them up (see
/// `twila_types::pay::PayConfig`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PayConfig {
    pub merchant: String,
    pub name: String,
    pub country: String,
    pub networks: Vec<String>,
    pub google: String,
    pub google_merchant: String,
    pub gateway: Vec<(String, String)>,
}

impl From<&twila_types::pay::PayConfig> for PayConfig {
    fn from(p: &twila_types::pay::PayConfig) -> PayConfig {
        PayConfig {
            merchant: p.merchant.clone(),
            name: p.name.clone(),
            country: p.country.clone(),
            networks: p.networks.clone(),
            google: p.google.clone(),
            google_merchant: p.google_merchant.clone(),
            gateway: p.gateway.clone(),
        }
    }
}

/// A sign-in provider from twila.toml's `[auth.<name>]`, resolved for each
/// platform (see `twila_types::auth::Provider`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AuthProvider {
    pub name: String,
    pub issuer: String,
    pub authorize: String,
    pub token: String,
    pub scopes: String,
    pub ios: String,
    pub android: String,
    pub web: String,
    pub redirect_ios: String,
    pub redirect_android: String,
}

impl From<&twila_types::auth::Provider> for AuthProvider {
    fn from(p: &twila_types::auth::Provider) -> AuthProvider {
        AuthProvider {
            name: p.name.clone(),
            issuer: p.issuer.clone(),
            authorize: p.authorize.clone(),
            token: p.token.clone(),
            scopes: p.scopes.clone(),
            ios: p.ios.clone(),
            android: p.android.clone(),
            web: p.web.clone(),
            redirect_ios: p.redirect_ios.clone(),
            redirect_android: p.redirect_android.clone(),
        }
    }
}

/// One `env.<name>` value: its kind (see `twila_types::env::EnvKind::tag`)
/// and its text, sealed.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnvEntry {
    pub name: String,
    pub kind: u8,
    /// Where the value's keystream starts: different for every value and
    /// every build.
    pub nonce: u64,
    pub sealed: Vec<u8>,
}

/// Seal `text` with `nonce`: XOR with a splitmix64 keystream. This keeps a
/// value out of the bundle as plain text, so `strings` or a secret scanner
/// run over an APK or IPA doesn't find it. It is not encryption: anyone
/// who reads this code and the bundle can open it (ADR-028).
pub fn seal(nonce: u64, text: &str) -> Vec<u8> {
    keystream(nonce, text.as_bytes())
}

impl Program {
    /// Build in the values of one environment (ADR-028), each sealed with
    /// its own nonce, new on every build.
    pub fn set_env(&mut self, values: &[twila_types::env::EnvValue]) {
        let clock = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let mut n = clock ^ (u64::from(std::process::id()) << 32);
        self.env = values
            .iter()
            .map(|v| {
                n = n
                    .wrapping_mul(0x5851_F42D_4C95_7F2D)
                    .wrapping_add(0x1405_7B7E_F767_814F);
                EnvEntry {
                    name: v.name.clone(),
                    kind: v.kind.tag(),
                    nonce: n,
                    sealed: seal(n, &v.text),
                }
            })
            .collect();
    }
}

/// What [`seal`] sealed.
pub fn unseal(nonce: u64, sealed: &[u8]) -> String {
    String::from_utf8_lossy(&keystream(nonce, sealed)).into_owned()
}

fn keystream(nonce: u64, bytes: &[u8]) -> Vec<u8> {
    let mut z = nonce ^ 0x6B65_6E74_6521_2026;
    let mut out = Vec::with_capacity(bytes.len());
    for chunk in bytes.chunks(8) {
        z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut k = z;
        k = (k ^ (k >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        k = (k ^ (k >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        k ^= k >> 31;
        out.extend(chunk.iter().zip(k.to_le_bytes()).map(|(b, k)| b ^ k));
    }
    out
}

/// A native function or component (ADR-017).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NativeDef {
    /// The module (`Wallet`, `haptics`) or component (`Stars`).
    pub module: String,
    /// The function; `init` for a component.
    pub name: String,
    pub component: bool,
    /// Declared in `std/core.twl`: the hosts implement it themselves.
    pub std: bool,
    pub params: Vec<NativeParam>,
    /// What the reply is decoded into; `None` when it gives nothing.
    pub ret: Option<Shape>,
    pub is_async: bool,
}

/// A parameter of a native function: its JSON shape, or for a
/// component's `fn(...)` parameter, the event's argument shapes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NativeParam {
    pub name: String,
    pub shape: Shape,
    pub event: Option<Vec<Shape>>,
    /// The declared default as JSON (`1.0`, `"medium"`, `null`), sent when
    /// the call leaves the argument out.
    #[serde(default)]
    pub default: Option<String>,
}

/// The built-in modules whose functions native code answers: they go
/// through the same bridge as an app's own (ADR-017). `module.name` is one
/// function of a module whose others the runtime answers.
pub const NATIVE_STD: &[&str] = &[
    "sound",
    "haptics",
    // `Share.image` is the runtime's: it draws the view first (ADR-044).
    "share.text",
    "share.file",
    "camera",
    "photos",
    "scanner",
    "audio",
    "location.current",
    "location.name",
    "picture.crop",
    "picture.cutout",
    "files.pick",
    "notifications",
    "permissions",
    "clipboard",
    "phone",
    "store",
    "link.open",
    "biometrics",
    "contacts",
    "calendar",
    "esim",
];

impl Program {
    /// The native function `module.name`, if it is one.
    pub fn native(&self, module: &str, name: &str) -> Option<&NativeDef> {
        self.natives
            .iter()
            .find(|n| n.module == module && n.name == name)
    }
}

/// The `state` a part of a view reads, so a change re-runs only the parts
/// that read it (ADR-005).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reads {
    /// Members of the instance in slot [`Reads::this`].
    pub state: Vec<u32>,
    /// Members of the app.
    pub app: Vec<u32>,
    /// Tables of stored entities, by [`TypeId`] (ADR-027).
    #[serde(default)]
    pub tables: Vec<u32>,
    /// It reads something that isn't tracked (a binding, a function
    /// value): it runs again after every change.
    pub any: bool,
    /// The function's slot that holds the instance it belongs to.
    pub this: Option<Slot>,
}

impl Reads {
    pub fn is_empty(&self) -> bool {
        self.state.is_empty() && self.app.is_empty() && self.tables.is_empty() && !self.any
    }
}

/// `color primary = #0B6E4F / #3DDC97`: kind, name, and the values as
/// written (`["#0B6E4F", "#3DDC97"]`, `["28", "bold"]`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ThemeToken {
    pub kind: String,
    pub name: String,
    pub values: Vec<String>,
}

/// A type as decoding sees it: what JSON fits it, and what it becomes.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    /// Anything: kept as it was parsed (a type parameter, `Map` values
    /// of unknown type, types decoding doesn't know).
    #[default]
    Any,
    Int,
    Float,
    Bool,
    Str,
    /// Text, made an `Id`.
    Id,
    /// An ISO 8601 date, or seconds since 1970.
    Date,
    /// Seconds, a number.
    Duration,
    /// `{"amount": 12.5, "currency": "GHS"}`
    Money,
    List(Box<Shape>),
    /// An object with text keys.
    Map(Box<Shape>),
    /// `null` or missing becomes `none`.
    Optional(Box<Shape>),
    /// A `type` or `entity` (an object), or an `enum` (a case's name, or an
    /// object with `case` and the case's fields). Field shapes are on its
    /// `TypeDef`, so a type can contain itself.
    Type(TypeId),
    /// A built-in `enum` (`PermissionStatus`): a case's name, as text.
    Token,
    /// A built-in interface a native reply fills in (`Product`,
    /// `Transaction`): an object, made a map of these fields, each fitted
    /// to its shape (ADR-036).
    Fields(Vec<(String, Shape)>),
    /// `{"latitude": 5.6, "longitude": -0.19, "accuracy": 12}`, a `Location`.
    Location,
    /// A list, each item kept once.
    Set(Box<Shape>),
}

impl Program {
    /// The program without function bodies: what a release build needs
    /// at run time (names, members, types), not the code itself.
    pub fn without_bodies(&self) -> Program {
        let mut p = self.clone();
        for f in &mut p.fns {
            f.body = Expr::Lit(Lit::Unit);
        }
        p
    }

    pub fn func(&self, f: FnId) -> &Func {
        &self.fns[f.index()]
    }
    pub fn ty(&self, t: TypeId) -> &TypeDef {
        &self.types[t.index()]
    }
    pub fn ui(&self, u: UiId) -> &UiDef {
        &self.uis[u.index()]
    }
    pub fn ui_named(&self, name: &str) -> Option<UiId> {
        self.uis
            .iter()
            .position(|u| u.name == name)
            .map(|i| UiId(i as u32))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Func {
    /// For stack traces: `pay`, `Checkout.submit`, `Counter.view`.
    pub name: String,
    pub params: Vec<Param>,
    /// Slots `params.len()..params.len() + captures` hold captured values.
    pub captures: u32,
    pub locals: Vec<LocalInfo>,
    pub is_async: bool,
    pub body: Expr,
    /// Where it's written, for crash reports: `checkout.twl:29`.
    pub at: String,
    /// A `view`, or a block of children in one: what shapes it, an index
    /// into [`Program::reads`]. For a spot, what its value reads.
    #[serde(default)]
    pub reads: Option<u32>,
    /// A view argument that reads `state`, made a closure: the runtime
    /// calls it to get the value, and again when what it reads changes.
    #[serde(default)]
    pub spot: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Param {
    pub name: String,
    /// Computes the default when the caller leaves this one out.
    pub default: Option<FnId>,
    /// `bind todo: Todo`: the caller passes a binding.
    pub bind: bool,
    /// Its type, for the release generator. Not in the embedded module.
    #[serde(skip)]
    pub shape: Shape,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LocalInfo {
    pub name: String,
    /// A `var` that a closure captures: it lives in a shared box so both
    /// see every change.
    pub boxed: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TypeDef {
    pub name: String,
    pub kind: TypeKind,
    pub fields: Vec<FieldDef>,
    pub cases: Vec<CaseDef>,
    /// Methods take the value as parameter 0.
    pub methods: Vec<(String, FnId)>,
    /// `stored entity`: its records are kept in a table on the phone
    /// (ADR-027), found by its `id` field.
    #[serde(default)]
    pub stored: bool,
}

impl TypeDef {
    pub fn method(&self, name: &str) -> Option<FnId> {
        self.methods.iter().find(|m| m.0 == name).map(|m| m.1)
    }
    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TypeKind {
    Type,
    Entity,
    Enum,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub default: Option<FnId>,
    pub shape: Shape,
    /// `indexed`: a column of its stored entity's table, so queries on it
    /// run in SQLite.
    #[serde(default)]
    pub indexed: bool,
    /// `was oldName`: what stored records called it before.
    #[serde(default)]
    pub was: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CaseDef {
    pub name: String,
    pub fields: Vec<String>,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UiKind {
    App,
    Screen,
    Component,
    Game,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct UiDef {
    pub name: String,
    pub kind: UiKind,
    /// `widget DataLeft(...)`: a component the phone also shows on the
    /// home screen and in Live Activities (ADR-045).
    #[serde(default)]
    pub widget: bool,
    pub params: Vec<Param>,
    /// In declaration order, so a member's index is the HIR's.
    pub members: Vec<UiMember>,
    /// Functions of the instance (parameter 0).
    pub view: Option<FnId>,
    pub on: Vec<(String, FnId)>,
    /// `on change(...)` handlers, in order (ADR-048).
    #[serde(default)]
    pub watches: Vec<Watch>,
    /// `start Checkout(cart: sampleCart)`: gives the first screen.
    pub start: Option<FnId>,
    /// `canvas(width: 360, ...)`: gives the canvas settings.
    pub canvas: Option<FnId>,
}

/// `on change(query, app.filter) { ... }`: after each event the runtime
/// reads `values` (functions of the instance) and runs `handler` when one
/// differs from what it read before. A run still going is cancelled first.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Watch {
    pub values: Vec<FnId>,
    pub handler: FnId,
}

impl UiDef {
    pub fn member(&self, name: &str) -> Option<u32> {
        self.members
            .iter()
            .position(|m| m.name() == Some(name))
            .map(|i| i as u32)
    }
    pub fn handler(&self, event: &str) -> Option<FnId> {
        self.on.iter().find(|h| h.0 == event).map(|h| h.1)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum UiMember {
    /// `init` takes the instance and gives the first value.
    State {
        name: String,
        /// Its type as written (`List<Todo>`): hot reload keeps the value
        /// only if this stays the same.
        ty: String,
        stored: bool,
        /// `secure stored state`: kept in the platform's keystore, not with
        /// the rest of stored state.
        #[serde(default)]
        secure: bool,
        init: Option<FnId>,
    },
    Derived {
        name: String,
        compute: FnId,
    },
    Let {
        name: String,
        init: FnId,
    },
    Fn {
        name: String,
        func: FnId,
    },
    /// A `view`, `on`, `start` or `canvas` (see [`UiDef`]).
    Other,
}

impl UiMember {
    pub fn name(&self) -> Option<&str> {
        match self {
            UiMember::State { name, .. }
            | UiMember::Derived { name, .. }
            | UiMember::Let { name, .. }
            | UiMember::Fn { name, .. } => Some(name),
            UiMember::Other => None,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ConstDef {
    pub name: String,
    pub init: FnId,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TestDef {
    pub name: String,
    pub func: FnId,
    /// The file it's written in, as the program names it
    /// (`examples/bank/app/screens/send.twl`), so `twila test` can say where
    /// each test lives and run one file's tests.
    pub file: String,
}

// ------------------------------------------------------------------ code

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Lit {
    Unit,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    None,
    /// `#0B6E4F`
    Color(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Nav {
    Go,
    /// `await go Pick()`: like `Go`, and gives a pending result that the
    /// screen fills when it closes (`back with value`, or `none`).
    GoWait,
    Replace,
    Back,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Expr {
    Lit(Lit),
    Local(Slot),
    /// Read through the binding in a slot (`todo` for `$todo in`).
    Deref(Box<Expr>),
    Let(Slot, Box<Expr>),
    /// A top-level `fn` as a value.
    FnRef(FnId),
    /// A method with its receiver, as a value.
    Bound(FnId, Box<Expr>),
    /// A standard-library function as a value: `http.get`.
    BuiltinFn(String, String),
    /// A built-in value like `input`.
    Global(String),
    Const(ConstId),
    /// The running app's instance (`app.best`).
    App,
    /// A `state`, `derived` or `let` of an app, screen, component or game.
    Member(Box<Expr>, u32),
    /// A parameter of an app, screen, component or game.
    UiParam(Box<Expr>, u32),
    Field {
        base: Box<Expr>,
        name: String,
        /// `a?.b`: `none` stays `none`.
        optional: bool,
    },
    Index(Box<Expr>, Box<Expr>),
    Call {
        callee: Callee,
        args: Vec<Option<Expr>>,
        /// Common view arguments (`gap:`, `padding:`, ...).
        extra: Vec<(String, Expr)>,
    },
    /// An enum case: `.paid(receipt: r)`, `PayStatus.idle`.
    Case(TypeId, u32, Vec<Expr>),
    /// A built-in enum case or theme token: `.center`, `.title`.
    Token(String),
    /// `.price` used as a function.
    KeyPath(String),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Unary(UnOp, Box<Expr>),
    Range {
        lo: Box<Expr>,
        hi: Box<Expr>,
        inclusive: bool,
    },
    /// String interpolation: each part is shown and joined.
    Concat(Vec<Expr>),
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Point(Box<Expr>, Box<Expr>),
    /// A closure: the function, and the slots (of this function) it captures.
    Closure(FnId, Vec<Slot>),
    /// Statements, then the value of the last one (`Unit` if empty).
    Block(Vec<Expr>),
    /// The children a builder block draws, flattened.
    Views(Vec<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `if let slot = value { then } else { else_ }`
    IfLet(Slot, Box<Expr>, Box<Expr>, Box<Expr>),
    Match(Box<Expr>, Vec<Arm>),
    While(Box<Expr>, Box<Expr>),
    For(Slot, Box<Expr>, Box<Expr>),
    /// `for` in a view: each item's views, flattened into one fragment.
    ///
    /// The item, what's iterated, what the item is told apart by (its
    /// `id`, or with `true` the whole value: a map's key), and the body.
    ForViews(Slot, Box<Expr>, Box<Expr>, bool, Box<Expr>),
    Break,
    Continue,
    Return(Box<Expr>),
    /// The call failed: pass the failure up.
    Try(Box<Expr>),
    Catch {
        expr: Box<Expr>,
        slot: Option<Slot>,
        handler: Box<Expr>,
    },
    Await(Box<Expr>),
    /// Run the closure on a worker and give its result.
    Background(Box<Expr>),
    /// `fail("reason")`: a bug.
    Fail(Vec<Expr>),
    Assign(Place, AssignOp, Box<Expr>),
    /// A method that changes a collection in place: `todos.append(todo)`.
    /// The changed collection is written back to the place.
    Mutate(Place, String, Vec<Option<Expr>>),
    Binding(Place),
    /// `go` and `replace`: the screen to show, then for `go ... as` how to
    /// show it (a `Presentation`); `back`: nothing.
    Nav(Nav, Vec<Expr>),
    /// `back to Menu`
    BackTo(UiId),
    Draw(Box<Expr>),
    /// Code the checker rejected or the lowering doesn't support yet. Runs as
    /// a crash with this message.
    Trap(String),
    /// The debugger's mark that a statement starts here (ADR-066): an index
    /// into [`Program::files`], the line, and whether it's a view being
    /// drawn rather than code that runs. Gives `Unit`.
    Stop {
        file: u32,
        line: u32,
        view: bool,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Callee {
    Fn(FnId),
    /// A method looked up at run time on the receiver (the first argument).
    Method(String),
    /// A standard-library function: (module, name). Constructors are `init`.
    Builtin(String, String),
    /// Make a `type` or `entity`.
    Ctor(TypeId),
    /// Make a screen or component: a view, or the target of `go`.
    Ui(UiId),
    /// A built-in view: `Column`, `Text`, ..., with its parameter names.
    View(String, Vec<String>),
    /// A function value.
    Value(Box<Expr>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Arm {
    pub pats: Vec<Pat>,
    pub body: Expr,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Pat {
    Wild,
    /// A case, and the slot each of its fields binds to (by position).
    Case(u32, Vec<Option<Slot>>),
    /// A built-in enum's case: `.center`.
    Token(String),
    Lit(Lit),
    /// `"card/{last4}"`: the text around the names (one more piece than
    /// names), and where each name's text goes.
    Text(Vec<String>, Vec<Slot>),
}

/// Something that can be assigned to or bound with `$`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Place {
    Local(Slot),
    /// Through the binding in a slot: `todo.done = true` for `$todo in`.
    Deref(Slot),
    Member(Box<Expr>, u32),
    /// A `bind` parameter: writes go to the caller's place.
    UiParam(Box<Expr>, u32),
    Field(Box<Place>, String),
    Index(Box<Place>, Box<Expr>),
    /// A field of a value that isn't a place (an entity: `makeRock().y = 0`).
    Value(Box<Expr>),
}

impl Expr {
    pub fn unit() -> Expr {
        Expr::Lit(Lit::Unit)
    }

    /// Visit this expression and every expression inside it.
    pub fn walk(&self, f: &mut dyn FnMut(&Expr)) {
        f(self);
        self.each_child(&mut |e| e.walk(f));
    }

    /// Visit the expressions directly inside this one (not those in the
    /// functions its closures name).
    pub fn each_child(&self, go: &mut dyn FnMut(&Expr)) {
        match self {
            Expr::Lit(_)
            | Expr::Local(_)
            | Expr::FnRef(_)
            | Expr::BuiltinFn(..)
            | Expr::Global(_)
            | Expr::Const(_)
            | Expr::App
            | Expr::Token(_)
            | Expr::KeyPath(_)
            | Expr::Closure(..)
            | Expr::Break
            | Expr::Continue
            | Expr::BackTo(_)
            | Expr::Stop { .. }
            | Expr::Trap(_) => {}
            Expr::Deref(e)
            | Expr::Let(_, e)
            | Expr::Bound(_, e)
            | Expr::Member(e, _)
            | Expr::UiParam(e, _)
            | Expr::Field { base: e, .. }
            | Expr::Unary(_, e)
            | Expr::Return(e)
            | Expr::Try(e)
            | Expr::Await(e)
            | Expr::Background(e)
            | Expr::Draw(e) => go(e),
            Expr::Index(a, b)
            | Expr::Binary(_, a, b)
            | Expr::Range { lo: a, hi: b, .. }
            | Expr::Point(a, b)
            | Expr::While(a, b)
            | Expr::For(_, a, b) => {
                go(a);
                go(b);
            }
            Expr::ForViews(_, over, key, _, body) => {
                go(over);
                go(key);
                go(body);
            }
            Expr::Call {
                callee,
                args,
                extra,
            } => {
                if let Callee::Value(v) = callee {
                    go(v);
                }
                args.iter().flatten().for_each(&mut *go);
                extra.iter().for_each(|(_, e)| go(e));
            }
            Expr::Case(_, _, es)
            | Expr::Concat(es)
            | Expr::List(es)
            | Expr::Block(es)
            | Expr::Views(es)
            | Expr::Fail(es) => es.iter().for_each(go),
            Expr::Map(kv) => kv.iter().for_each(|(k, v)| {
                go(k);
                go(v);
            }),
            Expr::If(a, b, c) | Expr::IfLet(_, a, b, c) => {
                go(a);
                go(b);
                go(c);
            }
            Expr::Match(s, arms) => {
                go(s);
                arms.iter().for_each(|a| go(&a.body));
            }
            Expr::Catch { expr, handler, .. } => {
                go(expr);
                go(handler);
            }
            Expr::Assign(p, _, v) => {
                p.walk(go);
                go(v);
            }
            Expr::Binding(p) => p.walk(go),
            Expr::Mutate(p, _, args) => {
                p.walk(go);
                args.iter().flatten().for_each(go);
            }
            Expr::Nav(_, e) => e.iter().for_each(go),
        }
    }

    /// [`Expr::each_child`], to change them.
    pub fn each_child_mut(&mut self, go: &mut dyn FnMut(&mut Expr)) {
        match self {
            Expr::Lit(_)
            | Expr::Local(_)
            | Expr::FnRef(_)
            | Expr::BuiltinFn(..)
            | Expr::Global(_)
            | Expr::Const(_)
            | Expr::App
            | Expr::Token(_)
            | Expr::KeyPath(_)
            | Expr::Closure(..)
            | Expr::Break
            | Expr::Continue
            | Expr::BackTo(_)
            | Expr::Stop { .. }
            | Expr::Trap(_) => {}
            Expr::Deref(e)
            | Expr::Let(_, e)
            | Expr::Bound(_, e)
            | Expr::Member(e, _)
            | Expr::UiParam(e, _)
            | Expr::Field { base: e, .. }
            | Expr::Unary(_, e)
            | Expr::Return(e)
            | Expr::Try(e)
            | Expr::Await(e)
            | Expr::Background(e)
            | Expr::Draw(e) => go(e),
            Expr::Index(a, b)
            | Expr::Binary(_, a, b)
            | Expr::Range { lo: a, hi: b, .. }
            | Expr::Point(a, b)
            | Expr::While(a, b)
            | Expr::For(_, a, b) => {
                go(a);
                go(b);
            }
            Expr::ForViews(_, over, key, _, body) => {
                go(over);
                go(key);
                go(body);
            }
            Expr::Call {
                callee,
                args,
                extra,
            } => {
                if let Callee::Value(v) = callee {
                    go(v);
                }
                args.iter_mut().flatten().for_each(&mut *go);
                extra.iter_mut().for_each(|(_, e)| go(e));
            }
            Expr::Case(_, _, es)
            | Expr::Concat(es)
            | Expr::List(es)
            | Expr::Block(es)
            | Expr::Views(es)
            | Expr::Fail(es) => es.iter_mut().for_each(go),
            Expr::Map(kv) => kv.iter_mut().for_each(|(k, v)| {
                go(k);
                go(v);
            }),
            Expr::If(a, b, c) | Expr::IfLet(_, a, b, c) => {
                go(a);
                go(b);
                go(c);
            }
            Expr::Match(s, arms) => {
                go(s);
                arms.iter_mut().for_each(|a| go(&mut a.body));
            }
            Expr::Catch { expr, handler, .. } => {
                go(expr);
                go(handler);
            }
            Expr::Assign(p, _, v) => {
                p.walk_mut(go);
                go(v);
            }
            Expr::Binding(p) => p.walk_mut(go),
            Expr::Mutate(p, _, args) => {
                p.walk_mut(go);
                args.iter_mut().flatten().for_each(go);
            }
            Expr::Nav(_, e) => e.iter_mut().for_each(go),
        }
    }
}

impl Place {
    /// Visit the expressions in this place.
    pub fn walk(&self, f: &mut dyn FnMut(&Expr)) {
        match self {
            Place::Local(_) | Place::Deref(_) => {}
            Place::Member(e, _) | Place::UiParam(e, _) | Place::Value(e) => f(e),
            Place::Field(p, _) => p.walk(f),
            Place::Index(p, i) => {
                p.walk(f);
                f(i);
            }
        }
    }

    /// [`Place::walk`], to change them.
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Expr)) {
        match self {
            Place::Local(_) | Place::Deref(_) => {}
            Place::Member(e, _) | Place::UiParam(e, _) | Place::Value(e) => f(e),
            Place::Field(p, _) => p.walk_mut(f),
            Place::Index(p, i) => {
                p.walk_mut(f);
                f(i);
            }
        }
    }
}
