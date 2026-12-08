use std::path::PathBuf;

use crate::check_files;

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

#[test]
fn std_has_only_the_expected_name_error() {
    let c = crate::check_single("");
    let std = &c.program.files[c.std.index()];
    let codes: Vec<&str> = std.diagnostics().iter().map(|d| d.code).collect();
    assert!(codes.iter().all(|c| *c == "E0104"), "{codes:?}");
}

#[test]
fn examples_type_check() {
    for entry in std::fs::read_dir(examples()).unwrap() {
        let mut path = entry.unwrap().path();
        // A project folder: its code in `app/` (`bank/app/app.twl`, ADR-046).
        if path.is_dir() {
            path = path.join("app/app.twl");
        }
        if !path.is_file() || path.extension().is_none_or(|e| e != "twl") {
            continue;
        }
        let c = check_files(std::slice::from_ref(&path));
        let mut msgs = Vec::new();
        for (id, f) in c.user_files() {
            for d in c.diagnostics(id) {
                msgs.push(twila_diagnostics::render(
                    d,
                    &f.path.to_string_lossy(),
                    &f.text,
                    Default::default(),
                ));
            }
        }
        assert!(msgs.is_empty(), "{}:\n{}", path.display(), msgs.join("\n"));
    }
}

fn broken_versions(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    // Every third character deleted (all of them takes 40 s in debug builds;
    // the parser's own test and the fuzzer cover the rest).
    let chars = text.char_indices().filter(|(_, c)| !c.is_whitespace());
    for (i, ch) in chars.step_by(3) {
        let mut broken = text.to_string();
        broken.replace_range(i..i + ch.len_utf8(), "");
        out.push(broken);
    }
    // Every line deleted.
    let lines: Vec<&str> = text.lines().collect();
    for i in 0..lines.len() {
        let mut l = lines.clone();
        l.remove(i);
        out.push(l.join("\n"));
    }
    out
}

/// The checker must never crash on broken code.
#[test]
fn survives_broken_examples() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(examples())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
        .collect();
    files.push(examples().join("../crates/twila-syntax/test_data/tour.twl"));
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for broken in broken_versions(&text) {
            crate::check_single(&broken);
        }
    }
}

