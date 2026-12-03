//! Print type-checker diagnostics for files: `cargo run -p kente-types --example check -- file.kn`

use std::path::PathBuf;

fn main() {
    let roots: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let c = kente_types::check_files(&roots);
    for (id, f) in c.user_files() {
        for d in c.diagnostics(id) {
            println!(
                "{}",
                kente_diagnostics::render(
                    d,
                    &f.path.to_string_lossy(),
                    &f.text,
                    Default::default()
                )
            );
        }
    }
}
