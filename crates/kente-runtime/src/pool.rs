//! `background { }` on worker threads (docs/02 §8).
//!
//! Each worker has its own VM, built from the module's bytes (with the
//! release build's native code). Values can't be shared between threads,
//! so a block's captures go in, and its result comes out, encoded as data,
//! which is also where "only values cross" is enforced: screen state, an
//! `entity` or a function can't be encoded.

use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use kente_vm::bytecode::Module;
use kente_vm::mir::{FnId, Nav, UiId};
use kente_vm::{Closure, Crash, Host, InstanceId, Native, Value, Vm};

use crate::persist;

struct Job {
    id: u64,
    func: FnId,
    captures: Vec<String>,
}

pub struct Pool {
    jobs: Sender<Job>,
    done: Receiver<(u64, Result<String, String>)>,
}

impl Pool {
    /// `threads` workers for the program `module` (see `Module::to_bytes`).
    pub fn new(module: Arc<Vec<u8>>, natives: Vec<Option<Native>>, threads: usize) -> Pool {
        let (jobs, rx) = channel::<Job>();
        let (tx, done) = channel();
        let rx = Arc::new(Mutex::new(rx));
        for n in 0..threads.max(1) {
            let (module, natives, rx, tx) =
                (module.clone(), natives.clone(), rx.clone(), tx.clone());
            let _ = std::thread::Builder::new()
                .name(format!("kente-background-{n}"))
                .spawn(move || work(&module, &natives, &rx, &tx));
        }
        Pool { jobs, done }
    }

    /// As many workers as the device has spare cores, at least one, at most four.
    pub fn sized(module: Arc<Vec<u8>>, natives: Vec<Option<Native>>) -> Pool {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        Pool::new(module, natives, (cores - 1).clamp(1, 4))
    }

    /// Hand `block` (a closure) to a worker. An error says what can't go.
    pub(crate) fn run(
        &self,
        id: u64,
        p: &kente_vm::mir::Program,
        block: &Value,
    ) -> Result<(), String> {
        let Value::Closure(c) = block else {
            return Err("`background` needs a block".into());
        };
        let mut captures = Vec::new();
        for v in &c.captures {
            // A shared `var` goes in as its current value.
            let v = match v {
                Value::Box(b) => b.borrow().clone(),
                v => v.clone(),
            };
            sendable(&v)?;
            captures.push(persist::encode(p, &v));
        }
        let _ = self.jobs.send(Job {
            id,
            func: c.func,
            captures,
        });
        Ok(())
    }

    pub(crate) fn poll(&self) -> Vec<(u64, Result<String, String>)> {
        self.done.try_iter().collect()
    }
}

/// Values that can cross to another thread: data, not state or code.
pub(crate) fn sendable(v: &Value) -> Result<(), String> {
    match v {
        Value::Unit
        | Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Id(_)
        | Value::Date(_)
        | Value::Duration(_)
        | Value::Money(..)
        | Value::Color(_)
        | Value::Point(..)
        | Value::Token(_) => Ok(()),
        Value::List(items)
        | Value::Set(items)
        | Value::Record(_, items)
        | Value::Case(_, _, items) => items.iter().try_for_each(sendable),
        Value::Map(kv) => kv.iter().try_for_each(|(k, v)| {
            sendable(k)?;
            sendable(v)
        }),
        v => Err(format!(
            "{} can't go into or come out of `background {{ }}`: only values (types, enums, numbers, text, lists) can",
            v.kind()
        )),
    }
}

fn work(
    bytes: &[u8],
    natives: &[Option<Native>],
    rx: &Mutex<Receiver<Job>>,
    tx: &Sender<(u64, Result<String, String>)>,
) {
    let Some(module) = Module::from_bytes(bytes) else {
        return;
    };
    let vm = Vm::with_natives(module, natives);
    let p = &vm.module.program;
    loop {
        let job = {
            let Ok(rx) = rx.lock() else { return };
            match rx.recv() {
                Ok(j) => j,
                Err(_) => return,
            }
        };
        let r = (|| {
            let captures = job
                .captures
                .iter()
                .map(|s| persist::decode(p, s).ok_or("a value didn't survive the trip"))
                .collect::<Result<Vec<_>, _>>()?;
            let block = Value::Closure(Rc::new(Closure {
                func: job.func,
                captures,
            }));
            let v = vm
                .call(&block, Vec::new(), &mut Worker)
                .map_err(|c| c.to_string())?;
            sendable(&v)?;
            Ok(persist::encode(p, &v))
        })();
        if tx.send((job.id, r.map_err(|e: String| e))).is_err() {
            return;
        }
    }
}

/// What background code may ask of its host: nothing to do with screens.
struct Worker;

fn no() -> Crash {
    Crash::new(
        "background code can't use screen state, navigate or draw: pass values in and return a result",
    )
}

impl Host for Worker {
    fn member(&mut self, _: &Vm, _: InstanceId, _: u32) -> kente_vm::Result<Value> {
        Err(no())
    }
    fn set_member(&mut self, _: &Vm, _: InstanceId, _: u32, _: Value) -> kente_vm::Result<()> {
        Err(no())
    }
    fn ui_param(&mut self, _: InstanceId, _: u32) -> kente_vm::Result<Value> {
        Err(no())
    }
    fn app(&mut self) -> kente_vm::Result<Value> {
        Err(no())
    }
    fn nav(&mut self, _: Nav, _: Option<Value>) -> kente_vm::Result<()> {
        Err(no())
    }
    fn back_to(&mut self, _: UiId) -> kente_vm::Result<()> {
        Err(no())
    }
    fn draw(&mut self, _: Value) -> kente_vm::Result<()> {
        Err(no())
    }
    fn global(&mut self, _: &str) -> Option<Value> {
        None
    }
    fn call(&mut self, _: &Vm, _: &str, _: &str, _: &[Value]) -> Option<kente_vm::Result<Value>> {
        None
    }
}
