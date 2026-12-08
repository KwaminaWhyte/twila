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
    let mut d = Driver::new(vec![PathBuf::from("main.twl")]);
    d.set_file("main.twl".into(), "fn f() -> Int {\n  \"one\"\n}\n".into());
    assert_eq!(codes(&d), ["E0201"]);
    d.set_file("main.twl".into(), "fn f() -> Int {\n  1\n}\n".into());
    assert!(codes(&d).is_empty());
}

#[test]
fn imports_follow_other_files() {
    let mut d = Driver::new(vec![PathBuf::from("main.twl")]);
    d.set_file(
        "main.twl".into(),
        "use \"./models\" { Todo }\nfn f(t: Todo) -> String {\n  t.title\n}\n".into(),
    );
    d.set_file(
        "models.twl".into(),
        "pub type Todo {\n  pub title: Int\n}\n".into(),
    );
    assert_eq!(codes(&d), ["E0201"]);
    d.set_file(
        "models.twl".into(),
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
    let mut d = Driver::with_db(db);
    d.set_programs(vec![vec![PathBuf::from("main.twl")]]);
    d.set_file("main.twl".into(), "use \"./a\" { A }\nlet x = A()\n".into());
    d.set_file("a.twl".into(), "pub type A {\n}\n".into());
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
        "main.twl, a.twl and std: {:?}",
        log.lock().unwrap()
    );

    log.lock().unwrap().clear();
    d.checked();
    assert!(
        log.lock().unwrap().is_empty(),
        "nothing changed, nothing reruns"
    );

    d.set_file("main.twl".into(), "use \"./a\" { A }\nlet y = A()\n".into());
    d.checked();
    assert_eq!(parses(&log), 1, "{:?}", log.lock().unwrap());
}

/// Two apps share a model file: each is its own program, as `twila check`
/// groups them, and the shared file is parsed once and reported once.
#[test]
fn a_workspace_holds_each_program() {
    let files: Vec<PathBuf> = ["a.twl", "b.twl", "model.twl"].map(PathBuf::from).to_vec();
    let texts = [
        "use \"./model\" { Item }\napp A {\n  state n = Item(v: 1)\n  view {\n    Text(\"a\")\n  }\n}\n",
        "use \"./model\" { Item }\napp B {\n  state n = Item(v: 2)\n  view {\n    Text(\"b\")\n  }\n}\n",
        "pub type Item {\n  pub v: Int\n}\n",
    ];
    let mut d = Driver::workspace();
    for (f, t) in files.iter().zip(texts) {
        d.set_file(f.clone(), t.to_string());
    }
    let read = |p: &std::path::Path| {
        files
            .iter()
            .position(|f| f == p)
            .map(|i| texts[i].to_string())
    };
    let programs = crate::workspace::programs(&files, &read);
    assert_eq!(
        programs,
        [vec![PathBuf::from("a.twl")], vec![PathBuf::from("b.twl")]]
    );
    d.set_programs(programs);
    assert!(codes(&d).is_empty(), "{:?}", codes(&d));
    let reported: Vec<PathBuf> = d.diagnostics().into_iter().map(|(p, _)| p).collect();
    assert_eq!(reported.len(), 3, "model.twl once: {reported:?}");

    d.set_file(
        "model.twl".into(),
        "pub type Item {\n  pub v: String\n}\n".into(),
    );
    assert_eq!(codes(&d), ["E0201", "E0201"], "both apps see the change");

    // A "what if" check changes nothing the driver holds.
    let tried = d.checked_with(0, std::path::Path::new("a.twl"), "app A {\n}\n");
    assert!(tried.user_files().count() == 1);
    assert_eq!(codes(&d), ["E0201", "E0201"]);
}