fn errors_in(text: &str) -> Vec<String> {
    let c = crate::check_single(text);
    c.user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

#[test]
fn valid_programs_have_no_errors() {
    let programs = [
        // Generics with a bound, and key paths.
        "interface Priced {\n  price: Float\n}\ntype Item: Priced {\n  price: Float\n}\nfn total<T: Priced>(items: List<T>) -> Float {\n  items.sum(.price)\n}\nfn main() -> Float {\n  total([Item(price: 2)])\n}\n",
        // Optionals: `??`, `?.`, `if let`, `none`.
        "type User {\n  name: String\n}\nfn name(user: User?) -> String {\n  if let u = user {\n    return u.name\n  }\n  user?.name ?? \"nobody\"\n}\nfn none_user() -> User? {\n  none\n}\n",
        // Closures infer from the list; `it`; `map` gives a new element type.
        "fn f(xs: List<Int>) -> List<String> {\n  xs.filter { it > 1 }.map { x in \"{x}\" }\n}\n",
        // Matching with values, and exhaustiveness through `_`.
        "enum Shape {\n  circle(radius: Float)\n  square(side: Float)\n}\nfn area(s: Shape) -> Float {\n  match s {\n    .circle(r) => r * r * 3.14\n    .square(side) => side * side\n  }\n}\nfn name(n: Int) -> String {\n  match n {\n    1 => \"one\"\n    _ => \"many\"\n  }\n}\n",
        // `catch` with a fallback, and `try` in a fn that fails the same way.
        "fn parse(text: String) -> Int ! ParseError {\n  try Int.parse(text)\n}\nfn safe(text: String) -> Int {\n  parse(text) catch { 0 }\n}\n",
        // `with` on a type, `var` changes, entity fields.
        "type Todo {\n  title: String\n  done: Bool = false\n}\nentity Player {\n  var score: Int = 0\n}\nfn f(todo: Todo, p: Player) -> Todo {\n  var t = todo\n  t = t.with(done: true)\n  p.score += 1\n  t\n}\n",
        // Bindings, components, and views with common arguments.
        "component TodoRow(title: String, bind done: Bool) {\n  view {\n    Row {\n      Checkbox(checked: $done)\n      Text(title, strike: done, padding: 8)\n    }\n  }\n}\nscreen Home {\n  state done = false\n  view {\n    TodoRow(title: \"Milk\", done: $done)\n  }\n}\n",
        // Values go into `background`, and its result comes back.
        "type Photo {\n  size: Int\n}\nscreen Gallery {\n  state total = 0\n  on appear {\n    let photos = [Photo(size: 2)]\n    total = await background {\n      let sizes = photos.map { p in p.size * 2 }\n      sizes.sum { it }\n    }\n  }\n  view {\n    Text(\"{total}\")\n  }\n}\n",
        // A `derived` with its type written may mention itself (E0205's fix-it).
        "screen Home {\n  derived n: Int = n + 1\n  view {\n    Text(\"{n}\")\n  }\n}\n",
        // In a view, an `if` that's an argument or a `let` gives a value;
        // one on its own line builds views.
        "screen Home {\n  state lit = false\n  view {\n    let label = if lit { \"on\" } else { \"off\" }\n    Column(background: if lit { .accent } else { .background }) {\n      Text(if lit { \"yes\" } else { \"no\" })\n      Text(label)\n      if lit {\n        Text(\"shown\")\n      }\n    }\n  }\n}\n",
        // A binding to app state, through a field and an index.
        "type Card {\n  frozen: Bool = false\n}\napp Bank {\n  state cards = [Card()]\n  state alerts = true\n  start Home()\n}\nscreen Home {\n  view {\n    Toggle(\"Alerts\", on: $app.alerts)\n    Toggle(\"Freeze\", on: $app.cards[0].frozen)\n  }\n}\n",
        // Theme tokens may be named like keywords; they're used as `.name`.
        "theme {\n  color background = #F6F5F1 / #0E1420\n}\nscreen Home {\n  view {\n    Column(background: .background) {\n      Text(\"hi\")\n    }\n  }\n}\n",
        // A case takes its enum from the other side of `==`, in a closure too.
        "enum K {\n  a\n  b\n}\ntype T {\n  k: K\n}\nfn f(ts: List<T>, all: Bool) -> List<T> {\n  ts.filter { .b != it.k && (all || it.k == .a) }\n}\n",
        // A tab names its label and icon; the content is anything.
        "component HomeTab {\n  view {\n    Screen(title: \"Home\") {\n      Text(\"hi\")\n    }\n  }\n}\nscreen Main {\n  view {\n    Tabs {\n      Tab(\"Home\", icon: \"house\") {\n        HomeTab()\n      }\n      Tab(\"More\") {\n        Text(\"more\")\n      }\n    }\n  }\n}\n",
    ];
    for p in programs {
        let errs = errors_in(p);
        assert!(errs.is_empty(), "{p}\n{errs:#?}");
    }
}

/// The Phase 1 demo (docs/07): break the counter example many ways; each
/// gives exactly one error.
#[test]
fn every_way_of_breaking_the_counter_gives_one_error() {
    let src = std::fs::read_to_string(examples().join("counter.twl")).unwrap();
    let breaks = [
        ("Button(\"Tap me\")", "Buton(\"Tap me\")", "E0101"),
        ("{ count += 1 }", "{ cout += 1 }", "E0102"),
        ("count += 1", "count += \"1\"", "E0204"),
        (
            "      Text(\"Tapped",
            "      count += 1\n      Text(\"Tapped",
            "E0411",
        ),
        ("      }\n    }\n  }\n}", "      }\n    }\n}", "E0124"),
        ("gap: 16", "gapp: 16", "E0202"),
        (".center", ".centre", "E0210"),
        ("Text(\"Tapped {count} times\"", "Text(count", "E0201"),
        ("state count = 0", "let count = 0", "E0208"),
        ("count > 0", "count > \"0\"", "E0204"),
        (
            "Button(\"Reset\", style: .plain) { count = 0 }",
            "Button(\"Reset\", style: .plain)",
            "E0202",
        ),
        ("state count", "sate count", "E0109"),
    ];
    for (from, to, code) in breaks {
        assert!(src.contains(from), "{from}");
        let broken = src.replacen(from, to, 1);
        let errs = errors_in(&broken);
        assert_eq!(errs.len(), 1, "{to}: {errs:#?}");
        assert!(errs[0].starts_with(code), "{to}: {errs:#?}");
    }
}

/// Inputs the fuzzer once crashed on must check without panicking.
#[test]
fn fuzz_finds_stay_fixed() {
    let dir = examples().join("../crates/twila-syntax/test_data/fuzz");
    for e in std::fs::read_dir(dir).unwrap() {
        let bytes = std::fs::read(e.unwrap().path()).unwrap();
        crate::check_single(&String::from_utf8_lossy(&bytes));
    }
}

#[test]
fn a_bundle_carries_every_file_of_a_program() {
    let files = vec![
        (
            PathBuf::from("demo/main.twl"),
            "use \"./screens/home\" { Home }\n\napp Demo {\n  start Home\n}\n".to_string(),
        ),
        (
            PathBuf::from("demo/screens/home.twl"),
            "pub screen Home {\n  view {\n    Text(\"Akwaaba é\")\n  }\n}\n".to_string(),
        ),
    ];
    let text = crate::bundle::encode(&files);
    let back = crate::bundle::decode(&text).unwrap();
    assert_eq!(back[0], (PathBuf::from("main.twl"), files[0].1.clone()));
    assert_eq!(
        back[1],
        (PathBuf::from("screens/home.twl"), files[1].1.clone())
    );

    let checked = crate::check_bundle(&text);
    let mut errors = 0;
    for (id, _) in checked.user_files() {
        errors += checked.diagnostics(id).len();
    }
    assert_eq!(checked.user_files().count(), 2);
    assert_eq!(errors, 0);
}

#[test]
fn a_plain_file_is_not_a_bundle() {
    assert!(crate::bundle::decode("app A {}\n").is_none());
    let checked = crate::check_bundle("app Demo {\n  view {\n    Text(\"hi\")\n  }\n}\n");
    assert_eq!(checked.user_files().count(), 1);
}

/// A phone's dev build gets the translations in the bundle (ADR-024).
#[test]
fn a_bundle_carries_its_translations() {
    use std::path::PathBuf;
    let bundle = crate::bundle::encode(&[
        (
            PathBuf::from("demo/bank.twl"),
            "app A {\n  view {\n    Text(\"Hi\")\n  }\n}\n".into(),
        ),
        (
            PathBuf::from("demo/locales/fr.json"),
            "{\"Hi\": \"Salut\"}".into(),
        ),
        (PathBuf::from("demo/locales/ar.json"), "{}".into()),
    ]);
    let c = crate::check_bundle(&bundle);
    let codes: Vec<&str> = c.translations.iter().map(|t| t.locale.as_str()).collect();
    assert_eq!(codes, ["ar", "fr"]);
    assert_eq!(c.translations[1].text, "{\"Hi\": \"Salut\"}");
}

/// A phone's dev bundle names the app's assets, so a theme's font is found
/// (E0132) there as on the computer.
#[test]
fn a_bundle_names_its_assets() {
    use std::path::PathBuf;
    let files = [
        (
            PathBuf::from("demo/main.twl"),
            "use \"./screens/home\" { Home }\n\ntheme {\n  text title = 28 semibold SourceSerif\n}\n\napp A {\n  view {\n    Home()\n  }\n}\n"
                .to_string(),
        ),
        (
            PathBuf::from("demo/screens/home.twl"),
            "pub component Home {\n  view {\n    Text(\"Hi\", style: .title)\n  }\n}\n".to_string(),
        ),
    ];
    let errors = |bundle: &str| -> Vec<String> {
        let c = crate::check_bundle(bundle);
        c.user_files()
            .flat_map(|(id, _)| c.diagnostics(id).into_iter().map(|d| d.code.to_string()))
            .collect()
    };
    let with = crate::bundle::encode_with_assets(
        &files,
        &[
            PathBuf::from("demo/assets/SourceSerif.ttf"),
            PathBuf::from("demo/assets/logo.png"),
        ],
    );
    assert_eq!(
        crate::bundle::assets(&with),
        [
            PathBuf::from("assets/SourceSerif.ttf"),
            PathBuf::from("assets/logo.png")
        ]
    );
    assert_eq!(crate::bundle::decode(&with).unwrap().len(), 2);
    assert_eq!(errors(&with), Vec::<String>::new());
    let without =
        crate::bundle::encode_with_assets(&files, &[PathBuf::from("demo/assets/logo.png")]);
    assert_eq!(errors(&without), ["E0132"]);
}

/// A package's files travel in a dev bundle under `.packages/<name>/`,
/// wherever they are on the computer (ADR-035), and the phone finds them.
#[test]
fn a_bundle_carries_packages() {
    use std::path::PathBuf;
    let mut packages = crate::Packages::default();
    packages.dirs.insert(
        "charts".into(),
        PathBuf::from("/cache/packages/charts/4f2a9c1e0d3b"),
    );
    let dir = PathBuf::from("demo");
    let lib = PathBuf::from("/cache/packages/charts/4f2a9c1e0d3b/lib.twl");
    let placed = crate::bundle::place(&dir, &packages, &lib);
    assert_eq!(placed, PathBuf::from("demo/.packages/charts/lib.twl"));
    let bundle = crate::bundle::encode(&[
        (
            PathBuf::from("demo/main.twl"),
            "use \"charts\" { label }\n\napp A {\n  view {\n    Text(label())\n  }\n}\n".into(),
        ),
        (
            placed,
            "use \"./words\" { word }\n\npub fn label() -> String {\n  word()\n}\n".into(),
        ),
        (
            PathBuf::from("demo/.packages/charts/words.twl"),
            "pub fn word() -> String {\n  \"bars\"\n}\n".into(),
        ),
    ]);
    let c = crate::check_bundle(&bundle);
    let errors: Vec<String> = c
        .user_files()
        .flat_map(|(id, _)| {
            c.diagnostics(id)
                .into_iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(c.user_files().count(), 3);
}
