use super::*;
use crate::lists::OVER_ITEMS;
use crate::tests::{NoScreens, vm};

const PRELUDE: &str = r#"use time

enum State {
  new
  sent(at: Int)
  failed
}
type Shop {
  name: String
  open: Bool
}
type Row {
  id: Int
  title: String
  price: Float
  done: Bool
  state: State
  shop: Shop?
  tags: List<String>
  due: Duration
}
entity Pet {
  name: String
  age: Int
}

fn twice(n: Int) -> Int { n * 2 }
fn rows() -> List<Row> {
  let a = Shop(name: "A", open: true)
  [
    Row(id: 1, title: "b", price: 2.5, done: true, state: .new, shop: a, tags: ["x"], due: time.minutes(5)),
    Row(id: 2, title: "", price: 0.0, done: false, state: .sent(at: 3), shop: none, tags: [], due: time.hours(1)),
    Row(id: 9223372036854775807, title: "é👍🏽", price: 0.0 / 0.0, done: true, state: .failed, shop: a, tags: ["x", "y"], due: time.minutes(5)),
    Row(id: 0, title: "a", price: -1.0, done: false, state: .new, shop: none, tags: ["z"], due: time.seconds(2)),
    Row(id: -4, title: "b", price: 2.5, done: true, state: .sent(at: 0), shop: a, tags: [], due: time.seconds(9)),
    Row(id: 1, title: "b", price: 2.5, done: true, state: .new, shop: a, tags: ["x"], due: time.minutes(5)),
  ]
}
// None of it is too big or divides by zero.
fn calm() -> List<Row> { rows().filter { it.id > 0 && it.id < 10 } + rows().filter { it.id < 0 } + rows().filter { it.id == 2 } }
fn pets() -> List<Pet> { ["a", "b", "a", "c", "d"].map { Pet(name: it, age: it.count) } }
fn numbers() -> List<Int> { [3, 9223372036854775807, 0, -2, 3, 1] }
fn floats() -> List<Float> { [3.0, 0.0 / 0.0, 0.5, -2.0, 3.0] }
fn words() -> List<String> { ["b", "", "a", "👍🏽", "b"] }
"#;

/// What a closure of each type gives, and its body.
const CLOSURES: &[(&str, &str, &str)] = &[
    ("Row", "Bool", "x.done"),
    ("Row", "Bool", "!x.done"),
    ("Row", "Int", "x.id"),
    ("Row", "String", "x.title"),
    ("Row", "Bool", "x.id == two"),
    ("Row", "Bool", "x.id != 2"),
    ("Row", "Int", "x.id + 1"),
    ("Row", "Int", "x.id - 5"),
    ("Row", "Bool", "x.id * two > 3"),
    ("Row", "Int", "10 / x.id"),
    ("Row", "Int", "10 % x.id"),
    ("Row", "Float", "x.price * 2.0"),
    ("Row", "Float", "x.price * 2"),
    ("Row", "Bool", "x.price < 1.0"),
    ("Row", "Bool", "x.price == 2.5"),
    ("Row", "Bool", "x.price + x.price >= 5.0"),
    ("Row", "Bool", "x.title == name"),
    ("Row", "Bool", "x.title < name"),
    ("Row", "Bool", "x.title.isEmpty"),
    ("Row", "Int", "x.title.count"),
    ("Row", "Bool", "x.tags.count > 1"),
    ("Row", "Bool", "x.tags.isEmpty"),
    ("Row", "List<String>", "x.tags"),
    ("Row", "Bool", "x.tags.contains(\"x\")"),
    ("Row", "Bool", "x.done && x.id > 1"),
    ("Row", "Bool", "x.done || x.id > 1"),
    (
        "Row",
        "Bool",
        "x.done && x.id > 1 || x.title == name && !x.done",
    ),
    (
        "Row",
        "Bool",
        "!(x.done && x.price > 1.0) && (x.id == 0 || x.done)",
    ),
    ("Row", "Bool", "x.done && 10 / x.id > 0"),
    ("Row", "Bool", "!x.done && 10 / x.id > 0"),
    ("Row", "Bool", "x.state == .new"),
    ("Row", "Bool", "x.state == .failed || x.done"),
    ("Row", "State", "x.state"),
    ("Row", "Bool", "x.shop == none"),
    ("Row", "String?", "x.shop?.name"),
    ("Row", "String", "x.shop?.name ?? name"),
    ("Row", "Bool", "x.shop?.open ?? false"),
    ("Row", "Bool", "x.due > time.minutes(1)"),
    ("Row", "Duration", "x.due"),
    ("Row", "Int", "if x.done { x.id } else { two }"),
    (
        "Row",
        "Row",
        "if x.id == 2 { x.with(done: true) } else { x }",
    ),
    ("Row", "String", "\"{x.id}: {x.title}\""),
    ("Row", "Int", "twice(x.id)"),
    ("Row", "Bool", "twice(x.id) > 3 && x.done"),
    (
        "Row",
        "Int",
        "match x.state {\n.new => 1\n.sent(at) => at\n.failed => two\n}",
    ),
    ("Row", "Int", "two"),
    ("Row", "Bool", "true"),
    ("Row", "Row", "x"),
    ("Row", "List<Int>", "[x.id, two]"),
    ("Row", "String", "rows()[x.id].title"),
    ("Pet", "Bool", "x.name == name"),
    ("Pet", "Int", "x.age + two"),
    ("Pet", "String", "x.name"),
    ("Int", "Int", "x"),
    ("Int", "Int", "x * two"),
    ("Int", "Bool", "x > two"),
    ("Int", "Bool", "x >= 0 && x <= 3"),
    ("Float", "Float", "x / 2.0"),
    ("Float", "Bool", "x > 0.5"),
    ("String", "Bool", "x == name"),
    ("String", "String", "x"),
    ("String", "Bool", "!x.trim().isEmpty"),
];

