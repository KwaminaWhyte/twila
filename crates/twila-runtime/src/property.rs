//! `forAll<T>() { x in ... }` in a test (ADR-069): the block runs on many
//! values of `T`, the same ones every time. When one fails, smaller and
//! simpler values are tried until none that fail are left, and the test
//! says which that was.

use std::cell::RefCell;
use std::rc::Rc;

use twila_vm::mir::{Program, Shape, TypeId, TypeKind};
use twila_vm::{Crash, Host, Result, Value, Vm};

use crate::persist;

/// How many more runs a failure gets to find a simpler one.
const SIMPLER_RUNS: usize = 1000;

/// How deep values go in a type that contains itself.
const DEPTH: usize = 4;

/// `forAll(runs, property)`, with the index of the shape of its values.
pub(crate) fn for_all(vm: &Vm, host: &mut dyn Host, args: &[Value]) -> Result<Value> {
    let [runs, property, shape] = args else {
        return Err(Crash::new("`forAll` needs a block"));
    };
    let runs = match runs {
        Value::Int(n) if *n < 1 => {
            return Err(Crash::new(format!("`runs: {n}` would try nothing")));
        }
        Value::Int(n) => *n as usize,
        _ => 100,
    };
    let p = &vm.module.program;
    let shape = match shape {
        Value::Int(i) => p.shapes.get(*i as usize),
        _ => None,
    }
    .unwrap_or(&Shape::Any);
    if let Err(what) = can_make(p, shape, &mut Vec::new()) {
        return Err(Crash::new(format!("`forAll` can't make values of {what}")));
    }
    let mut run = |v: &Value| vm.call(property, vec![copy(v)], host).err();
    let mut made = Maker { p, seed: 2026 };
    for n in 0..runs {
        // Small ones first: they fail the most simply.
        let v = made.value(shape, 1 + n.min(100) / 4, 0);
        let Some(mut crash) = run(&v) else { continue };
        let mut worst = v;
        let mut left = SIMPLER_RUNS;
        'simpler: loop {
            for s in simpler(p, shape, &worst) {
                if left == 0 {
                    break 'simpler;
                }
                left -= 1;
                if let Some(c) = run(&s) {
                    (worst, crash) = (s, c);
                    continue 'simpler;
                }
            }
            break;
        }
        crash.message = format!(
            "{}\n    for {}, the simplest found that fails (run {} of {runs})",
            crash.message,
            persist::show(p, &worst),
            n + 1
        );
        return Err(crash);
    }
    Ok(Value::Unit)
}

/// Whether values of `shape` can be made; if not, what stands in the way.
fn can_make(p: &Program, shape: &Shape, seen: &mut Vec<TypeId>) -> std::result::Result<(), String> {
    match shape {
        Shape::Any => Err(
            "a type it doesn't know: say which, as in `forAll<List<Int>>() { xs in ... }`".into(),
        ),
        Shape::Token | Shape::Fields(_) => Err("this built-in type".into()),
        Shape::List(s) | Shape::Set(s) | Shape::Map(s) | Shape::Optional(s) => can_make(p, s, seen),
        Shape::Type(t) if seen.contains(t) => Ok(()),
        Shape::Type(t) => {
            seen.push(*t);
            let td = p.ty(*t);
            let fields = (td.fields.iter()).map(|f| (&f.name, &f.shape));
            let cases = (td.cases.iter()).flat_map(|c| c.fields.iter().zip(&c.shapes));
            for (name, s) in fields.chain(cases) {
                can_make(p, s, seen).map_err(|e| match s {
                    Shape::Any | Shape::Token | Shape::Fields(_) => {
                        format!("`{}`: its `{name}` is of a type it doesn't know", td.name)
                    }
                    _ => e,
                })?;
            }
            if ends(p, shape, DEPTH) {
                Ok(())
            } else {
                Err(format!(
                    "`{}`: each has another inside, without end",
                    td.name
                ))
            }
        }
        _ => Ok(()),
    }
}

