//! Run-time values. `type`s are copy-on-write (`Rc` + `make_mut`); entities
//! and built-in objects like `Sprite` are shared (`Rc<RefCell>`), ADR-004.

use std::cell::RefCell;
use std::fmt::{self, Write};
use std::rc::Rc;

use kente_bytecode::mir::{FnId, TypeId, UiId};

/// A live app, screen, component or game, owned by the runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceId(pub u32);

#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Unit,
    /// An argument left out; replaced by the default before use.
    Missing,
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Id(Rc<str>),
    /// Seconds since 1970.
    Date(f64),
    /// Seconds.
    Duration(f64),
    /// An exact amount in the currency's smallest unit (pesewas for GHS,
    /// francs for XOF), and the currency's code.
    Money(i64, Rc<str>),
    Color(Rc<str>),
    Point(f64, f64),
    Range(Rc<(Value, Value)>, bool),
    List(Rc<Vec<Value>>),
    Map(Rc<Vec<(Value, Value)>>),
    Set(Rc<Vec<Value>>),
    /// A `type`.
    Record(TypeId, Rc<Vec<Value>>),
    /// An `entity`.
    Entity(TypeId, Rc<RefCell<Vec<Value>>>),
    /// An `enum` case.
    Case(TypeId, u32, Rc<Vec<Value>>),
    /// A built-in object: `Sprite`, `Response`, `HttpError`, ...
    Object(Rc<RefCell<Object>>),
    /// A built-in enum case or theme token: `.center`, `.title`.
    Token(Rc<str>),
    /// `.price` as a function.
    KeyPath(Rc<str>),
    Closure(Rc<Closure>),
    Bound(FnId, Rc<Value>),
    BuiltinFn(Rc<str>, Rc<str>),
    /// The shared home of a `var` captured by a closure.
    Box(Rc<RefCell<Value>>),
    Binding(Rc<Binding>),
    Instance(InstanceId),
    View(Rc<ViewNode>),
    /// A screen or component with its arguments.
    Ui(Rc<UiRef>),
    Fragment(Rc<Vec<Value>>),
    Iter(Rc<RefCell<Iter>>),
    /// A call that failed with this error (`T ! E`).
    Err(Rc<Value>),
    /// The result of an async call the host hasn't finished.
    Pending(u64),
}

#[derive(Debug)]
pub struct Closure {
    pub func: FnId,
    pub captures: Vec<Value>,
}

