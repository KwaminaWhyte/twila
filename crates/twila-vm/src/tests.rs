use twila_bytecode::mir::{Nav, UiId};

use crate::{Crash, Host, InstanceId, Outcome, Result, Value, Vm};

/// A host with no screens: enough for plain functions.
pub(crate) struct NoScreens;

impl Host for NoScreens {
    fn member(&mut self, _: &Vm, _: InstanceId, _: u32) -> Result<Value> {
        Err(Crash::new("no screens"))
    }
    fn set_member(&mut self, _: &Vm, _: InstanceId, _: u32, _: Value) -> Result<()> {
        Err(Crash::new("no screens"))
    }
    fn ui_param(&mut self, _: InstanceId, _: u32) -> Result<Value> {
        Err(Crash::new("no screens"))
    }
    fn app(&mut self) -> Result<Value> {
        Err(Crash::new("no app"))
    }
    fn nav(&mut self, _: Nav, _: Vec<Value>) -> Result<Value> {
        Ok(Value::Unit)
    }
    fn back_to(&mut self, _: UiId) -> Result<()> {
        Ok(())
    }
    fn global(&mut self, _: &str) -> Option<Value> {
        None
    }
    fn call(&mut self, _: &Vm, _: &str, _: &str, _: &[Value]) -> Option<Result<Value>> {
        None
    }
}

pub(crate) fn vm(src: &str) -> Vm {
    let c = twila_types::check_single(src);
    let errors: Vec<String> = c
        .user_files()
        .flat_map(|(id, _)| c.diagnostics(id))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    Vm::new(twila_bytecode::compile(twila_mir::lower(&c)))
}

/// Call the top-level function `name` with no arguments.
fn run(src: &str, name: &str) -> std::result::Result<Value, Crash> {
    let vm = vm(src);
    let f = vm
        .module
        .program
        .fns
        .iter()
        .position(|f| f.name == name)
        .expect("no such function");
    match vm.start_fn(
        twila_bytecode::mir::FnId(f as u32),
        Vec::new(),
        &mut NoScreens,
    )? {
        Outcome::Done(v) => Ok(v),
        Outcome::Waiting(..) => panic!("waiting"),
    }
}

fn show(src: &str) -> String {
    match run(src, "main") {
        Ok(v) => v.to_string(),
        Err(c) => format!("crash: {c}"),
    }
}

#[test]
fn arithmetic_and_strings() {
    assert_eq!(show("fn main() -> Int {\n  1 + 2 * 3\n}\n"), "7");
    assert_eq!(
        show("fn main() -> String {\n  let n = 3\n  \"{n} apples, {n * 2} pears\"\n}\n"),
        "3 apples, 6 pears"
    );
    assert_eq!(
        show("fn main() -> Float {\n  let x: Float = 2\n  x / 4\n}\n"),
        "0.5"
    );
}

#[test]
fn floats_format_with_or_without_set_places() {
    let f = |expr: &str| show(&format!("fn main() -> String {{\n  {expr}\n}}\n"));
    assert_eq!(f("let x = 1175.5\n  x.format()"), "1,175.5");
    assert_eq!(f("let x = 1175.5\n  x.format(decimals: 2)"), "1,175.50");
    assert_eq!(f("let x = 11.4\n  x.format(decimals: 2)"), "11.40");
    assert_eq!(f("let x = 2.5\n  x.format(decimals: 0)"), "2");
    assert_eq!(f("let x = -0.004\n  x.format(decimals: 2)"), "0.00");
    assert_eq!(f("let x = -1234.567\n  x.format(decimals: 1)"), "-1,234.6");
}

#[test]
fn an_empty_lists_sum_is_its_types_zero() {
    let f = |expr: &str| show(&format!("fn main() -> String {{\n  {expr}\n}}\n"));
    assert_eq!(
        f("let xs: List<Float> = []\n  xs.sum { it }.format(decimals: 2)"),
        "0.00"
    );
    assert_eq!(
        f("let xs: List<Float> = []\n  \"{xs.sum { it } + 1.5}\""),
        "1.5"
    );
    assert_eq!(f("let xs: List<Int> = []\n  \"{xs.sum { it }}\""), "0");
}

