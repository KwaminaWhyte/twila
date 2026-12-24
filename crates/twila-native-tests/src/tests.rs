use std::rc::Rc;

use twila_runtime::headless::Headless;
use twila_runtime::testing::{run_tests, run_tests_native};
use twila_runtime::{MemoryStorage, Mock};
use twila_vm::Vm;
use twila_vm::bytecode::Module;

use super::*;

pub(crate) fn module(p: &Program) -> Rc<Module> {
    Rc::new(Module::from_bytes(p.module).expect("the embedded module reads back"))
}

/// The mocks `twila test` gives the program: `<app>.mocks.json` beside
/// its entry, then the project's `mocks/*.json` by name (ADR-046).
fn mocks(p: &Program) -> Vec<Mock> {
    let entry = std::path::Path::new(p.path);
    let mut files = vec![entry.with_extension("mocks.json")];
    let mut dir = entry.parent().unwrap().to_path_buf();
    if dir.ends_with("app") && !dir.join("twila.toml").is_file() {
        dir.pop();
    }
    if let Ok(entries) = std::fs::read_dir(dir.join("mocks")) {
        let mut more: Vec<_> = entries
            .map(|e| e.unwrap().path())
            .filter(|f| f.extension().is_some_and(|x| x == "json"))
            .collect();
        more.sort();
        files.extend(more);
    }
    files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .flat_map(|text| Mock::parse_list(&text).unwrap())
        .collect()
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

/// Runaway recursion ends at 450 calls in a release build, where CI compares
/// all of what it says. A debug build's calls take more of the stack, which
/// runs out first, so which function it's in then differs.
fn comparable(results: &[(String, Option<String>)]) -> Vec<(&str, Option<&str>)> {
    let deep = "calls itself too deeply";
    let said = |f: &'_ Option<String>| -> bool {
        cfg!(debug_assertions) && f.as_deref().is_some_and(|f| f.contains(deep))
    };
    results
        .iter()
        .map(|(name, f)| (&**name, if said(f) { Some(deep) } else { f.as_deref() }))
        .collect()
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
        assert_eq!(comparable(&vm), comparable(&native), "{}", p.name);
        for (name, failure) in &native {
            // "traps: <message>" (cases/edges.twl): it must crash, so.
            if let Some(message) = name.strip_prefix("traps: ") {
                let said = failure.as_deref().unwrap_or("nothing: it passed");
                assert!(said.contains(message), "{} / {name}: {said}", p.name);
                continue;
            }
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

/// `cargo test -p twila-native-tests --release -- --ignored --nocapture`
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
