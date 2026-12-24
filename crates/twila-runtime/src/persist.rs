//! `stored state` on disk: values as JSON, tagged so they come back as the
//! same types (`["rec", "Todo", {...}]`). Fields are matched by name, so
//! adding a field to a type keeps old data: `stored state` gives the new
//! field its default.

use std::fmt::Write;
use std::rc::Rc;

use twila_vm::mir::{FieldDef, Program, TypeKind};
use twila_vm::{Value, json};

pub fn encode(p: &Program, v: &Value) -> String {
    let mut out = String::new();
    enc(p, v, &mut out);
    out
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn num(x: f64, out: &mut String) {
    if x.is_finite() {
        let _ = write!(out, "{x:?}");
    } else {
        out.push('0');
    }
}

fn tagged(tag: &str, out: &mut String) {
    out.push('[');
    quote(tag, out);
    out.push(',');
}

fn fields(p: &Program, names: &[String], vals: &[Value], out: &mut String) {
    out.push('{');
    for (i, (n, v)) in names.iter().zip(vals).enumerate() {
        if i > 0 {
            out.push(',');
        }
        quote(n, out);
        out.push(':');
        enc(p, v, out);
    }
    out.push('}');
}

fn enc(p: &Program, v: &Value, out: &mut String) {
    match v {
        Value::Bool(b) => {
            let _ = write!(out, "{b}");
        }
        Value::Int(n) => {
            tagged("i", out);
            let _ = write!(out, "{n}]");
        }
        Value::Float(x) => {
            tagged("f", out);
            num(*x, out);
            out.push(']');
        }
        Value::Str(s) => quote(s, out),
        Value::Id(s) | Value::Color(s) | Value::Token(s) => {
            tagged(
                match v {
                    Value::Id(_) => "id",
                    Value::Color(_) => "color",
                    _ => "tok",
                },
                out,
            );
            quote(s, out);
            out.push(']');
        }
        Value::Date(t) | Value::Duration(t) => {
            tagged(
                if matches!(v, Value::Date(_)) {
                    "date"
                } else {
                    "dur"
                },
                out,
            );
            num(*t, out);
            out.push(']');
        }
        Value::Money(a, c) => {
            tagged("money", out);
            // Whole units, as saved before money was exact.
            num(twila_vm::value::money_amount(*a, c), out);
            out.push(',');
            quote(c, out);
            out.push(']');
        }
        Value::Point(x, y) => {
            tagged("pt", out);
            num(*x, out);
            out.push(',');
            num(*y, out);
            out.push(']');
        }
        Value::List(items) | Value::Set(items) => {
            tagged(
                if matches!(v, Value::List(_)) {
                    "list"
                } else {
                    "set"
                },
                out,
            );
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                enc(p, x, out);
            }
            out.push_str("]]");
        }
        Value::Map(kv) => {
            tagged("map", out);
            out.push('[');
            for (i, (k, x)) in kv.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('[');
                enc(p, k, out);
                out.push(',');
                enc(p, x, out);
                out.push(']');
            }
            out.push_str("]]");
        }
        Value::Record(t, vals) => {
            let td = p.ty(*t);
            tagged("rec", out);
            quote(&td.name, out);
            out.push(',');
            let names: Vec<String> = td.fields.iter().map(|f| f.name.clone()).collect();
            fields(p, &names, vals, out);
            out.push(']');
        }
        Value::Entity(t, vals) => {
            let td = p.ty(*t);
            tagged("ent", out);
            quote(&td.name, out);
            out.push(',');
            let names: Vec<String> = td.fields.iter().map(|f| f.name.clone()).collect();
            fields(p, &names, &vals.borrow(), out);
            out.push(']');
        }
        Value::Case(t, k, vals) => {
            let td = p.ty(*t);
            let case = &td.cases[*k as usize];
            tagged("case", out);
            quote(&td.name, out);
            out.push(',');
            quote(&case.name, out);
            out.push(',');
            fields(p, &case.fields, vals, out);
            out.push(']');
        }
        // A sign-in kept in (secure) stored state (ADR-033).
        Value::Object(o) if o.borrow().kind == "Credential" => {
            let o = o.borrow();
            tagged("obj", out);
            quote(o.kind, out);
            out.push(',');
            let names: Vec<String> = o.fields.iter().map(|f| f.0.to_string()).collect();
            let vals: Vec<Value> = o.fields.iter().map(|f| f.1.clone()).collect();
            fields(p, &names, &vals, out);
            out.push(']');
        }
        _ => out.push_str("null"),
    }
}

pub fn decode(p: &Program, text: &str) -> Option<Value> {
    dec(p, &json::parse(text)?, &mut |_| Some(Value::None))
}

/// `decode` for values saved by an older build: a field their type didn't
/// have yet is what `fill` says, or the value can't follow (`None`).
pub fn decode_filling(
    p: &Program,
    text: &str,
    fill: &mut dyn FnMut(&FieldDef) -> Option<Value>,
) -> Option<Value> {
    dec(p, &json::parse(text)?, fill)
}

