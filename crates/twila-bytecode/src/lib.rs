//! Bytecode for the dev VM (docs/03 §1, ADR-003): MIR compiled to a small
//! stack machine.
//!
//! Every expression leaves exactly one value on the stack; statements leave
//! `Unit`. A block pops all but its last value. A builder block (`Views`)
//! keeps one value per item and `Fragment` drops the `Unit`s.

use std::collections::HashMap;

pub use twila_mir as mir;
use twila_mir::{
    AssignOp, BinOp, Callee, ConstId, Expr, FnId, Lit, Nav, Pat, Place, Program, Slot, TypeId,
    UiId, UnOp,
};

/// An index into [`Module::names`].
pub type Name = u32;
/// A code address.
pub type Addr = u32;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Op {
    Unit,
    /// An argument left out: the callee uses its default.
    Missing,
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Name),
    Color(Name),
    Token(Name),
    KeyPath(Name),

    /// Push a slot as it is (a boxed slot's box itself).
    Load(Slot),
    Store(Slot),
    /// Through a boxed slot's box.
    LoadBox(Slot),
    StoreBox(Slot),
    /// Push a slot's value and leave it empty: the value has one owner, so
    /// a change to it (`out.append(x)`) happens in place, not on a copy.
    Take(Slot),
    /// Put the value in a new box in the slot.
    NewBox(Slot),
    Pop,
    Dup,
    Swap,

    /// Read through a binding.
    Deref,
    FnRef(FnId),
    /// Receiver on the stack.
    Bound(FnId),
    BuiltinFn(Name, Name),
    Global(Name),
    Const(ConstId),
    App,

    /// Instance on the stack.
    Member(u32),
    /// Instance, value.
    SetMember(u32),
    UiParam(u32),
    Field(Name),
    OptField(Name),
    /// Container, value: the changed container.
    SetField(Name),
    /// A text pattern (`"card/{last4}"`): its pieces, joined by `\0`.
    /// Pops the text; pushes the list of what each name takes, or `none`.
    MatchText(Name),
    Index,
    /// Container, value, index: the changed container.
    SetIndex,
    /// Binding, value.
    SetBinding,

    // Bindings (`$x`)
    BindMember(u32),
    BindBox(Slot),
    BindField(Name),
    /// Binding, index.
    BindIndex,
    /// A binding that can't be written to (a plain value).
    BindValue,

    /// Arguments in parameter order on the stack.
    Call(FnId, u16),
    /// Receiver, then arguments.
    CallMethod(Name, u16),
    CallBuiltin(Name, Name, u16),
    /// Callee, then arguments.
    CallValue(u16),
    Ctor(TypeId, u16),
    /// Arguments, then the extra view arguments named in the list
    /// (`Trash(says: "Delete")`).
    MakeUi(UiId, u16, u32, u32),
    /// Arguments, then the extra view arguments named in the list.
    MakeView(Name, u32, u16, u32),
    /// Container, arguments: the changed container, then the result.
    Mutate(Name, u16),
    Case(TypeId, u32, u16),

    Binary(BinOp),
    Unary(UnOp),
    Range(bool),
    Concat(u16),
    List(u32),
    Map(u32),
    Point,
    /// The items a builder block drew; `Unit`s are dropped and nested
    /// fragments flattened.
    Fragment(u32),
    /// Captured values, then the closure.
    Closure(FnId, u16),

    Jump(Addr),
    /// Pops the condition.
    JumpIfFalse(Addr),
    /// If the top is `none`, pop it and jump.
    JumpIfNone(Addr),
    /// If the top isn't `none`, jump (keeping it); else pop it.
    JumpIfSome(Addr),
    /// Turn a list, range, map or set into an iterator.
    IterStart,
    /// Push the next item from the iterator in the slot, or jump when done.
    IterNext(Slot, Addr),
    /// Remember the stack height for `break` and `continue`.
    LoopEnter,
    LoopExit,
    /// Cut the stack to the loop's height and jump.
    BreakTo(Addr),

    /// Is the top (popped) this case? Pushes a Bool.
    IsCase(u32),
    IsToken(Name),
    /// The case's field (popped case).
    CaseField(u32),

    Return,
    /// If the top is a failure, return it.
    Try,
    /// If the top isn't a failure, jump; else unwrap it to its error value.
    CatchJump(Addr),
    Await,
    Fail(u16),
    /// With its operands on the stack (see `mir::Expr::Nav`), this many.
    Nav(Nav, u8),
    BackTo(UiId),
    Draw,
    Trap(Name),
    /// Pops what a `for` in a view drew for an item, and the item: adds
    /// them to the views in the slot. The item is told apart by its `id`,
    /// or with `true` by all of it.
    Gather(Slot, bool),
    /// A statement starts here: [`Program::files`]' index, the line, and
    /// whether it's a view being drawn. Only in programs to be debugged.
    Stop(u32, u32, bool),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Code {
    pub name: String,
    pub n_params: u32,
    pub n_captures: u32,
    /// Every slot, including the compiler's own temporaries.
    pub n_slots: u32,
    pub is_async: bool,
    pub ops: Vec<Op>,
}

