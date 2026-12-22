//! The built-in types and functions `std/core.twl` declares.

use std::cell::RefCell;
use std::rc::Rc;

use unicode_segmentation::UnicodeSegmentation;

use crate::value::{Iter, Object, Value};
use crate::{Crash, Host, Result, Vm, compare};

/// Fields of built-in values.
pub(crate) fn field(v: &Value, name: &str) -> Option<Value> {
    Some(match (v, name) {
        (Value::Str(s), "count") => Value::Int(characters(s).count() as i64),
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
        (Value::Money(a, c), "amount") => Value::Float(crate::value::money_amount(*a, c)),
        (Value::Money(_, c), "currency") => Value::Str(c.clone()),
        (Value::Duration(s), "seconds") => Value::Float(*s),
        (Value::Duration(s), "minutes") => Value::Float(*s / 60.0),
        (Value::Duration(s), "hours") => Value::Float(*s / 3600.0),
        (Value::Duration(s), "days") => Value::Float(*s / 86_400.0),
        (Value::Date(t), "iso") => Value::str(&json::iso(*t)),
        (Value::Date(t), "week") => Value::Int(crate::value::iso_week(*t)),
        (Value::Date(t), field @ ("year" | "month" | "day" | "hour" | "minute" | "weekday")) => {
            let (y, mo, d, h, mi, _, wd) = crate::value::date_parts(*t);
            Value::Int(match field {
                "year" => y,
                "month" => mo,
                "day" => d,
                "hour" => h,
                "minute" => mi,
                _ => wd,
            })
        }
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

/// The characters a person sees: "👍🏽" and "é" are one each, however many
/// code points they're made of.
pub(crate) fn characters(s: &str) -> impl Iterator<Item = &str> {
    // ASCII, most text there is, needs no table. "\r\n" is one character.
    let ascii = s.is_ascii() && !s.contains('\r');
    let (plain, rest) = if ascii { (s, "") } else { ("", s) };
    plain
        .char_indices()
        .map(|(i, _)| &plain[i..i + 1])
        .chain(rest.graphemes(true))
}

/// A `Float` rounded to a whole number, as an `Int`. One too big for an
/// `Int` traps, like any overflow; "not a number" (0.0 / 0.0) is 0.
fn whole(x: f64) -> Result<Value> {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0; // 2^63
    if x.is_nan() || (-LIMIT..LIMIT).contains(&x) {
        return Ok(Value::Int(x as i64));
    }
    Err(crate::overflow())
}

/// A number in the range's bounds.
fn clamp(v: &Value, range: &Value) -> Option<Value> {
    let Value::Range(r, inclusive) = range else {
        return None;
    };
    Some(match v {
        Value::Int(n) => {
            let (lo, hi) = (r.0.as_int()?, r.1.as_int()?);
            // `1..<5` ends at 4.
            let hi = if *inclusive { hi } else { hi.saturating_sub(1) };
            Value::Int((*n).clamp(lo, hi.max(lo)))
        }
        _ => {
            // Not `f64::clamp`, which panics when a bound isn't a number.
            let (x, lo, hi) = (v.as_f64()?, r.0.as_f64()?, r.1.as_f64()?);
            let hi = hi.max(lo);
            Value::Float(if x < lo {
                lo
            } else if x > hi {
                hi
            } else {
                x
            })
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
        // `(1..10).map { ... }`: a range of whole numbers works as the list
        // of them.
        if let (Value::Range(r, inclusive), "contains") = (&args[0], name) {
            let x = arg(&args[1..], 0).as_f64();
            let (lo, hi) = (r.0.as_f64(), r.1.as_f64());
            return Ok(Value::Bool(match (x, lo, hi) {
                (Some(x), Some(lo), Some(hi)) => {
                    lo <= x && if *inclusive { x <= hi } else { x < hi }
                }
                _ => false,
            }));
        }
        if let Value::Range(r, inclusive) = &args[0]
            && RANGE_AS_LIST.contains(&name)
        {
            let (Value::Int(lo), Value::Int(hi)) = (&r.0, &r.1) else {
                return Err(Crash::new(format!(
                    "`{name}` needs a range of whole numbers, like 1..10"
                )));
            };
            // Wider than an `Int`: the ends can be as far apart as they like.
            let (lo, hi) = (*lo as i128, *hi as i128 - i128::from(!*inclusive));
            if hi - lo > 10_000_000 {
                return Err(Crash::new(format!("{lo}..{hi} is too long to list")));
            }
            let mut args = args;
            args[0] = Value::list((lo..=hi).map(|n| Value::Int(n as i64)).collect());
            if name == "toList" {
                return Ok(args.swap_remove(0));
            }
            return self.method(name, args, host);
        }
        let recv = args[0].clone();
        let a = &args[1..];
        let call1 = |vm: &Vm, f: &Value, x: Value, host: &mut dyn Host| {
            let mut a = vm.stack();
            a.push(x);
            vm.call(f, a, host)
        };
        Ok(match (&recv, name) {
            // ------------------------------------------------ numbers
            (Value::Int(n), "format") => Value::Str(self.locale().int(*n).into()),
            (Value::Int(n), "toFloat") => Value::Float(*n as f64),
            (Value::Int(n), "abs") => Value::Int(n.checked_abs().ok_or_else(crate::overflow)?),
            (Value::Int(n), "min") => Value::Int((*n).min(arg(a, 0).as_int().unwrap_or(*n))),
            (Value::Int(n), "max") => Value::Int((*n).max(arg(a, 0).as_int().unwrap_or(*n))),
            (Value::Int(_) | Value::Float(_), "clamp") => {
                clamp(&recv, &arg(a, 0)).ok_or_else(|| wrong(name, &recv))?
            }
            (Value::Float(x), "format") => match arg(a, 0).as_int() {
                Some(d) => Value::Str(self.locale().places(*x, d.clamp(0, 12) as usize).into()),
                None => Value::Str(self.locale().float(*x).into()),
            },
            (Value::Float(x), "floor") => whole(x.floor())?,
            (Value::Float(x), "ceil") => whole(x.ceil())?,
            (Value::Float(x), "round") => whole(x.round())?,
            (Value::Float(x), "abs") => Value::Float(x.abs()),
            (Value::Float(x), "min") => Value::Float(x.min(f64_arg(a, 0, *x))),
            (Value::Float(x), "max") => Value::Float(x.max(f64_arg(a, 0, *x))),
            (Value::Float(x), "sqrt") => Value::Float(x.max(0.0).sqrt()),
            (Value::Float(x), "pow") => Value::Float(x.powf(f64_arg(a, 0, 1.0))),
            (Value::Float(x), "sin") => Value::Float(x.to_radians().sin()),
            (Value::Float(x), "cos") => Value::Float(x.to_radians().cos()),
            (Value::Money(minor, cur), "format") => {
                Value::Str(self.locale().money(*minor, cur).into())
            }
            (Value::Date(t), "format") => {
                let style = match arg(a, 0) {
                    Value::Token(s) => s.to_string(),
                    _ => "date".to_string(),
                };
                // Relative time counts from the app's clock (a test's too).
                let now = if style == "relative" {
                    match self.builtin("date", "now", Vec::new(), host)? {
                        Value::Date(n) => n,
                        _ => now(),
                    }
                } else {
                    *t
                };
                Value::Str(self.locale().date_as(*t, &style, now).into())
            }
            (Value::Duration(d), "format") => Value::Str(self.locale().duration(*d).into()),
            (Value::Date(t), "adding") => match arg(a, 0) {
                Value::Duration(d) => Value::Date(t + d),
                v => Value::Date(t + v.as_f64().unwrap_or(0.0)),
            },
            (Value::Date(t), "addingDays") => {
                let (y, m, d, h, mi, ..) = crate::value::date_parts(*t);
                let n = arg(a, 0).as_int().unwrap_or(0);
                let day = crate::value::date_from(y, m, d.saturating_add(n), h, mi);
                Value::Date(day + t.rem_euclid(60.0))
            }
            (Value::Date(t), "addingMonths") => Value::Date(crate::value::add_months(
                *t,
                arg(a, 0).as_int().unwrap_or(0),
            )),
            (Value::Date(t), "startOfDay") => {
                let (y, m, d, ..) = crate::value::date_parts(*t);
                Value::Date(crate::value::date_from(y, m, d, 0, 0))
            }
            (Value::Point(x, y), "distance") => {
                let (tx, ty) = point(&arg(a, 0));
                Value::Float((tx - x).hypot(ty - y))
            }
            (Value::Point(x, y), "angle") => {
                let (tx, ty) = point(&arg(a, 0));
                Value::Float((ty - y).atan2(tx - x).to_degrees())
            }
            (Value::Point(x, y), "offset") => {
                let by = f64_arg(a, 0, 0.0);
                Value::Point(x + by, y + by)
            }
            // ------------------------------------------------ strings
            (Value::Str(s), "trim") => Value::str(s.trim()),
            (Value::Str(s), "urlEncoded") => Value::str(&crate::value::url_encode(s)),
            (Value::Str(s), "lowercase") => Value::str(&s.to_lowercase()),
            (Value::Str(s), "uppercase") => Value::str(&s.to_uppercase()),
            (Value::Str(s), "contains") => Value::Bool(s.contains(&str_arg(a, 0))),
            (Value::Str(s), "startsWith") => Value::Bool(s.starts_with(&str_arg(a, 0))),
            (Value::Str(s), "endsWith") => Value::Bool(s.ends_with(&str_arg(a, 0))),
            (Value::Str(s), "split") => {
                let sep = str_arg(a, 0);
                if sep.is_empty() {
                    // Between every two characters.
                    Value::list(characters(s).map(Value::str).collect())
                } else {
                    Value::list(s.split(sep.as_str()).map(Value::str).collect())
                }
            }
            (Value::Str(s), "replacing") => Value::str(&s.replace(&str_arg(a, 0), &str_arg(a, 1))),
            // The first `count` characters: "Ama".take(1) is "A".
            (Value::Str(s), "take") => {
                let n = usize::try_from(arg(a, 0).as_int().unwrap_or(0)).unwrap_or(0);
                Value::str(&characters(s).take(n).collect::<String>())
            }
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
                        Some(t) => crate::binary(twila_bytecode::mir::BinOp::Add, t, v)?,
                    });
                }
                // An empty list sums to the zero the checker asked for
                // (`0.0` for a `Float`), else `0`.
                total.unwrap_or(match arg(a, 1) {
                    Value::Missing => Value::Int(0),
                    zero => zero,
                })
            }
            (Value::List(l) | Value::Set(l), "contains") => Value::Bool(l.contains(&arg(a, 0))),
            // `["a", "b"].join(", ")`: each item as text, `separator` between.
            (Value::List(l), "join") => {
                let sep = match a.first() {
                    Some(Value::Missing) | None => ", ".to_string(),
                    _ => str_arg(a, 0),
                };
                let parts: Vec<String> = l.iter().map(|v| self.show(v)).collect();
                Value::str(&parts.join(&sep))
            }
            (Value::List(l), "reversed") => Value::list(l.iter().rev().cloned().collect()),
            // The first `count` items, or all of them when there are fewer.
            (Value::List(l), "drop") => {
                let n = usize::try_from(arg(a, 0).as_int().unwrap_or(0)).unwrap_or(0);
                Value::list(l.iter().skip(n).cloned().collect())
            }
            (Value::List(l), "take") => {
                let n = usize::try_from(arg(a, 0).as_int().unwrap_or(0)).unwrap_or(0);
                Value::list(l.iter().take(n).cloned().collect())
            }
            // The smallest or largest item, by itself or by `by:`; the
            // first of equals; `none` for an empty list.
            (Value::List(l), "min" | "max") => {
                let f = arg(a, 0);
                let mut best: Option<(Value, Value)> = None;
                for x in l.iter() {
                    let key = match f {
                        Value::Missing | Value::None => x.clone(),
                        _ => call1(self, &f, x.clone(), host)?,
                    };
                    let better = best.as_ref().is_none_or(|(k, _)| {
                        let o = compare(&key, k);
                        if name == "min" {
                            o == Some(std::cmp::Ordering::Less)
                        } else {
                            o == Some(std::cmp::Ordering::Greater)
                        }
                    });
                    if better {
                        best = Some((key, x.clone()));
                    }
                }
                best.map_or(Value::None, |b| b.1)
            }
            (Value::List(l), "indexOf") => {
                let x = arg(a, 0);
                l.iter()
                    .position(|y| *y == x)
                    .map_or(Value::None, |i| Value::Int(i as i64))
            }
            (Value::List(l), "flatMap") => {
                let f = arg(a, 0);
                let mut out = Vec::new();
                for x in l.iter() {
                    match call1(self, &f, x.clone(), host)? {
                        Value::List(inner) | Value::Set(inner) => out.extend(inner.iter().cloned()),
                        v => out.push(v),
                    }
                }
                Value::list(out)
            }
            (Value::List(l), "reduce") => {
                let f = arg(a, 1);
                let mut acc = arg(a, 0);
                for x in l.iter() {
                    let mut args = self.stack();
                    args.push(acc);
                    args.push(x.clone());
                    acc = self.call(&f, args, host)?;
                }
                acc
            }
            (Value::List(l), "unique" | "toSet") => match set_of(l) {
                Value::Set(items) if name == "unique" => Value::List(items),
                set => set,
            },
            // A set from a `[...]` literal may still be held as a list.
            (Value::List(s) | Value::Set(s), "toList") => Value::List(s.clone()),
            (Value::List(l), "sorted") => {
                let f = arg(a, 0);
                let mut keyed = Vec::with_capacity(l.len());
                for x in l.iter() {
                    keyed.push((call1(self, &f, x.clone(), host)?, x.clone()));
                }
                keyed.sort_by(|p, q| crate::total_order(&p.0, &q.0));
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
            ("Location", "distance") => {
                let deg = |o: &Object, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                let (a1, b1) = (deg(&o.borrow(), "latitude"), deg(&o.borrow(), "longitude"));
                let (a2, b2) = match arg(a, 0) {
                    Value::Object(t) => {
                        let t = t.borrow();
                        (deg(&t, "latitude"), deg(&t, "longitude"))
                    }
                    _ => (a1, b1),
                };
                Ok(Value::Float(metres_between(a1, b1, a2, b2)))
            }
            ("Response" | "Message", "text") => {
                Ok(o.borrow().get("body").cloned().unwrap_or_default())
            }
            ("Message", "json") => {
                let body = o.borrow().get("body").cloned().unwrap_or_default();
                let fail = |message: String| {
                    Value::Err(Rc::new(Object::value(
                        "JsonError",
                        vec![("message", Value::str(&message))],
                    )))
                };
                let parsed = match &body {
                    Value::Str(s) => match json::parse(s) {
                        Some(v) => v,
                        None => return Ok(fail("the message isn't valid JSON".into())),
                    },
                    v => v.clone(),
                };
                Ok(match self.decode(arg(a, 0), parsed, host) {
                    Ok(v) => v,
                    Err(m) => fail(format!("the message doesn't fit: {m}")),
                })
            }
            ("Response", "json") => {
                let body = o.borrow().get("body").cloned().unwrap_or_default();
                let status = o.borrow().get("status").cloned().unwrap_or(Value::Int(0));
                let fail = |message: String| {
                    Value::Err(Rc::new(Object::value(
                        "HttpError",
                        vec![
                            ("message", Value::str(&message)),
                            ("status", status.clone()),
                        ],
                    )))
                };
                let parsed = match &body {
                    Value::Str(s) => match json::parse(s) {
                        Some(v) => v,
                        None => return Ok(fail("the response isn't valid JSON".into())),
                    },
                    v => v.clone(),
                };
                Ok(match self.decode(arg(a, 0), parsed, host) {
                    Ok(v) => v,
                    Err(m) => fail(format!("the response doesn't fit: {m}")),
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
            ("Particles", "burst") => {
                let count = match arg(a, 0) {
                    Value::Int(n) => n.clamp(0, 400),
                    _ => 24,
                };
                let mut ob = o.borrow_mut();
                let bursts = ob.get("bursts").and_then(Value::as_int).unwrap_or(0);
                ob.set("bursts", Value::Int(bursts + 1));
                ob.set("count", Value::Int(count));
                Ok(Value::Unit)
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
            // `Set` operations, on a set or on a list holding one.
            Value::List(_) | Value::Set(_) if name == "setInsert" || name == "setRemove" => {
                let list = matches!(c, Value::List(_));
                let (Value::List(mut s) | Value::Set(mut s)) = c else {
                    unreachable!()
                };
                let x = arg(&args, 0);
                if name == "setInsert" {
                    if !s.contains(&x) {
                        Rc::make_mut(&mut s).push(x);
                    }
                } else {
                    Rc::make_mut(&mut s).retain(|e| *e != x);
                }
                // Held as it came, so the list methods still apply.
                Ok((
                    if list { Value::List(s) } else { Value::Set(s) },
                    Value::Unit,
                ))
            }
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
    /// Fit parsed JSON to the shape a decoding call passed (its index).
    fn decode(
        &self,
        shape: Value,
        v: Value,
        host: &mut dyn Host,
    ) -> std::result::Result<Value, String> {
        let shapes = &self.module.program.shapes;
        match shape.as_int().and_then(|i| shapes.get(i as usize)) {
            Some(s) => json::fit(self, host, s, v, ""),
            None => Ok(v),
        }
    }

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
            // `throw e`: the function's failure.
            ("error", "throw") => Value::Err(Rc::new(arg(a, 0))),
            ("id", "init") => Value::Id(str_arg(a, 0).into()),
            ("id", "new") => Value::Id(new_id().into()),
            ("date", "now") => Value::Date(now()),
            ("date", "init") => {
                let n = |i, or| arg(a, i).as_int().unwrap_or(or);
                Value::Date(crate::value::date_from(
                    n(0, 1970),
                    n(1, 1),
                    n(2, 1),
                    n(3, 0),
                    n(4, 0),
                ))
            }
            ("date", "parse") => match json::parse_iso(str_arg(a, 0).trim()) {
                Some(t) => Value::Date(t),
                None => parse_error(
                    &str_arg(a, 0),
                    "a date like 2026-12-04 or 2026-12-04T10:30:00Z",
                ),
            },
            ("time", unit @ ("seconds" | "minutes" | "hours" | "days")) => {
                let per = match unit {
                    "seconds" => 1.0,
                    "minutes" => 60.0,
                    "hours" => 3600.0,
                    _ => 86_400.0,
                };
                Value::Duration(f64_arg(a, 0, 0.0) * per)
            }
            ("money", cur) => {
                let amount = f64_arg(a, 0, 0.0);
                whole(amount * 1000.0)?;
                crate::value::money(amount, cur)
            }
            ("color", "rgb") => {
                let c = |i| arg(a, i).as_int().unwrap_or(0).clamp(0, 255);
                Value::Color(format!("#{:02X}{:02X}{:02X}", c(0), c(1), c(2)).into())
            }
            // "#E4572E", as servers send colors; the `#` may be missing.
            ("color", "hex") => {
                let t = str_arg(a, 0);
                let h = t.trim().trim_start_matches('#');
                let full: String = match h.len() {
                    3 => h.chars().flat_map(|c| [c, c]).collect(),
                    _ => h.to_string(),
                };
                if full.len() == 6 && full.bytes().all(|b| b.is_ascii_hexdigit()) {
                    Value::Color(format!("#{}", full.to_uppercase()).into())
                } else {
                    Value::None
                }
            }
            ("int", "parse") => match str_arg(a, 0).trim().parse::<i64>() {
                Ok(n) => Value::Int(n),
                Err(_) => parse_error(&str_arg(a, 0), "a whole number"),
            },
            ("float", "parse") => match str_arg(a, 0).trim().parse::<f64>() {
                // Not "nan", "inf" or "1e999", which Rust takes too.
                Ok(x) if x.is_finite() => Value::Float(x),
                _ => parse_error(&str_arg(a, 0), "a number"),
            },
            ("crypto", "sha256") => crate::Object::value(
                "Hash",
                vec![("hex", Value::str(&sha256_hex(str_arg(a, 0).as_bytes())))],
            ),
            ("json", "encode") => match json::nested(self, &arg(a, 0), 0) {
                Some(text) => Value::Str(text.into()),
                None => {
                    return Err(Crash::new(
                        "this can't be JSON: it's nested more than 256 deep, or holds itself",
                    ));
                }
            },
            ("json", "decode") => {
                let fail = |m: &str| {
                    Value::Err(Rc::new(Object::value(
                        "JsonError",
                        vec![("message", Value::str(m))],
                    )))
                };
                match json::parse(&str_arg(a, 0)) {
                    Some(v) => match self.decode(arg(a, 1), v, host) {
                        Ok(v) => v,
                        Err(m) => fail(&m),
                    },
                    None => fail("this isn't valid JSON"),
                }
            }
            // "gradient <toward> <from> <to>": a theme token keeps its
            // name (with a dot) until the runtime's theme resolves it.
            ("global", "gradient") => {
                let c = |i| match arg(a, i) {
                    Value::Color(c) => c.to_string(),
                    Value::Token(t) => format!(".{t}"),
                    _ => "#000000".into(),
                };
                let toward = match arg(a, 2) {
                    Value::Token(t) => t.to_string(),
                    _ => "bottom".into(),
                };
                Value::Color(format!("gradient {toward} {} {}", c(0), c(1)).into())
            }
            ("global", "random") => match arg(a, 0) {
                Value::Range(r, inclusive) => match (&r.0, &r.1) {
                    (Value::Int(lo), Value::Int(hi)) => {
                        let (lo, hi) = (*lo as i128, *hi as i128 - i128::from(!inclusive));
                        let span = (hi - lo + 1).max(1);
                        Value::Int((lo + random() as i128 % span) as i64)
                    }
                    (lo, hi) => {
                        let (lo, hi) = (lo.as_f64().unwrap_or(0.0), hi.as_f64().unwrap_or(1.0));
                        Value::Float(lo + (random() as f64 / u64::MAX as f64) * (hi - lo))
                    }
                },
                _ => Value::Float(random() as f64 / u64::MAX as f64),
            },
            ("sprite", "init") => {
                let (x, y) = point(&arg(a, 1));
                // The runtime gives sprites their image's size; without
                // one they are 32 x 32.
                Object::value(
                    "Sprite",
                    vec![
                        ("image", arg(a, 0)),
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", Value::Float(32.0)),
                        ("height", Value::Float(32.0)),
                        ("rotation", Value::Float(0.0)),
                        ("alpha", Value::Float(1.0)),
                        ("visible", Value::Bool(true)),
                    ],
                )
            }
            ("location", "init") => {
                location(f64_arg(a, 0, 0.0), f64_arg(a, 1, 0.0), f64_arg(a, 2, 0.0))
            }
            ("region", "init") => region(&str_arg(a, 0), arg(a, 1), f64_arg(a, 2, 150.0)),
            // Watching regions is the runtime's (ADR-037); a `background`
            // worker has none, so it watches nothing.
            ("location", "watch" | "stopWatching") => Value::Unit,
            ("location", "watching") => Value::list(Vec::new()),
            // Visits and pictures of views are the runtime's too (ADR-044).
            ("location", "watchVisits" | "stopWatchingVisits") => Value::Unit,
            ("location", "watchingVisits") => Value::Bool(false),
            ("location", "watchStops" | "stopWatchingStops") => Value::Unit,
            ("location", "watchingStops") => Value::Bool(false),
            // The person's look is the runtime's too (ADR-060).
            ("appearance", "setMode" | "setColor" | "reset") => Value::Unit,
            ("appearance", "isDark") => Value::Bool(false),
            ("appearance", "mode") => Value::Token("system".into()),
            ("share", "image") => Value::Bool(false),
            ("picture", "of") => Value::None,
            // Widgets and Live Activities are drawn by the runtime
            // (ADR-045); a `background` worker draws none.
            ("widgets", "update" | "clear") => Value::Unit,
            ("liveactivity", "all") => Value::list(Vec::new()),
            ("pin", "init") => Object::value(
                "Pin",
                vec![
                    ("title", arg(a, 0)),
                    ("location", arg(a, 1)),
                    (
                        "subtitle",
                        match arg(a, 2) {
                            Value::Missing => Value::None,
                            v => v,
                        },
                    ),
                    (
                        "color",
                        match arg(a, 3) {
                            Value::Missing => Value::None,
                            v => v,
                        },
                    ),
                ],
            ),
            ("particles", "init") => {
                let (x, y) = point(&arg(a, 1));
                let image = match arg(a, 0) {
                    Value::Str(s) => Value::Str(s),
                    _ => Value::str(""),
                };
                Object::value(
                    "Particles",
                    vec![
                        ("image", image),
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("color", color_arg(a, 2)),
                        ("bursts", Value::Int(0)),
                        ("count", Value::Int(0)),
                    ],
                )
            }
            ("shape", "circle") => {
                let r = f64_arg(a, 0, 0.0);
                let (x, y) = point(&arg(a, 1));
                Object::value(
                    "Shape",
                    vec![
                        ("shape", Value::str("circle")),
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", Value::Float(2.0 * r)),
                        ("height", Value::Float(2.0 * r)),
                        ("color", color_arg(a, 2)),
                    ],
                )
            }
            ("shape", "rect") => {
                let (x, y) = point(&arg(a, 2));
                Object::value(
                    "Shape",
                    vec![
                        ("shape", Value::str("rect")),
                        ("x", Value::Float(x)),
                        ("y", Value::Float(y)),
                        ("width", Value::Float(f64_arg(a, 0, 0.0))),
                        ("height", Value::Float(f64_arg(a, 1, 0.0))),
                        ("color", color_arg(a, 3)),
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
            // The words views show (ADR-024): a template written in the
            // view, with its holes' values; any other text as it is.
            ("i18n", "text") => {
                let key = str_arg(a, 0);
                Value::Str(self.locale().text(&key, a.get(1..).unwrap_or(&[])).into())
            }
            ("i18n", "shown") => match arg(a, 0) {
                Value::Str(s) => match self.locale().shown(&s) {
                    Some(t) => Value::str(&t),
                    None => Value::Str(s),
                },
                v => v,
            },
            // `log(...)`, `track(...)` and flags where no runtime keeps them (a
            // `background` worker).
            ("global", "log" | "track") => Value::Unit,
            ("flags", "enabled") => Value::Bool(false),
            ("flags", "set") => Value::Unit,
            ("global", "plural") => {
                let n = arg(a, 0).as_int().unwrap_or(0);
                Value::Str(
                    self.locale()
                        .plural(n, &arg(a, 1), &arg(a, 2), &arg(a, 3))
                        .into(),
                )
            }
            ("device", "locale") => {
                let l = self.locale();
                Object::value(
                    "Locale",
                    vec![
                        ("code", Value::str(&l.code)),
                        ("language", Value::str(&l.language)),
                        ("rightToLeft", Value::Bool(l.rtl)),
                    ],
                )
            }
            // `env.apiBase` (ADR-028): the build's value, unsealed.
            ("env", key) => {
                let Some(e) = self.module.program.env.iter().find(|e| e.name == key) else {
                    return Err(Crash::new(format!(
                        "`env.{key}` has no value in this build: build it with `twila` from the folder whose twila.toml gives it"
                    )));
                };
                let text = crate::mir::unseal(e.nonce, &e.sealed);
                match e.kind {
                    1 => Value::Int(text.parse().unwrap_or(0)),
                    2 => Value::Float(text.parse().unwrap_or(0.0)),
                    3 => Value::Bool(text == "true"),
                    _ => Value::str(&text),
                }
            }
            ("device", "info") => {
                let (model, os) = crate::value::device();
                Object::value(
                    "DeviceInfo",
                    vec![("model", Value::str(&model)), ("os", Value::str(&os))],
                )
            }
            _ => {
                return Err(Crash::new(format!(
                    "`{module}.{name}` isn't available here"
                )));
            }
        })
    }
}

/// A color argument, or white.
fn color_arg(args: &[Value], i: usize) -> Value {
    match arg(args, i) {
        c @ (Value::Color(_) | Value::Token(_)) => c,
        _ => Value::Color("#FFFFFF".into()),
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

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

thread_local! {
    /// 0 until first used: then seeded from the clock and the process, so
    /// each launch (and each phone) makes different ids.
    static SEED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Seed `random` and `Id.new()`, so a run can be repeated.
pub fn seed(s: u64) {
    SEED.with(|c| c.set(s.max(1)));
}

/// A seed that differs between launches: the time in nanoseconds, the
/// process id and a stack address, mixed (splitmix64).
fn fresh_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    // The clock can read the same twice in a row: a counter keeps two
    // seeds taken in one tick apart.
    static TAKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = TAKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let local = 0u8;
    let mut z = nanos
        ^ (u64::from(std::process::id()) << 32)
        ^ (&local as *const u8 as u64)
        ^ n.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)).max(1)
}

/// xorshift64*: fine for games and ids.
fn random() -> u64 {
    SEED.with(|c| {
        let mut x = c.get();
        if x == 0 {
            x = fresh_seed();
        }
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

/// The set of `items`: each once, in the order they first came.
fn set_of(items: &[Value]) -> Value {
    let mut out: Vec<Value> = Vec::with_capacity(items.len());
    for x in items {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    Value::Set(Rc::new(out))
}

/// List methods a range of whole numbers takes too.
const RANGE_AS_LIST: &[&str] = &[
    "map", "filter", "find", "sum", "count", "any", "all", "toList",
];

pub(crate) fn iter(v: Value) -> Result<Value> {
    let it = match v {
        Value::List(l) | Value::Set(l) => Iter::Items(l, 0),
        Value::Map(m) => Iter::Items(Rc::new(m.iter().map(|e| e.0.clone()).collect()), 0),
        Value::Range(r, inclusive) => {
            let (lo, hi) = (r.0.as_int().unwrap_or(0), r.1.as_int().unwrap_or(0));
            match if inclusive {
                Some(hi)
            } else {
                hi.checked_sub(1)
            } {
                Some(last) => Iter::Ints(lo, last),
                None => Iter::Ints(1, 0),
            }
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
            if lo > hi {
                return None;
            }
            let n = *lo;
            match n.checked_add(1) {
                Some(next) => *lo = next,
                // The largest `Int` was the last one.
                None => (*lo, *hi) = (1, 0),
            }
            Some(Value::Int(n))
        }
    }
}

/// Just enough JSON for the dev VM: decoded objects are maps with string
/// keys, so `receipt.id` works on them.
pub mod json {
    use std::rc::Rc;

    use crate::value::Value;
    use crate::{Host, Vm};
    use twila_bytecode::mir::{Shape, TypeKind};

    pub fn encode(vm: &Vm, v: &Value) -> String {
        nested(vm, v, 0).unwrap_or_else(|| "null".into())
    }

    /// [`encode`], or `None` for what's nested more than 256 deep, as
    /// decoding allows: an entity that holds itself has no end.
    pub fn nested(vm: &Vm, v: &Value, depth: u32) -> Option<String> {
        if depth > 256 {
            return None;
        }
        let p = &vm.module.program;
        let encode = |v: &Value| nested(vm, v, depth + 1);
        Some(match v {
            Value::None | Value::Unit => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(x) => number(*x),
            Value::Str(s) | Value::Id(s) | Value::Token(s) | Value::Color(s) => quote(s),
            Value::Money(a, c) => format!(
                "{{\"amount\":{},\"currency\":{}}}",
                number(crate::value::money_amount(*a, c)),
                quote(c)
            ),
            Value::List(l) | Value::Set(l) => {
                let items: Vec<String> = l.iter().map(&encode).collect::<Option<_>>()?;
                format!("[{}]", items.join(","))
            }
            Value::Map(m) => {
                let items: Vec<String> = m
                    .iter()
                    .map(|(k, v)| Some(format!("{}:{}", quote(&k.to_string()), encode(v)?)))
                    .collect::<Option<_>>()?;
                format!("{{{}}}", items.join(","))
            }
            Value::Record(t, fields) => {
                object(p.ty(*t).fields.iter().map(|f| &f.name), fields, encode)?
            }
            Value::Entity(t, fields) => object(
                p.ty(*t).fields.iter().map(|f| &f.name),
                &fields.borrow(),
                encode,
            )?,
            Value::Case(t, k, fields) => {
                let case = &p.ty(*t).cases[*k as usize];
                if case.fields.is_empty() {
                    return Some(quote(&case.name));
                }
                let mut items = vec![format!("\"case\":{}", quote(&case.name))];
                for (n, v) in case.fields.iter().zip(fields.iter()) {
                    items.push(format!("{}:{}", quote(n), encode(v)?));
                }
                format!("{{{}}}", items.join(","))
            }
            Value::Date(t) => quote(&iso(*t)),
            // A built-in record (a `Location`, a `Transaction`): its fields.
            Value::Object(o) => {
                let o = o.borrow();
                let items: Vec<String> = o
                    .fields
                    .iter()
                    .map(|(n, v)| Some(format!("{}:{}", quote(n), encode(v)?)))
                    .collect::<Option<_>>()?;
                format!("{{{}}}", items.join(","))
            }
            // Seconds: what native code and most APIs take.
            Value::Duration(s) => number(*s),
            v => quote(&v.to_string()),
        })
    }

    /// Every digit, so decoding gives the same number back. JSON has no
    /// way to write "not a number" or infinity: they're `null`.
    fn number(x: f64) -> String {
        if x.is_finite() {
            format!("{x}")
        } else {
            "null".into()
        }
    }

    fn object<'a>(
        names: impl Iterator<Item = &'a String>,
        vals: &[Value],
        encode: impl Fn(&Value) -> Option<String>,
    ) -> Option<String> {
        let items: Vec<String> = names
            .zip(vals.iter())
            .map(|(n, v)| Some(format!("{}:{}", quote(n), encode(v)?)))
            .collect::<Option<_>>()?;
        Some(format!("{{{}}}", items.join(",")))
    }

    /// What a JSON value is, for messages.
    fn what(v: &Value) -> &'static str {
        match v {
            Value::None => "null",
            Value::Bool(_) => "true or false",
            Value::Int(_) | Value::Float(_) => "a number",
            Value::Str(_) => "text",
            Value::List(_) => "a list",
            Value::Map(_) => "an object",
            _ => "something else",
        }
    }

    fn field<'a>(m: &'a [(Value, Value)], name: &str) -> Option<&'a Value> {
        m.iter()
            .find(|(k, _)| matches!(k, Value::Str(s) if &**s == name))
            .map(|e| &e.1)
            .filter(|v| !matches!(v, Value::None))
    }

    /// Make parsed JSON `v` into a value of `shape`: real records, enum
    /// cases, dates and money, with field defaults filled in. Fails with
    /// what doesn't fit and where: "`.items[2].price` should be a number,
    /// but it's text".
    pub fn fit(
        vm: &Vm,
        host: &mut dyn Host,
        shape: &Shape,
        v: Value,
        path: &str,
    ) -> Result<Value, String> {
        let at = |p: &str| {
            if p.is_empty() {
                "the JSON".to_string()
            } else {
                format!("`{p}`")
            }
        };
        let wrong = |want: &str, v: &Value| {
            Err(format!(
                "{} should be {want}, but it's {}",
                at(path),
                what(v)
            ))
        };
        Ok(match (shape, v) {
            (Shape::Any, v) => v,
            (Shape::Token, Value::Str(s) | Value::Token(s)) => Value::Token(s),
            (Shape::Token, v) => return wrong("a case's name (text)", &v),
            (Shape::Fields(fields), Value::Map(m)) => {
                let mut out = Vec::with_capacity(fields.len());
                for (n, s) in fields {
                    let p = format!("{path}.{n}");
                    let v = match field(&m, n) {
                        Some(x) => fit(vm, host, s, x.clone(), &p)?,
                        None if matches!(s, Shape::Optional(_) | Shape::Any) => Value::None,
                        None => return Err(format!("`{p}` is missing")),
                    };
                    out.push((Value::str(n), v));
                }
                Value::Map(Rc::new(out))
            }
            (Shape::Fields(_), v) => return wrong("an object", &v),
            (Shape::Location, Value::Map(m)) => {
                let num = |k: &str| field(&m, k).and_then(Value::as_f64);
                let (Some(lat), Some(lng)) = (num("latitude"), num("longitude")) else {
                    return wrong("a place: latitude and longitude", &Value::Map(m));
                };
                super::location(lat, lng, num("accuracy").unwrap_or(0.0))
            }
            (Shape::Location, v) => return wrong("a place: latitude and longitude", &v),
            (Shape::Optional(_), Value::None) => Value::None,
            (Shape::Optional(s), v) => fit(vm, host, s, v, path)?,
            (Shape::Int, Value::Int(n)) => Value::Int(n),
            (Shape::Int, Value::Float(x)) if x.fract() == 0.0 && x.abs() < 9e15 => {
                Value::Int(x as i64)
            }
            (Shape::Int, v) => return wrong("a whole number", &v),
            (Shape::Float, Value::Int(n)) => Value::Float(n as f64),
            (Shape::Float, Value::Float(x)) => Value::Float(x),
            (Shape::Float, v) => return wrong("a number", &v),
            (Shape::Bool, Value::Bool(b)) => Value::Bool(b),
            (Shape::Bool, v) => return wrong("true or false", &v),
            (Shape::Str, Value::Str(s)) => Value::Str(s),
            (Shape::Str, v) => return wrong("text", &v),
            (Shape::Id, Value::Str(s)) => Value::Id(s),
            (Shape::Id, Value::Int(n)) => Value::Id(n.to_string().into()),
            (Shape::Id, v) => return wrong("an id (text)", &v),
            (Shape::Date, Value::Int(n)) => Value::Date(n as f64),
            (Shape::Date, Value::Float(x)) => Value::Date(x),
            (Shape::Date, Value::Str(s)) => match parse_iso(&s) {
                Some(t) => Value::Date(t),
                None => {
                    return Err(format!(
                        "{} should be a date like \"2026-12-04T10:30:00Z\", but it's \"{s}\"",
                        at(path)
                    ));
                }
            },
            (Shape::Date, v) => return wrong("a date", &v),
            (Shape::Duration, Value::Int(n)) => Value::Duration(n as f64),
            (Shape::Duration, Value::Float(x)) => Value::Duration(x),
            (Shape::Duration, v) => return wrong("a number of seconds", &v),
            (Shape::Money, Value::Map(m)) => {
                let amount = match field(&m, "amount") {
                    Some(Value::Int(n)) => *n as f64,
                    Some(Value::Float(x)) => *x,
                    Some(v) => {
                        return Err(format!(
                            "`{path}.amount` should be a number, but it's {}",
                            what(v)
                        ));
                    }
                    None => return Err(format!("{} has no `amount`", at(path))),
                };
                match field(&m, "currency") {
                    Some(Value::Str(c)) => crate::value::money(amount, c),
                    _ => return Err(format!("{} has no `currency` (like \"GHS\")", at(path))),
                }
            }
            (Shape::Money, Value::Str(s)) => {
                let parsed = s.trim().split_once(' ').and_then(|(c, a)| {
                    let ok = c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase());
                    let a = a.trim().replace(',', "").parse::<f64>().ok()?;
                    ok.then(|| crate::value::money(a, c))
                });
                match parsed {
                    Some(m) => m,
                    None => {
                        return Err(format!(
                            "{} should be money like \"GHS 295.00\", but it's \"{s}\"",
                            at(path)
                        ));
                    }
                }
            }
            (Shape::Money, v) => {
                return wrong("money, like {\"amount\": 12.5, \"currency\": \"GHS\"}", &v);
            }
            (Shape::List(s), Value::List(items)) => {
                let mut out = Vec::with_capacity(items.len());
                for (i, x) in items.iter().enumerate() {
                    out.push(fit(vm, host, s, x.clone(), &format!("{path}[{i}]"))?);
                }
                Value::list(out)
            }
            (Shape::Set(s), v @ Value::List(_)) => {
                let Value::List(items) = fit(vm, host, &Shape::List(s.clone()), v, path)? else {
                    unreachable!("a list fits as a list")
                };
                super::set_of(&items)
            }
            (Shape::List(_) | Shape::Set(_), v) => return wrong("a list", &v),
            (Shape::Map(s), Value::Map(m)) => {
                let mut out = Vec::with_capacity(m.len());
                for (k, x) in m.iter() {
                    out.push((
                        k.clone(),
                        fit(vm, host, s, x.clone(), &format!("{path}.{k}"))?,
                    ));
                }
                Value::Map(Rc::new(out))
            }
            (Shape::Map(_), v) => return wrong("an object", &v),
            (Shape::Type(t), v) => {
                let td = vm.module.program.ty(*t);
                if td.kind == TypeKind::Enum {
                    let names = || {
                        td.cases
                            .iter()
                            .map(|c| format!("\"{}\"", c.name))
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    let (name, m) = match &v {
                        Value::Str(s) => (s.to_string(), None),
                        Value::Map(m) => match field(m, "case") {
                            Some(Value::Str(s)) => (s.to_string(), Some(m.clone())),
                            _ => {
                                return Err(format!(
                                    "{} has no `case` saying which {} it is",
                                    at(path),
                                    td.name
                                ));
                            }
                        },
                        v => return wrong(&format!("one of {}", names()), v),
                    };
                    let Some(k) = td.cases.iter().position(|c| c.name == name) else {
                        return Err(format!(
                            "{} should be one of {}, but it's \"{name}\"",
                            at(path),
                            names()
                        ));
                    };
                    let case = &td.cases[k];
                    let mut vals = Vec::new();
                    for (n, s) in case.fields.iter().zip(&case.shapes) {
                        let p = format!("{path}.{n}");
                        match m.as_ref().and_then(|m| field(m, n)) {
                            Some(x) => vals.push(fit(vm, host, s, x.clone(), &p)?),
                            None if matches!(s, Shape::Optional(_)) => vals.push(Value::None),
                            None => return Err(format!("`{p}` is missing")),
                        }
                    }
                    return Ok(Value::Case(*t, k as u32, Rc::new(vals)));
                }
                let Value::Map(m) = v else {
                    return wrong(&format!("an object (a {})", td.name), &v);
                };
                let mut vals = Vec::with_capacity(td.fields.len());
                for f in &td.fields {
                    let p = format!("{path}.{}", f.name);
                    match field(&m, &f.name) {
                        Some(x) => vals.push(fit(vm, host, &f.shape, x.clone(), &p)?),
                        None => match f.default {
                            Some(d) => {
                                vals.push(vm.call_fn(d, Vec::new(), host).map_err(|c| c.message)?)
                            }
                            None if matches!(f.shape, Shape::Optional(_)) => vals.push(Value::None),
                            None => return Err(format!("`{p}` is missing")),
                        },
                    }
                }
                match td.kind {
                    TypeKind::Entity => Value::Entity(*t, Rc::new(std::cell::RefCell::new(vals))),
                    _ => Value::Record(*t, Rc::new(vals)),
                }
            }
        })
    }

    /// Seconds since 1970 as "2026-12-04T10:30:00Z".
    pub fn iso(t: f64) -> String {
        let secs = t.floor() as i64;
        let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
        let (y, m, d) = civil(days);
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
            rem / 3600,
            rem / 60 % 60,
            rem % 60
        )
    }

    /// "2026-12-04", "2026-12-04T10:30:00Z", "...10:30:00.123+01:00".
    pub fn parse_iso(s: &str) -> Option<f64> {
        let b = s.as_bytes();
        let num = |r: std::ops::Range<usize>| -> Option<i64> {
            let t = s.get(r)?;
            t.bytes()
                .all(|c| c.is_ascii_digit())
                .then(|| t.parse().ok())?
        };
        if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
        let days = days_from_civil(y, mo.clamp(1, 12), d);
        // 30 February isn't a day: it would come back as 2 March.
        if civil(days) != (y, mo, d) {
            return None;
        }
        let mut t = days as f64 * 86_400.0;
        if b.len() == 10 {
            // A day with no time is that day where the phone is.
            return Some(t - crate::value::utc_offset() as f64);
        }
        if !matches!(b[10], b'T' | b't' | b' ') || b.len() < 19 || b[13] != b':' || b[16] != b':' {
            return None;
        }
        let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19)?);
        if h > 23 || mi > 59 || se > 60 {
            return None;
        }
        t += (h * 3600 + mi * 60 + se) as f64;
        let mut i = 19;
        if b.get(i) == Some(&b'.') {
            let start = i;
            i += 1;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            t += s[start..i].parse::<f64>().ok()?;
        }
        match b.get(i) {
            None | Some(b'Z' | b'z') if i + 1 >= b.len() => Some(t),
            Some(c @ (b'+' | b'-')) if b.len() == i + 6 && b[i + 3] == b':' => {
                let off = num(i + 1..i + 3)? * 3600 + num(i + 4..i + 6)? * 60;
                Some(if *c == b'+' {
                    t - off as f64
                } else {
                    t + off as f64
                })
            }
            _ => None,
        }
    }

    // Howard Hinnant's days <-> civil date algorithms.
    fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn civil(z: i64) -> (i64, i64, i64) {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        (
            if m <= 2 {
                yoe + era * 400 + 1
            } else {
                yoe + era * 400
            },
            m,
            d,
        )
    }

    pub fn quote(s: &str) -> String {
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

    /// How deep arrays and objects may nest. Text from a server is
    /// untrusted: `[[[[...` a million deep would overflow the stack and
    /// stop the app, so deeper text doesn't parse.
    pub const MAX_DEPTH: usize = 256;

    pub fn parse(s: &str) -> Option<Value> {
        let mut p = Parser {
            s: s.as_bytes(),
            i: 0,
            depth: 0,
        };
        let v = p.value()?;
        p.ws();
        (p.i == p.s.len()).then_some(v)
    }

    struct Parser<'a> {
        s: &'a [u8],
        i: usize,
        depth: usize,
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
            if matches!(self.s.get(self.i), Some(b'{' | b'[')) {
                if self.depth >= MAX_DEPTH {
                    return None;
                }
                self.depth += 1;
                let v = self.nested();
                self.depth -= 1;
                return v;
            }
            self.scalar()
        }
        fn nested(&mut self) -> Option<Value> {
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
                _ => None,
            }
        }
        fn scalar(&mut self) -> Option<Value> {
            match *self.s.get(self.i)? {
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
                        t.parse::<f64>()
                            .ok()
                            // 1e999 is too big for a `Float`.
                            .filter(|x| x.is_finite())
                            .map(Value::Float)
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
                            b'b' => out.push(0x08),
                            b'f' => out.push(0x0c),
                            b'u' => {
                                let mut code = self.hex4()?;
                                // An emoji outside the first plane comes as
                                // two escapes, a surrogate pair.
                                if (0xD800..0xDC00).contains(&code)
                                    && self.s.get(self.i..self.i + 2) == Some(b"\\u")
                                {
                                    self.i += 2;
                                    let low = self.hex4()?;
                                    if !(0xDC00..0xE000).contains(&low) {
                                        return None;
                                    }
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                }
                                let ch = char::from_u32(code)?;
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
        fn hex4(&mut self) -> Option<u32> {
            let hex = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
            self.i += 4;
            u32::from_str_radix(hex, 16).ok()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn deep_nesting_is_refused_not_a_stack_overflow() {
            let ok = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
            assert!(parse(&ok).is_some());
            let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
            assert!(parse(&deep).is_none());
            // A hostile server's reply: far deeper than any stack.
            let hostile = "[{\"a\":".repeat(1_000_000);
            assert!(parse(&hostile).is_none());
        }

        #[test]
        fn escapes_and_surrogate_pairs() {
            let v = parse(r#""\ud83d\ude00 \u00e9\b\f""#).expect("parses");
            assert_eq!(v.to_string(), "\u{1F600} \u{e9}\u{8}\u{c}");
            // A high surrogate followed by something else isn't text.
            assert!(parse(r#""\ud83d\u0041""#).is_none());
        }
    }
}

#[cfg(test)]
mod id_tests {
    use super::*;

    #[test]
    fn ids_differ_between_launches_unless_seeded() {
        // Two launches seed differently: the first ids don't repeat.
        assert_ne!(fresh_seed(), fresh_seed());
        SEED.with(|c| c.set(0));
        let a = new_id();
        SEED.with(|c| c.set(0));
        let b = new_id();
        assert_ne!(a, b);
        // A seeded run repeats.
        seed(7);
        let a = new_id();
        seed(7);
        assert_eq!(a, new_id());
    }
}

/// SHA-256 of `data`, as 64 lowercase hex digits (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, c) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod sha_tests {
    #[test]
    fn known_digests() {
        assert_eq!(
            super::sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            super::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let long = "a".repeat(1000);
        assert_eq!(
            super::sha256_hex(long.as_bytes()),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }
}

/// A `Location` value.
pub fn location(latitude: f64, longitude: f64, accuracy: f64) -> Value {
    Object::value(
        "Location",
        vec![
            ("latitude", Value::Float(latitude)),
            ("longitude", Value::Float(longitude)),
            ("accuracy", Value::Float(accuracy)),
        ],
    )
}

/// A `Region`: a circle `radius` metres around `center` (a `Location`).
pub fn region(id: &str, center: Value, radius: f64) -> Value {
    Object::value(
        "Region",
        vec![
            ("id", Value::str(id)),
            ("center", center),
            ("radius", Value::Float(radius)),
        ],
    )
}

/// The distance between two places in metres, over a sphere the Earth's
/// mean radius (haversine): within 0.5% of the true distance.
pub fn metres_between(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    const R: f64 = 6_371_008.8;
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lng2 - lng1).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().min(1.0).asin()
}
