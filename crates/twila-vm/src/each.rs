//! Closures given to a list's methods (`rows.count { it.done }`), run once
//! per item without a call's costs.
//!
//! A call makes a stack for its arguments, a fiber and a frame, and clones
//! every value it reads. Over ten thousand rows that is nearly all the time
//! an update takes. [`Each`] sets up once, then runs the closure's bytecode
//! on a stack of [`Lent`] values: reading `it.done` borrows the field where
//! it is. Ops that need values of their own get clones and go through
//! [`Vm::step`], so what a program does can't differ. A closure with an op
//! that isn't here (`await`, a loop) is called the usual way.

use twila_bytecode::mir::{BinOp, FnId, UnOp};
use twila_bytecode::{Code, Name, Op};

use crate::quick::Quick;
use crate::{Crash, Host, MAX_TRACE, Result, Value, Vm, binary, index};

/// A value on the stack: where it already is, or one made on the way.
pub(crate) enum Lent<'a> {
    Ref(&'a Value),
    Own(Value),
}

impl Lent<'_> {
    pub(crate) fn own(self) -> Value {
        match self {
            Lent::Ref(v) => v.clone(),
            Lent::Own(v) => v,
        }
    }

    /// Again: a borrowed value stays borrowed.
    fn again(&self) -> Self {
        match self {
            Lent::Ref(v) => Lent::Ref(v),
            Lent::Own(v) => Lent::Own(v.clone()),
        }
    }
}

impl std::ops::Deref for Lent<'_> {
    type Target = Value;
    fn deref(&self) -> &Value {
        match self {
            Lent::Ref(v) => v,
            Lent::Own(v) => v,
        }
    }
}

/// A function value about to be called on each of a list's items.
pub(crate) struct Each<'a> {
    vm: &'a Vm,
    f: &'a Value,
    /// The closure, when it's a small expression.
    quick: Option<Quick<'a>>,
    /// The closure, when its code can run on borrowed values.
    light: Option<Light<'a>>,
    stack: Vec<Lent<'a>>,
    /// Counted in [`Vm::go_deeper`] from the first item on.
    entered: bool,
}

struct Light<'a> {
    id: FnId,
    code: &'a Code,
    captures: &'a [Value],
}

impl Drop for Each<'_> {
    fn drop(&mut self) {
        if self.entered {
            self.vm.depth.set(self.vm.depth.get() - 1);
        }
    }
}

impl Vm {
    /// `f`, to be called with `n_args` arguments for each of `n_items`.
    pub(crate) fn each<'a>(&'a self, f: &'a Value, n_args: usize, n_items: usize) -> Each<'a> {
        let light = match f {
            Value::Closure(c) => {
                let code = self.module.code(c.func);
                let params = &self.module.program.func(c.func).params;
                // A parameter past the arguments may have a default to run.
                (params.len() <= n_args && code.ops.iter().all(|op| operands(op).is_some())).then(
                    || Light {
                        id: c.func,
                        code,
                        captures: &c.captures,
                    },
                )
            }
            _ => None,
        };
        #[cfg(test)]
        let light = light.filter(|_| SHORTCUTS.get() > 0);
        // Worth working out for more than a few items.
        let quick = match (f, &light) {
            _ if n_items < 4 => None,
            (Value::KeyPath(name), _) => Some(Quick::key_path(name)),
            (_, Some(l)) => Quick::new(self, &l.code.ops, l.code.n_params as usize, l.captures),
            _ => None,
        };
        #[cfg(test)]
        let quick = quick.filter(|_| SHORTCUTS.get() > 1);
        Each {
            vm: self,
            f,
            quick,
            light,
            stack: Vec::new(),
            entered: false,
        }
    }
}

