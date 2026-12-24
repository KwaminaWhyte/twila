//! Bytecode interpreter for dev builds (docs/03 §2, ADR-003). Release
//! builds run generated Rust that shares its op semantics through
//! [`Vm::step`] and calls back into it for code that waits (ADR-015).
//!
//! Code runs on a [`Fiber`]: its own frames and value stack, so an `await`
//! can park a handler halfway and resume it when the host has the result.
//! Everything the VM can't do alone (screen state, navigation, network,
//! drawing) goes through the [`Host`], which `twila-runtime` implements.

mod builtins;
#[cfg(feature = "debug")]
pub mod debug;
mod each;
mod lists;
pub mod native;
mod places;
mod quick;

pub use builtins::{json, location, metres_between, region, seed, sha256_hex};
pub mod locale;
pub mod value;

#[cfg(test)]
mod tests;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use twila_bytecode::mir::{BinOp, ConstId, FnId, Nav, TypeKind, UiId, UnOp};
use twila_bytecode::{Module, Op, Step};

use places::Change;
pub use twila_bytecode::{self as bytecode, mir};
pub use value::{Binding, Closure, InstanceId, Object, Root, Seg, UiRef, Value, ViewNode};

/// A bug in the running program (`fail(...)`, a list index out of range,
/// overflow, ...). The runtime's crash boundary shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Crash {
    pub message: String,
    /// The functions that were running, innermost first.
    pub trace: Vec<String>,
}

impl Crash {
    pub fn new(message: impl Into<String>) -> Crash {
        Crash {
            message: message.into(),
            trace: Vec::new(),
        }
    }
}

impl std::fmt::Display for Crash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)?;
        for t in &self.trace {
            write!(f, "\n  in {t}")?;
        }
        Ok(())
    }
}

pub type Result<T> = std::result::Result<T, Crash>;

/// What the VM asks of the runtime.
pub trait Host {
    /// A `state`, `derived` or `let` of an instance.
    fn member(&mut self, vm: &Vm, inst: InstanceId, k: u32) -> Result<Value>;
    fn set_member(&mut self, vm: &Vm, inst: InstanceId, k: u32, v: Value) -> Result<()>;
    /// [`Host::member`], to be changed and given back with
    /// [`Host::give_member`] before anything else runs. A host that keeps
    /// it lets go of it, so the change doesn't copy it.
    fn lend_member(&mut self, vm: &Vm, inst: InstanceId, k: u32) -> Result<Value> {
        self.member(vm, inst, k)
    }
    /// A lent member back, and whether it's different.
    fn give_member(
        &mut self,
        vm: &Vm,
        inst: InstanceId,
        k: u32,
        v: Value,
        changed: bool,
    ) -> Result<()> {
        if changed {
            self.set_member(vm, inst, k, v)?;
        }
        Ok(())
    }
    fn ui_param(&mut self, inst: InstanceId, k: u32) -> Result<Value>;
    /// The app's instance.
    fn app(&mut self) -> Result<Value>;
    /// `go`, `replace`, `back`, with their operands: for `go` the screen
    /// and, after `as`, how to show it (a `Presentation` case); for
    /// `replace` the screen; for `back with` the value. `GoWait` answers
    /// with a pending result the screen fills when it closes; the rest
    /// with unit.
    fn nav(&mut self, nav: Nav, ops: Vec<Value>) -> Result<Value>;
    fn back_to(&mut self, ui: UiId) -> Result<()>;
    /// A built-in value only the host knows, like `input`.
    fn global(&mut self, name: &str) -> Option<Value>;
    /// A standard-library function the host provides (`http`, `storage`,
    /// `time`, `sound`, ...). `None` if it doesn't. Async ones give
    /// `Value::Pending` and finish later through [`Vm::resume`].
    fn call(&mut self, vm: &Vm, module: &str, name: &str, args: &[Value]) -> Option<Result<Value>>;
    /// What an instance holds now, for the debugger, running nothing: its
    /// kind, its parameters, and each member's value if it has one.
    #[cfg(feature = "debug")]
    fn peek(&mut self, _: InstanceId) -> Option<(UiId, Vec<Value>, Vec<Option<Value>>)> {
        None
    }
}

/// Functions a crash names, innermost first: runaway recursion says the
/// same few hundreds of times.
const MAX_TRACE: usize = 50;
/// Calls inside each other before "calls itself too deeply": as many as fit
/// in [`MAX_STACK`] as native code, at about 1.3 KB each.
const MAX_DEPTH: u32 = 450;
/// The stack those calls may use. An iPhone's main thread has 1 MB for
/// everything; past its end the app is killed, with no crash report. Debug
/// builds use several times more for each call, on a computer's bigger stack.
const MAX_STACK: usize = if cfg!(debug_assertions) {
    1_400 * 1024
} else {
    640 * 1024
};

pub struct Vm {
    pub module: Rc<Module>,
    consts: RefCell<Vec<Option<Value>>>,
    /// Release builds: functions compiled to Rust (ADR-003, ADR-015), by
    /// `FnId`. A function without one runs as bytecode.
    natives: Vec<Option<Native>>,
    /// How many calls are running inside each other, bytecode or native,
    /// for the "calls itself too deeply" crash.
    depth: Cell<u32>,
    /// Where the thread's stack was at the outermost of them.
    stack_start: Cell<usize>,
    /// The program's functions entered so far, as bytecode or native code:
    /// the work the program has done. Budgets check it stays still while the
    /// platform animates (docs/06 §2).
    entered: Cell<u64>,
    /// The language the app shows (ADR-024).
    locale: RefCell<Rc<locale::Locale>>,
    /// Emptied value stacks, kept for the next call: a call's arguments,
    /// and a native function's stack, come from here and go back when it
    /// returns, so calling a closure on each of a list's items doesn't
    /// allocate (`rows.count { it.done }`).
    stacks: RefCell<Vec<Vec<Value>>>,
    /// Per field name, the record type it was last read from and where the
    /// field is in it: `it.done` on each of a list's items finds the field
    /// once.
    fields: Vec<Cell<(mir::TypeId, u32)>>,
    /// Per name, the text a string literal of it is, made when first used:
    /// `it.status == "paid"` doesn't make a new one for each item.
    texts: Vec<OnceCell<Value>>,
}

/// Room a fresh stack starts with: a small function's slots and stack.
const STACK_ROOM: usize = 16;

/// A function compiled to Rust by `twila-codegen-rust`: its arguments and
/// then its captures, as the bytecode's first slots hold them.
pub type Native = fn(&Vm, Vec<Value>, &mut dyn Host) -> Result<Value>;

/// A paused or finished run.
pub enum Outcome {
    Done(Value),
    /// Waiting for the host to finish `Pending(id)`.
    Waiting(Fiber, u64),
}

#[derive(Clone)]
struct Frame {
    func: FnId,
    pc: usize,
    /// Where slot 0 is on the stack.
    base: usize,
    /// Stack heights at each enclosing loop's start.
    loops: Vec<usize>,
}

