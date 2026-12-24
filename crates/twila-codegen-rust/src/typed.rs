//! Functions whose values Rust can hold itself (ADR-068): an `Int` in an
//! `i64`, a loop's counter in a register, a call between two of them as a
//! Rust call.
//!
//! [`Typed::new`] works out what kind of value each slot has and each
//! function gives, starting from the parameters' types. It does so by
//! writing the code: a pass over a function that finds a slot holding two
//! kinds makes it a [`Kind::Value`], and the passes go on until none finds
//! anything new. What the last one wrote is the code.
//!
//! Kinds rest on what the code does, and on parameters' types only behind a
//! check: given something else, the function runs as bytecode.

mod pass;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use twila_bytecode::mir::Shape;
use twila_bytecode::{Module, Op};

use pass::Pass;

/// How Rust holds a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// Nothing seen yet: a slot no code has stored to, a function not known
    /// to return.
    Never,
    Unit,
    Int,
    Float,
    Bool,
    /// The numbers a `for` has left, as a pair.
    Ints,
    /// Anything, as the VM has it.
    Value,
}

impl Kind {
    fn join(self, other: Kind) -> Kind {
        match (self, other) {
            (Kind::Never, k) | (k, Kind::Never) => k,
            (a, b) if a == b => a,
            _ => Kind::Value,
        }
    }

    fn rust(self) -> &'static str {
        match self {
            Kind::Unit => "()",
            Kind::Int => "i64",
            Kind::Float => "f64",
            Kind::Bool => "bool",
            Kind::Ints => "(i64, i64)",
            Kind::Never | Kind::Value => "Value",
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Kind::Unit => "()",
            Kind::Int => "0",
            Kind::Float => "0.0",
            Kind::Bool => "false",
            Kind::Ints => "(1, 0)",
            Kind::Never | Kind::Value => "Value::Unit",
        }
    }

    fn number(self) -> bool {
        matches!(self, Kind::Int | Kind::Float)
    }

    fn of(shape: &Shape) -> Kind {
        match shape {
            Shape::Int => Kind::Int,
            Shape::Float => Kind::Float,
            Shape::Bool => Kind::Bool,
            _ => Kind::Value,
        }
    }
}

/// Where a value on the stack is.
#[derive(Clone, Debug, PartialEq)]
enum At {
    /// Still in its slot: copied when it's needed, or before the slot changes.
    Slot(u32),
    /// A `let` of this block's, used once if it's a [`Kind::Value`].
    Let(String),
    /// Where values are between blocks, by height.
    Reg(usize),
    /// An expression with no effect.
    Expr(String),
    /// A borrowed value: `vm.text(3)`.
    Lent(String),
    /// An argument left out.
    Missing,
}

#[derive(Clone, Debug)]
struct Item {
    kind: Kind,
    at: At,
}

/// What's on the stack where a block starts.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    stack: Vec<Kind>,
    loops: Vec<usize>,
}

struct Function {
    params: Vec<Kind>,
    slots: Vec<Kind>,
    entries: BTreeMap<usize, Entry>,
    ret: Kind,
    /// Its code, as the last pass wrote it.
    code: String,
    regs: BTreeSet<(usize, Kind)>,
}

/// The module's functions that can be typed, by `FnId`.
pub(crate) struct Typed {
    fns: Vec<Option<Function>>,
}

impl Typed {
    pub(crate) fn new(m: &Module) -> Typed {
        let fns = m
            .code
            .iter()
            .zip(&m.program.fns)
            .map(|(code, f)| {
                let fits = code.ops.iter().all(|op| {
                    op.takes().is_some()
                        || matches!(
                            op,
                            Op::IterStart
                                | Op::IterNext(..)
                                | Op::LoopEnter
                                | Op::LoopExit
                                | Op::BreakTo(_)
                        )
                });
                (fits && worth_it(&code.ops)).then(|| Function {
                    params: f.params.iter().map(|p| Kind::of(&p.shape)).collect(),
                    slots: vec![Kind::Never; code.n_slots as usize],
                    entries: BTreeMap::new(),
                    ret: Kind::Never,
                    code: String::new(),
                    regs: BTreeSet::new(),
                })
            })
            .collect();
        let mut t = Typed { fns };
        t.settle(m);
        // What nothing ever gives: a function that only calls itself, a slot
        // only read. Whatever it is, it's a value.
        for f in t.fns.iter_mut().flatten() {
            f.ret = known(f.ret);
            f.slots.iter_mut().for_each(|k| *k = known(*k));
        }
        t.settle(m);
        t
    }

    /// Pass over the functions until a pass finds nothing new.
    fn settle(&mut self, m: &Module) {
        loop {
            let mut news = false;
            for i in 0..self.fns.len() {
                let Some(f) = self.fns[i].take() else {
                    continue;
                };
                let mut p = Pass::new(m, self, i, f);
                let ok = p.run();
                news |= p.news || !ok;
                let done = p.f;
                self.fns[i] = ok.then_some(done);
            }
            if !news {
                return;
            }
        }
    }

