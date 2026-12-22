//! `twila help`, `twila <command> --help`, and the "did you mean" hints
//! for a mistyped command or flag. One table feeds all of them, so the
//! list and each command's own help can't disagree.

use std::process::ExitCode;

/// One line of `twila help`. A command with several forms (`dev --web`,
/// `dev --android`) has a line for each, with the same `name`.
struct Line {
    name: &'static str,
    args: &'static str,
    about: &'static str,
}

const LINES: &[Line] = &[
    Line {
        name: "new",
        args: "<name> [--template T]",
        about: "A new app in its own folder, with tests and an AGENTS.md (`--list`: the templates)",
    },
    Line {
        name: "check",
        args: "[paths] [--json]",
        about: "Check .twl files for errors (default: the current folder)",
    },
    Line {
        name: "fix",
        args: "[paths] [--all] [--json]",
        about: "Apply the fixes `check` suggests (`--all`: medium confidence ones too)",
    },
    Line {
        name: "fmt",
        args: "[paths] [--check]",
        about: "Format .twl files (`--check` only reports)",
    },
    Line {
        name: "test",
        args: "[paths] [--filter text] [--mocks m.json] [--update]",
        about: "Run `test` blocks headless (`--update` saves snapshots again)",
    },
    Line {
        name: "test",
        args: "--ios [--simulator] | --android [paths]",
        about: "Run them on an iPhone, the simulator or an Android phone",
    },
    Line {
        name: "run",
        args: "--headless [app.twl] [--mocks m.json] [--env E]",
        about: "Run it without a screen and print what it shows",
    },
    Line {
        name: "dev",
        args: "--web [app.twl] [--port 7700]",
        about: "Preview in the browser; edits show on save",
    },
    Line {
        name: "dev",
        args: "--android [app.twl]",
        about: "Run on an Android phone or emulator",
    },
    Line {
        name: "dev",
        args: "--ios [app.twl] [--simulator]",
        about: "Run on an iPhone (over Wi-Fi) or the simulator",
    },
    Line {
        name: "dev",
        args: "--mac [app.twl]",
        about: "A window on this Mac (experimental)",
    },
    Line {
        name: "drive",
        args: "<command>",
        about: "Drive a running app like a person: `twila drive help`",
    },
    Line {
        name: "build",
        args: "android [app.twl] [--aab | --release]",
        about: "Release build: an APK per ABI, or an AAB",
    },
    Line {
        name: "build",
        args: "ios [app.twl] [--team ID]",
        about: "Release build: a signed .ipa (or --simulator, --store, --upload)",
    },
    Line {
        name: "bench",
        args: "[app.twl] [--android | --ios [--simulator]]",
        about: "Launch time, size, memory and frames on the connected phone",
    },
    Line {
        name: "crashes",
        args: "[--clear]",
        about: "Crash reports from the connected Android phone's apps",
    },
    Line {
        name: "i18n",
        args: "extract [paths] [--locale fr]",
        about: "Write the strings views show into locales/*.json",
    },
    Line {
        name: "add",
        args: "<name>[@range] [--git URL] [--path DIR]",
        about: "Add a package to twila.toml and twila.lock",
    },
    Line {
        name: "remove",
        args: "<name>",
        about: "Remove a package",
    },
    Line {
        name: "install",
        args: "",
        about: "Fetch every package twila.toml asks for; write twila.lock",
    },
    Line {
        name: "publish-update",
        args: "[app.twl] [--channel C] [--rollout PCT]",
        about: "Sign the app as an over-the-air update",
    },
    Line {
        name: "updates",
        args: "list | promote | rollout | rollback",
        about: "Change what each update channel runs",
    },
    Line {
        name: "mock-server",
        args: "<mocks.json> [--port 7701]",
        about: "A real HTTP server that answers from mocks",
    },
    Line {
        name: "doctor",
        args: "[--json]",
        about: "Check the tools needed to build for Android and iOS",
    },
    Line {
        name: "explain",
        args: "<code>",
        about: "Explain an error code, e.g. `twila explain E0702`",
    },
    Line {
        name: "docs",
        args: "--llm [--out DIR]",
        about: "The whole reference for AI agents in one Markdown file",
    },
    Line {
        name: "mcp",
        args: "",
        about: "The MCP server for AI agents: `claude mcp add twila -- twila mcp`",
    },
    Line {
        name: "lsp",
        args: "[--bench [lines]]",
        about: "The language server for editors",
    },
    Line {
        name: "dap",
        args: "",
        about: "The debugger for editors",
    },
    Line {
        name: "help",
        args: "[command]",
        about: "This list, or one command's help",
    },
];