impl<'a> Each<'a> {
    pub(crate) fn call(&mut self, x: &'a Value, host: &mut dyn Host) -> Result<Lent<'a>> {
        if let Some(q) = &self.quick {
            let v = match q.place(self.vm, &[x]) {
                Some(v) => Some(Lent::Ref(v)),
                None => q.plain(self.vm, &[x]).map(Lent::Own),
            };
            if let Some(v) = v {
                self.count_call();
                return Ok(v);
            }
        }
        self.call_with([Lent::Ref(x)], host)
    }

    /// Whether the function says `true` for `x`.
    pub(crate) fn test(&mut self, x: &'a Value, host: &mut dyn Host) -> Result<bool> {
        if let Some(q) = &self.quick
            && let Some(b) = q.test(self.vm, &[x])
        {
            self.count_call();
            return Ok(b);
        }
        Ok(self.call_with([Lent::Ref(x)], host)?.truthy())
    }

    /// The function's value for what `reduce` has so far and the next item.
    pub(crate) fn fold(
        &mut self,
        so_far: Lent<'a>,
        x: &'a Value,
        host: &mut dyn Host,
    ) -> Result<Lent<'a>> {
        if let Some(q) = &self.quick
            && let Some(v) = q.plain(self.vm, &[&so_far, x])
        {
            self.count_call();
            return Ok(Lent::Own(v));
        }
        self.call_with([so_far, Lent::Ref(x)], host)
    }

    /// A [`Quick`] answer is a function entered, as [`Vm::work`] counts.
    fn count_call(&self) {
        if self.light.is_some() {
            self.vm.entered.set(self.vm.entered.get() + 1);
        }
    }

    // Not in each method of a list: it's on the stack while the program runs.
    #[inline(never)]
    fn call_with<const N: usize>(
        &mut self,
        args: [Lent<'a>; N],
        host: &mut dyn Host,
    ) -> Result<Lent<'a>> {
        let vm = self.vm;
        let Some(light) = &self.light else {
            let mut own = vm.stack();
            own.extend(args.into_iter().map(Lent::own));
            return vm.call(self.f, own, host).map(Lent::Own);
        };
        if !self.entered {
            vm.go_deeper(light.id)?;
            self.entered = true;
        }
        vm.entered.set(vm.entered.get() + 1);
        let s = &mut self.stack;
        s.clear();
        s.extend(args.into_iter().take(light.code.n_params as usize));
        s.extend(light.captures.iter().map(Lent::Ref));
        while s.len() < light.code.n_slots as usize {
            s.push(Lent::Own(Value::Unit));
        }
        vm.light(&light.code.ops, s, host).map_err(|mut c| {
            if c.trace.len() < MAX_TRACE {
                c.trace.push(vm.frame_name(light.id));
            }
            c
        })
    }
}

/// How many values the op takes off the stack, or `None` when a [`Light`]
/// closure can't have it: it waits, loops, draws or moves between screens.
fn operands(op: &Op) -> Option<usize> {
    Some(match *op {
        Op::Unit
        | Op::Missing
        | Op::None
        | Op::Bool(_)
        | Op::Int(_)
        | Op::Float(_)
        | Op::Str(_)
        | Op::Color(_)
        | Op::Token(_)
        | Op::KeyPath(_)
        | Op::Load(_)
        | Op::LoadBox(_)
        | Op::Take(_)
        | Op::Dup
        | Op::Swap
        | Op::FnRef(_)
        | Op::BuiltinFn(..)
        | Op::Global(_)
        | Op::Const(_)
        | Op::App
        | Op::Jump(_)
        | Op::Trap(_) => 0,
        Op::Store(_)
        | Op::StoreBox(_)
        | Op::NewBox(_)
        | Op::Pop
        | Op::Deref
        | Op::Bound(_)
        | Op::Member(_)
        | Op::UiParam(_)
        | Op::Field(_)
        | Op::OptField(_)
        | Op::MatchText(_)
        | Op::BindMember(_)
        | Op::BindField(_)
        | Op::BindValue
        | Op::Unary(_)
        | Op::JumpIfFalse(_)
        | Op::JumpIfNone(_)
        | Op::JumpIfSome(_)
        | Op::IsCase(_)
        | Op::IsToken(_)
        | Op::CaseField(_)
        | Op::Return
        | Op::Try
        | Op::CatchJump(_) => 1,
        Op::SetMember(_)
        | Op::SetField(_)
        | Op::Index
        | Op::SetBinding
        | Op::BindIndex
        | Op::Binary(_)
        | Op::Range(_)
        | Op::Point => 2,
        Op::SetIndex => 3,
        Op::Call(_, n)
        | Op::CallMethod(_, n)
        | Op::CallBuiltin(_, _, n)
        | Op::Ctor(_, n)
        | Op::Case(_, _, n)
        | Op::Concat(n)
        | Op::Closure(_, n)
        | Op::Fail(n) => n as usize,
        Op::CallValue(n) | Op::Mutate(_, n) => n as usize + 1,
        Op::List(n) => n as usize,
        Op::Map(n) => 2 * n as usize,
        _ => return None,
    })
}

