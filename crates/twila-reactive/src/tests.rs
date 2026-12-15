use twila_mir::{Program, Reads};

fn plan(src: &str) -> Program {
    let c = twila_types::check_single(src);
    super::plan(twila_mir::lower(&c))
}

/// The reads of every function named `name`, in order.
fn reads(p: &Program, name: &str) -> Vec<Reads> {
    p.fns
        .iter()
        .filter(|f| f.name == name)
        .filter_map(|f| f.reads)
        .map(|i| p.reads[i as usize].clone())
        .collect()
}

fn member(p: &Program, ui: &str, name: &str) -> u32 {
    p.ui(p.ui_named(ui).unwrap()).member(name).unwrap()
}

#[test]
fn a_text_that_reads_state_becomes_a_spot() {
    let p = plan(
        r#"
app Counter {
  state count = 0
  state other = 0

  view {
    Column(gap: 16) {
      Text("Tapped {count} times")
      Button("Tap me") { count += 1 }
    }
  }
}
"#,
    );
    let count = member(&p, "Counter", "count");
    let spots: Vec<_> = p.fns.iter().filter(|f| f.spot).collect();
    assert_eq!(spots.len(), 1, "one spot: the text");
    let r = &p.reads[spots[0].reads.unwrap() as usize];
    assert_eq!(r.state, vec![count]);
    assert!(!r.any);
    assert!(r.this.is_some(), "it captures the instance");
    // Neither the view nor the block has anything that shapes it.
    for name in ["Counter.view", "Counter.view.closure"] {
        for r in reads(&p, name) {
            assert!(r.state.is_empty() && !r.any, "{name}: {r:?}");
        }
    }
}

#[test]
fn an_if_on_state_shapes_its_block_through_derived() {
    let p = plan(
        r#"
app Counter {
  state count = 0
  derived big = count > 10

  view {
    Column {
      if big {
        Text("big")
      }
    }
  }
}
"#,
    );
    let count = member(&p, "Counter", "count");
    let blocks: Vec<Reads> = p
        .fns
        .iter()
        .filter(|f| f.reads.is_some() && !f.spot && f.name != "Counter.view")
        .map(|f| p.reads[f.reads.unwrap() as usize].clone())
        .collect();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].state, vec![count], "`big` is `count`");
    assert!(p.fns.iter().all(|f| !f.spot), "no spot: the text is fixed");
}

#[test]
fn bindings_and_member_functions() {
    let p = plan(
        r#"
app Form {
  state name = ""
  state shown = 0

  view {
    Column {
      TextField("Name", text: $name)
      Button("Save", enabled: valid()) { shown += 1 }
    }
  }

  fn valid() -> Bool {
    !name.isEmpty
  }
}
"#,
    );
    let name = member(&p, "Form", "name");
    let spots: Vec<Reads> = p
        .fns
        .iter()
        .filter(|f| f.spot)
        .map(|f| p.reads[f.reads.unwrap() as usize].clone())
        .collect();
    assert_eq!(spots.len(), 1, "`enabled:` is a spot, the binding isn't");
    assert_eq!(spots[0].state, vec![name], "through `valid()`");
}

#[test]
fn app_state_read_from_a_screen() {
    let p = plan(
        r#"
app Shop {
  state basket = 0
  start Home()
}

screen Home {
  view {
    Text("{app.basket} in the basket")
  }
}
"#,
    );
    let basket = member(&p, "Shop", "basket");
    let spot = p.fns.iter().find(|f| f.spot).expect("a spot");
    let r = &p.reads[spot.reads.unwrap() as usize];
    assert_eq!(r.app, vec![basket]);
    assert!(r.state.is_empty());
}

#[test]
fn examples_plan() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|x| x == "twl") {
            let src = std::fs::read_to_string(&path).unwrap();
            let p = plan(&src);
            for u in &p.uis {
                if let Some(v) = u.view {
                    assert!(p.func(v).reads.is_some(), "{}", path.display());
                }
            }
        }
    }
}

/// A view that reads a stored entity's table re-runs when the table changes.
#[test]
fn table_reads_are_tracked() {
    let c = twila_types::check_single(
        r#"
stored entity Note {
  id: Id = Id.new()
  var title: String
}

app Notes {
  view {
    Text("{Note.count} notes")
  }
}
"#,
    );
    let p = crate::plan(twila_mir::lower(&c));
    assert!(p.reads.iter().any(|r| r.tables == vec![0]), "{:?}", p.reads);
}

/// The buttons in a screen's bar and a list's `sections:` say what they
/// read. Without it the screen they're on ran again after every change.
#[test]
fn bars_and_sections_say_what_they_read() {
    let p = plan(
        r#"
app Notes {
  state names = ["Ama", "Kofi"]
  state editing = false
  state letters = 1

  view {
    Screen(title: "Notes", trailing: { if editing { Button("Done") { editing = false } } }) {
      List(names, sections: { it.take(letters) }) { n in Text(n) }
    }
  }
}
"#,
    );
    let editing = member(&p, "Notes", "editing");
    let letters = member(&p, "Notes", "letters");
    let all: Vec<Vec<u32>> = p.reads.iter().map(|r| r.state.clone()).collect();
    assert!(all.contains(&vec![editing]), "the bar: {all:?}");
    assert!(all.contains(&vec![letters]), "the sections: {all:?}");
    for r in &p.reads {
        assert!(!r.any, "nothing here reads anything else: {r:?}");
    }
}
