//! Pausing a program at its lines (ADR-066): `twila dap` attaches a
//! [`Debugger`] to the thread the app runs on, and the VM asks it at each
//! [`Op::Stop`](twila_bytecode::Op::Stop). Only in the `twila` command (the
//! `debug` feature); apps on phones carry none of it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use twila_bytecode::mir::{FnId, UiId};
use twila_bytecode::{Module, Op};

use crate::{Fiber, Host, InstanceId, Value, Vm};

/// Why the program is paused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why<'a> {
    /// At the breakpoint with this number.
    Breakpoint(usize),
    Step,
    /// The person asked it to.
    Pause,
    Crash(&'a str),
}

/// What to do next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    On,
    Over,
    In,
    Out,
    /// Carry on with the step that was under way: a line that only logs.
    Keep,
}

pub trait Debugger {
    /// Changes when [`Debugger::breaks`] would answer differently.
    fn version(&self) -> u64;
    /// The breakpoints in a program with these files: the file's place in
    /// the list, the line, and the breakpoint's number.
    fn breaks(&mut self, files: &[String]) -> Vec<(u32, u32, usize)>;
    /// Did the person ask to pause?
    fn pausing(&self) -> bool;
    fn paused(&mut self, why: Why, at: &mut Paused) -> Go;
}

/// A function that's running: where it is, and its values.
#[derive(Clone, Debug)]
pub struct Frame {
    pub func: FnId,
    /// Into the program's files; the line is 0 before its first statement.
    pub file: u32,
    pub line: u32,
    base: usize,
}

/// Names and what they hold, if anything has worked it out yet.
pub type Members = Vec<(String, Option<Value>)>;

/// Code that runs inside a built-in, such as a `filter`'s block, is a run of
/// its own inside the one that called it.
#[derive(Clone, Debug, Default)]
struct Run {
    fiber: u64,
    frames: Vec<Frame>,
    stack: Vec<Value>,
}

/// The program, held still.
pub struct Paused<'a> {
    pub vm: &'a Vm,
    pub host: &'a mut dyn Host,
    runs: &'a [Run],
}

impl Paused<'_> {
    /// The functions running, innermost first.
    pub fn frames(&self) -> Vec<&Frame> {
        let runs = self.runs.iter().rev();
        runs.flat_map(|r| r.frames.iter().rev()).collect()
    }

    /// The names and values frame `i` (of [`Paused::frames`]) can see, in
    /// the order written. One that has no value yet is left out.
    pub fn locals(&self, i: usize) -> Vec<(String, Value)> {
        let mut out: Vec<(String, Value)> = Vec::new();
        for (name, v) in self.slots(i) {
            // An inner `x` hides the one outside it.
            out.retain(|(n, _)| *n != name);
            out.push((name, v));
        }
        out
    }

    /// The screen, component or app frame `i` belongs to.
    pub fn instance(&self, i: usize) -> Option<InstanceId> {
        let (run, frame) = self.find(i)?;
        let end = run
            .frames
            .get(frame + 1)
            .map_or(run.stack.len(), |f| f.base);
        let vals = run.stack.get(run.frames[frame].base..end)?;
        vals.iter().find_map(|v| match v {
            Value::Instance(id) => Some(*id),
            _ => None,
        })
    }

    /// An instance's kind, and its parameters and `state`, `derived` and
    /// `let` by name. `None` for one nothing has read yet: looking runs no
    /// code.
    pub fn members(&mut self, id: InstanceId) -> Option<(UiId, Members)> {
        let (ui, params, slots) = self.host.peek(id)?;
        let def = self.vm.module.program.ui(ui);
        let params = def.params.iter().zip(params);
        let mut out: Vec<_> = params.map(|(p, v)| (p.name.clone(), Some(v))).collect();
        for (m, v) in def.members.iter().zip(slots) {
            use twila_bytecode::mir::UiMember::{Derived, Let, State};
            if let State { name, .. } | Derived { name, .. } | Let { name, .. } = m {
                out.push((name.clone(), v));
            }
        }
        Some((ui, out))
    }

    fn find(&self, mut i: usize) -> Option<(&Run, usize)> {
        for r in self.runs.iter().rev() {
            if i < r.frames.len() {
                return Some((r, r.frames.len() - 1 - i));
            }
            i -= r.frames.len();
        }
        None
    }

    fn slots(&self, i: usize) -> Vec<(String, Value)> {
        let Some((run, at)) = self.find(i) else {
            return Vec::new();
        };
        let f = &run.frames[at];
        let locals = &self.vm.module.program.func(f.func).locals;
        let vals = run.stack.get(f.base..).unwrap_or_default();
        let named = locals.iter().zip(vals).filter_map(|(l, v)| {
            let v = match v {
                Value::Box(b) => b.borrow().clone(),
                v => v.clone(),
            };
            // Not the slots the compiler made for itself (`expect left`).
            let written = l.name.chars().all(|c| c.is_alphanumeric() || c == '_');
            let hidden = l.name.is_empty()
                || !written
                || matches!(
                    v,
                    Value::Unit | Value::Missing | Value::Instance(_) | Value::Iter(_)
                );
            (!hidden).then(|| (l.name.clone(), v))
        });
        named.collect()
    }
}

