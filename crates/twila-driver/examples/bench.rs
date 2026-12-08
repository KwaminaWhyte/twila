//! Cold and incremental check times on a folder of `.twl` files (docs/06):
//! `cargo run --release -p twila-driver --example bench -- folder/`

use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "twl"))
        .collect();
    files.sort();
    let texts: Vec<String> = files
        .iter()
        .map(|f| std::fs::read_to_string(f).unwrap())
        .collect();
    let lines: usize = texts.iter().map(|t| t.lines().count()).sum();

    let start = Instant::now();
    let mut d = twila_driver::Driver::new(files.clone());
    for (f, t) in files.iter().zip(&texts) {
        d.set_file(f.clone(), t.clone());
    }
    d.checked();
    let cold = start.elapsed();

    let mut worst = std::time::Duration::ZERO;
    for i in 0..10 {
        let k = i * files.len() / 10;
        let start = Instant::now();
        d.set_file(files[k].clone(), format!("{}\n// edit {i}\n", texts[k]));
        d.checked();
        worst = worst.max(start.elapsed());
    }
    println!(
        "{} files, {lines} lines: cold {:.0} ms, incremental (worst of 10 edits) {:.0} ms",
        files.len(),
        cold.as_secs_f64() * 1000.0,
        worst.as_secs_f64() * 1000.0
    );
}
