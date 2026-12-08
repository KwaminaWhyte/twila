//! Prints name-resolution errors: `cargo run -p twila-hir --example resolve -- file.twl`
fn main() {
    let roots: Vec<std::path::PathBuf> = std::env::args().skip(1).map(Into::into).collect();
    let p = twila_hir::Program::load_files(&roots);
    for f in &p.files {
        for d in f.diagnostics() {
            print!(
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
