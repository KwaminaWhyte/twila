//! A list's methods that call a function on each item (`std/core.twl`'s
//! `List`): one [`Each`](crate::each::Each) runs it over them all.
//!
//! Each is a function of its own, never inlined: it stays on the stack while
//! the program's function runs, which can call a method like it again. The
//! deepest calls a program may make have to fit on a phone's stack
//! ([`crate::MAX_STACK`]).

use std::cmp::Ordering;

use twila_bytecode::mir::BinOp;

use crate::each::{Lent, lent_binary};
use crate::{Host, Result, Value, Vm, compare, total_order};

/// The methods [`Vm::over_items`] has.
pub(crate) const OVER_ITEMS: &[&str] = &[
    "map", "filter", "find", "count", "any", "all", "sum", "min", "max", "flatMap", "reduce",
    "sorted",
];

impl Vm {
    /// `items.name(args...)`, for a name in [`OVER_ITEMS`].
    #[inline]
    pub(crate) fn over_items(
        &self,
        items: &[Value],
        name: &str,
        args: &[Value],
        host: &mut dyn Host,
    ) -> Result<Value> {
        let a = args.first().unwrap_or(&Value::Missing);
        let b = args.get(1).unwrap_or(&Value::Missing);
        match name {
            "map" => self.map_items(items, a, host),
            "filter" => self.filter_items(items, a, host),
            "find" => {
                let i = self.first_item(items, a, true, host)?;
                Ok(i.map_or(Value::None, |i| items[i].clone()))
            }
            "count" => self.count_items(items, a, host),
            "any" => {
                let i = self.first_item(items, a, true, host)?;
                Ok(Value::Bool(i.is_some()))
            }
            "all" => {
                let i = self.first_item(items, a, false, host)?;
                Ok(Value::Bool(i.is_none()))
            }
            "sum" => self.sum_items(items, a, b, host),
            "min" => self.best_item(items, a, Ordering::Less, host),
            "max" => self.best_item(items, a, Ordering::Greater, host),
            "flatMap" => self.flat_map_items(items, a, host),
            "reduce" => self.reduce_items(items, a, b, host),
            "sorted" => self.sort_items(items, a, host),
            _ => unreachable!("`{name}` isn't in OVER_ITEMS"),
        }
    }

    #[inline(never)]
    fn map_items(&self, items: &[Value], f: &Value, host: &mut dyn Host) -> Result<Value> {
        let mut f = self.each(f, 1, items.len());
        let mut out = Vec::with_capacity(items.len());
        for x in items {
            out.push(f.call(x, host)?.own());
        }
        Ok(Value::list(out))
    }

    #[inline(never)]
    fn filter_items(&self, items: &[Value], f: &Value, host: &mut dyn Host) -> Result<Value> {
        let mut f = self.each(f, 1, items.len());
        let mut out = Vec::new();
        for x in items {
            if f.test(x, host)? {
                out.push(x.clone());
            }
        }
        Ok(Value::list(out))
    }

    /// Where the first item is that `f` says `wanted` for.
    #[inline(never)]
    fn first_item(
        &self,
        items: &[Value],
        f: &Value,
        wanted: bool,
        host: &mut dyn Host,
    ) -> Result<Option<usize>> {
        let mut f = self.each(f, 1, items.len());
        for (i, x) in items.iter().enumerate() {
            if f.test(x, host)? == wanted {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    #[inline(never)]
    fn count_items(&self, items: &[Value], f: &Value, host: &mut dyn Host) -> Result<Value> {
        let mut f = self.each(f, 1, items.len());
        let mut n = 0;
        for x in items {
            n += i64::from(f.test(x, host)?);
        }
        Ok(Value::Int(n))
    }

    /// An empty list sums to `zero`, which the checker asked for (`0.0` for a
    /// `Float`), else `0`.
    #[inline(never)]
    fn sum_items(
        &self,
        items: &[Value],
        f: &Value,
        zero: &Value,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let mut f = self.each(f, 1, items.len());
        let mut total: Option<Lent> = None;
        for x in items {
            let v = f.call(x, host)?;
            total = Some(match total {
                None => v,
                Some(t) => Lent::Own(lent_binary(BinOp::Add, t, v)?),
            });
        }
        Ok(match (total, zero) {
            (Some(t), _) => t.own(),
            (None, Value::Missing) => Value::Int(0),
            (None, zero) => zero.clone(),
        })
    }

    /// The smallest or largest item, by itself or by `by:`; the first of
    /// equals; `none` for an empty list.
    #[inline(never)]
    fn best_item(
        &self,
        items: &[Value],
        by: &Value,
        wanted: Ordering,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let by_itself = matches!(by, Value::Missing | Value::None);
        let mut f = self.each(by, 1, items.len());
        let mut best: Option<(Lent, &Value)> = None;
        for x in items {
            let key = if by_itself {
                Lent::Ref(x)
            } else {
                f.call(x, host)?
            };
            let better = match &best {
                None => true,
                Some((k, _)) => compare(&key, k) == Some(wanted),
            };
            if better {
                best = Some((key, x));
            }
        }
        Ok(best.map_or(Value::None, |b| b.1.clone()))
    }

    #[inline(never)]
    fn flat_map_items(&self, items: &[Value], f: &Value, host: &mut dyn Host) -> Result<Value> {
        let mut f = self.each(f, 1, items.len());
        let mut out = Vec::new();
        for x in items {
            match &*f.call(x, host)? {
                Value::List(inner) | Value::Set(inner) => out.extend_from_slice(inner),
                v => out.push(v.clone()),
            }
        }
        Ok(Value::list(out))
    }

    #[inline(never)]
    fn reduce_items(
        &self,
        items: &[Value],
        from: &Value,
        f: &Value,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let mut f = self.each(f, 2, items.len());
        let mut so_far = Lent::Ref(from);
        for x in items {
            so_far = f.fold(so_far, x, host)?;
        }
        Ok(so_far.own())
    }

    #[inline(never)]
    fn sort_items(&self, items: &[Value], by: &Value, host: &mut dyn Host) -> Result<Value> {
        let mut f = self.each(by, 1, items.len());
        let mut keyed = Vec::with_capacity(items.len());
        for x in items {
            keyed.push((f.call(x, host)?, x));
        }
        Ok(sorted(keyed))
    }
}

/// The items in the order of their keys; equal ones as they came.
#[inline(never)]
fn sorted(mut keyed: Vec<(Lent, &Value)>) -> Value {
    // Whole numbers, the usual key, without looking into a value each time.
    let ints: Option<Vec<(i64, &Value)>> = keyed
        .iter()
        .map(|(k, v)| match &**k {
            Value::Int(n) => Some((*n, *v)),
            _ => None,
        })
        .collect();
    if let Some(mut ints) = ints {
        ints.sort_by_key(|p| p.0);
        return Value::list(ints.into_iter().map(|p| p.1.clone()).collect());
    }
    keyed.sort_by(|p, q| total_order(&p.0, &q.0));
    Value::list(keyed.into_iter().map(|p| p.1.clone()).collect())
}
