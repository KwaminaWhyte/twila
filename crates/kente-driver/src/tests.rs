use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::{Database, Driver};

fn codes(d: &Driver) -> Vec<String> {
    d.diagnostics()
        .into_iter()
        .flat_map(|(_, ds)| ds.into_iter().map(|d| d.code.to_string()))
        .collect()
}

#[test]
fn edits_update_the_diagnostics() {
    let mut d = Driver::new(vec![PathBuf::from("main.kn")]);
    d.set_file("main.kn".into(), "fn f() -> Int {\n  \"one\"\n}\n".into());
    assert_eq!(codes(&d), ["E0201"]);
    d.set_file("main.kn".into(), "fn f() -> Int {\n  1\n}\n".into());
    assert!(codes(&d).is_empty());
}

#[test]
fn imports_follow_other_files() {
    let mut d = Driver::new(vec![PathBuf::from("main.kn")]);
    d.set_file(
        "main.kn".into(),
        "use \"./models\" { Todo }\nfn f(t: Todo) -> String {\n  t.title\n}\n".into(),
    );
    d.set_file(
        "models.kn".into(),
        "pub type Todo {\n  pub title: Int\n}\n".into(),
    );
    assert_eq!(codes(&d), ["E0201"]);
    d.set_file(
        "models.kn".into(),
        "pub type Todo {\n  pub title: String\n}\n".into(),
    );
    assert!(codes(&d).is_empty(), "{:?}", codes(&d));
}

#[test]
fn an_edit_reparses_only_that_file() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = log.clone();
    let db = Database {
        storage: salsa::Storage::new(Some(Box::new(move |event: salsa::Event| {
            if let salsa::EventKind::WillExecute { database_key } = event.kind {
                sink.lock().unwrap().push(format!("{database_key:?}"));
            }
        }))),
    };
    let mut d = Driver::with_db(db, vec![PathBuf::from("main.kn")]);
    d.set_file("main.kn".into(), "use \"./a\" { A }\nlet x = A()\n".into());
    d.set_file("a.kn".into(), "pub type A {\n}\n".into());
    d.checked();
    let parses = |log: &Mutex<Vec<String>>| {
        log.lock()
            .unwrap()
            .iter()
            .filter(|k| k.starts_with("parse("))
            .count()
    };
    assert_eq!(
        parses(&log),
        3,
        "main.kn, a.kn and std: {:?}",
        log.lock().unwrap()
    );

    log.lock().unwrap().clear();
    d.checked();
    assert!(
        log.lock().unwrap().is_empty(),
        "nothing changed, nothing reruns"
    );

    d.set_file("main.kn".into(), "use \"./a\" { A }\nlet y = A()\n".into());
    d.checked();
    assert_eq!(parses(&log), 1, "{:?}", log.lock().unwrap());
}