#[test]
fn locations_and_pins() {
    let f = |body: &str| show(&format!("fn main() -> String {{\n  {body}\n}}\n"));
    assert_eq!(
        f(
            "let osu = Location(latitude: 5.556, longitude: -0.182)\n  \"{osu.latitude}, {osu.longitude}\""
        ),
        "5.556, -0.182"
    );
    assert_eq!(
        f(
            "let p = Pin(\"Osu\", location: Location(latitude: 5.5, longitude: 0.1))\n  \"{p.title} {p.location.latitude} {p.subtitle ?? \"-\"}\""
        ),
        "Osu 5.5 -"
    );
    assert_eq!(
        f(
            "let p = Pin(\"Osu\", location: Location(latitude: 5.5, longitude: 0.1), subtitle: \"Oxford Street\")\n  p.subtitle ?? \"\""
        ),
        "Oxford Street"
    );
}

#[test]
fn defaults_and_named_arguments() {
    let src = "fn greet(name: String, excited: Bool = false) -> String {\n  if excited { \"Hello, {name}!\" } else { \"Hello, {name}.\" }\n}\nfn main() -> String {\n  greet(\"Kofi\") + \" \" + greet(\"Ama\", excited: true)\n}\n";
    assert_eq!(show(src), "Hello, Kofi. Hello, Ama!");
}

#[test]
fn whole_number_ranges_work_as_lists() {
    let f = |body: &str, ty: &str| show(&format!("fn main() -> {ty} {{\n  {body}\n}}\n"));
    assert_eq!(f("(1..3).map { it * 10 }.sum { it }", "Int"), "60");
    assert_eq!(f("(1..<4).toList().count", "Int"), "3");
    assert_eq!(f("(1..10).filter { it % 3 == 0 }.count", "Int"), "3");
    assert_eq!(f("(1..10).count { it > 7 }", "Int"), "3");
    assert_eq!(
        f("(1..5).any { it == 5 } && !(1..<5).any { it == 5 }", "Bool"),
        "true"
    );
    let x = "let x: Float = 2.5\n  ";
    assert_eq!(
        f(
            &format!("{x}(1.0..3.0).contains(x) && !(0..<2).contains(2)"),
            "Bool"
        ),
        "true"
    );
    assert!(f("let r = 0.5..1.5\n  r.toList().count", "Int").contains("whole numbers"));
}

#[test]
fn lists_and_closures() {
    let src = "fn main() -> Int {\n  let xs = [1, 2, 3, 4]\n  xs.filter { it % 2 == 0 }.map { x in x * 10 }.sum { it }\n}\n";
    assert_eq!(show(src), "60");
    let src = "fn main() -> Int {\n  var n = 0\n  let add = { n += 1 }\n  add()\n  add()\n  n\n}\n";
    assert_eq!(show(src), "2");
}

#[test]
fn loops_break_and_continue() {
    let src = "fn main() -> Int {\n  var total = 0\n  for i in 0..<10 {\n    if i == 7 { break }\n    if i % 2 == 0 { continue }\n    total += i\n  }\n  total\n}\n";
    assert_eq!(show(src), "9");
    let src = "fn main() -> Int {\n  var n = 1\n  while n < 100 { n *= 3 }\n  n\n}\n";
    assert_eq!(show(src), "243");
}

#[test]
fn types_enums_and_match() {
    let src = "type User {\n  name: String\n  email: String?\n\n  fn contact() -> String {\n    email ?? name\n  }\n}\n\nenum Status {\n  idle\n  failed(message: String)\n}\n\nfn describe(s: Status) -> String {\n  match s {\n    .idle => \"idle\"\n    .failed(m) => \"failed: {m}\"\n  }\n}\n\nfn main() -> String {\n  let a = User(name: \"Ama\", email: none)\n  let b = User(name: \"Kofi\", email: \"k@example.com\")\n  \"{a.contact()} {b.contact()} {describe(.idle)} {describe(.failed(message: \"no network\"))}\"\n}\n";
    assert_eq!(show(src), "Ama k@example.com idle failed: no network");
}

