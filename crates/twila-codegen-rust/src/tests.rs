use super::*;

fn module(src: &str) -> Module {
    twila_bytecode::compile(twila_mir::lower(&twila_types::check_single(src)))
}

#[test]
fn every_example_generates() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "twl") {
            let m = module(&std::fs::read_to_string(&p).unwrap());
            let rs = generate(&m);
            let (_, table) = rs.split_once("pub static NATIVES").expect("a table");
            assert_eq!(
                table.matches("Some(f").count()
                    + table.matches("None,").count()
                    + table.matches("None]").count(),
                m.code.len(),
                "{}",
                p.display()
            );
        }
    }
}

#[test]
fn loops_become_blocks() {
    let m = module("fn sum(n: Int) -> Int { var t = 0; for i in 0..<n { t += i }; return t }");
    let rs = generate(&m);
    // Numbers are Rust's own (ADR-068).
    assert!(rs.contains("native::next_int"), "{rs}");
    assert!(rs.contains("native::add"), "{rs}");
    assert!(rs.contains("continue;"));

    let m = module("fn sum(l: List<Int>) -> Int { var t = 0; for i in l { t += i }; return t }");
    let rs = generate(&m);
    assert!(rs.contains("twila_vm::iter_next"), "{rs}");
}

/// No Twila code compiles to this (an assignment inside an expression is in a
/// block of its own), but the ops allow it.
#[test]
fn a_store_keeps_the_old_value_on_the_stack() {
    use twila_bytecode::Op;
    use twila_bytecode::mir::BinOp;

    let mut m = module("fn f(n: Int) -> Int { return n + 1 }");
    m.code[0].ops = vec![
        Op::Load(0),
        Op::Int(5),
        Op::Store(0),
        Op::Load(0),
        Op::Binary(BinOp::Sub),
        Op::Return,
    ];
    let rs = generate(&m);
    let at = |s: &str| rs.find(s).unwrap_or_else(|| panic!("no `{s}` in {rs}"));
    assert!(at("let x1: i64 = v0;") < at("v0 = 5i64;"), "{rs}");
    at("native::sub(x1, v0)?");
}

/// Reading a row before changing it mustn't keep the list: with a second
/// owner, the change copies every row.
#[test]
fn a_list_read_is_let_go_before_the_change() {
    let m = module(
        "type Row { done: Bool }\n\
         app A {\n  state rows: List<Row> = []\n  fn mark() {\n    \
         for i in rows.indices { rows[i].done = !rows[i].done }\n  }\n  \
         view { Text(\"a\") }\n}",
    );
    let rs = generate(&m);
    let read = rs.find("twila_vm::index(&").expect(&rs);
    let list = rs[read..].split(['&', ',']).nth(1).unwrap();
    let change = read
        + rs[read..]
            .find("vm.op2(")
            .or(rs[read..].find("vm.op("))
            .expect(&rs);
    assert!(
        rs[read..change].contains(&format!("drop({list});")),
        "{list}: {rs}"
    );
}