/// A run of code with its own frames, which can be paused at an `await`.
/// A copy carries on from the same place: an `http.get(cache:)` that
/// answers again runs the lines after its `await` a second time.
#[derive(Clone)]
pub struct Fiber {
    frames: Vec<Frame>,
    stack: Vec<Value>,
    #[cfg(feature = "debug")]
    id: u64,
    /// Each frame's function and the statement it's at: file and line.
    #[cfg(feature = "debug")]
    lines: Vec<(FnId, u32, u32)>,
}

impl Fiber {
    fn new() -> Fiber {
        Fiber {
            frames: Vec::new(),
            stack: Vec::new(),
            #[cfg(feature = "debug")]
            id: debug::fiber(),
            #[cfg(feature = "debug")]
            lines: Vec::new(),
        }
    }
}

impl Vm {
    pub fn new(module: impl Into<Rc<Module>>) -> Vm {
        let module = module.into();
        let names = module.names.len();
        let n = module.program.consts.len();
        Vm {
            module,
            consts: RefCell::new(vec![None; n]),
            natives: Vec::new(),
            depth: Cell::new(0),
            stack_start: Cell::new(0),
            entered: Cell::new(0),
            locale: RefCell::new(Rc::new(locale::Locale::default())),
            stacks: RefCell::new(Vec::new()),
            fields: vec![Cell::new((mir::TypeId(u32::MAX), 0)); names],
            texts: vec![OnceCell::new(); names],
        }
    }

    /// An empty value stack for a call's arguments: one given back before
    /// ([`Vm::give_back`]), else a new one with room to grow into.
    pub fn stack(&self) -> Vec<Value> {
        self.stacks
            .borrow_mut()
            .pop()
            .unwrap_or_else(|| Vec::with_capacity(STACK_ROOM))
    }

    /// A call's arguments: the top `n` values of `s`, on a stack from
    /// [`Vm::stack`].
    pub fn args(&self, s: &mut Vec<Value>, n: usize) -> Vec<Value> {
        let mut a = self.stack();
        a.extend(s.drain(s.len() - n..));
        a
    }

    /// A stack done with: emptied and kept for the next call.
    pub fn give_back(&self, mut s: Vec<Value>) {
        // Keep a handful of small ones: deep recursion or a huge stack
        // shouldn't pin memory.
        if s.capacity() == 0 || s.capacity() > 1024 {
            return;
        }
        s.clear();
        let mut stacks = self.stacks.borrow_mut();
        if stacks.len() < 64 {
            stacks.push(s);
        }
    }

    /// Show the app in the locale `code` ("fr-FR", "ar"): its translation,
    /// plural forms and how it writes numbers and dates.
    pub fn set_locale(&self, code: &str) {
        let l = locale::Locale::new(code, &self.module.program.translations);
        *self.locale.borrow_mut() = Rc::new(l);
    }

    pub fn locale(&self) -> Rc<locale::Locale> {
        self.locale.borrow().clone()
    }

    /// A VM that runs `natives` in place of the functions' bytecode. They
    /// must come from the same build as `module`.
    pub fn with_natives(module: impl Into<Rc<Module>>, natives: &[Option<Native>]) -> Vm {
        let mut vm = Vm::new(module);
        if natives.len() == vm.module.code.len() {
            vm.natives = natives.to_vec();
        }
        vm
    }

    /// The native code table (empty for dev builds).
    pub fn natives(&self) -> &[Option<Native>] {
        &self.natives
    }

    /// How many times a function of the program was entered: a count of
    /// the work the VM has done, for budgets ("no VM work per frame").
    pub fn work(&self) -> u64 {
        self.entered.get()
    }

    /// How many functions run as native code.
    pub fn native_count(&self) -> usize {
        self.natives.iter().flatten().count()
    }

    /// Call a user method or a built-in one on `args[0]` (generated code's
    /// `CallMethod`).
    pub fn call_method(
        &self,
        name: bytecode::Name,
        args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let (user, args) = self.method_target(name, args, host)?;
        match user {
            Some(f) => self.call_fn(f, args, host),
            None => self.method(self.module.name(name), args, host),
        }
    }

