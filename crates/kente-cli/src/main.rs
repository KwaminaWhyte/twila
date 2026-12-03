//! The `kente` command-line tool.

use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("--version" | "-V" | "version") => {
            println!("kente {VERSION}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: `kente` doesn't have a command called `{other}` yet");
            eprintln!();
            eprintln!("help: run `kente --version` to see which version you have");
            ExitCode::FAILURE
        }
    }
}
