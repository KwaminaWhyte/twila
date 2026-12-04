//! The built-in types and functions `std/core.kn` declares.

use std::cell::RefCell;
use std::rc::Rc;

use crate::value::{Iter, Object, Value, float};
use crate::{Crash, Host, Result, Vm, compare};

/// Fields of built-in values.
pub(crate) fn field(v: &Value, name: &str) -> Option<Value> {
    Some(match (v, name) {
        (Value::Str(s), "count") => Value::Int(s.chars().count() as i64),
        (Value::Str(s), "isEmpty") => Value::Bool(s.is_empty()),
        (Value::List(l) | Value::Set(l), "count") => Value::Int(l.len() as i64),
        (Value::List(l) | Value::Set(l), "isEmpty") => Value::Bool(l.is_empty()),
        (Value::List(l), "first") => l.first().cloned().unwrap_or(Value::None),
        (Value::List(l), "last") => l.last().cloned().unwrap_or(Value::None),
        (Value::Map(m), "count") => Value::Int(m.len() as i64),
        (Value::Map(m), "isEmpty") => Value::Bool(m.is_empty()),
        (Value::Map(m), "keys") => Value::list(m.iter().map(|e| e.0.clone()).collect()),
        (Value::Map(m), "values") => Value::list(m.iter().map(|e| e.1.clone()).collect()),
        (Value::Range(r, _), "start") => r.0.clone(),
        (Value::Range(r, _), "end") => r.1.clone(),
        (Value::Point(x, _), "x") => Value::Float(*x),
        (Value::Point(_, y), "y") => Value::Float(*y),
        (Value::Money(a, _), "amount") => Value::Float(*a),
        (Value::Money(_, c), "currency") => Value::Str(c.clone()),
        (Value::Duration(s), "seconds") => Value::Float(*s),
        _ => return None,
    })
}

fn arg(args: &[Value], i: usize) -> Value {
    match args.get(i) {
        Some(Value::Missing) | None => Value::Missing,
        Some(v) => v.clone(),
    }
}

fn f64_arg(args: &[Value], i: usize, default: f64) -> f64 {
    arg(args, i).as_f64().unwrap_or(default)
}

fn str_arg(args: &[Value], i: usize) -> String {
    arg(args, i).as_str().unwrap_or_default().to_string()
}

fn wrong(name: &str, v: &Value) -> Crash {
    Crash::new(format!("{} has no `{name}`", v.kind()))
}

/// A number in the range's bounds.
fn clamp(v: &Value, range: &Value) -> Option<Value> {
    let Value::Range(r, _) = range else {
        return None;
    };
    Some(match v {
        Value::Int(n) => Value::Int((*n).clamp(r.0.as_int()?, r.1.as_int()?.max(r.0.as_int()?))),
        _ => {
            let (lo, hi) = (r.0.as_f64()?, r.1.as_f64()?);
            Value::Float(v.as_f64()?.clamp(lo, hi.max(lo)))
        }
    })
}