/// A compiled program.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Module {
    /// Declarations (types, screens, ...); bodies are in `code`.
    pub program: Program,
    pub code: Vec<Code>,
    pub names: Vec<String>,
    /// Argument-name lists for `MakeView`.
    pub lists: Vec<Vec<Name>>,
}

impl Module {
    pub fn name(&self, n: Name) -> &str {
        &self.names[n as usize]
    }
    pub fn list(&self, l: u32) -> &[Name] {
        &self.lists[l as usize]
    }
    pub fn code(&self, f: FnId) -> &Code {
        &self.code[f.index()]
    }
}

/// Whether any of `args` reads local `slot`.
fn mentions(args: &[Option<Expr>], slot: Slot) -> bool {
    let mut found = false;
    for a in args.iter().flatten() {
        a.walk(&mut |e| match e {
            Expr::Local(s) => found |= *s == slot,
            Expr::Closure(_, caps) => found |= caps.contains(&slot),
            Expr::Binding(Place::Local(s) | Place::Deref(s)) => found |= *s == slot,
            _ => {}
        });
    }
    found
}

pub fn compile(program: Program) -> Module {
    // What each part of each view reads (ADR-005).
    let program = twila_reactive::plan(program);
    let mut names = Names::default();
    let mut lists = Vec::new();
    let mut code = Vec::new();
    for f in &program.fns {
        let mut c = Compiler {
            ops: Vec::new(),
            names: &mut names,
            lists: &mut lists,
            boxed: f.locals.iter().map(|l| l.boxed).collect(),
            n_slots: f.locals.len() as u32,
            loops: Vec::new(),
        };
        // Boxed parameters and captures: parameters arrive as plain values.
        for p in 0..f.params.len() as u32 {
            if c.boxed[p as usize] {
                c.op(Op::Load(p));
                c.op(Op::NewBox(p));
            }
        }
        c.expr(&f.body);
        c.op(Op::Return);
        code.push(Code {
            name: f.name.clone(),
            n_params: f.params.len() as u32,
            n_captures: f.captures,
            n_slots: c.n_slots,
            is_async: f.is_async,
            ops: c.ops,
        });
    }
    Module {
        program,
        code,
        names: names.list,
        lists,
    }
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Names {
    list: Vec<String>,
    index: HashMap<String, Name>,
}

impl Names {
    fn get(&mut self, s: &str) -> Name {
        if let Some(n) = self.index.get(s) {
            return *n;
        }
        let n = self.list.len() as Name;
        self.list.push(s.to_string());
        self.index.insert(s.to_string(), n);
        n
    }
}

struct Loop {
    head: Addr,
    /// `BreakTo` ops to patch with the exit address.
    breaks: Vec<usize>,
}

struct Compiler<'a> {
    ops: Vec<Op>,
    names: &'a mut Names,
    lists: &'a mut Vec<Vec<Name>>,
    boxed: Vec<bool>,
    n_slots: u32,
    loops: Vec<Loop>,
}