impl Vm {
    /// Run a [`Light`] closure's code. Slot 0 is at the bottom of `s`.
    fn light<'a>(
        &'a self,
        ops: &'a [Op],
        s: &mut Vec<Lent<'a>>,
        host: &mut dyn Host,
    ) -> Result<Lent<'a>> {
        macro_rules! pop {
            () => {
                s.pop().expect("stack underflow")
            };
        }
        let mut pc = 0;
        loop {
            let op = &ops[pc];
            pc += 1;
            match *op {
                Op::Call(f, n) => {
                    let a = self.lent_args(s, n as usize);
                    s.push(Lent::Own(self.call_fn(f, a, host)?));
                }
                Op::CallValue(n) => {
                    let a = self.lent_args(s, n as usize);
                    let f = pop!();
                    s.push(Lent::Own(self.call(&f, a, host)?));
                }
                Op::CallMethod(name, n) => {
                    let a = self.lent_args(s, n as usize);
                    s.push(Lent::Own(self.call_method(name, a, host)?));
                }
                Op::Jump(a) => pc = a as usize,
                Op::JumpIfFalse(a) => {
                    if !pop!().truthy() {
                        pc = a as usize;
                    }
                }
                Op::JumpIfNone(a) => {
                    if s.last().is_some_and(|v| v.is_none()) {
                        s.pop();
                        pc = a as usize;
                    }
                }
                Op::JumpIfSome(a) => {
                    if s.last().is_some_and(|v| !v.is_none()) {
                        pc = a as usize;
                    } else {
                        s.pop();
                    }
                }
                Op::Return => return Ok(pop!()),
                Op::Try => {
                    if matches!(s.last().map(|v| &**v), Some(Value::Err(_))) {
                        return Ok(pop!());
                    }
                }
                Op::CatchJump(a) => match s.last().map(|v| &**v) {
                    Some(Value::Err(e)) => {
                        let e = (**e).clone();
                        s.pop();
                        s.push(Lent::Own(e));
                    }
                    _ => pc = a as usize,
                },
                op => self.lent_op(op, s, host)?,
            }
        }
    }

    /// The top `n` values, as a call's arguments.
    #[inline(never)]
    fn lent_args(&self, s: &mut Vec<Lent<'_>>, n: usize) -> Vec<Value> {
        let mut a = self.stack();
        a.extend(s.drain(s.len() - n..).map(Lent::own));
        a
    }

    /// One op that calls nothing and jumps nowhere. Apart from [`Vm::light`],
    /// whose stack stays while the program's functions run inside it.
    #[inline(never)]
    fn lent_op<'a>(&'a self, op: Op, s: &mut Vec<Lent<'a>>, host: &mut dyn Host) -> Result<()> {
        macro_rules! pop {
            () => {
                s.pop().expect("stack underflow")
            };
        }
        match op {
            Op::Load(slot) => {
                let v = s[slot as usize].again();
                s.push(v);
            }
            Op::Take(slot) => {
                let v = std::mem::replace(&mut s[slot as usize], Lent::Own(Value::Unit));
                s.push(v);
            }
            Op::Store(slot) => {
                let v = pop!();
                s[slot as usize] = v;
            }
            Op::LoadBox(slot) => {
                let v = match &*s[slot as usize] {
                    Value::Box(b) => Lent::Own(b.borrow().clone()),
                    _ => s[slot as usize].again(),
                };
                s.push(v);
            }
            Op::StoreBox(slot) => {
                let v = pop!().own();
                if let Value::Box(b) = &*s[slot as usize] {
                    *b.borrow_mut() = v;
                } else {
                    s[slot as usize] = Lent::Own(boxed(v));
                }
            }
            Op::NewBox(slot) => {
                let v = pop!().own();
                s[slot as usize] = Lent::Own(boxed(v));
            }
            Op::Bool(b) => s.push(Lent::Own(Value::Bool(b))),
            Op::Int(n) => s.push(Lent::Own(Value::Int(n))),
            Op::Float(x) => s.push(Lent::Own(Value::Float(x))),
            Op::Str(n) => s.push(Lent::Ref(self.text(n))),
            Op::Pop => {
                pop!();
            }
            Op::Dup => {
                let v = s.last().expect("stack underflow").again();
                s.push(v);
            }
            Op::Swap => {
                let n = s.len();
                s.swap(n - 1, n - 2);
            }
            Op::Field(n) => {
                let v = pop!();
                s.push(self.lent_field(v, n, host)?);
            }
            Op::OptField(n) => {
                let v = pop!();
                s.push(if v.is_none() {
                    v
                } else {
                    self.lent_field(v, n, host)?
                });
            }
            Op::Index => {
                let i = pop!();
                let c = pop!();
                s.push(match (&c, &*i) {
                    (Lent::Ref(Value::List(l)), Value::Int(n))
                        if usize::try_from(*n).is_ok_and(|n| n < l.len()) =>
                    {
                        Lent::Ref(&l[*n as usize])
                    }
                    _ => Lent::Own(index(&c, &i)?),
                });
            }
            Op::Binary(op) => {
                let b = pop!();
                let a = pop!();
                s.push(Lent::Own(lent_binary(op, a, b)?));
            }
            Op::Unary(UnOp::Not) if matches!(s.last().map(|v| &**v), Some(Value::Bool(_))) => {
                let v = !pop!().truthy();
                s.push(Lent::Own(Value::Bool(v)));
            }
            Op::IsCase(k) => {
                let v = pop!();
                let is = matches!(&*v, Value::Case(_, c, _) if *c == k);
                s.push(Lent::Own(Value::Bool(is)));
            }
            Op::IsToken(n) => {
                let v = pop!();
                let is = v.as_str() == Some(self.module.name(n));
                s.push(Lent::Own(Value::Bool(is)));
            }
            op => self.step_lent(op, s, host)?,
        }
        Ok(())
    }

    /// Everything else: the VM's own code, on values of its own.
    #[inline(never)]
    fn step_lent(&self, op: Op, s: &mut Vec<Lent<'_>>, host: &mut dyn Host) -> Result<()> {
        let n = operands(&op).ok_or_else(|| Crash::new("not a light closure"))?;
        let mut own = self.lent_args(s, n);
        self.step(op, &mut own, 0, host)?;
        s.extend(own.drain(..).map(Lent::Own));
        self.give_back(own);
        Ok(())
    }

    /// `v.name`, where it is when `v` is borrowed.
    fn lent_field<'a>(&'a self, v: Lent<'a>, n: Name, host: &mut dyn Host) -> Result<Lent<'a>> {
        if let Value::Record(t, fields) = &*v
            && let Some(i) = self.field_at(*t, n)
        {
            return Ok(match v {
                Lent::Ref(Value::Record(_, fields)) => Lent::Ref(&fields[i]),
                _ => Lent::Own(fields[i].clone()),
            });
        }
        self.field(&v, self.module.name(n), host).map(Lent::Own)
    }
}