#[derive(Debug, Clone)]
pub struct Object {
    pub kind: &'static str,
    pub fields: Vec<(&'static str, Value)>,
}

impl Object {
    pub fn value(kind: &'static str, fields: Vec<(&'static str, Value)>) -> Value {
        Value::Object(Rc::new(RefCell::new(Object { kind, fields })))
    }
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|f| f.0 == name).map(|f| &f.1)
    }
    pub fn set(&mut self, name: &str, v: Value) -> bool {
        match self.fields.iter_mut().find(|f| f.0 == name) {
            Some(f) => {
                f.1 = v;
                true
            }
            None => false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Binding {
    pub root: Root,
    pub path: Vec<Seg>,
}

#[derive(Debug, Clone)]
pub enum Root {
    Member(InstanceId, u32),
    Box(Rc<RefCell<Value>>),
    /// Read-only.
    Value(Value),
}

#[derive(Debug, Clone)]
pub enum Seg {
    Field(Rc<str>),
    Index(Value),
}

#[derive(Debug)]
pub struct ViewNode {
    pub kind: Rc<str>,
    pub props: Vec<(Rc<str>, Value)>,
}

impl ViewNode {
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props.iter().find(|p| &*p.0 == name).map(|p| &p.1)
    }
}

#[derive(Debug)]
pub struct UiRef {
    pub ui: UiId,
    pub args: Vec<Value>,
    /// View arguments given where it's used: `Trash(says: "Delete")`.
    pub props: Vec<(Rc<str>, Value)>,
}

#[derive(Debug)]
pub enum Iter {
    Items(Rc<Vec<Value>>, usize),
    Ints(i64, i64),
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(s.into())
    }

    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(items))
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Value::None)
    }

    pub fn truthy(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(n) => Some(*n as f64),
            Value::Float(f) => Some(*f),
            Value::Duration(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            Value::Float(f) => Some(*f as i64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) | Value::Id(s) | Value::Token(s) => Some(s),
            _ => None,
        }
    }

    /// What a user would call this kind of value, for crash messages.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Unit => "nothing",
            Value::Missing => "a missing argument",
            Value::None => "none",
            Value::Bool(_) => "a Bool",
            Value::Int(_) => "an Int",
            Value::Float(_) => "a Float",
            Value::Str(_) => "a String",
            Value::Id(_) => "an Id",
            Value::Date(_) => "a Date",
            Value::Duration(_) => "a Duration",
            Value::Money(..) => "Money",
            Value::Color(_) => "a Color",
            Value::Point(..) => "a Point",
            Value::Range(..) => "a Range",
            Value::List(_) => "a List",
            Value::Map(_) => "a Map",
            Value::Set(_) => "a Set",
            Value::Record(..) => "a type",
            Value::Entity(..) => "an entity",
            Value::Case(..) => "an enum case",
            Value::Object(_) => "a built-in object",
            Value::Token(_) => "a token",
            Value::KeyPath(_) => "a key path",
            Value::Closure(_) | Value::Bound(..) | Value::BuiltinFn(..) => "a function",
            Value::Box(_) => "a box",
            Value::Binding(_) => "a binding",
            Value::Instance(_) => "a screen",
            Value::View(_) => "a view",
            Value::Ui(_) => "a screen or component",
            Value::Fragment(_) => "views",
            Value::Iter(_) => "an iterator",
            Value::Err(_) => "a failure",
            Value::Pending(_) => "a pending result",
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        use Value::*;
        match (self, other) {
            (Unit, Unit) | (None, None) | (Missing, Missing) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a == b,
            (Int(a), Float(b)) | (Float(b), Int(a)) => *a as f64 == *b,
            (Str(a), Str(b)) | (Id(a), Id(b)) | (Color(a), Color(b)) | (Token(a), Token(b)) => {
                a == b
            }
            (Date(a), Date(b)) | (Duration(a), Duration(b)) => a == b,
            (Money(a, c), Money(b, d)) => a == b && c == d,
            (Point(a, b), Point(c, d)) => a == c && b == d,
            (Range(a, i), Range(b, j)) => a == b && i == j,
            (List(a), List(b)) | (Set(a), Set(b)) => a == b,
            (Map(a), Map(b)) => a == b,
            (Record(t, a), Record(u, b)) => t == u && a == b,
            (Entity(_, a), Entity(_, b)) => Rc::ptr_eq(a, b),
            (Case(t, k, a), Case(u, l, b)) => t == u && k == l && a == b,
            (Object(a), Object(b)) => Rc::ptr_eq(a, b),
            (Instance(a), Instance(b)) => a == b,
            _ => false,
        }
    }
}

/// How `"{x}"` shows a value.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Unit => Ok(()),
            Value::None => f.write_str("none"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(n) => write!(f, "{n}"),
            Value::Float(x) => f.write_str(&float(*x)),
            Value::Str(s) | Value::Id(s) | Value::Token(s) | Value::Color(s) => f.write_str(s),
            Value::Date(t) => write!(f, "{}", date(*t)),
            Value::Duration(s) => write!(f, "{}", duration_text(*s)),
            Value::Money(a, c) => write!(f, "{c} {}", money_text(*a, c)),
            Value::Point(x, y) => write!(f, "({}, {})", float(*x), float(*y)),
            Value::Range(r, inc) => write!(f, "{}{}{}", r.0, if *inc { ".." } else { "..<" }, r.1),
            Value::List(items) | Value::Set(items) => {
                f.write_char('[')?;
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_char(']')
            }
            Value::Map(kv) => {
                f.write_char('[')?;
                for (i, (k, v)) in kv.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                if kv.is_empty() {
                    f.write_char(':')?;
                }
                f.write_char(']')
            }
            Value::Err(e) => write!(f, "{e}"),
            v => f.write_str(v.kind()),
        }
    }
}

