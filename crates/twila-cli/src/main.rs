//! The `twila` command-line tool.

mod android;
mod bench;
mod bindings;
mod build;
mod check;
mod config;
mod dap;
mod docs;
mod doctor;
mod fix;
mod fmt;
mod help;
mod home;
mod i18n;
mod ios;
mod mcp;
mod mockserver;
mod new;
mod ota;
mod pkg;
mod probe;
mod project;
mod release;
mod render;
mod run;
mod session;
mod test;
mod widgets;

#[cfg(test)]
mod tests;

use std::io::IsTerminal;

use std::process::ExitCode;
use twila_diagnostics::explain;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The commit this `twila` is built from (`build.rs`); empty outside git.
const GIT_HASH: &str = env!("TWILA_GIT_HASH");

/// What `twila --version` prints: `twila 0.1.0-alpha.4 (1a2b3c4)`.
fn long_version() -> String {
    if GIT_HASH.is_empty() {
        format!("twila {VERSION}")
    } else {
        format!("twila {VERSION} ({GIT_HASH})")
    }
}

fn main() -> ExitCode {
    // `twila docs --llm | head` closes the pipe early: stop quietly, as a
    // tool killed by SIGPIPE would, instead of a panic message.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info
            .payload()
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| info.payload().downcast_ref::<&str>().copied())
            .unwrap_or("");
        if text.contains("failed printing to stdout") && text.contains("os error 32") {
            std::process::exit(141);
        }
        default_hook(info)
    }));
    if let Err(e) = dap::connect() {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // `twila help bench` is `twila bench --help`: the commands that print
    // their own help say it the same way either way.
    let args: Vec<&str> = match args.as_slice() {
        ["help", cmd]
            if matches!(
                *cmd,
                "bench" | "drive" | "build" | "publish-update" | "updates"
            ) =>
        {
            vec![*cmd, "--help"]
        }
        _ => args,
    };
    // `twila <command> --help`, for the commands that don't print their
    // own (bench, drive, build, publish-update and updates do).
    if let [cmd, rest @ ..] = args.as_slice()
        && help::asks(rest)
        && !matches!(
            *cmd,
            "bench" | "drive" | "build" | "publish-update" | "updates"
        )
        && let Some(text) = help::command(cmd)
    {
        print!("{text}");
        return ExitCode::SUCCESS;
    }
    match args.as_slice() {
        [] => {
            println!("{}", help::welcome(&long_version()));
            ExitCode::SUCCESS
        }
        ["--version" | "-V" | "version"] => {
            println!("{}", long_version());
            ExitCode::SUCCESS
        }
        ["help" | "--help" | "-h", rest @ ..] => help::help(rest),
        ["doctor", rest @ ..] => doctor(rest),
        ["new", rest @ ..] => new::run(rest),
        ["check", rest @ ..] => check::run(rest, color()),
        ["fix", rest @ ..] => fix::run(rest, color()),
        ["fmt", rest @ ..] => fmt::run(rest),
        ["i18n", rest @ ..] => i18n::run(rest),
        ["run", rest @ ..] => run::run(rest, color()),
        ["build", "android", rest @ ..] => android::run(rest, color()),
        ["build", "ios", rest @ ..] => ios::run(rest, color()),
        ["build", rest @ ..] if help::asks(rest) => {
            print!("{}", help::command("build").unwrap_or_default());
            ExitCode::SUCCESS
        }
        ["build", ..] => usage_error(
            "`twila build` needs a platform: android or ios",
            "twila build android",
        ),
        ["dev", rest @ ..] => run::dev(rest),
        ["bench", rest @ ..] => bench::run(rest, color()),
        ["test", rest @ ..] => test::run(rest, color()),
        ["drive", rest @ ..] => run::drive(rest, color()),
        ["mcp", rest @ ..] => mcp::run(rest),
        ["docs", rest @ ..] => docs::run(rest),
        ["mock-server", rest @ ..] => mockserver::run(rest),
        ["add", rest @ ..] => pkg::add(rest),
        ["remove", rest @ ..] => pkg::remove(rest),
        ["install", rest @ ..] => pkg::install(rest),
        ["publish-update", rest @ ..] => ota::run(rest, color()),
        ["updates", rest @ ..] => ota::updates_cmd(rest),
        ["crashes", rest @ ..] => crashes(rest),
        ["lsp", rest @ ..] => lsp(rest),
        ["dap", rest @ ..] => dap::run(rest),
        ["explain", code] => explain(code),
        ["explain", ..] => usage_error(
            "`twila explain` takes one error code",
            "twila explain E0702",
        ),
        [other, ..] => help::unknown_command(other),
    }
}