fn call(vm: &Vm, name: &str) -> Result<Value> {
    let i = vm.module.program.fns.iter().position(|f| f.name == name);
    vm.call_fn(FnId(i.unwrap() as u32), Vec::new(), &mut NoScreens)
}

/// The value or the crash with its trace, and how many functions it entered.
fn outcome(vm: &Vm, items: &Value, method: &str, args: Vec<Value>, shortcuts: u8) -> String {
    SHORTCUTS.set(shortcuts);
    let Value::List(l) = items else {
        panic!("a list")
    };
    let before = (vm.work(), vm.depth.get());
    let r = vm.over_items(l, method, &args, &mut NoScreens);
    SHORTCUTS.set(2);
    assert_eq!(vm.depth.get(), before.1, "{method}: calls still counted");
    format!("{r:?}, {} entered", vm.work() - before.0)
}

#[test]
fn shortcuts_change_nothing() {
    let mut src = PRELUDE.to_string();
    for (i, (from, to, body)) in CLOSURES.iter().enumerate() {
        src += &format!(
            "fn c{i}() -> fn({from}) -> {to} {{\n  let two = 2\n  let name = \"b\"\n  return {{ x in {body} }}\n}}\n"
        );
    }
    let vm = vm(&src);
    let (mut crashed, mut quick) = (0, 0);
    for (i, (from, _, body)) in CLOSURES.iter().enumerate() {
        let f = call(&vm, &format!("c{i}")).unwrap();
        quick += usize::from(vm.each(&f, 1, 100).quick.is_some());
        let lists: &[&str] = match *from {
            "Row" => &["rows", "calm"],
            "Pet" => &["pets"],
            "Int" => &["numbers"],
            "Float" => &["floats"],
            _ => &["words"],
        };
        for list in lists {
            let items = call(&vm, list).unwrap();
            for method in OVER_ITEMS.iter().filter(|m| **m != "reduce") {
                let mut said = [0, 1, 2]
                    .map(|n| outcome(&vm, &items, method, vec![f.clone(), Value::Missing], n));
                crashed += usize::from(said[0].starts_with("Err"));
                let slow = std::mem::take(&mut said[0]);
                assert_eq!(slow, said[1], "light: {list}().{method} {{ {body} }}");
                assert_eq!(slow, said[2], "quick: {list}().{method} {{ {body} }}");
            }
        }
    }
    assert!(quick * 2 > CLOSURES.len(), "only {quick} are quick");
    assert!(crashed > 20, "only {crashed} crash");
}

#[test]
fn reduce_and_key_paths_too() {
    let src = format!(
        "{PRELUDE}
fn add() -> fn(Int, Int) -> Int {{ return {{ a, b in a + b }} }}
fn most() -> fn(Int, Int) -> Int {{ return {{ a, b in if a > b {{ a }} else {{ b }} }} }}
fn small() -> List<Int> {{ [1, 2, 3, 4, 5] }}
"
    );
    let vm = vm(&src);
    for f in ["add", "most"] {
        let f = call(&vm, f).unwrap();
        for list in ["numbers", "small"] {
            let items = call(&vm, list).unwrap();
            let said = [0, 1, 2]
                .map(|n| outcome(&vm, &items, "reduce", vec![Value::Int(0), f.clone()], n));
            assert_eq!(said[0], said[1]);
            assert_eq!(said[0], said[2]);
        }
    }
    let rows = call(&vm, "rows").unwrap();
    for name in ["id", "title", "done", "price", "shop", "tags"] {
        for method in ["map", "sum", "sorted", "min", "count", "flatMap"] {
            let args = vec![Value::KeyPath(name.into()), Value::Missing];
            let said = [0, 1, 2].map(|n| outcome(&vm, &rows, method, args.clone(), n));
            assert_eq!(said[0], said[1], "{method}(.{name})");
            assert_eq!(said[0], said[2], "{method}(.{name})");
        }
    }
}
