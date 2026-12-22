//! `twila dap` as an editor uses it: a child process, the Debug Adapter
//! Protocol on its stdin and stdout.

use std::collections::VecDeque;
use std::io::BufReader;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use twila_lsp::json::{Json, NULL, obj, parse};
use twila_lsp::{read_message, write_message};

struct Editor {
    adapter: Child,
    to: ChildStdin,
    from: mpsc::Receiver<Json>,
    events: VecDeque<Json>,
    seq: u32,
}

const SHOP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/dap/shop.twl");

/// The line of shop.twl with `text` on it.
fn line(text: &str) -> u32 {
    let src = std::fs::read_to_string(SHOP).unwrap();
    src.lines().position(|l| l.contains(text)).unwrap() as u32 + 1
}

impl Editor {
    fn new() -> Editor {
        let mut adapter = Command::new(env!("CARGO_BIN_EXE_twila"))
            .arg("dap")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(adapter.stdout.take().unwrap());
        let (tx, from) = mpsc::channel();
        std::thread::spawn(move || {
            while let Some(m) = read_message(&mut out) {
                if tx.send(parse(&m).unwrap()).is_err() {
                    break;
                }
            }
        });
        let to = adapter.stdin.take().unwrap();
        let mut e = Editor {
            adapter,
            to,
            from,
            events: VecDeque::new(),
            seq: 0,
        };
        e.ask("initialize", obj([])).unwrap();
        e
    }

    /// The tests named `filter`, paused at `breaks`.
    fn debug(filter: &str, breaks: Vec<Json>) -> Editor {
        let mut e = Editor::new();
        let launch = obj([
            ("program", SHOP.into()),
            ("mode", "test".into()),
            ("filter", filter.into()),
        ]);
        e.ask("launch", launch).unwrap();
        assert_eq!(e.event(&["initialized"]).0, "initialized");
        let n = breaks.len();
        let at = obj([
            ("source", obj([("path", SHOP.into())])),
            ("breakpoints", breaks.into()),
        ]);
        let set = e.ask("setBreakpoints", at).unwrap();
        let ok = set.get("breakpoints").arr().iter();
        assert_eq!(
            ok.filter(|b| b.get("verified").bool() == Some(true))
                .count(),
            n
        );
        let crash = obj([("filters", vec!["crash".into()].into())]);
        e.ask("setExceptionBreakpoints", crash).unwrap();
        e.ask("configurationDone", obj([])).unwrap();
        e
    }

    fn next(&self) -> Json {
        self.from
            .recv_timeout(Duration::from_secs(30))
            .expect("the adapter went quiet")
    }

    fn ask(&mut self, command: &str, arguments: Json) -> Result<Json, String> {
        self.seq += 1;
        let m = obj([
            ("seq", self.seq.into()),
            ("type", "request".into()),
            ("command", command.into()),
            ("arguments", arguments),
        ]);
        write_message(&mut self.to, &m.to_string()).unwrap();
        loop {
            let m = self.next();
            if m.get("type").str() != Some("response") {
                self.events.push_back(m);
                continue;
            }
            assert_eq!(m.get("request_seq").u32(), Some(self.seq));
            return if m.get("success").bool() == Some(true) {
                Ok(m.get("body").clone())
            } else {
                Err(m.get("message").str().unwrap_or_default().to_string())
            };
        }
    }

    /// The next event called one of `names`; others are passed over.
    fn event(&mut self, names: &[&str]) -> (String, Json) {
        loop {
            let m = match self.events.pop_front() {
                Some(m) => m,
                None => self.next(),
            };
            let name = m.get("event").str().unwrap_or_default().to_string();
            if names.contains(&name.as_str()) {
                return (name, m.get("body").clone());
            }
        }
    }

    /// Where it pauses next, `function:line`, or `ended`.
    fn pause(&mut self) -> String {
        if self.event(&["stopped", "terminated"]).0 == "terminated" {
            return "ended".into();
        }
        let s = self.ask("stackTrace", obj([])).unwrap();
        let top = &s.get("stackFrames").arr()[0];
        let name = top.get("name").str().unwrap();
        format!("{name}:{}", top.get("line").u32().unwrap())
    }

    fn go(&mut self, how: &str) -> String {
        self.ask(how, obj([("threadId", 1u32.into())])).unwrap();
        self.pause()
    }

    fn eval(&mut self, path: &str) -> Result<String, String> {
        let r = self.ask("evaluate", obj([("expression", path.into())]))?;
        Ok(r.get("result").str().unwrap().to_string())
    }

