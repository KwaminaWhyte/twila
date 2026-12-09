//! The `twila` command-line tool.

mod android;
mod bench;
mod bindings;
mod build;
mod check;
mod config;
mod docs;
mod doctor;
mod fix;
mod fmt;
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

/// What `twila --version` prints: `twila 0.1.0-alpha.1 (1a2b3c4)`.
fn long_version() -> String {
    if GIT_HASH.is_empty() {
        format!("twila {VERSION}")
    } else {
        format!("twila {VERSION} ({GIT_HASH})")
    }
}

const USAGE: &str = "\
Usage: twila <command>

Commands:
  new <name> [--template T]  A new app in its own folder, with tests and an AGENTS.md for AI agents
                          (templates: app, tabs, game, offline-first, auth, chat; `twila new --list`)
  check [paths] [--json]  Check .twl files for errors (default: the current folder)
  fix [paths] [--all] [--json]  Apply the fixes `check` suggests (`--all`: medium confidence ones too)
  fmt [paths] [--check]   Format .twl files (`--check` only reports)
  i18n extract [paths] [--locale fr]  Write the strings views show into locales/*.json (adds fr.json)
  run --headless <app.twl> [--mocks m.json] [--env E]  Run the app without a screen and print what it shows
  dev --web <app.twl> [--port 7700]          Preview in the browser; edits show on save, state kept
  dev --android <app.twl>                    Run on a phone or emulator (dev host app); edits show on save
  dev --ios <app.twl> [--simulator]          Run on a connected iPhone (over Wi-Fi) or the iOS simulator; edits show on save
  build android <app.twl> [--aab|--release] Release build: APK per ABI (or AAB) with a size report
  build ios <app.twl> [--team ID]          Release build: signed .ipa (or --simulator, --store, --upload) with a size report
  bench <app.twl> [--android | --ios [--simulator]] [--runs 10]  Release build on the connected phone: launch time, size, memory, frames
  test [paths] [--mocks m.json] [--filter text] [--update]  Run `test` blocks on the headless host (`--update` saves snapshots again)
  test --ios [--simulator] | --android <paths>  Run them on an iPhone, the simulator or an Android phone
  drive <command>         Drive a running app like a user: `twila drive help`
  crashes [--clear]       Crash reports from the connected phone's apps (`--clear` forgets them)
  add <name>[@range] [--git URL [--tag T]] [--path DIR]  Add a package to twila.toml and twila.lock
  remove <name>     Remove a package
  install           Fetch every package twila.toml asks for; write twila.lock
  publish-update <app.twl> [--channel C] [--rollout PCT]  Sign the program and assets as an over-the-air update (`--new-key` makes the key)
  updates list | promote <v> --to <channel> | rollout <pct> | rollback  <app.twl>  Edit what each update channel runs
  mock-server <mocks.json> [--port 7701]   A real HTTP server answering from mocks
  (run and dev take `--api https://api.example.com=http://localhost:7701` to send requests elsewhere;
   dev takes `--env production` to use twila.toml's [env] values and the real servers, no mocks)
  doctor [--json]   Check the tools needed to build for Android and iOS
  docs --llm [--out DIR]  The whole reference for AI agents in one Markdown file (`--out`: llms-full.txt, llms.txt)
  mcp               The MCP server for AI agents, over stdio: `claude mcp add twila -- twila mcp`
  explain <code>    Explain an error code, e.g. `twila explain E0702`
  lsp               Language server for editors (stdin and stdout); `--bench` times errors after a keystroke
  --version         Print the version";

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
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--version" | "-V" | "version"] => {
            println!("{}", long_version());
            ExitCode::SUCCESS
        }
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        ["doctor", rest @ ..] => doctor(rest),
        ["new", rest @ ..] => new::run(rest),
        ["check", rest @ ..] => check::run(rest, color()),
        ["fix", rest @ ..] => fix::run(rest, color()),
        ["fmt", rest @ ..] => fmt::run(rest),
        ["i18n", rest @ ..] => i18n::run(rest),
        ["run", rest @ ..] => run::run(rest, color()),
        ["build", "android", rest @ ..] => android::run(rest, color()),
        ["build", "ios", rest @ ..] => ios::run(rest, color()),
        ["build", ..] => usage_error(
            "`twila build` needs a target: android or ios",
            "twila build android app.twl",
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
        ["explain", code] => explain(code),
        ["explain"] => usage_error("`twila explain` needs an error code", "twila explain E0702"),
        [other, ..] => usage_error(
            &format!("`twila` doesn't have a command called `{other}`"),
            "twila help",
        ),
    }
}

/// Crash reports Twila apps logged on the connected device (tag
/// `TwilaCrash`); each app also keeps its own in `files/twila/crashes.log`.
fn crashes(flags: &[&str]) -> ExitCode {
    let clear = match flags {
        [] => false,
        ["--clear"] => true,
        [flag, ..] => {
            return usage_error(
                &format!("`twila crashes` doesn't take `{flag}`"),
                "twila crashes",
            );
        }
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
        [flag, ..] => {
            return usage_error(
                &format!("`twila doctor` doesn't take `{flag}`"),
                "twila doctor --json",
            );
        }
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
        [flag, ..] => usage_error(&format!("`twila lsp` doesn't take `{flag}`"), "twila lsp"),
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
            let known: Vec<&str> = explain::ENTRIES.iter().map(|e| e.code).collect();
            eprintln!("error: there's no explanation for `{code}` yet");
            eprintln!();
            eprintln!("Codes with explanations so far: {}", known.join(", "));
            ExitCode::FAILURE
        }
    }
}

fn usage_error(headline: &str, example: &str) -> ExitCode {
    eprintln!("error: {headline}");
    eprintln!();
    eprintln!("help: for example");
    eprintln!("  │ {example}");
    eprintln!();
    eprintln!("{USAGE}");
    ExitCode::FAILURE
}