impl Vm {
    /// `recv.name(args...)` on a built-in value; `args[0]` is `recv`.
    pub(crate) fn method(
        &self,
        name: &str,
        args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let recv = args[0].clone();
        let a = &args[1..];
        let call1 = |vm: &Vm, f: &Value, x: Value, host: &mut dyn Host| vm.call(f, vec![x], host);
        Ok(match (&recv, name) {
            // ------------------------------------------------ numbers
            (Value::Int(n), "format") => Value::Str(format_int(*n).into()),
            (Value::Int(n), "toFloat") => Value::Float(*n as f64),
            (Value::Int(n), "abs") => Value::Int(n.abs()),
            (Value::Int(n), "min") => Value::Int((*n).min(arg(a, 0).as_int().unwrap_or(*n))),
            (Value::Int(n), "max") => Value::Int((*n).max(arg(a, 0).as_int().unwrap_or(*n))),
            (Value::Int(_) | Value::Float(_), "clamp") => {
                clamp(&recv, &arg(a, 0)).ok_or_else(|| wrong(name, &recv))?
            }
            (Value::Float(x), "format") => Value::Str(format_float(*x).into()),
            (Value::Float(x), "floor") => Value::Int(x.floor() as i64),
            (Value::Float(x), "ceil") => Value::Int(x.ceil() as i64),
            (Value::Float(x), "round") => Value::Int(x.round() as i64),
            (Value::Float(x), "abs") => Value::Float(x.abs()),
            (Value::Float(x), "min") => Value::Float(x.min(f64_arg(a, 0, *x))),
            (Value::Float(x), "max") => Value::Float(x.max(f64_arg(a, 0, *x))),
            (Value::Money(..), "format") | (Value::Date(_), "format") => {
                Value::Str(recv.to_string().into())
            }
            (Value::Date(t), "adding") => Value::Date(t + f64_arg(a, 0, 0.0)),
            (Value::Point(x, y), "offset") => {
                let by = f64_arg(a, 0, 0.0);
                Value::Point(x + by, y + by)
            }
            // ------------------------------------------------ strings
            (Value::Str(s), "trim") => Value::str(s.trim()),
            (Value::Str(s), "lowercase") => Value::str(&s.to_lowercase()),
            (Value::Str(s), "uppercase") => Value::str(&s.to_uppercase()),
            (Value::Str(s), "contains") => Value::Bool(s.contains(&str_arg(a, 0))),
            (Value::Str(s), "startsWith") => Value::Bool(s.starts_with(&str_arg(a, 0))),
            (Value::Str(s), "split") => {
                let sep = str_arg(a, 0);
                Value::list(s.split(sep.as_str()).map(Value::str).collect())
            }
            (Value::Str(s), "replacing") => Value::str(&s.replace(&str_arg(a, 0), &str_arg(a, 1))),
            // ------------------------------------------------ lists
            (Value::List(l), "get") => {
                let i = arg(a, 0).as_int().unwrap_or(-1);
                usize::try_from(i)
                    .ok()
                    .and_then(|i| l.get(i))
                    .cloned()
                    .unwrap_or(Value::None)
            }
            (Value::List(l), "map") => {
                let f = arg(a, 0);
                let mut out = Vec::with_capacity(l.len());
                for x in l.iter() {
                    out.push(call1(self, &f, x.clone(), host)?);
                }
                Value::list(out)
            }
            (Value::List(l), "filter") => {
                let f = arg(a, 0);
                let mut out = Vec::new();
                for x in l.iter() {
                    if call1(self, &f, x.clone(), host)?.truthy() {
                        out.push(x.clone());
                    }
                }
                Value::list(out)
            }
            (Value::List(l), "find") => {
                let f = arg(a, 0);
                for x in l.iter() {
                    if call1(self, &f, x.clone(), host)?.truthy() {
                        return Ok(x.clone());
                    }
                }
                Value::None
            }
            (Value::List(l), "count") => {
                let f = arg(a, 0);
                let mut n = 0;
                for x in l.iter() {
                    if call1(self, &f, x.clone(), host)?.truthy() {
                        n += 1;
                    }
                }
                Value::Int(n)
            }
            (Value::List(l), "any") => {
                let f = arg(a, 0);
                for x in l.iter() {
                    if call1(self, &f, x.clone(), host)?.truthy() {
                        return Ok(Value::Bool(true));
                    }
                }
                Value::Bool(false)
            }
            (Value::List(l), "all") => {
                let f = arg(a, 0);
                for x in l.iter() {
                    if !call1(self, &f, x.clone(), host)?.truthy() {
                        return Ok(Value::Bool(false));
                    }
                }
                Value::Bool(true)
            }
            (Value::List(l), "sum") => {
                let f = arg(a, 0);
                let mut total: Option<Value> = None;
                for x in l.iter() {
                    let v = call1(self, &f, x.clone(), host)?;
                    total = Some(match total {
                        None => v,
                        Some(t) => crate::binary(kente_bytecode::mir::BinOp::Add, t, v)?,
                    });
                }
                total.unwrap_or(Value::Int(0))
            }
            (Value::List(l) | Value::Set(l), "contains") => Value::Bool(l.contains(&arg(a, 0))),
            (Value::List(l), "sorted") => {
                let f = arg(a, 0);
                let mut keyed = Vec::with_capacity(l.len());
                for x in l.iter() {
                    keyed.push((call1(self, &f, x.clone(), host)?, x.clone()));
                }
                keyed.sort_by(|p, q| compare(&p.0, &q.0).unwrap_or(std::cmp::Ordering::Equal));
                Value::list(keyed.into_iter().map(|p| p.1).collect())
            }
            (Value::Map(m), "get") => {
                let k = arg(a, 0);
                m.iter()
                    .find(|e| e.0 == k)
                    .map(|e| e.1.clone())
                    .unwrap_or(Value::None)
            }
            // ------------------------------------------------ objects
            (Value::Object(o), _) => return self.object_method(o, name, a, host),
            _ => return Err(wrong(name, &recv)),
        })
    }