    /// The user method `name` names on the (dereferenced) receiver.
    fn method_target(
        &self,
        name: bytecode::Name,
        mut args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<(Option<FnId>, Vec<Value>)> {
        let recv = self.deref(args[0].clone(), host)?;
        let user = match &recv {
            Value::Record(t, _) | Value::Entity(t, _) | Value::Case(t, ..) => {
                self.module.program.ty(*t).method(self.module.name(name))
            }
            _ => None,
        };
        args[0] = recv;
        Ok((user, args))
    }

    /// Before `f` runs inside the calls already running: a crash when it's
    /// one too many. The same number on both backends, so what works in
    /// `twila dev` works in a release build.
    fn go_deeper(&self, f: FnId) -> Result<()> {
        // Where this thread's stack is now: a variable's address, near
        // enough. The outermost call says where it began.
        let here = std::hint::black_box(&f) as *const FnId as usize;
        if self.depth.get() == 0 {
            self.stack_start.set(here);
        }
        if self.depth.get() >= MAX_DEPTH || self.stack_start.get().abs_diff(here) > MAX_STACK {
            return Err(Crash::new(format!(
                "`{}` calls itself too deeply",
                self.module.code(f).name
            )));
        }
        self.depth.set(self.depth.get() + 1);
        Ok(())
    }

    fn native(&self, f: FnId, nf: Native, args: Vec<Value>, host: &mut dyn Host) -> Result<Value> {
        self.go_deeper(f)?;
        let r = nf(self, args, host);
        self.depth.set(self.depth.get() - 1);
        r.map_err(|c| self.through(f, c))
    }

    /// Start calling `f` (a function value or a `FnId` as `Value::Bound`...).
    pub fn start(&self, f: &Value, args: Vec<Value>, host: &mut dyn Host) -> Result<Outcome> {
        let mut fiber = Fiber::new();
        if let Some(v) = self.enter_value(&mut fiber, f, args, host)? {
            return Ok(Outcome::Done(v));
        }
        self.run(fiber, host)
    }

    /// Start calling the function `f` directly.
    // One stack frame with `call_fn`: calls inside calls have a limit.
    #[inline(always)]
    pub fn start_fn(&self, f: FnId, args: Vec<Value>, host: &mut dyn Host) -> Result<Outcome> {
        let mut fiber = Fiber::new();
        if let Some(v) = self.enter(&mut fiber, f, args, &[], host)? {
            return Ok(Outcome::Done(v));
        }
        self.run(fiber, host)
    }

    /// Continue a fiber that was waiting, with the result it waited for.
    pub fn resume(&self, mut fiber: Fiber, result: Value, host: &mut dyn Host) -> Result<Outcome> {
        fiber.stack.push(result);
        self.depth.set(self.depth.get() + fiber.frames.len() as u32);
        self.run(fiber, host)
    }

    /// Call and finish now; waiting isn't allowed (closures given to
    /// `map`, `filter`, ..., defaults, `derived`).
    pub fn call(&self, f: &Value, args: Vec<Value>, host: &mut dyn Host) -> Result<Value> {
        match self.start(f, args, host)? {
            Outcome::Done(v) => Ok(v),
            Outcome::Waiting(..) => Err(Crash::new("this code can't wait for a result here")),
        }
    }

    pub fn call_fn(&self, f: FnId, args: Vec<Value>, host: &mut dyn Host) -> Result<Value> {
        match self.start_fn(f, args, host)? {
            Outcome::Done(v) => Ok(v),
            Outcome::Waiting(..) => Err(Crash::new("this code can't wait for a result here")),
        }
    }

    pub fn constant(&self, c: ConstId, host: &mut dyn Host) -> Result<Value> {
        if let Some(v) = &self.consts.borrow()[c.index()] {
            return Ok(v.clone());
        }
        let init = self.module.program.consts[c.index()].init;
        let v = self.call_fn(init, Vec::new(), host)?;
        self.consts.borrow_mut()[c.index()] = Some(v.clone());
        Ok(v)
    }

    /// Push a frame for `f`. Arguments left out get their defaults. A
    /// native function runs at once: gives its result.
    fn enter(
        &self,
        fiber: &mut Fiber,
        f: FnId,
        mut args: Vec<Value>,
        captures: &[Value],
        host: &mut dyn Host,
    ) -> Result<Option<Value>> {
        self.entered.set(self.entered.get() + 1);
        let code = self.module.code(f);
        let params = &self.module.program.func(f).params;
        args.resize(code.n_params as usize, Value::Missing);
        for (a, p) in args.iter_mut().zip(params) {
            if matches!(a, Value::Missing)
                && let Some(d) = p.default
            {
                *a = self.call_fn(d, Vec::new(), host)?;
            }
        }
        if let Some(Some(nf)) = self.natives.get(f.index()) {
            args.extend_from_slice(captures);
            return self.native(f, *nf, args, host).map(Some);
        }
        self.go_deeper(f)?;
        let base = fiber.stack.len();
        if base == 0 && fiber.stack.capacity() == 0 {
            // A fresh fiber: the arguments' stack becomes its stack.
            fiber.stack = args;
        } else {
            fiber.stack.append(&mut args);
            self.give_back(args);
        }
        fiber.stack.extend_from_slice(captures);
        fiber
            .stack
            .resize(base + code.n_slots as usize, Value::Unit);
        fiber.frames.push(Frame {
            func: f,
            pc: 0,
            base,
            loops: Vec::new(),
        });
        Ok(None)
    }

    /// Enter a function value. Built-ins finish at once: gives their result.
    fn enter_value(
        &self,
        fiber: &mut Fiber,
        f: &Value,
        mut args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<Option<Value>> {
        match f {
            Value::Closure(c) => self.enter(fiber, c.func, args, &c.captures, host),
            Value::Bound(func, recv) => {
                args.insert(0, (**recv).clone());
                self.enter(fiber, *func, args, &[], host)
            }
            Value::KeyPath(name) => {
                let v = args.into_iter().next().unwrap_or_default();
                Ok(Some(self.field(&v, name, host)?))
            }
            Value::BuiltinFn(m, n) => Ok(Some(self.builtin(m, n, args, host)?)),
            Value::None => Ok(Some(Value::Unit)),
            v => Err(Crash::new(format!("{} can't be called", v.kind()))),
        }
    }

    fn run(&self, mut fiber: Fiber, host: &mut dyn Host) -> Result<Outcome> {
        // The fiber's frames are counted; however it ends, they no longer
        // are (one that waits counts them again when it resumes).
        let before = self.depth.get() - fiber.frames.len() as u32;
        #[cfg(feature = "debug")]
        debug::enter(&fiber);
        let ended = self.exec(&mut fiber, host);
        #[cfg(feature = "debug")]
        {
            // Where it went wrong, not each function it passes through.
            if let Err(c) = &ended
                && c.trace.is_empty()
            {
                debug::crashed(self, &fiber, &c.message, host);
            }
            debug::leave(&fiber, !matches!(ended, Ok(None)));
        }
        self.depth.set(before);
        match ended {
            Ok(Some(v)) => {
                self.give_back(fiber.stack);
                Ok(Outcome::Done(v))
            }
            Ok(None) => {
                let Some(Value::Pending(id)) = fiber.stack.last() else {
                    unreachable!("paused without a pending value")
                };
                let id = *id;
                fiber.stack.pop();
                Ok(Outcome::Waiting(fiber, id))
            }
            Err(mut c) => {
                // Natives add their names as the crash passes through them,
                // and so does each run inside another.
                let room = MAX_TRACE.saturating_sub(c.trace.len());
                let frames = fiber.frames.iter().rev().take(room);
                c.trace.extend(frames.map(|f| self.frame_name(f.func)));
                Err(c)
            }
        }
    }

    /// Run until the fiber finishes (`Some(result)`) or waits (`None`, with
    /// the pending value on top of the stack).
    fn exec(&self, fb: &mut Fiber, host: &mut dyn Host) -> Result<Option<Value>> {
        let m = &*self.module;
        loop {
            let frame = fb.frames.last_mut().expect("a running frame");
            let code = m.code(frame.func);
            let op = code.ops[frame.pc];
            frame.pc += 1;
            #[cfg(feature = "debug")]
            {
                if let Op::Stop(file, line, view) = op {
                    debug::stop(self, fb, (file, line, view), host);
                    continue;
                }
                debug::before(fb, op);
            }
            #[cfg(feature = "debug")]
            let frame = fb.frames.last_mut().expect("a running frame");
            let base = frame.base;
            let s = &mut fb.stack;
            macro_rules! pop {
                () => {
                    s.pop().expect("stack underflow")
                };
            }
            match op {
                Op::Call(f, n) => {
                    let args = self.args(s, n as usize);
                    if let Some(v) = self.enter(fb, f, args, &[], host)? {
                        fb.stack.push(v);
                    }
                }
                Op::CallValue(n) => {
                    let args = self.args(s, n as usize);
                    let f = pop!();
                    if let Some(v) = self.enter_value(fb, &f, args, host)? {
                        fb.stack.push(v);
                    }
                }
                Op::CallMethod(name, n) => {
                    let args = self.args(s, n as usize);
                    let (user, args) = self.method_target(name, args, host)?;
                    let v = match user {
                        Some(f) => self.enter(fb, f, args, &[], host)?,
                        None => Some(self.method(m.name(name), args, host)?),
                    };
                    if let Some(v) = v {
                        fb.stack.push(v);
                    }
                }
                Op::Jump(a) => frame.pc = a as usize,
                Op::JumpIfFalse(a) => {
                    if !pop!().truthy() {
                        frame.pc = a as usize;
                    }
                }
                Op::JumpIfNone(a) => {
                    if s.last().is_some_and(Value::is_none) {
                        s.pop();
                        frame.pc = a as usize;
                    }
                }
                Op::JumpIfSome(a) => {
                    if s.last().is_some_and(|v| !v.is_none()) {
                        frame.pc = a as usize;
                    } else {
                        s.pop();
                    }
                }
                Op::IterNext(slot, a) => {
                    let next = match &s[base + slot as usize] {
                        Value::Iter(it) => builtins::next(&mut it.borrow_mut()),
                        _ => None,
                    };
                    match next {
                        Some(v) => s.push(v),
                        None => frame.pc = a as usize,
                    }
                }
                Op::LoopEnter => frame.loops.push(s.len()),
                Op::LoopExit => {
                    frame.loops.pop();
                }
                Op::BreakTo(a) => {
                    if let Some(h) = frame.loops.last() {
                        s.truncate(*h);
                    }
                    frame.pc = a as usize;
                }
                Op::Return => {
                    let v = pop!();
                    let f = fb.frames.pop().expect("a frame");
                    self.depth.set(self.depth.get() - 1);
                    fb.stack.truncate(f.base);
                    if fb.frames.is_empty() {
                        return Ok(Some(v));
                    }
                    fb.stack.push(v);
                }
                Op::Try => {
                    if matches!(s.last(), Some(Value::Err(_))) {
                        let v = pop!();
                        let f = fb.frames.pop().expect("a frame");
                        self.depth.set(self.depth.get() - 1);
                        fb.stack.truncate(f.base);
                        if fb.frames.is_empty() {
                            return Ok(Some(v));
                        }
                        fb.stack.push(v);
                    }
                }
                Op::CatchJump(a) => match s.last() {
                    Some(Value::Err(e)) => {
                        let e = (**e).clone();
                        s.pop();
                        s.push(e);
                    }
                    _ => frame.pc = a as usize,
                },
                Op::Await => {
                    if matches!(s.last(), Some(Value::Pending(_))) {
                        return Ok(None);
                    }
                }
                op => self.step(op, &mut fb.stack, base, host)?,
            }
        }
    }

    /// Run one op that only works on the stack and the host (no calls,
    /// jumps or returns). Shared by the VM and generated release code, so
    /// both behave the same. Slot 0 is at `base`.
    pub fn step(&self, op: Op, s: &mut Vec<Value>, base: usize, host: &mut dyn Host) -> Result<()> {
        let m = &*self.module;
        macro_rules! pop {
            () => {
                s.pop().expect("stack underflow")
            };
        }
        match op {
            Op::Unit => s.push(Value::Unit),
            Op::Missing => s.push(Value::Missing),
            Op::None => s.push(Value::None),
            Op::Bool(b) => s.push(Value::Bool(b)),
            Op::Int(n) => s.push(Value::Int(n)),
            Op::Float(x) => s.push(Value::Float(x)),
            Op::Str(n) => s.push(self.text(n).clone()),
            Op::Color(n) => s.push(Value::Color(m.name(n).into())),
            Op::Token(n) => s.push(Value::Token(m.name(n).into())),
            Op::KeyPath(n) => s.push(Value::KeyPath(m.name(n).into())),
            Op::Load(slot) => {
                let v = s[base + slot as usize].clone();
                s.push(v);
            }
            Op::Store(slot) => {
                let v = pop!();
                s[base + slot as usize] = v;
            }
            Op::Take(slot) => {
                let v = std::mem::take(&mut s[base + slot as usize]);
                s.push(v);
            }
            Op::LoadBox(slot) => {
                let v = match &s[base + slot as usize] {
                    Value::Box(b) => b.borrow().clone(),
                    v => v.clone(),
                };
                s.push(v);
            }
            Op::StoreBox(slot) => {
                let v = pop!();
                match &s[base + slot as usize] {
                    Value::Box(b) => *b.borrow_mut() = v,
                    _ => s[base + slot as usize] = Value::Box(Rc::new(RefCell::new(v))),
                }
            }
            Op::NewBox(slot) => {
                let v = pop!();
                s[base + slot as usize] = Value::Box(Rc::new(RefCell::new(v)));
            }
            Op::Pop => {
                pop!();
            }
            Op::Dup => {
                let v = s.last().expect("stack underflow").clone();
                s.push(v);
            }
            Op::Swap => {
                let n = s.len();
                s.swap(n - 1, n - 2);
            }
            Op::Deref => {
                let v = pop!();
                let v = self.deref(v, host)?;
                s.push(v);
            }
            Op::FnRef(f) => s.push(Value::Closure(Rc::new(Closure {
                func: f,
                captures: Vec::new(),
            }))),
            Op::Bound(f) => {
                let recv = pop!();
                s.push(Value::Bound(f, Rc::new(recv)));
            }
            Op::BuiltinFn(a, b) => s.push(Value::BuiltinFn(m.name(a).into(), m.name(b).into())),
            Op::Global(n) => {
                let name = m.name(n);
                let v = host
                    .global(name)
                    .ok_or_else(|| Crash::new(format!("`{name}` isn't available here")))?;
                s.push(v);
            }
            Op::Const(c) => {
                let v = self.constant(c, host)?;
                s.push(v);
            }
            Op::App => {
                let v = host.app()?;
                s.push(v);
            }
            Op::Member(k) => {
                let inst = instance(pop!())?;
                let v = host.member(self, inst, k)?;
                s.push(v);
            }
            Op::SetMember(k) => {
                let v = pop!();
                let inst = instance(pop!())?;
                host.set_member(self, inst, k, v)?;
            }
            Op::UiParam(k) => {
                let inst = instance(pop!())?;
                let v = host.ui_param(inst, k)?;
                s.push(v);
            }
            Op::Field(n) => {
                let v = pop!();
                let at = match &v {
                    Value::Record(t, _) => self.field_at(*t, n),
                    _ => None,
                };
                let v = match (&v, at) {
                    (Value::Record(_, fields), Some(i)) => fields[i].clone(),
                    _ => self.field(&v, m.name(n), host)?,
                };
                s.push(v);
            }
            Op::OptField(n) => {
                let v = pop!();
                let v = if v.is_none() {
                    Value::None
                } else {
                    self.field(&v, m.name(n), host)?
                };
                s.push(v);
            }
            Op::SetField(n) => {
                let v = pop!();
                let c = pop!();
                let c = self.change(c, n, v, host)?;
                s.push(c);
            }
            Op::MatchText(n) => {
                let v = pop!();
                let pieces: Vec<&str> = m.name(n).split('\0').collect();
                let got = match &v {
                    Value::Str(t) => match_text(t, &pieces),
                    _ => None,
                };
                s.push(match got {
                    Some(g) => Value::List(Rc::new(
                        g.into_iter().map(|t| Value::Str(t.into())).collect(),
                    )),
                    None => Value::None,
                });
            }
            Op::Index => {
                let i = pop!();
                let c = pop!();
                s.push(index(&c, &i)?);
            }
            Op::SetIndex => {
                let i = pop!();
                let v = pop!();
                let c = pop!();
                s.push(set_index(c, &i, v)?);
            }
            Op::SetBinding => {
                let v = pop!();
                let b = pop!();
                self.set_binding(&b, v, host)?;
            }
            Op::BindMember(k) => {
                let inst = instance(pop!())?;
                s.push(Value::Binding(Rc::new(Binding {
                    root: Root::Member(inst, k),
                    path: Vec::new(),
                })));
            }
            Op::BindBox(slot) => {
                let b = match &s[base + slot as usize] {
                    Value::Box(b) => b.clone(),
                    _ => return Err(Crash::new("binding to a local that isn't shared")),
                };
                s.push(Value::Binding(Rc::new(Binding {
                    root: Root::Box(b),
                    path: Vec::new(),
                })));
            }
            Op::BindField(n) => {
                let b = pop!();
                s.push(extend(b, Seg::Field(m.name(n).into())));
            }
            Op::BindIndex => {
                let i = pop!();
                let b = pop!();
                s.push(extend(b, Seg::Index(i)));
            }
            Op::BindValue => {
                let v = pop!();
                s.push(Value::Binding(Rc::new(Binding {
                    root: Root::Value(v),
                    path: Vec::new(),
                })));
            }
            Op::CallBuiltin(md, name, n) => {
                let args = s.split_off(s.len() - n as usize);
                let v = self.builtin(m.name(md), m.name(name), args, host)?;
                s.push(v);
            }
            Op::Ctor(t, n) => {
                let args = s.split_off(s.len() - n as usize);
                let v = self.construct(t, args, host)?;
                s.push(v);
            }
            Op::MakeUi(u, n, list, extra) => {
                let extras = s.split_off(s.len() - extra as usize);
                let props = m
                    .list(list)
                    .iter()
                    .zip(extras)
                    .filter(|(_, v)| !matches!(v, Value::Missing))
                    .map(|(k, v)| (Rc::from(m.name(*k)), v))
                    .collect();
                let mut args = s.split_off(s.len() - n as usize);
                for (a, p) in args.iter_mut().zip(&m.program.ui(u).params) {
                    if matches!(a, Value::Missing)
                        && let Some(d) = p.default
                    {
                        *a = self.call_fn(d, Vec::new(), host)?;
                    }
                }
                s.push(Value::Ui(Rc::new(UiRef { ui: u, args, props })));
            }
            Op::MakeView(name, list, n, extra) => {
                let vals = s.split_off(s.len() - (n as usize + extra as usize));
                let names = m.list(list);
                let props = names
                    .iter()
                    .zip(vals)
                    .filter(|(_, v)| !matches!(v, Value::Missing))
                    .map(|(k, v)| (Rc::from(m.name(*k)), v))
                    .collect();
                s.push(Value::View(Rc::new(ViewNode {
                    kind: m.name(name).into(),
                    props,
                })));
            }
            Op::Mutate(name, 1)
                if matches!(s[..], [.., Value::List(_), _]) && m.name(name) == "append" =>
            {
                let v = pop!();
                if let Some(Value::List(l)) = s.last_mut() {
                    Rc::make_mut(l).push(v);
                }
                s.push(Value::Unit);
            }
            Op::Mutate(name, n) => {
                let args = s.split_off(s.len() - n as usize);
                let c = pop!();
                let (c, r) = self.mutate(m.name(name), c, args, host)?;
                s.push(c);
                s.push(r);
            }
            Op::SetAt(path, n) => {
                let at = s.len() - n as usize;
                let root = pop!();
                let mut args = s.split_off(at);
                let v = args.remove(0);
                let path = &m.paths[path as usize];
                let (root, _) = self.change_at(root, path, &args, Change::Set(v), host)?;
                s.push(root);
            }
            Op::MutateAt(path, name, n) => {
                let at = s.len() - n as usize;
                let root = pop!();
                let mut indexes = s.split_off(at);
                let path = &m.paths[path as usize];
                let n = path.steps.iter().filter(|x| **x == Step::Index).count();
                let args = indexes.split_off(n);
                let change = Change::Do(m.name(name), args);
                let (root, r) = self.change_at(root, path, &indexes, change, host)?;
                s.push(root);
                s.push(r);
            }
            Op::Case(t, k, n) => {
                let args = s.split_off(s.len() - n as usize);
                s.push(Value::Case(t, k, Rc::new(args)));
            }
            Op::Binary(op) => {
                let b = pop!();
                let a = pop!();
                s.push(binary(op, a, b)?);
            }
            Op::Unary(op) => {
                let a = pop!();
                s.push(match (op, a) {
                    (UnOp::Not, Value::Bool(b)) => Value::Bool(!b),
                    (UnOp::Neg, Value::Int(n)) => Value::Int(
                        n.checked_neg()
                            .ok_or_else(|| Crash::new("this number is too big"))?,
                    ),
                    (UnOp::Neg, Value::Float(x)) => Value::Float(-x),
                    (UnOp::Neg, Value::Money(x, c)) => Value::Money(-x, c),
                    (_, v) => return Err(Crash::new(format!("can't negate {}", v.kind()))),
                });
            }
            Op::Range(inc) => {
                let hi = pop!();
                let lo = pop!();
                s.push(Value::Range(Rc::new((lo, hi)), inc));
            }
            Op::Concat(n) => {
                let parts = s.split_off(s.len() - n as usize);
                let mut out = String::new();
                for p in parts {
                    let p = self.deref(p, host)?;
                    self.write(&p, &mut out);
                }
                s.push(Value::Str(out.into()));
            }
            Op::List(n) => {
                let items = s.split_off(s.len() - n as usize);
                s.push(Value::List(Rc::new(items)));
            }
            Op::Map(n) => {
                let flat = s.split_off(s.len() - 2 * n as usize);
                let mut kv: Vec<(Value, Value)> = Vec::new();
                let mut it = flat.into_iter();
                while let (Some(k), Some(v)) = (it.next(), it.next()) {
                    match kv.iter_mut().find(|e| e.0 == k) {
                        Some(e) => e.1 = v,
                        None => kv.push((k, v)),
                    }
                }
                s.push(Value::Map(Rc::new(kv)));
            }
            Op::Point => {
                let y = pop!();
                let x = pop!();
                s.push(Value::Point(
                    x.as_f64().unwrap_or(0.0),
                    y.as_f64().unwrap_or(0.0),
                ));
            }
            // Kept as written: an `if` that shows nothing still holds its
            // place, and a nested block stays one item, so the views after
            // them keep their positions (and components their state).
            Op::Fragment(n) => {
                let items = s.split_off(s.len() - n as usize);
                s.push(Value::Fragment(Rc::new(items)));
            }
            Op::Gather(slot, whole) => {
                let drawn = pop!();
                let item = pop!();
                let item = self.deref(item, host)?;
                let key = if whole {
                    Some(item.to_string())
                } else {
                    self.row_key(&item)
                };
                let drawn = match key {
                    Some(k) => Value::Keyed(k.into(), Rc::new(drawn)),
                    None => drawn,
                };
                if let Value::Fragment(all) = &mut s[base + slot as usize] {
                    Rc::make_mut(all).push(drawn);
                }
            }
            Op::Closure(f, n) => {
                let captures = s.split_off(s.len() - n as usize);
                s.push(Value::Closure(Rc::new(Closure { func: f, captures })));
            }
            Op::IterStart => {
                let v = pop!();
                let v = self.deref(v, host)?;
                let it = builtins::iter(v)?;
                s.push(it);
            }
            Op::IsCase(k) => {
                let v = pop!();
                s.push(Value::Bool(matches!(v, Value::Case(_, c, _) if c == k)));
            }
            Op::IsToken(n) => {
                let v = pop!();
                s.push(Value::Bool(v.as_str() == Some(m.name(n))));
            }
            Op::CaseField(i) => {
                let v = pop!();
                let f = match v {
                    Value::Case(_, _, fields) => fields.get(i as usize).cloned(),
                    _ => None,
                };
                s.push(f.unwrap_or_default());
            }
            Op::Fail(n) => {
                let parts = s.split_off(s.len() - n as usize);
                let msg: Vec<String> = parts.iter().map(|p| self.show(p)).collect();
                return Err(Crash::new(format!("fail: {}", msg.join(" "))));
            }
            Op::Nav(kind, n) => {
                let ops = s.split_off(s.len() - n as usize);
                let v = host.nav(kind, ops)?;
                s.push(v);
            }
            Op::BackTo(u) => host.back_to(u)?,
            Op::Draw => {
                // `draw x` in a game's view: a node the runtime turns into
                // what the canvas draws, in order with the other views.
                let v = pop!();
                let v = self.deref(v, host)?;
                s.push(Value::View(Rc::new(ViewNode {
                    kind: "Draw".into(),
                    props: vec![("value".into(), v)],
                })));
            }
            Op::Trap(n) => return Err(Crash::new(m.name(n))),
            Op::Stop(..) => {}
            op => unreachable!("{op:?} isn't a stack op"),
        }
        Ok(())
    }

    /// `v` as `"{v}"` shows it: `Item(title: "Bread", done: false)`, an enum
    /// case by its name, anything else as [`Value`]'s own `Display`.
    pub fn show(&self, v: &Value) -> String {
        let mut out = String::new();
        self.write(v, &mut out);
        out
    }

    fn write(&self, v: &Value, out: &mut String) {
        use std::fmt::Write;
        let p = &self.module.program;
        match v {
            Value::Record(t, vals) => {
                let td = p.ty(*t);
                out.push_str(&td.name);
                self.write_fields(td.fields.iter().map(|f| f.name.as_str()), vals, out);
            }
            // By name only: entities can hold each other in a circle.
            Value::Entity(t, _) => out.push_str(&p.ty(*t).name),
            Value::Case(t, k, vals) => {
                let case = &p.ty(*t).cases[*k as usize];
                out.push_str(&case.name);
                if !case.fields.is_empty() {
                    self.write_fields(case.fields.iter().map(String::as_str), vals, out);
                }
            }
            Value::List(items) | Value::Set(items) => {
                out.push('[');
                for (i, x) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.write(x, out);
                }
                out.push(']');
            }
            Value::Map(kv) if !kv.is_empty() => {
                out.push('[');
                for (i, (k, x)) in kv.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.write(k, out);
                    out.push_str(": ");
                    self.write(x, out);
                }
                out.push(']');
            }
            v => {
                let _ = write!(out, "{v}");
            }
        }
    }

