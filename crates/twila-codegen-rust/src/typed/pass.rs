//! One pass over a function: its ops, in order, to Rust.

use twila_bytecode::mir::{BinOp, FnId, UnOp};
use twila_bytecode::{Module, Op};

use super::{At, Entry, Function, Item, Kind, Typed, known, reg, value};

/// One pass over a function.
pub(super) struct Pass<'a> {
    m: &'a Module,
    /// The others (this one is taken out).
    all: &'a Typed,
    index: usize,
    pub(super) f: Function,
    params: Vec<Kind>,
    stack: Vec<Item>,
    loops: Vec<usize>,
    lets: usize,
    pub(super) news: bool,
    out: String,
}

/// The function can't be typed after all.
struct Unfit;

impl<'a> Pass<'a> {
    pub(super) fn new(m: &'a Module, all: &'a Typed, index: usize, mut f: Function) -> Pass<'a> {
        let mut news = false;
        // A parameter's slot starts with the argument, a capture's with it.
        let holds = (m.code[index].n_params + m.code[index].n_captures) as usize;
        for s in 0..holds {
            let k = f.params.get(s).copied().unwrap_or(Kind::Value);
            let joined = f.slots[s].join(k);
            news |= joined != f.slots[s];
            f.slots[s] = joined;
        }
        f.entries.entry(0).or_insert(Entry {
            stack: Vec::new(),
            loops: Vec::new(),
        });
        Pass {
            m,
            all,
            index,
            params: f.params.clone(),
            f,
            stack: Vec::new(),
            loops: Vec::new(),
            lets: 0,
            news,
            out: String::new(),
        }
    }

    pub(super) fn run(&mut self) -> bool {
        let code = &self.m.code[self.index];
        let starts: Vec<usize> = crate::leaders(code).into_iter().collect();
        let one = starts.len() == 1;
        self.f.regs.clear();
        if !one {
            self.line("let mut pc: u32 = 0;\n    loop { match pc {");
        }
        for (b, &start) in starts.iter().enumerate() {
            // Nothing jumps to code after a `return`.
            let Some(entry) = self.f.entries.get(&start).cloned() else {
                continue;
            };
            let end = starts.get(b + 1).copied().unwrap_or(code.ops.len());
            self.loops = entry.loops;
            self.stack = (entry.stack.iter().enumerate())
                .map(|(d, k)| Item {
                    kind: *k,
                    at: At::Reg(d),
                })
                .collect();
            if !one {
                self.line(&format!("{start} => {{"));
            }
            match self.block(start, end) {
                Err(Unfit) => return false,
                Ok(true) => {}
                Ok(false) => {
                    if end >= code.ops.len() || self.go(end).is_err() {
                        return false;
                    }
                }
            }
            if !one {
                self.line("}");
            }
        }
        if !one {
            self.line("_ => unreachable!(\"no such block\"),\n    } }");
        }
        self.f.code = std::mem::take(&mut self.out);
        true
    }

    fn line(&mut self, s: &str) {
        self.out.push_str("    ");
        self.out.push_str(s);
        self.out.push('\n');
    }

    // ---------------------------------------------------------- the stack

    fn push(&mut self, kind: Kind, at: At) {
        self.stack.push(Item { kind, at });
    }

    fn pop(&mut self) -> Result<Item, Unfit> {
        self.stack.pop().ok_or(Unfit)
    }

    /// Push what `expr` gives, worked out here.
    fn push_let(&mut self, kind: Kind, expr: &str) {
        self.lets += 1;
        let name = format!("x{}", self.lets);
        self.line(&format!("let {name}: {} = {expr};", kind.rust()));
        self.push(kind, At::Let(name));
    }

    /// A number or a `Bool`, to read.
    fn plain(&self, x: &Item) -> String {
        match &x.at {
            At::Slot(s) => format!("v{s}"),
            At::Let(n) | At::Expr(n) | At::Lent(n) => n.clone(),
            At::Reg(d) => reg(*d, x.kind),
            At::Missing => "Value::Missing".into(),
        }
    }

    fn float(&self, x: &Item) -> String {
        match x.kind {
            Kind::Int => format!("({} as f64)", self.plain(x)),
            _ => self.plain(x),
        }
    }

    /// The value, to look at.
    fn lent(&self, x: &Item) -> String {
        match (&x.at, x.kind) {
            (At::Lent(e), _) => e.clone(),
            (_, Kind::Value | Kind::Never) => format!("&{}", self.plain(x)),
            (_, k) => format!("&{}", value(k, &self.plain(x))),
        }
    }

    /// The value, to keep.
    fn own(&self, x: &Item) -> String {
        if !matches!(x.kind, Kind::Value | Kind::Never) {
            return value(x.kind, &self.plain(x));
        }
        match &x.at {
            At::Slot(s) => format!("v{s}.clone()"),
            At::Reg(d) => format!("std::mem::take(&mut {})", reg(*d, x.kind)),
            At::Lent(e) => format!("{e}.clone()"),
            _ => self.plain(x),
        }
    }

    /// `x` was only looked at, and nothing reads it again: let go of it now,
    /// as the VM does. A list still held here when `rows[i].done = ..` runs
    /// has two owners, and all of it is copied.
    fn drop_read(&mut self, x: &Item) {
        match (&x.at, x.kind) {
            (At::Let(n), Kind::Value | Kind::Never) => self.line(&format!("drop({n});")),
            (At::Reg(d), Kind::Value | Kind::Never) => {
                self.line(&format!("{} = Value::Unit;", reg(*d, x.kind)));
            }
            _ => {}
        }
    }

    /// `x` as a `kind`, which is its own or [`Kind::Value`].
    fn held_as(&self, x: &Item, kind: Kind) -> String {
        match kind {
            Kind::Value | Kind::Never => self.own(x),
            Kind::Unit => "()".into(),
            _ => self.plain(x),
        }
    }

    fn truthy(&self, x: &Item) -> String {
        match x.kind {
            Kind::Bool => self.plain(x),
            Kind::Value | Kind::Never => format!("({}).truthy()", self.lent(x)),
            _ => "false".into(),
        }
    }

    // ----------------------------------------------------------- the slots

    /// The slot's about to change: what's on the stack from it is copied.
    fn leave(&mut self, slot: u32) {
        for i in 0..self.stack.len() {
            if self.stack[i].at == At::Slot(slot) {
                let x = self.stack[i].clone();
                self.lets += 1;
                let name = format!("x{}", self.lets);
                let from = self.held_as(&x, x.kind);
                self.line(&format!("let {name}: {} = {from};", x.kind.rust()));
                self.stack[i].at = At::Let(name);
            }
        }
    }

    fn slot_is(&mut self, slot: u32, k: Kind) -> Kind {
        let s = &mut self.f.slots[slot as usize];
        let joined = s.join(k);
        self.news |= joined != *s;
        *s = joined;
        joined
    }

    // ---------------------------------------------------------- the blocks

    /// Go to `target` with the stack as it is. Doesn't change the stack: a
    /// branch may not be taken.
    fn go(&mut self, target: usize) -> Result<(), Unfit> {
        let kinds: Vec<Kind> = self.stack.iter().map(|x| x.kind).collect();
        let joined = match self.f.entries.get_mut(&target) {
            None => {
                self.news = true;
                self.f.entries.insert(
                    target,
                    Entry {
                        stack: kinds.clone(),
                        loops: self.loops.clone(),
                    },
                );
                kinds
            }
            Some(e) => {
                if e.stack.len() != kinds.len() || e.loops != self.loops {
                    return Err(Unfit);
                }
                for (a, b) in e.stack.iter_mut().zip(&kinds) {
                    let j = a.join(*b);
                    self.news |= j != *a;
                    *a = j;
                }
                e.stack.clone()
            }
        };
        let mut moves = Vec::new();
        for (d, (x, k)) in self.stack.iter().zip(&joined).enumerate() {
            if *k == Kind::Unit {
                continue;
            }
            self.f.regs.insert((d, known(*k)));
            if x.at != At::Reg(d) || x.kind != *k {
                moves.push((d, *k, self.held_as(x, *k)));
            }
        }
        // All read before any is written: one's place may be another's value.
        let single = moves.len() == 1;
        for (d, k, from) in &moves {
            let to = if single {
                reg(*d, *k)
            } else {
                format!("let m{d}")
            };
            self.line(&format!("{to} = {from};"));
        }
        if !single {
            for (d, k, _) in &moves {
                self.line(&format!("{} = m{d};", reg(*d, *k)));
            }
        }
        self.line(&format!("pc = {target}; continue;"));
        Ok(())
    }

    /// `if cond { go to target }`
    fn go_if(&mut self, cond: &str, target: usize) -> Result<(), Unfit> {
        self.line(&format!("if {cond} {{"));
        self.go(target)?;
        self.line("}");
        Ok(())
    }

    fn give(&mut self, x: &Item) {
        let joined = self.f.ret.join(x.kind);
        self.news |= joined != self.f.ret;
        self.f.ret = joined;
        // The function's done with its slots: a list it made has one owner.
        let v = match (&x.at, x.kind) {
            (At::Slot(s), Kind::Value | Kind::Never) => format!("std::mem::take(&mut v{s})"),
            _ => self.held_as(x, joined),
        };
        self.line(&format!("return Ok({v});"));
    }

    /// The ops from `start` to `end`. True if control never gets to `end`.
    fn block(&mut self, start: usize, end: usize) -> Result<bool, Unfit> {
        let ops = &self.m.code[self.index].ops;
        let mut pc = start;
        while pc < end {
            // `for i in lo..<hi`, when both are whole numbers.
            if let Op::Range(inclusive) = ops[pc]
                && pc + 2 < end
                && let (Op::IterStart, Op::Store(slot)) = (ops[pc + 1], ops[pc + 2])
                && let [.., lo, hi] = &self.stack[..]
                && [lo.kind, hi.kind]
                    .iter()
                    .all(|k| matches!(k, Kind::Int | Kind::Never))
                && matches!(self.f.slots[slot as usize], Kind::Never | Kind::Ints)
            {
                let from = format!(
                    "native::ints({}, {}, {inclusive})",
                    self.plain(lo),
                    self.plain(hi)
                );
                self.stack.truncate(self.stack.len() - 2);
                self.slot_is(slot, Kind::Ints);
                self.line(&format!("v{slot} = {from};"));
                pc += 3;
                continue;
            }
            if self.op(pc, ops[pc])? {
                return Ok(true);
            }
            pc += 1;
        }
        Ok(false)
    }

    // ------------------------------------------------------------- the ops

    /// One op. True if control never falls through to the next.
    fn op(&mut self, pc: usize, op: Op) -> Result<bool, Unfit> {
        match op {
            Op::Unit => self.push(Kind::Unit, At::Expr("()".into())),
            Op::Missing => self.push(Kind::Value, At::Missing),
            Op::None => self.push(Kind::Value, At::Expr("Value::None".into())),
            Op::Bool(b) => self.push(Kind::Bool, At::Expr(b.to_string())),
            Op::Int(n) => self.push(Kind::Int, At::Expr(int(n))),
            Op::Float(x) => self.push(Kind::Float, At::Expr(float(x))),
            Op::Str(n) => self.push(Kind::Value, At::Lent(format!("vm.text({n})"))),
            Op::Load(s) => match self.f.slots[s as usize] {
                Kind::Ints => return Err(Unfit),
                k => self.push(k, At::Slot(s)),
            },
            Op::Take(s) => match self.f.slots[s as usize] {
                Kind::Ints => return Err(Unfit),
                k @ (Kind::Value | Kind::Never) => {
                    self.leave(s);
                    self.push_let(k, &format!("std::mem::take(&mut v{s})"));
                }
                k => self.push(k, At::Slot(s)),
            },
            Op::Store(s) => {
                let x = self.pop()?;
                self.leave(s);
                let k = self.slot_is(s, x.kind);
                if x.at != At::Slot(s) {
                    let v = self.held_as(&x, k);
                    self.line(&format!("v{s} = {v};"));
                }
            }
            Op::LoadBox(s) => {
                self.slot_is(s, Kind::Value);
                self.push_let(Kind::Value, &format!("native::unbox(&v{s})"));
            }
            Op::StoreBox(s) | Op::NewBox(s) => {
                let x = self.pop()?;
                self.leave(s);
                self.slot_is(s, Kind::Value);
                let v = self.own(&x);
                let line = match op {
                    Op::NewBox(_) => format!("let v = {v}; v{s} = native::boxed(v);"),
                    _ => format!("let v = {v}; native::store_box(&mut v{s}, v);"),
                };
                self.line(&line);
            }
            Op::Pop => {
                // One a block was given stays where it is until it's written
                // over: let go of it now, as the VM does.
                let x = self.pop()?;
                self.drop_read(&x);
            }
            Op::Dup => {
                let x = self.pop()?;
                match (&x.at, x.kind) {
                    (At::Let(_) | At::Reg(_), Kind::Value | Kind::Never) => {
                        let copy = format!("({}).clone()", self.lent(&x));
                        self.push_let(x.kind, &copy);
                        let copy = self.pop()?;
                        self.stack.push(x);
                        self.stack.push(copy);
                    }
                    _ => {
                        self.stack.push(x.clone());
                        self.stack.push(x);
                    }
                }
            }
            Op::Swap => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.stack.push(b);
                self.stack.push(a);
            }
            Op::Binary(b) => self.binary(b)?,
            Op::Unary(UnOp::Not) => {
                let x = self.pop()?;
                let not = match x.kind {
                    Kind::Bool => format!("!{}", self.plain(&x)),
                    _ => format!("native::not({})?", self.lent(&x)),
                };
                self.push_let(Kind::Bool, &not);
                self.drop_read(&x);
            }
            // A later pass will say what it is.
            Op::Unary(UnOp::Neg) if self.top()? == Kind::Never => {}
            Op::Unary(UnOp::Neg) if self.top()?.number() => {
                let x = self.pop()?;
                let v = self.plain(&x);
                match x.kind {
                    Kind::Int => self.push_let(Kind::Int, &format!("native::neg({v})?")),
                    _ => self.push_let(Kind::Float, &format!("-({v})")),
                }
            }
            Op::Field(n) => {
                let x = self.pop()?;
                let v = format!("vm.read({}, {n}, host)?", self.lent(&x));
                self.push_let(Kind::Value, &v);
                self.drop_read(&x);
            }
            Op::SetField(n) => {
                let v = self.pop()?;
                let c = self.pop()?;
                let v = format!("vm.change({}, {n}, {}, host)?", self.own(&c), self.own(&v));
                self.push_let(Kind::Value, &v);
            }
            Op::Index => {
                let i = self.pop()?;
                let c = self.pop()?;
                let v = format!("twila_vm::index({}, {})?", self.lent(&c), self.lent(&i));
                self.push_let(Kind::Value, &v);
                self.drop_read(&c);
                self.drop_read(&i);
            }
            Op::SetIndex => {
                let i = self.pop()?;
                let v = self.pop()?;
                let c = self.pop()?;
                let v = format!(
                    "twila_vm::set_index({}, {}, {})?",
                    self.own(&c),
                    self.lent(&i),
                    self.own(&v)
                );
                self.push_let(Kind::Value, &v);
                self.drop_read(&i);
            }
            Op::Call(f, n) => self.call(f, n as usize)?,
            Op::CallValue(n) => {
                let a = self.args(n as usize)?;
                let f = self.pop()?;
                let v = format!("vm.call({}, vm.with([{a}]), host)?", self.lent(&f));
                self.push_let(Kind::Value, &v);
                self.drop_read(&f);
            }
            Op::CallMethod(name, n) => self.method(name, n as usize)?,
            Op::Jump(a) => {
                self.go(a as usize)?;
                return Ok(true);
            }
            Op::JumpIfFalse(a) => {
                let x = self.pop()?;
                let no = format!("!{}", self.truthy(&x));
                self.go_if(&no, a as usize)?;
                self.drop_read(&x);
            }
            Op::JumpIfNone(a) => {
                let x = self.pop()?;
                if matches!(x.kind, Kind::Value | Kind::Never) {
                    let none = format!("({}).is_none()", self.lent(&x));
                    self.go_if(&none, a as usize)?;
                }
                self.stack.push(x);
            }
            Op::JumpIfSome(a) => {
                if !matches!(self.top()?, Kind::Value | Kind::Never) {
                    self.go(a as usize)?;
                    return Ok(true);
                }
                let x = self.pop()?;
                let some = format!("!({}).is_none()", self.lent(&x));
                self.stack.push(x);
                self.go_if(&some, a as usize)?;
                self.pop()?;
            }
            Op::IterStart => {
                let x = self.pop()?;
                let v = self.vm_op(pc, &self.own(&x));
                self.push_let(Kind::Value, &v);
            }
            Op::IterNext(s, a) => {
                self.lets += 1;
                let name = format!("x{}", self.lets);
                let (kind, next) = match self.f.slots[s as usize] {
                    Kind::Ints => (Kind::Int, "native::next_int(&mut "),
                    _ => (Kind::Value, "twila_vm::iter_next(&"),
                };
                self.line(&format!("let Some({name}) = {next}v{s}) else {{"));
                self.go(a as usize)?;
                self.line("};");
                self.push(kind, At::Let(name));
            }
            Op::LoopEnter => self.loops.push(self.stack.len()),
            Op::LoopExit => {
                self.loops.pop();
            }
            Op::BreakTo(a) => {
                if let Some(h) = self.loops.last() {
                    self.stack.truncate(*h);
                }
                self.go(a as usize)?;
                return Ok(true);
            }
            Op::Return => {
                let x = self.pop()?;
                self.give(&x);
                return Ok(true);
            }
            Op::Try => {
                if matches!(self.top()?, Kind::Value | Kind::Never) {
                    let x = self.pop()?;
                    self.line(&format!("if matches!({}, Value::Err(_)) {{", self.lent(&x)));
                    self.give(&x);
                    self.line("}");
                    self.stack.push(x);
                }
            }
            Op::CatchJump(a) => {
                if !matches!(self.top()?, Kind::Value | Kind::Never) {
                    self.go(a as usize)?;
                    return Ok(true);
                }
                let fine = format!("!matches!({}, Value::Err(_))", {
                    let x = self.stack.last().ok_or(Unfit)?;
                    self.lent(x)
                });
                self.go_if(&fine, a as usize)?;
                let x = self.pop()?;
                let v = format!("native::caught({})", self.lent(&x));
                self.push_let(Kind::Value, &v);
                self.drop_read(&x);
            }
            Op::Fail(n) => {
                let a = self.args(n as usize)?;
                let v = self.vm_op(pc, &a);
                self.line(&format!(
                    "{v};\n    unreachable!(\"`fail` always crashes\");"
                ));
                return Ok(true);
            }
            Op::Trap(_) => {
                let v = self.vm_op(pc, "");
                self.line(&format!(
                    "{v};\n    unreachable!(\"a trap always crashes\");"
                ));
                return Ok(true);
            }
            // The VM's own code for the op, on values.
            Op::SetMember(_) | Op::SetBinding => {
                let a = self.args(2)?;
                let v = self.vm_op(pc, &a);
                self.line(&format!("{v};"));
            }
            Op::Mutate(..) | Op::MutateAt(..) => {
                let a = self.args(op.takes().ok_or(Unfit)?)?;
                self.lets += 2;
                let (c, r) = (format!("x{}", self.lets - 1), format!("x{}", self.lets));
                let v = self.vm_op(pc, &a).replacen("vm.op(", "vm.op2(", 1);
                self.line(&format!("let ({c}, {r}) = {v};"));
                self.push(Kind::Value, At::Let(c));
                self.push(Kind::Value, At::Let(r));
            }
            op => {
                let a = self.args(op.takes().ok_or(Unfit)?)?;
                let v = self.vm_op(pc, &a);
                self.push_let(Kind::Value, &v);
            }
        }
        Ok(false)
    }

    fn top(&self) -> Result<Kind, Unfit> {
        self.stack.last().map(|x| x.kind).ok_or(Unfit)
    }

    /// The top `n`, first to last, as values to keep.
    fn args(&mut self, n: usize) -> Result<String, Unfit> {
        let from = self.stack.len().checked_sub(n).ok_or(Unfit)?;
        let a: Vec<String> = self.stack[from..].iter().map(|x| self.own(x)).collect();
        self.stack.truncate(from);
        Ok(a.join(", "))
    }

    fn vm_op(&self, pc: usize, args: &str) -> String {
        format!(
            "vm.op(vm.module.code[{}].ops[{pc}], [{args}], host)?",
            self.index
        )
    }

    fn binary(&mut self, op: BinOp) -> Result<(), Unfit> {
        let b = self.pop()?;
        let a = self.pop()?;
        let compares = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        let sign = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            _ => return Err(Unfit),
        };
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        let mut looked = false;
        let (kind, v) = match (a.kind, b.kind) {
            // Nothing's known of one yet: a later pass will say.
            (Kind::Never, _) | (_, Kind::Never) if !compares => {
                (Kind::Never, "Value::Unit".to_string())
            }
            (Kind::Int, Kind::Int) if compares => (
                Kind::Bool,
                format!("{} {sign} {}", self.plain(&a), self.plain(&b)),
            ),
            (Kind::Bool, Kind::Bool) if equality => (
                Kind::Bool,
                format!("{} {sign} {}", self.plain(&a), self.plain(&b)),
            ),
            (Kind::Int, Kind::Int) => {
                let name = match op {
                    BinOp::Add => "add",
                    BinOp::Sub => "sub",
                    BinOp::Mul => "mul",
                    BinOp::Div => "div",
                    _ => "rem",
                };
                (
                    Kind::Int,
                    format!("native::{name}({}, {})?", self.plain(&a), self.plain(&b)),
                )
            }
            (x, y) if x.number() && y.number() => {
                let (a, b) = (self.float(&a), self.float(&b));
                if equality {
                    (Kind::Bool, format!("{a} {sign} {b}"))
                } else if compares {
                    (
                        Kind::Bool,
                        format!("native::order(BinOp::{op:?}, {a}, {b})?"),
                    )
                } else {
                    (Kind::Float, format!("{a} {sign} {b}"))
                }
            }
            _ if compares => {
                looked = true;
                (
                    Kind::Bool,
                    format!(
                        "native::test(BinOp::{op:?}, {}, {})?",
                        self.lent(&a),
                        self.lent(&b)
                    ),
                )
            }
            _ => (
                Kind::Value,
                format!(
                    "native::arith(BinOp::{op:?}, {}, {})?",
                    self.own(&a),
                    self.own(&b)
                ),
            ),
        };
        self.push_let(kind, &v);
        if looked {
            self.drop_read(&a);
            self.drop_read(&b);
        }
        Ok(())
    }

    /// A call of the program's own function: a Rust call when it's typed and
    /// the arguments are what it takes.
    fn call(&mut self, f: FnId, n: usize) -> Result<(), Unfit> {
        let from = self.stack.len().checked_sub(n).ok_or(Unfit)?;
        let own = f.index() == self.index;
        let callee = if own {
            Some((&self.params, self.f.ret))
        } else {
            self.all.fns[f.index()].as_ref().map(|c| (&c.params, c.ret))
        };
        let args = &self.stack[from..];
        let direct = callee.filter(|(params, _)| {
            params.len() == n
                && self.m.code(f).n_captures == 0
                && args.iter().zip(*params).all(|(a, p)| {
                    a.at != At::Missing
                        && (*p == Kind::Value || *p == a.kind || a.kind == Kind::Never)
                })
        });
        if let Some((params, ret)) = direct {
            let a: String = args
                .iter()
                .zip(params)
                .map(|(a, p)| format!(", {}", self.held_as(a, *p)))
                .collect();
            self.stack.truncate(from);
            self.push_let(ret, &format!("t{}(vm, host{a})?", f.0));
            return Ok(());
        }
        let a = self.args(n)?;
        let v = format!("vm.call_fn(FnId({}), vm.with([{a}]), host)?", f.0);
        self.push_let(Kind::Value, &v);
        Ok(())
    }

    /// `args[0].name(args[1..])`: a number's own method in Rust, as
    /// `builtins.rs` has it.
    fn method(&mut self, name: u32, n: usize) -> Result<(), Unfit> {
        let from = self.stack.len().checked_sub(n).ok_or(Unfit)?;
        let kinds: Vec<Kind> = self.stack[from..].iter().map(|x| x.kind).collect();
        let x: Vec<String> = self.stack[from..].iter().map(|x| self.plain(x)).collect();
        if kinds.contains(&Kind::Never) {
            self.stack.truncate(from);
            self.push_let(Kind::Never, "Value::Unit");
            return Ok(());
        }
        let in_rust = match (&kinds[..], self.m.name(name)) {
            ([Kind::Int], "toFloat") => Some((Kind::Float, format!("{} as f64", x[0]))),
            ([Kind::Int], "abs") => Some((Kind::Int, format!("native::abs({})?", x[0]))),
            ([Kind::Int, Kind::Int], m @ ("min" | "max")) => {
                Some((Kind::Int, format!("i64::{m}({}, {})", x[0], x[1])))
            }
            ([Kind::Float, Kind::Float], m @ ("min" | "max")) => {
                Some((Kind::Float, format!("f64::{m}({}, {})", x[0], x[1])))
            }
            ([Kind::Float], "abs") => Some((Kind::Float, format!("f64::abs({})", x[0]))),
            ([Kind::Float], "sqrt") => {
                Some((Kind::Float, format!("f64::max({}, 0.0).sqrt()", x[0])))
            }
            ([Kind::Float], m @ ("sin" | "cos")) => {
                Some((Kind::Float, format!("f64::to_radians({}).{m}()", x[0])))
            }
            ([Kind::Float], m @ ("floor" | "ceil" | "round")) => {
                Some((Kind::Int, format!("native::whole(f64::{m}({}))?", x[0])))
            }
            _ => None,
        };
        if let Some((k, v)) = in_rust {
            self.stack.truncate(from);
            self.push_let(k, &v);
            return Ok(());
        }
        let a = self.args(n)?;
        let v = format!("vm.call_method({name}, vm.with([{a}]), host)?");
        self.push_let(Kind::Value, &v);
        Ok(())
    }
}

fn int(n: i64) -> String {
    if n == i64::MIN {
        "i64::MIN".into()
    } else {
        format!("{n}i64")
    }
}

fn float(x: f64) -> String {
    if x.is_finite() {
        // The shortest text that reads back as the same number.
        format!("{x:?}f64")
    } else {
        format!("f64::from_bits({:#x})", x.to_bits())
    }
}
