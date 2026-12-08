//! `twila mcp`: JSON-RPC lines into the real binary, answers out.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use twila_mcp::Json;

struct Client {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next: i64,
}

impl Client {
    fn start(dir: &Path) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_twila"))
            .arg("mcp")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            stdin,
            stdout,
            next: 1,
        }
    }

    fn send(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{line}").unwrap();
        stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: &str) -> Json {
        let id = self.next;
        self.next += 1;
        self.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{method}\",\"params\":{params}}}"
        ));
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let answer = Json::parse(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(answer.get("id"), Some(&Json::Num(id as f64)), "{line}");
        answer
    }

    /// A tool's text, and whether it says it failed.
    fn call(&mut self, tool: &str, args: &str) -> (String, bool) {
        let answer = self.request(
            "tools/call",
            &format!("{{\"name\":\"{tool}\",\"arguments\":{args}}}"),
        );
        let result = answer.get("result").unwrap_or_else(|| panic!("{answer}"));
        let text: String = result
            .get("content")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .filter_map(|c| c.get("text").and_then(Json::as_str))
            .collect();
        let failed = result.get("isError") == Some(&Json::Bool(true));
        (text, failed)
    }

    fn close(mut self) {
        drop(self.stdin.take());
        self.child.wait().unwrap();
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("twila-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const COUNTER: &str = "app Counter {\n  state count = 0\n\n  view {\n    Column(gap: 16) {\n      Text(\"Tapped {count} times\")\n      Button(\"Tap me\") { count += 1 }\n    }\n  }\n}\n";

#[test]
fn an_agent_checks_fixes_runs_and_drives() {
    let dir = scratch("loop");
    std::fs::write(
        dir.join("broken.twl"),
        COUNTER.replace("count = 0", "count = .5"),
    )
    .unwrap();
    std::fs::write(dir.join("counter.twl"), COUNTER).unwrap();
    let mut c = Client::start(&dir);

    let init = c.request(
        "initialize",
        r#"{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}"#,
    );
    let result = init.get("result").unwrap();
    assert_eq!(
        result.get("protocolVersion").and_then(Json::as_str),
        Some("2025-06-18")
    );
    assert!(result.get("instructions").is_some());
    c.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);

    let list = c.request("tools/list", "{}");
    let tools = list.get("result").unwrap().get("tools").unwrap();
    let names: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.get("name").and_then(Json::as_str).unwrap())
        .collect();
    for want in [
        "check",
        "fix",
        "build",
        "run",
        "docs_search",
        "explain",
        "screenshot",
        "bench",
        "drive_tree",
        "drive_tap",
        "drive_type",
        "drive_wait",
        "drive_sees",
        "drive_back",
        "drive_swipe",
        "drive_state",
        "drive_logs",
    ] {
        assert!(names.contains(&want), "{want} missing from {names:?}");
    }
    // Names every client takes (no dots), each with an object schema.
    for t in tools.as_array().unwrap() {
        let name = t.get("name").and_then(Json::as_str).unwrap();
        assert!(
            name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "{name}"
        );
        let schema = t.get("inputSchema").unwrap();
        assert_eq!(schema.get("type").and_then(Json::as_str), Some("object"));
        assert!(
            !t.get("description")
                .and_then(Json::as_str)
                .unwrap()
                .is_empty()
        );
    }

    // `check` on a broken file: the error code and its fix.
    let (out, failed) = c.call("check", r#"{"paths":["broken.twl"]}"#);
    assert!(!failed, "{out}");
    let report = Json::parse(&out).unwrap();
    assert_eq!(report.get("ok"), Some(&Json::Bool(false)));
    let d = &report.get("diagnostics").unwrap().as_array().unwrap()[0];
    assert_eq!(d.get("code").and_then(Json::as_str), Some("E0129"));
    let fix = &d.get("fixes").unwrap().as_array().unwrap()[0];
    assert_eq!(
        fix.get("title").and_then(Json::as_str),
        Some("add the leading zero")
    );

    // `fix` applies it, and the file checks.
    let (out, failed) = c.call("fix", r#"{"paths":["broken.twl"]}"#);
    assert!(!failed, "{out}");
    assert!(out.contains("\"code\":\"E0129\""), "{out}");
    assert!(
        out.contains("\"check\":{\"command\":\"check\",\"files\":1,\"ok\":true"),
        "{out}"
    );
    assert!(
        std::fs::read_to_string(dir.join("broken.twl"))
            .unwrap()
            .contains("count = 0.5")
    );

    // `run` headless gives the first screen; drive_ tools use it.
    let (out, failed) = c.call("run", r#"{"file":"counter.twl","headless":true}"#);
    assert!(!failed, "{out}");
    assert!(out.contains("Tapped 0 times"), "{out}");
    assert!(dir.join(".twila/drive-port").exists());
    let (out, failed) = c.call("drive_tap", r#"{"target":"Tap me"}"#);
    assert!(!failed, "{out}");
    assert!(out.starts_with("tapped Button"), "{out}");
    let (out, _) = c.call("drive_tree", "{}");
    assert!(out.contains("value=\"Tapped 1 times\""), "{out}");
    let (out, _) = c.call("drive_sees", r#"{"text":"Tapped 1 times"}"#);
    assert!(out.starts_with("yes"), "{out}");
    let (out, failed) = c.call("drive_tap", r#"{"target":"Nothing like this"}"#);
    assert!(failed, "{out}");
    let (out, failed) = c.call("drive_tap", "{}");
    assert!(failed && out.contains("needs `target`"), "{out}");

    // Headless has no pixels: the error says how to get some.
    let (out, failed) = c.call("screenshot", "{}");
    assert!(failed && out.contains("headless"), "{out}");

    let (out, failed) = c.call("explain", r#"{"code":"e0129"}"#);
    assert!(!failed, "{out}");
    assert!(out.contains("E0129"), "{out}");

    let (out, failed) = c.call("docs_search", r#"{"query":"TextField keyboard","limit":2}"#);
    assert!(!failed, "{out}");
    assert!(out.starts_with("## "), "{out}");
    assert!(out.contains("TextField"), "{out}");
    assert!(out.len() < 4000, "{}", out.len());

    // An unknown tool is a protocol error.
    let bad = c.request("tools/call", r#"{"name":"drive.tap","arguments":{}}"#);
    assert!(bad.get("error").is_some(), "{bad}");

    // Closing the server stops the app it started.
    c.close();
    assert!(!dir.join(".twila/drive-port").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn run_reports_build_errors() {
    let dir = scratch("build-error");
    std::fs::write(
        dir.join("bad.twl"),
        "app A {\n  view {\n    Txt(\"hi\")\n  }\n}\n",
    )
    .unwrap();
    let mut c = Client::start(&dir);
    let (out, failed) = c.call("run", r#"{"file":"bad.twl"}"#);
    assert!(failed, "{out}");
    assert!(out.contains("E0101"), "{out}");
    let (out, failed) = c.call("drive_tree", "{}");
    assert!(failed && out.contains("no app is running"), "{out}");
    c.close();
    std::fs::remove_dir_all(&dir).unwrap();
}