    /// `(name: "Ama", age: 3)`. Text is quoted here, so a comma in it
    /// can't be taken for the next field's.
    fn write_fields<'a>(
        &self,
        names: impl Iterator<Item = &'a str>,
        vals: &[Value],
        out: &mut String,
    ) {
        out.push('(');
        for (i, (name, v)) in names.zip(vals).enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(name);
            out.push_str(": ");
            match v {
                Value::Str(s) => out.push_str(&json::quote(s)),
                v => self.write(v, out),
            }
        }
        out.push(')');
    }

    /// Read through bindings and boxes.
    /// What tells an item of a list from the others: its `id`.
    pub fn row_key(&self, item: &Value) -> Option<String> {
        match item {
            Value::Record(t, fields) | Value::Case(t, _, fields) => {
                let i = self.module.program.ty(*t).field("id")?;
                Some(fields.get(i)?.to_string())
            }
            Value::Entity(t, fields) => {
                let i = self.module.program.ty(*t).field("id")?;
                Some(fields.borrow().get(i)?.to_string())
            }
            _ => None,
        }
    }

    pub fn deref(&self, v: Value, host: &mut dyn Host) -> Result<Value> {
        match v {
            Value::Binding(b) => self.get_binding(&b, host),
            Value::Box(b) => Ok(b.borrow().clone()),
            v => Ok(v),
        }
    }

    pub fn get_binding(&self, b: &Binding, host: &mut dyn Host) -> Result<Value> {
        let mut v = match &b.root {
            Root::Member(i, k) => host.member(self, *i, *k)?,
            Root::Box(bx) => bx.borrow().clone(),
            Root::Value(v) => v.clone(),
        };
        for seg in &b.path {
            v = match seg {
                Seg::Field(n) => self.field(&v, n, host)?,
                Seg::Index(i) => index(&v, i)?,
            };
        }
        Ok(v)
    }

    /// Write through a binding to the place it names.
    pub fn set_binding(&self, b: &Value, v: Value, host: &mut dyn Host) -> Result<()> {
        let Value::Binding(b) = b else {
            return Err(Crash::new(format!("{} isn't a binding", b.kind())));
        };
        if !b.path.is_empty() {
            return self.change_bound(b, v, host);
        }
        match &b.root {
            Root::Member(i, k) => host.set_member(self, *i, *k, v),
            Root::Box(bx) => {
                *bx.borrow_mut() = v;
                Ok(())
            }
            Root::Value(_) => Err(Crash::new("this binding can't be changed")),
        }
    }

    /// The text of a string literal.
    pub fn text(&self, n: bytecode::Name) -> &Value {
        self.texts[n as usize].get_or_init(|| Value::str(self.module.name(n)))
    }

    /// Where the field `n` is in the type `t`, if it has one.
    fn field_at(&self, t: mir::TypeId, n: bytecode::Name) -> Option<usize> {
        let last = &self.fields[n as usize];
        let (u, i) = last.get();
        if u == t {
            return Some(i as usize);
        }
        let i = self.module.program.ty(t).field(self.module.name(n))?;
        last.set((t, i as u32));
        Some(i)
    }

    /// `v.name`
    pub fn field(&self, v: &Value, name: &str, host: &mut dyn Host) -> Result<Value> {
        let p = &self.module.program;
        let found = match v {
            Value::Binding(_) | Value::Box(_) => {
                let v = self.deref(v.clone(), host)?;
                return self.field(&v, name, host);
            }
            Value::Record(t, fields) => p.ty(*t).field(name).map(|i| fields[i].clone()),
            Value::Entity(t, fields) => p.ty(*t).field(name).map(|i| fields.borrow()[i].clone()),
            Value::Case(t, k, fields) => p.ty(*t).cases[*k as usize]
                .fields
                .iter()
                .position(|f| f == name)
                .map(|i| fields[i].clone()),
            Value::Object(o) => o.borrow().get(name).cloned(),
            // `count`, `isEmpty`, `keys`, `values`; else a key, as in
            // decoded JSON.
            Value::Map(kv) => builtins::field(v, name).or_else(|| {
                Some(
                    kv.iter()
                        .find(|(k, _)| k.as_str() == Some(name))
                        .map(|(_, v)| v.clone())
                        .unwrap_or(Value::None),
                )
            }),
            v => builtins::field(v, name),
        };
        found.ok_or_else(|| Crash::new(format!("{} has no `{name}`", v.kind())))
    }

    /// `c.name = v`: the changed value (the same one, for shared values).
    /// A record of a `stored entity` that changes tells the host, which
    /// saves it at the end of the event (ADR-027).
    pub fn set_field(&self, c: Value, name: &str, v: Value, host: &mut dyn Host) -> Result<Value> {
        let c = self.set_field_only(c, name, v)?;
        self.tell_changed(&c, host)?;
        Ok(c)
    }

    /// `c` changed: the host saves it if it's a record of a `stored entity`.
    fn tell_changed(&self, c: &Value, host: &mut dyn Host) -> Result<()> {
        if let Value::Entity(t, _) = c
            && self.module.program.ty(*t).stored
            && let Some(r) = host.call(self, "table", "changed", std::slice::from_ref(c))
        {
            r?;
        }
        Ok(())
    }

    fn set_field_only(&self, c: Value, name: &str, v: Value) -> Result<Value> {
        let p = &self.module.program;
        match c {
            Value::Record(t, mut fields) => {
                let i = p
                    .ty(t)
                    .field(name)
                    .ok_or_else(|| Crash::new(format!("no field `{name}`")))?;
                Rc::make_mut(&mut fields)[i] = v;
                Ok(Value::Record(t, fields))
            }
            Value::Entity(t, fields) => {
                let i = p
                    .ty(t)
                    .field(name)
                    .ok_or_else(|| Crash::new(format!("no field `{name}`")))?;
                fields.borrow_mut()[i] = v;
                Ok(Value::Entity(t, fields))
            }
            Value::Object(o) => {
                if !o.borrow_mut().set(name, v) {
                    return Err(Crash::new(format!("`{name}` can't be changed")));
                }
                Ok(Value::Object(o))
            }
            Value::Point(x, y) => match name {
                "x" => Ok(Value::Point(v.as_f64().unwrap_or(x), y)),
                "y" => Ok(Value::Point(x, v.as_f64().unwrap_or(y))),
                _ => Err(Crash::new(format!("a Point has no `{name}`"))),
            },
            c => Err(Crash::new(format!(
                "{} has no `{name}` to change",
                c.kind()
            ))),
        }
    }

    /// A trace line: `Checkout.pay (checkout.twl:29)`.
    fn frame_name(&self, f: FnId) -> String {
        let name = &self.module.code(f).name;
        match self
            .module
            .program
            .fns
            .get(f.index())
            .map(|x| x.at.as_str())
        {
            Some(at) if !at.is_empty() => format!("{name} ({at})"),
            _ => name.clone(),
        }
    }

    fn construct(
        &self,
        t: mir::TypeId,
        mut args: Vec<Value>,
        host: &mut dyn Host,
    ) -> Result<Value> {
        let td = self.module.program.ty(t);
        args.resize(td.fields.len(), Value::Missing);
        for (a, f) in args.iter_mut().zip(&td.fields) {
            if matches!(a, Value::Missing) {
                *a = match f.default {
                    Some(d) => self.call_fn(d, Vec::new(), host)?,
                    None => Value::None,
                };
            }
        }
        Ok(match td.kind {
            TypeKind::Entity => Value::Entity(t, Rc::new(RefCell::new(args))),
            _ => Value::Record(t, Rc::new(args)),
        })
    }
}