/// A step under way: where it started.
struct Plan {
    go: Go,
    /// Each run then, outermost first, with how many functions deep it was.
    /// Only the last is stepped through: while it waits at an `await`, what
    /// else runs isn't part of the step.
    chain: Vec<(u64, usize)>,
    /// The run it started in ended.
    ended: bool,
    file: u32,
    line: u32,
    pc: usize,
}

#[derive(Default)]
struct State {
    debugger: Option<Box<dyn Debugger>>,
    runs: Vec<Run>,
    plan: Option<Plan>,
    fibers: u64,
    /// The module and version `breaks` and `code` were made for.
    made_for: Option<(*const Module, u64)>,
    breaks: HashMap<(u32, u32), usize>,
    /// Lines with code that runs, not only views being drawn.
    code: HashSet<(u32, u32)>,
    /// The crash on its way out: said once, not by each run it ends.
    crash: Option<String>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Whether any thread has a debugger: nothing below costs more than reading
/// this without one.
static ON: AtomicBool = AtomicBool::new(false);

fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Everything that runs on this thread from now on asks `d` at each line.
pub fn attach(d: Box<dyn Debugger>) {
    ON.store(true, Ordering::Relaxed);
    STATE.with_borrow_mut(|s| s.debugger = Some(d));
}

/// Where a program can pause: file, line, and whether it's only a view
/// being drawn there.
pub fn stops(m: &Module) -> HashSet<(u32, u32, bool)> {
    let ops = m.code.iter().flat_map(|c| &c.ops);
    ops.filter_map(|op| match op {
        Op::Stop(f, l, view) => Some((*f, *l, *view)),
        _ => None,
    })
    .collect()
}

/// Number a fiber that starts, so a step knows it again after an `await`.
pub(crate) fn fiber() -> u64 {
    if !on() {
        return 0;
    }
    STATE.with_borrow_mut(|s| {
        s.fibers += 1;
        s.fibers
    })
}

pub(crate) fn enter(fb: &Fiber) {
    if !on() {
        return;
    }
    STATE.with_borrow_mut(|s| {
        if s.debugger.is_some() {
            s.runs.push(Run {
                fiber: fb.id,
                ..Run::default()
            });
        }
    });
}

/// `fb` stopped running: for good, or (not `done`) until its `await` is.
pub(crate) fn leave(fb: &Fiber, done: bool) {
    if !on() {
        return;
    }
    STATE.with_borrow_mut(|s| {
        if s.debugger.is_some() {
            s.runs.pop();
            if done
                && let Some(p) = &mut s.plan
                && p.chain.last().is_some_and(|c| c.0 == fb.id)
            {
                // The step goes on in what called it, if anything did.
                p.chain.pop();
                p.ended = true;
                if p.chain.is_empty() {
                    s.plan = None;
                }
            }
        }
    });
}

fn keep(run: &mut Run, fb: &Fiber, values: bool) {
    run.frames.clear();
    for (i, f) in fb.frames.iter().enumerate() {
        let (func, file, line) = fb.lines.get(i).copied().unwrap_or((f.func, 0, 0));
        // A function called where another was, that hasn't reached a line.
        let (file, line) = if func == f.func { (file, line) } else { (0, 0) };
        run.frames.push(Frame {
            func: f.func,
            file,
            line,
            base: f.base,
        });
    }
    run.stack.clear();
    if values {
        run.stack.extend_from_slice(&fb.stack);
    }
}

/// `op` may run more code (a `filter`'s block, a `derived`): keep what the
/// functions so far hold, for when that pauses. Not the values for an op
/// that changes one in place: a second owner would make it copy.
pub(crate) fn before(fb: &Fiber, op: Op) {
    let values = match op {
        Op::Call(..)
        | Op::CallMethod(..)
        | Op::CallBuiltin(..)
        | Op::CallValue(..)
        | Op::Member(..)
        | Op::SetMember(..)
        | Op::Const(..)
        | Op::Nav(..) => true,
        Op::Mutate(..) | Op::MutateAt(..) | Op::SetAt(..) | Op::SetField(..) | Op::SetIndex => {
            false
        }
        _ => return,
    };
    if on() {
        STATE.with_borrow_mut(|s| {
            if let Some(run) = s.runs.last_mut() {
                keep(run, fb, values);
            }
        });
    }
}

/// A statement starts at `line`: pause if it's time to.
pub(crate) fn stop(vm: &Vm, fb: &mut Fiber, at: (u32, u32, bool), host: &mut dyn Host) {
    let (file, line, view) = at;
    let depth = fb.frames.len();
    let top = &fb.frames[depth - 1];
    let pc = top.pc;
    fb.lines.truncate(depth);
    fb.lines.resize(depth, (FnId(u32::MAX), 0, 0));
    fb.lines[depth - 1] = (top.func, file, line);

    let why = STATE.with_borrow_mut(|s| {
        s.crash = None;
        let d = s.debugger.as_mut()?;
        let now = (Rc::as_ptr(&vm.module), d.version());
        if s.made_for != Some(now) {
            s.made_for = Some(now);
            let all = d.breaks(&vm.module.program.files);
            s.breaks = all.into_iter().map(|(f, l, n)| ((f, l), n)).collect();
            let code = stops(&vm.module).into_iter().filter(|s| !s.2);
            s.code = code.map(|(f, l, _)| (f, l)).collect();
        }
        if d.pausing() {
            return Some(Why::Pause);
        }
        if let Some(p) = &s.plan
            && p.reached(&s.runs, depth, at, pc)
        {
            return Some(Why::Step);
        }
        let n = *s.breaks.get(&(file, line))?;
        // `Button("Add") { add() }`: when it's tapped, not when it's drawn.
        if view && s.code.contains(&(file, line)) {
            return None;
        }
        // `items.count { it.done }` pauses once, not again for each item.
        let outer = if depth > 1 {
            fb.lines[depth - 2]
        } else {
            let run = s.runs.len().checked_sub(2).map(|i| &s.runs[i]);
            run.and_then(|r| r.frames.last())
                .map_or((FnId(0), 0, 0), |f| (f.func, f.file, f.line))
        };
        ((outer.1, outer.2) != (file, line)).then_some(Why::Breakpoint(n))
    });
    if let Some(why) = why {
        pause(vm, fb, why, host);
    }
}

/// The program is about to crash with `message`, right here.
pub(crate) fn crashed(vm: &Vm, fb: &Fiber, message: &str, host: &mut dyn Host) {
    if !on() || fb.frames.is_empty() {
        return;
    }
    let new = STATE.with_borrow_mut(|s| {
        let new = s.crash.as_ref().is_none_or(|c| !message.contains(c));
        if new {
            s.crash = Some(message.to_string());
        }
        new
    });
    if new {
        pause(vm, fb, Why::Crash(message), host);
    }
}

fn pause(vm: &Vm, fb: &Fiber, why: Why, host: &mut dyn Host) {
    // Out of the state while it's paused: nothing else can pause meanwhile.
    let Some((mut d, runs)) = STATE.with_borrow_mut(|s| {
        let d = s.debugger.take()?;
        if let Some(run) = s.runs.last_mut() {
            keep(run, fb, true);
        }
        Some((d, std::mem::take(&mut s.runs)))
    }) else {
        return;
    };
    let mut at = Paused {
        vm,
        host,
        runs: &runs,
    };
    let go = d.paused(why, &mut at);
    STATE.with_borrow_mut(|s| {
        match go {
            Go::Keep => {}
            Go::On => s.plan = None,
            _ => {
                let last = runs.last().and_then(|r| r.frames.last());
                s.plan = Some(Plan {
                    go,
                    chain: runs.iter().map(|r| (r.fiber, r.frames.len())).collect(),
                    ended: false,
                    file: last.map_or(0, |f| f.file),
                    line: last.map_or(0, |f| f.line),
                    pc: fb.frames.last().map_or(0, |f| f.pc),
                });
            }
        }
        s.debugger = Some(d);
        s.runs = runs;
        if let Some(run) = s.runs.last_mut() {
            run.stack.clear();
        }
    });
}

impl Plan {
    /// Is the statement at `at`, `depth` functions into the last of `runs`,
    /// where this step ends?
    fn reached(&self, runs: &[Run], depth: usize, at: (u32, u32, bool), pc: usize) -> bool {
        let (Some(run), Some((id, was))) = (runs.last(), self.chain.last()) else {
            return false;
        };
        if self.go == Go::In {
            return runs.iter().any(|r| r.fiber == *id) && !self.same(run, depth, at, pc);
        }
        run.fiber == *id
            && !self.same(run, depth, at, pc)
            && match self.go {
                Go::Out if !self.ended => depth < *was,
                _ => depth <= *was,
            }
    }

