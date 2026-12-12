//! `twila mcp`: the MCP server (docs/05 §5, ADR-039). It reads JSON-RPC
//! from stdin and answers on stdout; every tool runs the same code as the
//! matching `twila` command, so an agent sees what a person at the terminal
//! sees. Nothing else may print to stdout while it runs.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use twila_diagnostics::explain;
use twila_mcp::{Info, Json, Reply, Tool, Tools, boolean, number, one_of, schema, string, strings};

const INSTRUCTIONS: &str = "\
Twila is a language for native mobile apps (.twl files). These tools are the `twila` CLI.
The loop: edit .twl files; call `check` and read the JSON diagnostics (each has a code, a place and often a fix);
call `fix` to apply the safe fixes; repeat until `check` says ok. Then `run` (headless: true) starts the app
without a screen and returns its view tree; `drive_tap`, `drive_type`, `drive_wait` and the other drive_ tools use it
like a person would, and `drive_tree` shows the screen again. `test` blocks run with the CLI: `twila test`.
For language questions call `docs_search`; for an error code call `explain`. Paths are relative to the folder
the server started in. `screenshot` needs an app on a phone or simulator (`run` with headless: false).";

pub fn run(args: &[&str]) -> ExitCode {
    if let Some(a) = args.first() {
        eprintln!("error: `twila mcp` doesn't take `{a}`");
        eprintln!();
        eprintln!("help: an MCP client starts it, for example");
        eprintln!("  │ claude mcp add twila -- twila mcp");
        return ExitCode::FAILURE;
    }
    let info = Info {
        name: "twila",
        version: crate::VERSION,
        instructions: INSTRUCTIONS,
    };
    let mut server = Server::default();
    let stdin = std::io::stdin();
    twila_mcp::serve(&mut server, &info, stdin.lock(), std::io::stdout());
    ExitCode::SUCCESS
}

/// The server's state: the sessions it started, stopped when it ends.
#[derive(Default)]
pub struct Server {
    /// The port of the headless session `run` started.
    headless: Option<u16>,
    /// `twila dev` for a phone, simulator or browser, started by `run`.
    dev: Option<Child>,
    /// The docs, split into sections the first time they're searched.
    sections: Option<Vec<twila_mcp::docs::Section>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop_ours();
    }
}

impl Server {
    /// Stop the sessions this server started, not ones a person did.
    fn stop_ours(&mut self) {
        if let Some(port) = self.headless.take()
            && crate::run::session_port() == Some(port)
        {
            let _ = crate::run::drive_once(&["stop"]);
        }
        if let Some(mut child) = self.dev.take() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(Path::new(".twila").join("drive-port"));
        }
    }
}

/// A `drive_` tool: the `twila drive` verb and its arguments, in order.
struct Drive {
    name: &'static str,
    verb: &'static str,
    description: &'static str,
    params: &'static [(&'static str, Kind, bool, &'static str)],
    read_only: bool,
}

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Number,
    /// `true` gives the word, `false` gives nothing (a flag).
    Flag(&'static str),
    /// `true` and `false` give these words.
    OnOff(&'static str, &'static str),
    /// A list of words, each its own argument.
    Words,
    Choice(&'static [&'static str]),
}

const TARGET: &str =
    "The text the view shows (a button's label, a row's text, a field's placeholder) or `#id`.";