/// `2.5` → "2.5", `2.0` → "2", like people write numbers.
pub fn float(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        let s = format!("{x:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// `2026-12-03`
/// The device's offset from UTC, in seconds; the host sets it. Dates are
/// stored in UTC and shown, and split into fields, in local time.
static UTC_OFFSET: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub fn set_utc_offset(seconds: i64) {
    UTC_OFFSET.store(seconds, std::sync::atomic::Ordering::Relaxed);
}

/// What `device.info()` gives: the phone's model ("iPhone17,1", "Pixel 8")
/// and system ("ios", "android"), as its host says at start. Elsewhere
/// (tests, the preview) it's "dev" and "kente".
static DEVICE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn set_device(model: &str, os: &str) {
    if let Ok(mut d) = DEVICE.lock() {
        *d = Some((model.to_string(), os.to_string()));
    }
}

pub fn device() -> (String, String) {
    DEVICE
        .lock()
        .ok()
        .and_then(|d| d.clone())
        .unwrap_or_else(|| ("dev".into(), "kente".into()))
}

/// Local (year, month, day, hour, minute, second, weekday 1 = Monday).
pub fn date_parts(t: f64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let local = t.floor() as i64 + UTC_OFFSET.load(std::sync::atomic::Ordering::Relaxed);
    let (days, rem) = (local.div_euclid(86_400), local.rem_euclid(86_400));
    let (y, m, d) = civil(days);
    // 1970-01-01 was a Thursday.
    let weekday = (days + 3).rem_euclid(7) + 1;
    (y, m, d, rem / 3600, rem / 60 % 60, rem % 60, weekday)
}

/// `text` percent-encoded for a web address: letters, digits and `-._~`
/// stay as they are, every other byte of its UTF-8 is `%XX`
/// (`s.urlEncoded()`, and `http`'s `query:`).
pub fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// "1 h 5 min", "45 s", "2 days".
pub fn duration_text(s: f64) -> String {
    let neg = if s < 0.0 { "-" } else { "" };
    let s = s.abs();
    let (d, h, m) = (
        (s / 86_400.0).floor(),
        (s % 86_400.0 / 3600.0).floor(),
        (s % 3600.0 / 60.0).floor(),
    );
    let text = if d >= 1.0 {
        let unit = if d == 1.0 { "day" } else { "days" };
        if h >= 1.0 {
            format!("{d} {unit} {h} h")
        } else {
            format!("{d} {unit}")
        }
    } else if h >= 1.0 {
        if m >= 1.0 {
            format!("{h} h {m} min")
        } else {
            format!("{h} h")
        }
    } else if m >= 1.0 {
        format!("{m} min")
    } else {
        format!("{} s", float((s * 10.0).round() / 10.0))
    };
    format!("{neg}{text}")
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn date(t: f64) -> String {
    let (y, m, d, ..) = date_parts(t);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Digits after the point in a currency's amounts.
pub fn money_decimals(currency: &str) -> u32 {
    match currency {
        "XOF" | "XAF" | "UGX" | "RWF" | "JPY" | "KRW" | "VND" | "CLP" => 0,
        "BHD" | "KWD" | "OMR" | "JOD" | "TND" | "LYD" | "IQD" => 3,
        _ => 2,
    }
}

/// Money from an amount in whole units: 12.5 GHS is 1250 pesewas. Rounds
/// to the nearest smallest unit.
pub fn money(amount: f64, currency: &str) -> Value {
    let scale = 10f64.powi(money_decimals(currency) as i32);
    Value::Money((amount * scale).round() as i64, currency.into())
}

/// The amount in whole units, for arithmetic with other numbers.
pub fn money_amount(minor: i64, currency: &str) -> f64 {
    minor as f64 / 10f64.powi(money_decimals(currency) as i32)
}

/// "1,295.50": grouped thousands, the currency's decimals.
pub fn money_text(minor: i64, currency: &str) -> String {
    let d = money_decimals(currency);
    let scale = 10i64.pow(d);
    let (whole, frac) = (
        minor.unsigned_abs() / scale as u64,
        minor.unsigned_abs() % scale as u64,
    );
    let digits = whole.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if minor < 0 { "-" } else { "" };
    if d == 0 {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}.{frac:0w$}", w = d as usize)
    }
}
