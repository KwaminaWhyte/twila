//! `http`: requests on worker threads.
//!
//! [`Worker`] is the runtime's [`Net`]. Each request is one try; the
//! runtime does timeouts' follow-ups, retries and refresh on its clock.
//! The transport is a function, so each host brings its own: iOS's goes
//! through `URLSession`, Android's through `HttpURLConnection` (the
//! platform's TLS); [`plain`] is a small HTTP/1.1 client over `std::net`
//! for `http://` URLs (local test servers, the desktop preview).
//!
//! A transport gets a wire id with each request: it reports how far an
//! upload or download has got with [`progress`] and stops early when
//! [`cancelled`] says so (the request's screen went away).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use twila_runtime::net::{OFFLINE, TIMED_OUT};
use twila_runtime::{HttpReply, HttpRequest, Net, NetEvent, StreamRequest};

/// Moves one request over the wire, once. The `u64` is its wire id, for
/// [`progress`] and [`cancelled`].
pub type Transport = Arc<dyn Fn(u64, &HttpRequest) -> HttpReply + Send + Sync>;

/// A request in flight, by wire id.
struct Live {
    /// The runtime's id for it.
    id: u64,
    stop: Arc<AtomicBool>,
    tx: Sender<(u64, NetEvent)>,
}

fn live() -> &'static Mutex<HashMap<u64, Live>> {
    static LIVE: OnceLock<Mutex<HashMap<u64, Live>>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Request `wire` has moved `fraction` (0 to 1) of its upload or download.
pub fn progress(wire: u64, fraction: f64) {
    if let Ok(l) = live().lock()
        && let Some(r) = l.get(&wire)
    {
        let _ = r.tx.send((r.id, NetEvent::Progress(fraction)));
    }
}

/// Request `wire` isn't wanted any more: stop it. (Unknown ids aren't.)
pub fn cancelled(wire: u64) -> bool {
    live()
        .lock()
        .ok()
        .and_then(|l| l.get(&wire).map(|r| r.stop.load(Ordering::Relaxed)))
        .unwrap_or(false)
}

/// Sockets and server-sent events, as a host does them (URLSession's
/// WebSocket task, OkHttp). Called on the main thread; the host answers
/// with `Runtime::stream_event`, on the main thread too.
pub trait Streams {
    /// Start connecting; false when it can't even try.
    fn open(&mut self, id: u64, req: &StreamRequest) -> bool;
    fn send(&mut self, id: u64, text: &str);
    fn close(&mut self, id: u64);
}

pub struct Worker {
    transport: Transport,
    tx: Sender<(u64, NetEvent)>,
    rx: Receiver<(u64, NetEvent)>,
    /// Requests out, by the runtime's id.
    out: HashMap<u64, Arc<AtomicBool>>,
    streams: Option<Box<dyn Streams>>,
}

impl Worker {
    pub fn new(transport: Transport) -> Worker {
        let (tx, rx) = channel();
        Worker {
            transport,
            tx,
            rx,
            out: HashMap::new(),
            streams: None,
        }
    }

    /// With the host's sockets and event streams.
    pub fn with_streams(mut self, streams: Box<dyn Streams>) -> Worker {
        self.streams = Some(streams);
        self
    }
}

