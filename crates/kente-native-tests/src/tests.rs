use std::rc::Rc;

use kente_runtime::headless::Headless;
use kente_runtime::testing::{run_tests, run_tests_native};
use kente_runtime::{MemoryStorage, Mock};
use kente_vm::Vm;
use kente_vm::bytecode::Module;

use super::*;

fn module(p: &Program) -> Rc<Module> {
    Rc::new(Module::from_bytes(p.module).expect("the embedded module reads back"))
}

fn mocks(p: &Program) -> Vec<Mock> {
    let f = std::path::Path::new(p.path).with_extension("mocks.json");
    match std::fs::read_to_string(f) {
        Ok(text) => Mock::parse_list(&text).unwrap(),
        Err(_) => Vec::new(),
    }
}

#[test]
fn most_functions_are_native() {
    for p in PROGRAMS {
        let vm = Vm::with_natives(module(p), p.natives);
        let n = vm.native_count();
        assert!(
            n * 2 > p.natives.len(),
            "{}: {n} of {} native",
            p.name,
            p.natives.len()
        );
    }
}

#[test]
fn ui_tests_pass_on_both_backends() {
    let mut ran = 0;
    for p in PROGRAMS {
        let m = module(p);
        let ms = mocks(p);
        let vm: Vec<_> = run_tests(m.clone(), &ms, None)
            .into_iter()
            .map(|r| (r.name, r.failure))
            .collect();
        let native: Vec<_> = run_tests_native(m, p.natives, &ms, None)
            .into_iter()
            .map(|r| (r.name, r.failure))
            .collect();
        assert_eq!(vm, native, "{}", p.name);
        for (name, failure) in &native {
            assert!(failure.is_none(), "{} / {name}: {failure:?}", p.name);
        }
        ran += native.len();
    }
    assert!(ran >= 3, "ran {ran} tests");
}

#[test]
fn first_screens_match() {
    for p in PROGRAMS {
        let m = module(p);
        let mut a = Headless::new(m.clone(), Box::new(MemoryStorage::default()), mocks(p));
        let mut b = Headless::with_vm(
            Vm::with_natives(m, p.natives),
            Box::new(MemoryStorage::default()),
            mocks(p),
        );
        // One moment for both: times shown (chat) can't straddle a minute.
        let moment = Some(1_765_000_000.0);
        a.rt.clock = moment;
        b.rt.clock = moment;
        a.launch();
        b.launch();
        assert_eq!(a.dump(), b.dump(), "{}", p.name);
        assert!(b.rt.crash.is_none(), "{}: {:?}", p.name, b.rt.crash);
    }
}

/// `cargo test -p kente-native-tests --release -- --ignored --nocapture`
#[test]
#[ignore]
fn native_speed() {
    let p = PROGRAMS.iter().find(|p| p.name == "list10k").unwrap();
    for (label, natives) in [("vm", &[][..]), ("native", p.natives)] {
        let start = std::time::Instant::now();
        for _ in 0..5 {
            let mut h = Headless::with_vm(
                Vm::with_natives(module(p), natives),
                Box::new(MemoryStorage::default()),
                Vec::new(),
            );
            h.launch();
        }
        println!("{label}: launch with 10,000 rows {:?}", start.elapsed() / 5);
    }
}