/// Whether a value of `shape` can stop within `depth` types.
fn ends(p: &Program, shape: &Shape, depth: usize) -> bool {
    match shape {
        Shape::Type(_) if depth == 0 => false,
        Shape::Type(t) => {
            let td = p.ty(*t);
            match td.kind {
                TypeKind::Enum => {
                    (td.cases.iter()).any(|c| c.shapes.iter().all(|s| ends(p, s, depth - 1)))
                }
                _ => td.fields.iter().all(|f| ends(p, &f.shape, depth - 1)),
            }
        }
        _ => true,
    }
}

struct Maker<'a> {
    p: &'a Program,
    seed: u64,
}

impl Maker<'_> {
    /// A number under `n` (splitmix64).
    fn pick(&mut self, n: usize) -> usize {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }

    /// Mostly near zero, up to a million either way.
    fn whole(&mut self, size: usize) -> i64 {
        let most = match self.pick(8) {
            0 => 1,
            1 => 1_000_000.min(size * size * size * 64),
            _ => size * 4,
        };
        let n = self.pick(most + 1) as i64;
        if self.pick(3) == 0 { -n } else { n }
    }

    /// `depth` counts the types it's inside of.
    fn value(&mut self, shape: &Shape, size: usize, depth: usize) -> Value {
        let deep = depth >= DEPTH;
        match shape {
            Shape::Int => Value::Int(self.whole(size)),
            Shape::Float => {
                let n = self.whole(size) as f64;
                Value::Float(match self.pick(3) {
                    0 => n,
                    1 => n / 4.0,
                    _ => n / 100.0,
                })
            }
            Shape::Bool => Value::Bool(self.pick(2) == 0),
            Shape::Str => {
                let long = self.pick(size.min(20) + 1);
                Value::str(&self.text(long))
            }
            Shape::Id => Value::Id(format!("id{}", self.pick(size * 4)).into()),
            // Within some years of 2026, on the second.
            Shape::Date => {
                let day = 86_400 * self.whole(size).clamp(-20_000, 20_000);
                Value::Date((1_767_225_600 + day) as f64 + self.pick(86_400) as f64)
            }
            Shape::Duration => Value::Duration(self.whole(size).abs() as f64),
            Shape::Money => Value::Money(self.whole(size) * 25, "GHS".into()),
            Shape::Location => {
                let place = |n: usize| n as f64 / 10_000.0;
                let lat = place(self.pick(1_800_001)) - 90.0;
                let lng = place(self.pick(3_600_001)) - 180.0;
                twila_vm::location(lat, lng, self.pick(100) as f64)
            }
            Shape::Optional(s) => {
                if deep || self.pick(4) == 0 {
                    Value::None
                } else {
                    self.value(s, size, depth)
                }
            }
            Shape::List(s) => Value::list(self.items(s, size, depth)),
            Shape::Set(s) => {
                let mut once: Vec<Value> = Vec::new();
                for v in self.items(s, size, depth) {
                    if !once.contains(&v) {
                        once.push(v);
                    }
                }
                Value::Set(Rc::new(once))
            }
            Shape::Map(s) => {
                let mut m: Vec<(Value, Value)> = Vec::new();
                for v in self.items(s, size, depth) {
                    let long = 1 + self.pick(4);
                    let k = Value::str(&self.text(long));
                    if !m.iter().any(|(have, _)| *have == k) {
                        m.push((k, v));
                    }
                }
                Value::Map(Rc::new(m))
            }
            Shape::Type(t) => {
                let td = self.p.ty(*t);
                match td.kind {
                    TypeKind::Enum => {
                        // Deep in a type that contains itself: a case that ends.
                        let left = DEPTH.saturating_sub(depth);
                        let fits: Vec<usize> = (0..td.cases.len())
                            .filter(|c| (td.cases[*c].shapes.iter()).all(|s| ends(self.p, s, left)))
                            .collect();
                        let c = fits.get(self.pick(fits.len())).copied().unwrap_or(0);
                        let fields = (td.cases[c].shapes.iter())
                            .map(|s| self.value(s, size, depth + 1))
                            .collect();
                        Value::Case(*t, c as u32, Rc::new(fields))
                    }
                    kind => {
                        let fields = (td.fields.iter())
                            .map(|f| self.value(&f.shape, size, depth + 1))
                            .collect();
                        match kind {
                            TypeKind::Entity => Value::Entity(*t, Rc::new(RefCell::new(fields))),
                            _ => Value::Record(*t, Rc::new(fields)),
                        }
                    }
                }
            }
            Shape::Any | Shape::Token | Shape::Fields(_) => Value::None,
        }
    }

    fn items(&mut self, s: &Shape, size: usize, depth: usize) -> Vec<Value> {
        // Shorter lists the deeper they are, or a tree has no end.
        let most = if depth >= DEPTH {
            0
        } else {
            size >> (2 * depth)
        };
        let n = self.pick(most.min(30) + 1);
        (0..n).map(|_| self.value(s, size, depth)).collect()
    }

    /// Letters mostly, and what trips up code that forgets it: spaces,
    /// quotes, a new line, accents, one character made of several.
    fn text(&mut self, long: usize) -> String {
        const ODD: [&str; 10] = [" ", "\"", "\n", "0", "-", ",", "é", "ß", "ɛ", "👩‍🌾"];
        (0..long)
            .map(|_| match self.pick(4) {
                0 => ODD[self.pick(ODD.len())].to_string(),
                _ => char::from(b'a' + self.pick(26) as u8).to_string(),
            })
            .collect()
    }
}

