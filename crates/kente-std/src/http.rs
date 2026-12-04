//! `http`: requests on worker threads, with a timeout, retries for requests
//! that are safe to repeat, and "you're offline" when nothing answers.
//!
//! [`Worker`] is the runtime's [`Net`]. The transport is a function, so each
//! host brings its own: Android's goes through `HttpURLConnection` (the
//! platform's TLS); [`plain`] is a small HTTP/1.1 client over `std::net`
//! for `http://` URLs (local test servers, the desktop preview).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use kente_runtime::{HttpReply, HttpRequest, Net};

/// Moves one request over the wire, once.
pub type Transport = Arc<dyn Fn(&HttpRequest, Duration) -> HttpReply + Send + Sync>;

#[derive(Clone, Debug)]
pub struct Policy {
    /// For the whole request: connect, send, wait, read.
    pub timeout: Duration,
    /// Extra tries for GET, PUT and DELETE when there's no response or the
    /// server is unavailable (502-504). POST is never repeated.
    pub retries: u32,
    /// Before the first retry; doubles after each.
    pub backoff: Duration,
}

impl Default for Policy {
    fn default() -> Policy {
        Policy {
            timeout: Duration::from_secs(15),
            retries: 2,
            backoff: Duration::from_millis(400),
        }
    }
}

pub struct Worker {
    transport: Transport,
    policy: Policy,
    tx: Sender<(u64, HttpReply)>,
    rx: Receiver<(u64, HttpReply)>,
}

impl Worker {
    pub fn new(transport: Transport, policy: Policy) -> Worker {
        let (tx, rx) = channel();
        Worker {
            transport,
            policy,
            tx,
            rx,
        }
    }
}

impl Net for Worker {
    fn send(&mut self, id: u64, req: HttpRequest) {
        let transport = self.transport.clone();
        let policy = self.policy.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((id, fetch(&*transport, &policy, &req)));
        });
    }

    fn poll(&mut self) -> Vec<(u64, HttpReply)> {
        self.rx.try_iter().collect()
    }
}

/// One request with retries.
pub fn fetch(
    transport: &(dyn Fn(&HttpRequest, Duration) -> HttpReply + Send + Sync),
    policy: &Policy,
    req: &HttpRequest,
) -> HttpReply {
    let repeatable = matches!(req.method.as_str(), "GET" | "PUT" | "DELETE");
    let mut wait = policy.backoff;
    let mut tries = 0;
    loop {
        let r = transport(req, policy.timeout);
        let unavailable = r.status == 0 || (502..=504).contains(&r.status);
        if !(repeatable && unavailable) || tries >= policy.retries {
            return r;
        }
        tries += 1;
        std::thread::sleep(wait);
        wait *= 2;
    }
}

/// HTTP/1.1 over a plain TCP connection: `http://` only.
pub fn plain(req: &HttpRequest, timeout: Duration) -> HttpReply {
    let Some(rest) = req.url.strip_prefix("http://") else {
        return HttpReply::failed(format!(
            "can't reach {}: only http:// works here; use a mock or a local server",
            req.url
        ));
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let addr = if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    let offline = || HttpReply::failed("You're offline, or the server can't be reached.");
    let Some(sock) = addr.to_socket_addrs().ok().and_then(|mut a| a.next()) else {
        return offline();
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&sock, timeout) else {
        return offline();
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let body = req.body.clone().unwrap_or_default();
    let mut head = format!(
        "{} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\nAccept: application/json\r\nContent-Length: {}\r\n",
        req.method,
        body.len()
    );
    if req.body.is_some() {
        head.push_str("Content-Type: application/json\r\n");
    }
    head.push_str("\r\n");
    if stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body.as_bytes()))
        .is_err()
    {
        return offline();
    }
    let timed_out = || HttpReply::failed("The request timed out.");
    let mut r = BufReader::new(stream);
    let mut status_line = String::new();
    if r.read_line(&mut status_line).is_err() || status_line.is_empty() {
        return timed_out();
    }
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut length = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).is_err() {
            return timed_out();
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            length = v.trim().parse::<usize>().ok();
        }
    }
    let mut bytes = Vec::new();
    let read = match length {
        Some(n) => {
            bytes.resize(n, 0);
            r.read_exact(&mut bytes)
        }
        None => r.read_to_end(&mut bytes).map(|_| ()),
    };
    if read.is_err() {
        return timed_out();
    }
    HttpReply {
        status,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

#[cfg(test)]
mod tests;
