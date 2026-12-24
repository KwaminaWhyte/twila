//! The device path's costs on the desktop, for `bench/` programs on both
//! backends: what a host's calls into the runtime take (docs/06 §2).
//!
//! `cargo test -p twila-native-tests --release -- --ignored --nocapture perf`
//!
//! Each program runs in [`twila_host::App`], the same code the iOS and
//! Android hosts call, with `Approx` text measurement standing in for the
//! phone's. Measured:
//! - launch: start the app and lay out its first frame (the host's
//!   `twila_start`), median of 5
//! - bind: a fling through the list, 24 recycled cells, each row bound and
//!   laid out as the host asks (`twila_bind_row`); per call
//! - update: a state change and its frame. `list10k` ticks a row's
//!   checkbox (`twila_change_bool`); `chat` gets a message (`twila_tick`)
//! - copy: copying a bind's op buffer, as the hosts do
//!
//! Desktop numbers: a low-end phone is several times slower.

use std::time::{Duration, Instant};

use twila_host::App;
use twila_layout::Approx;
use twila_ui_proto::{Op, Prop, decode};
use twila_vm::Vm;

use super::*;
use crate::tests::module;

const POOL: usize = 24;

struct Stats(Vec<Duration>);

impl Stats {
    fn at(&self, q: f64) -> f64 {
        let mut v = self.0.clone();
        v.sort();
        let i = ((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1;
        v[i].as_secs_f64() * 1e6
    }
    fn line(&self) -> String {
        format!(
            "p50 {:7.1} us  p95 {:7.1} us  max {:7.1} us  (n={})",
            self.at(0.5),
            self.at(0.95),
            self.at(1.0),
            self.0.len()
        )
    }
}

fn app(p: &Program, native: bool) -> App {
    let natives = if native { p.natives } else { &[][..] };
    App::with_vm(Vm::with_natives(module(p), natives), 390.0, 844.0)
}

fn first_of(ops: &[Op], kind: &str) -> Option<u32> {
    ops.iter().find_map(|o| match o {
        Op::Create { id, kind: k } if k == kind => Some(*id),
        _ => None,
    })
}

fn under(label: &str, what: &str, us: f64, limit: f64) {
    assert!(us <= limit, "{label} {what}: {us:.0} us, over {limit} us");
}

fn run(p: &Program, native: bool) {
    let label = format!("{:8} {:6}", p.name, if native { "native" } else { "vm" });

    // Launch.
    let mut launches = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        let mut a = app(p, native);
        a.launch();
        let bytes = a.flush(&mut Approx);
        launches.push(start.elapsed());
        assert!(bytes.len() > 2);
    }
    println!("{label} launch  {}", Stats(launches.clone()).line());
    // Far above what a desktop takes (docs/06 has the numbers), so a slow
    // CI machine passes and a change that makes it many times slower fails.
    under(&label, "launch", Stats(launches).at(0.5), 60_000.0);

    // Fling: bind every row in turn into recycled cells.
    let mut a = app(p, native);
    a.launch();
    let ops = decode(&a.flush(&mut Approx)).unwrap();
    let list = first_of(&ops, "List").expect("a List");
    let mut cells: Vec<u32> = Vec::new();
    let mut binds = Vec::new();
    let mut bytes_total = 0usize;
    let mut copies = Vec::new();
    let mut check = None;
    for i in 0..2000 * repeat() {
        let recycled = (cells.len() == POOL).then(|| cells[i % POOL]);
        let start = Instant::now();
        let cell = a.rt.bind_row(list, i % 2000, recycled);
        let bytes = a.flush(&mut Approx);
        binds.push(start.elapsed());
        let Some(cell) = cell else { break };
        if recycled.is_none() {
            cells.push(cell);
        }
        bytes_total += bytes.len();
        let start = Instant::now();
        let copy = std::hint::black_box(bytes.clone());
        copies.push(start.elapsed());
        drop(copy);
        if check.is_none() {
            check = first_of(&decode(&bytes).unwrap(), "Checkbox");
        }
    }
    println!(
        "{label} bind    {}  {} B/bind",
        Stats(binds.clone()).line(),
        bytes_total / binds.len()
    );
    under(&label, "bind", Stats(binds).at(0.5), 100.0);
    println!("{label} copy    {}", Stats(copies).line());

    // Updates.
    let mut updates = Vec::new();
    for k in 0..300 * repeat() {
        let start = Instant::now();
        match check {
            Some(c) => a.change(c, Prop::Bool(k % 2 == 0)),
            None => a.rt.advance(1.0),
        }
        let bytes = a.flush(&mut Approx);
        updates.push(start.elapsed());
        assert!(a.rt.crash.is_none(), "{:?}", a.rt.crash);
        std::hint::black_box(bytes);
    }
    // The phone's budget (docs/06 §2), which a desktop has no excuse to miss.
    under(&label, "update", Stats(updates.clone()).at(0.95), 2_000.0);
    println!(
        "{label} update  {}  ({})",
        Stats(updates).line(),
        if check.is_some() {
            "tick a row's checkbox"
        } else {
            "a message arrives"
        }
    );
}

/// `TWILA_PERF_REPEAT=20`: twenty times the binds and updates, for a profiler.
fn repeat() -> usize {
    std::env::var("TWILA_PERF_REPEAT")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(1)
}

/// `TWILA_PERF_ONLY=list10k` runs one program.
#[test]
#[ignore]
fn perf() {
    let only = std::env::var("TWILA_PERF_ONLY").unwrap_or_default();
    for name in ["list10k", "chat"] {
        if !only.is_empty() && !only.contains(name) {
            continue;
        }
        let p = PROGRAMS.iter().find(|p| p.name == name).unwrap();
        for native in [false, true] {
            run(p, native);
        }
    }
}

/// The program's own code: `bench/compute.twl`'s functions, median of 7.
///
/// `cargo test -p twila-native-tests --release -- --ignored --nocapture compute`
#[test]
#[ignore]
fn compute() {
    use twila_runtime::MemoryStorage;
    use twila_runtime::headless::Headless;
    use twila_vm::Value;
    use twila_vm::mir::FnId;

    let p = PROGRAMS.iter().find(|p| p.name == "compute").unwrap();
    let m = module(p);
    let func = |name: &str| {
        let i = m.program.fns.iter().position(|f| f.name == name);
        FnId(i.unwrap_or_else(|| panic!("no `{name}`")) as u32)
    };
    let only = std::env::var("TWILA_PERF_ONLY").unwrap_or_default();
    println!("{:22} {:>10} {:>10}", "median, us", "vm", "native");
    for (name, n) in [
        ("sumLoop", 20_000),
        ("fib", 18),
        ("primes", 3_000),
        ("balls", 200),
        ("orbit", 5_000),
        ("sales", 2_000),
        ("report", 2_000),
    ] {
        if !only.is_empty() && only != name {
            continue;
        }
        let mut took = Vec::new();
        let mut gave = Vec::new();
        for natives in [&[][..], p.natives] {
            let vm = Vm::with_natives(m.clone(), natives);
            let mut h = Headless::with_vm(
                Vm::with_natives(m.clone(), natives),
                Box::new(MemoryStorage::default()),
                Vec::new(),
            );
            let mut arg = Value::Int(n);
            if name == "report" {
                arg = vm.call_fn(func("sales"), vec![arg], &mut h.rt).unwrap();
            }
            let mut times = Vec::new();
            let mut last = Value::Unit;
            for _ in 0..7 * repeat() {
                let start = Instant::now();
                last = vm
                    .call_fn(func(name), vec![arg.clone()], &mut h.rt)
                    .unwrap();
                times.push(start.elapsed());
            }
            took.push(Stats(times).at(0.5));
            gave.push(last);
        }
        assert_eq!(gave[0], gave[1], "{name}");
        println!("{name:14} {n:7} {:10.1} {:10.1}", took[0], took[1]);
    }
}
