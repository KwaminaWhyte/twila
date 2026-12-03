use std::path::PathBuf;

use kente_ui_proto::Prop;

use crate::headless::Headless;
use crate::{MemoryStorage, Mock};

fn module(name: &str) -> kente_vm::bytecode::Module {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let c = kente_types::check_files(&[path]);
    kente_vm::bytecode::compile(kente_mir::lower(&c))
}

fn app(name: &str, storage: MemoryStorage, mocks: Vec<Mock>) -> Headless {
    let mut h = Headless::new(module(name), Box::new(storage), mocks);
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

#[test]
fn counter_counts() {
    let mut h = app("counter.kn", MemoryStorage::default(), Vec::new());
    assert!(h.sees("Tapped 0 times"), "{}", h.dump());
    assert!(!h.sees("Reset"));
    h.tap("Tap me").unwrap();
    h.tap("Tap me").unwrap();
    assert!(h.sees("Tapped 2 times"), "{}", h.dump());
    assert!(h.sees("Reset"));
    h.tap("Reset").unwrap();
    assert!(h.sees("Tapped 0 times"));
    assert!(!h.sees("Reset"), "{}", h.dump());
}

#[test]
fn counter_updates_only_what_changed() {
    let mut h = app("counter.kn", MemoryStorage::default(), Vec::new());
    let id = h.find("Tap me", "tap").unwrap();
    h.rt.tap(id).unwrap();
    let ops = h.rt.take_ops();
    // The label changes and the Reset button appears; nothing is rebuilt.
    let sets = ops
        .iter()
        .filter(|o| matches!(o, kente_ui_proto::Op::Set { .. }))
        .count();
    let creates = ops
        .iter()
        .filter(|o| matches!(o, kente_ui_proto::Op::Create { .. }))
        .count();
    assert_eq!(creates, 1, "{ops:#?}");
    assert!(sets <= 4, "{ops:#?}");
}

#[test]
fn todos_add_toggle_and_restore() {
    let mut h = app("todos.kn", MemoryStorage::default(), Vec::new());
    assert!(h.sees("Nothing yet"), "{}", h.dump());
    h.set("What needs doing?", Prop::Str("  Buy milk ".into()))
        .unwrap();
    h.tap("Add").unwrap();
    h.set("What needs doing?", Prop::Str("Call Ama".into()))
        .unwrap();
    h.tap("Add").unwrap();
    assert!(h.sees("Buy milk") && h.sees("Call Ama"), "{}", h.dump());
    assert!(h.sees("2 left"), "{}", h.dump());
    // The field was cleared.
    let field = h.find("What needs doing?", "change").unwrap();
    assert_eq!(
        h.tree.nodes[&field].props.get("text"),
        Some(&Prop::Str(String::new()))
    );
    // Tick the first row's checkbox.
    let boxes: Vec<_> = h
        .tree
        .walk()
        .into_iter()
        .filter(|id| h.tree.nodes[id].kind == "Checkbox")
        .collect();
    assert_eq!(boxes.len(), 2);
    h.rt.change(boxes[0], Prop::Bool(true)).unwrap();
    h.sync();
    assert!(h.sees("1 left"), "{}", h.dump());

    // Stored state survives a restart.
    let saved = h.rt.storage_snapshot();
    let h2 = app("todos.kn", saved, Vec::new());
    assert!(h2.sees("Buy milk") && h2.sees("1 left"), "{}", h2.dump());
}

#[test]
fn checkout_pays_with_a_mocked_request() {
    let mock = Mock {
        method: "POST".into(),
        url: "https://api.example.com/pay".into(),
        status: 200,
        body: r#"{"id": "r-123", "total": {"amount": 295, "currency": "GHS"}}"#.into(),
        delay: 1.0,
    };
    let mut h = app("checkout.kn", MemoryStorage::default(), vec![mock]);
    assert!(h.sees("Kente stole"), "{}", h.dump());
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    assert!(h.sees("Approve the payment"), "{}", h.dump());
    assert!(h.wait_for("Paid ✓", 5.0), "{}", h.dump());
    assert!(h.sees("Receipt r-123"), "{}", h.dump());
}

#[test]
fn checkout_shows_a_failure_and_retries() {
    let mut h = app("checkout.kn", MemoryStorage::default(), Vec::new());
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    assert!(h.wait_for("HTTP 503", 5.0), "{}", h.dump());
    h.rt.add_mock(Mock {
        method: "POST".into(),
        url: "https://api.example.com/pay".into(),
        status: 200,
        body: r#"{"id": "r-9"}"#.into(),
        delay: 0.5,
    });
    h.tap("Try again").unwrap();
    assert!(h.wait_for("Receipt r-9", 5.0), "{}", h.dump());
}

#[test]
#[ignore]
fn print_trees() {
    let mut h = app("todos.kn", MemoryStorage::default(), Vec::new());
    h.set("What needs doing?", Prop::Str("Buy milk".into()))
        .unwrap();
    h.tap("Add").unwrap();
    println!("{}", h.dump());
    let mut h = app("checkout.kn", MemoryStorage::default(), Vec::new());
    println!("{}", h.dump());
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    h.wait_for("HTTP", 5.0);
    println!("{}\n{:?}", h.dump(), h.rt.log);
}

#[test]
fn hot_reload_keeps_state() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/counter.kn"),
    )
    .unwrap();
    let build = |text: &str| {
        let c = kente_types::check_single(text);
        kente_vm::bytecode::compile(kente_mir::lower(&c))
    };
    let mut h = Headless::new(build(&src), Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    h.tap("Tap me").unwrap();
    h.tap("Tap me").unwrap();
    assert!(h.sees("Tapped 2 times"));

    // Change the label: the count stays, and only the label's text changes.
    let edited = src.replace("Tapped {count} times", "Count: {count}");
    let rt = std::mem::replace(
        &mut h.rt,
        crate::Runtime::new(build(""), Box::new(MemoryStorage::default())),
    );
    h.rt = rt.reload(build(&edited));
    let ops = h.rt.take_ops();
    h.tree.apply_all(&ops).unwrap();
    assert!(h.sees("Count: 2"), "{}", h.dump());
    assert_eq!(ops.len(), 1, "{ops:#?}");
    // Handlers work after the reload.
    h.tap("Tap me").unwrap();
    assert!(h.sees("Count: 3"), "{}", h.dump());

    // A state whose type changes starts over.
    let retyped = edited.replace("state count = 0", "state count = 0.5");
    let rt = std::mem::replace(
        &mut h.rt,
        crate::Runtime::new(build(""), Box::new(MemoryStorage::default())),
    );
    h.rt = rt.reload(build(&retyped));
    h.sync();
    assert!(h.sees("Count: 0.5"), "{}", h.dump());
}

#[test]
fn examples_ui_tests_pass() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let pay = crate::Mock {
        method: "POST".into(),
        url: "https://api.example.com/pay".into(),
        status: 200,
        body: r#"{"id": "r-123", "total": "GHS 295.00"}"#.into(),
        delay: 1.5,
    };
    let mut ran = 0;
    for name in ["counter", "todos", "checkout"] {
        let c = kente_types::check_files(&[dir.join(format!("{name}.kn"))]);
        let module = kente_vm::bytecode::compile(kente_mir::lower(&c));
        for r in
            crate::testing::run_tests(std::rc::Rc::new(module), std::slice::from_ref(&pay), None)
        {
            assert!(r.failure.is_none(), "{name}: {}: {:?}", r.name, r.failure);
            ran += 1;
        }
    }
    assert_eq!(ran, 3);
}

#[test]
fn reload_into_a_different_app_starts_it() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let build = |name: &str| {
        let c = kente_types::check_files(&[dir.join(name)]);
        kente_vm::bytecode::compile(kente_mir::lower(&c))
    };
    let mut h = Headless::new(
        build("todos.kn"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.reload(build("checkout.kn"));
    assert!(h.sees("Kente stole"), "{}", h.dump());
}