/// More about a command, below its usage lines in `twila <command> --help`.
fn more(name: &str) -> &'static str {
    match name {
        "new" => {
            "  Templates: app (the default), tabs, game, offline-first, auth, chat.\n\
             \n\
             Examples:\n\
             \x20 twila new market-list\n\
             \x20 twila new market-list --template tabs\n\
             \x20 twila new --list"
        }
        "check" => {
            "  Checks the files named, or every .twl file in the current folder, with\n\
             \x20 the files each app imports. Exits 1 when there are errors.\n\
             \x20 `--json` prints one JSON object (the schema in docs/04 §3), for tools.\n\
             \n\
             Examples:\n\
             \x20 twila check\n\
             \x20 twila check app/screens/home.twl --json"
        }
        "fix" => {
            "  Writes every `high` confidence fix `twila check` suggests into the files,\n\
             \x20 then checks again. `--all` applies `medium` ones too.\n\
             \n\
             Examples:\n\
             \x20 twila fix\n\
             \x20 twila fix --all --json"
        }
        "fmt" => {
            "  Rewrites .twl files in the one Twila layout; there are no options (ADR-012).\n\
             \x20 `--check` changes nothing and exits 1 if a file isn't formatted, for CI.\n\
             \n\
             Examples:\n\
             \x20 twila fmt\n\
             \x20 twila fmt --check examples/"
        }
        "test" => {
            "  Runs every `test \"...\" { }` block in the files named (default: the\n\
             \x20 current folder). `--filter` runs only tests whose name contains the text.\n\
             \x20 Requests are answered from `<app>.mocks.json` and `mocks/`, or `--mocks`.\n\
             \n\
             Examples:\n\
             \x20 twila test\n\
             \x20 twila test --filter \"sign in\"\n\
             \x20 twila test --ios --simulator"
        }
        "run" => {
            "  Runs the app without a screen and prints its first screen as a view tree.\n\
             \x20 In a project folder, leave the file out: the app is app/app.twl.\n\
             \x20 To see the app, use `twila dev --web` instead.\n\
             \n\
             Examples:\n\
             \x20 twila run --headless\n\
             \x20 twila run --headless app/app.twl --mocks mocks/demo.json"
        }
        "dev" => {
            "  Runs the app and reloads it on every save, keeping its state. `twila drive`\n\
             \x20 drives what it shows. `--env production` uses twila.toml's [env] values\n\
             \x20 and the real servers; `--api FROM=TO` sends requests elsewhere.\n\
             \x20 A busy `--port` moves to the next free one.\n\
             \n\
             Examples:\n\
             \x20 twila dev --web\n\
             \x20 twila dev --ios --simulator\n\
             \x20 twila dev --android --env staging"
        }
        "build" => {
            "  `twila build android --help` and `twila build ios --help` say more.\n\
             \n\
             Examples:\n\
             \x20 twila build android --release\n\
             \x20 twila build ios --team ABCDE12345"
        }
        "crashes" => {
            "  Reads the crash reports Twila apps logged on the Android phone `adb` sees.\n\
             \x20 `--clear` forgets them."
        }
        "i18n" => {
            "  Updates each file in locales/ with every string the app's views show:\n\
             \x20 new ones are added empty to translate, translations are kept.\n\
             \x20 `--locale fr` starts locales/fr.json if there isn't one.\n\
             \n\
             Example:\n\
             \x20 twila i18n extract --locale fr"
        }
        "add" => {
            "  From the registry, a git repository (`--tag T` or `--rev R` pins it) or\n\
             \x20 a folder on this computer.\n\
             \n\
             Examples:\n\
             \x20 twila add charts\n\
             \x20 twila add charts@^1.2\n\
             \x20 twila add charts --git https://github.com/twila-pkgs/charts --tag v1.2.0\n\
             \x20 twila add charts --path ../charts"
        }
        "remove" => "Example:\n  twila remove charts",
        "install" => "  Run it in the folder with twila.toml.",
        "mock-server" => {
            "  Serves the mocks file over HTTP, for a phone build or another tool.\n\
             \n\
             Example:\n\
             \x20 twila mock-server app.mocks.json --port 7701"
        }
        "doctor" => {
            "  Checks Rust, the Android SDK and NDK, Java, Xcode and signing, and says\n\
             \x20 how to install what's missing. Exits 1 if something needed is missing."
        }
        "explain" => {
            "  Every error and warning names its code: `error[E0204]`.\n\
             \n\
             Example:\n\
             \x20 twila explain E0204"
        }
        "docs" => {
            "  `--llm` prints the language reference, the standard library and the CLI\n\
             \x20 as one Markdown file for AI agents. `--out DIR` writes llms-full.txt and\n\
             \x20 llms.txt there instead."
        }
        "mcp" => {
            "  An MCP client starts it and talks JSON-RPC on stdin and stdout. Its tools\n\
             \x20 are this CLI: check, fix, run, drive_*, explain, docs_search.\n\
             \n\
             Example:\n\
             \x20 claude mcp add twila -- twila mcp"
        }
        "dap" => {
            "  Editors start it, over the Debug Adapter Protocol. Its `launch` takes\n\
             \x20 `program` (a .twl file or a folder), `mode` (\"test\" or \"web\"), `filter`\n\
             \x20 (part of a test's name) and `cwd`. Code on a phone can't be paused yet."
        }
        "lsp" => {
            "  Editors start it. `--bench [lines]` times how soon errors show after a\n\
             \x20 keystroke on a generated project (default 10000 lines)."
        }
        _ => "",
    }
}

