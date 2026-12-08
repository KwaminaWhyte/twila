//! Print a file's MIR: `cargo run -p twila-mir --example dump -- file.twl`
fn main() {
    let path = std::env::args().nth(1).expect("usage: dump file.twl");
    let c = twila_types::check_files(&[path.into()]);
    let p = twila_mir::lower(&c);
    for (i, f) in p.fns.iter().enumerate() {
        println!(
            "fn#{i} {} params={:?} captures={} async={}",
            f.name,
            f.params.iter().map(|p| &p.name).collect::<Vec<_>>(),
            f.captures,
            f.is_async
        );
        println!("  {:?}", f.body);
    }
}
