//! Runs the release pipeline on every example, bench program and program
//! in `cases/`: source → bytecode module (embedded as bytes) + generated
//! Rust (compiled into the tests).

use std::fmt::Write;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::var("OUT_DIR").unwrap();
    let mut list = String::from("pub const PROGRAMS: &[Program] = &[\n");
    let mut mods = String::new();
    // `cases/`: programs that try language features on both backends.
    for dir in ["examples", "bench", "crates/kente-native-tests/cases"] {
        let dir = root.join(dir);
        println!("cargo::rerun-if-changed={}", dir.display());
        // `name.kn`, or a project folder with its code in `app/`
        // (`bank/app/app.kn`, ADR-046) or beside its kente.toml
        // (`name/name.kn`). A project's program is named after its folder.
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter_map(|p| {
                if p.is_dir() {
                    let name = p.file_name()?.to_str()?.to_string();
                    [p.join("app/app.kn"), p.join(&name).with_extension("kn")]
                        .into_iter()
                        .find(|f| f.is_file())
                        .map(|f| (name, f))
                } else {
                    let name = p.file_stem()?.to_str()?.to_string();
                    p.extension()
                        .is_some_and(|x| x == "kn")
                        .then_some((name, p))
                }
            })
            .collect();
        files.sort();
        for (stem, p) in files {
            println!("cargo::rerun-if-changed={}", p.display());
            // With the files it imports (`bank/app/screens/...`).
            let checked = kente_types::check_files(std::slice::from_ref(&p));
            let mut program = kente_mir::lower(&checked);
            // `env.<name>` as `kente test` has it: dev, without secrets.
            if let Ok((env, _)) = kente_types::env::resolve(&checked.env, "dev", &|_| None) {
                program.set_env(&env);
            }
            let m = kente_bytecode::compile(program);
            std::fs::write(format!("{out}/{stem}.bin"), m.to_bytes()).unwrap();
            std::fs::write(format!("{out}/{stem}.rs"), kente_codegen_rust::generate(&m)).unwrap();
            let _ = writeln!(
                mods,
                "#[allow(unused, unreachable_code, clippy::all)]\npub mod p_{stem} {{ include!(concat!(env!(\"OUT_DIR\"), \"/{stem}.rs\")); }}"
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
