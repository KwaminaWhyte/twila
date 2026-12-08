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
            assert!(rs.contains("pub static NATIVES"), "{}", p.display());
            assert_eq!(
                rs.matches("Some(f").count()
                    + rs.matches("None,").count()
                    + rs.matches("None]").count(),
                m.code.len()
            );
        }
    }
}

#[test]
fn loops_become_blocks() {
    let m = module("fn sum(n: Int) -> Int { var t = 0; for i in 0..<n { t += i }; return t }");
    let rs = generate(&m);
    assert!(rs.contains("twila_vm::iter_next"), "{rs}");
    assert!(rs.contains("continue;"));
}
