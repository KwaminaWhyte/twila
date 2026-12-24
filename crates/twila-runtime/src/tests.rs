use std::path::PathBuf;

use twila_ui_proto::Prop;

use crate::headless::Headless;
use crate::{MemoryStorage, Mock};

fn module(name: &str) -> twila_vm::bytecode::Module {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let c = twila_types::check_files(&[path]);
    twila_vm::bytecode::compile(twila_mir::lower(&c))
}

fn app(name: &str, storage: MemoryStorage, mocks: Vec<Mock>) -> Headless {
    let mut h = Headless::new(module(name), Box::new(storage), mocks);
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

#[test]
fn counter_counts() {
    let mut h = app("counter.twl", MemoryStorage::default(), Vec::new());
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
fn a_missed_tap_names_what_can_be_tapped() {
    let mut h = app("counter.twl", MemoryStorage::default(), Vec::new());
    let e = h.tap("Tap you").unwrap_err();
    assert!(e.starts_with("nothing to tap shows \"Tap you\""), "{e}");
    assert!(e.contains("on screen: Button #"), "{e}");
    assert!(e.contains("\"Tap me\""), "{e}");
}

#[test]
fn a_switch_tapped_twice_is_off_again() {
    let src = r#"
app Demo {
  state sound = false
  view {
    Toggle("Sound", on: $sound)
    Text(if sound { "Sound is on" } else { "Sound is off" })
  }
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Sound").unwrap();
    assert!(h.sees("Sound is on"), "{}", h.dump());
    h.tap("Sound").unwrap();
    assert!(h.sees("Sound is off"), "{}", h.dump());
    assert!(h.spoken().contains(&"Sound, switch, off".to_string()));
}

#[test]
fn a_slider_says_how_far_across_its_range_and_progress_stops_at_100() {
    let src = r#"
app Demo {
  state volume = 5.0
  view {
    Slider(value: $volume, range: 0..10)
    Progress(1.5)
    Progress(-0.2, label: "Upload")
  }
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    let spoken = h.spoken();
    assert!(spoken.contains(&"50%, slider".to_string()), "{spoken:?}");
    assert!(spoken.contains(&"100%, progress".to_string()), "{spoken:?}");
    assert!(
        spoken.contains(&"Upload, progress, 0%".to_string()),
        "{spoken:?}"
    );
}

#[test]
fn counter_updates_only_what_changed() {
    let mut h = app("counter.twl", MemoryStorage::default(), Vec::new());
    let id = h.find("Tap me", "tap").unwrap();
    h.rt.tap(id).unwrap();
    let ops = h.rt.take_ops();
    // The label changes and the Reset button appears; nothing is rebuilt.
    let sets = ops
        .iter()
        .filter(|o| matches!(o, twila_ui_proto::Op::Set { .. }))
        .count();
    let creates = ops
        .iter()
        .filter(|o| matches!(o, twila_ui_proto::Op::Create { .. }))
        .count();
    assert_eq!(creates, 1, "{ops:#?}");
    assert!(sets <= 4, "{ops:#?}");
}

#[test]
fn todos_add_toggle_and_restore() {
    let mut h = app("todos.twl", MemoryStorage::default(), Vec::new());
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
    let h2 = app("todos.twl", saved, Vec::new());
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
        ..Default::default()
    };
    let mut h = app("checkout.twl", MemoryStorage::default(), vec![mock]);
    assert!(h.sees("Twila stole"), "{}", h.dump());
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    assert!(h.sees("Approve the payment"), "{}", h.dump());
    assert!(h.wait_for("Paid ✓", 5.0), "{}", h.dump());
    assert!(h.sees("Receipt r-123"), "{}", h.dump());
}

#[test]
fn checkout_shows_a_failure_and_retries() {
    let mut h = app("checkout.twl", MemoryStorage::default(), Vec::new());
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    assert!(
        h.wait_for("No network in this preview", 5.0),
        "{}",
        h.dump()
    );
    h.rt.add_mock(Mock {
        method: "POST".into(),
        url: "https://api.example.com/pay".into(),
        status: 200,
        body: r#"{"id": "r-9", "total": "GHS 295.00"}"#.into(),
        delay: 0.5,
        ..Default::default()
    });
    h.tap("Try again").unwrap();
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    assert!(h.wait_for("Receipt r-9", 5.0), "{}", h.dump());
}

#[test]
#[ignore]
fn print_trees() {
    let mut h = app("todos.twl", MemoryStorage::default(), Vec::new());
    h.set("What needs doing?", Prop::Str("Buy milk".into()))
        .unwrap();
    h.tap("Add").unwrap();
    println!("{}", h.dump());
    let mut h = app("checkout.twl", MemoryStorage::default(), Vec::new());
    println!("{}", h.dump());
    h.tap("Pay GHS 295.00 with MoMo").unwrap();
    h.wait_for("HTTP", 5.0);
    println!("{}\n{:?}", h.dump(), h.rt.log);
}

#[test]
fn hot_reload_keeps_state() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/counter.twl"),
    )
    .unwrap();
    let build = |text: &str| {
        let c = twila_types::check_single(text);
        twila_vm::bytecode::compile(twila_mir::lower(&c))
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

/// A desktop window or a tablet kept its size in the host, but after a reload
/// the app thought it was on a small phone.
#[test]
fn reload_and_restart_keep_the_windows_size() {
    let src = "use device\n\napp A {\n  start Home()\n}\n\nscreen Home {\n  view {\n    Text(if device.window().wide { \"wide\" } else { \"narrow\" })\n  }\n}\n";
    let build = |text: &str| {
        let c = twila_types::check_single(text);
        twila_vm::bytecode::compile(twila_mir::lower(&c))
    };
    let take = |h: &mut Headless| {
        std::mem::replace(
            &mut h.rt,
            crate::Runtime::new(build(""), Box::new(MemoryStorage::default())),
        )
    };
    let mut h = Headless::new(build(src), Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    h.rt.set_window(1024.0, 768.0);
    h.sync();
    assert!(h.sees("wide"), "{}", h.dump());
    h.rt = take(&mut h).reload(build(&src.replace("\"wide\"", "\"very wide\"")));
    h.sync();
    assert!(h.sees("very wide"), "{}", h.dump());

    let rt = take(&mut h);
    let mut h = Headless::new(build(src), Box::new(MemoryStorage::default()), Vec::new());
    h.rt = rt.restart(Box::new(MemoryStorage::default()), None, "en");
    h.sync();
    assert!(h.sees("wide"), "{}", h.dump());
}

/// An enum's cases as options show by name, as `"{level}"` does.
#[test]
fn a_picker_shows_enum_cases_by_name() {
    let src = "enum Level {\n  low\n  high\n}\n\napp A {\n  start Home()\n}\n\nscreen Home {\n  state level: Level = .low\n\n  view {\n    Column {\n      Picker(\"Level\", selection: $level, options: [Level.low, .high], style: .segmented)\n      Text(\"now {level}\")\n    }\n  }\n}\n";
    let c = twila_types::check_single(src);
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    h.tap("high").unwrap();
    assert!(h.sees("now high"), "{}", h.dump());
    h.set("Level", Prop::Str("low".into())).unwrap();
    assert!(h.sees("now low"), "{}", h.dump());
}

/// The debugger's marks (ADR-066) change nothing the program does.
#[test]
fn examples_run_the_same_with_the_debuggers_marks() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mocks = |app: &str| {
        let file = dir.join(format!("{app}.mocks.json"));
        let text = std::fs::read_to_string(file).unwrap_or("[]".into());
        crate::Mock::parse_list(&text).unwrap()
    };
    for name in ["todos", "checkout", "habits", "desk", "gallery", "dodge"] {
        let c = twila_types::check_files(&[dir.join(format!("{name}.twl"))]);
        let run = |p| {
            let module = std::rc::Rc::new(twila_vm::bytecode::compile(p));
            let all = crate::testing::run_tests(module, &mocks(name), None);
            all.into_iter()
                .map(|r| (r.name, r.failure))
                .collect::<Vec<_>>()
        };
        let marked = twila_mir::lower_to_debug(&c);
        assert!(!marked.files.is_empty(), "{name} has no marks");
        assert_eq!(run(marked), run(twila_mir::lower(&c)), "{name}");
    }
}

#[test]
fn examples_ui_tests_pass() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    // checkout.twl's server: mobile money, the checkout page, the wallet.
    let mocks =
        crate::Mock::parse_list(&std::fs::read_to_string(dir.join("checkout.mocks.json")).unwrap())
            .unwrap();
    let mut ran = 0;
    for name in ["counter", "todos", "checkout"] {
        let c = twila_types::check_files(&[dir.join(format!("{name}.twl"))]);
        let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
        for r in crate::testing::run_tests(std::rc::Rc::new(module), &mocks, None) {
            assert!(r.failure.is_none(), "{name}: {}: {:?}", r.name, r.failure);
            ran += 1;
        }
    }
    assert_eq!(ran, 8);
}

/// A screen reached later keeps its nodes over a reload, so the host keeps
/// what it holds there (the tab bar's chosen tab).
#[test]
fn hot_reload_keeps_a_later_screens_nodes() {
    let src = r#"screen Start {
  view {
    Button("Go") { replace Main() }
  }
}

screen Main {
  view {
    Tabs {
      Tab("One", icon: "house") {
        Text("first")
      }
      Tab("Two", icon: "person") {
        Text("second")
      }
    }
  }
}

app Demo {
  start Start()
}
"#;
    let build = |text: &str| {
        let c = twila_types::check_single(text);
        twila_vm::bytecode::compile(twila_mir::lower(&c))
    };
    let mut h = Headless::new(build(src), Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    h.tap("Go").unwrap();
    let tabs = |h: &Headless| {
        h.tree
            .walk()
            .into_iter()
            .find(|id| h.tree.nodes[id].kind == "Tabs")
            .expect("a Tabs node")
    };
    let before = tabs(&h);
    h.reload(build(&src.replace("\"second\"", "\"second!\"")));
    assert_eq!(tabs(&h), before, "{}", h.dump());
}

/// A detail screen goes over the one it was opened from, which stays
/// mounted: going back finds the same nodes, so the host's tab bar is still
/// on the tab it was on, and what the detail changed shows there.
#[test]
fn back_finds_the_screen_below_as_it_was() {
    let src = r#"screen Main {
  view {
    Tabs {
      Tab("One", icon: "house") {
        Text("first")
      }
      Tab("Two", icon: "person") {
        Text("starred {app.starred}")
        Button("Open") { go Detail(name: "Ama") }
      }
    }
  }
}

screen Detail(name: String) {
  view {
    Screen(title: name) {
      Button("Star") {
        app.starred = true
        back
      }
    }
  }
}

app Demo {
  state starred = false
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Two").unwrap();
    let tabs = |h: &Headless| {
        h.tree
            .walk()
            .into_iter()
            .find(|id| h.tree.nodes[id].kind == "Tabs")
            .expect("a Tabs node")
    };
    let before = tabs(&h);
    h.tap("Open").unwrap();
    assert!(h.sees("Star"), "{}", h.dump());
    // Under the detail: mounted, but not showing.
    assert_eq!(tabs(&h), before);
    assert!(!h.sees("starred false"), "{}", h.dump());
    assert!(h.tap("Open").is_err());
    h.tap("Star").unwrap();
    assert_eq!(tabs(&h), before, "{}", h.dump());
    assert!(h.sees("starred true"), "{}", h.dump());
}

/// How a screen comes onto the stack reaches the host on its stack node:
/// what its `Screen` says, or what `go ... as` says instead.
#[test]
fn a_screen_says_how_it_is_shown_and_go_can_differ() {
    let src = r#"screen Main {
  view {
    Screen(title: "Main") {
      Button("Pay") { go Pay() }
      Button("Pay in a sheet") { go Pay() as .sheet }
    }
  }
}

screen Pay {
  view {
    Screen(title: "Pay", presentation: .modal, transition: .fade, expands: true) {
      Text("paying")
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    let top = |h: &Headless| {
        let app = &h.tree.nodes[&h.tree.root.unwrap()];
        let n = &h.tree.nodes[app.children.last().unwrap()];
        (
            n.props.get("presentation").cloned(),
            n.props.get("transition").cloned(),
        )
    };
    let tok = |s: &str| Some(Prop::Token(s.into()));
    assert_eq!(top(&h), (None, None), "{}", h.dump());
    h.tap("Pay").unwrap();
    assert_eq!(top(&h), (tok("modal"), tok("fade")), "{}", h.dump());
    h.rt.back();
    h.sync();
    h.tap("Pay in a sheet").unwrap();
    assert_eq!(top(&h), (tok("sheet"), tok("fade")), "{}", h.dump());
    // `expands:` only means something for a sheet.
    let expands = |h: &Headless| {
        let app = &h.tree.nodes[&h.tree.root.unwrap()];
        h.tree.nodes[app.children.last().unwrap()]
            .props
            .contains_key("expands")
    };
    assert!(expands(&h), "{}", h.dump());
    h.rt.back();
    h.sync();
    h.tap("Pay").unwrap();
    assert!(!expands(&h), "{}", h.dump());
}

#[test]
fn reload_into_a_different_app_starts_it() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let build = |name: &str| {
        let c = twila_types::check_files(&[dir.join(name)]);
        twila_vm::bytecode::compile(twila_mir::lower(&c))
    };
    let mut h = Headless::new(
        build("todos.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.reload(build("checkout.twl"));
    assert!(h.sees("Twila stole"), "{}", h.dump());
}

#[test]
fn virtual_lists_bind_rows_on_demand() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/list10k.twl");
    let c = twila_types::check_files(&[path]);
    let mut rt = crate::Runtime::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
    );
    rt.virtual_lists = true;
    rt.launch(None);
    let mut tree = twila_ui_proto::Tree::default();
    tree.apply_all(&rt.take_ops()).unwrap();
    let list = tree
        .walk()
        .into_iter()
        .find(|id| tree.nodes[id].kind == "List")
        .unwrap();
    assert_eq!(tree.nodes[&list].props["count"], Prop::Num(10000.0));
    assert!(tree.nodes[&list].children.is_empty(), "no rows up front");
    let before = tree.nodes.len();

    // The list shows rows 0 and 1, then scrolls: row 9000 reuses row 0's cell.
    let cell0 = rt.bind_row(list, 0, None).unwrap();
    let cell1 = rt.bind_row(list, 1, None).unwrap();
    let ops = rt.take_ops();
    for op in &ops {
        let _ = tree.apply(op);
    }
    let text = |tree: &twila_ui_proto::Tree, cell| {
        let mut out = String::new();
        let mut stack = vec![cell];
        while let Some(n) = stack.pop() {
            if let Some(Prop::Str(s)) = tree.nodes[&n].props.get("value") {
                out.push_str(s);
            }
            stack.extend(tree.nodes[&n].children.iter().copied());
        }
        out
    };
    assert_eq!(text(&tree, cell0), "Row 0: order #1000");
    assert_eq!(text(&tree, cell1), "Row 1: order #1007");
    let reused = rt.bind_row(list, 9000, Some(cell0)).unwrap();
    assert_eq!(reused, cell0);
    let ops = rt.take_ops();
    assert!(ops.len() <= 2, "only the text changes: {ops:#?}");
    tree.apply_all(&ops).unwrap();
    assert_eq!(text(&tree, cell0), "Row 9000: order #64000");
    assert!(tree.nodes.len() - before < 20);

    // Ticking row 9000's checkbox updates the header and the bound cell.
    let check = tree
        .walk_from(cell0)
        .into_iter()
        .find(|id| tree.nodes[id].kind == "Checkbox")
        .unwrap();
    // The checkbox shows the tick itself; the runtime doesn't send it back.
    tree.nodes
        .get_mut(&check)
        .unwrap()
        .props
        .insert("checked".into(), Prop::Bool(true));
    rt.change(check, Prop::Bool(true)).unwrap();
    tree.apply_all(&rt.take_ops()).unwrap();
    assert_eq!(tree.nodes[&check].props["checked"], Prop::Bool(true));
    assert!(
        tree.dump().contains("subtitle=\"1 done\""),
        "{}",
        tree.dump()
    );
}

/// Android's RecyclerView keeps cells past the end of a list that got
/// shorter, for reuse: a screen reader doesn't hear them, so `spoken()`
/// doesn't either.
#[test]
fn spoken_skips_cells_past_the_end_of_a_shorter_list() {
    let mut rt = crate::Runtime::new(test_app("shrink.twl"), Box::new(MemoryStorage::default()));
    rt.virtual_lists = true;
    rt.launch(None);
    let mut tree = twila_ui_proto::Tree::default();
    tree.apply_all(&rt.take_ops()).unwrap();
    let find = |tree: &twila_ui_proto::Tree, kind: &str| {
        tree.walk()
            .into_iter()
            .find(|id| tree.nodes[id].kind == kind)
            .unwrap()
    };
    let list = find(&tree, "List");
    for i in 0..3 {
        rt.bind_row(list, i, None).unwrap();
    }
    tree.apply_all(&rt.take_ops()).unwrap();
    let spoken = |rt: &crate::Runtime, tree: &twila_ui_proto::Tree| {
        crate::headless::Screen {
            rt,
            tree,
            collapsed: &[],
        }
        .spoken()
        .join("\n")
    };
    assert!(spoken(&rt, &tree).contains("Name Esi"));
    let button = find(&tree, "Button");
    rt.tap(button).unwrap();
    tree.apply_all(&rt.take_ops()).unwrap();
    let said = spoken(&rt, &tree);
    assert!(said.contains("Name Ama"), "{said}");
    assert!(!said.contains("Kofi") && !said.contains("Esi"), "{said}");
}

pub(crate) fn test_app(name: &str) -> twila_vm::bytecode::Module {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/apps")
            .join(name),
    )
    .unwrap();
    let c = twila_types::check_single(&src);
    twila_vm::bytecode::compile(twila_mir::lower(&c))
}

/// Let real time pass until `text` shows (work on other threads).
fn wait_real(h: &mut Headless, text: &str) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(5) {
        h.rt.advance(0.0);
        h.sync();
        if h.sees(text) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    false
}

#[test]
fn background_runs_on_workers() {
    let m = test_app("bg.twl");
    let bytes = std::sync::Arc::new(m.to_bytes());
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.set_pool(crate::pool::Pool::new(bytes, Vec::new(), 2));
    h.launch();
    h.tap("Go").unwrap();
    // Not done yet: the result comes on a later tick.
    assert!(h.rt.busy());
    assert!(wait_real(&mut h, "sum 499500"), "{}", h.dump());
    // Records go in and come back.
    h.tap("Record").unwrap();
    assert!(wait_real(&mut h, "far 1,2"), "{}", h.dump());
    h.tap("Record").unwrap();
    assert!(wait_real(&mut h, "far 2,4"), "{}", h.dump());
    assert!(h.rt.crash.is_none());
}

/// On a phone the workers start with the first `background`, not at launch.
#[test]
fn workers_start_when_needed() {
    let m = test_app("bg.twl");
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.start_workers();
    h.launch();
    assert!(h.rt.pool.is_none());
    h.tap("Go").unwrap();
    assert!(h.rt.busy(), "on a worker, not inline");
    assert!(wait_real(&mut h, "sum 499500"), "{}", h.dump());
    assert!(h.rt.pool.is_some());
}

#[test]
fn background_without_workers_runs_inline() {
    let mut h = Headless::new(
        test_app("bg.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Go").unwrap();
    assert!(h.sees("sum 499500"), "{}", h.dump());
}

#[test]
fn only_values_go_to_background() {
    use twila_vm::Value;
    assert!(crate::pool::sendable(&Value::list(vec![Value::Int(1)])).is_ok());
    let closure = Value::BuiltinFn("time".into(), "sleep".into());
    let e = crate::pool::sendable(&Value::list(vec![closure])).unwrap_err();
    assert!(e.contains("only values"), "{e}");
}

#[test]
fn leaving_a_screen_cancels_its_tasks() {
    let mut h = Headless::new(
        test_app("nav.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Open").unwrap();
    h.tap("Wait").unwrap();
    assert!(h.rt.busy());
    h.rt.back();
    h.sync();
    // Its task is gone: nothing left to wait for, and finishing the sleep
    // later updates nothing.
    assert!(!h.rt.busy());
    h.rt.advance(10.0);
    h.sync();
    assert!(h.sees("Open") && !h.sees("done"), "{}", h.dump());
    assert!(h.rt.crash.is_none());
}

#[test]
fn derived_values_are_cached_until_state_changes() {
    let mut h = Headless::new(
        test_app("derived.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(h.sees("total 5") && h.sees("again 5"), "{}", h.dump());
    // Read twice in the view, computed once.
    assert_eq!(h.rt.derived_runs, 1);
    h.tap("Add").unwrap();
    assert!(h.sees("total 10") && h.sees("again 10"), "{}", h.dump());
    assert_eq!(h.rt.derived_runs, 2);
    // A derived that depends on itself crashes with its name, not a hang.
    h.tap("Loop").unwrap();
    let crash =
        h.rt.crash
            .as_ref()
            .map(|c| c.message.clone())
            .unwrap_or_default();
    assert!(crash.contains("`loop_` depends on itself"), "{crash}");
}

#[test]
fn std_json_and_time() {
    let mut results = crate::testing::run_tests(std::rc::Rc::new(test_app("json.twl")), &[], None);
    results.extend(crate::testing::run_tests(
        std::rc::Rc::new(test_app("time.twl")),
        &[],
        None,
    ));
    assert_eq!(results.len(), 4);
    for r in results {
        assert!(r.failure.is_none(), "{}: {:?}", r.name, r.failure);
    }
}

#[test]
fn files_stay_in_the_apps_folder() {
    let dir = std::env::temp_dir().join(format!("twila-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for on_disk in [false, true] {
        let mut h = Headless::new(
            test_app("files.twl"),
            Box::new(MemoryStorage::default()),
            Vec::new(),
        );
        if on_disk {
            h.rt.files_dir = Some(dir.clone());
        }
        h.launch();
        h.tap("Save").unwrap();
        assert!(h.wait_for("note: buy twila", 2.0), "{}", h.dump());
        h.tap("Escape").unwrap();
        assert!(
            h.wait_for("isn't inside the app's folder", 2.0),
            "{}",
            h.dump()
        );
        h.tap("Missing").unwrap();
        assert!(
            h.wait_for("there's no file \"nope.txt\"", 2.0),
            "{}",
            h.dump()
        );
    }
    assert_eq!(
        std::fs::read_to_string(dir.join("notes/today.txt")).unwrap(),
        "buy twila"
    );
    assert!(!dir.join("../outside.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn theme_tokens_resolve_and_dark_mode_remounts() {
    let mut h = Headless::new(
        test_app("theme.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    let tree = h.dump();
    assert!(tree.contains("padding=20"), "{tree}");
    assert!(
        tree.contains("fontSize=30")
            && tree.contains("fontWeight=\"semibold\"")
            && tree.contains("italic=true"),
        "{tree}"
    );
    assert!(tree.contains("color=#0B6E4F"), "{tree}");
    // A button's style stays a style; the host colors it from the palette.
    assert!(tree.contains("style=.primary"), "{tree}");
    assert_eq!(h.rt.palette(), "brand #0B6E4F\nprimary #7B1FA2");
    h.rt.set_dark(true);
    h.sync();
    let ops = h.take_applied();
    assert!(
        ops.iter()
            .any(|o| matches!(o, twila_ui_proto::Op::Root { .. })),
        "dark mode sends a fresh tree"
    );
    assert!(h.dump().contains("color=#3DDC97"), "{}", h.dump());
    // One value means both modes.
    assert_eq!(h.rt.palette(), "brand #3DDC97\nprimary #7B1FA2");
}

#[test]
fn a_release_crash_shows_try_again_and_reports_where() {
    let mut h = Headless::new(
        test_app("crash.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.release = true;
    h.launch();
    h.tap("Add").unwrap();
    h.tap("Open").unwrap();
    h.tap("Try").unwrap();
    assert!(h.sees("tries 1"));
    h.tap("Pay").unwrap();
    // The screen is replaced by a friendly view; no message or trace.
    assert!(h.sees("Something went wrong"), "{}", h.dump());
    assert!(!h.dump().contains("card declined"), "{}", h.dump());
    // The report says which screen, what, and where in the source.
    let r = h.rt.crash_reports.join("\n");
    assert!(r.contains("crash on Pay: fail: card declined"), "{r}");
    assert!(r.contains("Pay.charge (main.twl:20)"), "{r}");
    // A screen below: the view offers to go back as well.
    assert!(h.sees("Go back"), "{}", h.dump());
    // Trying again starts that screen over; the screen below kept its state.
    h.tap("Try again").unwrap();
    assert!(h.sees("tries 0"), "{}", h.dump());
    h.rt.back();
    h.sync();
    assert!(h.sees("visits 1"), "{}", h.dump());
}

#[test]
fn a_crash_can_go_back_to_the_screen_below() {
    let mut h = Headless::new(
        test_app("crash.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.release = true;
    h.launch();
    h.tap("Add").unwrap();
    h.tap("Open").unwrap();
    h.tap("Pay").unwrap();
    h.tap("Go back").unwrap();
    assert!(h.sees("visits 1"), "{}", h.dump());
    assert!(h.rt.crash.is_none());
}

#[test]
fn a_dev_crash_shows_the_message_and_trace() {
    let mut h = Headless::new(
        test_app("crash.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Open").unwrap();
    h.tap("Pay").unwrap();
    let tree = h.dump();
    assert!(
        tree.contains("card declined") && tree.contains("Pay.charge (main.twl:20)"),
        "{tree}"
    );
}

fn plans() -> Headless {
    let mut h = Headless::new(
        test_app("plans.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h.take_applied();
    h
}

#[test]
fn a_change_sets_only_the_properties_that_read_it() {
    let mut h = plans();
    h.tap("Other").unwrap();
    let ops = h.take_applied();
    // `other` is read by one text: one property set, nothing rebuilt.
    assert_eq!(ops.len(), 1, "{ops:#?}");
    assert!(
        matches!(&ops[0], twila_ui_proto::Op::Set { name, value: Prop::Str(v), .. } if name == "value" && v == "other 1"),
        "{ops:#?}"
    );
    h.tap("Visit").unwrap();
    let ops = h.take_applied();
    assert_eq!(ops.len(), 1, "the subtitle reads app state: {ops:#?}");
}

#[test]
fn a_for_in_a_view_draws_each_item() {
    let mut h = plans();
    for name in ["Ama", "Kofi"] {
        h.set("Name", Prop::Str(name.into())).unwrap();
        h.tap("Save").unwrap();
    }
    assert!(
        h.sees("tag Ama of 2") && h.sees("tag Kofi of 2"),
        "{}",
        h.dump()
    );
    h.tap("Clear").unwrap();
    assert!(!h.sees("tag Ama"), "{}", h.dump());
}

#[test]
fn typing_updates_the_button_and_nothing_else() {
    let mut h = plans();
    h.set("Name", Prop::Str("Ama".into())).unwrap();
    let ops = h.take_applied();
    // The button turns on; the field already shows what was typed.
    assert_eq!(ops.len(), 1, "{ops:#?}");
    assert!(
        matches!(&ops[0], twila_ui_proto::Op::Set { name, value: Prop::Bool(true), .. } if name == "enabled"),
        "{ops:#?}"
    );
    h.set("Name", Prop::Str("Ama K".into())).unwrap();
    assert!(h.take_applied().is_empty(), "still enabled");
}

/// Any sequence of changes leaves the UI as a fresh render would draw it
/// (docs/06 §5): `check_plans` compares after every event.
#[test]
fn random_changes_match_a_fresh_render() {
    let buttons = ["Count", "Other", "Visit", "Mode", "Clear", "Save"];
    let mut seed: u64 = 0x5eed;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for _ in 0..5 {
        let mut h = plans();
        for _ in 0..60 {
            match next(4) {
                0 => {
                    let names = ["", "Kofi", "  ", "Esi"];
                    let _ = h.set("Name", Prop::Str(names[next(4) as usize].into()));
                }
                1 => {
                    // The badge: its own state, and its label from the screen.
                    let dump = h.dump();
                    if let Some(at) = dump.find("seen ") {
                        let label: String = dump[at..]
                            .chars()
                            .take_while(|c| *c != '"' && *c != '\n')
                            .collect();
                        let _ = h.tap(label.trim_end());
                    }
                }
                _ => {
                    let b = buttons[next(buttons.len() as u64) as usize];
                    let _ = h.tap(b);
                }
            }
            assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
        }
    }
}

#[test]
fn a_sleeping_task_needs_no_ticks_until_it_wakes() {
    let mut h = Headless::new(
        test_app("nav.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert_eq!(h.rt.wake_in(), None, "nothing waits");
    h.tap("Open").unwrap();
    h.tap("Wait").unwrap();
    assert_eq!(h.rt.wake_in(), Some(5.0));
    h.rt.advance(2.0);
    assert_eq!(h.rt.wake_in(), Some(3.0));
    h.rt.advance(3.0);
    assert_eq!(h.rt.wake_in(), None, "it woke and finished");
}

#[test]
fn views_that_read_the_clock_draw_again_each_minute() {
    let results = crate::testing::run_tests(
        std::rc::Rc::new(test_app("../../../twila-native-tests/cases/clock.twl")),
        &[],
        None,
    );
    assert_eq!(results.len(), 1);
    for r in results {
        assert!(r.failure.is_none(), "{}: {:?}", r.name, r.failure);
    }

    let mut h = Headless::new(
        test_app("../../../twila-native-tests/cases/clock.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    // Start at 10:00 local, so the hour skipped below never crosses
    // midnight into "yesterday".
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + twila_vm::value::utc_offset();
    h.rt.skip((10 * 3600 - now.rem_euclid(86400)).rem_euclid(86400) as f64);
    h.launch();
    assert!(h.dump().contains("Saved just now"), "{}", h.dump());
    // A minute's wake, not a frame's: the phone sleeps in between.
    assert_eq!(h.rt.wake_in(), Some(60.0));
    h.rt.skip(61.0);
    h.pass(61.0);
    h.sync();
    assert!(h.dump().contains("Saved 1 min ago"), "{}", h.dump());
    // Behind, nothing ticks; back on screen it draws for the time now.
    h.rt.lifecycle("background");
    assert_eq!(h.rt.wake_in(), None);
    h.rt.skip(3600.0);
    h.pass(3600.0);
    assert!(h.dump().contains("Saved 1 min ago"), "{}", h.dump());
    h.rt.lifecycle("resume");
    h.sync();
    assert!(h.dump().contains("Saved 1 h ago"), "{}", h.dump());
    assert_eq!(h.rt.wake_in(), Some(60.0));
}

#[test]
fn views_that_dont_read_the_clock_never_tick() {
    let mut h = Headless::new(
        test_app("nav.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert_eq!(h.rt.wake_in(), None);
    assert!(!h.rt.busy());
}

#[test]
fn views_app_tests_pass() {
    let results = crate::testing::run_tests(std::rc::Rc::new(test_app("views.twl")), &[], None);
    assert_eq!(results.len(), 2);
    for r in results {
        assert!(r.failure.is_none(), "{}: {:?}", r.name, r.failure);
    }
}

fn dodge() -> Headless {
    dodge_with(MemoryStorage::default())
}

fn dodge_with(storage: MemoryStorage) -> Headless {
    let mut h = Headless::new(module("dodge.twl"), Box::new(storage), Vec::new());
    h.rt.assets = Some(std::rc::Rc::new(twila_canvas::Folder(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/assets"),
    )));
    h.launch();
    h
}

/// Dodge's `Play`: the 360 x 640 game (the menu's banner is a game too).
fn dodge_play(h: &Headless) -> Option<twila_vm::InstanceId> {
    h.rt.games()
        .into_iter()
        .find(|g| h.rt.game(*g).is_some_and(|g| g.height == 640.0))
}

fn dodge_ship_x(h: &Headless) -> Option<f32> {
    let game = dodge_play(h)?;
    h.rt.scene(game)?.items.iter().find_map(|i| match i {
        twila_canvas::Item::Sprite { image, x, .. } if image.starts_with("ship") => Some(*x),
        _ => None,
    })
}

#[test]
fn dodge_plays_until_a_rock_hits() {
    let mut h = dodge();
    assert!(h.sees("Best: 0s"), "{}", h.dump());
    // The menu's banner is a game inside native UI.
    assert_eq!(h.rt.games().len(), 1);
    h.tap("Play").unwrap();
    h.pass(0.0);
    let game = dodge_play(&h).expect("Play is showing");
    let scene = h.rt.scene(game).unwrap().clone();
    assert_eq!((scene.width, scene.height), (360.0, 640.0));
    assert!(
        h.dump().contains("sprite ship.png at (180, 560) 40x48"),
        "{}",
        h.dump()
    );
    // Rocks fall every 0.6 s; one of them hits the ship in the end.
    assert!(h.wait_for("Game over", 120.0), "{}", h.dump());
    assert!(dodge_play(&h).is_none());
    assert!(h.sees("New record!"), "{}", h.dump());
    assert!(
        h.rt.log
            .iter()
            .any(|l| l == r#"native sound.play {"file":"crash.wav","volume":1.0}"#),
        "{:?}",
        h.rt.log
    );
    h.tap("Menu").unwrap();
    assert!(!h.sees("Best: 0s"), "{}", h.dump());
}

#[test]
fn dodge_tilt_moves_the_ship() {
    let mut h = dodge();
    h.tap("Play").unwrap();
    h.rt.set_tilt(1.0, 0.0);
    h.pass(0.5);
    // 400 units a second to the right, held at the edge (340).
    assert_eq!(dodge_ship_x(&h), Some(340.0));
}

#[test]
fn dodge_ship_heads_for_a_finger() {
    let mut h = dodge();
    h.tap("Play").unwrap();
    h.pass(0.0);
    let game = dodge_play(&h).unwrap();
    h.rt.game_touch(game, crate::game::Touch::Down, 1, 60.0, 400.0);
    h.pass(0.5);
    let x = dodge_ship_x(&h).unwrap();
    assert!((x - 60.0).abs() < 2.0, "ship at {x}");
    // Let go: no tilt, so it stays where it is.
    h.rt.game_touch(game, crate::game::Touch::Up, 1, 60.0, 400.0);
    h.pass(0.3);
    assert_eq!(dodge_ship_x(&h), Some(x));
}

#[test]
fn dodge_store_sells_a_ship_for_coins() {
    let mut storage = MemoryStorage::default();
    storage.0.insert("Dodge.coins".into(), r#"["i",12]"#.into());
    let mut h = dodge_with(storage);
    assert!(h.sees("Coins: 12"), "{}", h.dump());
    h.tap("Store").unwrap();
    assert!(h.sees("You have 12 coins"), "{}", h.dump());
    h.tap("Buy Gold").unwrap();
    assert!(h.sees("You have 2 coins"), "{}", h.dump());
    assert!(h.sees("Fly Dart"), "{}", h.dump());
    // Not enough for Ember: its button is off.
    let _ = h.tap("Buy Ember");
    assert!(h.sees("You have 2 coins"), "{}", h.dump());
    // The bought ship flies in the game, and stays bought after a restart.
    let saved = h.rt.storage_snapshot();
    let mut h = dodge_with(saved);
    h.tap("Play").unwrap();
    h.pass(0.0);
    assert!(h.dump().contains("sprite ship-gold.png"), "{}", h.dump());
}

/// `Canvas(G())` shows a game inside a screen's UI, with the view's own
/// size arguments. (The checker drops `game_`'s underscore, so the view
/// carries it as `game`; reading `game_` once showed nothing at all.)
#[test]
fn a_canvas_shows_a_game_inside_ui() {
    let src = "app A {\n  start M\n}\n\nscreen M {\n  view {\n    Column {\n      Text(\"hi\")\n      Canvas(G(), height: 100)\n    }\n  }\n}\n\ngame G {\n  canvas(width: 100, height: 50)\n  view {\n    Text(\"g\", at: (0, 0))\n  }\n}\n";
    let dir = std::env::temp_dir().join(format!("twila-canvas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("c.twl");
    std::fs::write(&path, src).unwrap();
    let c = twila_types::check_files(&[path]);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    assert_eq!(h.rt.games().len(), 1);
    let dump = h.dump();
    assert!(
        dump.contains("Canvas #") && dump.contains("gameHeight=50") && dump.contains("height=100"),
        "{dump}"
    );
    assert!(!dump.contains("game_"), "{dump}");
}

#[test]
fn game_ticks_are_fixed_steps() {
    let src = "game G {\n  canvas(width: 100, height: 100, tick: 30)\n  state n = 0\n  on tick(dt) {\n    n += 1\n  }\n  view {\n    Text(\"{n}\", at: (0, 0))\n  }\n}\n";
    let dir = std::env::temp_dir().join(format!("twila-game-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("g.twl");
    std::fs::write(&path, src).unwrap();
    let c = twila_types::check_files(&[path]);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    let g = h.rt.games()[0];
    // 1 s at 30 ticks a second, whatever the frame rate.
    for _ in 0..90 {
        h.rt.game_frame(g, 1.0 / 90.0);
    }
    assert_eq!(h.rt.game(g).unwrap().ticks, 30);
    // A long pause doesn't run hundreds of ticks at once.
    h.rt.game_frame(g, 10.0);
    assert_eq!(h.rt.game(g).unwrap().ticks, 35);
    h.sync();
    assert!(h.sees("35"), "{}", h.dump());
}

/// Dodge's first screen is called `Menu`, like the built-in view: hosts
/// and layout get it as `@Menu`, a plain container, and dumps say `Menu`.
#[test]
fn a_screen_named_like_a_view_is_a_container() {
    let h = dodge();
    let kinds: Vec<&str> = h.tree.nodes.values().map(|n| n.kind.as_str()).collect();
    assert!(kinds.contains(&"@Menu"), "{kinds:?}");
    assert!(!kinds.contains(&"Menu"), "{kinds:?}");
    assert!(h.dump().contains("  Menu #2 depth=1"), "{}", h.dump());
}

fn natives(mocks: &str, native: Option<Box<dyn crate::Native>>) -> Headless {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/natives.twl");
    let c = twila_types::check_files(&[path]);
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mocks = Mock::parse_list(mocks).unwrap();
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), mocks);
    h.rt.native = native;
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

#[test]
fn native_calls_are_mocked_or_empty() {
    let mut h = natives(
        r#"[{"native": "Wallet.balance", "result": 120},
            {"native": "Wallet.pay", "result": true, "delay": 1}]"#,
        None,
    );
    h.tap("Load").unwrap();
    assert!(h.sees("Balance 120"), "{}", h.dump());
    assert!(
        h.rt.log
            .iter()
            .any(|l| l == r#"native Wallet.balance {"account":"main"}"#)
    );
    h.tap("Pay").unwrap();
    assert!(h.sees("Paid: not yet"));
    h.pass(1.0);
    assert!(h.sees("Paid: yes"), "{}", h.dump());
    // Nothing answers `label`: it gives "" and says so once.
    h.tap("Label").unwrap();
    assert!(h.sees("Label "), "{}", h.dump());
    let warned = |h: &Headless| {
        h.rt.log
            .iter()
            .filter(|l| l.contains("nothing here answers Wallet.label"))
            .count()
    };
    h.tap("Label").unwrap();
    assert_eq!(warned(&h), 1);
    // Built-in modules just log in a preview, with their defaults.
    h.tap("Buzz").unwrap();
    assert!(
        h.rt.log
            .iter()
            .any(|l| l == r#"native haptics.impact {"style":"medium"}"#),
        "{:?}",
        h.rt.log
    );
}

/// A host's native code: answers `balance` at once, `pay` later.
struct Phone(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl crate::Native for Phone {
    fn call(&mut self, id: u64, module: &str, name: &str, args: &str) -> crate::NativeAnswer {
        self.0
            .borrow_mut()
            .push(format!("{id} {module}.{name} {args}"));
        match name {
            "balance" => crate::NativeAnswer::Now("75".into()),
            "pay" => crate::NativeAnswer::Later,
            _ => crate::NativeAnswer::Missing,
        }
    }
}

#[test]
fn native_code_answers_now_or_later() {
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = natives("[]", Some(Box::new(Phone(calls.clone()))));
    h.tap("Load").unwrap();
    assert!(h.sees("Balance 75"), "{}", h.dump());
    h.tap("Pay").unwrap();
    let id: u64 = {
        let c = calls.borrow();
        let last = c.last().unwrap();
        assert!(
            last.ends_with(r#"Wallet.pay {"to":"Ama","amount":5}"#),
            "{last}"
        );
        last.split(' ').next().unwrap().parse().unwrap()
    };
    // Waiting on native code doesn't need frames.
    assert!(h.rt.busy());
    assert_eq!(h.rt.wake_in(), None);
    h.rt.native_reply(id, "false");
    h.sync();
    assert!(h.sees("Paid: no"), "{}", h.dump());
    // A reply of the wrong shape crashes the task, with what was wrong.
    h.tap("Pay").unwrap();
    let id = id + 1;
    h.rt.native_reply(id, "\"maybe\"");
    assert!(
        h.rt.crash
            .as_ref()
            .is_some_and(|c| c.to_string().contains("wrong shape")),
        "{:?}",
        h.rt.crash
    );
}

#[test]
fn a_native_view_sends_events() {
    let mut h = natives("[]", None);
    let node = h
        .tree
        .nodes
        .iter()
        .find(|(_, n)| n.kind == "+Stars")
        .map(|(id, _)| *id)
        .expect("the native view is mounted");
    assert!(h.dump().contains("  Stars #"), "{}", h.dump());
    assert_eq!(
        h.tree.nodes[&node].props.get("count"),
        Some(&Prop::Num(5.0))
    );
    // A computed list crosses as JSON, first and after a change.
    assert_eq!(
        h.tree.nodes[&node].props.get("marks"),
        Some(&Prop::Str("[0,0]".into()))
    );
    h.rt.native_event(node, "onPick", "[4]").unwrap();
    h.sync();
    assert!(h.sees("Picked 4"), "{}", h.dump());
    assert_eq!(
        h.tree.nodes[&node].props.get("marks"),
        Some(&Prop::Str("[0,4]".into()))
    );
    assert!(h.rt.native_event(node, "onNope", "[]").is_err());
    assert!(h.rt.native_event(node, "onPick", "[\"x\"]").is_err());
}

fn viewargs() -> Headless {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/viewargs.twl");
    let c = twila_types::check_files(&[path]);
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

#[test]
fn view_args_reach_the_host() {
    let h = viewargs();
    let d = h.dump();
    for want in [
        r#"Screen #"#,
        r#"search="""#,
        r#"style=.segmented"#,
        r#"axis=.horizontal paging=true"#,
        r#"keyboard=.decimal"#,
        r#"keyboard=.number"#,
        r#"secure=true"#,
        r#"refreshable=true"#,
        r#"swipeable=true"#,
    ] {
        assert!(d.contains(want), "missing {want} in\n{d}");
    }
}

#[test]
fn a_list_refreshes_when_pulled() {
    let mut h = viewargs();
    h.take_applied();
    h.refresh().unwrap();
    // Still loading: the host keeps its spinner.
    assert!(h.sees("Loaded 0 times"));
    assert!(
        !h.take_applied()
            .iter()
            .any(|op| matches!(op, twila_ui_proto::Op::Set { name, .. } if name == "refreshing"))
    );
    h.pass(1.0);
    assert!(h.sees("Loaded 1 times"), "{}", h.dump());
    let ops = h.take_applied();
    assert!(
        ops.iter()
            .any(|op| matches!(op, twila_ui_proto::Op::Set { name, value: Prop::Bool(false), .. } if name == "refreshing")),
        "{ops:?}"
    );
}

#[test]
fn rows_swipe_to_their_actions() {
    let mut h = viewargs();
    let (list, i) = h.screen().row("Kofi").unwrap();
    assert_eq!(i, 1);
    assert_eq!(
        h.rt.row_actions(list, i).unwrap(),
        vec![
            ("Star".into(), "standard".into()),
            ("Delete".into(), "destructive".into())
        ]
    );
    h.swipe("Kofi", "Star").unwrap();
    assert!(h.sees("★ Kofi"), "{}", h.dump());
    h.swipe("★ Kofi", "Delete").unwrap();
    assert!(!h.sees("Kofi"), "{}", h.dump());
    assert!(h.sees("Ama") && h.sees("Esi"));
    let e = h.swipe("Ama", "Archive").unwrap_err();
    assert!(
        e.contains(r#"shows "Star", "Delete", not "Archive""#),
        "{e}"
    );
}

#[test]
fn a_row_under_section_titles_swipes_to_its_own_actions() {
    let mut h = inline(
        r#"
type Note {
  id: Id = Id.new()
  title: String
  pinned: Bool = false
}

app Notes {
  state notes = [Note(title: "Gate code", pinned: true), Note(title: "Plumber"), Note(title: "Bikes")]
  view {
    List(notes, sections: { if it.pinned { "Pinned" } else { "Notes" } }, swipeActions: { n in
      Button("Delete", style: .destructive) { notes = notes.filter { it.id != n.id } }
    }) { n in
      Text(n.title)
    }
  }
}
"#,
    );
    let (_, i) = h.screen().row("Bikes").unwrap();
    assert_eq!(i, 2, "{}", h.dump());
    h.swipe("Bikes", "Delete").unwrap();
    assert!(!h.sees("Bikes"), "{}", h.dump());
    assert!(h.sees("Plumber") && h.sees("Gate code"));
}

#[test]
fn search_and_segments_are_bindings() {
    let mut h = viewargs();
    // The field shows "Search" on every host: that's how a test names it.
    h.set("Search", Prop::Str("es".into())).unwrap();
    assert!(h.sees("1 match"), "{}", h.dump());
    h.set("Period", Prop::Str("Year".into())).unwrap();
    assert!(h.sees("Showing Year"), "{}", h.dump());
}

/// On a phone, a tap waits for its target: the screen there lags the
/// runtime by a frame or more. A crash isn't retried.
#[test]
fn a_phone_action_waits_for_its_target() {
    struct Late {
        misses: usize,
        taps: usize,
    }
    impl crate::testing::Device for Late {
        fn drive(&mut self, args: &[&str]) -> Result<String, String> {
            match args {
                ["tap", _] => {
                    self.taps += 1;
                    if self.misses > 0 {
                        self.misses -= 1;
                        Err("nothing shows \"Tap me\"".into())
                    } else {
                        Ok("tapped".into())
                    }
                }
                _ => Ok(String::new()),
            }
        }
    }
    let m = std::rc::Rc::new(module("counter.twl"));
    let mut d = Late { misses: 3, taps: 0 };
    let r = crate::testing::run_tests_on(m.clone(), &mut d, None);
    assert!(r[0].failure.is_none(), "{:?}", r[0].failure);
    assert_eq!(d.taps, 3 + 3, "three misses, then each tap once");

    struct Crashed(usize);
    impl crate::testing::Device for Crashed {
        fn drive(&mut self, args: &[&str]) -> Result<String, String> {
            if args[0] == "tap" {
                self.0 += 1;
                return Err("the app crashed: boom".into());
            }
            Ok(String::new())
        }
    }
    let mut d = Crashed(0);
    let r = crate::testing::run_tests_on(m, &mut d, None);
    assert!(r[0].failure.is_some());
    assert_eq!(d.0, 1, "a crash isn't tried again");
}

#[test]
fn a_screen_hands_a_value_back_to_await_go() {
    let src = r#"type Payee {
  name: String
}

screen Main {
  state chosen = "nobody"
  view {
    Screen(title: "Main") {
      Text("to {chosen}")
      Button("Choose") {
        let p = await go PickPayee() as .sheet
        chosen = p?.name ?? "nobody yet"
      }
    }
  }
}

screen PickPayee returns Payee {
  view {
    Screen(title: "Payees") {
      Button("Ama") { back with Payee(name: "Ama") }
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Choose").unwrap();
    assert!(h.dump().contains("Payees"), "{}", h.dump());
    // Waiting on the person isn't work in progress.
    assert!(!h.rt.busy());
    h.tap("Ama").unwrap();
    assert!(h.dump().contains("to Ama"), "{}", h.dump());
    // Backing out instead gives `none`.
    h.tap("Choose").unwrap();
    h.rt.back();
    h.sync();
    assert!(h.dump().contains("to nobody yet"), "{}", h.dump());
}

#[test]
fn leaving_a_half_filled_screen_asks_first() {
    let src = r#"screen Main {
  view {
    Screen(title: "Main") {
      Button("New payment") { go NewPayment() }
    }
  }
}

screen NewPayment {
  state amount = ""
  view {
    Screen(title: "New payment", confirmLeave: if amount.isEmpty { none } else { "Discard this payment?" }) {
      TextField("Amount", text: $amount)
      Button("Done") { back }
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("New payment").unwrap();
    // Nothing typed: back just goes.
    h.rt.back();
    h.sync();
    assert!(h.sees("New payment") && !h.sees("Amount"), "{}", h.dump());
    h.tap("New payment").unwrap();
    h.set("Amount", Prop::Str("50".into()))
        .unwrap_or_else(|e| panic!("{e}\n{}", h.dump()));
    h.rt.back();
    h.sync();
    assert!(h.sees("Discard this payment?"), "{}", h.dump());
    h.tap("Keep editing").unwrap();
    assert!(
        h.sees("Amount") && !h.sees("Discard this payment?"),
        "{}",
        h.dump()
    );
    h.rt.back();
    h.sync();
    h.tap("Discard").unwrap();
    assert!(!h.sees("Amount"), "{}", h.dump());
    // A `back` in code doesn't ask.
    h.tap("New payment").unwrap();
    h.set("Amount", Prop::Str("50".into())).unwrap();
    h.tap("Done").unwrap();
    assert!(!h.sees("Amount") && !h.sees("Discard"), "{}", h.dump());
}

#[test]
fn animate_heads_the_update_it_makes() {
    let src = r#"
screen Main {
  state open = false
  view {
    Screen(title: "Animate") {
      Button("Spring") {
        animate(.spring, duration: 0.5) { open = !open }
      }
      Button("Plain") { open = !open }
      if open {
        Text("Hello", transition: .scale)
      }
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.take_applied();
    h.tap("Spring").unwrap();
    let ops = h.take_applied();
    assert_eq!(
        ops.first(),
        Some(&twila_ui_proto::Op::Animate {
            curve: "spring".into(),
            duration: 0.5
        }),
        "{ops:?}"
    );
    assert!(h.sees("Hello"));
    assert!(h.dump().contains("transition=.scale"), "{}", h.dump());
    h.tap("Plain").unwrap();
    let ops = h.take_applied();
    assert!(
        !ops.iter()
            .any(|o| matches!(o, twila_ui_proto::Op::Animate { .. })),
        "{ops:?}"
    );
}

/// docs/06 §2: animations run on the platform's animation system, with no
/// VM work per frame. Each kind (an `animate` block, a `transition:`, a
/// screen pushed with a shared view, a Lottie) sends the host one update;
/// then a second of frames passes with no program code run, no update and
/// nothing to wake the runtime for.
#[test]
fn animations_cost_no_vm_work_per_frame() {
    let src = r#"
screen Main {
  state open = false
  view {
    Screen(title: "Cards") {
      Column(shared: "card 1", radius: 16) {
        Text("Visa")
      }
      Button("Spring") {
        animate(.spring) { open = !open }
      }
      Button("Open") { go Detail() }
      if open {
        Text("Hello", transition: .scale)
      }
      Lottie("spin.json", loops: true)
    }
  }
}

screen Detail {
  view {
    Screen(title: "Card") {
      Column(shared: "card 1", radius: 24) {
        Text("Visa card")
      }
      Lottie("done.json")
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    for (f, _) in c.user_files() {
        assert!(c.diagnostics(f).is_empty(), "{:?}", c.diagnostics(f));
    }
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    // A second of frames at 60 Hz: the runtime is asked for nothing.
    let still = |h: &mut Headless, what: &str| {
        h.take_applied();
        assert_eq!(
            h.rt.wake_in(),
            None,
            "{what}: the host would wake the runtime"
        );
        let work = h.rt.work();
        for _ in 0..60 {
            h.rt.advance(1.0 / 60.0);
            h.sync();
        }
        assert_eq!(
            h.rt.work(),
            work,
            "{what}: program code ran while it played"
        );
        assert!(
            h.take_applied().is_empty(),
            "{what}: updates while it played"
        );
    };
    still(&mut h, "a Lottie looping");
    let before = h.rt.work();
    h.tap("Spring").unwrap();
    assert!(h.rt.work() > before, "the tap's handler counts as work");
    assert!(h.sees("Hello"));
    still(&mut h, "animate { } and transition:");
    // Both ends of the shared view reach the host, by name.
    assert!(h.dump().contains(r#"shared="card 1""#), "{}", h.dump());
    h.tap("Open").unwrap();
    assert!(h.sees("Visa card"));
    assert!(h.dump().contains(r#"shared="card 1""#), "{}", h.dump());
    still(&mut h, "a push with a shared view");
    h.back().unwrap();
    still(&mut h, "back with a shared view");
}

#[test]
fn gestures_reach_a_components_handlers() {
    let src = r#"
component Card(label: String) {
  state log = ""
  state y = 0.0
  state size = 1.0
  on doubleTap { log = "double" }
  on longPress { log = "held" }
  on swipe(dir) {
    log = match dir {
      .left => "went left"
      .right => "went right"
      _ => "went {dir}"
    }
  }
  on drag(d) { y = d.translation.y }
  on dragEnd(d) { log = "let go at {y} moving {d.velocity.y}" }
  on pinch(p) { size = p.scale }

  view {
    Column {
      Text(label)
      Text(log)
      Text("size {size}")
    }
  }
}

screen Main {
  view {
    Screen(title: "Gestures") {
      Card(label: "Card")
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(
        h.dump()
            .contains("gestures=\"doubleTap longPress swipe drag dragEnd pinch\""),
        "{}",
        h.dump()
    );
    h.gesture("Card", "doubleTap", &[]).unwrap();
    assert!(h.sees("double"), "{}", h.dump());
    h.gesture("Card", "longPress", &[]).unwrap();
    assert!(h.sees("held"));
    h.gesture("Card", "swipe", &["right"]).unwrap();
    assert!(h.sees("went right"));
    h.gesture("Card", "drag", &["0", "120"]).unwrap();
    assert!(h.sees("let go at 120 moving 480"), "{}", h.dump());
    h.gesture("Card", "pinch", &["2"]).unwrap();
    assert!(h.sees("size 2"), "{}", h.dump());
    let e = h.gesture("Gestures", "longPress", &[]).unwrap_err();
    assert!(e.contains("nothing with `on longPress`"), "{e}");
}

#[test]
fn a_menu_shows_only_when_held_and_runs_its_buttons() {
    let src = r#"
screen Main {
  state note = "none"
  view {
    Screen(title: "Menus") {
      Row(gap: 8, menu: {
        Button("Copy") { note = "copied" }
        Button("Delete", style: .destructive) { note = "deleted" }
      }) {
        Text("Rent")
        Text("GHS 1,200")
      }
      Text(note)
    }
  }
}

app Demo {
  start Main()
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(!h.sees("Copy"), "{}", h.dump());
    assert!(h.tap("Copy").is_err());
    let tree = h.dump();
    let menu = tree.find("ContextMenu").expect("a ContextMenu node");
    assert!(
        menu > tree.find("GHS 1,200").unwrap(),
        "the menu comes last: {tree}"
    );
    h.menu("Rent", "Delete").unwrap();
    assert!(h.sees("deleted"));
    h.menu("1,200", "Copy").unwrap();
    assert!(h.sees("copied"));
    let e = h.menu("Rent", "Share").unwrap_err();
    assert!(e.contains("\"Copy\", \"Delete\""), "{e}");
    let e = h.menu("copied", "Copy").unwrap_err();
    assert!(e.contains("nothing with a `menu:`"), "{e}");
}

#[test]
fn back_returns_to_the_apps_own_view() {
    let src = r#"
screen Detail {
  view {
    Screen(title: "Detail") {
      Text("Here")
    }
  }
}

app Demo {
  view {
    Screen(title: "Home") {
      Button("Open") { go Detail() }
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Open").unwrap();
    assert!(h.sees("Here"));
    h.back().unwrap();
    assert!(h.sees("Open"), "{}", h.dump());
    assert!(!h.sees("Here"));
}

#[test]
fn a_menu_on_a_text_in_a_for_survives_deleting_it() {
    let src = r#"
app Notes {
  state notes = ["Rent", "Milk"]

  view {
    Column(gap: 8) {
      for n in notes {
        Text(n, menu: {
          Button("Delete", style: .destructive) { notes = notes.filter { it != n } }
        })
      }
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.menu("Milk", "Delete").unwrap();
    assert!(!h.sees("Milk"));
    h.menu("Rent", "Delete").unwrap();
    assert!(!h.sees("Rent"));
}

#[test]
fn a_toast_shows_over_the_screen_then_goes() {
    let src = r#"
app Notes {
  state saved = false

  view {
    Column {
      Button("Save") {
        saved = true
        toast("Saved")
      }
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Save").unwrap();
    assert!(h.sees("Saved"), "{}", h.dump());
    // The host wakes for it to go.
    assert!(h.rt.wake_in().is_some_and(|s| s > 1.0));
    h.pass(1.0);
    assert!(h.sees("Saved"));
    h.pass(2.0);
    assert!(!h.sees("Saved"), "{}", h.dump());
    assert!(!h.rt.busy());
}

#[test]
fn a_range_reaches_the_host_as_its_ends() {
    let src = r#"
app Party {
  state guests = 2
  state volume = 0.5

  view {
    Column {
      Stepper("Guests: {guests}", value: $guests, range: 1..<9)
      Slider(value: $volume, range: 0..10)
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    let tree = h.dump();
    assert!(
        tree.contains("Stepper #4 label=\"Guests: 2\" max=8 min=1"),
        "{tree}"
    );
    assert!(tree.contains("max=10 min=0"), "{tree}");
    h.set("Guests", Prop::Str("5".into())).unwrap();
    assert!(h.sees("Guests: 5"), "{}", h.dump());
    assert!(h.set("Guests", Prop::Str("five".into())).is_err());
}

#[test]
fn a_sectioned_list_titles_each_run_of_rows() {
    let src = r#"
type Pay {
  who: String
  month: String
}

app Bank {
  state pays = [Pay(who: "Ama", month: "August"), Pay(who: "Kofi", month: "July"), Pay(who: "Esi", month: "July")]

  view {
    List(pays, sections: { it.month }) { p in
      Text(p.who)
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let program = || twila_vm::bytecode::compile(twila_mir::lower(&c));

    // A native list is told where each section starts.
    let mut rt = crate::Runtime::new(program(), Box::new(MemoryStorage::default()));
    rt.virtual_lists = true;
    rt.launch(None);
    let mut tree = twila_ui_proto::Tree::default();
    tree.apply_all(&rt.take_ops()).unwrap();
    let list = tree
        .walk()
        .into_iter()
        .find(|id| tree.nodes[id].kind == "List")
        .unwrap();
    assert_eq!(
        tree.nodes[&list].props["sections"],
        Prop::Str("0\tAugust\n1\tJuly".into())
    );

    // Elsewhere each title sits above its first row.
    let mut h = Headless::new(program(), Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    let d = h.dump();
    let at = |s: &str| d.find(s).unwrap_or_else(|| panic!("no {s} in {d}"));
    assert!(
        at("August") < at("Ama") && at("Ama") < at("July") && at("July") < at("Kofi"),
        "{d}"
    );
    assert_eq!(d.matches("July").count(), 1, "{d}");
}

#[test]
fn a_test_finds_a_picture_by_its_description() {
    let src = r#"
app Photos {
  view {
    Column {
      Image("https://example.com/ama.jpg", description: "Ama's photo", fit: .contain, width: 80, height: 80)
      Image("pattern.png", width: 80, height: 80)
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(h.sees("Ama's photo"), "{}", h.dump());
    let d = h.dump();
    assert!(d.contains("fit=.contain"), "{d}");
}

#[test]
fn a_mask_shapes_what_is_typed() {
    use crate::masked;
    assert_eq!(masked("### ### ####", "0245550134"), "024 555 0134");
    assert_eq!(masked("### ### ####", "024 555 0134"), "024 555 0134");
    assert_eq!(masked("### ### ####", "0245"), "024 5");
    // Nothing waits after the last character typed.
    assert_eq!(masked("### ### ####", "024"), "024");
    assert_eq!(masked("### ### ####", "02a4-5"), "024 5");
    assert_eq!(
        masked("#### #### #### ####", "4111111111111111999"),
        "4111 1111 1111 1111"
    );
    assert_eq!(masked("AA-####", "gh1234"), "gh-1234");
    assert_eq!(masked("##/##", "1225"), "12/25");
}

#[test]
fn a_screen_reader_hears_what_each_view_says() {
    let src = r#"
component Shortcut(title: String, icon: String) {
  view {
    Column {
      Icon(icon)
      Text(title)
    }
  }
  on tap {}
}

component Trash {
  view {
    Icon("trash")
  }
  on tap {}
}

app Bank {
  state pin = ""

  view {
    Screen(title: "Home") {
      Column {
        Text("Accounts", style: .headline)
        Row(says: "Balance, GHS 40.00") {
          Text("Balance")
          Text("GHS 40.00")
        }
        Shortcut(title: "Send", icon: "arrow.up")
        Trash(says: "Delete", hint: "Removes the card")
        Icon("sparkles", role: .decoration)
        Text("Offers", role: .header)
        TextField("PIN", text: $pin, secure: true, error: "Your PIN has 4 digits.")
        Button("Sign in", enabled: false) {}
      }
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let program = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(program, Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    assert_eq!(
        h.spoken(),
        [
            "Home, heading",
            "Accounts, heading",
            "Balance, GHS 40.00",
            "Send, button",
            "Delete, button, Removes the card",
            "Offers, heading",
            "PIN, secure text field, Your PIN has 4 digits.",
            "Sign in, button, dimmed",
        ]
    );
}

/// `Tabs(stacks: true)` (ADR-020): each tab keeps its own stack, under
/// the tab bar; a modal or sheet still covers the bar.
const TAB_STACKS: &str = r#"screen Main {
  view {
    Tabs(selection: $app.tab, stacks: true) {
      Tab("Home", icon: "house") {
        Screen(title: "Home") {
          Button("Open txn") { go Txn(name: "Coffee") }
          Button("Open sheet") { go Txn(name: "Sheet") as .sheet }
        }
      }
      Tab("Cards", icon: "creditcard") {
        Screen(title: "Cards") {
          Button("Open card") { go Card(n: 1) }
        }
      }
    }
  }
}

screen Txn(name: String) {
  state note = ""
  view {
    Screen(title: "Txn {name}") {
      Text("note: {note}")
      TextField("Note", text: $note)
      Button("More") { go Txn(name: "{name}+") }
      Button("Done") { back }
    }
  }
}

screen Card(n: Int) {
  view {
    Screen(title: "Card {n}", confirmLeave: if n == 2 { "Leave card?" } else { none }) {
      Button("Next card") { go Card(n: n + 1) }
      Button("Pick") {
        let p = await go Pick()
        app.picked = p ?? "nobody"
      }
      Text("picked {app.picked}")
    }
  }
}

screen Pick returns String {
  view {
    Screen(title: "Pick one") {
      Button("Ama") { back with "Ama" }
    }
  }
}

app Demo {
  state tab = 0
  state picked = ""
  start Main()

  on open(link) {
    tab = 1
    go Card(n: 7)
  }
}
"#;

fn tab_stacks(src: &str) -> Headless {
    let c = twila_types::check_single(src);
    let errors: Vec<String> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h
}

fn map_app() -> Headless {
    let src = r#"
app Branches {
  state center = Location(latitude: 5.6, longitude: -0.19)
  state picked = ""
  let pins = [
    Pin("Osu", location: Location(latitude: 5.556, longitude: -0.182), subtitle: "Oxford Street"),
    Pin("Airport", location: Location(latitude: 5.605, longitude: -0.171)),
  ]

  view {
    Column {
      Text("Picked {picked}")
      Text("At {center.latitude}, {center.longitude}")
      Map(center: $center, zoom: 12, pins: pins, pick: { pin in
        picked = pin.title
        center = pin.location
      })
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h
}

#[test]
fn a_screen_pushed_in_a_tab_keeps_the_tab_bar() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Open txn").unwrap();
    assert!(h.sees("Txn Coffee"), "{}", h.dump());
    assert_eq!(h.rt.depth(), 2);
    assert_eq!(h.rt.tab_stacks(), (0, vec![(0, 1)]));
    // The bar shows; the tab's own content is under the detail.
    assert!(h.screen().tap_target("Cards").is_ok(), "{}", h.dump());
    assert!(!h.sees("Open txn"), "{}", h.dump());
    let spoken = h.spoken();
    assert!(spoken.contains(&"Cards, tab".to_string()), "{spoken:?}");
    // The stack node says which tab it's on.
    let app = h.tree.root.unwrap();
    let detail = h.tree.nodes[&app].children[1];
    assert_eq!(
        h.tree.nodes[&detail].props.get("tab"),
        Some(&Prop::Num(0.0))
    );
    assert_eq!(
        h.tree.nodes[&detail].props.get("depth"),
        Some(&Prop::Num(2.0))
    );
    h.back().unwrap();
    assert!(h.sees("Open txn"));
    assert_eq!(h.rt.depth(), 1);
}

#[test]
fn each_tab_keeps_its_own_stack() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Open txn").unwrap();
    h.set("Note", Prop::Str("for Ama".into())).unwrap();
    h.tap("Cards").unwrap();
    assert!(h.sees("Open card"), "{}", h.dump());
    assert!(!h.sees("Txn Coffee"), "{}", h.dump());
    assert_eq!(h.rt.depth(), 1);
    h.tap("Open card").unwrap();
    h.tap("Next card").unwrap();
    assert!(h.sees("Card 2"));
    assert_eq!(h.rt.tab_stacks(), (1, vec![(0, 1), (1, 2)]));
    // Back on Home: the detail, as it was.
    h.tap("Home").unwrap();
    assert!(h.sees("note: for Ama"), "{}", h.dump());
    assert_eq!(h.rt.depth(), 2);
    // `back` works on the tab showing.
    h.back().unwrap();
    assert!(h.sees("Open txn"));
    h.tap("Cards").unwrap();
    assert!(h.sees("Card 2"), "{}", h.dump());
    assert_eq!(h.rt.depth(), 3);
}

#[test]
fn tapping_the_tab_showing_pops_its_stack() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Open txn").unwrap();
    h.tap("More").unwrap();
    assert!(h.sees("Txn Coffee+"));
    h.tap("Home").unwrap();
    assert!(h.sees("Open txn"), "{}", h.dump());
    assert_eq!(h.rt.depth(), 1);
    // At the first screen already: nothing more happens.
    h.tap("Home").unwrap();
    assert!(h.sees("Open txn"));
}

#[test]
fn popping_a_tab_asks_a_guarded_screen_first() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Cards").unwrap();
    h.tap("Open card").unwrap();
    h.tap("Next card").unwrap();
    h.tap("Cards").unwrap();
    assert!(h.sees("Leave card?"), "{}", h.dump());
    h.tap("Discard").unwrap();
    assert!(h.sees("Open card"), "{}", h.dump());
    assert_eq!(h.rt.depth(), 1);
}

#[test]
fn a_sheet_covers_the_tab_bar() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Open sheet").unwrap();
    assert!(h.sees("Txn Sheet"));
    assert!(!h.spoken().contains(&"Cards, tab".to_string()));
    assert!(h.tap("Cards").is_err());
    // Pushed from the sheet: over it, not in the tab.
    h.tap("More").unwrap();
    assert!(h.sees("Txn Sheet+"));
    assert_eq!(h.rt.tab_stacks(), (0, vec![]));
    h.back().unwrap();
    h.back().unwrap();
    assert!(h.sees("Open txn"));
}

#[test]
fn code_and_links_switch_tab_with_its_stack() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Open txn").unwrap();
    // `tab = 1` then `go Card(n: 7)`: the card opens on Cards.
    h.open("demo://card").unwrap();
    assert!(h.sees("Card 7"), "{}", h.dump());
    assert_eq!(h.rt.tab_stacks(), (1, vec![(0, 1), (1, 1)]));
    h.back().unwrap();
    assert!(h.sees("Open card"), "{}", h.dump());
    h.tap("Home").unwrap();
    assert!(h.sees("Txn Coffee"), "{}", h.dump());
}

#[test]
fn await_go_and_back_with_work_inside_a_tab() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Cards").unwrap();
    h.tap("Open card").unwrap();
    h.tap("Pick").unwrap();
    assert!(h.sees("Pick one"));
    assert_eq!(h.rt.tab_stacks(), (1, vec![(1, 2)]));
    h.tap("Ama").unwrap();
    assert!(h.sees("picked Ama"), "{}", h.dump());
    // Backed out: `none`.
    h.tap("Pick").unwrap();
    h.back().unwrap();
    assert!(h.sees("picked nobody"), "{}", h.dump());
}

#[test]
fn hot_reload_keeps_each_tabs_stack() {
    let mut h = tab_stacks(TAB_STACKS);
    h.tap("Open txn").unwrap();
    h.set("Note", Prop::Str("kept".into())).unwrap();
    h.tap("Cards").unwrap();
    h.tap("Open card").unwrap();
    let c = twila_types::check_single(&TAB_STACKS.replace("Next card", "Another card"));
    h.reload(twila_vm::bytecode::compile(twila_mir::lower(&c)));
    assert!(h.sees("Another card"), "{}", h.dump());
    assert_eq!(h.rt.tab_stacks(), (1, vec![(0, 1), (1, 1)]));
    h.tap("Home").unwrap();
    assert!(h.sees("note: kept"), "{}", h.dump());
}

#[test]
fn without_stacks_a_pushed_screen_covers_the_bar() {
    let mut h = tab_stacks(&TAB_STACKS.replace(", stacks: true", ""));
    h.tap("Open txn").unwrap();
    assert!(h.screen().tap_target("Cards").is_err(), "{}", h.dump());
    assert!(!h.dump().contains("tab="), "{}", h.dump());
    assert_eq!(h.rt.tab_stacks(), (0, vec![]));
}

fn map_node(h: &Headless) -> twila_ui_proto::NodeId {
    h.tree
        .nodes
        .iter()
        .find(|(_, n)| n.kind == "Map")
        .map(|(id, _)| *id)
        .expect("the map is mounted")
}

#[test]
fn a_map_sends_its_center_and_pins() {
    let h = map_app();
    let n = &h.tree.nodes[&map_node(&h)];
    assert_eq!(n.props.get("latitude"), Some(&Prop::Num(5.6)));
    assert_eq!(n.props.get("longitude"), Some(&Prop::Num(-0.19)));
    assert_eq!(n.props.get("zoom"), Some(&Prop::Num(12.0)));
    assert_eq!(n.props.get("picks"), Some(&Prop::Bool(true)));
    assert_eq!(
        n.props.get("pins"),
        Some(&Prop::Str(
            "5.556\t-0.182\tOsu\tOxford Street\n5.605\t-0.171\tAirport\t".into()
        ))
    );
    // Tests and screen readers find pins by their titles.
    assert!(h.sees("Airport"), "{}", h.dump());
    let said = h.spoken();
    assert!(
        said.contains(&"Osu, Oxford Street, button".to_string()),
        "{said:?}"
    );
}

#[test]
fn tapping_a_pin_runs_pick_and_moves_the_map() {
    let mut h = map_app();
    h.tap("Airport").unwrap();
    assert!(h.sees("Picked Airport"), "{}", h.dump());
    assert!(h.sees("At 5.605, -0.171"), "{}", h.dump());
    let n = &h.tree.nodes[&map_node(&h)];
    assert_eq!(n.props.get("latitude"), Some(&Prop::Num(5.605)));
}

#[test]
fn panning_a_map_moves_its_center() {
    let mut h = map_app();
    let id = map_node(&h);
    h.take_applied();
    h.rt.native_event(id, "move", "[5.7, -0.2]").unwrap();
    h.sync();
    assert!(h.sees("At 5.7, -0.2"), "{}", h.dump());
    // The host is there already: the text changes, the map's center
    // doesn't go back to it.
    let ops = h.take_applied();
    let set = |n: &str| {
        ops.iter()
            .any(|op| matches!(op, twila_ui_proto::Op::Set { name, .. } if name == n))
    };
    assert!(set("value") && !set("latitude"), "{ops:?}");
    assert!(h.rt.native_event(id, "pick", "[9]").is_err());
    assert!(h.rt.native_event(id, "fly", "[]").is_err());
}

#[test]
fn a_map_shows_new_pins_when_its_list_changes() {
    let src = r#"
app Branches {
  state center = Location(latitude: 5.6, longitude: -0.19)
  state open = false
  derived pins: List<Pin> = if open { [Pin("Osu", location: center)] } else { [] }

  view {
    Column {
      Button("Show") { open = true }
      Map(center: $center, pins: pins)
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(!h.sees("Osu"), "{}", h.dump());
    h.tap("Show").unwrap();
    assert!(h.sees("Osu"), "{}", h.dump());
    // Without `pick:`, a pin shows but can't be tapped.
    assert!(h.tap("Osu").unwrap_err().contains("no `pick:`"));
}

fn vault(storage: MemoryStorage, native: Option<Box<dyn crate::Native>>) -> Headless {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/secure.twl");
    let c = twila_types::check_files(&[path]);
    let problems: Vec<_> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(storage), Vec::new());
    h.rt.native = native;
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

/// A phone's keystore: `secure.get` / `secure.set`, kept across launches.
struct Keystore(std::rc::Rc<std::cell::RefCell<std::collections::BTreeMap<String, String>>>);

impl crate::Native for Keystore {
    fn call(&mut self, _: u64, module: &str, name: &str, args: &str) -> crate::NativeAnswer {
        let Some(twila_vm::Value::Map(m)) = twila_vm::json::parse(args) else {
            return crate::NativeAnswer::Missing;
        };
        let get = |k: &str| {
            m.iter()
                .find(|(n, _)| n.as_str() == Some(k))
                .map(|(_, v)| v.clone())
        };
        let key = get("key").and_then(|v| v.as_str().map(String::from));
        match (module, name, key) {
            ("secure", "get", Some(key)) => {
                crate::NativeAnswer::Now(match self.0.borrow().get(&key) {
                    Some(v) => twila_vm::json::quote(v),
                    None => "null".into(),
                })
            }
            ("secure", "set", Some(key)) => {
                match get("value").and_then(|v| v.as_str().map(String::from)) {
                    Some(v) => self.0.borrow_mut().insert(key, v),
                    None => self.0.borrow_mut().remove(&key),
                };
                crate::NativeAnswer::Now("true".into())
            }
            _ => crate::NativeAnswer::Missing,
        }
    }
}

#[test]
fn secure_state_lives_in_the_keystore_not_with_stored_state() {
    let keys = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
    let mut h = vault(
        MemoryStorage::default(),
        Some(Box::new(Keystore(keys.clone()))),
    );
    assert!(h.sees("Token none"), "{}", h.dump());
    h.tap("Save").unwrap();
    assert!(h.sees("Token t-42"), "{}", h.dump());
    assert_eq!(
        keys.borrow().get("Vault.token").map(String::as_str),
        Some("\"t-42\"")
    );
    // Plain stored state has the visit, not the token.
    let saved = h.rt.storage_snapshot();
    assert!(saved.0.contains_key("Vault.visits"), "{:?}", saved.0);
    assert!(!saved.0.contains_key("Vault.token"), "{:?}", saved.0);
    // The secret never reaches the log.
    assert!(
        !h.rt.log.iter().any(|l| l.contains("t-42")),
        "{:?}",
        h.rt.log
    );

    // A restart reads it back from the keystore.
    let mut h2 = vault(saved, Some(Box::new(Keystore(keys.clone()))));
    assert!(
        h2.sees("Token t-42") && h2.sees("Visits 1"),
        "{}",
        h2.dump()
    );
    // `none` removes it.
    h2.tap("Forget").unwrap();
    assert!(keys.borrow().is_empty(), "{:?}", keys.borrow());
    h2.tap("Save").unwrap();
    h2.tap("Clear").unwrap();
    h2.pass(0.1);
    assert!(
        keys.borrow().is_empty(),
        "storage.clear() forgets secure state too"
    );
}

#[test]
fn secure_state_without_a_keystore_is_kept_in_memory() {
    let mut h = vault(MemoryStorage::default(), None);
    h.tap("Save").unwrap();
    assert!(h.sees("Token t-42"), "{}", h.dump());
    assert!(!h.rt.storage_snapshot().0.contains_key("Vault.token"));
    // A test's restart starts as if just installed: nothing kept, and the
    // phone's keystore is left alone.
    let keys = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
    h.rt.native = Some(Box::new(Keystore(keys.clone())));
    let rt = std::mem::replace(
        &mut h.rt,
        crate::Runtime::new(
            twila_vm::bytecode::compile(Default::default()),
            Box::new(MemoryStorage::default()),
        ),
    );
    h.rt = rt.restart(Box::new(MemoryStorage::default()), None, "en");
    h.sync();
    assert!(h.sees("Token none"), "{}", h.dump());
    h.tap("Save").unwrap();
    assert!(keys.borrow().is_empty(), "{:?}", keys.borrow());
}

#[test]
fn biometrics_answer_as_a_test_says() {
    let mut h = vault(MemoryStorage::default(), None);
    // Nothing set up, as in a preview.
    assert!(!h.sees("Has"), "{}", h.dump());
    h.tap("Unlock").unwrap();
    h.pass(0.1);
    assert!(h.sees("Shut"), "{}", h.dump());

    h.rt.set_biometrics(false, Some("fingerprint".into()));
    h.sync();
    assert!(h.sees("Has fingerprint"), "{}", h.dump());
    h.tap("Unlock").unwrap();
    h.pass(0.1);
    assert!(h.sees("Shut"), "{}", h.dump());

    h.rt.set_biometrics(true, Some("face".into()));
    h.sync();
    assert!(h.sees("Has face"), "{}", h.dump());
    h.tap("Unlock").unwrap();
    h.pass(0.1);
    assert!(h.sees("Open"), "{}", h.dump());
    assert!(
        h.rt.log
            .iter()
            .any(|l| l == r#"native biometrics.check {"reason":"Open the vault"}"#),
        "{:?}",
        h.rt.log
    );

    assert!(crate::testing::biometrics("reject", "face") == Ok((false, Some("face".into()))));
    assert!(crate::testing::biometrics(".unavailable", "") == Ok((false, None)));
    assert!(crate::testing::biometrics("maybe", "").is_err());
}

/// An app with `locales/fr.json` (ADR-024), as a phone's dev build gets
/// it: a bundle of its files.
fn translated(app: &str, fr: &str) -> twila_types::Checked {
    let bundle = twila_types::bundle::encode(&[
        (PathBuf::from("app.twl"), app.to_string()),
        (PathBuf::from("locales/fr.json"), fr.to_string()),
    ]);
    twila_types::check_bundle(&bundle)
}

const SHOP: &str = r#"
use device

component Tile(label: String) {
  view {
    Text(label)
  }
}

app Shop {
  state count = 1
  state note = "Nothing yet"
  view {
    Screen(title: "Basket") {
      Text("Hello {device.locale().language}")
      Text(plural(count, one: "{count} item", other: "{count} items"))
      Text(note)
      Text(total())
      Tile(label: "Fresh bread")
      Text(1234.5.format())
      Button(if count > 1 { "Empty" } else { "Add" }) { count += 1 }
      Button("Note") { note = "Saved for later" }
    }
  }

  fn total() -> String {
    "{count} in total"
  }
}
"#;

const SHOP_FR: &str = r#"{
  "Basket": "Panier",
  "Hello {device.locale().language}": "Bonjour ({device.locale().language})",
  "{count} items": {"one": "{count} article", "other": "{count} articles"},
  "Nothing yet": "Rien pour l'instant",
  "Saved for later": "Mis de côté",
  "{count} in total": "{count} au total",
  "Fresh bread": "Pain frais",
  "Add": "Ajouter",
  "Empty": "Vider"
}"#;

#[test]
fn a_progress_label_is_translated() {
    let app = r#"
app P {
  view {
    Progress(0.5, label: "Half done")
  }
}
"#;
    let c = translated(app, r#"{"Half done": "À moitié fait"}"#);
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.set_locale("fr-FR");
    h.launch();
    assert!(h.dump().contains("À moitié fait"), "{}", h.dump());
}

#[test]
fn an_app_shows_itself_in_the_phones_language() {
    let c = translated(SHOP, SHOP_FR);
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.set_locale("fr-CA");
    h.launch();
    for text in [
        "Panier",
        "Bonjour (fr)",
        "1 article",
        "Rien pour l'instant",
        "1 au total",
        "Pain frais",
        "1\u{202f}234,5",
        "Ajouter",
    ] {
        assert!(h.sees(text), "{text}: {}", h.dump());
    }
    h.tap("Ajouter").unwrap();
    h.tap("Note").unwrap();
    for text in ["2 articles", "Vider", "Mis de côté", "2 au total"] {
        assert!(h.sees(text), "{text}: {}", h.dump());
    }
    // The phone goes back to English: the whole screen follows.
    h.rt.set_locale("en-GB");
    h.sync();
    for text in [
        "Basket",
        "Hello en",
        "2 items",
        "Saved for later",
        "1,234.5",
    ] {
        assert!(h.sees(text), "{text}: {}", h.dump());
    }
}

#[test]
fn extract_finds_what_views_show() {
    let c = translated(SHOP, "{}");
    let strings = twila_mir::i18n::strings(&twila_mir::lower_with(&c, true));
    let keys: Vec<&str> = strings.iter().map(|e| e.key.as_str()).collect();
    for k in [
        "Basket",
        "Hello {device.locale().language}",
        "{count} items",
        "Nothing yet",
        "Saved for later",
        "{count} in total",
        "Fresh bread",
        "Add",
        "Empty",
        "Note",
    ] {
        assert!(keys.contains(&k), "{k}: {keys:?}");
    }
    assert!(strings.iter().any(|e| e.key == "{count} items" && e.plural));
    // Text only code reads isn't listed.
    let c = translated(
        "app A {\n  view {\n    Text(\"x\".uppercase())\n  }\n}\n",
        "{}",
    );
    let strings = twila_mir::i18n::strings(&twila_mir::lower_with(&c, true));
    assert!(strings.is_empty(), "{strings:?}");
}

#[test]
fn arabic_lays_out_from_the_right() {
    let c = translated(SHOP, "{}");
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.set_locale("ar");
    h.launch();
    assert!(h.layout.rtl());
    h.rt.set_locale("fr");
    h.sync();
    assert!(!h.layout.rtl());
}

pub(crate) fn inline(src: &str) -> Headless {
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

#[test]
fn permissions_answer_as_cases_and_resume_checks_again() {
    let mut h = inline(
        r#"
app Cam {
  state camera = "?"
  on appear { await check() }
  on resume { await check() }

  fn check() async {
    let s = await Permissions.status(.camera)
    camera = match s {
      .granted => "on"
      .denied => "off"
      .notAsked => "not asked"
      .restricted => "can't"
    }
  }

  view {
    Column {
      Text("Camera {camera}")
      Button("Allow") {
        if await Permissions.ask(.camera) { camera = "on" }
      }
    }
  }
}
"#,
    );
    assert!(h.wait_for("Camera not asked", 1.0), "{}", h.dump());
    h.rt.set_permission("camera", "denied").unwrap();
    assert!(h.wait_for("Camera off", 1.0), "{}", h.dump());
    h.tap("Allow").unwrap();
    h.pass(0.0);
    assert!(h.sees("Camera off"), "{}", h.dump());
    assert!(h.rt.handed_off().is_empty());
    assert!(h.rt.set_permission("camera", "maybe").is_err());
}

#[test]
fn hand_offs_are_noted_and_a_link_view_too() {
    let mut h = inline(
        r#"
app Help {
  state pasted = ""
  view {
    Column {
      Text(pasted)
      Button("Copy") { Clipboard.copy("1020") }
      Button("Paste") {
        if let t = await Clipboard.text() { pasted = "pasted {t}" }
      }
      Button("Call") { Phone.call("0302 000 000") }
      Button("Text") { Phone.text(to: "1515") }
      Button("Rate") { Store.askForReview() }
      Button("Web") { Link.open("https://ridge.example") }
      Button("Settings") { Permissions.openSettings() }
      Button("Share") { await Share.text("Paid", url: "https://ridge.example/r/1") }
      Link("Fees", to: "https://ridge.example/fees")
    }
  }
}
"#,
    );
    for b in [
        "Copy", "Paste", "Call", "Text", "Rate", "Web", "Settings", "Share", "Fees",
    ] {
        h.tap(b).unwrap();
    }
    assert!(h.wait_for("pasted 1020", 1.0), "{}", h.dump());
    assert_eq!(
        h.rt.handed_off(),
        [
            "copied 1020",
            "called 0302 000 000",
            "texted 1515",
            "asked for a review",
            "opened https://ridge.example",
            "opened settings",
            "shared text: Paid https://ridge.example/r/1",
            "opened https://ridge.example/fees"
        ]
    );
}

#[test]
fn a_view_is_found_by_what_it_says() {
    let mut h = inline(
        r#"
component BarIcon(icon: String) {
  state taps = 0
  view {
    Column {
      Icon(icon)
      Text("{taps}")
    }
  }
  on tap { taps = taps + 1 }
}

app News {
  view {
    Row {
      BarIcon(icon: "bookmark", says: "Saved stories")
      Button("Copy", says: "Copy the account number") { Clipboard.copy("1020") }
    }
  }
}
"#,
    );
    assert!(h.sees("Saved stories"));
    h.tap("Saved stories").unwrap();
    assert!(h.wait_for("1", 1.0), "{}", h.dump());
    h.tap("Copy the account number").unwrap();
    assert_eq!(h.rt.handed_off(), ["copied 1020"]);
    // A view that shows words is described by them, not by `says`.
    let id = h.find("Copy the account number", "tap").unwrap();
    assert_eq!(h.describe(id), format!("Button #{id} \"Copy\""));
}

#[test]
fn a_phone_answers_for_itself() {
    let mut h = inline(
        r#"
app Call {
  view {
    Button("Call") { Phone.call("0302000000") }
  }
}
"#,
    );
    h.rt.stand_in = None;
    h.tap("Call").unwrap();
    assert!(h.rt.handed_off().is_empty());
    assert!(
        h.rt.log.iter().any(|l| l.contains("native phone.call")),
        "{:?}",
        h.rt.log
    );
}

const CRASHY: &str = r#"
use http

app Demo {
  state sent: Int = 0
  state last: String = ""
  state lines: Int = 0

  on crash(report) {
    last = "{report.screen}: {report.message}"
    lines = report.logs.count
    await http.post("https://crash.example/report", json: ["text": report.text]) catch e {
      return
    }
    sent = sent + 1
  }

  view {
    Column {
      Text("sent {sent} last {last} lines {lines}")
      Button("Boom") {
        log("about to pay")
        fail("card declined")
      }
    }
  }
}
"#;

fn crashy(storage: MemoryStorage, mocks: &str) -> Headless {
    crashy_with(CRASHY, storage, mocks)
}

fn crashy_with(src: &str, storage: MemoryStorage, mocks: &str) -> Headless {
    let c = twila_types::check_single(src);
    let errors: Vec<String> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .map(|d| d.message.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(m, Box::new(storage), Mock::parse_list(mocks).unwrap());
    h.rt.release = true;
    h.launch();
    h
}

/// `on crash(report)` gets each crash with the app's last `log(...)`
/// lines, and a report it has sent is gone (ADR-029).
#[test]
fn on_crash_gets_the_report_and_its_logs() {
    let mut h = crashy(
        MemoryStorage::default(),
        r#"[{"method": "POST", "url": "https://crash.example/report", "status": 200, "body": {}}]"#,
    );
    h.tap("Boom").unwrap();
    h.rt.advance(1.0);
    h.tap("Try again").unwrap();
    assert!(
        h.sees("sent 1 last Demo: fail: card declined lines 1"),
        "{}",
        h.dump()
    );
    assert_eq!(h.rt.crashes_waiting(), 0);
    let r = h.rt.crash_reports.join("\n");
    assert!(r.contains("log "), "{r}");
    assert!(r.contains("about to pay"), "{r}");
    assert!(
        h.rt.logs()[0].ends_with(" about to pay"),
        "{:?}",
        h.rt.logs()
    );
}

/// A report the app couldn't send waits in storage, and the next launch
/// hands it to `on crash` again.
#[test]
fn a_report_not_sent_comes_again_at_the_next_launch() {
    let report = crate::crash::Pending {
        id: 41,
        tries: 1,
        at: 1_765_000_000.0,
        screen: "Pay".into(),
        message: "fail: from last time".into(),
        trace: vec!["Pay.charge (main.twl:20)".into()],
        logs: Vec::new(),
    };
    let mut storage = MemoryStorage::default();
    storage
        .0
        .insert(crate::crash::KEY.into(), crate::crash::encode(&[report]));
    let mut h = crashy(
        storage,
        r#"[{"method": "POST", "url": "https://crash.example/report", "status": 200, "body": {}}]"#,
    );
    h.rt.advance(1.0);
    h.sync();
    assert!(
        h.sees("sent 1 last Pay: fail: from last time"),
        "{}",
        h.dump()
    );
    assert_eq!(h.rt.crashes_waiting(), 0);
}

/// While `on crash` waits on the network the report stays; a crash in the
/// handler is logged, not shown, and not handed to it again.
#[test]
fn a_report_waits_while_on_crash_sends_it() {
    let mut h = crashy(
        MemoryStorage::default(),
        r#"[{"method": "POST", "url": "https://crash.example/report", "status": 200, "body": {}, "delay": 5}]"#,
    );
    h.tap("Boom").unwrap();
    h.rt.advance(1.0);
    h.tap("Try again").unwrap();
    assert_eq!(h.rt.crashes_waiting(), 1);
    assert!(h.sees("sent 0"), "{}", h.dump());
    h.rt.advance(10.0);
    h.sync();
    assert!(h.sees("sent 1"), "{}", h.dump());
    assert_eq!(h.rt.crashes_waiting(), 0);
}

/// A crash in `on crash` is logged and stays out of sight; the report gets
/// three tries in all, one per launch.
#[test]
fn a_crash_in_on_crash_is_not_reported_to_it() {
    let src = CRASHY.replace(
        "last = \"{report.screen}: {report.message}\"",
        "fail(\"again\")",
    );
    let mut h = crashy_with(&src, MemoryStorage::default(), "[]");
    h.tap("Boom").unwrap();
    h.tap("Try again").unwrap();
    assert!(h.sees("sent 0"), "{}", h.dump());
    assert_eq!(h.rt.crashes_waiting(), 1);
    assert!(
        h.rt.log.iter().any(|l| l.contains("crash in `on crash`")),
        "{:?}",
        h.rt.log
    );
    h.tap("Boom").unwrap();
    h.tap("Try again").unwrap();
    assert_eq!(h.rt.crashes_waiting(), 2);
}

/// `track(...)` reaches the app's `on track(event)`, and flags set by the
/// app are kept for the next launch (ADR-030).
#[test]
fn track_reaches_on_track_and_flags_are_kept() {
    let src = r#"
use flags

app Demo {
  state heard = ""

  on track(event) {
    heard = "{event.name} {event.props["network"] ?? "-"}"
  }

  view {
    Column {
      Text("heard {heard}")
      Text(if flags.enabled("newHome") { "new home" } else { "old home" })
      Button("Send") { track("sent money", props: ["network": "mtn"]) }
      Button("Turn on") { flags.set(["newHome": true]) }
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errors: Vec<String> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .map(|d| d.message.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(m.clone(), Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    assert!(h.sees("old home"), "{}", h.dump());
    h.tap("Send").unwrap();
    assert!(h.sees("heard sent money mtn"), "{}", h.dump());
    assert_eq!(h.rt.tracked(), ["sent money"]);
    h.tap("Turn on").unwrap();
    assert!(h.sees("new home"), "{}", h.dump());
    let mut kept = MemoryStorage::default();
    kept.0.insert("twila.flags".into(), "newHome=1\n".into());
    let mut again = Headless::new(m, Box::new(kept), Vec::new());
    again.launch();
    assert!(again.sees("new home"), "{}", again.dump());
}

// ------------------------------------------------- stored entities (ADR-027)

const PAYEES: &str = r#"
stored entity Payee {
  id: Id = Id.new()
  indexed var name: String
  var phone: String = ""
  var starred: Bool = false
}

app Demo {
  state query = ""
  derived starred = Payee.count { it.starred }

  view {
    Column {
      Text("{Payee.count} saved, {starred} starred")
      TextField("Search", text: $query)
      for p in Payee.filter { it.name.contains(query) } {
        Row {
          Text("{p.name} {p.phone}")
          Button("Star {p.name}") { p.starred = !p.starred }
          Button("Remove {p.name}") { Payee.remove(p) }
        }
      }
      Button("Add Ama") { Payee.insert(Payee(name: "Ama", phone: "024")) }
      Button("Add Kofi") { Payee.insert(Payee(name: "Kofi")) }
      Button("Clear") { Payee.clear() }
      Button("Rename") {
        if let a = Payee.find { it.name == "Ama" } {
          a.name = "Ama M."
        }
      }
    }
  }
}
"#;

fn records(src: &str, storage: MemoryStorage) -> Headless {
    let c = twila_types::check_single(src);
    let problems: Vec<_> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(storage),
        Vec::new(),
    );
    h.launch();
    assert!(h.rt.crash.is_none(), "{:?}", h.rt.crash);
    h
}

#[test]
fn stored_records_are_kept_queried_and_shown() {
    let mut h = records(PAYEES, MemoryStorage::default());
    assert!(h.sees("0 saved, 0 starred"), "{}", h.dump());
    h.tap("Add Ama").unwrap();
    h.tap("Add Kofi").unwrap();
    assert!(h.sees("2 saved, 0 starred"), "{}", h.dump());
    // A change to a record's field is saved and shown.
    h.tap("Star Kofi").unwrap();
    assert!(h.sees("2 saved, 1 starred"), "{}", h.dump());
    h.tap("Rename").unwrap();
    assert!(h.sees("Ama M. 024"), "{}", h.dump());

    // They're kept across launches, with their changes.
    let saved = h.rt.storage_snapshot();
    let rows = &saved.1["Payee"].rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].keys, vec![crate::table::Key::Text("Ama M.".into())]);
    let mut h = records(PAYEES, saved);
    assert!(h.sees("2 saved, 1 starred"), "{}", h.dump());
    assert!(h.sees("Ama M. 024"), "{}", h.dump());

    // A search narrows the rows.
    let field = h.find("Search", "change").unwrap();
    h.rt.change(field, Prop::Str("Ko".into())).unwrap();
    h.sync();
    assert!(
        h.sees("Remove Kofi") && !h.sees("Remove Ama M."),
        "{}",
        h.dump()
    );

    h.tap("Remove Kofi").unwrap();
    assert!(h.sees("1 saved, 0 starred"), "{}", h.dump());
    h.tap("Clear").unwrap();
    assert!(h.sees("0 saved"), "{}", h.dump());
}

#[test]
fn stored_values_give_a_new_field_its_default() {
    let before = r#"
type Look { accent: Int = 0 }
app Demo {
  stored state look = Look()
  stored state all: List<Look> = []
  view {
    Button("Pick") {
      look = look.with(accent: 3)
      all = [look]
    }
  }
}
"#;
    let mut h = records(before, MemoryStorage::default());
    h.tap("Pick").unwrap();
    let saved = h.rt.storage_snapshot();
    let after = r#"
type Look {
  accent: Int = 0
  coins: Bool = true
  name: String? = none
}
app Demo {
  stored state look = Look()
  stored state all: List<Look> = []
  view {
    Column {
      Text("{look.accent} {look.coins} {look.name ?? "unnamed"}")
      Text("first {all[0].accent} {!all[0].coins}")
    }
  }
}
"#;
    let h = records(after, saved);
    assert!(h.sees("3 true unnamed"), "{}", h.dump());
    assert!(h.sees("first 3 false"), "{}", h.dump());
}

#[test]
fn stored_records_move_to_new_fields() {
    let mut h = records(PAYEES, MemoryStorage::default());
    h.tap("Add Ama").unwrap();
    h.tap("Star Ama").unwrap();
    let saved = h.rt.storage_snapshot();

    // `phone` renamed `mobile`, `starred` removed, `nickname` added with a
    // default, and `mobile` indexed instead of `name`.
    let next = r#"
stored entity Payee {
  id: Id = Id.new()
  var name: String
  indexed var mobile: String = "" was phone
  var nickname: String = "friend"
}

app Demo {
  view {
    Column {
      for p in Payee.filter { it.mobile == "024" } {
        Text("{p.name} {p.mobile} {p.nickname}")
      }
    }
  }
}
"#;
    let mut h = records(next, saved);
    assert!(h.sees("Ama 024 friend"), "{}", h.dump());
    assert!(
        h.rt.log
            .iter()
            .any(|l| l.contains("moved 1 stored Payee record")),
        "{:?}",
        h.rt.log
    );
    let t = &h.rt.storage_snapshot().1["Payee"];
    assert_eq!(t.keys, vec!["mobile".to_string()]);
    assert_eq!(t.rows[0].keys, vec![crate::table::Key::Text("024".into())]);
    assert!(!t.rows[0].data.contains("starred"), "{}", t.rows[0].data);
}

#[test]
fn indexed_tests_narrow_the_rows_and_the_test_decides() {
    use crate::table::{Cond, Key, Test};
    let c = |test, value| Cond {
        key: 0,
        test,
        value,
    };
    let ama = [Key::Text("Ama".into())];
    assert!(c(Test::Contains, Key::Text("m".into())).holds(&ama));
    assert!(!c(Test::StartsWith, Key::Text("m".into())).holds(&ama));
    assert!(c(Test::Ne, Key::Null).holds(&ama));
    assert!(c(Test::Ge, Key::Int(3)).holds(&[Key::Float(3.0)]));
    // Text order isn't Twila's, so it's left to the test.
    assert!(!c(Test::Lt, Key::Text("B".into())).usable());
}

/// A phone's store (ADR-036): StoreKit's or Play's answers, as the hosts
/// give them.
struct PhoneStore;

impl crate::Native for PhoneStore {
    fn call(&mut self, _: u64, module: &str, name: &str, _: &str) -> crate::NativeAnswer {
        crate::NativeAnswer::Now(match (module, name) {
            ("store", "products") => r#"[{"id":"gold","title":"Gold","description":"All of it","price":"GH₵25.00","period":"month"}]"#.into(),
            ("store", "buy") => r#"{"status":"purchased","transaction":{"id":"2000","product":"gold","at":"2026-12-08T10:00:00Z","expires":"2027-01-08T10:00:00Z","receipt":"eyJhbGciOi.jws","store":"appStore"},"error":null}"#.into(),
            _ => return crate::NativeAnswer::Missing,
        })
    }
}

#[test]
fn purchases_come_from_the_phone_typed() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/shop.twl");
    let c = twila_types::check_files(&[path]);
    let problems: Vec<_> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.native = Some(Box::new(PhoneStore));
    h.rt.stand_in = None;
    h.launch();
    h.pass(0.1);
    assert!(h.sees("Buy Gold GH₵25.00 month"), "{}", h.dump());
    h.tap("Buy Gold GH₵25.00 month").unwrap();
    h.pass(0.1);
    assert!(h.sees("Bought eyJhbGciOi.jws 2027"), "{}", h.dump());
    // A purchase approved later comes to `on purchase(t)`, its date a date.
    h.rt.device_event(
        "purchase",
        r#"{"id":"2001","product":"gold","at":"2026-12-09T08:00:00Z","expires":null,"receipt":"tok","store":"googlePlay"}"#,
    )
    .unwrap();
    h.pass(0.0);
    assert!(h.sees("Later gold 2026"), "{}", h.dump());
    assert!(h.rt.device_event("purchase", "{\"id\":1}").is_err());
    assert!(h.rt.device_event("ring", "{}").is_err());
}

#[test]
fn the_stand_in_sells_and_a_purchase_completes_later() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/shop.twl");
    let c = twila_types::check_files(&[path]);
    let module = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(module, Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    h.pass(0.1);
    h.rt.set_will_buy(".pending").unwrap();
    h.tap("Buy gold $0.99 once").unwrap();
    h.pass(0.1);
    assert!(h.sees("Waiting"), "{}", h.dump());
    h.rt.complete_purchase("gold").unwrap();
    h.pass(0.0);
    assert!(h.sees("Later gold"), "{}", h.dump());
    assert_eq!(
        h.rt.handed_off(),
        ["tried to buy gold: pending", "bought gold"]
    );
    assert!(h.rt.set_will_buy("maybe").is_err());
}

#[test]
fn location_now_asks_first_and_is_none_until_the_phone_knows() {
    let mut h = inline(
        r#"
app Where {
  state said = "?"
  view {
    Column {
      Text(said)
      Button("Where") {
        if let here = await Location.current() {
          let accra = Location(latitude: 5.6037, longitude: -0.187)
          said = "at {here.latitude}, {here.longitude} within {here.accuracy} m, {here.distance(to: accra).round()} m from Accra"
        } else {
          said = "nowhere"
        }
      }
    }
  }
}
"#,
    );
    h.tap("Where").unwrap();
    assert!(h.wait_for("nowhere", 1.0), "{}", h.dump());
    assert_eq!(h.rt.handed_off(), ["asked for location"]);
    h.rt.set_location(5.556, -0.182, 12.0);
    h.tap("Where").unwrap();
    assert!(
        h.wait_for("at 5.556, -0.182 within 12 m, 5333 m from Accra", 1.0),
        "{}",
        h.dump()
    );
    h.rt.set_permission("location", "denied").unwrap();
    h.tap("Where").unwrap();
    assert!(h.wait_for("nowhere", 1.0), "{}", h.dump());
}

#[test]
fn on_location_follows_the_phone_while_its_screen_shows_once_allowed() {
    let mut h = inline(
        r#"
app Track {
  view {
    Column {
      Text("Home")
      Button("Map") { go Near() }
    }
  }
}

screen Near {
  state here = "unknown"
  state moves = 0
  on location(at) {
    here = "{at.latitude}, {at.longitude}"
    moves += 1
  }
  view {
    Screen(title: "Near") {
      Text("here {here}, {moves} moves")
      Button("Near me") { await Location.current() }
    }
  }
}
"#,
    );
    h.rt.set_location(5.6, -0.19, 5.0);
    assert!(!h.rt.log.iter().any(|l| l == "location updates on"));
    h.tap("Map").unwrap();
    h.pass(0.5);
    assert!(h.rt.log.iter().any(|l| l == "location updates on"));
    // It never asks by itself: nothing until the person allows it.
    assert!(h.sees("here unknown, 0 moves"), "{}", h.dump());
    assert!(h.rt.handed_off().is_empty());
    h.tap("Near me").unwrap();
    assert!(h.wait_for("here 5.6, -0.19, 1 moves", 1.0), "{}", h.dump());
    assert_eq!(h.rt.handed_off(), ["asked for location"]);
    h.rt.set_location(5.61, -0.2, 5.0);
    assert!(h.wait_for("here 5.61, -0.2, 2 moves", 1.0), "{}", h.dump());
    h.rt.back();
    h.pass(0.5);
    assert!(
        h.rt.log.iter().any(|l| l == "location updates off"),
        "{:?}",
        h.rt.log
    );
    // Off the screen, nothing hears it; back on, it hears where it is.
    h.rt.set_location(5.62, -0.21, 5.0);
    h.tap("Map").unwrap();
    assert!(h.wait_for("here 5.62, -0.21, 1 moves", 1.0), "{}", h.dump());
}

#[test]
fn a_phone_tells_the_runtime_where_it_is() {
    let mut h = inline(
        r#"
app Track {
  state here = "unknown"
  on location(at) { here = "{at.latitude} ±{at.accuracy}" }
  view { Text("here {here}") }
}
"#,
    );
    h.rt.stand_in = None;
    h.rt.device_event(
        "location",
        r#"{"latitude": 5.5, "longitude": -0.2, "accuracy": 30}"#,
    )
    .unwrap();
    assert!(h.wait_for("here 5.5 ±30", 1.0), "{}", h.dump());
    assert!(h.rt.device_event("location", "{}").is_err());
    assert!(h.rt.device_event("tilt", "{}").is_err());
}

#[test]
fn the_camera_pickers_and_scanner_give_samples_or_what_the_test_says() {
    let mut h = inline(
        r#"
use files

app Media {
  state got = ""
  view {
    Column {
      Text(got)
      Button("Photo") { got = await Camera.takePhoto() ?? "no photo" }
      Button("Film") { got = await Camera.recordVideo() ?? "no video" }
      Button("Library") { got = (await Photos.pick(.images, limit: 3)).join(" + ") }
      Button("Docs") {
        let picked = await files.pick(types: [.pdf])
        got = if picked.isEmpty { "no file" } else { picked[0] }
      }
      Button("Read") {
        let picked = await files.pick(types: [.text])
        got = await files.read(picked[0]) catch { "unreadable" }
      }
      Button("Scan") { got = await Scanner.scan(kinds: [.qr, .ean13]) ?? "no code" }
    }
  }
}
"#,
    );
    h.tap("Photo").unwrap();
    h.pass(0.0);
    assert!(h.dump().contains("photo-1.png"), "{}", h.dump());
    h.tap("Docs").unwrap();
    h.pass(0.0);
    assert!(h.dump().contains("document-2.pdf"), "{}", h.dump());
    h.tap("Read").unwrap();
    assert!(h.wait_for("A sample note.", 1.0), "{}", h.dump());
    h.rt.will_pick(vec!["/tmp/a.jpg".into(), "/tmp/b.jpg".into()]);
    h.tap("Library").unwrap();
    assert!(h.wait_for("/tmp/a.jpg + /tmp/b.jpg", 1.0), "{}", h.dump());
    h.rt.will_pick(Vec::new());
    h.tap("Film").unwrap();
    assert!(h.wait_for("no video", 1.0), "{}", h.dump());
    h.tap("Scan").unwrap();
    assert!(h.wait_for("no code", 1.0), "{}", h.dump());
    h.rt.will_scan(Some("ridge://pay?to=0244000000".into()));
    h.tap("Scan").unwrap();
    assert!(h.wait_for("ridge://pay?to=0244000000", 1.0), "{}", h.dump());
    assert_eq!(
        h.rt.handed_off(),
        [
            "asked for camera",
            "took a photo",
            "picked 1 file",
            "picked 1 file",
            "picked 2 images",
            "asked for microphone",
            "closed the camera",
            "closed the scanner",
            "scanned ridge://pay?to=0244000000"
        ]
    );
}

#[test]
fn audio_plays_one_thing_and_records() {
    let mut h = inline(
        r#"
app Voice {
  state note = ""
  view {
    Column {
      Text("note {note} at {Audio.position()}")
      Button("Play") { Audio.play("https://example.com/intro.m4a") }
      Button("Pause") { Audio.pause() }
      Button("Seek") { Audio.seek(to: 30) }
      Button("Resume") { Audio.resume() }
      Button("Stop") { Audio.stop() }
      Button("Record") { if !await Audio.record() { note = "no microphone" } }
      Button("Done") { note = await Audio.stopRecording() ?? "nothing" }
    }
  }
}
"#,
    );
    for b in [
        "Play", "Pause", "Pause", "Seek", "Resume", "Stop", "Record", "Done", "Done",
    ] {
        h.tap(b).unwrap();
        h.pass(0.0);
    }
    assert!(h.dump().contains("note nothing"), "{}", h.dump());
    assert_eq!(
        h.rt.handed_off(),
        [
            "playing https://example.com/intro.m4a",
            "paused audio",
            "resumed audio",
            "stopped audio",
            "asked for microphone",
            "recording audio",
            "recorded audio"
        ]
    );
    h.rt.set_permission("microphone", "denied").unwrap();
    h.tap("Record").unwrap();
    assert!(h.wait_for("no microphone", 1.0), "{}", h.dump());
}

/// A view an `if` shows before a component doesn't move it: the
/// component keeps its state.
#[test]
fn a_component_keeps_its_state_when_a_sibling_before_it_appears() {
    let src = r#"component Offer {
  state status = ""
  view {
    Column {
      Button("Go") { status = "set" }
      Text("Status {status}")
    }
  }
}

app D {
  state warn = false
  view {
    Screen(title: "D") {
      Column {
        Button("Warn") { warn = !warn }
        if warn {
          Text("Warning")
          Text("Read this")
        }
        Text("Middle")
        Offer()
      }
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("Go").unwrap();
    assert!(h.sees("Status set"), "{}", h.dump());
    h.tap("Warn").unwrap();
    assert!(h.sees("Warning"), "{}", h.dump());
    assert!(h.sees("Status set"), "{}", h.dump());
    h.tap("Warn").unwrap();
    assert!(!h.sees("Warning"), "{}", h.dump());
    assert!(h.sees("Status set"), "{}", h.dump());
}

// ------------------------------------- push and background refresh (ADR-034)

const PUSHY: &str = r#"
use http

app Demo {
  state token = "none"
  state heard = "nothing"
  stored state refreshes = 0
  state rate = "?"

  on pushToken(t) { token = t }
  on push(message) {
    heard = "{message.title}: {message.data["amount"] ?? "-"} {message.link?.path ?? "no link"}"
  }
  on open(link) { heard = "opened {link.path}" }
  on backgroundRefresh {
    let res = await http.get("https://api.example.com/rate") catch e { return }
    rate = res.text()
    refreshes += 1
  }

  view {
    Column {
      Text("token {token}")
      Text("heard {heard}")
      Text("rate {rate}, {refreshes} refreshes")
    }
  }
}
"#;

fn pushy() -> (twila_vm::bytecode::Module, Vec<Mock>) {
    let c = twila_types::check_single(PUSHY);
    let errors: Vec<String> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .map(|d| d.message.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let mocks = Mock::parse_list(
        r#"[{"method": "GET", "url": "https://api.example.com/rate", "status": 200, "body": "11.75", "delay": 2}]"#,
    )
    .unwrap();
    (twila_vm::bytecode::compile(twila_mir::lower(&c)), mocks)
}

/// A test's app gets a push token at launch; a message with the app open
/// runs `on push`, and a tapped one opens its link through `on open`.
#[test]
fn push_reaches_on_push_and_a_tap_opens_its_link() {
    let (m, mocks) = pushy();
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), mocks);
    h.launch();
    assert!(
        h.sees(&format!("token {}", crate::TEST_TOKEN)),
        "{}",
        h.dump()
    );
    let alert = crate::Push::parse(
        r#"{"title":"Money in","body":"GHS 50","data":{"amount":"50","link":"demo://receipt/7"}}"#,
    )
    .unwrap();
    h.rt.push(&alert, false).unwrap();
    h.sync();
    assert!(h.sees("heard Money in: 50 receipt/7"), "{}", h.dump());
    h.rt.push(&alert, true).unwrap();
    h.sync();
    assert!(h.sees("heard opened receipt/7"), "{}", h.dump());
    // A device event says the same.
    h.rt.device_event("pushToken", r#"{"token":"abc"}"#)
        .unwrap();
    h.rt.device_event("push", r#"{"title":"Hi"}"#).unwrap();
    h.sync();
    assert!(
        h.sees("token abc") && h.sees("heard Hi: - no link"),
        "{}",
        h.dump()
    );
    assert!(h.rt.device_event("shake", "{}").is_err());
}

/// What a phone's host hears: a token and refreshes asked for at launch,
/// and the end of each refresh.
#[test]
fn the_phone_is_asked_for_a_token_and_told_when_a_refresh_ends() {
    let (m, mocks) = pushy();
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), mocks);
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.launch();
    assert!(h.sees("token none"), "{}", h.dump());
    assert_eq!(
        *calls.borrow(),
        ["0 push.register {}", "0 background.schedule {}"]
    );
    h.rt.device_event("backgroundRefresh", "{}").unwrap();
    assert!(h.rt.refreshing());
    h.pass(1.0);
    assert!(h.rt.refreshing());
    h.pass(1.5);
    assert!(!h.rt.refreshing());
    assert!(h.sees("rate 11.75, 1 refreshes"), "{}", h.dump());
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 background.done {"ok":true,"what":"refresh"}"#
    );
}

/// Woken in the background, the app starts with no screen, reads its
/// stored state, makes its requests and keeps what it changed.
#[test]
fn a_refresh_runs_headless_with_stored_state_and_http() {
    let (m, mocks) = pushy();
    let mut kept = MemoryStorage::default();
    let mut first = Headless::new(m.clone(), Box::new(MemoryStorage::default()), mocks.clone());
    first.launch();
    // Stored state from an earlier launch: two refreshes.
    first.rt.background_refresh();
    first.pass(3.0);
    first.rt.background_refresh();
    first.pass(3.0);
    assert!(first.sees("2 refreshes"), "{}", first.dump());
    kept.0 = first.rt.storage_snapshot().0;

    let mut h = Headless::new(m, Box::new(kept), mocks);
    h.rt.launch_in_background();
    h.rt.background_refresh();
    assert!(h.rt.refreshing());
    h.pass(3.0);
    assert!(!h.rt.refreshing());
    assert!(h.tree.nodes.is_empty(), "nothing is drawn: {}", h.dump());
    assert!(
        h.rt.log
            .iter()
            .any(|l| l == "GET https://api.example.com/rate"),
        "{:?}",
        h.rt.log
    );
    let state = crate::headless::state(&mut h.rt);
    assert!(state.contains("refreshes = 3"), "{state}");
}

#[test]
fn text_the_app_puts_in_a_masked_field_shows_shaped() {
    let src = r####"app D {
  state phone = ""
  view {
    Screen(title: "D") {
      Column {
        TextField("Mobile number", text: phone, mask: "### ### ####")
        Button("From contacts") { phone = "0245550134" }
      }
    }
  }
}
"####;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h.tap("From contacts").unwrap();
    assert!(h.dump().contains("text=\"024 555 0134\""), "{}", h.dump());
}

const BRANCHY: &str = r#"
app Branchy {
  state said = "nothing yet"
  state crossings = 0
  on region(crossing) {
    crossings += 1
    let how = if crossing.entered { "in" } else { "out of" }
    said = "{how} {crossing.id} ({crossing.region.radius} m)"
  }
  view {
    Column {
      Text("{said}, {crossings} crossings")
      Text("watching {Location.watching().map { it.id }.join()}")
      Button("Allow") { await Permissions.ask(.locationAlways) }
      Button("Watch Osu") {
        Location.watch(Region("osu", center: Location(latitude: 5.556, longitude: -0.182), radius: 200))
      }
      Button("Stop") { Location.stopWatching("osu") }
      Button("Watch many") {
        for i in 1..21 {
          Location.watch(Region("r{i}", center: Location(latitude: 0, longitude: 0)))
        }
      }
    }
  }
}
"#;

/// Moving the stand-in's phone across a watched region's edge runs `on
/// region`, once `.locationAlways` is allowed; a region it's in when
/// watched counts as going in.
#[test]
fn crossing_a_watched_region_runs_on_region() {
    let mut h = inline(BRANCHY);
    h.rt.set_location(5.6, -0.19, 5.0);
    h.tap("Watch Osu").unwrap();
    h.pass(0.1);
    assert!(h.sees("watching osu"), "{}", h.dump());
    // Not allowed yet: the phone says nothing.
    h.rt.set_location(5.5561, -0.1821, 5.0);
    h.pass(0.1);
    assert!(h.sees("nothing yet, 0 crossings"), "{}", h.dump());
    // Allowed while inside: that's going in.
    h.tap("Allow").unwrap();
    h.pass(0.1);
    assert_eq!(
        h.rt.handed_off(),
        [
            "watching osu",
            "asked for location",
            "asked for locationAlways"
        ]
    );
    assert!(h.sees("in osu (200 m), 1 crossings"), "{}", h.dump());
    // Moving inside isn't a crossing; leaving is.
    h.rt.set_location(5.5565, -0.182, 5.0);
    h.pass(0.1);
    assert!(h.sees("1 crossings"), "{}", h.dump());
    h.rt.set_location(5.6, -0.19, 5.0);
    h.pass(0.1);
    assert!(h.sees("out of osu (200 m), 2 crossings"), "{}", h.dump());
    // `twila drive region enter osu`: as the phone says it.
    h.rt.cross("osu", true).unwrap();
    h.pass(0.1);
    assert!(h.sees("in osu (200 m), 3 crossings"), "{}", h.dump());
    let e = h.rt.cross("home", true).unwrap_err();
    assert_eq!(e, "the app watches no region `home`: it watches osu");
    h.tap("Stop").unwrap();
    h.rt.set_location(5.556, -0.182, 5.0);
    h.pass(0.1);
    assert!(h.sees("3 crossings"), "{}", h.dump());
    assert!(!h.sees("watching osu"), "{}", h.dump());
    assert_eq!(h.rt.handed_off().last().unwrap(), "stopped watching osu");
}

/// A phone watches 20 regions at most: the 21st is a clear error.
#[test]
fn a_21st_region_is_an_error() {
    let mut h = inline(BRANCHY);
    h.tap("Watch many").unwrap();
    h.pass(0.1);
    let crash = h.rt.crash.as_ref().expect("crashed").to_string();
    assert!(
        crash.contains("can't watch region `r21`: 20 are watched already"),
        "{crash}"
    );
}

/// On a phone: the list goes to the phone at launch and when it changes,
/// is kept for the next launch, and a crossing the phone reports runs `on
/// region`, the phone hearing when it's done. One the app stopped
/// watching is dropped from the phone's list.
#[test]
fn the_phone_watches_what_the_runtime_keeps() {
    let c = twila_types::check_single(BRANCHY);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m.clone(), Box::new(MemoryStorage::default()), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.launch();
    assert_eq!(*calls.borrow(), [r#"0 location.regions {"regions":[]}"#]);
    h.tap("Watch Osu").unwrap();
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 location.regions {"regions":[{"id":"osu","latitude":5.556,"longitude":-0.182,"radius":200}]}"#
    );
    h.rt.device_event("region", r#"{"id":"osu","entered":true}"#)
        .unwrap();
    h.pass(0.1);
    assert!(h.sees("in osu (200 m), 1 crossings"), "{}", h.dump());
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 background.done {"ok":true,"what":"region"}"#
    );
    assert!(h.rt.device_event("region", "{}").is_err());

    // The next launch, woken in the background, still knows it.
    let kept = h.rt.storage_snapshot();
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m, Box::new(kept), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.rt.launch_in_background();
    h.rt.device_event("region", r#"{"id":"osu","entered":false}"#)
        .unwrap();
    assert!(
        h.rt.log.iter().any(|l| l == "region osu left"),
        "{:?}",
        h.rt.log
    );
    h.rt.device_event("region", r#"{"id":"gone","entered":true}"#)
        .unwrap();
    let calls = calls.borrow();
    assert!(
        calls
            .iter()
            .any(|c| c.contains(r#"location.regions {"regions":[{"id":"osu""#)),
        "{calls:?}"
    );
    assert_eq!(
        calls.last().unwrap(),
        r#"0 background.done {"ok":true,"what":"region"}"#
    );
}

const SHARER: &str = r#"
app Sharer {
  state said = "nothing yet"
  view {
    Column {
      Text("said {said}")
      Button("Share") {
        let ok = await Share.image(text: "my trip") {
          Column(gap: 4) {
            Text("Lisbon")
            Text("12 days away")
          }
        }
        said = if ok { "shared" } else { "not shared" }
      }
    }
  }
}
"#;

/// A phone that draws pictures later, noting each call.
struct Painter(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl crate::Native for Painter {
    fn call(&mut self, id: u64, module: &str, name: &str, args: &str) -> crate::NativeAnswer {
        self.0
            .borrow_mut()
            .push(format!("{id} {module}.{name} {args}"));
        match (module, name) {
            ("share", "view") => crate::NativeAnswer::Later,
            _ => crate::NativeAnswer::Missing,
        }
    }
}

/// `Share.image { ... }` (ADR-044): the view is drawn off the screen, as
/// wide as its content; once it's mounted the phone hears `share.view`
/// with its node, and its answer ends the call and takes the node away.
#[test]
fn share_image_draws_the_view_off_the_screen_for_the_phone() {
    let c = twila_types::check_single(SHARER);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Painter(calls.clone())));
    h.launch();
    h.tap("Share").unwrap();
    h.pass(0.0);
    let (id, node) = {
        let c = calls.borrow();
        let last = c.last().expect("the phone heard");
        assert!(last.contains(r#"share.view {"node":"#), "{last}");
        assert!(last.ends_with(r#","text":"my trip"}"#), "{last}");
        let id: u64 = last.split(' ').next().unwrap().parse().unwrap();
        let node: u32 = last
            .split("\"node\":")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .unwrap()
            .parse()
            .unwrap();
        (id, node)
    };
    assert_eq!(h.tree.nodes[&node].kind, "Snapshot");
    h.layout.compute(&mut twila_layout::Approx);
    let f = h.layout.frame(node).expect("laid out");
    assert_eq!((f.x, f.y), (-100_000.0, -100_000.0));
    assert!(f.width > 0.0 && f.width < 200.0, "{f}");
    assert!(f.height > 20.0, "{f}");
    // Nobody sees it, and the phone is asked once.
    assert!(!h.sees("Lisbon"), "{}", h.dump());
    h.pass(0.1);
    assert_eq!(
        calls
            .borrow()
            .iter()
            .filter(|c| c.contains("share.view"))
            .count(),
        1
    );
    h.rt.native_reply(id, "true");
    h.pass(0.1);
    assert!(h.sees("said shared"), "{}", h.dump());
    assert!(!h.tree.nodes.contains_key(&node), "{}", h.dump());
}

/// Tests stand in for the phone: the picture is shared at once, and
/// `handedOff()` says what it shows.
#[test]
fn share_image_in_a_test_notes_what_the_picture_says() {
    let mut h = inline(SHARER);
    h.tap("Share").unwrap();
    h.pass(0.1);
    assert!(h.sees("said shared"), "{}", h.dump());
    assert_eq!(
        h.rt.handed_off(),
        ["shared a picture: Lisbon, 12 days away"]
    );
    assert!(!h.dump().contains("Snapshot"), "{}", h.dump());
}

const TRAVELLER: &str = r#"
app Traveller {
  state said = "nowhere yet"
  state arrivals = 0
  on visit(place) {
    arrivals += 1
    said = "{place.city ?? "no city"}, {place.country} ({place.countryCode})"
  }
  view {
    Column {
      Text("{said}, {arrivals} arrivals")
      Text(if Location.watchingVisits() { "following" } else { "not following" })
      Button("Allow") { await Permissions.ask(.locationAlways) }
      Button("Follow") { Location.watchVisits() }
      Button("Stop") { Location.stopWatchingVisits() }
    }
  }
}
"#;

/// The stand-in's phone arrives somewhere: `on visit` runs once visits
/// are watched and `.locationAlways` is allowed, and only for a place
/// other than the last.
#[test]
fn arriving_somewhere_new_runs_on_visit() {
    let mut h = inline(TRAVELLER);
    h.rt.visit("Lisbon", "Portugal", "PT");
    h.pass(0.1);
    assert!(h.sees("nowhere yet, 0 arrivals"), "{}", h.dump());
    h.tap("Follow").unwrap();
    h.pass(0.1);
    assert!(h.sees("following"), "{}", h.dump());
    // Not allowed yet: the phone follows nothing.
    h.rt.visit("Lisbon", "Portugal", "PT");
    h.pass(0.1);
    assert!(h.sees("0 arrivals"), "{}", h.dump());
    h.tap("Allow").unwrap();
    h.rt.visit("Lisbon", "Portugal", "pt");
    h.pass(0.1);
    assert!(h.sees("Lisbon, Portugal (PT), 1 arrivals"), "{}", h.dump());
    // Still in Lisbon: not news.
    h.rt.visit("Lisbon", "Portugal", "PT");
    h.pass(0.1);
    assert!(h.sees("1 arrivals"), "{}", h.dump());
    h.rt.visit("", "Portugal", "PT");
    h.pass(0.1);
    assert!(h.sees("no city, Portugal (PT), 2 arrivals"), "{}", h.dump());
    h.tap("Stop").unwrap();
    h.rt.visit("Porto", "Portugal", "PT");
    h.pass(0.1);
    assert!(h.sees("2 arrivals"), "{}", h.dump());
    assert_eq!(
        h.rt.handed_off(),
        [
            "watching visits",
            "asked for location",
            "asked for locationAlways",
            "stopped watching visits"
        ]
    );
}

/// On a phone: the switch goes to the phone at launch and when it
/// changes; a visit the phone reports runs `on visit` (woken, closed or
/// not), and the phone hears when it's done. The last place is kept for
/// the next launch.
#[test]
fn the_phone_follows_visits_while_the_app_watches_them() {
    let c = twila_types::check_single(TRAVELLER);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m.clone(), Box::new(MemoryStorage::default()), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.launch();
    assert!(
        calls
            .borrow()
            .contains(&r#"0 location.visits {"on":false}"#.to_string()),
        "{:?}",
        calls.borrow()
    );
    h.tap("Follow").unwrap();
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 location.visits {"on":true}"#
    );
    let accra = r#"{"city":"Accra","country":"Ghana","countryCode":"GH","latitude":5.6,"longitude":-0.19,"at":1765188000}"#;
    h.rt.device_event("visit", accra).unwrap();
    h.pass(0.1);
    assert!(h.sees("Accra, Ghana (GH), 1 arrivals"), "{}", h.dump());
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 background.done {"ok":true,"what":"visit"}"#
    );
    assert!(h.rt.device_event("visit", r#"{"city":"Accra"}"#).is_err());

    // Woken in the background the next day, still in Accra: not news.
    let kept = h.rt.storage_snapshot();
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m, Box::new(kept), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.rt.launch_in_background();
    h.rt.device_event("visit", accra).unwrap();
    assert!(
        h.rt.log
            .iter()
            .any(|l| l == "visit Accra, Ghana: still there"),
        "{:?}",
        h.rt.log
    );
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 background.done {"ok":true,"what":"visit"}"#
    );
}

const ROAMER: &str = r#"
app Roamer {
  state said = "nothing yet"
  view {
    Column {
      Text("said {said}")
      Text(if ESim.available() { "can take an eSIM" } else { "no eSIM" })
      Button("Install") {
        said = match await ESim.install("LPA:1$smdp.example.com$ABC-123") {
          .installed => "installed"
          .handedOff => "finish in settings"
          .cancelled => "cancelled"
          .failed => "failed"
          .unsupported => "unsupported"
        }
      }
      Button("Settings") { ESim.openSettings() }
    }
  }
}
"#;

/// A phone that answers eSIM installs with a cancel.
struct Roaming;

impl crate::Native for Roaming {
    fn call(&mut self, _: u64, module: &str, name: &str, args: &str) -> crate::NativeAnswer {
        match (module, name) {
            ("esim", "install") => {
                assert_eq!(args, r#"{"code":"LPA:1$smdp.example.com$ABC-123"}"#);
                crate::NativeAnswer::Now("\"cancelled\"".into())
            }
            ("esim", "available") => crate::NativeAnswer::Now("true".into()),
            _ => crate::NativeAnswer::Missing,
        }
    }
}

/// eSIMs (ADR-044): a test says how installs turn out; the phone's own
/// answer is a case of `ESimInstall`.
#[test]
fn esim_installs_turn_out_as_a_test_says() {
    let mut h = inline(ROAMER);
    assert!(h.sees("can take an eSIM"), "{}", h.dump());
    h.tap("Install").unwrap();
    h.pass(0.1);
    assert!(h.sees("said installed"), "{}", h.dump());
    h.rt.will_install_esim(".handedOff").unwrap();
    h.tap("Install").unwrap();
    h.pass(0.1);
    assert!(h.sees("said finish in settings"), "{}", h.dump());
    assert!(h.rt.will_install_esim("maybe").is_err());
    h.rt.will_install_esim("unsupported").unwrap();
    h.pass(0.1);
    assert!(h.sees("no eSIM"), "{}", h.dump());
    h.tap("Settings").unwrap();
    assert_eq!(
        h.rt.handed_off(),
        [
            "installed an eSIM",
            "opened the eSIM setup",
            "opened mobile data settings"
        ]
    );

    let c = twila_types::check_single(ROAMER);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Roaming));
    h.launch();
    h.tap("Install").unwrap();
    h.pass(0.1);
    assert!(h.sees("said cancelled"), "{}", h.dump());
}
/// An app with a chart that picks a day, a QR code that follows a field
/// and a ring.
fn graphics_app() -> Headless {
    let src = r#"
app Usage {
  state week = true
  state day: Int? = none
  state code = "LPA:1$smdp.example.com$ABC123"
  derived values: List<Float> = if week { [120.0, 64.5, 600.0] } else { [10.0, 20.0] }

  view {
    Column {
      Text(if let d = day { "Day {d}" } else { "No day" })
      Button("Month") { week = false }
      Button("Clear") { day = none }
      Button("Other code") { code = "LPA:1$other.example$XYZ" }
      Chart(values, labels: ["M", "T", "W"], selection: $day, says: "Data used")
      QRCode(code)
      Progress(0.62, style: .ring, label: "3.1 GB left")
    }
  }
}
"#;
    let c = twila_types::check_single(src);
    let errs: Vec<String> = c
        .user_files()
        .flat_map(|(f, _)| c.diagnostics(f))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    h
}

fn node_of(h: &Headless, kind: &str) -> twila_ui_proto::NodeId {
    h.tree
        .nodes
        .iter()
        .find(|(_, n)| n.kind == kind)
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("no {kind}: {}", h.dump()))
}

#[test]
fn a_chart_sends_its_values_heights_and_labels() {
    let h = graphics_app();
    let n = &h.tree.nodes[&node_of(&h, "Chart")];
    let s = |k: &str| n.props.get(k).cloned();
    assert_eq!(s("values"), Some(Prop::Str("120\n64.5\n600".into())));
    assert_eq!(s("heights"), Some(Prop::Str("0.2\n0.1075\n1".into())));
    assert_eq!(s("labels"), Some(Prop::Str("M\nT\nW".into())));
    assert_eq!(s("selection"), Some(Prop::Num(-1.0)));
    assert_eq!(s("selects"), Some(Prop::Bool(true)));
    // The theme's main color unless told otherwise.
    assert_eq!(s("color"), Some(Prop::Token("primary".into())));
    let said = h.spoken();
    for want in [
        "Data used, 3 bars, lowest 64.5, highest 600",
        "M, 120, button",
        "W, 600, button",
        "3.1 GB left, progress, 62%",
        "QR code, image",
    ] {
        assert!(said.contains(&want.to_string()), "{said:?}");
    }
}

#[test]
fn tapping_a_bar_picks_it_and_the_chart_shows_the_pick() {
    let mut h = graphics_app();
    h.tap("W").unwrap();
    assert!(h.sees("Day 2"), "{}", h.dump());
    let id = node_of(&h, "Chart");
    assert_eq!(
        h.tree.nodes[&id].props.get("selection"),
        Some(&Prop::Num(2.0))
    );
    assert!(h.spoken().contains(&"W, 600, selected, button".to_string()));
    // The host's own tap: an index, and -1 for none.
    h.rt.change(id, Prop::Num(-1.0)).unwrap();
    h.sync();
    assert!(h.sees("No day"), "{}", h.dump());
    h.tap("T").unwrap();
    h.tap("Clear").unwrap();
    assert_eq!(
        h.tree.nodes[&id].props.get("selection"),
        Some(&Prop::Num(-1.0))
    );
}

#[test]
fn new_values_send_new_heights() {
    let mut h = graphics_app();
    h.tap("Month").unwrap();
    let n = &h.tree.nodes[&node_of(&h, "Chart")];
    assert_eq!(n.props.get("heights"), Some(&Prop::Str("0.5\n1".into())));
    assert!(
        h.spoken()
            .contains(&"Data used, 2 bars, lowest 10, highest 20".to_string())
    );
}

#[test]
fn a_qr_code_sends_its_modules_and_new_ones_when_its_value_changes() {
    let mut h = graphics_app();
    let id = node_of(&h, "QRCode");
    let modules = |h: &Headless| match h.tree.nodes[&id].props.get("modules") {
        Some(Prop::Str(m)) => m.clone(),
        other => panic!("{other:?}"),
    };
    let first = modules(&h);
    assert_eq!(
        Some(first.clone()),
        crate::graphics::modules("LPA:1$smdp.example.com$ABC123")
    );
    // Tests see what it encodes.
    assert!(h.sees("LPA:1$smdp.example.com$ABC123"));
    let n = &h.tree.nodes[&id];
    assert_eq!(n.props.get("color"), Some(&Prop::Color("#000000".into())));
    assert_eq!(
        n.props.get("background"),
        Some(&Prop::Color("#FFFFFF".into()))
    );
    h.tap("Other code").unwrap();
    assert_ne!(modules(&h), first);
    assert_eq!(
        Some(modules(&h)),
        crate::graphics::modules("LPA:1$other.example$XYZ")
    );
}

#[test]
fn a_chart_without_selection_cant_be_tapped() {
    let src = r#"
app A {
  view {
    Chart([1.0, 2.0], labels: ["Mon", "Tue"])
  }
}
"#;
    let c = twila_types::check_single(src);
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    assert!(h.sees("Tue"), "{}", h.dump());
    assert!(h.tap("Tue").unwrap_err().contains("no `selection:`"));
}

/// In dark mode an `Image`'s asset is its `~dark` twin when the app has
/// one (ADR-047), on the first render, after a change, and back in light.
#[test]
fn dark_mode_shows_an_assets_dark_twin() {
    struct Named(&'static [&'static str]);
    impl twila_canvas::Assets for Named {
        fn load(&self, name: &str) -> Option<Vec<u8>> {
            self.0.contains(&name).then(Vec::new)
        }
    }
    let src = "app Demo {\n  state wide = false\n  view {\n    Column {\n      Image(if wide { \"wordmark.png\" } else { \"logo.png\" }, description: \"Logo\")\n      Image(\"mark.png\", description: \"Mark\")\n      Button(\"Wide\") { wide = true }\n    }\n  }\n}\n";
    let c = twila_types::check_single(src);
    for (id, _) in c.user_files() {
        assert!(c.diagnostics(id).is_empty(), "{:?}", c.diagnostics(id));
    }
    let mut h = Headless::new(
        twila_vm::bytecode::compile(twila_mir::lower(&c)),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.assets = Some(std::rc::Rc::new(Named(&[
        "logo.png",
        "logo~dark.png",
        "mark.png",
        "wordmark.png",
        "wordmark~dark.png",
    ])));
    h.launch();
    let has = |h: &Headless, s: &str| h.dump().contains(&format!("source=\"{s}\""));
    assert!(has(&h, "logo.png") && has(&h, "mark.png"), "{}", h.dump());
    h.rt.set_dark(true);
    h.sync();
    assert!(
        has(&h, "logo~dark.png") && has(&h, "mark.png"),
        "{}",
        h.dump()
    );
    h.tap("Wide").unwrap();
    assert!(has(&h, "wordmark~dark.png"), "{}", h.dump());
    h.rt.set_dark(false);
    h.sync();
    assert!(
        has(&h, "wordmark.png") && !has(&h, "wordmark~dark.png"),
        "{}",
        h.dump()
    );
}

/// A `List` a level down in a component fills the screen as one written
/// straight in it does, so its rows show; a list given no room (in a
/// `Column` in a `Scroll`) shows none, headless as on a phone, and a test
/// looking for a row says why.
#[test]
fn a_list_shows_only_with_room() {
    let run = |body: &str| {
        let src = format!(
            "app Demo {{\n  view {{\n    Screen(\"Feed\") {{\n      {body}\n    }}\n  }}\n}}\n\n\
             component Feed(items: List<String>) {{\n  view {{\n    if items.isEmpty {{\n      Text(\"none\")\n    }} else {{\n      List(items) {{ s in\n        Text(s)\n      }}\n    }}\n  }}\n}}\n"
        );
        let c = twila_types::check_single(&src);
        for (id, _) in c.user_files() {
            assert!(c.diagnostics(id).is_empty(), "{:?}", c.diagnostics(id));
        }
        let mut h = Headless::new(
            twila_vm::bytecode::compile(twila_mir::lower(&c)),
            Box::new(MemoryStorage::default()),
            Vec::new(),
        );
        h.launch();
        h
    };
    let h = run("Feed(items: [\"Akwaaba\", \"Medaase\"])");
    assert!(h.sees("Medaase"), "{}", h.dump());
    let h =
        run("Scroll {\n        Column {\n          Feed(items: [\"Akwaaba\"])\n        }\n      }");
    assert!(!h.sees("Akwaaba"));
    let note = h.collapsed_note().expect("a note");
    assert!(note.contains("0 points tall"), "{note}");
}

#[test]
fn on_change_runs_after_a_change_and_the_newest_wins() {
    let mut h = inline(
        r#"
use time

app Find {
  state query = ""
  state runs = 0
  state done = 0
  state last = ""
  state source = "all"
  on change(query) {
    runs += 1
    await time.sleep(0.3)
    done += 1
    last = query
  }
  view {
    TextField("Search", text: $query)
    Text("runs {runs} done {done} for {last}.")
    Button("Opinion") { source = "opinion" }
    Feed(source: source)
  }
}

component Feed(source: String) {
  state loads = 0
  on appear { loads += 1 }
  on change(source) { loads += 1 }
  view {
    Text("{source} loaded {loads}")
  }
}
"#,
    );
    // Not for the first value.
    assert!(h.sees("runs 0 done 0 for ."), "{}", h.dump());
    assert!(h.sees("all loaded 1"), "{}", h.dump());
    let field = h.find("Search", "change").unwrap();
    h.rt.change(field, Prop::Str("a".into())).unwrap();
    h.pass(0.1);
    h.rt.change(field, Prop::Str("ab".into())).unwrap();
    h.pass(1.0);
    // Both started; the first was cancelled while it slept.
    assert!(h.sees("runs 2 done 1 for ab."), "{}", h.dump());
    // A component hears its parameter change.
    h.tap("Opinion").unwrap();
    assert!(h.sees("opinion loaded 2"), "{}", h.dump());
}

#[test]
fn a_web_view_sends_its_headers() {
    let h = inline(
        r#"
app Watch {
  view {
    WebView("https://www.youtube.com/embed/x", headers: ["Referer": "https://news.example.com"])
  }
}
"#,
    );
    let id = h
        .tree
        .walk()
        .into_iter()
        .find(|id| h.tree.nodes[id].kind == "WebView")
        .unwrap();
    assert_eq!(
        h.tree.nodes[&id].props.get("headers"),
        Some(&Prop::Str("Referer: https://news.example.com".into()))
    );
}

#[test]
fn handed_off_text_of_several_lines_is_one_entry_on_the_wire() {
    // A phone sends `handedOff` a line each: shared text with line breaks
    // must come back as one entry.
    let entries = [
        "shared text: Plumber\nTuesday at 10",
        "a \\ b",
        "bought gold",
    ];
    let wire: String = entries
        .iter()
        .map(|s| format!("{}\n", s.replace('\\', "\\\\").replace('\n', "\\n")))
        .collect();
    assert_eq!(wire.lines().count(), 3);
    assert_eq!(crate::handed_off_from_lines(&wire), entries);
}

/// A phone with a heart rate strap nearby (ADR-056): it answers at once
/// and notes each call.
struct Strap(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl crate::Native for Strap {
    fn call(&mut self, _: u64, module: &str, name: &str, args: &str) -> crate::NativeAnswer {
        assert_eq!(module, "bluetooth");
        self.0.borrow_mut().push(format!("{name} {args}"));
        crate::NativeAnswer::Now(match name {
            "read" => "[87]".into(),
            _ => "null".into(),
        })
    }
}

/// Bluetooth on a phone (ADR-056): the runtime sends plain calls, and the
/// phone's events reach `on found` and `on reading`, UUIDs in one form.
#[test]
fn bluetooth_talks_to_the_phone() {
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(
        module("pulse/app/app.twl"),
        Box::new(MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Strap(calls.clone())));
    h.launch();
    h.tap("Scan").unwrap();
    h.pass(0.1);
    let found = r#"{"id":"C0:FF:EE:00:00:01","name":null,"rssi":-50,"services":["0000180d-0000-1000-8000-00805f9b34fb"]}"#;
    h.rt.device_event("bluetooth.found", found).unwrap();
    h.pass(0.1);
    assert!(h.sees("Unnamed device"), "{}", h.dump());
    // The same again says nothing new; the name, in the scan response, does.
    h.rt.device_event("bluetooth.found", found).unwrap();
    h.pass(0.1);
    let named = r#"{"id":"C0:FF:EE:00:00:01","name":"Polar H10","rssi":-50,"services":[]}"#;
    h.rt.device_event("bluetooth.found", named).unwrap();
    h.pass(0.1);
    assert!(
        h.sees("Polar H10") && !h.sees("Unnamed device"),
        "{}",
        h.dump()
    );
    h.tap("Polar H10").unwrap();
    h.pass(0.1);
    assert!(h.sees("Battery 87%"), "{}", h.dump());
    let beat = r#"{"device":"C0:FF:EE:00:00:01","service":"180d","characteristic":"00002a37-0000-1000-8000-00805f9b34fb","bytes":[0,61]}"#;
    h.rt.device_event("bluetooth.reading", beat).unwrap();
    h.pass(0.1);
    assert!(h.sees("61 bpm"), "{}", h.dump());
    let wrong = r#"{"device":"x","characteristic":"2A37","bytes":[300]}"#;
    assert!(h.rt.device_event("bluetooth.reading", wrong).is_err());
    // Back on the list, the strap screen's `on disappear` disconnects.
    h.back().unwrap();
    h.pass(0.1);
    assert_eq!(
        *calls.borrow(),
        [
            r#"scan {"services":[]}"#,
            r#"connect {"device":"C0:FF:EE:00:00:01","timeout":10}"#,
            r#"read {"device":"C0:FF:EE:00:00:01","service":"180F","characteristic":"2A19"}"#,
            r#"subscribe {"device":"C0:FF:EE:00:00:01","service":"180D","characteristic":"2A37"}"#,
            r#"disconnect {"device":"C0:FF:EE:00:00:01"}"#,
        ]
    );
}

const SHOPPER: &str = r#"
app Shopper {
  state said = "nowhere yet"
  state heard = 0
  on stop(stop) {
    heard += 1
    said = if stop.left == none {
      "here {stop.stayed.minutes.round()} min"
    } else {
      "left {stop.id} after {stop.stayed.minutes.round()} min"
    }
  }
  view {
    Column {
      Text("{said}, {heard} heard")
      Text(if Location.watchingStops() { "watching" } else { "not watching" })
      Button("Allow") { await Permissions.ask(.locationAlways) }
      Button("Watch") { Location.watchStops() }
      Button("Quit") { Location.stopWatchingStops() }
    }
  }
}
"#;

/// The stand-in's phone stops and leaves: `on stop` hears both as one
/// stop, once stops are watched and `.locationAlways` is allowed.
#[test]
fn stopping_somewhere_and_leaving_runs_on_stop() {
    let mut h = inline(SHOPPER);
    h.rt.set_location(5.55, -0.18, 20.0);
    h.tap("Watch").unwrap();
    h.rt.stop_here(12.0);
    h.pass(0.1);
    assert!(h.sees("nowhere yet, 0 heard"), "{}", h.dump());
    h.tap("Allow").unwrap();
    h.rt.stop_here(12.0);
    h.pass(0.1);
    assert!(h.sees("here 12 min, 1 heard"), "{}", h.dump());
    // Still there: not news.
    h.rt.stop_here(15.0);
    h.pass(0.1);
    assert!(h.sees("1 heard"), "{}", h.dump());
    h.rt.leave_here();
    h.pass(0.1);
    assert!(h.sees("after 12 min, 2 heard"), "{}", h.dump());
    h.rt.leave_here();
    h.pass(0.1);
    assert!(h.sees("2 heard"), "{}", h.dump());
    // Across town with no word of leaving: it leaves one, stops at the other.
    h.rt.stop_here(5.0);
    h.rt.set_location(5.65, -0.10, 20.0);
    h.rt.stop_here(5.0);
    h.pass(0.1);
    assert!(h.sees("here 5 min, 5 heard"), "{}", h.dump());
    h.tap("Quit").unwrap();
    h.rt.leave_here();
    h.pass(0.1);
    assert!(h.sees("5 heard"), "{}", h.dump());
    let handed = h.rt.handed_off();
    assert_eq!(handed[0], "watching stops");
    assert_eq!(handed.last().unwrap(), "stopped watching stops");
}

/// On a phone: the switch goes at launch and when it changes, a stop wakes
/// the app, a closed app remembers which one it was at, and a short one
/// told only as it ends is dropped.
#[test]
fn the_phone_tells_a_closed_app_of_its_stops() {
    let c = twila_types::check_single(SHOPPER);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m.clone(), Box::new(MemoryStorage::default()), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.launch();
    h.tap("Watch").unwrap();
    assert_eq!(
        calls.borrow().last().unwrap(),
        r#"0 location.stops {"on":true,"after":300}"#
    );
    let done = r#"0 background.done {"ok":true,"what":"stop"}"#;
    h.rt.device_event(
        "stop",
        r#"{"latitude":5.55,"longitude":-0.18,"arrived":1000}"#,
    )
    .unwrap();
    h.pass(0.1);
    assert!(h.sees("1 heard"), "{}", h.dump());
    assert_eq!(calls.borrow().last().unwrap(), done);

    let kept = h.rt.storage_snapshot();
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = Headless::new(m, Box::new(kept), Vec::new());
    h.rt.stand_in = None;
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.rt.launch_in_background();
    h.rt.device_event(
        "stop",
        r#"{"latitude":5.5502,"longitude":-0.1801,"arrived":1010,"left":2500}"#,
    )
    .unwrap();
    h.rt.device_event(
        "stop",
        r#"{"latitude":5.7,"longitude":-0.1801,"arrived":3000,"left":3100}"#,
    )
    .unwrap();
    assert_eq!(calls.borrow().last().unwrap(), done);
    assert!(
        h.rt.log.iter().any(|l| l == "stop: nothing new"),
        "{:?}",
        h.rt.log
    );
    h.launch();
    h.pass(0.1);
    assert!(h.rt.device_event("stop", "{}").is_err());
}

const PAINTED: &str = r##"
theme {
  color primary = #112233 / #AABBCC
  color mint = #00AA77 / #77FFCC
}
app Painted {
  view {
    Column {
      Text("Balance", color: .primary)
      Text(if Appearance.isDark() { "it is dark" } else { "it is light" })
      Button("Orange") { Appearance.setColor(.primary, light: Color.rgb(200, green: 80, blue: 0)) }
      Button("Mint") { Appearance.setColor(.primary, light: .mint) }
      Button("Dark") { Appearance.setMode(.dark) }
      Button("System") { Appearance.setMode(.system) }
      Button("Reset") { Appearance.reset() }
    }
  }
}
"##;

/// The person's own colors go over the theme's, in the views and in the
/// palette the host draws its own parts with, and are kept for next time.
#[test]
fn a_person_picks_the_apps_colors_and_mode() {
    let c = twila_types::check_single(PAINTED);
    let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
    let mut h = Headless::new(m.clone(), Box::new(MemoryStorage::default()), Vec::new());
    h.launch();
    assert!(h.dump().contains("#112233"), "{}", h.dump());
    h.tap("Orange").unwrap();
    h.pass(0.1);
    assert!(h.dump().contains("#C85000"), "{}", h.dump());
    assert!(h.rt.palette().contains("primary #C85000"));
    h.tap("Mint").unwrap();
    h.tap("Dark").unwrap();
    h.pass(0.1);
    assert!(h.sees("it is dark"), "{}", h.dump());
    assert!(h.rt.palette().contains("primary #77FFCC"));
    // The phone goes light: the app stays as the person has it.
    h.rt.set_dark(true);
    h.rt.set_dark(false);
    assert!(h.rt.dark());

    let kept = h.rt.storage_snapshot();
    let mut h = Headless::new(m, Box::new(kept), Vec::new());
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    h.rt.native = Some(Box::new(Phone(calls.clone())));
    h.launch();
    assert!(h.dump().contains("#77FFCC"), "{}", h.dump());
    assert!(
        calls
            .borrow()
            .contains(&r#"0 appearance.changed {"mode":"dark","dark":true}"#.to_string()),
        "{:?}",
        calls.borrow()
    );
    h.tap("System").unwrap();
    h.pass(0.1);
    assert!(h.sees("it is light"), "{}", h.dump());
    h.tap("Reset").unwrap();
    h.pass(0.1);
    assert!(h.rt.palette().contains("primary #112233"));
}

/// A map's route goes to the host in order, and a pin's own color.
#[test]
fn a_map_draws_a_route_and_colored_pins() {
    let mut h = inline(
        r#"
theme { color mint = #00AA77 }
app Walk {
  state center = Location(latitude: 5.55, longitude: -0.18)
  state way: List<Location> = []
  view {
    Column {
      Map(center: $center, pins: [Pin("Osu", location: center, color: .mint), Pin("Labone", location: center)], route: way, height: 200)
      Button("Go") { way = [center, Location(latitude: 5.56, longitude: -0.17)] }
    }
  }
}
"#,
    );
    let map = |h: &Headless| {
        let n = h.tree.nodes.values().find(|n| n.kind == "Map").unwrap();
        (n.props.get("pins").cloned(), n.props.get("route").cloned())
    };
    let (pins, route) = map(&h);
    assert_eq!(
        pins,
        Some(Prop::Str(
            "5.55\t-0.18\tOsu\t\t#00AA77\n5.55\t-0.18\tLabone\t".into()
        ))
    );
    assert!(route.is_none_or(|r| r == Prop::Str(String::new())));
    h.tap("Go").unwrap();
    h.pass(0.1);
    assert_eq!(
        map(&h).1,
        Some(Prop::Str("5.55\t-0.18\n5.56\t-0.17".into()))
    );
}