/// Values a step simpler than `v`, the simplest first. Following them always
/// ends: each is shorter, nearer zero, or has a part that is.
fn simpler(p: &Program, shape: &Shape, v: &Value) -> Vec<Value> {
    match (shape, v) {
        (_, Value::Bool(true)) => vec![Value::Bool(false)],
        (_, Value::Int(n)) => nearer_zero(*n).into_iter().map(Value::Int).collect(),
        (_, Value::Money(n, c)) => (nearer_zero(*n).into_iter())
            .map(|n| Value::Money(n, c.clone()))
            .collect(),
        (_, Value::Float(x)) => simpler_float(*x).into_iter().map(Value::Float).collect(),
        (_, Value::Duration(x)) => (simpler_float(*x).into_iter())
            .map(Value::Duration)
            .collect(),
        (_, Value::Str(s)) => simpler_text(s).iter().map(|s| Value::str(s)).collect(),
        (Shape::Optional(s), v) if !v.is_none() => {
            let mut out = vec![Value::None];
            out.extend(simpler(p, s, v));
            out
        }
        (Shape::List(s), Value::List(items)) => (simpler_items(p, s, items).into_iter())
            .map(Value::list)
            .collect(),
        (Shape::Set(s), Value::Set(items)) => (simpler_items(p, s, items).into_iter())
            .filter(|l| (1..l.len()).all(|i| !l[..i].contains(&l[i])))
            .map(|l| Value::Set(Rc::new(l)))
            .collect(),
        (Shape::Map(s), Value::Map(m)) => {
            let mut out: Vec<Vec<(Value, Value)>> = shorter(m);
            for (i, (k, v)) in m.iter().enumerate() {
                for v in simpler(p, s, v) {
                    let mut m = (**m).clone();
                    m[i] = (k.clone(), v);
                    out.push(m);
                }
            }
            out.into_iter().map(|m| Value::Map(Rc::new(m))).collect()
        }
        (Shape::Type(t), Value::Record(_, fields)) => {
            let shapes = p.ty(*t).fields.iter().map(|f| &f.shape);
            (one_simpler(p, shapes, fields).into_iter())
                .map(|f| Value::Record(*t, Rc::new(f)))
                .collect()
        }
        (Shape::Type(t), Value::Entity(_, fields)) => {
            let shapes = p.ty(*t).fields.iter().map(|f| &f.shape);
            (one_simpler(p, shapes, &fields.borrow()).into_iter())
                .map(|f| Value::Entity(*t, Rc::new(RefCell::new(f))))
                .collect()
        }
        (Shape::Type(t), Value::Case(_, c, fields)) => {
            let cases = &p.ty(*t).cases;
            // A case before it that holds nothing, then simpler fields.
            let mut out: Vec<Value> = (0..*c)
                .filter(|i| cases[*i as usize].shapes.is_empty())
                .map(|i| Value::Case(*t, i, Rc::new(Vec::new())))
                .collect();
            let shapes = cases[*c as usize].shapes.iter();
            out.extend(
                (one_simpler(p, shapes, fields).into_iter())
                    .map(|f| Value::Case(*t, *c, Rc::new(f))),
            );
            out
        }
        _ => Vec::new(),
    }
}

