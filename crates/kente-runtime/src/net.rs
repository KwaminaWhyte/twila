//! Real network requests. The runtime hands a request to a [`Net`] and
//! carries on; replies come back on a later `advance` (the host's tick), on
//! the main thread. `kente-std` has the worker that does the I/O.

/// One `http.get`/`post`/`put`/`delete`.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    /// JSON, for `post` and `put`.
    pub body: Option<String>,
}

/// What came back. `status` 0 means there was no response at all (offline,
/// the host couldn't be reached, timed out); `body` then says why.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpReply {
    pub status: i64,
    pub body: String,
}

impl HttpReply {
    pub fn failed(why: impl Into<String>) -> HttpReply {
        HttpReply {
            status: 0,
            body: why.into(),
        }
    }
}

pub trait Net {
    /// Start a request; its reply comes from [`Net::poll`] with the same id.
    fn send(&mut self, id: u64, req: HttpRequest);
    /// Replies that have arrived since the last call.
    fn poll(&mut self) -> Vec<(u64, HttpReply)>;
}
