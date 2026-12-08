use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::*;

/// A real server on a free port: `/ok`, `/fail` (500), `/flaky` (503 on
/// the first try), `/slow` (answers after 2 s), `/pay` (echoes the body's
/// length as a receipt), `/notes` (takes a note). Gives the base URL.
fn server() -> String {
    static FLAKY: AtomicUsize = AtomicUsize::new(0);
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let mut length = 0;
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                r.read_exact(&mut body).unwrap();
                let (status, out) = match path.as_str() {
                    "/ok" | "/notes" => (200, "{\"ok\":true}".to_string()),
                    "/fail" => (500, "".to_string()),
                    "/flaky" if FLAKY.fetch_add(1, Ordering::SeqCst) == 0 => (503, "".into()),
                    "/flaky" => (200, "second time".into()),
                    "/slow" => {
                        std::thread::sleep(Duration::from_secs(2));
                        (200, "late".into())
                    }
                    "/pay" => (
                        200,
                        format!(
                            "{{\"id\":\"r-{}\",\"total\":{{\"amount\":295,\"currency\":\"GHS\"}}}}",
                            body.len()
                        ),
                    ),
                    _ => (404, "".into()),
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n{out}",
                    out.len()
                );
            });
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn get(url: String) -> HttpRequest {
    HttpRequest {
        method: "GET".into(),
        url,
        headers: vec![("Accept".into(), "application/json".into())],
        body: None,
        timeout: Duration::from_millis(500),
        to: None,
    }
}

#[test]
fn statuses_bodies_and_failures() {
    let base = server();
    let r = plain(0, &get(format!("{base}/ok")));
    assert_eq!((r.status, r.body.as_str()), (200, "{\"ok\":true}"));
    assert_eq!(r.header("content-length"), Some("11"));
    assert_eq!(plain(0, &get(format!("{base}/fail"))).status, 500);
    // Too slow: no response.
    let start = Instant::now();
    let r = plain(0, &get(format!("{base}/slow")));
    assert_eq!(r.status, 0, "{r:?}");
    assert!(start.elapsed() < Duration::from_millis(1500));
}

#[test]
fn localhost_reaches_a_server_on_ipv4_only() {
    // `localhost` names `::1` before `127.0.0.1` on most machines; a
    // server listening on IPv4 only still answers.
    let base = server().replace("127.0.0.1", "localhost");
    let r = plain(0, &get(format!("{base}/ok")));
    assert_eq!(r.status, 200, "{r:?}");
}

#[test]
fn nothing_listening_is_offline() {
    // Port 1: only root may listen there, so no other test takes it the
    // way a freed random port can be taken before the request goes out.
    let r = plain(0, &get("http://127.0.0.1:1/x".to_string()));
    assert_eq!(r.status, 0);
    assert!(r.body.contains("offline"), "{r:?}");
}

#[test]
fn a_cancelled_request_says_nothing() {
    let base = server();
    let mut w = Worker::new(Arc::new(plain));
    w.send(7, get(format!("{base}/slow")));
    w.cancel(7);
    std::thread::sleep(Duration::from_millis(800));
    assert!(w.poll().is_empty());
}

/// Runs `h` on the real clock until `done` or 5 s pass.
fn run_until(
    h: &mut twila_runtime::headless::Headless,
    done: impl Fn(&twila_runtime::headless::Headless) -> bool,
) {
    let start = Instant::now();
    let mut last = Instant::now();
    while !done(h) && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
        h.rt.advance(last.elapsed().as_secs_f64());
        last = Instant::now();
        h.sync();
    }
}

fn headless(src: &str) -> twila_runtime::headless::Headless {
    let m = twila_vm::bytecode::compile(twila_mir::lower(&twila_types::check_single(src)));
    let mut h = twila_runtime::headless::Headless::new(
        m,
        Box::new(twila_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.set_net(Box::new(Worker::new(Arc::new(plain))));
    h
}

#[test]
fn a_busy_server_is_tried_again_and_downloads_save() {
    let base = server();
    let dir = std::env::temp_dir().join(format!("twila-http-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let src = format!(
        r#"use http
app A {{
  state shown = "waiting"
  state heard = 0.0
  view {{
    Column {{
      Text(shown)
      Text("heard {{heard}}")
    }}
  }}
  on appear {{
    let res = await http.get("{base}/flaky", headers: ["X-Try": "1"]) catch e {{
      shown = e.message
      return
    }}
    let saved = await http.download("{base}/ok", to: "out/ok.json", progress: {{ p in heard = p }}) catch e {{
      shown = e.message
      return
    }}
    shown = "{{res.text()}} then {{saved.status}}"
  }}
}}"#
    );
    let mut h = headless(&src);
    h.rt.files_dir = Some(dir.clone());
    h.launch();
    run_until(&mut h, |h| h.sees("then"));
    assert!(h.sees("second time then 200"), "{}", h.dump());
    assert!(h.sees("heard 1"), "{}", h.dump());
    assert_eq!(
        std::fs::read_to_string(dir.join("out/ok.json")).unwrap(),
        "{\"ok\":true}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn checkout_pays_against_a_real_server() {
    use twila_runtime::headless::Headless;
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/checkout.twl"
    ))
    .unwrap();
    let m = twila_vm::bytecode::compile(twila_mir::lower(&twila_types::check_single(&src)));
    let base = server();
    let mut h = Headless::new(
        m,
        Box::new(twila_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.set_net(Box::new(Worker::new(Arc::new(plain))));
    h.rt.rewrites.push(("https://api.example.com".into(), base));
    h.launch();
    h.tap("Pay").unwrap();
    assert!(h.sees("Approve the payment"));
    run_until(&mut h, |h| h.sees("Receipt"));
    assert!(h.sees("Receipt r-"), "{}", h.dump());
}

#[test]
fn checkout_shows_the_failure_when_offline() {
    use twila_runtime::headless::Headless;
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/checkout.twl"
    ))
    .unwrap();
    let m = twila_vm::bytecode::compile(twila_mir::lower(&twila_types::check_single(&src)));
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut h = Headless::new(
        m,
        Box::new(twila_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.set_net(Box::new(Worker::new(Arc::new(plain))));
    h.rt.rewrites.push((
        "https://api.example.com".into(),
        format!("http://127.0.0.1:{port}"),
    ));
    h.launch();
    h.tap("Pay").unwrap();
    run_until(&mut h, |h| h.sees("Try again"));
    assert!(h.sees("offline"), "{}", h.dump());
}

#[test]
fn notes_sync_to_a_local_server_while_the_driver_waits() {
    // `twila dev --web notes.twl --api https://api.example.com=http://localhost:N`
    // and `twila drive wait`: the answer comes in real time, and
    // `localhost` reaches a server on IPv4 only.
    use twila_runtime::headless::Headless;
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/notes.twl"
    ))
    .unwrap();
    let m = twila_vm::bytecode::compile(twila_mir::lower(&twila_types::check_single(&src)));
    let base = server().replace("127.0.0.1", "localhost");
    let mut h = Headless::new(
        m,
        Box::new(twila_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.set_net(Box::new(Worker::new(Arc::new(plain))));
    h.rt.rewrites.push(("https://api.example.com".into(), base));
    h.launch();
    h.set(
        "Write a note",
        twila_ui_proto::Prop::Str("Buy kenkey".into()),
    )
    .unwrap();
    h.tap("Save").unwrap();
    assert!(h.wait_for("All synced", 5.0), "{}", h.dump());
    assert!(!h.sees("waiting"), "{}", h.dump());
}