/// Each with one of the values simpler.
fn one_simpler<'a>(
    p: &Program,
    shapes: impl Iterator<Item = &'a Shape>,
    values: &[Value],
) -> Vec<Vec<Value>> {
    let mut out = Vec::new();
    for (i, s) in shapes.enumerate().take(values.len()) {
        for v in simpler(p, s, &values[i]) {
            let mut all = values.to_vec();
            all[i] = v;
            out.push(all);
        }
    }
    out
}

fn simpler_items(p: &Program, s: &Shape, items: &[Value]) -> Vec<Vec<Value>> {
    let mut out = shorter(items);
    out.extend(one_simpler(p, items.iter().map(|_| s), items));
    out
}

/// None of it, either half, then without one of them.
fn shorter<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    let n = items.len();
    let mut out = Vec::new();
    if n > 0 {
        out.push(Vec::new());
    }
    if n > 2 {
        out.push(items[..n / 2].to_vec());
        out.push(items[n / 2..].to_vec());
    }
    if n > 1 {
        for i in 0..n {
            let mut some = items.to_vec();
            some.remove(i);
            out.push(some);
        }
    }
    out
}

/// 0, then halfway there and closer, then one less. A negative number tries
/// its opposite too.
fn nearer_zero(n: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if n == 0 {
        return out;
    }
    out.push(0);
    if n < 0 {
        out.push(-n);
    }
    let mut step = n / 2;
    while step != 0 {
        out.push(n - step);
        step /= 2;
    }
    out
}

fn simpler_float(x: f64) -> Vec<f64> {
    if x.fract() == 0.0 {
        return (nearer_zero(x as i64).into_iter())
            .map(|n| n as f64)
            .collect();
    }
    vec![0.0, x.trunc()]
}

fn simpler_text(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<String> = (shorter(&chars).into_iter())
        .map(|c| c.into_iter().collect())
        .collect();
    for (i, c) in chars.iter().enumerate() {
        if *c != 'a' {
            let mut plain = chars.clone();
            plain[i] = 'a';
            out.push(plain.into_iter().collect());
        }
    }
    out
}

/// A copy the block can change: entities are shared, so they're made again.
fn copy(v: &Value) -> Value {
    let all = |vs: &[Value]| vs.iter().map(copy).collect::<Vec<_>>();
    match v {
        Value::Entity(t, f) => Value::Entity(*t, Rc::new(RefCell::new(all(&f.borrow())))),
        Value::Record(t, f) => Value::Record(*t, Rc::new(all(f))),
        Value::Case(t, c, f) => Value::Case(*t, *c, Rc::new(all(f))),
        Value::List(l) => Value::list(all(l)),
        Value::Set(l) => Value::Set(Rc::new(all(l))),
        Value::Map(m) => Value::Map(Rc::new(m.iter().map(|(k, v)| (copy(k), copy(v))).collect())),
        v => v.clone(),
    }
}