fn instance(v: Value) -> Result<InstanceId> {
    match v {
        Value::Instance(i) => Ok(i),
        v => Err(Crash::new(format!("expected a screen, found {}", v.kind()))),
    }
}

fn extend(b: Value, seg: Seg) -> Value {
    match b {
        Value::Binding(b) => {
            let mut b = (*b).clone();
            b.path.push(seg);
            Value::Binding(Rc::new(b))
        }
        v => Value::Binding(Rc::new(Binding {
            root: Root::Value(v),
            path: vec![seg],
        })),
    }
}

pub fn index(c: &Value, i: &Value) -> Result<Value> {
    match c {
        Value::List(items) => {
            let n = i
                .as_int()
                .ok_or_else(|| Crash::new("a list index must be an Int"))?;
            usize::try_from(n)
                .ok()
                .and_then(|n| items.get(n))
                .cloned()
                .ok_or_else(|| {
                    Crash::new(format!(
                        "index {n} is outside the list (it has {} items)",
                        items.len()
                    ))
                })
        }
        Value::Map(kv) => Ok(kv
            .iter()
            .find(|(k, _)| k == i)
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::None)),
        c => Err(Crash::new(format!("{} can't be indexed", c.kind()))),
    }
}

pub fn set_index(c: Value, i: &Value, v: Value) -> Result<Value> {
    match c {
        Value::List(mut items) => {
            let n = i.as_int().unwrap_or(-1);
            let len = items.len();
            let slot = usize::try_from(n)
                .ok()
                .and_then(|n| Rc::make_mut(&mut items).get_mut(n))
                .ok_or_else(|| {
                    Crash::new(format!(
                        "index {n} is outside the list (it has {len} items)"
                    ))
                })?;
            *slot = v;
            Ok(Value::List(items))
        }
        Value::Map(mut kv) => {
            let m = Rc::make_mut(&mut kv);
            match m.iter_mut().find(|(k, _)| k == i) {
                Some(e) => e.1 = v,
                None => m.push((i.clone(), v)),
            }
            Ok(Value::Map(kv))
        }
        c => Err(Crash::new(format!("{} can't be indexed", c.kind()))),
    }
}

