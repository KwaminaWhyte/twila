//! Print type-checker diagnostics for files: `cargo run -p twila-types --example check -- file.twl`

use std::path::PathBuf;

fn main() {
    let roots: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let c = twila_types::check_files(&roots);
    for (id, f) in c.user_files() {
        for d in c.diagnostics(id) {
            println!(
                "{}",
                twila_diagnostics::render(
                    d,
                    &f.path.to_string_lossy(),
                    &f.text,
                    Default::default()
                )
            );
        }
    }
}
