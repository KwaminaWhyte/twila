//! Changing a value where it is: `rows.append(x)`, `rows[i].done = true`.
//!
//! What holds the value (a screen's `state`, a box, an entity) gives it up
//! while it changes, so nothing else owns it and lists on the way aren't
//! copied: a loop of a thousand changes to a list costs a thousand changes,
//! not a thousand lists. None of the program's code runs in between, so
//! nothing sees the value missing.

use std::cell::RefCell;
use std::rc::Rc;
use std::slice::Iter;

use twila_bytecode::{Module, Name, Path, Step as Code};

use crate::value::{Binding, Root, Seg};
use crate::{Crash, Host, InstanceId, Result, Value, Vm, index, set_index};

/// What to do to the value at the end of a path.
pub(crate) enum Change<'a> {
    Set(Value),
    /// A method that changes what it's called on, with its arguments.
    Do(&'a str, Vec<Value>),
}

/// The way from a root to the value to change: a binding's path, then the
/// code's, whose indexes are in `at`.
#[derive(Clone)]
struct Steps<'a> {
    module: &'a Module,
    bound: Iter<'a, Seg>,
    code: Iter<'a, Code>,
    at: Iter<'a, Value>,
}

enum Step<'a> {
    Field(&'a str, Option<Name>),
    Index(&'a Value),
}

impl<'a> Steps<'a> {
    fn is_empty(&self) -> bool {
        self.bound.len() == 0 && self.code.len() == 0
    }

    fn next(&mut self) -> Option<Step<'a>> {
        if let Some(s) = self.bound.next() {
            return Some(match s {
                Seg::Field(n) => Step::Field(n, None),
                Seg::Index(i) => Step::Index(i),
            });
        }
        Some(match self.code.next()? {
            Code::Field(n) => Step::Field(self.module.name(*n), Some(*n)),
            Code::Index => Step::Index(self.at.next()?),
        })
    }
}

fn is_shared(v: &Value) -> bool {
    matches!(v, Value::Entity(..) | Value::Object(_))
}

fn cant_index(v: &Value) -> Crash {
    Crash::new(format!("{} can't be indexed", v.kind()))
}

