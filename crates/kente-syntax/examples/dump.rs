//! Prints the syntax tree of a file: `cargo run -p kente-syntax --example dump -- file.kn`

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    print!("{}", kente_syntax::parse(&text).debug_tree());
}