fn overflow() -> Crash {
    Crash::new("this number is too big (Int overflow)")
}

/// Units of money (pesewas) after a multiplication or a division.
fn money_units(minor: f64) -> Result<i64> {
    let minor = minor.round();
    // 2^63: past it (or not a number) there is no such amount.
    if minor.abs() < 9_223_372_036_854_775_808.0 {
        Ok(minor as i64)
    } else {
        Err(overflow())
    }
}

pub fn binary(op: BinOp, a: Value, b: Value) -> Result<Value> {
    use Value::*;
    Ok(match (op, a, b) {
        (BinOp::Eq, a, b) => Bool(a == b),
        (BinOp::Ne, a, b) => Bool(a != b),
        (BinOp::Add, Int(x), Int(y)) => Int(x.checked_add(y).ok_or_else(overflow)?),
        (BinOp::Sub, Int(x), Int(y)) => Int(x.checked_sub(y).ok_or_else(overflow)?),
        (BinOp::Mul, Int(x), Int(y)) => Int(x.checked_mul(y).ok_or_else(overflow)?),
        (BinOp::Div, Int(x), Int(y)) => {
            if y == 0 {
                return std::result::Result::Err(Crash::new("division by zero"));
            }
            Int(x.checked_div(y).ok_or_else(overflow)?)
        }
        (BinOp::Rem, Int(x), Int(y)) => {
            if y == 0 {
                return std::result::Result::Err(Crash::new("division by zero"));
            }
            Int(x.checked_rem(y).ok_or_else(overflow)?)
        }
        (BinOp::Add, Str(x), Str(y)) => Str(format!("{x}{y}").into()),
        // `older + newer`: one list, then the other.
        (BinOp::Add, List(x), List(y)) => {
            let mut all = Rc::unwrap_or_clone(x);
            all.extend(y.iter().cloned());
            List(Rc::new(all))
        }
        // An empty list's `sum` is money with no currency yet: it takes
        // the other side's.
        (op, Money(x, c), Money(y, d)) if c.is_empty() != d.is_empty() => {
            let cur = if c.is_empty() { d } else { c };
            return binary(op, Money(x, cur.clone()), Money(y, cur));
        }
        (BinOp::Add, Money(x, c), Money(y, d)) if c == d => {
            Money(x.checked_add(y).ok_or_else(overflow)?, c)
        }
        (BinOp::Sub, Money(x, c), Money(y, d)) if c == d => {
            Money(x.checked_sub(y).ok_or_else(overflow)?, c)
        }
        (
            BinOp::Add | BinOp::Sub | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
            Money(_, c),
            Money(_, d),
        ) if c != d => {
            return std::result::Result::Err(Crash::new(format!(
                "can't mix {c} and {d}: convert one first"
            )));
        }
        // Rounds to the smallest unit: GHS 10.00 * 0.125 is GHS 1.25.
        (BinOp::Mul, Money(x, c), n) | (BinOp::Mul, n, Money(x, c)) if n.as_f64().is_some() => {
            Money(money_units(x as f64 * n.as_f64().unwrap_or(0.0))?, c)
        }
        (BinOp::Add, Point(a, b), Point(c, d)) => Point(a + c, b + d),
        (BinOp::Sub, Point(a, b), Point(c, d)) => Point(a - c, b - d),
        (BinOp::Mul, Point(a, b), n) if n.as_f64().is_some() => {
            let n = n.as_f64().unwrap_or(0.0);
            Point(a * n, b * n)
        }
        (BinOp::Add, Date(t), Duration(d)) | (BinOp::Add, Duration(d), Date(t)) => Date(t + d),
        (BinOp::Sub, Date(t), Duration(d)) => Date(t - d),
        (BinOp::Sub, Date(t), Date(u)) => Duration(t - u),
        (BinOp::Add, Duration(a), Duration(b)) => Duration(a + b),
        (BinOp::Sub, Duration(a), Duration(b)) => Duration(a - b),
        (BinOp::Mul, Duration(d), n) | (BinOp::Mul, n, Duration(d)) if n.as_f64().is_some() => {
            Duration(d * n.as_f64().unwrap_or(0.0))
        }
        (BinOp::Div, Duration(d), n) if n.as_f64().is_some_and(|n| n != 0.0) => {
            Duration(d / n.as_f64().unwrap_or(1.0))
        }
        (BinOp::Div, Money(x, c), n) if n.as_f64().is_some_and(|n| n != 0.0) => {
            Money(money_units(x as f64 / n.as_f64().unwrap_or(1.0))?, c)
        }
        (BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, a, b) => {
            let ord = compare(&a, &b).ok_or_else(|| {
                Crash::new(format!("can't compare {} with {}", a.kind(), b.kind()))
            })?;
            Bool(match op {
                BinOp::Lt => ord.is_lt(),
                BinOp::Le => ord.is_le(),
                BinOp::Gt => ord.is_gt(),
                _ => ord.is_ge(),
            })
        }
        (op, a, b) if a.as_f64().is_some() && b.as_f64().is_some() => {
            let (x, y) = (a.as_f64().unwrap_or(0.0), b.as_f64().unwrap_or(0.0));
            Float(match op {
                BinOp::Add => x + y,
                BinOp::Sub => x - y,
                BinOp::Mul => x * y,
                BinOp::Div => x / y,
                BinOp::Rem => x % y,
                _ => return std::result::Result::Err(Crash::new("unexpected operator")),
            })
        }
        (op, a, b) => {
            return std::result::Result::Err(Crash::new(format!(
                "can't use `{op:?}` on {} and {}",
                a.kind(),
                b.kind()
            )));
        }
    })
}