impl Compiler<'_> {
    fn op(&mut self, op: Op) -> usize {
        self.ops.push(op);
        self.ops.len() - 1
    }

    fn here(&self) -> Addr {
        self.ops.len() as Addr
    }

    fn patch(&mut self, at: usize) {
        let to = self.here();
        match &mut self.ops[at] {
            Op::Jump(a)
            | Op::JumpIfFalse(a)
            | Op::JumpIfNone(a)
            | Op::JumpIfSome(a)
            | Op::IterNext(_, a)
            | Op::BreakTo(a)
            | Op::CatchJump(a) => *a = to,
            op => unreachable!("not a jump: {op:?}"),
        }
    }

    fn name(&mut self, s: &str) -> Name {
        self.names.get(s)
    }

    fn temp(&mut self) -> Slot {
        self.boxed.push(false);
        self.n_slots += 1;
        self.n_slots - 1
    }

    fn load(&mut self, s: Slot) {
        if self.boxed[s as usize] {
            self.op(Op::LoadBox(s));
        } else {
            self.op(Op::Load(s));
        }
    }

    /// Store into a slot that's being declared.
    fn declare(&mut self, s: Slot) {
        if self.boxed[s as usize] {
            self.op(Op::NewBox(s));
        } else {
            self.op(Op::Store(s));
        }
    }

    fn lit(&mut self, l: &Lit) {
        let op = match l {
            Lit::Unit => Op::Unit,
            Lit::Int(n) => Op::Int(*n),
            Lit::Float(f) => Op::Float(*f),
            Lit::Bool(b) => Op::Bool(*b),
            Lit::Str(s) => Op::Str(self.name(s)),
            Lit::None => Op::None,
            Lit::Color(c) => Op::Color(self.name(c)),
        };
        self.op(op);
    }

    fn args(&mut self, args: &[Option<Expr>]) -> u16 {
        for a in args {
            match a {
                Some(a) => self.expr(a),
                None => {
                    self.op(Op::Missing);
                }
            }
        }
        args.len() as u16
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Lit(l) => self.lit(l),
            Expr::Local(s) => self.load(*s),
            Expr::Deref(e) => {
                self.expr(e);
                self.op(Op::Deref);
            }
            Expr::Let(s, v) => {
                self.expr(v);
                self.declare(*s);
                self.op(Op::Unit);
            }
            Expr::FnRef(f) => {
                self.op(Op::FnRef(*f));
            }
            Expr::Bound(f, e) => {
                self.expr(e);
                self.op(Op::Bound(*f));
            }
            Expr::BuiltinFn(m, n) => {
                let (m, n) = (self.name(m), self.name(n));
                self.op(Op::BuiltinFn(m, n));
            }
            Expr::Global(n) => {
                let n = self.name(n);
                self.op(Op::Global(n));
            }
            Expr::Const(c) => {
                self.op(Op::Const(*c));
            }
            Expr::App => {
                self.op(Op::App);
            }
            Expr::Member(e, k) => {
                self.expr(e);
                self.op(Op::Member(*k));
            }
            Expr::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
            }
            Expr::Field {
                base,
                name,
                optional,
            } => {
                self.expr(base);
                let n = self.name(name);
                self.op(if *optional {
                    Op::OptField(n)
                } else {
                    Op::Field(n)
                });
            }
            Expr::Index(a, b) => {
                self.expr(a);
                self.expr(b);
                self.op(Op::Index);
            }
            Expr::Call {
                callee,
                args,
                extra,
            } => self.call(callee, args, extra),
            Expr::Case(t, k, args) => {
                for a in args {
                    self.expr(a);
                }
                self.op(Op::Case(*t, *k, args.len() as u16));
            }
            Expr::Token(n) => {
                let n = self.name(n);
                self.op(Op::Token(n));
            }
            Expr::KeyPath(n) => {
                let n = self.name(n);
                self.op(Op::KeyPath(n));
            }
            Expr::Binary(op, a, b) => self.binary(*op, a, b),
            Expr::Unary(op, a) => {
                self.expr(a);
                self.op(Op::Unary(*op));
            }
            Expr::Range { lo, hi, inclusive } => {
                self.expr(lo);
                self.expr(hi);
                self.op(Op::Range(*inclusive));
            }
            Expr::Concat(parts) => {
                for p in parts {
                    self.expr(p);
                }
                self.op(Op::Concat(parts.len() as u16));
            }
            Expr::List(items) => {
                for i in items {
                    self.expr(i);
                }
                self.op(Op::List(items.len() as u32));
            }
            Expr::Map(kv) => {
                for (k, v) in kv {
                    self.expr(k);
                    self.expr(v);
                }
                self.op(Op::Map(kv.len() as u32));
            }
            Expr::Point(x, y) => {
                self.expr(x);
                self.expr(y);
                self.op(Op::Point);
            }
            Expr::Closure(f, caps) => {
                for c in caps {
                    self.op(Op::Load(*c));
                }
                self.op(Op::Closure(*f, caps.len() as u16));
            }
            Expr::Block(items) => {
                if items.is_empty() {
                    self.op(Op::Unit);
                }
                for (i, item) in items.iter().enumerate() {
                    self.expr(item);
                    if i + 1 < items.len() {
                        self.op(Op::Pop);
                    }
                }
            }
            Expr::Views(items) => {
                for i in items {
                    self.expr(i);
                }
                self.op(Op::Fragment(items.len() as u32));
            }
            Expr::If(c, t, f) => {
                self.expr(c);
                let to_else = self.op(Op::JumpIfFalse(0));
                self.expr(t);
                let to_end = self.op(Op::Jump(0));
                self.patch(to_else);
                self.expr(f);
                self.patch(to_end);
            }
            Expr::IfLet(s, v, t, f) => {
                self.expr(v);
                let to_else = self.op(Op::JumpIfNone(0));
                self.declare(*s);
                self.expr(t);
                let to_end = self.op(Op::Jump(0));
                self.patch(to_else);
                self.expr(f);
                self.patch(to_end);
            }
            Expr::Match(s, arms) => self.match_(s, arms),
            Expr::While(c, body) => {
                self.op(Op::LoopEnter);
                let head = self.here();
                self.loops.push(Loop {
                    head,
                    breaks: Vec::new(),
                });
                self.expr(c);
                let exit = self.op(Op::JumpIfFalse(0));
                self.expr(body);
                self.op(Op::Pop);
                self.op(Op::Jump(head));
                self.patch(exit);
                self.end_loop();
            }
            Expr::For(s, iter, body) => {
                self.expr(iter);
                self.op(Op::IterStart);
                let it = self.temp();
                self.op(Op::Store(it));
                self.op(Op::LoopEnter);
                let head = self.here();
                self.loops.push(Loop {
                    head,
                    breaks: Vec::new(),
                });
                let exit = self.op(Op::IterNext(it, 0));
                self.declare(*s);
                self.expr(body);
                self.op(Op::Pop);
                self.op(Op::Jump(head));
                self.patch(exit);
                self.end_loop();
            }
            Expr::ForViews(s, iter, key, whole, body) => {
                // acc = []; for each item: acc += body; then acc.
                self.op(Op::Fragment(0));
                let acc = self.temp();
                self.op(Op::Store(acc));
                self.expr(iter);
                self.op(Op::IterStart);
                let it = self.temp();
                self.op(Op::Store(it));
                self.op(Op::LoopEnter);
                let head = self.here();
                self.loops.push(Loop {
                    head,
                    breaks: Vec::new(),
                });
                let exit = self.op(Op::IterNext(it, 0));
                self.declare(*s);
                self.expr(key);
                self.expr(body);
                self.op(Op::Gather(acc, *whole));
                self.op(Op::Jump(head));
                self.patch(exit);
                self.end_loop();
                self.op(Op::Pop); // the loop's `()`
                self.op(Op::Load(acc));
            }
            Expr::Break => {
                let at = self.op(Op::BreakTo(0));
                match self.loops.last_mut() {
                    Some(l) => l.breaks.push(at),
                    None => self.ops[at] = Op::Unit,
                }
            }
            Expr::Continue => match self.loops.last() {
                Some(l) => {
                    let head = l.head;
                    self.op(Op::BreakTo(head));
                }
                None => {
                    self.op(Op::Unit);
                }
            },
            Expr::Return(v) => {
                self.expr(v);
                self.op(Op::Return);
            }
            Expr::Try(e) => {
                self.expr(e);
                self.op(Op::Try);
            }
            Expr::Catch {
                expr,
                slot,
                handler,
            } => {
                self.expr(expr);
                let to_end = self.op(Op::CatchJump(0));
                match slot {
                    Some(s) => self.declare(*s),
                    None => {
                        self.op(Op::Pop);
                    }
                }
                self.expr(handler);
                self.patch(to_end);
            }
            Expr::Await(e) => {
                self.expr(e);
                self.op(Op::Await);
            }
            Expr::Background(c) => {
                // The host runs it on a worker; `await` waits for it.
                self.expr(c);
                let (m, n) = (self.names.get("background"), self.names.get("run"));
                self.op(Op::CallBuiltin(m, n, 1));
            }
            Expr::Fail(args) => {
                for a in args {
                    self.expr(a);
                }
                self.op(Op::Fail(args.len() as u16));
            }
            Expr::Assign(p, op, v) => {
                if *op == AssignOp::Set {
                    self.expr(v);
                } else {
                    self.read(p);
                    self.expr(v);
                    self.op(Op::Binary(match op {
                        AssignOp::Add => BinOp::Add,
                        AssignOp::Sub => BinOp::Sub,
                        AssignOp::Mul => BinOp::Mul,
                        AssignOp::Div => BinOp::Div,
                        AssignOp::Set => unreachable!(),
                    }));
                }
                self.store(p);
                self.op(Op::Unit);
            }
            Expr::Mutate(p, name, args) => {
                // A local list changed in place: take it out of its slot so
                // nothing else holds it and the change doesn't copy it (a
                // loop of `append`s stays linear). Not when the arguments
                // read the same local, or a closure shares it (boxed).
                match p {
                    Place::Local(s) if !self.boxed[*s as usize] && !mentions(args, *s) => {
                        self.op(Op::Take(*s));
                    }
                    _ => self.read(p),
                }
                let n = self.args(args);
                let name = self.name(name);
                self.op(Op::Mutate(name, n));
                self.op(Op::Swap);
                self.store(p);
            }
            Expr::Binding(p) => self.binding(p),
            Expr::Nav(kind, ops) => {
                for e in ops {
                    self.expr(e);
                }
                // The host's answer: a pending result for `GoWait`, else unit.
                self.op(Op::Nav(*kind, ops.len() as u8));
            }
            Expr::BackTo(u) => {
                self.op(Op::BackTo(*u));
                self.op(Op::Unit);
            }
            Expr::Draw(e) => {
                self.expr(e);
                self.op(Op::Draw);
            }
            Expr::Stop { file, line, view } => {
                self.op(Op::Stop(*file, *line, *view));
                self.op(Op::Unit);
            }
            Expr::Trap(m) => {
                let m = self.name(m);
                self.op(Op::Trap(m));
            }
        }
    }

    fn end_loop(&mut self) {
        let l = self.loops.pop().expect("in a loop");
        for b in l.breaks {
            self.patch(b);
        }
        self.op(Op::LoopExit);
        self.op(Op::Unit);
    }

    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr) {
        match op {
            BinOp::And | BinOp::Or => {
                self.expr(a);
                self.op(Op::Dup);
                if op == BinOp::Or {
                    self.op(Op::Unary(UnOp::Not));
                }
                let to_end = self.op(Op::JumpIfFalse(0));
                self.op(Op::Pop);
                self.expr(b);
                self.patch(to_end);
            }
            BinOp::Coalesce => {
                self.expr(a);
                let to_end = self.op(Op::JumpIfSome(0));
                self.expr(b);
                self.patch(to_end);
            }
            _ => {
                self.expr(a);
                self.expr(b);
                self.op(Op::Binary(op));
            }
        }
    }

    fn call(&mut self, callee: &Callee, args: &[Option<Expr>], extra: &[(String, Expr)]) {
        match callee {
            Callee::Fn(f) => {
                let n = self.args(args);
                self.op(Op::Call(*f, n));
            }
            Callee::Method(name) => {
                let n = self.args(args);
                let name = self.name(name);
                self.op(Op::CallMethod(name, n));
            }
            Callee::Builtin(m, name) => {
                let n = self.args(args);
                let (m, name) = (self.name(m), self.name(name));
                self.op(Op::CallBuiltin(m, name, n));
            }
            Callee::Ctor(t) => {
                let n = self.args(args);
                self.op(Op::Ctor(*t, n));
            }
            Callee::Ui(u) => {
                let n = self.args(args);
                for (_, e) in extra {
                    self.expr(e);
                }
                let names: Vec<Name> = extra.iter().map(|(n, _)| self.names.get(n)).collect();
                self.lists.push(names);
                let list = self.lists.len() as u32 - 1;
                self.op(Op::MakeUi(*u, n, list, extra.len() as u32));
            }
            Callee::View(name, params) => {
                let n = self.args(args);
                for (_, e) in extra {
                    self.expr(e);
                }
                let mut names: Vec<Name> = params.iter().map(|p| self.name(p)).collect();
                names.extend(extra.iter().map(|(n, _)| self.names.get(n)));
                self.lists.push(names);
                let list = self.lists.len() as u32 - 1;
                let name = self.name(name);
                self.op(Op::MakeView(name, list, n, extra.len() as u32));
            }
            Callee::Value(f) => {
                self.expr(f);
                let n = self.args(args);
                self.op(Op::CallValue(n));
            }
        }
    }

    fn match_(&mut self, s: &Expr, arms: &[twila_mir::Arm]) {
        self.expr(s);
        let tmp = self.temp();
        self.op(Op::Store(tmp));
        let mut to_end = Vec::new();
        for arm in arms {
            let mut to_body = Vec::new();
            for p in &arm.pats {
                match p {
                    Pat::Wild => {
                        to_body.push(self.op(Op::Jump(0)));
                    }
                    Pat::Case(k, binds) => {
                        self.op(Op::Load(tmp));
                        self.op(Op::IsCase(*k));
                        let next = self.op(Op::JumpIfFalse(0));
                        for (i, b) in binds.iter().enumerate() {
                            if let Some(slot) = b {
                                self.op(Op::Load(tmp));
                                self.op(Op::CaseField(i as u32));
                                self.declare(*slot);
                            }
                        }
                        to_body.push(self.op(Op::Jump(0)));
                        self.patch(next);
                    }
                    Pat::Token(name) => {
                        self.op(Op::Load(tmp));
                        let n = self.name(name);
                        self.op(Op::IsToken(n));
                        let next = self.op(Op::JumpIfFalse(0));
                        to_body.push(self.op(Op::Jump(0)));
                        self.patch(next);
                    }
                    Pat::Text(pieces, binds) => {
                        self.op(Op::Load(tmp));
                        let n = self.name(&pieces.join("\0"));
                        self.op(Op::MatchText(n));
                        let next = self.op(Op::JumpIfNone(0));
                        let got = self.temp();
                        self.op(Op::Store(got));
                        for (i, slot) in binds.iter().enumerate() {
                            self.op(Op::Load(got));
                            self.op(Op::Int(i as i64));
                            self.op(Op::Index);
                            self.declare(*slot);
                        }
                        to_body.push(self.op(Op::Jump(0)));
                        self.patch(next);
                    }
                    Pat::Lit(l) => {
                        self.op(Op::Load(tmp));
                        self.lit(l);
                        self.op(Op::Binary(BinOp::Eq));
                        let next = self.op(Op::JumpIfFalse(0));
                        to_body.push(self.op(Op::Jump(0)));
                        self.patch(next);
                    }
                }
            }
            let skip = self.op(Op::Jump(0));
            for j in to_body {
                self.patch(j);
            }
            self.expr(&arm.body);
            to_end.push(self.op(Op::Jump(0)));
            self.patch(skip);
        }
        let m = self.name("no `match` arm fits this value");
        self.op(Op::Trap(m));
        for j in to_end {
            self.patch(j);
        }
    }

    /// Push the value at a place.
    fn read(&mut self, p: &Place) {
        match p {
            Place::Local(s) => self.load(*s),
            Place::Deref(s) => {
                self.load(*s);
                self.op(Op::Deref);
            }
            Place::Member(e, k) => {
                self.expr(e);
                self.op(Op::Member(*k));
            }
            Place::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
                self.op(Op::Deref);
            }
            Place::Field(p, name) => {
                self.read(p);
                let n = self.name(name);
                self.op(Op::Field(n));
            }
            Place::Index(p, i) => {
                self.read(p);
                self.expr(i);
                self.op(Op::Index);
            }
            Place::Value(e) => self.expr(e),
        }
    }

    /// Store the value on top of the stack into a place (popping it).
    fn store(&mut self, p: &Place) {
        match p {
            Place::Local(s) => {
                if self.boxed[*s as usize] {
                    self.op(Op::StoreBox(*s));
                } else {
                    self.op(Op::Store(*s));
                }
            }
            Place::Deref(s) => {
                self.load(*s);
                self.op(Op::Swap);
                self.op(Op::SetBinding);
            }
            Place::Member(e, k) => {
                self.expr(e);
                self.op(Op::Swap);
                self.op(Op::SetMember(*k));
            }
            Place::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
                self.op(Op::Swap);
                self.op(Op::SetBinding);
            }
            Place::Field(inner, name) => {
                self.read(inner);
                self.op(Op::Swap);
                let n = self.name(name);
                self.op(Op::SetField(n));
                self.store(inner);
            }
            Place::Index(inner, i) => {
                self.read(inner);
                self.op(Op::Swap);
                self.expr(i);
                self.op(Op::SetIndex);
                self.store(inner);
            }
            Place::Value(_) => {
                self.op(Op::Pop);
            }
        }
    }

    /// Push a binding to a place.
    fn binding(&mut self, p: &Place) {
        match p {
            Place::Local(s) => {
                if self.boxed[*s as usize] {
                    self.op(Op::BindBox(*s));
                } else {
                    self.op(Op::Load(*s));
                    self.op(Op::BindValue);
                }
            }
            Place::Deref(s) => self.load(*s),
            Place::Member(e, k) => {
                self.expr(e);
                self.op(Op::BindMember(*k));
            }
            Place::UiParam(e, k) => {
                self.expr(e);
                self.op(Op::UiParam(*k));
            }
            Place::Field(inner, name) => {
                self.binding(inner);
                let n = self.name(name);
                self.op(Op::BindField(n));
            }
            Place::Index(inner, i) => {
                self.binding(inner);
                self.expr(i);
                self.op(Op::BindIndex);
            }
            Place::Value(e) => {
                self.expr(e);
                self.op(Op::BindValue);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn examples_compile() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_none_or(|x| x != "twl") {
                continue;
            }
            let c = twila_types::check_files(std::slice::from_ref(&path));
            let m = crate::compile(twila_mir::lower(&c));
            for code in &m.code {
                assert_eq!(code.ops.last(), Some(&crate::Op::Return), "{}", code.name);
            }
        }
    }
}

impl Module {
    /// The module as bytes, for release builds to embed (ADR-015). Function
    /// bodies are left out: the code runs from `code` (or natively).
    pub fn to_bytes(&self) -> Vec<u8> {
        let stripped = Module {
            program: self.program.without_bodies(),
            code: self.code.clone(),
            names: self.names.clone(),
            lists: self.lists.clone(),
        };
        postcard::to_stdvec(&stripped).expect("a module always serializes")
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Module> {
        postcard::from_bytes(bytes).ok()
    }
}

#[cfg(test)]
mod bytes_tests {
    #[test]
    fn modules_round_trip_as_bytes() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/checkout.twl"
        ))
        .unwrap();
        let m = super::compile(twila_mir::lower(&twila_types::check_single(&src)));
        let bytes = m.to_bytes();
        let back = super::Module::from_bytes(&bytes).unwrap();
        assert_eq!(back.code.len(), m.code.len());
        assert_eq!(back.to_bytes(), bytes);
        assert!(bytes.len() < 64 * 1024, "{} bytes", bytes.len());
    }
}
