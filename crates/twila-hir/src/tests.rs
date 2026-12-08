use std::path::{Path, PathBuf};

use crate::Program;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn render(p: &Program) -> String {
    let mut out = String::new();
    for f in &p.files {
        for d in f.diagnostics() {
            out.push_str(&twila_diagnostics::render(
                d,
                &f.path.to_string_lossy(),
                &f.text,
                Default::default(),
            ));
        }
    }
    out
}

#[test]
fn examples_resolve_without_errors() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo().join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
        .collect();
    files.sort();
    for f in files {
        let p = Program::load_files(std::slice::from_ref(&f));
        let errors = render(&p);
        assert!(errors.is_empty(), "{}:\n{errors}", f.display());
    }
}

use crate::hir::{Expr, ItemKind, MemberKind, MemberRef, Res};

/// The resolution of every `Expr::Name` with this text, in source order.
fn resolutions(p: &Program, text: &str) -> Vec<Res> {
    let m = &p.files[0].module;
    let mut out: Vec<(u32, Res)> = m
        .exprs
        .iter()
        .zip(&m.expr_spans)
        .filter_map(|(e, s)| match e {
            Expr::Name { name, res } if name.text == text => Some((s.start, res.clone())),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(s, _)| *s);
    out.into_iter().map(|(_, r)| r).collect()
}

fn no_errors(src: &str) -> Program {
    let p = Program::single(src);
    let errors = render(&p);
    assert!(errors.is_empty(), "{errors}");
    p
}

#[test]
fn state_resolves_to_the_member_everywhere() {
    let p = no_errors(&std::fs::read_to_string(repo().join("examples/counter.twl")).unwrap());
    let r = resolutions(&p, "count");
    assert_eq!(r.len(), 4);
    assert!(
        r.iter()
            .all(|r| matches!(r, Res::UiMember(_, _, MemberRef::Member(0)))),
        "{r:?}"
    );
}

#[test]
fn it_becomes_the_closure_parameter() {
    let p = no_errors("fn f(xs: List<Int>) -> List<Int> {\n  xs.filter { it > 1 }\n}\n");
    let m = &p.files[0].module;
    let closure = m
        .exprs
        .iter()
        .find_map(|e| match e {
            Expr::Closure {
                params,
                implicit_it,
                ..
            } => Some((params.clone(), *implicit_it)),
            _ => None,
        })
        .unwrap();
    assert!(closure.1);
    assert_eq!(resolutions(&p, "it"), vec![Res::Local(closure.0[0])]);
}

#[test]
fn locals_shadow_and_scopes_end() {
    let p = no_errors(
        "let x = 1\nfn f() -> Int {\n  let a = x\n  let x = 2\n  if true {\n    let x = 3\n    a + x\n  }\n  x\n}\n",
    );
    let r = resolutions(&p, "x");
    // `let a = x` reads the constant, `a + x` the inner `x = 3`, the last `x` the local `x = 2`.
    let [Res::Item(..), Res::Local(inner), Res::Local(outer)] = r.as_slice() else {
        panic!("{r:?}");
    };
    assert_ne!(inner, outer);
    assert_eq!(p.files[0].module.local(*outer).name.span.start, 44);
}

#[test]
fn bindings_catch_and_match_names() {
    let p = no_errors(&std::fs::read_to_string(repo().join("examples/checkout.twl")).unwrap());
    assert!(
        resolutions(&p, "e")
            .iter()
            .all(|r| matches!(r, Res::Local(_)))
    );
    assert!(
        resolutions(&p, "receipt")
            .iter()
            .all(|r| matches!(r, Res::Local(_)))
    );
    assert!(matches!(resolutions(&p, "http")[0], Res::Module("http")));
    let p = no_errors(&std::fs::read_to_string(repo().join("examples/todos.twl")).unwrap());
    let m = &p.files[0].module;
    assert!(m.exprs.iter().any(|e| matches!(e, Expr::Binding(_))));
    assert!(m.locals.iter().any(|l| l.name.text == "todo" && l.binding));
}

#[test]
fn app_state_is_found_from_screens() {
    let p = no_errors(&std::fs::read_to_string(repo().join("examples/dodge.twl")).unwrap());
    let ItemKind::Ui(app) = &p.files[0].module.items[0].kind else {
        panic!()
    };
    assert!(matches!(
        &app.members[0].kind,
        MemberKind::State { stored: true, .. }
    ));
    assert!(matches!(resolutions(&p, "dt")[0], Res::Local(_)));
    assert!(matches!(resolutions(&p, "input")[0], Res::Builtin(_)));
}

#[test]
fn files_import_each_other() {
    let files = [
        (
            "app/main.twl",
            "use \"./models\" { Todo }\nuse \"./ui/rows\" { TodoRow }\n\nscreen Home(todos: List<Todo>) {\n  view {\n    List(todos) { t in TodoRow(t) }\n  }\n}\n",
        ),
        ("app/models.twl", "pub type Todo {\n  title: String\n}\n"),
        (
            "app/ui/rows.twl",
            "use \"../models\" { Todo }\n\npub component TodoRow(todo: Todo) {\n  view {\n    Text(todo.title)\n  }\n}\n",
        ),
    ];
    let p = Program::load(&[PathBuf::from("app/main.twl")], &|path| {
        files
            .iter()
            .find(|(n, _)| Path::new(n) == path)
            .map(|(_, t)| t.to_string())
    });
    assert_eq!(p.files.len(), 3);
    let errors = render(&p);
    assert!(errors.is_empty(), "{errors}");
    assert!(matches!(resolutions(&p, "TodoRow")[0], Res::Item(f, _) if f.0 == 2));
}

/// Name resolution must never crash on broken code. (Slow in debug builds:
/// about 2 ms a file. Release checks 7,000 lines in 20 ms.)
#[test]
fn survives_every_single_character_deletion() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo().join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
        .collect();
    files.push(repo().join("crates/twila-syntax/test_data/tour.twl"));
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for (i, ch) in text.char_indices().filter(|(_, c)| !c.is_whitespace()) {
            let mut broken = text.clone();
            broken.replace_range(i..i + ch.len_utf8(), "");
            Program::single(&broken);
        }
    }
}

#[test]
fn text_escapes_become_characters() {
    let u = crate::lower::unescape;
    assert_eq!(u(r"a\nb\tc"), "a\nb\tc");
    assert_eq!(u(r#"\"q\" \\ \{x\}"#), r#""q" \ {x}"#);
    assert_eq!(u(r"\u{1F600}!"), "\u{1F600}!");
    // Unknown escapes were reported by the lexer; they stay as written.
    assert_eq!(u(r"\q"), r"\q");
}

#[test]
fn secure_marks_stored_state_and_stays_a_name() {
    let p = no_errors(
        "app Bank {\n  secure stored state token: String? = none\n  stored state secure = false\n  state plain = 1\n\n  view {\n    Text(\"hi\")\n  }\n}\n",
    );
    let ItemKind::Ui(app) = &p.files[0].module.items[0].kind else {
        panic!()
    };
    let flags: Vec<(bool, bool)> = app
        .members
        .iter()
        .filter_map(|m| match &m.kind {
            MemberKind::State { stored, secure, .. } => Some((*stored, *secure)),
            _ => None,
        })
        .collect();
    assert_eq!(flags, vec![(true, true), (true, false), (false, false)]);
}