/// Order for `<`, `sorted`, `min` and `max`.
pub fn compare(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    use Value::*;
    match (a, b) {
        (Int(x), Int(y)) => Some(x.cmp(y)),
        (Str(x), Str(y)) | (Id(x), Id(y)) => Some(x.cmp(y)),
        (Date(x), Date(y)) | (Duration(x), Duration(y)) => x.partial_cmp(y),
        (Money(x, c), Money(y, d)) if c == d || c.is_empty() || d.is_empty() => x.partial_cmp(y),
        (Bool(x), Bool(y)) => Some(x.cmp(y)),
        (x, y) => x.as_f64()?.partial_cmp(&y.as_f64()?),
    }
}

/// [`compare`] for `sorted`, which needs every two values to have an order:
/// "not a number" goes last, and money goes by currency, then amount.
fn total_order(a: &Value, b: &Value) -> std::cmp::Ordering {
    if let Some(o) = compare(a, b) {
        return o;
    }
    if let (Value::Money(_, c), Value::Money(_, d)) = (a, b) {
        return c.cmp(d);
    }
    let nan = |v: &Value| match v {
        Value::Date(x) | Value::Duration(x) => x.is_nan(),
        v => v.as_f64().is_none_or(f64::is_nan),
    };
    nan(a).cmp(&nan(b))
}

