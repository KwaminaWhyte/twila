//! `kente mock-server mocks.json`: a real HTTP server that answers from a
//! mocks file, so an app's whole network path (threads, timeouts, failure
//! UI) runs against something real. The file is read on every request:
//! edit a status to 500 and the next request fails.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use kente_runtime::Mock;

use crate::build::mocks;

pub fn run(args: &[&str]) -> ExitCode {
    let mut file = None;
    let mut port = 7701u16;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--port" => {
                match args.get(i + 1).and_then(|p| p.parse().ok()) {
                    Some(p) => port = p,
                    None => {
                        eprintln!("error: `--port` needs a number: `--port 7701`");
                        return ExitCode::FAILURE;
                    }
                }
                i += 1;
            }
            a if a.starts_with('-') => {
                eprintln!("error: `kente mock-server` doesn't take `{a}`");
                return ExitCode::FAILURE;
            }
            a => file = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let Some(file) = file else {
        eprintln!(
            "error: `kente mock-server` needs a mocks file: `kente mock-server app.mocks.json`"
        );
        return ExitCode::FAILURE;
    };
    let list = match mocks(&file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: can't listen on port {port}: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("Serving {} at http://localhost:{port}", file.display());
    let mut origins: Vec<String> = list.iter().map(|m| origin(&m.url).to_string()).collect();
    origins.dedup();
    for o in origins {
        println!("Point an app at it: kente dev --web app.kn --api {o}=http://localhost:{port}");
    }
    println!("Edits to the file apply to the next request. Ctrl-C to stop.");
    for s in listener.incoming().flatten() {
        let file = file.clone();
        std::thread::spawn(move || answer(s, &file));
    }
    ExitCode::SUCCESS
}

/// `https://api.example.com` of `https://api.example.com/pay`.
fn origin(url: &str) -> &str {
    let after = url.find("://").map(|i| i + 3).unwrap_or(0);
    match url[after..].find('/') {
        Some(i) => &url[..after + i],
        None => url,
    }
}

fn answer(s: TcpStream, file: &Path) {
    let Ok(mut out) = s.try_clone() else { return };
    let mut r = BufReader::new(s);
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_uppercase();
    let path = parts.next().unwrap_or("/").to_string();
    let mut length = 0;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    let _ = r.read_exact(&mut body);
    let list: Vec<Mock> = mocks(file).unwrap_or_default();
    let found = list.iter().find(|m| {
        let p = &m.url[origin(&m.url).len()..];
        m.method == method && path.starts_with(if p.is_empty() { "/" } else { p })
    });
    let (status, text) = match found {
        Some(m) => {
            std::thread::sleep(Duration::from_secs_f64(m.delay.max(0.0)));
            (m.status, m.body.clone())
        }
        None => (404, format!("no mock for {method} {path}")),
    };
    println!("{method} {path} -> {status}");
    let _ = write!(
        out,
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        if status < 400 { "OK" } else { "Error" },
        text.len()
    );
}