/// Crash reports Twila apps logged on the connected device (tag
/// `TwilaCrash`); each app also keeps its own in `files/twila/crashes.log`.
fn crashes(flags: &[&str]) -> ExitCode {
    let clear = match flags {
        [] => false,
        ["--clear"] => true,
        [flag, ..] => return help::unknown_flag("crashes", flag, &["--clear"]),
    };
    let args: &[&str] = if clear {
        &["logcat", "-b", "main", "-c"]
    } else {
        &["logcat", "-d", "-v", "time", "-s", "TwilaCrash:E"]
    };
    match std::process::Command::new("adb").args(args).output() {
        Ok(out) if out.status.success() => {
            if clear {
                return ExitCode::SUCCESS;
            }
            let text = String::from_utf8_lossy(&out.stdout);
            let lines: Vec<&str> = text
                .lines()
                .filter(|l| l.contains("TwilaCrash"))
                .map(|l| l.split_once("): ").map_or(l, |(_, m)| m))
                .collect();
            if lines.is_empty() {
                println!("No crashes reported.");
            } else {
                println!("{}", lines.join("\n"));
            }
            ExitCode::SUCCESS
        }
        Ok(out) => {
            eprintln!(
                "error: adb failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: can't run adb ({e}); `twila doctor` checks the Android tools");
            ExitCode::FAILURE
        }
    }
}

fn doctor(flags: &[&str]) -> ExitCode {
    let json = match flags {
        [] => false,
        ["--json"] => true,
        [flag, ..] => return help::unknown_flag("doctor", flag, &["--json"]),
    };
    let checks = doctor::run_checks(&probe::System);
    if json {
        print!("{}", render::json(&checks, VERSION));
    } else {
        let style = render::Style { color: color() };
        print!("{}", render::text(&checks, VERSION, style));
    }
    if checks.iter().any(doctor::Check::is_fail) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `twila lsp`: the language server on stdin and stdout. `--bench [lines]`
/// times how soon errors show after a keystroke on a generated project.
fn lsp(flags: &[&str]) -> ExitCode {
    match flags {
        [] | ["--stdio"] => match twila_lsp::serve(std::io::stdin(), std::io::stdout()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: twila lsp: {e}");
                ExitCode::FAILURE
            }
        },
        ["--bench", rest @ ..] => {
            let lines = match rest {
                [] => 10_000,
                [n] => match n.parse() {
                    Ok(n) => n,
                    Err(_) => {
                        return usage_error(
                            "`--bench` takes a number of lines",
                            "twila lsp --bench 10000",
                        );
                    }
                },
                _ => {
                    return usage_error(
                        "`--bench` takes a number of lines",
                        "twila lsp --bench 10000",
                    );
                }
            };
            match twila_lsp::bench::run(lines, 40) {
                Ok(r) => {
                    println!("{} lines in {} files", r.lines, r.files);
                    println!("open: {:.1} ms to the first diagnostics", r.open_ms);
                    println!(
                        "keystroke to diagnostics over {} edits: median {:.1} ms, p95 {:.1} ms, max {:.1} ms (budget 100 ms)",
                        r.edit_ms.len(),
                        r.median(),
                        r.p95(),
                        r.max()
                    );
                    if r.p95() < 100.0 {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                Err(e) => {
                    eprintln!("error: twila lsp --bench: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        [flag, ..] => help::unknown_flag("lsp", flag, &["--stdio", "--bench"]),
    }
}

/// Color only for a terminal, and never with `NO_COLOR` set.
fn color() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn explain(code: &str) -> ExitCode {
    match explain::lookup(code) {
        Some(entry) => {
            print!("{}", explain::render(entry));
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("error: {}", explain::missing(code));
            ExitCode::FAILURE
        }
    }
}

/// A command used the wrong way: what's wrong and an example of the
/// right way.
fn usage_error(headline: &str, example: &str) -> ExitCode {
    eprintln!("error: {headline}");
    eprintln!();
    eprintln!("help: for example");
    eprintln!("  │ {example}");
    ExitCode::FAILURE
}
