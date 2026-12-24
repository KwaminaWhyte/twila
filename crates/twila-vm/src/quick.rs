//! What most closures given to a list are: a field, a comparison, a sum of
//! two numbers (`it.done`, `it.id == id`, `!it.synced && it.tries < 3`).
//! [`Quick`] is such a closure as an expression over values where they are,
//! so asking it of a row takes a few nanoseconds and makes nothing.
//!
//! It answers, or it doesn't know (`None`): an overflow, a `binding`, an
//! entity's field. Nothing here has an effect, so the item is then done
//! again by the closure's own code, which gives the value or the crash.

use std::cell::Cell;
use std::rc::Rc;

use twila_bytecode::Op;
use twila_bytecode::mir::{BinOp, TypeId, UnOp};

use crate::{Value, Vm};

pub(crate) struct Quick<'a> {
    nodes: Vec<Node<'a>>,
    root: usize,
}

enum Node<'a> {
    /// The item, or with `reduce` the value so far and the item.
    Arg(usize),
    /// A captured value or a string literal.
    Held(&'a Value),
    Const(Value),
    Field {
        of: usize,
        name: &'a str,
        /// The record type it was last read from and where it is in it.
        at: Cell<(TypeId, u32)>,
        size: Option<Size>,
    },
    Not(usize),
    And(usize, usize),
    Or(usize, usize),
    Binary(BinOp, usize, usize),
    IsCase(usize, u32),
    IsToken(usize, &'a str),
}

#[derive(Clone, Copy)]
enum Size {
    Count,
    IsEmpty,
}

#[derive(Clone, Copy, PartialEq)]
enum Plain {
    Bool(bool),
    Int(i64),
    Float(f64),
}

impl Plain {
    fn of(v: &Value) -> Option<Plain> {
        match v {
            Value::Bool(b) => Some(Plain::Bool(*b)),
            Value::Int(n) => Some(Plain::Int(*n)),
            Value::Float(x) => Some(Plain::Float(*x)),
            _ => None,
        }
    }
}

/// Longer closures aren't one expression, or not a quick one.
const MAX_OPS: usize = 48;

impl<'a> Quick<'a> {
    /// The closure whose code is `ops`, if it's an expression this can do.
    pub(crate) fn new(
        vm: &'a Vm,
        ops: &'a [Op],
        n_params: usize,
        captures: &'a [Value],
    ) -> Option<Quick<'a>> {
        let (Op::Return, body) = ops.split_last()? else {
            return None;
        };
        if ops.len() > MAX_OPS {
            return None;
        }
        let mut q = Quick {
            nodes: Vec::with_capacity(body.len()),
            root: 0,
        };
        q.root = q.parse(vm, ops, 0, body.len(), n_params, captures)?;
        Some(q)
    }

    /// `.price` as a function.
    pub(crate) fn key_path(name: &'a str) -> Quick<'a> {
        let mut q = Quick {
            nodes: vec![Node::Arg(0)],
            root: 0,
        };
        q.root = q.field(0, name);
        q
    }

    fn add(&mut self, n: Node<'a>) -> usize {
        self.nodes.push(n);
        self.nodes.len() - 1
    }

    fn field(&mut self, of: usize, name: &'a str) -> usize {
        self.add(Node::Field {
            of,
            name,
            at: Cell::new((TypeId(u32::MAX), 0)),
            size: match name {
                "count" => Some(Size::Count),
                "isEmpty" => Some(Size::IsEmpty),
                _ => None,
            },
        })
    }

    /// The one value the ops from `pc` to `end` leave on the stack.
    fn parse(
        &mut self,
        vm: &'a Vm,
        ops: &'a [Op],
        mut pc: usize,
        end: usize,
        n_params: usize,
        captures: &'a [Value],
    ) -> Option<usize> {
        let mut stack: Vec<usize> = Vec::new();
        while pc < end {
            let node = match ops[pc] {
                Op::Load(s) if (s as usize) < n_params => Node::Arg(s as usize),
                Op::Load(s) => Node::Held(captures.get(s as usize - n_params)?),
                Op::Str(n) => Node::Held(vm.text(n)),
                Op::Bool(b) => Node::Const(Value::Bool(b)),
                Op::Int(n) => Node::Const(Value::Int(n)),
                Op::Float(x) => Node::Const(Value::Float(x)),
                Op::None => Node::Const(Value::None),
                Op::Token(n) => Node::Const(Value::Token(vm.module.name(n).into())),
                Op::Case(t, k, 0) => Node::Const(Value::Case(t, k, Rc::new(Vec::new()))),
                Op::Field(n) => {
                    let of = stack.pop()?;
                    let f = self.field(of, vm.module.name(n));
                    stack.push(f);
                    pc += 1;
                    continue;
                }
                Op::Unary(UnOp::Not) => Node::Not(stack.pop()?),
                Op::Binary(op) => {
                    let b = stack.pop()?;
                    Node::Binary(op, stack.pop()?, b)
                }
                Op::IsCase(k) => Node::IsCase(stack.pop()?, k),
                Op::IsToken(n) => Node::IsToken(stack.pop()?, vm.module.name(n)),
                // `a && b`: a, `Dup`, jump past the rest if false, `Pop`, b.
                // `a || b` has a `Not` after the `Dup`.
                Op::Dup => {
                    let or = matches!(ops.get(pc + 1), Some(Op::Unary(UnOp::Not)));
                    let jump = pc + 1 + usize::from(or);
                    let (Some(Op::JumpIfFalse(to)), Some(Op::Pop)) =
                        (ops.get(jump), ops.get(jump + 1))
                    else {
                        return None;
                    };
                    let to = *to as usize;
                    if to <= jump + 1 || to > end {
                        return None;
                    }
                    let a = stack.pop()?;
                    let b = self.parse(vm, ops, jump + 2, to, n_params, captures)?;
                    pc = to - 1;
                    if or { Node::Or(a, b) } else { Node::And(a, b) }
                }
                _ => return None,
            };
            let n = self.add(node);
            stack.push(n);
            pc += 1;
        }
        match stack[..] {
            [one] => Some(one),
            _ => None,
        }
    }

    /// The closure's value when it's one that exists already.
    pub(crate) fn place(&self, vm: &Vm, args: &[&'a Value]) -> Option<&'a Value> {
        self.path(self.root, vm, args)
    }

    /// The closure's value when it's a number or a `Bool`.
    pub(crate) fn plain(&self, vm: &Vm, args: &[&Value]) -> Option<Value> {
        Some(match self.eval(self.root, vm, args)? {
            Plain::Bool(b) => Value::Bool(b),
            Plain::Int(n) => Value::Int(n),
            Plain::Float(x) => Value::Float(x),
        })
    }

    /// Whether the closure says `true`.
    pub(crate) fn test(&self, vm: &Vm, args: &[&Value]) -> Option<bool> {
        match self.eval(self.root, vm, args)? {
            Plain::Bool(b) => Some(b),
            _ => None,
        }
    }

    fn path<'b>(&self, n: usize, vm: &Vm, args: &[&'b Value]) -> Option<&'b Value>
    where
        'a: 'b,
    {
        match &self.nodes[n] {
            Node::Arg(i) => args.get(*i).copied(),
            Node::Held(v) => Some(v),
            Node::Field { of, name, at, .. } => {
                let Value::Record(t, fields) = self.path(*of, vm, args)? else {
                    return None;
                };
                let (last, i) = at.get();
                if last == *t {
                    return fields.get(i as usize);
                }
                let i = vm.module.program.ty(*t).field(name)?;
                at.set((*t, i as u32));
                fields.get(i)
            }
            _ => None,
        }
    }

    /// A value to look at: one that exists, or a constant.
    fn seen<'b>(&'b self, n: usize, vm: &Vm, args: &[&'b Value]) -> Option<&'b Value> {
        match &self.nodes[n] {
            Node::Const(v) => Some(v),
            _ => self.path(n, vm, args),
        }
    }

    fn eval(&self, n: usize, vm: &Vm, args: &[&Value]) -> Option<Plain> {
        match &self.nodes[n] {
            Node::Arg(_) | Node::Held(_) | Node::Const(_) => Plain::of(self.seen(n, vm, args)?),
            Node::Field { of, size, .. } => {
                if let Some(v) = self.path(n, vm, args) {
                    return Plain::of(v);
                }
                let len = match self.seen(*of, vm, args)? {
                    Value::List(l) | Value::Set(l) => l.len(),
                    Value::Map(m) => m.len(),
                    Value::Str(s) if matches!(size, Some(Size::IsEmpty)) => s.len(),
                    _ => return None,
                };
                Some(match (*size)? {
                    Size::Count => Plain::Int(len as i64),
                    Size::IsEmpty => Plain::Bool(len == 0),
                })
            }
            Node::Not(a) => match self.eval(*a, vm, args)? {
                Plain::Bool(b) => Some(Plain::Bool(!b)),
                _ => None,
            },
            Node::And(a, b) => match self.eval(*a, vm, args)? {
                Plain::Bool(true) => self.eval(*b, vm, args),
                no @ Plain::Bool(false) => Some(no),
                _ => None,
            },
            Node::Or(a, b) => match self.eval(*a, vm, args)? {
                Plain::Bool(false) => self.eval(*b, vm, args),
                yes @ Plain::Bool(true) => Some(yes),
                _ => None,
            },
            Node::IsCase(a, k) => {
                let v = self.seen(*a, vm, args)?;
                Some(Plain::Bool(matches!(v, Value::Case(_, c, _) if c == k)))
            }
            Node::IsToken(a, name) => {
                let v = self.seen(*a, vm, args)?;
                Some(Plain::Bool(v.as_str() == Some(name)))
            }
            Node::Binary(op, a, b) => {
                if let (Some(x), Some(y)) = (self.seen(*a, vm, args), self.seen(*b, vm, args)) {
                    return seen_binary(*op, x, y);
                }
                plain_binary(*op, self.eval(*a, vm, args)?, self.eval(*b, vm, args)?)
            }
        }
    }
}

fn seen_binary(op: BinOp, a: &Value, b: &Value) -> Option<Plain> {
    match (op, a, b) {
        (BinOp::Eq, a, b) => Some(Plain::Bool(a == b)),
        (BinOp::Ne, a, b) => Some(Plain::Bool(a != b)),
        (_, Value::Str(x), Value::Str(y)) => ordered(op, x.cmp(y)),
        (_, Value::Date(x), Value::Date(y)) | (_, Value::Duration(x), Value::Duration(y)) => {
            ordered(op, x.partial_cmp(y)?)
        }
        (_, a, b) => plain_binary(op, Plain::of(a)?, Plain::of(b)?),
    }
}

/// As [`crate::binary`] has it for two numbers of one kind.
fn plain_binary(op: BinOp, a: Plain, b: Plain) -> Option<Plain> {
    match (a, b) {
        (Plain::Int(x), Plain::Int(y)) => Some(match op {
            BinOp::Add => Plain::Int(x.checked_add(y)?),
            BinOp::Sub => Plain::Int(x.checked_sub(y)?),
            BinOp::Mul => Plain::Int(x.checked_mul(y)?),
            BinOp::Div => Plain::Int(x.checked_div(y)?),
            BinOp::Rem => Plain::Int(x.checked_rem(y)?),
            BinOp::Eq => Plain::Bool(x == y),
            BinOp::Ne => Plain::Bool(x != y),
            _ => return ordered(op, x.cmp(&y)),
        }),
        (Plain::Float(x), Plain::Float(y)) => Some(match op {
            BinOp::Add => Plain::Float(x + y),
            BinOp::Sub => Plain::Float(x - y),
            BinOp::Mul => Plain::Float(x * y),
            BinOp::Div => Plain::Float(x / y),
            BinOp::Rem => Plain::Float(x % y),
            BinOp::Eq => Plain::Bool(x == y),
            BinOp::Ne => Plain::Bool(x != y),
            _ => return ordered(op, x.partial_cmp(&y)?),
        }),
        (Plain::Bool(x), Plain::Bool(y)) => match op {
            BinOp::Eq => Some(Plain::Bool(x == y)),
            BinOp::Ne => Some(Plain::Bool(x != y)),
            _ => None,
        },
        _ => None,
    }
}

fn ordered(op: BinOp, o: std::cmp::Ordering) -> Option<Plain> {
    Some(Plain::Bool(match op {
        BinOp::Lt => o.is_lt(),
        BinOp::Le => o.is_le(),
        BinOp::Gt => o.is_gt(),
        BinOp::Ge => o.is_ge(),
        _ => return None,
    }))
}