fn boxed(v: Value) -> Value {
    Value::Box(std::rc::Rc::new(std::cell::RefCell::new(v)))
}

/// [`binary`], cloning nothing for what lists are mostly asked: is it equal,
/// is it more, and sums of plain numbers.
pub(crate) fn lent_binary(op: BinOp, a: Lent<'_>, b: Lent<'_>) -> Result<Value> {
    use std::cmp::Ordering;
    let ordered = |o: Ordering| match op {
        BinOp::Lt => Some(o.is_lt()),
        BinOp::Le => Some(o.is_le()),
        BinOp::Gt => Some(o.is_gt()),
        BinOp::Ge => Some(o.is_ge()),
        _ => None,
    };
    let quick = match (op, &*a, &*b) {
        (BinOp::Eq, a, b) => Some(a == b),
        (BinOp::Ne, a, b) => Some(a != b),
        (_, Value::Int(x), Value::Int(y)) => ordered(x.cmp(y)),
        (_, Value::Str(x), Value::Str(y)) => ordered(x.cmp(y)),
        _ => None,
    };
    match quick {
        Some(b) => Ok(Value::Bool(b)),
        None => binary(op, a.own(), b.own()),
    }
}

#[cfg(test)]
thread_local! {
    /// How far [`Vm::each`] may go: 0 calls the function, 1 has light
    /// closures too, 2 has quick ones. A test compares them.
    static SHORTCUTS: std::cell::Cell<u8> = const { std::cell::Cell::new(2) };
}

#[cfg(test)]
mod tests;
