//! Real network requests. The runtime hands a request to a [`Net`] and
//! carries on; replies come back on a later `advance` (the host's tick), on
//! the main thread. `twila-std` has the worker that does the I/O.
//!
//! One [`HttpRequest`] is one try: timeouts, retries with backoff and the
//! 401 refresh are the runtime's, so they work the same against mocks.

use std::path::PathBuf;
use std::time::Duration;

/// One try of an `http` call.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    /// All of them, `Content-Type` included.
    pub headers: Vec<(String, String)>,
    /// JSON, or a multipart form for `upload`.
    pub body: Option<Vec<u8>>,
    /// For the whole try: connect, send, wait, read.
    pub timeout: Duration,
    /// `download`: the body goes to this file, not into the reply.
    pub to: Option<PathBuf>,
}

/// What came back. `status` 0 means there was no response at all (offline,
/// the host couldn't be reached, timed out); `body` then says why.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HttpReply {
    pub status: i64,
    /// Names in lowercase.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// Why there was no answer, when nothing answered.
pub const OFFLINE: &str = "You're offline, or the server can't be reached.";
pub const TIMED_OUT: &str = "The request timed out.";

impl HttpReply {
    pub fn new(status: i64, body: impl Into<String>) -> HttpReply {
        HttpReply {
            status,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    pub fn failed(why: impl Into<String>) -> HttpReply {
        HttpReply::new(0, why)
    }

    /// The reply as [`HttpReply::parse`] reads it.
    pub fn wire(&self) -> String {
        let mut out = format!("{}\n", self.status);
        if self.status == 0 {
            out.push_str(&self.body);
            return out;
        }
        for (k, v) in &self.headers {
            out.push_str(&format!("{k}: {v}\n"));
        }
        out.push('\n');
        out.push_str(&self.body);
        out
    }

    /// A reply as hosts give it across FFI: the status on the first line,
    /// then `name: value` lines, a blank line, and the body. Status 0's
    /// body says why nothing answered.
    pub fn parse(text: &str) -> HttpReply {
        let (status, rest) = text.split_once('\n').unwrap_or((text, ""));
        let status = status.trim().parse().unwrap_or(0);
        if status == 0 {
            return HttpReply::failed(rest.trim_start_matches('\n'));
        }
        let (head, body) = match rest.strip_prefix('\n') {
            Some(body) => ("", body),
            None => rest.split_once("\n\n").unwrap_or((rest, "")),
        };
        let headers = head
            .lines()
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
            .collect();
        HttpReply {
            status,
            headers,
            body: body.to_string(),
        }
    }

    /// A header's value, by name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.0.eq_ignore_ascii_case(name))
            .map(|h| h.1.as_str())
    }
}

/// What a request in flight says.
#[derive(Clone, Debug, PartialEq)]
pub enum NetEvent {
    /// How much has gone up or come down so far, 0 to 1.
    Progress(f64),
    Done(HttpReply),
}

/// A connection that stays open: a WebSocket or server-sent events. One
/// is one try; the runtime connects again after it drops, on its clock.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamRequest {
    /// A WebSocket; else server-sent events (a GET that keeps answering).
    pub socket: bool,
    pub url: String,
    /// All of them; `Last-Event-ID` included when events connect again.
    pub headers: Vec<(String, String)>,
}

/// What an open connection says. Hosts give these to
/// [`Runtime::stream_event`](crate::Runtime::stream_event), on the main
/// thread, with the id [`Net::open`] was given.
#[derive(Clone, Debug, PartialEq)]
pub enum StreamEvent {
    Opened,
    /// A socket's text message, or an event: its `event:` name ("message"
    /// unless the server names one), its `data:` lines joined, its `id:`.
    Message {
        event: String,
        data: String,
        id: Option<String>,
    },
    /// It dropped, or never connected: why.
    Closed(String),
}

pub trait Net {
    /// Start a request; what it says comes from [`Net::poll`] with the same id.
    fn send(&mut self, id: u64, req: HttpRequest);
    /// What has happened since the last call.
    fn poll(&mut self) -> Vec<(u64, NetEvent)>;
    /// Stop a request: nothing more comes for `id`.
    fn cancel(&mut self, _id: u64) {}
    /// Connect a socket or event stream: what it says comes to
    /// `Runtime::stream_event` with `id`. False when this network can't.
    fn open(&mut self, _id: u64, _req: StreamRequest) -> bool {
        false
    }
    /// A socket's text message, out.
    fn send_text(&mut self, _id: u64, _text: &str) {}
    /// Close a socket or event stream: nothing more comes for `id`.
    fn close(&mut self, _id: u64) {}
}

#[cfg(test)]
mod tests {
    use super::HttpReply;

    #[test]
    fn replies_parse_from_the_wire() {
        let r =
            HttpReply::parse("200\nContent-Type: application/json\nETag: \"7\"\n\n{\"a\":1}\n\nx");
        assert_eq!(r.status, 200);
        assert_eq!(r.header("etag"), Some("\"7\""));
        assert_eq!(r.headers[0].0, "content-type");
        assert_eq!(r.body, "{\"a\":1}\n\nx");
        let r = HttpReply::parse("204\n\n");
        assert_eq!((r.status, r.body.as_str()), (204, ""));
        assert!(r.headers.is_empty());
        let r = HttpReply::parse("0\nThe request timed out.");
        assert_eq!((r.status, r.body.as_str()), (0, "The request timed out."));
        for r in [
            HttpReply::parse("200\netag: 7\n\n[1]\n\n2"),
            HttpReply::new(204, ""),
            HttpReply::new(200, "\nleading"),
        ] {
            assert_eq!(HttpReply::parse(&r.wire()), r);
        }
    }
}