const DRIVES: &[Drive] = &[
    Drive {
        name: "drive_tree",
        verb: "tree",
        description: "The screen as a tree of views: each view's kind, `#id`, text and props. This is how to see the app; prefer it to screenshots.",
        params: &[(
            "frames",
            Kind::Flag("--frames"),
            false,
            "Also give each view's frame (x, y, width, height) from layout.",
        )],
        read_only: true,
    },
    Drive {
        name: "drive_tap",
        verb: "tap",
        description: "Tap what shows this text: a button, a row, a checkbox, a tab, a link (`twila drive tap`).",
        params: &[("target", Kind::Text, true, TARGET)],
        read_only: false,
    },
    Drive {
        name: "drive_type",
        verb: "type",
        description: "Type into the text field with this placeholder or `#id`, replacing what's in it (`twila drive type`).",
        params: &[
            (
                "target",
                Kind::Text,
                true,
                "The field's placeholder or `#id`.",
            ),
            ("text", Kind::Text, true, "What to type."),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_wait",
        verb: "wait",
        description: "Wait until this text shows; fails with the screen's tree if it doesn't in time (`twila drive wait`).",
        params: &[
            ("text", Kind::Text, true, "The text to wait for."),
            (
                "seconds",
                Kind::Number,
                false,
                "How long to wait (default 5).",
            ),
        ],
        read_only: true,
    },
    Drive {
        name: "drive_back",
        verb: "back",
        description: "Go back as the person would: the back button or gesture. A screen with `confirmLeave:` asks first; tap \"Discard\" to go.",
        params: &[],
        read_only: false,
    },
    Drive {
        name: "drive_dismiss",
        verb: "dismiss",
        description: "Close the modal or sheet that's showing.",
        params: &[],
        read_only: false,
    },
    Drive {
        name: "drive_open",
        verb: "open",
        description: "Open the app with a link, as a tapped link or QR code would (the app's `on open(link)`).",
        params: &[(
            "url",
            Kind::Text,
            true,
            "The link, like `ridge://card/9967`.",
        )],
        read_only: false,
    },
    Drive {
        name: "drive_refresh",
        verb: "refresh",
        description: "Pull the list that's showing down to refresh it (its `refresh:`).",
        params: &[],
        read_only: false,
    },
    Drive {
        name: "drive_scroll_to_end",
        verb: "scrollToEnd",
        description: "Scroll the list that's showing to its end, so its `more:` loads the next page.",
        params: &[],
        read_only: false,
    },
    Drive {
        name: "drive_scroll_to",
        verb: "scrollTo",
        description: "Scroll the list that's showing (one with `at:`) until this item is at its top.",
        params: &[("row", Kind::Number, true, "The item's index, from 0.")],
        read_only: false,
    },
    Drive {
        name: "drive_swipe",
        verb: "swipe",
        description: "Swipe a list row and tap one of its swipe actions (`action` is the action's label, like \"Delete\"), or swipe a view with `on swipe` (`action` is left, right, up or down).",
        params: &[
            ("target", Kind::Text, true, TARGET),
            (
                "action",
                Kind::Text,
                true,
                "A swipe action's label, or left, right, up or down.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_long_press",
        verb: "longPress",
        description: "Press and hold what shows this text (its `on longPress`).",
        params: &[("target", Kind::Text, true, TARGET)],
        read_only: false,
    },
    Drive {
        name: "drive_menu",
        verb: "menu",
        description: "Press and hold what shows this text and tap a button in its context menu (`menu:`).",
        params: &[
            ("target", Kind::Text, true, TARGET),
            ("action", Kind::Text, true, "The menu button's label."),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_double_tap",
        verb: "doubleTap",
        description: "Tap twice (its `on doubleTap`).",
        params: &[("target", Kind::Text, true, TARGET)],
        read_only: false,
    },
    Drive {
        name: "drive_drag",
        verb: "drag",
        description: "Drag what shows this text by dx, dy points and let go (`on drag`, `on dragEnd`).",
        params: &[
            ("target", Kind::Text, true, TARGET),
            (
                "dx",
                Kind::Number,
                true,
                "Points to the right (negative: left).",
            ),
            ("dy", Kind::Number, true, "Points down (negative: up)."),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_pinch",
        verb: "pinch",
        description: "Pinch what shows this text to a scale (its `on pinch`).",
        params: &[
            ("target", Kind::Text, true, TARGET),
            (
                "scale",
                Kind::Number,
                true,
                "Above 1 zooms in, below 1 zooms out.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_rotate",
        verb: "rotate",
        description: "Turn what shows this text with two fingers (its `on rotate`, `on rotateEnd`).",
        params: &[
            ("target", Kind::Text, true, TARGET),
            (
                "degrees",
                Kind::Number,
                true,
                "Clockwise; negative turns the other way.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_state",
        verb: "state",
        description: "The showing screen's `state` values, and the app's. Tells an input problem from a display problem.",
        params: &[],
        read_only: true,
    },
    Drive {
        name: "drive_offline",
        verb: "offline",
        description: "Make requests get no answer, as with no connection (true), or connect again (false).",
        params: &[(
            "offline",
            Kind::OnOff("on", "off"),
            true,
            "true: offline; false: online.",
        )],
        read_only: false,
    },
    Drive {
        name: "drive_pass",
        verb: "pass",
        description: "Move the clock on: sleeps end, timers fire, retries and reconnects go.",
        params: &[("seconds", Kind::Number, true, "How much time passes.")],
        read_only: false,
    },
    Drive {
        name: "drive_receive",
        verb: "receive",
        description: "The server sends text on the app's open WebSocket or event stream to this address.",
        params: &[
            (
                "url",
                Kind::Text,
                true,
                "The socket's or stream's address, as the app opened it.",
            ),
            ("text", Kind::Text, true, "The message."),
            (
                "event",
                Kind::Text,
                false,
                "An event stream's event name (default \"message\").",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_locale",
        verb: "locale",
        description: "Without `code`: the app's language. With it: show the app in another language, as if the phone's changed (fr, ar-EG).",
        params: &[(
            "code",
            Kind::Text,
            false,
            "A language code, like `fr` or `ar-EG`.",
        )],
        read_only: false,
    },
    Drive {
        name: "drive_permission",
        verb: "permission",
        description: "Set a permission as the person would answer it.",
        params: &[
            (
                "kind",
                Kind::Choice(twila_runtime::standin::PERMISSIONS),
                true,
                "Which permission.",
            ),
            (
                "status",
                Kind::Choice(twila_runtime::standin::STATUSES),
                true,
                "The answer.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_handed_off",
        verb: "handedOff",
        description: "What the app handed to the phone so far: calls, links, copies, shares, review asks.",
        params: &[],
        read_only: true,
    },
    Drive {
        name: "drive_widget",
        verb: "widget",
        description: "A home screen widget's words as the app last drew it with `Widgets.update` (ADR-045).",
        params: &[
            (
                "name",
                Kind::Text,
                true,
                "The `widget`'s name, like `Balance`.",
            ),
            (
                "size",
                Kind::Choice(&["small", "medium", "large", "lockScreen"]),
                false,
                "The size to read; small unless given.",
            ),
        ],
        read_only: true,
    },
    Drive {
        name: "drive_live_activities",
        verb: "liveActivities",
        description: "The Live Activities showing, a line each: the widget's name and its lock screen words (ADR-045).",
        params: &[],
        read_only: true,
    },
    Drive {
        name: "drive_tracked",
        verb: "tracked",
        description: "What the app gave `track(...)` so far.",
        params: &[],
        read_only: true,
    },
    Drive {
        name: "drive_flags",
        verb: "flags",
        description: "Set feature flags as the app's server would.",
        params: &[("flags", Kind::Words, true, "Each `name=on` or `name=off`.")],
        read_only: false,
    },
    Drive {
        name: "drive_location",
        verb: "location",
        description: "Put the phone at a place: `Location.current()` and `on location` get it.",
        params: &[
            ("latitude", Kind::Number, true, "Degrees north."),
            ("longitude", Kind::Number, true, "Degrees east."),
            (
                "accuracy",
                Kind::Number,
                false,
                "How far off it may be, in metres.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_pick",
        verb: "pick",
        description: "What the camera and the photo and file pickers give from now on. No files: the person cancels.",
        params: &[("files", Kind::Words, false, "Paths of the files picked.")],
        read_only: false,
    },
    Drive {
        name: "drive_scan",
        verb: "scan",
        description: "The code the scanner reads from now on. No code: the person closes it.",
        params: &[("code", Kind::Text, false, "The scanned text.")],
        read_only: false,
    },
    Drive {
        name: "drive_push",
        verb: "push",
        description: "A push message arrives: with the app open (`open`: its `on push`), or tapped by the person (`tap`: its link opens).",
        params: &[
            ("how", Kind::Choice(&["open", "tap"]), true, "open or tap."),
            (
                "message",
                Kind::Text,
                true,
                "The message as JSON: {\"title\": \"Paid\", \"body\": \"...\", \"data\": {\"link\": \"ridge://...\"}}.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_will_install_esim",
        verb: "willInstallESim",
        description: "How `ESim.install` turns out from now on (ADR-044).",
        params: &[(
            "outcome",
            Kind::Choice(&[
                "installed",
                "handedOff",
                "cancelled",
                "failed",
                "unsupported",
            ]),
            true,
            "The outcome; unsupported also makes `ESim.available()` false.",
        )],
        read_only: false,
    },
    Drive {
        name: "drive_visit",
        verb: "visit",
        description: "The phone arrives in a city and country: the app's `on visit` runs, once it watches visits and location all the time is allowed (ADR-044).",
        params: &[
            ("city", Kind::Text, true, "The city, as the phone names it."),
            ("country", Kind::Text, true, "The country's name."),
            ("code", Kind::Text, false, "The country's ISO code: PT."),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_stop_here",
        verb: "stopHere",
        description: "The phone has stopped where `setLocation` put it: the app's `on stop` runs, once it watches stops and location all the time is allowed (ADR-059).",
        params: &[(
            "minutes",
            Kind::Number,
            false,
            "How long it has been there: 10 unless you say.",
        )],
        read_only: false,
    },
    Drive {
        name: "drive_leave_here",
        verb: "leaveHere",
        description: "The phone goes from where it stopped: the app's `on stop` runs again, with `left` (ADR-059).",
        params: &[],
        read_only: false,
    },
    Drive {
        name: "drive_will_find",
        verb: "willFind",
        description: "A Bluetooth device nearby: the app's `on found` hears it when it scans (ADR-056).",
        params: &[
            (
                "id",
                Kind::Text,
                true,
                "The device's id, what the app connects with.",
            ),
            ("name", Kind::Text, false, "The name it advertises."),
            (
                "rssi",
                Kind::Number,
                false,
                "Its signal strength in dBm: -60.",
            ),
            (
                "services",
                Kind::Words,
                false,
                "The services it advertises: 180D.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_set_characteristic",
        verb: "setCharacteristic",
        description: "A Bluetooth device's characteristic holds these bytes: `read` gives them, a subscription's `on reading` hears them.",
        params: &[
            ("id", Kind::Text, true, "The device's id."),
            ("service", Kind::Text, true, "The service UUID: 180D."),
            (
                "characteristic",
                Kind::Text,
                true,
                "The characteristic UUID: 2A37.",
            ),
            ("bytes", Kind::Words, false, "The bytes, each 0 to 255."),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_set_bluetooth",
        verb: "setBluetooth",
        description: "Bluetooth turned on or off on the phone: off, Bluetooth calls fail with `.off`.",
        params: &[("on", Kind::OnOff("on", "off"), true, "On or off.")],
        read_only: false,
    },
    Drive {
        name: "drive_lose_device",
        verb: "loseDevice",
        description: "A Bluetooth device goes out of range: it drops and isn't found again.",
        params: &[("id", Kind::Text, true, "The device's id.")],
        read_only: false,
    },
    Drive {
        name: "drive_background_refresh",
        verb: "backgroundRefresh",
        description: "Run the app's `on backgroundRefresh` to the end.",
        params: &[],
        read_only: false,
    },
    Drive {
        name: "drive_biometrics",
        verb: "biometrics",
        description: "On a phone: how Face ID or the fingerprint reader answers from now on.",
        params: &[
            (
                "result",
                Kind::Choice(&["pass", "reject", "unavailable"]),
                true,
                "The answer.",
            ),
            (
                "kind",
                Kind::Choice(&["face", "fingerprint"]),
                false,
                "Which reader the phone has.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_will_sign_in",
        verb: "willSignIn",
        description: "How sign-ins with a provider turn out from now on, without a browser.",
        params: &[
            (
                "provider",
                Kind::Text,
                true,
                "google, apple, or a provider in twila.toml's [auth].",
            ),
            (
                "result",
                Kind::Choice(&["pass", "cancel", "reject", "unavailable"]),
                false,
                "Default pass.",
            ),
            ("email", Kind::Text, false, "The signed-in person's email."),
            ("name", Kind::Text, false, "Their name."),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_will_pay",
        verb: "willPay",
        description: "How Apple Pay and Google Pay sheets (`Pay.request`) turn out from now on, without a wallet.",
        params: &[
            (
                "result",
                Kind::Choice(&["pass", "cancel", "decline", "unavailable"]),
                true,
                "pass gives a payment with the token.",
            ),
            (
                "token",
                Kind::Text,
                false,
                "The token a payment gives. Default tok_test.",
            ),
        ],
        read_only: false,
    },
    Drive {
        name: "drive_will_checkout",
        verb: "willCheckout",
        description: "Where hosted checkout pages (`Browser.checkout`) come back to from now on, without a browser. No address: the person closes them.",
        params: &[(
            "url",
            Kind::Text,
            false,
            "The address in the app's scheme, like shop://payment/success?ref=r-1.",
        )],
        read_only: false,
    },
    Drive {
        name: "drive_logs",
        verb: "logs",
        description: "Requests, crashes, prints and reloads since the last call.",
        params: &[],
        read_only: true,
    },
    Drive {
        name: "drive_stop",
        verb: "stop",
        description: "Stop the running app.",
        params: &[],
        read_only: false,
    },
];

impl Drive {
    fn schema(&self) -> Json {
        let props: Vec<(&str, Json, bool)> = self
            .params
            .iter()
            .map(|(name, kind, required, desc)| {
                let s = match kind {
                    Kind::Text => string(desc),
                    Kind::Number => number(desc),
                    Kind::Flag(_) | Kind::OnOff(..) => boolean(desc),
                    Kind::Words => strings(desc),
                    Kind::Choice(values) => one_of(desc, values),
                };
                (*name, s, *required)
            })
            .collect();
        schema(&props)
    }

    /// The `twila drive` arguments for a call.
    fn args(&self, args: &Json) -> Result<Vec<String>, String> {
        let mut out = vec![self.verb.to_string()];
        let mut skipped = None;
        for (name, kind, required, _) in self.params {
            let Some(v) = args.get(name).filter(|v| **v != Json::Null) else {
                if *required {
                    return Err(format!("`{}` needs `{name}`", self.name));
                }
                skipped = Some(*name);
                continue;
            };
            if let Some(gap) = skipped
                && !matches!(kind, Kind::Flag(_))
            {
                return Err(format!("`{name}` needs `{gap}` too"));
            }
            match kind {
                Kind::Text | Kind::Choice(_) => match v.as_str() {
                    Some(s) => out.push(s.to_string()),
                    None => return Err(format!("`{name}` should be text")),
                },
                Kind::Number => match v.as_f64() {
                    Some(n) => out.push(Json::Num(n).to_string()),
                    None => return Err(format!("`{name}` should be a number")),
                },
                Kind::Flag(word) => {
                    if v.as_bool() == Some(true) {
                        out.push(word.to_string());
                    }
                }
                Kind::OnOff(yes, no) => match v.as_bool() {
                    Some(b) => out.push(if b { yes } else { no }.to_string()),
                    None => return Err(format!("`{name}` should be true or false")),
                },
                Kind::Words => match v.as_array() {
                    Some(items) => {
                        for i in items {
                            match i.as_str() {
                                Some(s) => out.push(s.to_string()),
                                None => return Err(format!("`{name}` should be a list of text")),
                            }
                        }
                    }
                    None => return Err(format!("`{name}` should be a list of text")),
                },
            }
        }
        Ok(out)
    }
}

fn tool(name: &str, title: &str, description: &str, input: Json, read_only: bool) -> Tool {
    Tool {
        name: name.into(),
        title: title.into(),
        description: description.into(),
        input_schema: input,
        read_only,
    }
}

const FILE: &str = "The app's entry .twl file (the one with `app`), relative to the server's folder. Leave it out in a project folder: the app is `app/app.twl`.";

impl Tools for Server {
    fn list(&self) -> Vec<Tool> {
        let mut out = vec![
            tool(
                "check",
                "Check",
                "Check .twl files for errors and warnings: syntax, names and types (`twila check --json`). Gives JSON: `ok`, and `diagnostics`, each with `code`, `severity`, `message`, `file`, `span` (1-based [line, column]), `notes` and `fixes` (edits with a `confidence`). Run it after every edit and fix every error before going on.",
                schema(&[(
                    "paths",
                    strings(
                        "Files or folders to check (default: the server's folder). An app's other files come with it.",
                    ),
                    false,
                )]),
                true,
            ),
            tool(
                "fix",
                "Fix",
                "Apply the fixes `check` suggests and write the files (`twila fix --json`): every `high` confidence fix, and `medium` ones too with `all`. Gives the fixes applied and a new `check`.",
                schema(&[
                    (
                        "paths",
                        strings("Files or folders (default: the server's folder)."),
                        false,
                    ),
                    (
                        "all",
                        boolean("Also apply `medium` confidence fixes: read each one afterwards."),
                        false,
                    ),
                ]),
                false,
            ),
            tool(
                "build",
                "Build",
                "A release build for a phone (`twila build android|ios`): an APK or AAB, or an .ipa or simulator app, with a size report. Takes minutes; `check` first.",
                schema(&[
                    ("file", string(FILE), false),
                    (
                        "platform",
                        one_of("Which phone.", &["android", "ios"]),
                        true,
                    ),
                    (
                        "aab",
                        boolean("Android: an App Bundle for Google Play instead of APKs."),
                        false,
                    ),
                    (
                        "simulator",
                        boolean("iOS: build for the simulator (no signing)."),
                        false,
                    ),
                    (
                        "env",
                        string("The twila.toml environment to build for (default production)."),
                        false,
                    ),
                ]),
                false,
            ),
            tool(
                "run",
                "Run the app",
                "Start the app and give its first screen as a view tree. `headless` (the default) runs it without a screen, here, in place of any app running; the drive_ tools then use it. With `headless: false` it starts `twila dev` for a `platform`: the app on an Android phone or emulator, an iPhone or the iOS simulator, or the browser preview, reloading on save. A build error comes back as the error.",
                schema(&[
                    ("file", string(FILE), false),
                    (
                        "headless",
                        boolean("Run without a screen (default true)."),
                        false,
                    ),
                    (
                        "platform",
                        one_of(
                            "With headless false: where it runs.",
                            &["android", "ios", "web"],
                        ),
                        false,
                    ),
                    (
                        "simulator",
                        boolean("With platform ios: the simulator, not a connected iPhone."),
                        false,
                    ),
                    (
                        "mocks",
                        string(
                            "A mocks JSON file the app's requests are answered from (default: <app>.mocks.json beside it).",
                        ),
                        false,
                    ),
                ]),
                false,
            ),
            tool(
                "docs_search",
                "Search the docs",
                "Search the Twila docs (the language reference and the website's guides) and give the best matching sections with their headings. Use it before guessing syntax or a view's arguments.",
                schema(&[
                    (
                        "query",
                        string(
                            "Words to look for: a view (`List swipe`), a keyword (`stored state`), a topic (`navigation sheet`).",
                        ),
                        true,
                    ),
                    (
                        "limit",
                        number("How many sections (default 4, at most 10)."),
                        false,
                    ),
                ]),
                true,
            ),
            tool(
                "explain",
                "Explain an error code",
                "The long explanation of an error or warning code, with examples of the fix (`twila explain`).",
                schema(&[("code", string("The code, like E0204 or W0701."), true)]),
                true,
            ),
            tool(
                "screenshot",
                "Screenshot",
                "A PNG of the app's screen on the Android phone or emulator, or the iOS simulator, that `run` (headless: false) or `twila dev` started. Headless and browser sessions have no pixels here: use `drive_tree`.",
                schema(&[]),
                true,
            ),
            tool(
                "bench",
                "Benchmark",
                "Time what can be timed on this computer for an app: `check`, the build, and the headless app's first screen, against Twila's budgets. Device benchmarks (`twila bench`) aren't available yet.",
                schema(&[("file", string(FILE), false)]),
                true,
            ),
        ];
        out.extend(DRIVES.iter().map(|d| Tool {
            name: d.name.into(),
            title: format!("Drive: {}", d.verb),
            description: d.description.into(),
            input_schema: d.schema(),
            read_only: d.read_only,
        }));
        out.push(tool(
            "drive_sees",
            "Drive: sees",
            "Whether the screen shows this text now, without waiting (a test's `sees`).",
            schema(&[("text", string("The text to look for."), true)]),
            true,
        ));
        out
    }

    fn call(&mut self, name: &str, args: &Json) -> Option<Reply> {
        let text = |k: &str| args.get(k).and_then(Json::as_str).map(str::to_string);
        let flag = |k: &str| args.get(k).and_then(Json::as_bool).unwrap_or(false);
        let paths = || -> Vec<String> {
            args.get("paths")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        Some(match name {
            "check" => {
                let p = paths();
                let roots: Vec<&str> = p.iter().map(String::as_str).collect();
                cli_reply(crate::check::report(&roots, true, false))
            }
            "fix" => {
                let p = paths();
                let roots: Vec<&str> = p.iter().map(String::as_str).collect();
                cli_reply(crate::fix::report(&roots, flag("all"), true, false))
            }
            "build" => {
                let Some(platform) = text("platform") else {
                    return Some(Reply::error("`build` needs a `platform`: android or ios"));
                };
                let file = match app_file(text("file"), "build") {
                    Ok(f) => f,
                    Err(e) => return Some(Reply::error(&e)),
                };
                let mut a = vec!["build".to_string(), platform.clone(), file];
                if flag("aab") {
                    a.push("--aab".into());
                }
                if flag("simulator") {
                    a.push("--simulator".into());
                }
                if let Some(env) = text("env") {
                    a.push("--env".into());
                    a.push(env);
                }
                subcommand(&a)
            }
            "run" => self.run_app(args),
            "docs_search" => {
                let Some(q) = text("query") else {
                    return Some(Reply::error("`docs_search` needs a `query`"));
                };
                let limit = args
                    .get("limit")
                    .and_then(Json::as_f64)
                    .map_or(4, |n| n.clamp(1.0, 10.0) as usize);
                let all = self.sections.get_or_insert_with(twila_mcp::docs::sections);
                let found = twila_mcp::docs::search(all, &q, limit);
                Reply::text(twila_mcp::docs::render(&found, &q))
            }
            "explain" => {
                let code = text("code").unwrap_or_default().trim().to_uppercase();
                match explain::lookup(&code) {
                    Some(e) => Reply::text(explain::render(e)),
                    None => Reply::error(explain::missing(&code)),
                }
            }
            "screenshot" => screenshot(),
            "bench" => match app_file(text("file"), "bench") {
                Ok(f) => bench(Path::new(&f)),
                Err(e) => Reply::error(&e),
            },
            "drive_sees" => {
                let Some(t) = text("text") else {
                    return Some(Reply::error("`drive_sees` needs `text`"));
                };
                match crate::run::drive_once(&["wait", &t, "0"]) {
                    Ok(_) => Reply::text(format!("yes: \"{t}\" is showing\n")),
                    Err(e) if e.contains("didn't show") => Reply::text(format!(
                        "no: \"{t}\" isn't showing.{}",
                        e.split_once('.').map_or("", |(_, rest)| rest)
                    )),
                    Err(e) => Reply::error(e),
                }
            }
            other => {
                let d = DRIVES.iter().find(|d| d.name == other)?;
                match d.args(args) {
                    Ok(a) => {
                        let a: Vec<&str> = a.iter().map(String::as_str).collect();
                        let r = crate::run::drive_once(&a);
                        if d.verb == "stop" {
                            self.stop_ours();
                        }
                        match r {
                            Ok(t) if t.is_empty() => Reply::text("(nothing)\n"),
                            Ok(t) => Reply::text(t),
                            Err(e) => Reply::error(e),
                        }
                    }
                    Err(e) => Reply::error(e),
                }
            }
        })
    }
}

/// A CLI report as a reply: the text it prints, or the error it prints.
fn cli_reply(r: Result<(String, bool), String>) -> Reply {
    match r {
        Ok((text, _)) => Reply::text(text),
        Err(e) => Reply::error(e),
    }
}

/// Run `twila <args>` (this program) and give what it printed.
fn subcommand(args: &[String]) -> Reply {
    let Ok(exe) = std::env::current_exe() else {
        return Reply::error("can't find the `twila` program");
    };
    match Command::new(exe)
        .args(args)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if out.status.success() {
                Reply::text(text)
            } else {
                Reply::error(text)
            }
        }
        Err(e) => Reply::error(format!("can't run `twila {}`: {e}", args.join(" "))),
    }
}

/// The app a tool works on: the `file` given, or the app in the server's
/// folder (`app/app.twl`).
fn app_file(given: Option<String>, tool: &str) -> Result<String, String> {
    crate::project::entry(given.as_deref().map(Path::new), tool)
        .map(|p| p.to_string_lossy().into_owned())
}

impl Server {
    fn run_app(&mut self, args: &Json) -> Reply {
        let given = args.get("file").and_then(Json::as_str).map(str::to_string);
        let file = match app_file(given, "run") {
            Ok(f) => f,
            Err(e) => return Reply::error(&e),
        };
        let file = file.as_str();
        let headless = args.get("headless").and_then(Json::as_bool).unwrap_or(true);
        let mut a = vec![file.to_string()];
        if let Some(m) = args.get("mocks").and_then(Json::as_str) {
            a.push("--mocks".into());
            a.push(m.into());
        }
        self.stop_ours();
        if headless {
            let a: Vec<&str> = a.iter().map(String::as_str).collect();
            return match crate::run::launch(&a, false) {
                Ok(tree) => {
                    self.headless = crate::run::session_port();
                    Reply::text(tree)
                }
                Err(e) => Reply::error(e),
            };
        }
        let platform = args.get("platform").and_then(Json::as_str).unwrap_or("web");
        if !matches!(platform, "android" | "ios" | "web") {
            return Reply::error("`platform` is android, ios or web");
        }
        let mut cmd = vec!["dev".to_string(), format!("--{platform}")];
        cmd.extend(a);
        if args.get("simulator").and_then(Json::as_bool) == Some(true) {
            cmd.push("--simulator".into());
        }
        self.start_dev(&cmd)
    }

    /// Start `twila dev` in the background and wait for its session.
    fn start_dev(&mut self, cmd: &[String]) -> Reply {
        let Ok(exe) = std::env::current_exe() else {
            return Reply::error("can't find the `twila` program");
        };
        // Whatever runs here gives way, as with `twila drive launch`.
        if crate::run::session_port().is_some() {
            let _ = crate::run::drive_once(&["stop"]);
        }
        let _ = std::fs::create_dir_all(".twila");
        let _ = std::fs::remove_file(Path::new(".twila").join("drive-port"));
        let log: PathBuf = Path::new(".twila").join("mcp-dev.log");
        let Some((out, err)) = std::fs::File::create(&log)
            .ok()
            .and_then(|f| f.try_clone().ok().map(|g| (f, g)))
        else {
            return Reply::error("can't write .twila/mcp-dev.log");
        };
        let child = Command::new(exe)
            .args(cmd)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return Reply::error(format!("can't start `twila {}`: {e}", cmd.join(" "))),
        };
        let start = Instant::now();
        let log_text = || std::fs::read_to_string(&log).unwrap_or_default();
        loop {
            if let Ok(Some(_)) = child.try_wait() {
                return Reply::error(format!(
                    "`twila {}` stopped:\n{}",
                    cmd.join(" "),
                    log_text()
                ));
            }
            if crate::run::session_port().is_some() {
                break;
            }
            if start.elapsed() > Duration::from_secs(90) {
                let _ = child.kill();
                return Reply::error(format!(
                    "`twila {}` didn't start within 90 s:\n{}",
                    cmd.join(" "),
                    log_text()
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.dev = Some(child);
        // The phone takes a moment to fetch the app and draw it.
        let mut tree = Err(String::new());
        for _ in 0..30 {
            tree = crate::run::drive_once(&["tree"]);
            if tree.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let said = log_text();
        match tree {
            Ok(t) => Reply::text(format!("{said}\n{t}")),
            Err(e) => Reply::text(format!(
                "{said}\nThe session is up, but the app didn't answer yet ({e}); call `drive_tree` in a moment."
            )),
        }
    }
}

/// A screenshot of the phone or simulator the running session drives.
fn screenshot() -> Reply {
    const START: &str = "Start one with `run` {\"headless\": false, \"platform\": \"ios\", \"simulator\": true} (or platform \"android\" with an emulator or phone connected), or `twila dev --ios --simulator` in a terminal, in the project folder.";
    let Some(port) = crate::run::session_port() else {
        return Reply::error(format!("no app is running here. {START}"));
    };
    let kind = match crate::session::get(port, "/kind") {
        Ok(k) => k,
        Err(e) => return Reply::error(format!("{e}. {START}")),
    };
    let file = std::env::temp_dir().join(format!("twila-shot-{}.png", std::process::id()));
    let taken: Result<(), String> = match kind.trim() {
        "android" => Command::new("adb")
            .args(["exec-out", "screencap", "-p"])
            .output()
            .map_err(|_| "`adb` isn't installed or on PATH (`twila doctor` checks)".to_string())
            .and_then(|o| {
                if o.status.success() && o.stdout.starts_with(b"\x89PNG") {
                    std::fs::write(&file, &o.stdout).map_err(|e| e.to_string())
                } else {
                    Err(format!(
                        "adb didn't give a picture: {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    ))
                }
            }),
        "ios" => Command::new("xcrun")
            .args(["simctl", "io", "booted", "screenshot", "--type=png"])
            .arg(&file)
            .output()
            .map_err(|_| "`xcrun` isn't there: install Xcode (`twila doctor` checks)".to_string())
            .and_then(|o| {
                if o.status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "the simulator didn't give a picture: {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    ))
                }
            }),
        "iphone" => Err(format!(
            "screenshots of a connected iPhone aren't supported yet; the simulator's are. {START}"
        )),
        "web" => Err(format!(
            "the browser preview draws in the browser, which this server can't see: take the screenshot with the browser (http://localhost:{port}), or use `drive_tree`."
        )),
        _ => Err(format!(
            "the app runs headless, which draws nothing: `drive_tree` shows the screen as views. For pixels, run it on a phone or simulator. {START}"
        )),
    };
    if let Err(e) = taken {
        return Reply::error(e);
    }
    // Phone screens are large: shrink to 1280 px tall, where macOS can.
    let _ = Command::new("sips")
        .args(["-Z", "1280"])
        .arg(&file)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let png = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    match png {
        Ok(bytes) => Reply::image(bytes, format!("The screen of the {} app.", kind.trim())),
        Err(e) => Reply::error(format!("can't read the screenshot: {e}")),
    }
}

/// Time `check`, the build and the headless first screen.
fn bench(file: &Path) -> Reply {
    if !file.exists() {
        return Reply::error(format!("`{}` doesn't exist", file.display()));
    }
    let shown = file.to_string_lossy().to_string();
    let t = Instant::now();
    let checked = crate::check::report(&[&shown], true, false);
    let check_ms = t.elapsed().as_secs_f64() * 1000.0;
    match checked {
        Ok((_, true)) => {}
        Ok((text, false)) => {
            return Reply::error(format!("the app has errors; fix them first:\n{text}"));
        }
        Err(e) => return Reply::error(e),
    }
    let lines: usize = crate::check::gather(&[&shown])
        .map(|g| g.all)
        .unwrap_or_default()
        .iter()
        .map(|f| std::fs::read_to_string(f).map_or(0, |t| t.lines().count()))
        .sum();
    let t = Instant::now();
    let built = match crate::build::build(file, false) {
        Ok(b) => b,
        Err(e) => return Reply::error(e),
    };
    let build_ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let mut h = twila_runtime::headless::Headless::new(
        built.module,
        Box::new(twila_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.launch();
    let views = h.dump().lines().count();
    let launch_ms = t.elapsed().as_secs_f64() * 1000.0;
    Reply::text(format!(
        "{{\"file\":{},\"lines\":{lines},\"check_ms\":{check_ms:.1},\"check_budget_ms\":300,\"build_ms\":{build_ms:.1},\"headless_first_screen_ms\":{launch_ms:.1},\"views\":{views},\"device_benchmarks\":\"on a phone: `twila bench <file>` (launch, size, memory, frames). Recorded runs and the scorecard are in bench/results/.\"}}\n",
        twila_mcp::json::quote(&shown)
    ))
}