    /// The rest of the same line isn't a step; the same line again is, the
    /// next time round a loop.
    fn same(&self, run: &Run, depth: usize, at: (u32, u32, bool), pc: usize) -> bool {
        !self.ended
            && self.chain.last() == Some(&(run.fiber, depth))
            && (at.0, at.1) == (self.file, self.line)
            && pc > self.pc
    }
}

/// What's inside a value, by the name code reaches it with: `title`, `[0]`,
/// `["GHS"]`.
pub fn children(vm: &Vm, v: &Value) -> Vec<(String, Value)> {
    let p = &vm.module.program;
    let fields = |names: &mut dyn Iterator<Item = &String>, vals: &[Value]| {
        names.cloned().zip(vals.iter().cloned()).collect()
    };
    match v {
        Value::Record(t, vals) => fields(&mut p.ty(*t).fields.iter().map(|f| &f.name), vals),
        Value::Entity(t, vals) => {
            fields(&mut p.ty(*t).fields.iter().map(|f| &f.name), &vals.borrow())
        }
        Value::Case(t, k, vals) => fields(&mut p.ty(*t).cases[*k as usize].fields.iter(), vals),
        Value::List(items) | Value::Set(items) => {
            let items = items.iter().enumerate();
            items.map(|(i, v)| (format!("[{i}]"), v.clone())).collect()
        }
        Value::Map(kv) => {
            let entries = kv.iter().map(|(k, v)| {
                let k = match k {
                    Value::Str(s) => format!("[{s:?}]"),
                    k => format!("[{}]", vm.show(k)),
                };
                (k, v.clone())
            });
            entries.collect()
        }
        Value::Object(o) => {
            let o = o.borrow();
            let fields = o.fields.iter().map(|(n, v)| (n.to_string(), v.clone()));
            fields.collect()
        }
        Value::Err(e) => children(vm, e),
        _ => Vec::new(),
    }
}

impl Paused<'_> {
    /// What a binding (`bind habit: Habit`) stands for; any other value as
    /// it is.
    pub fn read(&mut self, v: Value) -> Value {
        let Value::Binding(b) = &v else { return v };
        if let crate::value::Root::Member(inst, k) = &b.root {
            // One nothing has read yet would run code to get its value.
            let held = self
                .host
                .peek(*inst)
                .and_then(|p| p.2.into_iter().nth(*k as usize));
            if held.flatten().is_none() {
                return v;
            }
        }
        self.vm.get_binding(b, self.host).unwrap_or(v)
    }

    /// An instance's screen, component or app, by name.
    pub fn host_name(&mut self, id: InstanceId) -> Option<String> {
        let ui = self.host.peek(id)?.0;
        Some(self.vm.module.program.ui(ui).name.clone())
    }
}