#[test]
fn value_semantics_for_types() {
    let src = "type P {\n  x: Int\n}\n\nfn main() -> String {\n  var a = P(x: 1)\n  let b = a\n  a.x = 5\n  \"{a.x} {b.x}\"\n}\n";
    assert_eq!(show(src), "5 1");
}

#[test]
fn errors_are_values() {
    let src = "fn main() -> Int {\n  let a = Int.parse(\"12\") catch { 0 }\n  let b = Int.parse(\"twelve\") catch { -1 }\n  a + b\n}\n";
    assert_eq!(show(src), "11");
    let src = "fn twice(text: String) -> Int ! ParseError {\n  let n = try Int.parse(text)\n  n * 2\n}\nfn main() -> String {\n  let e = twice(\"x\") catch e {\n    return e.message\n  }\n  \"{e}\"\n}\n";
    assert_eq!(show(src), "\"x\" isn't a whole number");
}

#[test]
fn bugs_crash_with_a_trace() {
    let src = "fn get(xs: List<Int>) -> Int {\n  xs[5]\n}\nfn main() -> Int {\n  get([1, 2])\n}\n";
    let out = show(src);
    assert!(
        out.contains("index 5 is outside the list (it has 2 items)"),
        "{out}"
    );
    assert!(out.contains("in get") && out.contains("in main"), "{out}");
    assert!(show("fn main() -> Int {\n  9223372036854775807 + 1\n}\n").contains("overflow"));
}

#[test]
fn money_is_exact() {
    let m = |body: &str| {
        show(&format!(
            "use money\n\nfn main() -> Money {{\n  {body}\n}}\n"
        ))
    };
    // 0.1 + 0.2 is 0.3 exactly, as money.
    assert_eq!(
        show(
            "use money\n\nfn main() -> Bool {\n  money.GHS(0.1) + money.GHS(0.2) == money.GHS(0.3)\n}\n"
        ),
        "true"
    );
    assert_eq!(m("money.GHS(1295.5)"), "GHS 1,295.50");
    assert_eq!(m("money.GHS(-0.05)"), "GHS -0.05");
    assert_eq!(m("money.XOF(1500.4)"), "XOF 1,500");
    // Multiplying rounds to the smallest unit.
    assert_eq!(m("money.GHS(10) * 0.125"), "GHS 1.25");
    assert_eq!(m("money.GHS(0.01) * 0.5"), "GHS 0.01");
    assert!(
        m("money.GHS(1) + money.USD(1)")
            .starts_with("crash: can't mix GHS and USD: convert one first")
    );
    assert_eq!(
        show("use money\n\nfn main() -> Float {\n  money.GHS(12.34).amount\n}\n"),
        "12.34"
    );
    // Amounts in one currency compare (this used to say "can't mix GHS
    // and GHS").
    assert_eq!(
        show(
            "use money\n\nfn main() -> Bool {\n  money.GHS(1) < money.GHS(2) && money.GHS(3) >= money.GHS(3)\n}\n"
        ),
        "true"
    );
    // An empty list's sum has no currency yet, and takes the other side's.
    let empty = "let paid: List<Money> = []\n  ";
    assert_eq!(
        m(&format!("{empty}money.GHS(5) - paid.sum {{ it }}")),
        "GHS 5.00"
    );
    assert_eq!(
        m(&format!("{empty}paid.sum {{ it }} - money.GHS(5)")),
        "GHS -5.00"
    );
    assert_eq!(m(&format!("{empty}paid.sum {{ it }}")), "0.00");
    assert_eq!(
        show(&format!(
            "use money\n\nfn main() -> Bool {{\n  {empty}paid.sum {{ it }} == money.GHS(0) && paid.sum {{ it }} < money.GHS(1)\n}}\n"
        )),
        "true"
    );
}

#[test]
fn appending_in_a_loop_is_linear() {
    // Each `append` used to copy the list: 100,000 took minutes.
    let src = "fn main() -> Int {\n  var out: List<Int> = []\n  for i in 0..<100000 {\n    out.append(i)\n  }\n  out.count\n}\n";
    let t = std::time::Instant::now();
    assert_eq!(show(src), "100000");
    assert!(t.elapsed().as_secs_f64() < 5.0, "{:?}", t.elapsed());
}

