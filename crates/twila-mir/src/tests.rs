use std::path::PathBuf;

use crate::{Expr, Program};

fn examples() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
        .collect();
    out.sort();
    out
}

fn traps(p: &Program) -> Vec<String> {
    let mut out = Vec::new();
    for f in &p.fns {
        f.body.walk(&mut |e| {
            if let Expr::Trap(m) = e {
                out.push(format!("{}: {m}", f.name));
            }
        });
    }
    out
}

#[test]
fn examples_lower_without_traps() {
    for path in examples() {
        let c = twila_types::check_files(std::slice::from_ref(&path));
        let p = crate::lower(&c);
        assert!(!p.fns.is_empty());
        let t = traps(&p);
        assert!(t.is_empty(), "{}:\n{}", path.display(), t.join("\n"));
    }
}

#[test]
fn counter_has_its_state_and_view() {
    let c = twila_types::check_single(
        "app Counter {\n  state count = 0\n  view {\n    Button(\"Tap\") { count += 1 }\n  }\n}\n",
    );
    let p = crate::lower(&c);
    let app = p.ui(p.app.unwrap());
    assert_eq!(app.name, "Counter");
    assert_eq!(app.member("count"), Some(0));
    let view = p.func(app.view.unwrap());
    let shown = format!("{:?}", view.body);
    assert!(shown.contains("View(\"Button\""), "{shown}");
    // The action is a closure capturing the instance (slot 0).
    assert!(shown.contains("Closure("), "{shown}");
}

#[test]
fn captured_vars_are_boxed() {
    let c = twila_types::check_single(
        "fn f() -> Int {\n  var n = 0\n  let add = { n += 1 }\n  add()\n  n\n}\n",
    );
    let p = crate::lower(&c);
    let f = p.fns.iter().find(|f| f.name == "f").unwrap();
    assert!(
        f.locals.iter().any(|l| l.name == "n" && l.boxed),
        "{:?}",
        f.locals
    );
}

/// `Payee.filter { ... }` hands SQLite the comparisons of indexed fields
/// with values worked out at the call, and leaves the rest to the test.
#[test]
fn table_queries_carry_their_indexed_conditions() {
    let c = twila_types::check_single(
        r#"
stored entity Payee {
  id: Id = Id.new()
  indexed var name: String
  indexed var age: Int = 0
  var phone: String = ""
}

app Demo {
  state q = ""

  view {
    Column {
      for p in Payee.filter { it.name.contains(q) && 30 < it.age && it.phone == q } {
        Text(p.name)
      }
      for p in Payee.filter { it.name.lowercase() == q || it.age == 3 } {
        Text(p.name)
      }
    }
  }
}
"#,
    );
    let p = crate::lower(&c);
    let mut plans = Vec::new();
    for f in &p.fns {
        f.body.walk(&mut |e| {
            if let Expr::Call {
                callee: crate::Callee::Builtin(m, n),
                args,
                ..
            } = e
                && m == "table"
                && n == "filter"
            {
                plans.push(format!("{:?}", args.last()));
            }
        });
    }
    assert_eq!(plans.len(), 2, "{plans:?}");
    // name contains q; age > 30 (flipped); `phone` isn't indexed.
    assert!(
        plans[0].contains("\"name\"") && plans[0].contains("\"contains\""),
        "{}",
        plans[0]
    );
    assert!(
        plans[0].contains("\"age\"") && plans[0].contains("\">\"") && !plans[0].contains("phone"),
        "{}",
        plans[0]
    );
    // `||` and a method on the field: nothing for SQLite.
    assert_eq!(plans[1], "Some(Some(List([])))");
}