    pub(crate) fn has(&self, f: usize) -> bool {
        self.fns[f].is_some()
    }

    /// The Rust for the function `i`: `f{i}`, which the table has, `b{i}`,
    /// its body, and `t{i}`, which other typed functions call.
    pub(crate) fn write(&self, out: &mut String, m: &Module, i: usize) {
        let Some(f) = &self.fns[i] else { return };
        let code = &m.code[i];
        let ret = f.ret.rust();
        let n_params = code.n_params as usize;
        let holds = n_params + code.n_captures as usize;
        let kinds: Vec<Kind> = (0..holds)
            .map(|p| f.params.get(p).copied().unwrap_or(Kind::Value))
            .collect();
        let list: String = kinds
            .iter()
            .enumerate()
            .map(|(p, k)| format!(", p{p}: {}", k.rust()))
            .collect();
        let pass: String = (0..holds).map(|p| format!(", p{p}")).collect();

        let _ = writeln!(out, "/// `{}`", code.name.replace('`', "'"));
        let _ = writeln!(
            out,
            "fn f{i}(vm: &Vm, mut args: Vec<Value>, host: &mut dyn Host) -> Result<Value> {{"
        );
        for (p, k) in kinds.iter().enumerate() {
            let case = match k {
                Kind::Int => "Int",
                Kind::Float => "Float",
                Kind::Bool => "Bool",
                _ => continue,
            };
            let _ = writeln!(
                out,
                "    let Value::{case}(p{p}) = args[{p}] else {{ return vm.interpret(FnId({i}), args, host) }};"
            );
        }
        for (p, k) in kinds.iter().enumerate() {
            if *k == Kind::Value {
                let _ = writeln!(out, "    let p{p} = std::mem::take(&mut args[{p}]);");
            }
        }
        let _ = writeln!(out, "    vm.give_back(args);");
        let give = match f.ret {
            Kind::Unit => "b?; Ok(Value::Unit)",
            Kind::Int => "Ok(Value::Int(b?))",
            Kind::Float => "Ok(Value::Float(b?))",
            Kind::Bool => "Ok(Value::Bool(b?))",
            _ => "b",
        };
        let _ = writeln!(out, "    let b = b{i}(vm, host{pass});\n    {give}\n}}\n");

        if n_params == holds && self.called(i) {
            let _ = writeln!(
                out,
                "fn t{i}(vm: &Vm, host: &mut dyn Host{list}) -> Result<{ret}> {{\n    vm.go_in(FnId({i}))?;\n    let r = b{i}(vm, host{pass});\n    vm.come_out(FnId({i}), r)\n}}\n"
            );
        }

        let _ = writeln!(
            out,
            "fn b{i}(vm: &Vm, host: &mut dyn Host{list}) -> Result<{ret}> {{"
        );
        for (s, k) in f.slots.iter().enumerate() {
            let first = match kinds.get(s) {
                Some(p) if p == k => format!("p{s}"),
                Some(p) => value(*p, &format!("p{s}")),
                None => k.empty().to_string(),
            };
            let _ = writeln!(out, "    let mut v{s}: {} = {first};", k.rust());
        }
        for (d, k) in &f.regs {
            let _ = writeln!(
                out,
                "    let mut {}: {} = {};",
                reg(*d, *k),
                k.rust(),
                k.empty()
            );
        }
        out.push_str(&f.code);
        out.push_str("}\n\n");
    }

    /// Whether another typed function calls `i` as Rust.
    fn called(&self, i: usize) -> bool {
        let call = format!(" t{i}(vm, host");
        self.fns.iter().flatten().any(|f| f.code.contains(&call))
    }
}

/// A function with no numbers to hold and no loop gains nothing.
fn worth_it(ops: &[Op]) -> bool {
    ops.iter()
        .any(|op| matches!(op, Op::Binary(_) | Op::Unary(_) | Op::IterNext(..)))
}

fn known(k: Kind) -> Kind {
    if k == Kind::Never { Kind::Value } else { k }
}

fn reg(height: usize, k: Kind) -> String {
    let k = match k {
        Kind::Int => 'i',
        Kind::Float => 'f',
        Kind::Bool => 'b',
        _ => 'v',
    };
    format!("r{height}{k}")
}

/// `x`, held as `k`, as a [`Kind::Value`].
fn value(k: Kind, x: &str) -> String {
    match k {
        Kind::Unit => "Value::Unit".into(),
        Kind::Int => format!("Value::Int({x})"),
        Kind::Float => format!("Value::Float({x})"),
        Kind::Bool => format!("Value::Bool({x})"),
        Kind::Never | Kind::Value | Kind::Ints => x.into(),
    }
}