impl Vm {
    /// Change what `path` leads to from `root`: a screen (its member), a
    /// binding, a box, or a plain value. The root, changed if it's a plain
    /// value, then what the change answers.
    pub(crate) fn change_at(
        &self,
        root: Value,
        path: &Path,
        at: &[Value],
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<(Value, Value)> {
        let steps = Steps {
            module: &self.module,
            bound: [].iter(),
            code: path.steps.iter(),
            at: at.iter(),
        };
        // It runs a closure of the program's on every item: first, while
        // everything is in its place.
        if let Change::Do(name @ "removeWhere", args) = change {
            let now = self.value_at(&root, path.member, steps.clone(), host)?;
            let (kept, r) = self.mutate(name, now, args, host)?;
            let (root, _) = self.change_from(root, path.member, steps, Change::Set(kept), host)?;
            return Ok((root, r));
        }
        self.change_from(root, path.member, steps, change, host)
    }

    /// Write through a binding with a path (`$row.done`).
    pub(crate) fn change_bound(&self, b: &Binding, v: Value, host: &mut dyn Host) -> Result<()> {
        let steps = Steps {
            module: &self.module,
            bound: b.path.iter(),
            code: [].iter(),
            at: [].iter(),
        };
        self.change_root(&b.root, steps, Change::Set(v), host)?;
        Ok(())
    }

    fn change_from<'a>(
        &self,
        root: Value,
        member: Option<u32>,
        mut steps: Steps<'a>,
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<(Value, Value)> {
        let r = match (root, member) {
            (Value::Instance(i), Some(k)) => self.change_member(i, k, steps, change, host)?,
            (Value::Binding(b), None) => {
                // The binding's path comes first. `steps` borrows it, so
                // it's made again with this function's lifetime.
                let steps = Steps {
                    module: &self.module,
                    bound: b.path.iter(),
                    code: steps.code.clone(),
                    at: steps.at.clone(),
                };
                self.change_root(&b.root, steps, change, host)?
            }
            (Value::Box(b), None) => self.change_box(&b, steps, change, host)?,
            (mut v, _) => {
                let r = match self.shared_on(&v, &steps) {
                    Some((e, rest)) => self.change_shared(e, rest, change, host)?,
                    None => self.change_in(&mut v, &mut steps, change, host)?.0,
                };
                return Ok((v, r));
            }
        };
        Ok((Value::Unit, r))
    }

    fn change_root(
        &self,
        root: &Root,
        steps: Steps<'_>,
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        match root {
            Root::Member(i, k) => self.change_member(*i, *k, steps, change, host),
            Root::Box(b) => self.change_box(b, steps, change, host),
            Root::Value(_) => Err(Crash::new("this binding can't be changed")),
        }
    }

    fn change_member(
        &self,
        i: InstanceId,
        k: u32,
        mut steps: Steps<'_>,
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let mut v = host.lend_member(self, i, k)?;
        if let Some((e, rest)) = self.shared_on(&v, &steps) {
            let itself = is_shared(&v).then(|| v.clone());
            host.give_member(self, i, k, v, false)?;
            let r = self.change_shared(e, rest, change, host)?;
            // `player.x = 1` redraws what shows `player`.
            if let Some(v) = itself {
                host.set_member(self, i, k, v)?;
            }
            return Ok(r);
        }
        let r = self.change_in(&mut v, &mut steps, change, host);
        let changed = matches!(r, Ok((_, true)));
        host.give_member(self, i, k, v, changed)?;
        Ok(r?.0)
    }

    fn change_box(
        &self,
        b: &RefCell<Value>,
        mut steps: Steps<'_>,
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let shared = self.shared_on(&b.borrow(), &steps);
        if let Some((e, rest)) = shared {
            return self.change_shared(e, rest, change, host);
        }
        let mut v = b.take();
        let r = self.change_in(&mut v, &mut steps, change, host);
        b.replace(v);
        Ok(r?.0)
    }

    /// The first entity (or object of the host's) on the way, and the rest
    /// of the way from it. What holds it stays as it is: only its own
    /// fields change.
    fn shared_on<'a>(&self, v: &Value, steps: &Steps<'a>) -> Option<(Value, Steps<'a>)> {
        let mut steps = steps.clone();
        let mut v = v;
        while !steps.is_empty() {
            if is_shared(v) {
                return Some((v.clone(), steps));
            }
            v = match (v, steps.next()?) {
                (Value::Record(t, fields), Step::Field(name, n)) => {
                    &fields[self.place_of(*t, name, n)?]
                }
                (Value::List(l), Step::Index(i)) => l.get(usize::try_from(i.as_int()?).ok()?)?,
                (Value::Map(m), Step::Index(i)) => &m.iter().find(|e| e.0 == *i)?.1,
                _ => return None,
            };
        }
        None
    }

    fn place_of(
        &self,
        t: twila_bytecode::mir::TypeId,
        name: &str,
        n: Option<Name>,
    ) -> Option<usize> {
        match n {
            Some(n) => self.field_at(t, n),
            None => self.module.program.ty(t).field(name),
        }
    }