#[test]
fn appending_keeps_its_meaning() {
    // The argument reads the list being changed.
    assert_eq!(
        show(
            "fn main() -> String {\n  var out: List<Int> = [1]\n  out.append(out.count)\n  out.append(out[0] + 10)\n  \"{out}\"\n}\n"
        ),
        "[1, 1, 11]"
    );
    // A closure shares the variable.
    assert_eq!(
        show(
            "fn main() -> Int {\n  var out: List<Int> = []\n  let add: fn(Int) = { x in out.append(x) }\n  add(1)\n  out.append(2)\n  add(3)\n  out.count\n}\n"
        ),
        "3"
    );
    // A copy taken before stays as it was.
    assert_eq!(
        show(
            "fn main() -> String {\n  var out: List<Int> = [1]\n  let before = out\n  out.append(2)\n  \"{before} {out}\"\n}\n"
        ),
        "[1] [1, 2]"
    );
}

#[test]
fn a_list_joins_into_text() {
    let f = |body: &str| show(&format!("fn main() -> String {{\n  {body}\n}}\n"));
    assert_eq!(f("[\"MTN\", \"Telecel\"].join()"), "MTN, Telecel");
    assert_eq!(f("[1, 2, 3].join(\" / \")"), "1 / 2 / 3");
    assert_eq!(f("let empty: List<String> = []\n  empty.join()"), "");
}

#[test]
fn sums_of_shapes_and_angles() {
    let src = r#"
fn f() -> String {
  let a: Point = (0, 0)
  let down: Point = (0, 5)
  [
    (2.0).sqrt().format(decimals: 3),
    (-4.0).sqrt().format(decimals: 0),
    (2.0).pow(10).format(decimals: 0),
    (90.0).sin().format(decimals: 1),
    (60.0).cos().format(decimals: 1),
    a.distance(to: (3, 4)).format(decimals: 1),
    a.angle(to: down).format(decimals: 0),
    a.angle(to: (-1, 0)).format(decimals: 0),
    [1, 2, 3].drop(1).join(),
    [1].drop(5).join(),
  ].join(" | ")
}
"#;
    assert_eq!(
        run(src, "f").unwrap().as_str().unwrap(),
        "1.414 | 0 | 1,024 | 1.0 | 0.5 | 5.0 | 90 | 180 | 2, 3 | "
    );
}

#[test]
fn days_are_made_and_counted() {
    let src = r#"
fn day(d: Date) -> String { "{d.year}-{d.month}-{d.day} {d.hour}:{d.minute}" }
fn f() -> String {
  let d = Date(2026, month: 8, day: 14, hour: 9, minute: 30)
  [
    day(d),
    "{d.weekday} {d.week}",
    day(d.startOfDay()),
    day(Date(2026, month: 13, day: 1)),
    day(Date(2028, month: 3, day: 0)),
    day(Date(2026, month: 1, day: 31).addingMonths(1)),
    day(d.addingMonths(-8)),
    "{Date(2027, month: 1, day: 3).week} {Date(2025, month: 12, day: 29).week}",
    d.format(.month),
  ].join(" | ")
}
"#;
    assert_eq!(
        run(src, "f").unwrap().as_str().unwrap(),
        "2026-8-14 9:30 | 5 33 | 2026-8-14 0:0 | 2027-1-1 0:0 | 2028-2-29 0:0 | \
         2026-2-28 0:0 | 2025-12-14 9:30 | 53 1 | August"
    );
}

#[test]
fn a_color_from_a_server() {
    let c = |text: &str| {
        show(&format!(
            "fn main() -> Bool {{\n  Color.hex(\"{text}\") == Color.rgb(228, green: 87, blue: 46)\n}}\n"
        ))
    };
    assert_eq!(c("#E4572E"), "true");
    assert_eq!(c("e4572e"), "true");
    assert_eq!(c("amber"), "false");
    assert_eq!(c("#E45"), "false");
}