    /// What the console said until the program ended.
    fn console(&mut self) -> String {
        let mut all = String::new();
        loop {
            let (name, body) = self.event(&["output", "terminated"]);
            if name == "terminated" {
                return all;
            }
            all += body.get("output").str().unwrap();
        }
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.adapter.kill();
        let _ = self.adapter.wait();
    }
}

fn at(text: &str) -> Json {
    obj([("line", line(text).into())])
}

#[test]
fn steps_through_a_loop_and_a_filter() {
    let mut e = Editor::debug("adds up", vec![at("var sum"), at("it.price > 5")]);
    assert_eq!(e.pause(), format!("total:{}", line("var sum")));
    let add = format!("total:{}", line("sum += "));
    assert_eq!(e.go("next"), format!("total:{}", line("for i in")));
    // One item, then the next: the same line again is a step.
    assert_eq!(e.go("next"), add);
    assert_eq!(e.go("next"), add);
    assert_eq!(e.eval("i.name"), Ok("\"b\"".into()));
    assert_eq!(e.eval("items[0].price"), Ok("6".into()));
    assert_eq!(e.eval("sum"), Ok("6".into()));
    assert!(
        e.eval("sum + 1")
            .unwrap_err()
            .contains("only names and paths")
    );
    let filter = line("it.price > 5");
    assert_eq!(e.go("continue"), format!("total:{filter}"));
    // The breakpoint doesn't pause again for each item; stepping in does.
    assert_eq!(e.go("stepIn"), format!("closure:{filter}"));
    assert_eq!(e.eval("it.name"), Ok("\"a\"".into()));
    assert_eq!(e.go("stepOut"), format!("total:{}", line("return sum")));
    assert_eq!(e.go("continue"), "ended");
}

#[test]
fn a_step_waits_for_an_await() {
    let mut e = Editor::debug("waits", vec![at("let got")]);
    // The breakpoint is on the line in the button, run when it's tapped.
    assert_eq!(e.pause(), format!("closure:{}", line("let got")));
    assert_eq!(e.eval("count"), Ok("1".into()));
    assert_eq!(e.eval("app.items[1].name"), Ok("\"Rice\"".into()));
    assert_eq!(e.go("stepIn"), format!("slow:{}", line("let before")));
    assert_eq!(e.go("next"), format!("slow:{}", line("await time")));
    // The test's own lines run meanwhile, and aren't where the step ends.
    assert_eq!(e.go("next"), format!("slow:{}", line("let after")));
    assert_eq!(e.eval("before"), Ok("2".into()));
    assert_eq!(
        e.go("stepOut"),
        format!("closure:{}", line("app.answer = got"))
    );
    assert_eq!(e.go("continue"), "ended");
}

#[test]
fn a_crash_pauses_once_where_it_is() {
    let mut e = Editor::debug("breaks", vec![]);
    let (_, why) = e.event(&["stopped"]);
    assert_eq!(why.get("reason").str(), Some("exception"));
    assert!(why.get("text").str().unwrap().contains("outside the list"));
    assert_eq!(e.eval("n"), Ok("7".into()));
    e.ask("continue", obj([])).unwrap();
    assert!(e.console().contains("1 failed"));
}

#[test]
fn a_log_line_logs_and_carries_on() {
    let log = obj([
        ("line", line("sum += ").into()),
        ("logMessage", "{i.name} costs {i.price}, {nope}".into()),
    ]);
    let mut e = Editor::debug("adds up", vec![log]);
    let said = e.console();
    assert!(
        said.contains("a costs 6, {nope: there's no `nope` here}\n"),
        "{said}"
    );
    assert!(said.contains("b costs 1"), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

#[test]
fn launching_says_what_is_wrong() {
    let mut e = Editor::new();
    let bad = e.ask(
        "launch",
        obj([("program", SHOP.into()), ("mode", "ios".into())]),
    );
    assert!(bad.unwrap_err().contains("can't be paused yet"));
    assert_eq!(
        e.ask("threads", obj([])).unwrap_err(),
        "the app isn't running"
    );
    e.ask("launch", obj([("program", "no-such.twl".into())]))
        .unwrap();
    assert!(e.console().contains("no-such.twl"));
    assert_eq!(e.ask("disconnect", obj([])), Ok(NULL));
    assert!(e.adapter.wait().unwrap().success());
}