    fn object_method(
        &self,
        o: &Rc<RefCell<Object>>,
        name: &str,
        a: &[Value],
        host: &mut dyn Host,
    ) -> Result<Value> {
        let kind = o.borrow().kind;
        match (kind, name) {
            ("Response", "text") => Ok(o.borrow().get("body").cloned().unwrap_or_default()),
            ("Response", "json") => {
                let body = o.borrow().get("body").cloned().unwrap_or_default();
                Ok(match &body {
                    Value::Str(s) => match crate::builtins::json::parse(s) {
                        Some(v) => v,
                        None => Value::Err(Rc::new(Object::value(
                            "HttpError",
                            vec![
                                ("message", Value::str("the response isn't valid JSON")),
                                ("status", Value::Int(0)),
                            ],
                        ))),
                    },
                    v => v.clone(),
                })
            }
            ("Timer", "fire") => {
                let dt = f64_arg(a, 0, 0.0);
                let mut ob = o.borrow_mut();
                let every = ob.get("every").and_then(Value::as_f64).unwrap_or(1.0);
                let left = ob.get("left").and_then(Value::as_f64).unwrap_or(every) - dt;
                let fired = left <= 0.0;
                ob.set(
                    "left",
                    Value::Float(if fired { left + every } else { left }),
                );
                Ok(Value::Bool(fired))
            }
            ("Sprite" | "Shape", "hits") => {
                let Value::Object(other) = arg(a, 0) else {
                    return Ok(Value::Bool(false));
                };
                let rect = |o: &Object| {
                    let g = |n| o.get(n).and_then(Value::as_f64).unwrap_or(0.0);
                    (g("x"), g("y"), g("width"), g("height"))
                };
                let (ax, ay, aw, ah) = rect(&o.borrow());
                let (bx, by, bw, bh) = rect(&other.borrow());
                Ok(Value::Bool(
                    (ax - bx).abs() * 2.0 < aw + bw && (ay - by).abs() * 2.0 < ah + bh,
                ))
            }
            ("Sprite", "move") => {
                if let Value::Point(dx, dy) = arg(a, 0) {
                    let mut ob = o.borrow_mut();
                    let x = ob.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                    let y = ob.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                    ob.set("x", Value::Float(x + dx));
                    ob.set("y", Value::Float(y + dy));
                }
                Ok(Value::Unit)
            }
            _ => {
                // An object the host made, like a test's `TestApp`.
                let mut args = vec![Value::Object(o.clone())];
                args.extend(a.iter().cloned());
                match host.call(self, kind, name, &args) {
                    Some(r) => r,
                    None => Err(Crash::new(format!("a {kind} has no `{name}`"))),
                }
            }
        }
    }