/// The next item from the iterator in `slot`, for generated code's loops.
pub fn iter_next(slot: &Value) -> Option<Value> {
    match slot {
        Value::Iter(it) => builtins::next(&mut it.borrow_mut()),
        _ => None,
    }
}

/// What each `{name}` of a text pattern takes from `t`, or `None` when it
/// doesn't fit. `pieces` is the text around the names, one more than them.
/// Each name takes at least one character and as few as fit, so
/// `"card/{id}"` takes `9967` from `card/9967`, and the last name takes
/// the rest.
fn match_text(t: &str, pieces: &[&str]) -> Option<Vec<String>> {
    let rest = t.strip_prefix(pieces[0])?;
    let mut out = Vec::new();
    if take(rest, &pieces[1..], &mut out) {
        Some(out)
    } else {
        None
    }
}

fn take(t: &str, pieces: &[&str], out: &mut Vec<String>) -> bool {
    let Some((next, more)) = pieces.split_first() else {
        return t.is_empty();
    };
    if more.is_empty() {
        // The last name: up to the closing text, at least one character.
        return match t.strip_suffix(next) {
            Some(v) if !v.is_empty() => {
                out.push(v.to_string());
                true
            }
            _ => false,
        };
    }
    // `next` isn't empty here: the compiler wants text between names.
    let mut from = t.chars().next().map_or(1, char::len_utf8);
    while let Some(i) = t.get(from..).and_then(|r| r.find(next)) {
        let at = from + i;
        out.push(t[..at].to_string());
        if take(&t[at + next.len()..], more, out) {
            return true;
        }
        out.pop();
        from = at + 1;
        while !t.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}