/// The widest command line in `twila help` that keeps its words beside it.
const WIDE: usize = 34;

/// Every command name, once each, in the order `twila help` lists them.
pub fn names() -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for l in LINES {
        if !out.contains(&l.name) {
            out.push(l.name);
        }
    }
    out
}

/// `twila help`: every command, aligned.
pub fn usage() -> String {
    let left: Vec<String> = LINES
        .iter()
        .map(|l| {
            if l.args.is_empty() {
                l.name.to_string()
            } else {
                format!("{} {}", l.name, l.args)
            }
        })
        .collect();
    // A long left side puts its words on the next line, so the list fits
    // a terminal 100 columns wide.
    let width = left
        .iter()
        .map(|s| s.chars().count())
        .filter(|n| *n <= WIDE)
        .max()
        .unwrap_or(0);
    let mut out = String::from("Usage: twila <command> [args]\n\nCommands:\n");
    for (l, left) in LINES.iter().zip(&left) {
        if left.chars().count() > WIDE {
            out.push_str(&format!("  {left}\n  {:width$}  {}\n", "", l.about));
        } else {
            out.push_str(&format!("  {left:<width$}  {}\n", l.about));
        }
    }
    out.push_str(
        "\n`twila <command> --help` says more about one. New here? `twila new my-app`, then follow what it prints.",
    );
    out
}