    /// A method that changes a collection: the changed one, and the result.
    pub(crate) fn mutate(
        &self,
        name: &str,
        c: Value,
        args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<(Value, Value)> {
        let c = self.deref(c, host)?;
        match c {
            Value::List(mut l) => {
                let r =
                    match name {
                        "append" => {
                            Rc::make_mut(&mut l).push(arg(&args, 0));
                            Value::Unit
                        }
                        "insert" => {
                            let at = arg(&args, 1).as_int().unwrap_or(0);
                            let len = l.len();
                            let at = usize::try_from(at).ok().filter(|i| *i <= len).ok_or_else(
                                || {
                                    Crash::new(format!(
                                        "can't insert at {at}: the list has {len} items"
                                    ))
                                },
                            )?;
                            Rc::make_mut(&mut l).insert(at, arg(&args, 0));
                            Value::Unit
                        }
                        "remove" => {
                            let at = arg(&args, 0).as_int().unwrap_or(-1);
                            let len = l.len();
                            let at =
                                usize::try_from(at)
                                    .ok()
                                    .filter(|i| *i < len)
                                    .ok_or_else(|| {
                                        Crash::new(format!(
                                            "index {at} is outside the list (it has {len} items)"
                                        ))
                                    })?;
                            Rc::make_mut(&mut l).remove(at)
                        }
                        "removeWhere" => {
                            let f = arg(&args, 0);
                            let mut keep = Vec::with_capacity(l.len());
                            for x in l.iter() {
                                if !self.call(&f, vec![x.clone()], host)?.truthy() {
                                    keep.push(x.clone());
                                }
                            }
                            l = Rc::new(keep);
                            Value::Unit
                        }
                        "clear" => {
                            l = Rc::new(Vec::new());
                            Value::Unit
                        }
                        _ => return Err(Crash::new(format!("a List has no `{name}`"))),
                    };
                Ok((Value::List(l), r))
            }
            Value::Map(mut m) => {
                let k = arg(&args, 0);
                match name {
                    "set" => {
                        let v = arg(&args, 1);
                        let mm = Rc::make_mut(&mut m);
                        match mm.iter_mut().find(|e| e.0 == k) {
                            Some(e) => e.1 = v,
                            None => mm.push((k, v)),
                        }
                    }
                    "remove" => Rc::make_mut(&mut m).retain(|e| e.0 != k),
                    "clear" => m = Rc::new(Vec::new()),
                    _ => return Err(Crash::new(format!("a Map has no `{name}`"))),
                }
                Ok((Value::Map(m), Value::Unit))
            }
            Value::Set(mut s) => {
                let x = arg(&args, 0);
                match name {
                    "insert" => {
                        if !s.contains(&x) {
                            Rc::make_mut(&mut s).push(x);
                        }
                    }
                    "remove" => Rc::make_mut(&mut s).retain(|e| *e != x),
                    "clear" => s = Rc::new(Vec::new()),
                    _ => return Err(Crash::new(format!("a Set has no `{name}`"))),
                }
                Ok((Value::Set(s), Value::Unit))
            }
            c => Err(wrong(name, &c)),
        }
    }

    /// A standard-library function: `id.new`, `money.GHS`, `http.get`, ...
    pub(crate) fn builtin(
        &self,
        module: &str,
        name: &str,
        args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        if let Some(r) = host.call(self, module, name, &args) {
            return r;
        }
        // A host without workers runs `background { }` right here.
        if (module, name) == ("background", "run") {
            return self.call(&arg(&args, 0), Vec::new(), host);
        }
        let a = &args;
        Ok(match (module, name) {
            ("id", "init") => Value::Id(str_arg(a, 0).into()),
            ("id", "new") => Value::Id(new_id().into()),
            ("date", "now") => Value::Date(now()),
            ("money", cur) => Value::Money(f64_arg(a, 0, 0.0), cur.into()),
            ("color", "rgb") => {
                let c = |i| arg(a, i).as_int().unwrap_or(0).clamp(0, 255);
                Value::Color(format!("#{:02X}{:02X}{:02X}", c(0), c(1), c(2)).into())
            }
            ("int", "parse") => match str_arg(a, 0).trim().parse::<i64>() {
                Ok(n) => Value::Int(n),
                Err(_) => parse_error(&str_arg(a, 0), "a whole number"),
            },
            ("float", "parse") => match str_arg(a, 0).trim().parse::<f64>() {
                Ok(x) => Value::Float(x),
                Err(_) => parse_error(&str_arg(a, 0), "a number"),
            },
            ("json", "encode") => Value::Str(json::encode(self, &arg(a, 0)).into()),
            ("json", "decode") => match json::parse(&str_arg(a, 0)) {
                Some(v) => v,
                None => Value::Err(Rc::new(Object::value(
                    "JsonError",
                    vec![("message", Value::str("this isn't valid JSON"))],
                ))),
            },
            ("global", "random") => match arg(a, 0) {
                Value::Range(r, inclusive) => match (&r.0, &r.1) {
                    (Value::Int(lo), Value::Int(hi)) => {
                        let hi = if inclusive { *hi } else { hi - 1 };
                        let span = (hi - lo + 1).max(1) as u64;
                        Value::Int(lo + (random() % span) as i64)
                    }
                    (lo, hi) => {
                        let (lo, hi) = (lo.as_f64().unwrap_or(0.0), hi.as_f64().unwrap_or(1.0));
                        Value::Float(lo + (random() as f64 / u64::MAX as f64) * (hi - lo))
                    }
                },
                _ => Value::Float(random() as f64 / u64::MAX as f64),
            },
            ("sprite", "init") | ("particles", "init") => {
                let (x, y) = point(&arg(a, 1));
                Object::value(
                    if module == "sprite" {
                        "Sprite"
                    } else {
                        "Particles"
                    },
                    vec![
                        ("image", arg(a, 0)),
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", Value::Float(32.0)),
                        ("height", Value::Float(32.0)),
                    ],
                )
            }
            ("shape", "circle") => {
                let r = f64_arg(a, 0, 0.0);
                let (x, y) = point(&arg(a, 1));
                Object::value(
                    "Shape",
                    vec![
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", Value::Float(2.0 * r)),
                        ("height", Value::Float(2.0 * r)),
                    ],
                )
            }
            ("shape", "rect") => {
                let (x, y) = point(&arg(a, 2));
                Object::value(
                    "Shape",
                    vec![
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", arg(a, 0)),
                        ("height", arg(a, 1)),
                    ],
                )
            }
            ("timer", "init") => {
                let every = f64_arg(a, 0, 1.0);
                Object::value(
                    "Timer",
                    vec![
                        ("every", Value::Float(every)),
                        ("left", Value::Float(every)),
                    ],
                )
            }
            ("stage", "canvas") => Value::Unit,
            ("device", "info") => Object::value(
                "DeviceInfo",
                vec![("model", Value::str("dev")), ("os", Value::str("kente"))],
            ),
            _ => {
                return Err(Crash::new(format!(
                    "`{module}.{name}` isn't available here"
                )));
            }
        })
    }
}

fn point(v: &Value) -> (f64, f64) {
    match v {
        Value::Point(x, y) => (*x, *y),
        _ => (0.0, 0.0),
    }
}

fn parse_error(text: &str, what: &str) -> Value {
    Value::Err(Rc::new(Object::value(
        "ParseError",
        vec![("message", Value::str(&format!("\"{text}\" isn't {what}")))],
    )))
}

/// `1234567` → "1,234,567"
fn format_int(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn format_float(x: f64) -> String {
    let s = format!("{x:.2}");
    let (whole, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let whole: i64 = whole.parse().unwrap_or(0);
    let sign = if x < 0.0 && whole == 0 { "-" } else { "" };
    let f = format!("{sign}{}.{frac}", format_int(whole));
    let t = f.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() {
        float(x)
    } else {
        t.to_string()
    }
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

thread_local! {
    static SEED: std::cell::Cell<u64> = const { std::cell::Cell::new(0x9E37_79B9_7F4A_7C15) };
}

/// Seed the dev VM's `random` and `Id.new()`, so tests are repeatable.
pub fn seed(s: u64) {
    SEED.with(|c| c.set(s.max(1)));
}

/// xorshift64*: fine for games and ids in dev builds.
fn random() -> u64 {
    SEED.with(|c| {
        let mut x = c.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        c.set(x);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    })
}

fn new_id() -> String {
    format!("{:016x}", random())
}

pub(crate) fn iter(v: Value) -> Result<Value> {
    let it = match v {
        Value::List(l) | Value::Set(l) => Iter::Items(l, 0),
        Value::Map(m) => Iter::Items(Rc::new(m.iter().map(|e| e.0.clone()).collect()), 0),
        Value::Range(r, inclusive) => {
            let (lo, hi) = (r.0.as_int().unwrap_or(0), r.1.as_int().unwrap_or(0));
            Iter::Ints(lo, if inclusive { hi + 1 } else { hi })
        }
        v => return Err(Crash::new(format!("can't loop over {}", v.kind()))),
    };
    Ok(Value::Iter(Rc::new(RefCell::new(it))))
}

pub(crate) fn next(it: &mut Iter) -> Option<Value> {
    match it {
        Iter::Items(items, i) => {
            let v = items.get(*i).cloned();
            *i += 1;
            v
        }
        Iter::Ints(lo, hi) => {
            if lo < hi {
                *lo += 1;
                Some(Value::Int(*lo - 1))
            } else {
                None
            }
        }
    }
}

/// Just enough JSON for the dev VM: decoded objects are maps with string
/// keys, so `receipt.id` works on them.
pub mod json {
    use std::rc::Rc;

    use crate::Vm;
    use crate::value::{Value, float};

    pub fn encode(vm: &Vm, v: &Value) -> String {
        let p = &vm.module.program;
        match v {
            Value::None | Value::Unit => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(x) => float(*x),
            Value::Str(s) | Value::Id(s) | Value::Token(s) | Value::Color(s) => quote(s),
            Value::Money(a, c) => format!("{{\"amount\":{},\"currency\":{}}}", float(*a), quote(c)),
            Value::List(l) | Value::Set(l) => {
                let items: Vec<String> = l.iter().map(|x| encode(vm, x)).collect();
                format!("[{}]", items.join(","))
            }
            Value::Map(m) => {
                let items: Vec<String> = m
                    .iter()
                    .map(|(k, v)| format!("{}:{}", quote(&k.to_string()), encode(vm, v)))
                    .collect();
                format!("{{{}}}", items.join(","))
            }
            Value::Record(t, fields) => {
                let td = p.ty(*t);
                let items: Vec<String> = td
                    .fields
                    .iter()
                    .zip(fields.iter())
                    .map(|(f, v)| format!("{}:{}", quote(&f.name), encode(vm, v)))
                    .collect();
                format!("{{{}}}", items.join(","))
            }
            v => quote(&v.to_string()),
        }
    }

    fn quote(s: &str) -> String {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    pub fn parse(s: &str) -> Option<Value> {
        let mut p = Parser {
            s: s.as_bytes(),
            i: 0,
        };
        let v = p.value()?;
        p.ws();
        (p.i == p.s.len()).then_some(v)
    }

    struct Parser<'a> {
        s: &'a [u8],
        i: usize,
    }

    impl Parser<'_> {
        fn ws(&mut self) {
            while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
        }
        fn eat(&mut self, c: u8) -> bool {
            self.ws();
            if self.s.get(self.i) == Some(&c) {
                self.i += 1;
                true
            } else {
                false
            }
        }
        fn value(&mut self) -> Option<Value> {
            self.ws();
            match *self.s.get(self.i)? {
                b'{' => {
                    self.i += 1;
                    let mut kv = Vec::new();
                    if !self.eat(b'}') {
                        loop {
                            self.ws();
                            let Value::Str(k) = self.string()? else {
                                return None;
                            };
                            if !self.eat(b':') {
                                return None;
                            }
                            let v = self.value()?;
                            kv.push((Value::Str(k), v));
                            if self.eat(b'}') {
                                break;
                            }
                            if !self.eat(b',') {
                                return None;
                            }
                        }
                    }
                    Some(Value::Map(Rc::new(kv)))
                }
                b'[' => {
                    self.i += 1;
                    let mut items = Vec::new();
                    if !self.eat(b']') {
                        loop {
                            items.push(self.value()?);
                            if self.eat(b']') {
                                break;
                            }
                            if !self.eat(b',') {
                                return None;
                            }
                        }
                    }
                    Some(Value::list(items))
                }
                b'"' => self.string(),
                b't' => self.word("true", Value::Bool(true)),
                b'f' => self.word("false", Value::Bool(false)),
                b'n' => self.word("null", Value::None),
                _ => {
                    let start = self.i;
                    while self.i < self.s.len()
                        && matches!(
                            self.s[self.i],
                            b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                        )
                    {
                        self.i += 1;
                    }
                    let t = std::str::from_utf8(&self.s[start..self.i]).ok()?;
                    if let Ok(n) = t.parse::<i64>() {
                        Some(Value::Int(n))
                    } else {
                        t.parse::<f64>().ok().map(Value::Float)
                    }
                }
            }
        }
        fn word(&mut self, w: &str, v: Value) -> Option<Value> {
            if self.s[self.i..].starts_with(w.as_bytes()) {
                self.i += w.len();
                Some(v)
            } else {
                None
            }
        }
        fn string(&mut self) -> Option<Value> {
            if self.s.get(self.i) != Some(&b'"') {
                return None;
            }
            self.i += 1;
            let mut out = Vec::new();
            loop {
                let c = *self.s.get(self.i)?;
                self.i += 1;
                match c {
                    b'"' => break,
                    b'\\' => {
                        let e = *self.s.get(self.i)?;
                        self.i += 1;
                        match e {
                            b'n' => out.push(b'\n'),
                            b't' => out.push(b'\t'),
                            b'r' => out.push(b'\r'),
                            b'u' => {
                                let hex =
                                    std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                                self.i += 4;
                                let ch = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
                                let mut buf = [0; 4];
                                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                            }
                            e => out.push(e),
                        }
                    }
                    c => out.push(c),
                }
            }
            Some(Value::Str(String::from_utf8(out).ok()?.into()))
        }
    }
}