impl Net for Worker {
    fn send(&mut self, id: u64, req: HttpRequest) {
        static WIRE: AtomicU64 = AtomicU64::new(1);
        let wire = WIRE.fetch_add(1, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.out.insert(id, stop.clone());
        if let Ok(mut l) = live().lock() {
            l.insert(
                wire,
                Live {
                    id,
                    stop: stop.clone(),
                    tx: self.tx.clone(),
                },
            );
        }
        let transport = self.transport.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = transport(wire, &req);
            if let Ok(mut l) = live().lock() {
                l.remove(&wire);
            }
            if !stop.load(Ordering::Relaxed) {
                let _ = tx.send((id, NetEvent::Done(r)));
            }
        });
    }

    fn poll(&mut self) -> Vec<(u64, NetEvent)> {
        let events: Vec<(u64, NetEvent)> = self.rx.try_iter().collect();
        for (id, e) in &events {
            if matches!(e, NetEvent::Done(_)) {
                self.out.remove(id);
            }
        }
        events
    }

    fn cancel(&mut self, id: u64) {
        if let Some(stop) = self.out.remove(&id) {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn open(&mut self, id: u64, req: StreamRequest) -> bool {
        self.streams.as_mut().is_some_and(|s| s.open(id, &req))
    }

    fn send_text(&mut self, id: u64, text: &str) {
        if let Some(s) = self.streams.as_mut() {
            s.send(id, text);
        }
    }

    fn close(&mut self, id: u64) {
        if let Some(s) = self.streams.as_mut() {
            s.close(id);
        }
    }
}

/// HTTP/1.1 over a plain TCP connection: `http://` only.
pub fn plain(wire: u64, req: &HttpRequest) -> HttpReply {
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
    let offline = || HttpReply::failed(OFFLINE);
    let timed_out = || HttpReply::failed(TIMED_OUT);
    let timeout = req.timeout.max(std::time::Duration::from_millis(1));
    // Each address the name gives, in turn: `localhost` is `::1` first on
    // most machines, and many local servers listen on `127.0.0.1` only.
    let Some(mut stream) = addr
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.find_map(|sock| TcpStream::connect_timeout(&sock, timeout).ok()))
    else {
        return offline();
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let body = req.body.as_deref().unwrap_or_default();
    let mut head = format!(
        "{} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\nContent-Length: {}\r\n",
        req.method,
        body.len()
    );
    for (k, v) in &req.headers {
        if !k.eq_ignore_ascii_case("content-length") && !k.eq_ignore_ascii_case("host") {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    head.push_str("\r\n");
    if stream.write_all(head.as_bytes()).is_err() {
        return offline();
    }
    // The body in pieces, so an upload can say how far it's got.
    let watched = body.len() > 64 * 1024;
    for (i, chunk) in body.chunks(64 * 1024).enumerate() {
        if cancelled(wire) {
            return HttpReply::failed("cancelled");
        }
        if stream.write_all(chunk).is_err() {
            return offline();
        }
        if watched {
            progress(
                wire,
                ((i + 1) * 64 * 1024).min(body.len()) as f64 / body.len() as f64,
            );
        }
    }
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
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).is_err() {
            return timed_out();
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let (k, v) = (k.trim().to_lowercase(), v.trim().to_string());
            if k == "content-length" {
                length = v.parse::<usize>().ok();
            }
            headers.push((k, v));
        }
    }
    // A download that worked goes to its file, as it comes.
    let mut file = match &req.to {
        Some(to) if (200..300).contains(&status) => {
            if let Some(dir) = to.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            match std::fs::File::create(to.with_extension("twila-part")) {
                Ok(f) => Some(f),
                Err(e) => return HttpReply::failed(format!("couldn't save the download: {e}")),
            }
        }
        _ => None,
    };
    let mut bytes = Vec::new();
    let mut got = 0usize;
    let mut buf = [0u8; 64 * 1024];
    loop {
        if cancelled(wire) {
            return HttpReply::failed("cancelled");
        }
        let want = match length {
            Some(n) => buf.len().min(n - got),
            None => buf.len(),
        };
        if want == 0 {
            break;
        }
        let n = match r.read(&mut buf[..want]) {
            Ok(0) if length.is_none() => break,
            Ok(0) | Err(_) => return timed_out(),
            Ok(n) => n,
        };
        got += n;
        match &mut file {
            Some(f) => {
                if let Err(e) = f.write_all(&buf[..n]) {
                    return HttpReply::failed(format!("couldn't save the download: {e}"));
                }
                if let Some(total) = length {
                    progress(wire, got as f64 / total.max(1) as f64);
                }
            }
            None => bytes.extend_from_slice(&buf[..n]),
        }
    }
    if let (Some(_), Some(to)) = (file, &req.to)
        && let Err(e) = std::fs::rename(to.with_extension("twila-part"), to)
    {
        return HttpReply::failed(format!("couldn't save the download: {e}"));
    }
    HttpReply {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

#[cfg(test)]
mod tests;