/// `twila <name> --help`, or `None` for a command that isn't one.
pub fn command(name: &str) -> Option<String> {
    let lines: Vec<&Line> = LINES.iter().filter(|l| l.name == name).collect();
    let first = lines.first()?;
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        let lead = if i == 0 { "Usage:" } else { "      " };
        out.push_str(format!("{lead} twila {} {}", l.name, l.args).trim_end());
        out.push('\n');
    }
    out.push('\n');
    if lines.len() == 1 {
        out.push_str(&format!("  {}\n", first.about));
    } else {
        // Each form by its first word: `--web`, `--android`.
        let key = |l: &Line| l.args.split(' ').next().unwrap_or_default();
        let width = lines.iter().map(|l| key(l).len()).max().unwrap_or(0);
        for l in &lines {
            out.push_str(&format!("  {:<width$}  {}\n", key(l), l.about));
        }
    }
    let more = more(name);
    if !more.is_empty() {
        out.push('\n');
        out.push_str(more);
        out.push('\n');
    }
    Some(out)
}

/// `twila help [command]`.
pub fn help(args: &[&str]) -> ExitCode {
    match args {
        [] => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        [name, ..] => match command(name) {
            Some(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            None => unknown_command(name),
        },
    }
}

/// What `twila` alone prints: what it is and where to start.
pub fn welcome(version: &str) -> String {
    format!(
        "{version}: native mobile apps from one language\n\
         \n\
         Start here:\n\
         \x20 twila new my-app      a new app, with tests\n\
         \x20 twila check           find errors\n\
         \x20 twila test            run the tests\n\
         \x20 twila dev --web       see the app in the browser\n\
         \n\
         `twila help` lists every command."
    )
}

/// A word that isn't a command: the nearest one, if it's a likely typo.
pub fn unknown_command(word: &str) -> ExitCode {
    eprintln!("error: `twila` has no command `{word}`");
    eprintln!();
    match twila_diagnostics::closest(word, names()) {
        Some(near) => {
            eprintln!("help: did you mean `{near}`?");
            eprintln!("  │ twila {near}");
        }
        None => eprintln!("help: `twila help` lists every command"),
    }
    ExitCode::FAILURE
}

/// A flag `twila <cmd>` doesn't take: the nearest one it does, if it's
/// a likely typo, else where its help is. `cmd` is the command as typed
/// (`build android`); `known` the flags it takes.
pub fn unknown_flag(cmd: &str, flag: &str, known: &[&str]) -> ExitCode {
    eprintln!("error: `twila {cmd}` doesn't take `{flag}`");
    eprintln!();
    match twila_diagnostics::closest(flag, known.iter().copied()) {
        Some(near) => eprintln!("help: did you mean `{near}`?"),
        None if known.is_empty() => eprintln!("help: `twila {cmd}` takes nothing after it"),
        None => eprintln!(
            "help: it takes {}; `twila {cmd} --help` says more",
            known
                .iter()
                .map(|k| format!("`{k}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
    ExitCode::FAILURE
}

/// Whether the arguments ask for help.
pub fn asks(args: &[&str]) -> bool {
    args.iter().any(|a| matches!(*a, "--help" | "-h"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_help() {
        for name in names() {
            let text = command(name).unwrap();
            assert!(text.starts_with(&format!("Usage: twila {name}")), "{text}");
        }
    }

    #[test]
    fn the_list_is_aligned() {
        let text = usage();
        let columns: Vec<usize> = text
            .lines()
            .filter(|l| l.starts_with("  "))
            .filter_map(|l| {
                LINES
                    .iter()
                    .find(|x| l.ends_with(x.about))
                    .map(|x| l.chars().count() - x.about.chars().count())
            })
            .collect();
        assert_eq!(columns.len(), LINES.len(), "{text}");
        assert!(columns.windows(2).all(|w| w[0] == w[1]), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 120), "{text}");
    }

    #[test]
    fn a_typo_finds_the_command() {
        assert_eq!(twila_diagnostics::closest("chek", names()), Some("check"));
        assert_eq!(twila_diagnostics::closest("tset", names()), Some("test"));
        assert_eq!(twila_diagnostics::closest("buidl", names()), Some("build"));
    }
}