fn dec(p: &Program, v: &Value, fill: &mut dyn FnMut(&FieldDef) -> Option<Value>) -> Option<Value> {
    Some(match v {
        Value::None => Value::None,
        Value::Bool(b) => Value::Bool(*b),
        Value::Str(s) => Value::Str(s.clone()),
        Value::List(parts) => {
            let tag = parts.first()?.as_str()?;
            let at = |i: usize| parts.get(i);
            let f = |i: usize| at(i).and_then(Value::as_f64);
            match tag {
                "i" => Value::Int(at(1)?.as_int()?),
                "f" => Value::Float(f(1)?),
                "id" => Value::Id(at(1)?.as_str()?.into()),
                "color" => Value::Color(at(1)?.as_str()?.into()),
                "tok" => Value::Token(at(1)?.as_str()?.into()),
                "date" => Value::Date(f(1)?),
                "dur" => Value::Duration(f(1)?),
                "money" => twila_vm::value::money(f(1)?, at(2)?.as_str()?),
                "pt" => Value::Point(f(1)?, f(2)?),
                "list" | "set" => {
                    let Value::List(items) = at(1)? else {
                        return None;
                    };
                    let items: Option<Vec<Value>> = items.iter().map(|x| dec(p, x, fill)).collect();
                    let items = Rc::new(items?);
                    if tag == "list" {
                        Value::List(items)
                    } else {
                        Value::Set(items)
                    }
                }
                "map" => {
                    let Value::List(items) = at(1)? else {
                        return None;
                    };
                    let mut kv = Vec::new();
                    for e in items.iter() {
                        let Value::List(pair) = e else { return None };
                        kv.push((dec(p, pair.first()?, fill)?, dec(p, pair.get(1)?, fill)?));
                    }
                    Value::Map(Rc::new(kv))
                }
                "rec" | "ent" => {
                    let name = at(1)?.as_str()?;
                    let t = p.types.iter().position(|t| t.name == name)?;
                    let td = &p.types[t];
                    let t = twila_vm::mir::TypeId(t as u32);
                    let Value::Map(kv) = at(2)? else { return None };
                    let mut vals = Vec::new();
                    for f in &td.fields {
                        let saved = kv.iter().find(|(k, _)| k.as_str() == Some(&f.name));
                        vals.push(match saved {
                            Some((_, v)) => dec(p, v, fill)?,
                            None => fill(f)?,
                        });
                    }
                    if td.kind == TypeKind::Entity {
                        Value::Entity(t, Rc::new(std::cell::RefCell::new(vals)))
                    } else {
                        Value::Record(t, Rc::new(vals))
                    }
                }
                "case" => {
                    let name = at(1)?.as_str()?;
                    let t = p.types.iter().position(|t| t.name == name)?;
                    let td = &p.types[t];
                    let case = at(2)?.as_str()?;
                    let k = td.cases.iter().position(|c| c.name == case)?;
                    let Value::Map(kv) = at(3)? else { return None };
                    let mut vals = Vec::new();
                    for f in &td.cases[k].fields {
                        let v = kv
                            .iter()
                            .find(|(key, _)| key.as_str() == Some(f))
                            .map(|(_, v)| dec(p, v, fill))
                            .unwrap_or(Some(Value::None))?;
                        vals.push(v);
                    }
                    Value::Case(twila_vm::mir::TypeId(t as u32), k as u32, Rc::new(vals))
                }
                "obj" if at(1)?.as_str()? == "Credential" => {
                    let Value::Map(kv) = at(2)? else { return None };
                    let mut vals = Vec::new();
                    for f in crate::auth::CREDENTIAL {
                        let v = kv
                            .iter()
                            .find(|(k, _)| k.as_str() == Some(f))
                            .map(|(_, v)| dec(p, v, fill))
                            .unwrap_or(Some(Value::None))?;
                        vals.push((f, v));
                    }
                    twila_vm::Object::value("Credential", vals)
                }
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// A stored record's fields as saved (`["ent", "Payee", {...}]`), by
/// name, each decoded if it still can be (ADR-027: the table matches them
/// to the fields declared now).
pub fn decode_fields(p: &Program, text: &str) -> Option<Vec<(String, Option<Value>)>> {
    let Value::List(parts) = json::parse(text)? else {
        return None;
    };
    let Value::Map(kv) = parts.get(2)? else {
        return None;
    };
    Some(
        kv.iter()
            .filter_map(|(k, v)| {
                Some((
                    k.as_str()?.to_string(),
                    dec(p, v, &mut |_| Some(Value::None)),
                ))
            })
            .collect(),
    )
}

/// A value as Twila code would write it, for `twila drive state`.
pub fn show(p: &Program, v: &Value) -> String {
    match v {
        Value::Str(s) => format!("{s:?}"),
        Value::Record(t, vals) => {
            let td = p.ty(*t);
            let parts: Vec<String> = td
                .fields
                .iter()
                .zip(vals.iter())
                .map(|(f, v)| format!("{}: {}", f.name, show(p, v)))
                .collect();
            format!("{}({})", td.name, parts.join(", "))
        }
        Value::Entity(t, vals) => {
            let td = p.ty(*t);
            let parts: Vec<String> = td
                .fields
                .iter()
                .zip(vals.borrow().iter())
                .map(|(f, v)| format!("{}: {}", f.name, show(p, v)))
                .collect();
            format!("{}({})", td.name, parts.join(", "))
        }
        Value::Case(t, k, vals) => {
            let case = &p.ty(*t).cases[*k as usize];
            if vals.is_empty() {
                format!(".{}", case.name)
            } else {
                let parts: Vec<String> = case
                    .fields
                    .iter()
                    .zip(vals.iter())
                    .map(|(f, v)| format!("{f}: {}", show(p, v)))
                    .collect();
                format!(".{}({})", case.name, parts.join(", "))
            }
        }
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(|x| show(p, x)).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Map(m) if !m.is_empty() => {
            let parts: Vec<String> = (m.iter())
                .map(|(k, v)| format!("{}: {}", show(p, k), show(p, v)))
                .collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Token(t) => format!(".{t}"),
        Value::Float(x) => {
            let s = twila_vm::value::float(*x);
            if s.contains('.') { s } else { format!("{s}.0") }
        }
        v => v.to_string(),
    }
}
