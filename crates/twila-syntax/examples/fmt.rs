//! Print a file formatted: `cargo run -p twila-syntax --example fmt -- file.twl`

fn main() {
    let path = std::env::args().nth(1).expect("a file");
    let text = std::fs::read_to_string(path).unwrap();
    match twila_syntax::fmt::format(&text) {
        Some(out) => print!("{out}"),
        None => eprintln!("syntax errors"),
    }
}
