use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::*;

/// A real server on a free port: `/ok`, `/fail` (500), `/flaky` (503 on
/// the first try), `/slow` (answers after 2 s), `/pay` (echoes the body's
/// length as a receipt). Gives the base URL.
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
                    "/ok" => (200, "{\"ok\":true}".to_string()),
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
        body: None,
    }
}

fn quick() -> Policy {
    Policy {
        timeout: Duration::from_millis(500),
        retries: 2,
        backoff: Duration::from_millis(10),
    }
}

#[test]
fn statuses_bodies_and_failures() {
    let base = server();
    let r = fetch(&plain, &quick(), &get(format!("{base}/ok")));
    assert_eq!((r.status, r.body.as_str()), (200, "{\"ok\":true}"));
    assert_eq!(
        fetch(&plain, &quick(), &get(format!("{base}/fail"))).status,
        500
    );
    // Unavailable once, then fine: a GET is tried again.
    let r = fetch(&plain, &quick(), &get(format!("{base}/flaky")));
    assert_eq!((r.status, r.body.as_str()), (200, "second time"));
    // Too slow: no response.
    let start = Instant::now();
    let r = fetch(
        &plain,
        &Policy {
            retries: 0,
            ..quick()
        },
        &get(format!("{base}/slow")),
    );
    assert_eq!(r.status, 0, "{r:?}");
    assert!(start.elapsed() < Duration::from_millis(1500));
}

#[test]
fn nothing_listening_is_offline() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let r = fetch(&plain, &quick(), &get(format!("http://127.0.0.1:{port}/x")));
    assert_eq!(r.status, 0);
    assert!(r.body.contains("offline"), "{r:?}");
}

#[test]
fn checkout_pays_against_a_real_server() {
    use kente_runtime::headless::Headless;
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/checkout.kn"
    ))
    .unwrap();
    let m = kente_vm::bytecode::compile(kente_mir::lower(&kente_types::check_single(&src)));
    let base = server();
    let mut h = Headless::new(
        m,
        Box::new(kente_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.set_net(Box::new(Worker::new(Arc::new(plain), quick())));
    h.rt.rewrites.push(("https://api.example.com".into(), base));
    h.launch();
    h.tap("Pay").unwrap();
    assert!(h.sees("Approve the payment"));
    let start = Instant::now();
    while !h.sees("Receipt") && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
        h.rt.advance(0.0);
        h.sync();
    }
    assert!(h.sees("Receipt r-"), "{}", h.dump());
}

#[test]
fn checkout_shows_the_failure_when_offline() {
    use kente_runtime::headless::Headless;
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/checkout.kn"
    ))
    .unwrap();
    let m = kente_vm::bytecode::compile(kente_mir::lower(&kente_types::check_single(&src)));
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut h = Headless::new(
        m,
        Box::new(kente_runtime::MemoryStorage::default()),
        Vec::new(),
    );
    h.rt.set_net(Box::new(Worker::new(Arc::new(plain), quick())));
    h.rt.rewrites.push((
        "https://api.example.com".into(),
        format!("http://127.0.0.1:{port}"),
    ));
    h.launch();
    h.tap("Pay").unwrap();
    let start = Instant::now();
    while !h.sees("Try again") && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
        h.rt.advance(0.0);
        h.sync();
    }
    assert!(h.sees("offline"), "{}", h.dump());
}
