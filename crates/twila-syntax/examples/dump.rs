//! Prints the syntax tree of a file: `cargo run -p twila-syntax --example dump -- file.twl`

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    print!("{}", twila_syntax::parse(&text).debug_tree());
}