    /// Change a field of an entity, or something in it.
    fn change_shared(
        &self,
        e: Value,
        mut steps: Steps<'_>,
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let Some(Step::Field(name, n)) = steps.next() else {
            return Err(cant_index(&e));
        };
        let Value::Entity(t, fields) = &e else {
            let mut inner = match change {
                Change::Set(v) if steps.is_empty() => {
                    self.set_field_only(e, name, v)?;
                    return Ok(Value::Unit);
                }
                _ => self.field(&e, name, host)?,
            };
            let r = match self.shared_on(&inner, &steps) {
                Some((e, rest)) => self.change_shared(e, rest, change, host)?,
                None => self.change_in(&mut inner, &mut steps, change, host)?.0,
            };
            self.set_field_only(e, name, inner)?;
            return Ok(r);
        };
        let i = self
            .place_of(*t, name, n)
            .ok_or_else(|| Crash::new(format!("no field `{name}`")))?;
        let shared = self.shared_on(&fields.borrow()[i], &steps);
        let r = if let Some((e, rest)) = shared {
            self.change_shared(e, rest, change, host)?
        } else {
            let mut v = std::mem::take(&mut fields.borrow_mut()[i]);
            let r = self.change_in(&mut v, &mut steps, change, host);
            fields.borrow_mut()[i] = v;
            r?.0
        };
        self.tell_changed(&e, host)?;
        Ok(r)
    }

    /// Change `v`, or something in it, with no entity on the way: what the
    /// change answers, and whether anything is different. `v` stays as it
    /// was if this crashes.
    fn change_in(
        &self,
        v: &mut Value,
        steps: &mut Steps<'_>,
        change: Change<'_>,
        host: &mut dyn Host,
    ) -> Result<(Value, bool)> {
        let Some(step) = steps.next() else {
            return match change {
                Change::Set(new) => {
                    let changed = is_shared(&new) || !v.same(&new);
                    *v = new;
                    Ok((Value::Unit, changed))
                }
                Change::Do(name, args) => self.change_with(name, v, args),
            };
        };
        match (&mut *v, step) {
            (Value::Record(t, fields), Step::Field(name, n)) => {
                let i = self
                    .place_of(*t, name, n)
                    .ok_or_else(|| Crash::new(format!("no field `{name}`")))?;
                self.change_in(&mut Rc::make_mut(fields)[i], steps, change, host)
            }
            (Value::List(items), Step::Index(i)) => {
                let len = items.len();
                let n = i.as_int().unwrap_or(-1);
                let i = usize::try_from(n)
                    .ok()
                    .filter(|i| *i < len)
                    .ok_or_else(|| {
                        Crash::new(format!(
                            "index {n} is outside the list (it has {len} items)"
                        ))
                    })?;
                self.change_in(&mut Rc::make_mut(items)[i], steps, change, host)
            }
            (Value::Map(entries), Step::Index(key)) => {
                if let Some(i) = entries.iter().position(|e| e.0 == *key) {
                    return self.change_in(&mut Rc::make_mut(entries)[i].1, steps, change, host);
                }
                let mut new = Value::None;
                let (r, _) = self.change_in(&mut new, steps, change, host)?;
                Rc::make_mut(entries).push((key.clone(), new));
                Ok((r, true))
            }
            // A value made again with the change, like a `Point`.
            (now, Step::Field(name, _)) => {
                let (new, r) = match change {
                    Change::Set(x) if steps.is_empty() => (x, Value::Unit),
                    change => {
                        let mut inner = self.field(now, name, host)?;
                        let (r, _) = self.change_in(&mut inner, steps, change, host)?;
                        (inner, r)
                    }
                };
                let new = self.set_field_only(now.clone(), name, new)?;
                let changed = !now.same(&new);
                *now = new;
                Ok((r, changed))
            }
            (now, Step::Index(i)) => Err(set_index(now.clone(), i, Value::Unit)
                .err()
                .unwrap_or_else(|| cant_index(now))),
        }
    }

    /// What's there now.
    fn value_at(
        &self,
        root: &Value,
        member: Option<u32>,
        mut steps: Steps<'_>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let mut v = match (root, member) {
            (Value::Instance(i), Some(k)) => host.member(self, *i, k)?,
            _ => self.deref(root.clone(), host)?,
        };
        while let Some(step) = steps.next() {
            v = match step {
                Step::Field(name, _) => self.field(&v, name, host)?,
                Step::Index(i) => index(&v, i)?,
            };
        }
        Ok(v)
    }
}
