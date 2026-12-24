//! Runs the release pipeline on every example, bench program and program
//! in `cases/`: source → bytecode module (embedded as bytes) + generated
//! Rust (compiled into the tests).

use std::fmt::Write;
use std::path::{Path, PathBuf};

mod random;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::var("OUT_DIR").unwrap();
    let mut list = String::from("pub const PROGRAMS: &[Program] = &[\n");
    let mut mods = String::new();
    // Names given so far: `examples/chat/` after `bench/chat.twl` (the
    // benchmark `perf` runs as "chat") is `chat_examples`.
    let mut taken = std::collections::HashSet::new();
    println!("cargo::rerun-if-changed=random.rs");
    let generated = Path::new(&out).join("generated");
    std::fs::create_dir_all(&generated).unwrap();
    let random_twl = generated.join("random.twl");
    // `TWILA_RANDOM=7:1000`: another seed, and how many functions.
    println!("cargo::rerun-if-env-changed=TWILA_RANDOM");
    let asked = std::env::var("TWILA_RANDOM").unwrap_or_default();
    let (seed, functions) = asked.split_once(':').unwrap_or(("2026", "150"));
    let text = random::program(functions.parse().unwrap(), seed.parse().unwrap());
    if std::fs::read_to_string(&random_twl).ok().as_ref() != Some(&text) {
        std::fs::write(&random_twl, text).unwrap();
    }
    // `cases/`: programs that try language features on both backends.
    let dirs = ["bench", "examples", "crates/twila-native-tests/cases"].map(|d| root.join(d));
    for dir in dirs.into_iter().chain([generated]) {
        println!("cargo::rerun-if-changed={}", dir.display());
        // `name.twl`, or a project folder with its code in `app/`
        // (`bank/app/app.twl`, ADR-046) or beside its twila.toml
        // (`name/name.twl`). A project's program is named after its folder.
        let mut files: Vec<(String, PathBuf)> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter_map(|p| {
                if p.is_dir() {
                    let name = p.file_name()?.to_str()?.to_string();
                    [p.join("app/app.twl"), p.join(&name).with_extension("twl")]
                        .into_iter()
                        .find(|f| f.is_file())
                        .map(|f| (name, f))
                } else {
                    let name = p.file_stem()?.to_str()?.to_string();
                    p.extension()
                        .is_some_and(|x| x == "twl")
                        .then_some((name, p))
                }
            })
            .collect();
        files.sort();
        for (stem, p) in files {
            let stem = if taken.insert(stem.clone()) {
                stem
            } else {
                let from = dir.file_name().unwrap().to_str().unwrap().replace('-', "_");
                format!("{stem}_{from}")
            };
            taken.insert(stem.clone());
            println!("cargo::rerun-if-changed={}", p.display());
            // With the files it imports (`bank/app/screens/...`).
            let checked = twila_types::check_files(std::slice::from_ref(&p));
            if stem == "random" {
                let wrong: Vec<String> = (checked.user_files())
                    .flat_map(|(f, _)| checked.diagnostics(f))
                    .filter(|d| d.code.starts_with('E'))
                    .map(|d| format!("{} {}", d.code, d.message))
                    .collect();
                assert!(wrong.is_empty(), "{}: {wrong:#?}", p.display());
            }
            let mut program = twila_mir::lower(&checked);
            // `env.<name>` as `twila test` has it: dev, without secrets.
            if let Ok((env, _)) = twila_types::env::resolve(&checked.env, "dev", &|_| None) {
                program.set_env(&env);
            }
            let m = twila_bytecode::compile(program);
            std::fs::write(format!("{out}/{stem}.bin"), m.to_bytes()).unwrap();
            std::fs::write(format!("{out}/{stem}.rs"), twila_codegen_rust::generate(&m)).unwrap();
            let _ = writeln!(
                mods,
                "#[allow(warnings, clippy::all)]\npub mod p_{stem} {{ include!(concat!(env!(\"OUT_DIR\"), \"/{stem}.rs\")); }}"
            );
            let _ = writeln!(
                list,
                "    Program {{ name: \"{stem}\", path: {:?}, module: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{stem}.bin\")), natives: &p_{stem}::NATIVES }},",
                p.display().to_string()
            );
        }
    }
    list.push_str("];\n");
    std::fs::write(format!("{out}/programs.rs"), mods + &list).unwrap();
}
