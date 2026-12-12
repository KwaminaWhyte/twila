//! `http`: calls with their options, clients, retries with backoff, the
//! 401 refresh, uploads, downloads and progress. One [`Call`] is one
//! `http.get(...)`; each try of it goes to a mock or the [`Net`]
//! (crate::Net), and its reply comes back to [`Runtime::answered`]. The
//! waiting is on the runtime's clock, so tests see retries, timeouts and
//! offline exactly as a phone does.
//!
//! Two more things live here: `get(cache:)` keeps answers in storage and
//! answers from them (stale while revalidate), and `queue: true` keeps
//! writes made offline, in storage, sending them in order when the phone
//! is back online.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use twila_vm::{Crash, Fiber, InstanceId, Object, Outcome, Value, Vm};

use crate::net::{HttpReply, HttpRequest, OFFLINE, TIMED_OUT};
use crate::{Runtime, Task, Timer};

/// A call in flight, kept until it answers (for retries and refresh).
pub(crate) struct Call {
    method: String,
    url: String,
    /// The call's own; the client's go under them at each try.
    headers: Vec<(String, String)>,
    client: Option<Rc<RefCell<Object>>>,
    body: Option<Vec<u8>>,
    /// `download(to:)`, in the app's folder.
    to: Option<String>,
    timeout: f64,
    retries: u32,
    /// Before the next retry; doubles after each.
    backoff: f64,
    /// The 401 refresh ran for it already.
    refreshed: bool,
    progress: Option<Value>,
    /// The last fraction `progress` heard.
    heard: f64,
    /// The 401 a refresh is for, to fail with if the refresh fails.
    unauthorized: Option<HttpReply>,
    /// No task waits on it: a cached answer asked again, or a queued write.
    background: bool,
    /// `queue: true`: if no answer comes, it waits for the connection.
    queue: bool,
    /// The queued write going now.
    replay: bool,
    /// `cache:`: a good answer is kept under this key.
    cache_key: Option<String>,
    /// Asking again for a stale cached answer: its body, and the task that
    /// got it, to run again with a different fresh one.
    stale_body: Option<String>,
    revalidate: Option<(Fiber, InstanceId)>,
}

/// A `queue: true` write waiting for the connection.
pub(crate) struct Queued {
    method: String,
    url: String,
    /// The call's own headers, and its client's when it was made: used
    /// after a restart, when the client isn't there to ask.
    headers: Vec<(String, String)>,
    client_headers: Vec<(String, String)>,
    body: Option<String>,
    timeout: f64,
    /// The client, while the app runs: its headers then (a refreshed
    /// token) and its `refresh`.
    client: Option<Rc<RefCell<Object>>>,
}

/// The first wait before a queued write is tried again; it doubles.
pub(crate) const REPLAY_BACKOFF: f64 = 1.0;
const MAX_REPLAY_BACKOFF: f64 = 60.0;
/// Where queued writes are kept, as JSON.
const QUEUE_KEY: &str = "http:queue";
/// Cached answers are kept under this and their address; this key lists
/// them, oldest first, so the oldest go past [`CACHE_ENTRIES`].
const CACHE_KEY: &str = "http:cache";
const CACHE_ENTRIES: usize = 100;
/// Bigger answers aren't kept.
const CACHE_MAX_BODY: usize = 512 * 1024;

/// The first wait before a retry, in seconds.
const BACKOFF: f64 = 0.5;
/// How long "offline" takes to fail, as a phone with no connection does.
const OFFLINE_DELAY: f64 = 0.1;

fn text(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Str(s)) => Some(s.to_string()),
        _ => None,
    }
}

/// A `Map<String, String>` argument as pairs; left out, none.
fn pairs(v: Option<&Value>) -> Vec<(String, String)> {
    match v {
        Some(Value::Map(kv)) => kv
            .iter()
            .map(|(k, v)| {
                let s = |v: &Value| {
                    v.as_str()
                        .map(String::from)
                        .unwrap_or_else(|| v.to_string())
                };
                (s(k), s(v))
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn number(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Int(n)) => Some(*n as f64),
        Some(Value::Float(x)) => Some(*x),
        _ => None,
    }
}

fn function(v: Option<&Value>) -> Option<Value> {
    match v {
        None | Some(Value::Missing | Value::None | Value::Unit) => None,
        Some(f) => Some(f.clone()),
    }
}

/// `query` added to `url`, escaped.
pub fn with_query(url: &str, query: &[(String, String)]) -> String {
    if query.is_empty() {
        return url.to_string();
    }
    let parts: Vec<String> = query
        .iter()
        .map(|(k, v)| format!("{}={}", escape(k), escape(v)))
        .collect();
    let sep = if url.contains('?') {
        if url.ends_with('?') || url.ends_with('&') {
            ""
        } else {
            "&"
        }
    } else {
        "?"
    };
    format!("{url}{sep}{}", parts.join("&"))
}

use twila_vm::value::url_encode as escape;

/// `path` after a client's `base`; a full address stays as it is.
pub fn join(base: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") || base.is_empty() {
        return path.to_string();
    }
    if path.is_empty() {
        return base.to_string();
    }
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// A URL's origin, lowercase: `https://api.example.com:8443`.
fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    // `user@host`: the host is what follows the `@`.
    let host = host.rsplit('@').next().unwrap_or(host);
    let scheme = scheme.to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    let host = match (scheme.as_str(), host.rsplit_once(':')) {
        ("https", Some((h, "443"))) | ("http", Some((h, "80"))) => h.to_string(),
        _ => host,
    };
    Some(format!("{scheme}://{host}"))
}

/// Whether `url` is on `base`'s server: a client sends its own headers
/// only there. A client with no address of its own sends them anywhere.
pub fn same_origin(base: &str, url: &str) -> bool {
    match origin(base) {
        Some(b) => origin(url).is_some_and(|u| u == b),
        None => base.is_empty(),
    }
}

/// A file's type, by its extension.
fn content_type(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "heic" => "image/heic",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "m4a" => "audio/mp4",
        _ => "application/octet-stream",
    }
}

/// A `multipart/form-data` body and its boundary.
pub fn multipart(
    fields: &[(String, String)],
    files: &[(String, String, Vec<u8>)],
) -> (String, Vec<u8>) {
    let boundary = format!("twila-{:016x}", {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (n, _, b) in files {
            for x in n.bytes().chain(b.iter().take(4096).copied()) {
                h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        h
    });
    let mut out = Vec::new();
    let quote = |s: &str| s.replace('"', "%22").replace(['\r', '\n'], " ");
    for (k, v) in fields {
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{v}\r\n",
                quote(k)
            )
            .as_bytes(),
        );
    }
    for (field, path, bytes) in files {
        let file = path.rsplit('/').next().unwrap_or(path);
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                quote(field),
                quote(file),
                content_type(file)
            )
            .as_bytes(),
        );
        out.extend_from_slice(bytes);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (boundary, out)
}

/// Worth another try: no answer, or the server is busy or down.
fn retryable(status: i64) -> bool {
    matches!(status, 0 | 408 | 429 | 500 | 502 | 503 | 504)
}

/// A `Response`, or an `HttpError` for a failure status (0: no response).
pub fn result(r: &HttpReply) -> Value {
    answer(r, false)
}

/// A queued write's answer, at once.
fn queued_response() -> Value {
    Object::value(
        "Response",
        vec![
            ("status", Value::Int(202)),
            ("headers", Value::Map(Rc::new(Vec::new()))),
            ("body", Value::str("")),
            ("cached", Value::Bool(false)),
            ("queued", Value::Bool(true)),
        ],
    )
}

fn answer(r: &HttpReply, cached: bool) -> Value {
    if (200..400).contains(&r.status) {
        let headers = r
            .headers
            .iter()
            .map(|(k, v)| (Value::str(&k.to_lowercase()), Value::str(v)))
            .collect();
        return Object::value(
            "Response",
            vec![
                ("status", Value::Int(r.status)),
                ("headers", Value::Map(Rc::new(headers))),
                ("body", Value::str(&r.body)),
                ("cached", Value::Bool(cached)),
                ("queued", Value::Bool(false)),
            ],
        );
    }
    let message = if r.status == 0 {
        r.body.clone()
    } else {
        message(r.status, &r.body)
    };
    Value::Err(Rc::new(Object::value(
        "HttpError",
        vec![
            ("message", Value::str(&message)),
            ("status", Value::Int(r.status)),
        ],
    )))
}

/// An `HttpError`'s `message`: words an app can show as they are, since
/// many show `e.message` in a `Banner`. The server's own reason when it
/// gives one (`{"error": "Card declined"}`, or a short line of text);
/// never raw JSON or a web page. `status` keeps the number.
fn message(status: i64, body: &str) -> String {
    if let Some(reason) = server_reason(body) {
        return reason;
    }
    match status {
        401 => "Please sign in again.",
        403 => "You don't have access to this.",
        404 => "This couldn't be found.",
        408 => TIMED_OUT,
        409 => "This changed elsewhere. Refresh and try again.",
        413 => "This is too large to send.",
        429 => "Too many tries. Wait a moment, then try again.",
        502..=504 => "The service isn't available right now. Try again in a moment.",
        500..=599 => "Something went wrong on the server. Try again in a moment.",
        400..=499 => "The request wasn't accepted.",
        _ => "The request failed.",
    }
    .to_string()
}

/// The reason a failed answer gives, if it's fit to show: a JSON object's
/// `message`, `error` (or `error.message`), `detail` or `error_description`
/// text; or a body that's one short line of plain text.
fn server_reason(body: &str) -> Option<String> {
    let body = body.trim();
    let fit = |s: &str| {
        let s = s.trim();
        (!s.is_empty() && s.chars().count() <= 200 && !s.contains('\n')).then(|| {
            let mut c = s.chars();
            let first = c.next().map(|f| f.to_uppercase().collect::<String>());
            first.unwrap_or_default() + c.as_str()
        })
    };
    if body.starts_with('{') {
        let Some(Value::Map(m)) = twila_vm::json::parse(body) else {
            return None;
        };
        let get = |m: &[(Value, Value)], k: &str| {
            m.iter()
                .find(|(n, _)| n.as_str() == Some(k))
                .map(|(_, v)| v.clone())
        };
        for k in ["message", "error", "detail", "error_description"] {
            match get(&m, k) {
                Some(Value::Str(s)) => return fit(&s),
                Some(Value::Map(inner)) => {
                    if let Some(Value::Str(s)) = get(&inner, "message") {
                        return fit(&s);
                    }
                }
                _ => {}
            }
        }
        return None;
    }
    // Plain words, not JSON, a web page or a stack trace.
    if body.starts_with(['[', '<']) || body.contains(['{', '<']) {
        return None;
    }
    fit(body)
}

impl Runtime {
    /// `http.client(base:, headers:, timeout:, retries:, refresh:)`.
    pub(crate) fn http_client(&mut self, args: &[Value]) -> Value {
        let headers: Vec<(Value, Value)> = pairs(args.get(1))
            .into_iter()
            .map(|(k, v)| (Value::str(&k), Value::str(&v)))
            .collect();
        let or_none = |v: Option<&Value>| match v {
            None | Some(Value::Missing) => Value::None,
            Some(v) => v.clone(),
        };
        Object::value(
            "HttpClient",
            vec![
                ("base", Value::str(&text(args.first()).unwrap_or_default())),
                ("headers", Value::Map(Rc::new(headers))),
                ("timeout", or_none(args.get(2))),
                ("retries", or_none(args.get(3))),
                ("refresh", or_none(args.get(4))),
            ],
        )
    }

    /// `http.get(...)` and the rest, or a client's (`client` its object).
    pub(crate) fn http_call(
        &mut self,
        vm: &Vm,
        client: Option<Rc<RefCell<Object>>>,
        name: &str,
        args: &[Value],
    ) -> twila_vm::Result<Value> {
        let a = |i: usize| args.get(i);
        let has_body = matches!(name, "post" | "put" | "patch");
        let method = match name {
            "upload" => "POST".to_string(),
            "download" => "GET".to_string(),
            m => m.to_uppercase(),
        };
        if !matches!(
            name,
            "get" | "post" | "put" | "patch" | "delete" | "upload" | "download"
        ) {
            return Err(Crash::new(format!("`http` has no `{name}`")));
        }
        // Where each option is, by call (core.twl).
        let (query, headers, timeout, retries, progress) = match name {
            "upload" => (None, 3, 4, 5, Some(6)),
            "download" => (Some(2), 3, 4, 5, Some(6)),
            _ if has_body => (Some(2), 3, 4, 5, None),
            _ => (Some(1), 2, 3, 4, None),
        };
        // `get(cache:)` and the writes' `queue:` come after `retries`.
        let cache = match name {
            "get" => number(a(retries + 1)).unwrap_or(0.0),
            _ => 0.0,
        };
        let queue = matches!(name, "post" | "put" | "patch" | "delete")
            && matches!(a(retries + 1), Some(Value::Bool(true)));
        let mut url = text(a(0)).unwrap_or_default();
        let from_client =
            |field: &str| client.as_ref().and_then(|c| c.borrow().get(field).cloned());
        let mut to_base = true;
        if let Some(base) = from_client("base").as_ref().and_then(Value::as_str) {
            url = join(base, &url);
            to_base = same_origin(base, &url);
        }
        url = with_query(&url, &pairs(query.and_then(a)));
        if let Some((from, to)) = self.rewrites.iter().find(|r| url.starts_with(&r.0)) {
            url = format!("{to}{}", &url[from.len()..]);
        }
        let mut own = pairs(a(headers));
        let mut body = None;
        if has_body {
            body = a(1).map(|v| twila_vm::json::encode(vm, v).into_bytes());
            own.push(("Content-Type".into(), "application/json".into()));
        }
        if name == "upload" {
            let mut files = Vec::new();
            for (field, path) in pairs(a(1)) {
                match self.read_bytes(&path) {
                    Ok(bytes) => files.push((field, path, bytes)),
                    Err(m) => {
                        return Ok(Value::Err(Rc::new(Object::value(
                            "HttpError",
                            vec![("message", Value::str(&m)), ("status", Value::Int(0))],
                        ))));
                    }
                }
            }
            let (boundary, bytes) = multipart(&pairs(a(2)), &files);
            own.push((
                "Content-Type".into(),
                format!("multipart/form-data; boundary={boundary}"),
            ));
            body = Some(bytes);
        }
        let to = if name == "download" {
            let to = text(a(1)).unwrap_or_default();
            if let Err(m) = self.inside(&to) {
                return Ok(Value::Err(Rc::new(Object::value(
                    "HttpError",
                    vec![("message", Value::str(&m)), ("status", Value::Int(0))],
                ))));
            }
            Some(to)
        } else {
            None
        };
        let default_timeout = if matches!(name, "upload" | "download") {
            60.0
        } else {
            15.0
        };
        let timeout = number(a(timeout))
            .or_else(|| number(from_client("timeout").as_ref()))
            .unwrap_or(default_timeout);
        // POST and PATCH aren't safe to repeat unless the call says so.
        let idempotent = matches!(method.as_str(), "GET" | "PUT" | "DELETE");
        let retries = number(a(retries)).or_else(|| {
            if idempotent {
                number(from_client("retries").as_ref()).or(Some(2.0))
            } else {
                None
            }
        });
        // A client's headers (its token) and `refresh` are for its own
        // server: a full address elsewhere goes without them (ADR-049).
        let client = client.filter(|_| to_base);
        // Writes queued before this one go first: it waits behind them.
        if queue && (self.is_offline() || !self.queue.is_empty()) {
            self.enqueue(Queued {
                method,
                url,
                client_headers: client
                    .as_ref()
                    .map(|c| pairs(c.borrow().get("headers")))
                    .unwrap_or_default(),
                headers: own,
                body: body.map(|b| String::from_utf8_lossy(&b).into_owned()),
                timeout,
                client,
            });
            return Ok(self.pending(0.0, Timer::Ready(queued_response())));
        }
        let cache_key = (cache > 0.0).then(|| format!("{CACHE_KEY} {url}"));
        let mut stale = None;
        if let Some(key) = &cache_key
            && let Some((at, reply)) = self.cached(key)
        {
            let value = answer(&reply, true);
            if self.wall() - at <= cache {
                return Ok(self.pending(0.0, Timer::Ready(value)));
            }
            stale = Some((value, reply.body));
        }
        self.next_pending += 1;
        let id = self.next_pending;
        self.calls.insert(
            id,
            Call {
                method,
                url,
                headers: own,
                client,
                body,
                to,
                timeout: timeout.max(0.0),
                retries: retries.unwrap_or(0.0).clamp(0.0, 10.0) as u32,
                backoff: BACKOFF,
                refreshed: false,
                progress: progress.and_then(|i| function(a(i))),
                heard: 0.0,
                unauthorized: None,
                background: stale.is_some(),
                queue,
                replay: false,
                cache_key,
                stale_body: None,
                revalidate: None,
            },
        );
        self.try_call(id);
        // Stale: the kept answer now, and this one asks the server again.
        if let Some((value, body)) = stale {
            if let Some(c) = self.calls.get_mut(&id) {
                c.stale_body = Some(body);
            }
            return Ok(self.pending(0.0, Timer::Stale(value, id)));
        }
        Ok(Value::Pending(id))
    }

    /// A request the runtime makes for itself (sign-in's discovery and
    /// tokens): no task waits on its id, and its answer goes to
    /// [`Runtime::auth_answered`]. Mocks and offline answer it as any.
    pub(crate) fn own_call(
        &mut self,
        method: &str,
        url: &str,
        headers: Vec<(String, String)>,
        body: Option<Vec<u8>>,
        retries: u32,
    ) -> u64 {
        self.next_pending += 1;
        let id = self.next_pending;
        self.calls.insert(
            id,
            Call {
                method: method.to_string(),
                url: url.to_string(),
                headers,
                client: None,
                body,
                to: None,
                timeout: 15.0,
                retries,
                backoff: BACKOFF,
                refreshed: false,
                progress: None,
                heard: 0.0,
                unauthorized: None,
                background: true,
                queue: false,
                replay: false,
                cache_key: None,
                stale_body: None,
                revalidate: None,
            },
        );
        self.try_call(id);
        id
    }

    /// Seconds since 1970, as `date.now()` gives them: a test's
    /// `app.wait(...)` counts.
    pub(crate) fn wall(&self) -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
            + self.skipped
    }

    /// A cached answer: when it was kept, and what it was.
    fn cached(&self, key: &str) -> Option<(f64, HttpReply)> {
        let text = self.storage.get(key).filter(|t| !t.is_empty())?;
        let (at, wire) = text.split_once('\n')?;
        Some((at.parse().ok()?, HttpReply::parse(wire)))
    }

    /// Keep a good answer for `get(cache:)`.
    fn keep(&mut self, key: &str, reply: &HttpReply) {
        if reply.body.len() > CACHE_MAX_BODY {
            return;
        }
        let mut keys: Vec<String> = self
            .storage
            .get(CACHE_KEY)
            .unwrap_or_default()
            .lines()
            .filter(|k| !k.is_empty() && *k != key)
            .map(String::from)
            .collect();
        keys.push(key.to_string());
        while keys.len() > CACHE_ENTRIES {
            let old = keys.remove(0);
            self.storage.set(&old, String::new());
        }
        self.storage.set(CACHE_KEY, keys.join("\n"));
        let at = self.wall();
        self.storage.set(key, format!("{at}\n{}", reply.wire()));
        self.storage.commit();
    }

    /// Storage keys `http` uses (cache and queue), for a copy of storage.
    pub(crate) fn http_keys(&self) -> Vec<String> {
        let mut keys = vec![QUEUE_KEY.to_string(), CACHE_KEY.to_string()];
        keys.extend(
            self.storage
                .get(CACHE_KEY)
                .unwrap_or_default()
                .lines()
                .filter(|k| !k.is_empty())
                .map(String::from),
        );
        keys
    }

    /// A stale cached answer's timer fired for task `id`: it gets the
    /// answer, and is kept to hear the fresh one (call `fresh`) too. If the
    /// fresh one came first, it gets that instead.
    pub(crate) fn stale(&mut self, id: u64, v: Value, fresh: u64) {
        if let Some(early) = self.early.remove(&fresh) {
            return self.complete(id, early);
        }
        if let Some(call) = self.calls.get_mut(&fresh)
            && let Some(task) = self.tasks.get(&id)
        {
            call.revalidate = Some((task.fiber.clone(), task.screen));
        }
        self.complete(id, v);
    }

    /// A write for when the phone is back online.
    fn enqueue(&mut self, q: Queued) {
        self.log.push(format!("queued {} {}", q.method, q.url));
        self.queue.push(q);
        self.save_queue();
        self.redraw();
        self.replay();
    }

    fn save_queue(&mut self) {
        let quote = twila_vm::json::quote;
        let pairs = |h: &[(String, String)]| {
            let items: Vec<String> = h
                .iter()
                .map(|(k, v)| format!("[{},{}]", quote(k), quote(v)))
                .collect();
            format!("[{}]", items.join(","))
        };
        let items: Vec<String> = self
            .queue
            .iter()
            .map(|q| {
                format!(
                    "{{\"method\":{},\"url\":{},\"headers\":{},\"client\":{},\"body\":{},\"timeout\":{}}}",
                    quote(&q.method),
                    quote(&q.url),
                    pairs(&q.headers),
                    pairs(&q.client_headers),
                    q.body.as_deref().map_or("null".into(), quote),
                    q.timeout
                )
            })
            .collect();
        self.storage
            .set(QUEUE_KEY, format!("[{}]", items.join(",")));
        self.storage.commit();
    }

    /// The writes a run before this one left waiting.
    pub(crate) fn load_queue(&mut self) {
        let Some(Value::List(items)) = self
            .storage
            .get(QUEUE_KEY)
            .and_then(|t| twila_vm::json::parse(&t))
        else {
            return;
        };
        let pairs = |v: Option<&Value>| -> Vec<(String, String)> {
            let Some(Value::List(l)) = v else {
                return Vec::new();
            };
            l.iter()
                .filter_map(|p| match p {
                    Value::List(kv) if kv.len() == 2 => {
                        Some((kv[0].as_str()?.to_string(), kv[1].as_str()?.to_string()))
                    }
                    _ => None,
                })
                .collect()
        };
        self.queue = items
            .iter()
            .filter_map(|item| {
                let Value::Map(kv) = item else {
                    return None;
                };
                let get = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
                Some(Queued {
                    method: get("method")?.as_str()?.to_string(),
                    url: get("url")?.as_str()?.to_string(),
                    headers: pairs(get("headers")),
                    client_headers: pairs(get("client")),
                    body: get("body").and_then(Value::as_str).map(String::from),
                    timeout: get("timeout").and_then(Value::as_f64).unwrap_or(15.0),
                    client: None,
                })
            })
            .collect();
    }

    /// Send the oldest queued write, if the phone is online and none is
    /// going already.
    pub(crate) fn replay(&mut self) {
        if self.replaying.is_some() || self.is_offline() || self.queue.is_empty() {
            return;
        }
        let q = &self.queue[0];
        // Its client's headers now, if it's there; else as they were.
        let (headers, client) = match &q.client {
            Some(c) => (q.headers.clone(), Some(c.clone())),
            None => {
                let mut all = q.client_headers.clone();
                for (k, v) in &q.headers {
                    all.retain(|h| !h.0.eq_ignore_ascii_case(k));
                    all.push((k.clone(), v.clone()));
                }
                (all, None)
            }
        };
        let call = Call {
            method: q.method.clone(),
            url: q.url.clone(),
            headers,
            client,
            body: q.body.as_ref().map(|b| b.clone().into_bytes()),
            to: None,
            timeout: q.timeout,
            retries: 0,
            backoff: BACKOFF,
            refreshed: false,
            progress: None,
            heard: 0.0,
            unauthorized: None,
            background: true,
            queue: false,
            replay: true,
            cache_key: None,
            stale_body: None,
            revalidate: None,
        };
        self.next_pending += 1;
        let id = self.next_pending;
        self.calls.insert(id, call);
        self.replaying = Some(id);
        self.try_call(id);
    }

    /// The queued write going now answered.
    fn replayed(&mut self, reply: &HttpReply) {
        self.replaying = None;
        // No answer, or the server is busy: it stays first, for later.
        if retryable(reply.status) {
            self.log
                .push(format!("queued write waits: {}", reply.status));
            if !self.is_offline() {
                let wait = self.replay_backoff;
                self.replay_backoff = (wait * 2.0).min(MAX_REPLAY_BACKOFF);
                self.next_pending += 1;
                let t = self.next_pending;
                self.timers.insert(t, (self.clock() + wait, Timer::Replay));
            }
            return;
        }
        let q = self.queue.remove(0);
        self.save_queue();
        self.replay_backoff = REPLAY_BACKOFF;
        if (200..400).contains(&reply.status) {
            self.log.push(format!(
                "queued {} {} sent: {}",
                q.method, q.url, reply.status
            ));
        } else {
            // The server said no: sending it again won't change that.
            self.log.push(format!(
                "queued {} {} refused: HTTP {}: {}",
                q.method,
                q.url,
                reply.status,
                message(reply.status, &reply.body)
            ));
        }
        self.redraw();
        self.replay();
    }

    /// Calls with no task waiting (a cached answer asked again, a queued
    /// write): the host must keep time while they're out.
    pub(crate) fn background_calls(&self) -> bool {
        self.calls.values().any(|c| c.background)
    }

    /// Such a call is out on the network, with nothing on the clock.
    pub(crate) fn background_calls_out(&self) -> bool {
        self.calls
            .iter()
            .any(|(id, c)| c.background && !self.timers.contains_key(id))
    }

    /// A request is out on the real network (not a mock's, not waiting
    /// on the clock): its answer comes in real time, whatever the clock says.
    pub fn on_network(&self) -> bool {
        self.net.is_some() && self.calls.keys().any(|id| !self.timers.contains_key(id))
    }

    /// No requests get an answer: a test's or the driver's `offline`, or
    /// the phone has no connection.
    pub(crate) fn is_offline(&self) -> bool {
        self.offline || !self.connected
    }

    /// Send call `id` (again): to a mock if one matches, else the network.
    pub(crate) fn try_call(&mut self, id: u64) {
        let Some(call) = self.calls.get(&id) else {
            return;
        };
        let method = call.method.clone();
        let url = call.url.clone();
        let timeout = call.timeout;
        let watched = call.progress.is_some();
        let download = call.to.is_some();
        self.log.push(format!("{method} {url}"));
        if self.is_offline() {
            self.timers.insert(
                id,
                (
                    self.clock() + OFFLINE_DELAY.min(timeout),
                    Timer::Http(HttpReply::failed(OFFLINE)),
                ),
            );
            return;
        }
        let body = call.body.clone();
        // The longest URL wins, and at the same URL a mock that names the
        // request's fields wins over one that doesn't.
        let found = crate::most_specific(
            self.mocks
                .iter()
                .enumerate()
                .filter(|(i, m)| {
                    m.method == method
                        && url.starts_with(&m.url)
                        && m.matches_body(body.as_deref())
                        && m.times
                            .is_none_or(|n| self.mock_used.get(*i).copied().unwrap_or(0) < n)
                })
                .map(|(i, m)| (i, m.url.len() * 2 + usize::from(!m.request.is_empty()))),
        );
        if let Some(i) = found {
            if self.mock_used.len() <= i {
                self.mock_used.resize(i + 1, 0);
            }
            self.mock_used[i] += 1;
            let m = &self.mocks[i];
            let (at, reply) = if m.delay > timeout {
                (timeout, HttpReply::failed(TIMED_OUT))
            } else if m.status == 0 {
                (m.delay, HttpReply::failed(OFFLINE))
            } else {
                (
                    m.delay,
                    HttpReply {
                        status: m.status,
                        headers: m.headers.clone(),
                        body: m.body.clone(),
                    },
                )
            };
            // Uploads and downloads move along as they go.
            if watched && reply.status != 0 {
                for k in 1..4 {
                    self.next_pending += 1;
                    let p = self.next_pending;
                    let f = k as f64 / 4.0;
                    self.timers
                        .insert(p, (self.clock() + at * f, Timer::Progress(id, f)));
                }
            }
            let reply = if download && (200..300).contains(&reply.status) {
                Timer::Saved(reply)
            } else {
                Timer::Http(reply)
            };
            self.timers.insert(id, (self.clock() + at, reply));
            return;
        }
        let headers = self.headers_of(id);
        let call = &self.calls[&id];
        let to = call.to.as_ref().map(|t| match &self.files_dir {
            Some(dir) => dir.join(t),
            None => std::env::temp_dir().join(t),
        });
        let req = HttpRequest {
            method: call.method.clone(),
            url: call.url.clone(),
            headers,
            body: call.body.clone(),
            timeout: Duration::from_secs_f64(call.timeout),
            to,
        };
        if let Some(net) = self.net.as_mut() {
            net.send(id, req);
            return;
        }
        self.timers.insert(
            id,
            (
                self.now,
                Timer::Http(HttpReply::new(
                    503,
                    "no network in this preview: add a mock for this request",
                )),
            ),
        );
    }

    /// The client's headers, then the call's over them.
    fn headers_of(&self, id: u64) -> Vec<(String, String)> {
        let call = &self.calls[&id];
        let mut out: Vec<(String, String)> = vec![("Accept".into(), "application/json".into())];
        let client = call
            .client
            .as_ref()
            .map(|c| pairs(c.borrow().get("headers")))
            .unwrap_or_default();
        for (k, v) in client.into_iter().chain(call.headers.iter().cloned()) {
            out.retain(|h| !h.0.eq_ignore_ascii_case(&k));
            out.push((k, v));
        }
        out
    }

    /// Call `id`'s try answered: retry, refresh, or hand the result on.
    pub(crate) fn answered(&mut self, id: u64, reply: HttpReply) {
        let Some(call) = self.calls.get_mut(&id) else {
            return;
        };
        // Its screen went away: nothing waits for it.
        if !call.background && !self.tasks.contains_key(&id) {
            self.calls.remove(&id);
            return;
        }
        self.log.push(format!("reply {}", reply.status));
        let refresh = call
            .client
            .as_ref()
            .and_then(|c| function(c.borrow().get("refresh")));
        if reply.status == 401 && !call.refreshed && refresh.is_some() {
            call.refreshed = true;
            call.unauthorized = Some(reply);
            self.refresh_auth(id);
            return;
        }
        if retryable(reply.status) && call.retries > 0 {
            call.retries -= 1;
            // The server's own wait, if it says one (in seconds, up to a minute).
            let wait = reply
                .header("retry-after")
                .and_then(|s| s.trim().parse::<f64>().ok())
                .map(|s| s.clamp(0.0, 60.0))
                .unwrap_or(call.backoff);
            call.backoff *= 2.0;
            self.timers.insert(id, (self.clock() + wait, Timer::Retry));
            return;
        }
        let call = self.calls.remove(&id).expect("found above");
        // Sign-in's own requests go back to it (ADR-033).
        if self.auth_answered(id, &reply) {
            return;
        }
        if (200..400).contains(&reply.status)
            && let Some(f) = call.progress.clone()
            && call.heard < 1.0
        {
            self.hear(&f, 1.0);
        }
        if let Some(key) = &call.cache_key
            && (200..300).contains(&reply.status)
        {
            self.keep(key, &reply);
        }
        if call.replay {
            return self.replayed(&reply);
        }
        if call.background {
            // A stale answer asked again: the task that got it runs on
            // again from its `await` if the server's answer differs.
            if !(200..300).contains(&reply.status) || call.stale_body.as_ref() == Some(&reply.body)
            {
                return;
            }
            match call.revalidate {
                Some((fiber, screen)) if self.instances.contains_key(&screen) => {
                    self.next_pending += 1;
                    let again = self.next_pending;
                    self.tasks.insert(
                        again,
                        Task {
                            fiber,
                            screen,
                            refresh: None,
                            then: None,
                            crash: None,
                            watch: None,
                        },
                    );
                    self.complete(again, result(&reply));
                }
                Some(_) => {}
                // Its task hasn't had the stale one yet: it gets this.
                None => {
                    self.early.insert(id, result(&reply));
                }
            }
            return;
        }
        // It couldn't be sent: a `queue: true` write waits for the
        // connection. One that timed out may have arrived, so it fails as
        // usual and the app decides.
        if call.queue && reply.status == 0 && reply.body != TIMED_OUT {
            self.enqueue(Queued {
                method: call.method,
                url: call.url,
                client_headers: call
                    .client
                    .as_ref()
                    .map(|c| pairs(c.borrow().get("headers")))
                    .unwrap_or_default(),
                headers: call.headers,
                body: call.body.map(|b| String::from_utf8_lossy(&b).into_owned()),
                timeout: call.timeout,
                client: call.client,
            });
            return self.complete(id, queued_response());
        }
        self.complete(id, result(&reply));
    }

    /// A mock's download answered: its body goes to the file first.
    pub(crate) fn saved(&mut self, id: u64, reply: HttpReply) {
        if let Some(to) = self.calls.get(&id).and_then(|c| c.to.clone())
            && let Err(m) = self.file("write", &to, reply.body.clone())
        {
            let m = m.to_string();
            return self.answered(id, HttpReply::failed(m));
        }
        self.answered(id, reply);
    }

    /// How far call `id` has got, 0 to 1.
    pub(crate) fn progressed(&mut self, id: u64, fraction: f64) {
        if !self.tasks.contains_key(&id) {
            return;
        }
        let Some(call) = self.calls.get_mut(&id) else {
            return;
        };
        // Steps of 1% at least: a phone can say it hundreds of times a second.
        let fraction = fraction.clamp(0.0, 1.0);
        if fraction < 1.0 && fraction - call.heard < 0.01 {
            return;
        }
        call.heard = fraction;
        if let Some(f) = call.progress.clone() {
            self.hear(&f, fraction);
        }
    }

    fn hear(&mut self, f: &Value, fraction: f64) {
        let vm = self.vm.clone();
        self.guard(|rt| vm.call(f, vec![Value::Float(fraction)], rt));
    }

    /// A 401 on a client with `refresh`: run it (once for all who wait),
    /// then try again.
    fn refresh_auth(&mut self, id: u64) {
        let Some(client) = self.calls.get(&id).and_then(|c| c.client.clone()) else {
            return;
        };
        let key = Rc::as_ptr(&client) as usize;
        if let Some((_, waiting)) = self.refreshing.get_mut(&key) {
            waiting.push(id);
            return;
        }
        self.refreshing.insert(key, (client.clone(), vec![id]));
        let Some(f) = function(client.borrow().get("refresh")) else {
            return;
        };
        // The client's, not a screen's: leaving the screen that hit the 401
        // doesn't stop it for the others waiting.
        let screen = self.app.or_else(|| self.tasks.get(&id).map(|t| t.screen));
        let vm = self.vm.clone();
        match vm.start(&f, Vec::new(), self) {
            Ok(Outcome::Done(v)) => self.refreshed_auth(key, v),
            Ok(Outcome::Waiting(fiber, next)) => {
                if let Some(screen) = screen {
                    self.tasks.insert(
                        next,
                        Task {
                            fiber,
                            screen,
                            refresh: None,
                            then: Some(key),
                            crash: None,
                            watch: None,
                        },
                    );
                }
            }
            Err(c) => {
                self.log.push(format!("crash: {c}"));
                self.report(&c);
                self.crash = Some(c);
                self.dirty = true;
            }
        }
    }

    /// The refresh of client `key` finished with `v`: new headers, or a
    /// failure that the calls waiting on it fail with.
    pub(crate) fn refreshed_auth(&mut self, key: usize, v: Value) {
        let Some((client, waiting)) = self.refreshing.remove(&key) else {
            return;
        };
        let fresh = match &v {
            Value::Map(_) => Some(pairs(Some(&v))),
            _ => None,
        };
        if let Some(fresh) = &fresh {
            let mut headers = pairs(client.borrow().get("headers"));
            for (k, v) in fresh {
                headers.retain(|h| !h.0.eq_ignore_ascii_case(k));
                headers.push((k.clone(), v.clone()));
            }
            let map = headers
                .iter()
                .map(|(k, v)| (Value::str(k), Value::str(v)))
                .collect();
            client.borrow_mut().set("headers", Value::Map(Rc::new(map)));
        }
        for id in waiting {
            match &fresh {
                Some(_) => self.try_call(id),
                None => {
                    let r = self
                        .calls
                        .get_mut(&id)
                        .and_then(|c| c.unauthorized.take())
                        .unwrap_or_else(|| HttpReply::new(401, ""));
                    self.answered(id, r);
                }
            }
        }
    }

    /// A test's `goOffline()` / `goOnline()`, `twila drive offline on`:
    /// the connection goes (or comes back) whatever the phone has.
    pub fn set_offline(&mut self, offline: bool) {
        let was = self.is_offline();
        self.offline = offline;
        self.went(was);
    }

    /// The phone's connection came or went, as its host says (NWPathMonitor,
    /// ConnectivityManager, `navigator.onLine`).
    pub fn set_connected(&mut self, connected: bool) {
        let was = self.is_offline();
        self.connected = connected;
        self.went(was);
    }

    /// Going offline, requests in flight fail as they would on a phone,
    /// new ones get no answer, and sockets drop. Coming back, sockets
    /// connect again and queued writes go. Views that ask draw again.
    fn went(&mut self, was: bool) {
        let offline = self.is_offline();
        if offline == was {
            return;
        }
        self.log
            .push(if offline { "offline" } else { "online" }.into());
        self.redraw();
        if offline {
            self.fail_out();
            self.streams_offline();
        } else {
            self.streams_online();
            self.replay_backoff = REPLAY_BACKOFF;
            self.replay();
        }
        if self.mounted.is_some() {
            self.end_event();
        }
    }

    /// Requests in flight fail, as with no connection.
    fn fail_out(&mut self) {
        let out: Vec<u64> = self
            .calls
            .keys()
            .filter(|id| {
                !matches!(self.timers.get(id), Some((_, Timer::Retry)))
                    && !self.refreshing.values().any(|w| w.1.contains(id))
            })
            .copied()
            .collect();
        for id in out {
            if let Some(net) = self.net.as_mut() {
                net.cancel(id);
            }
            self.timers.insert(
                id,
                (
                    self.clock() + OFFLINE_DELAY,
                    Timer::Http(HttpReply::failed(OFFLINE)),
                ),
            );
        }
        self.timers
            .retain(|_, t| !matches!(t.1, Timer::Progress(..)));
    }

    /// Calls nothing waits for any more (their screen went): stopped.
    pub(crate) fn drop_calls(&mut self) {
        let gone: Vec<u64> = self
            .calls
            .iter()
            .filter(|(id, c)| !c.background && !self.tasks.contains_key(id))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            self.calls.remove(&id);
            self.timers.remove(&id);
            if let Some(net) = self.net.as_mut() {
                net.cancel(id);
            }
            for (_, waiting) in self.refreshing.values_mut() {
                waiting.retain(|w| *w != id);
            }
        }
        self.timers.retain(|_, t| match t.1 {
            Timer::Progress(call, _) => self.calls.contains_key(&call),
            _ => true,
        });
    }

    /// A file's bytes for `upload`: a path in the app's folder, or a full
    /// one (a photo the camera took).
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let full = std::path::Path::new(path);
        if full.is_absolute() {
            return std::fs::read(full).map_err(|e| format!("couldn't read \"{path}\": {e}"));
        }
        self.inside(path)?;
        match &self.files_dir {
            Some(dir) => std::fs::read(dir.join(path)).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!("there's no file \"{path}\""),
                _ => format!("couldn't read \"{path}\": {e}"),
            }),
            None => self
                .mem_files
                .get(path)
                .map(|t| t.as_bytes().to_vec())
                .ok_or_else(|| format!("there's no file \"{path}\"")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::Headless;
    use crate::{MemoryStorage, Mock, Net, NetEvent};

    #[test]
    fn a_failure_says_why_in_words_an_app_can_show() {
        // The server's reason, from its JSON or a line of text.
        assert_eq!(
            message(402, r#"{"error": "insufficient funds"}"#),
            "Insufficient funds"
        );
        assert_eq!(
            message(422, r#"{"error": {"code": 7, "message": "Card declined"}}"#),
            "Card declined"
        );
        assert_eq!(message(400, "Amount too small"), "Amount too small");
        // Never raw JSON, a web page or a status line.
        assert_eq!(
            message(402, r#"{"id":"r-123","total":"GHS 295.00"}"#),
            "The request wasn't accepted."
        );
        assert_eq!(
            message(502, "<html><body>Bad Gateway</body></html>"),
            "The service isn't available right now. Try again in a moment."
        );
        assert_eq!(
            message(500, ""),
            "Something went wrong on the server. Try again in a moment."
        );
        assert_eq!(message(401, ""), "Please sign in again.");
        assert_eq!(message(404, "[1, 2]"), "This couldn't be found.");
    }

    fn mock(method: &str, url: &str, status: i64, body: &str) -> Mock {
        Mock {
            method: method.into(),
            url: url.into(),
            status,
            body: body.into(),
            delay: 0.2,
            ..Mock::default()
        }
    }

    fn run(src: &str, mocks: Vec<Mock>) -> Headless {
        let c = twila_types::check_single(src);
        let errors: Vec<String> = c
            .user_files()
            .flat_map(|(f, _)| c.diagnostics(f))
            .map(|d| d.message.clone())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
        let mut h = Headless::new(m, Box::new(MemoryStorage::default()), mocks);
        h.launch();
        h
    }

    /// An app that shows what one call gave.
    fn calling(call: &str) -> String {
        format!(
            r#"use http
let api = http.client(base: "https://api.example.com/v1", headers: ["Authorization": "Bearer old"], timeout: 3)
app A {{
  state shown = "waiting"
  view {{ Text(shown) }}
  on appear {{
    let res = await {call} catch e {{
      shown = "failed {{e.status}}: {{e.message}}"
      return
    }}
    shown = "got {{res.status}} {{res.text()}}"
  }}
}}"#
        )
    }

    #[test]
    fn the_most_specific_mock_answers_whatever_the_order() {
        // A list's mock written before an item's doesn't answer the item.
        let mut h = run(
            &calling(r#"http.get("https://api.example.com/recipes/2")"#),
            vec![
                mock("GET", "https://api.example.com/recipes", 200, "[1]"),
                mock("GET", "https://api.example.com/recipes/2", 200, "{}"),
            ],
        );
        assert!(h.wait_for("got 200 {}", 2.0), "{}", h.dump());
        assert_eq!(crate::most_specific([(0, 5), (1, 9), (2, 9)]), Some(1));
        assert_eq!(crate::most_specific([]), None);
    }

    #[test]
    fn clients_join_paths_and_send_their_headers_and_the_query() {
        let mut h = run(
            &calling(r#"api.get("/rates", query: ["q": "a b"], headers: ["X-Day": "mon"])"#),
            vec![mock(
                "GET",
                "https://api.example.com/v1/rates?q=a%20b",
                200,
                "[1]",
            )],
        );
        assert!(h.wait_for("got 200 [1]", 2.0), "{}", h.dump());
        assert!(
            h.rt.log
                .iter()
                .any(|l| l == "GET https://api.example.com/v1/rates?q=a%20b"),
            "{:?}",
            h.rt.log
        );
    }

    #[test]
    fn a_full_address_elsewhere_goes_without_the_clients_token() {
        let auth = |h: &Headless| -> Vec<Option<String>> {
            h.rt.calls
                .keys()
                .map(|id| {
                    h.rt.headers_of(*id)
                        .into_iter()
                        .find(|(k, _)| k == "Authorization")
                        .map(|(_, v)| v)
                })
                .collect()
        };
        let mut h = run(
            &calling(r#"api.get("https://cdn.other.example/rates")"#),
            vec![mock("GET", "https://cdn.other.example/rates", 200, "[2]")],
        );
        h.pass(0.0);
        assert_eq!(auth(&h), vec![None]);
        assert!(h.wait_for("got 200 [2]", 2.0), "{}", h.dump());
        let mut h = run(
            &calling(r#"api.get("https://api.example.com/v2/rates")"#),
            vec![mock("GET", "https://api.example.com/v2/rates", 200, "[3]")],
        );
        h.pass(0.0);
        assert_eq!(auth(&h), vec![Some("Bearer old".to_string())]);
    }

    #[test]
    fn a_busy_server_is_tried_again_with_backoff() {
        let mut busy = mock("GET", "https://api.example.com/v1/rates", 503, "");
        busy.times = Some(2);
        let mut h = run(
            &calling(r#"api.get("/rates")"#),
            vec![
                busy,
                mock("GET", "https://api.example.com/v1/rates", 200, "ok"),
            ],
        );
        // 0.2 s, wait 0.5, 0.2 s, wait 1, 0.2 s.
        assert!(!h.wait_for("got", 1.5), "{}", h.dump());
        assert!(h.wait_for("got 200 ok", 1.0), "{}", h.dump());
        let tries = h.rt.log.iter().filter(|l| l.starts_with("GET ")).count();
        assert_eq!(tries, 3, "{:?}", h.rt.log);
    }

    #[test]
    fn posts_are_not_repeated_unless_asked() {
        let busy = mock("POST", "https://api.example.com/v1/pay", 503, "");
        let mut h = run(&calling(r#"api.post("/pay", json: 1)"#), vec![busy.clone()]);
        assert!(h.wait_for("failed 503", 2.0), "{}", h.dump());
        let mut h = run(
            &calling(r#"api.post("/pay", json: 1, retries: 1)"#),
            vec![busy],
        );
        assert!(h.wait_for("failed 503", 5.0), "{}", h.dump());
        assert_eq!(
            h.rt.log.iter().filter(|l| l.starts_with("POST ")).count(),
            2
        );
    }

    #[test]
    fn too_slow_times_out() {
        let mut slow = mock("GET", "https://api.example.com/v1/rates", 200, "late");
        slow.delay = 5.0;
        let mut h = run(&calling(r#"api.get("/rates", retries: 0)"#), vec![slow]);
        assert!(
            h.wait_for("failed 0: The request timed out.", 3.5),
            "{}",
            h.dump()
        );
    }

    #[test]
    fn offline_fails_every_request_until_back_online() {
        let ok = mock("GET", "https://api.example.com/v1/rates", 200, "ok");
        let mut h = run(
            &calling(r#"api.get("/rates", retries: 0)"#),
            vec![ok.clone()],
        );
        assert!(h.wait_for("got 200", 1.0));
        let mut h = Headless::new(
            {
                let c = twila_types::check_single(&calling(r#"api.get("/rates", retries: 0)"#));
                twila_vm::bytecode::compile(twila_mir::lower(&c))
            },
            Box::new(MemoryStorage::default()),
            vec![ok],
        );
        h.rt.set_offline(true);
        h.launch();
        assert!(h.wait_for("failed 0: You're offline", 1.0), "{}", h.dump());
    }

    /// A test's `goOffline()` ends with its app: on a phone each
    /// `launch(...)` restarts the runtime, and the next app starts online.
    #[test]
    fn a_new_launch_starts_online() {
        let ok = mock("GET", "https://api.example.com/v1/rates", 200, "ok");
        let mut h = run(&calling(r#"api.get("/rates", retries: 0)"#), vec![ok]);
        h.rt.set_offline(true);
        let placeholder = Runtime::new(
            twila_vm::bytecode::compile(Default::default()),
            Box::new(MemoryStorage::default()),
        );
        let rt = std::mem::replace(&mut h.rt, placeholder);
        h.rt = rt.restart(Box::new(MemoryStorage::default()), None, "en");
        assert!(h.wait_for("got 200", 1.0), "{}", h.dump());
    }

    #[test]
    fn a_401_refreshes_once_then_goes_again() {
        let src = r#"use http
let api = http.client(base: "https://api.example.com", headers: ["Authorization": "Bearer old"], refresh: renew)
fn renew() async -> Map<String, String> ! HttpError {
  let res = try await http.post("https://auth.example.com/token", json: "r")
  ["Authorization": "Bearer {res.text()}"]
}
app A {
  state shown = "waiting"
  view { Text(shown) }
  on appear {
    let res = await api.get("/me") catch e {
      shown = "failed {e.status}"
      return
    }
    shown = "got {res.text()} with {api.headers["Authorization"] ?? ""}"
  }
}"#;
        let mut expired = mock("GET", "https://api.example.com/me", 401, "");
        expired.times = Some(1);
        let mut h = run(
            src,
            vec![
                expired.clone(),
                mock("POST", "https://auth.example.com/token", 200, "new"),
                mock("GET", "https://api.example.com/me", 200, "ama"),
            ],
        );
        assert!(h.wait_for("got ama with Bearer new", 2.0), "{}", h.dump());
        // The refresh fails: the request fails with the 401.
        let mut h = run(
            src,
            vec![
                expired,
                mock("POST", "https://auth.example.com/token", 400, ""),
            ],
        );
        assert!(h.wait_for("failed 401", 2.0), "{}", h.dump());
    }

    #[test]
    fn uploads_and_downloads_say_how_far_they_have_got() {
        let src = r#"use http
use files
app A {
  state heard: List<Float> = []
  state shown = "waiting"
  view {
    Column {
      Text(shown)
      Text(heard.map { "{it}" }.join())
    }
  }
  on appear {
    await files.write("r.txt", text: "receipt") catch { return }
    let up = await http.upload("https://x.io/up", files: ["receipt": "r.txt"], fields: ["note": "hi"], progress: { p in heard.append(p) }) catch e {
      shown = e.message
      return
    }
    let down = await http.download("https://x.io/f", to: "f.txt") catch e {
      shown = e.message
      return
    }
    let saved = await files.read("f.txt") catch { "" }
    shown = "{up.status} {down.status} {saved}"
  }
}"#;
        let mut h = run(
            src,
            vec![
                mock("POST", "https://x.io/up", 201, ""),
                mock("GET", "https://x.io/f", 200, "file body"),
            ],
        );
        assert!(h.wait_for("201 200 file body", 2.0), "{}", h.dump());
        assert!(h.sees("0.25, 0.5, 0.75, 1"), "{}", h.dump());
    }

    /// A network that only remembers what it's told.
    #[derive(Default)]
    struct Quiet(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

    impl Net for Quiet {
        fn send(&mut self, id: u64, req: crate::HttpRequest) {
            let headers: Vec<String> = req
                .headers
                .iter()
                .map(|h| format!("{}={}", h.0, h.1))
                .collect();
            self.0
                .borrow_mut()
                .push(format!("send {id} {} {}", req.url, headers.join(",")));
        }
        fn poll(&mut self) -> Vec<(u64, NetEvent)> {
            Vec::new()
        }
        fn cancel(&mut self, id: u64) {
            self.0.borrow_mut().push(format!("cancel {id}"));
        }
    }

    #[test]
    fn leaving_the_screen_cancels_its_requests() {
        let src = r#"use http
app A {
  view { Screen(title: "Home") { Button("Open") { go Rates() } } }
}
screen Rates {
  state shown = "loading"
  view { Screen(title: "Rates") { Text(shown) } }
  on appear {
    let res = await http.get("https://api.example.com/rates", headers: ["X-A": "1"]) catch { return }
    shown = res.text()
  }
}"#;
        let c = twila_types::check_single(src);
        let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
        let mut h = Headless::new(m, Box::new(MemoryStorage::default()), Vec::new());
        let net = Quiet::default();
        let seen = net.0.clone();
        h.rt.set_net(Box::new(net));
        h.launch();
        h.tap("Open").unwrap();
        h.rt.advance(0.1);
        assert!(
            seen.borrow()[0]
                .contains("https://api.example.com/rates Accept=application/json,X-A=1"),
            "{:?}",
            seen.borrow()
        );
        h.back().unwrap();
        assert!(
            seen.borrow().iter().any(|l| l.starts_with("cancel ")),
            "{:?}",
            seen.borrow()
        );
        assert!(h.rt.calls.is_empty());
    }

    const RATES: &str = r#"use http
app A {
  state shown = "waiting"
  state runs = 0
  view { Button("Open") { go Rates() } }
}
screen Rates {
  state shown = "waiting"
  view { Text(shown) }
  on appear {
    let res = await http.get("https://api.example.com/rates", cache: 60) catch e {
      shown = "failed {e.status}"
      return
    }
    app.runs += 1
    shown = "{res.text()} {res.cached} run {app.runs}"
  }
}"#;

    #[test]
    fn a_cached_answer_comes_at_once_then_fresh_when_it_differs() {
        let mut first = mock("GET", "https://api.example.com/rates", 200, "11.75");
        first.times = Some(1);
        let mut h = run(
            RATES,
            vec![
                first,
                mock("GET", "https://api.example.com/rates", 200, "11.80"),
            ],
        );
        h.tap("Open").unwrap();
        assert!(h.wait_for("11.75 false run 1", 1.0), "{}", h.dump());
        // Within a minute: from the cache, no request.
        h.back().unwrap();
        h.tap("Open").unwrap();
        h.pass(0.0);
        assert!(h.sees("11.75 true run 2"), "{}", h.dump());
        let asked = |h: &Headless| h.rt.log.iter().filter(|l| l.starts_with("GET ")).count();
        assert_eq!(asked(&h), 1);
        // Stale: at once, then again with the server's new answer.
        h.back().unwrap();
        h.rt.skipped += 61.0;
        h.tap("Open").unwrap();
        h.pass(0.0);
        assert!(h.sees("11.75 true run 3"), "{}", h.dump());
        assert!(h.wait_for("11.80 false run 4", 1.0), "{}", h.dump());
        assert_eq!(asked(&h), 2);
        // Offline, the kept answer comes, and nothing runs twice.
        h.back().unwrap();
        h.rt.skipped += 61.0;
        h.rt.set_offline(true);
        h.tap("Open").unwrap();
        h.pass(2.0);
        assert!(h.sees("11.80 true run 5"), "{}", h.dump());
    }

    const PAY: &str = r#"use http
let api = http.client(base: "https://api.example.com", headers: ["Authorization": "Bearer t"])
app A {
  state shown = "waiting"
  view {
    Column {
      Text(shown)
      Text("{http.queued()} waiting")
      Text(if device.online() { "Online" } else { "Offline" })
      Button("Pay") {
        let res = await api.post("/pay", json: 5, queue: true) catch e {
          shown = "failed {e.status}"
          return
        }
        shown = if res.queued { "queued" } else { "sent {res.status}" }
      }
    }
  }
}"#;

    #[test]
    fn writes_made_offline_go_in_order_when_back_online() {
        let mut h = run(
            &PAY.replace("app A {", "use device\napp A {"),
            vec![mock("POST", "https://api.example.com/pay", 201, "")],
        );
        h.tap("Pay").unwrap();
        assert!(h.wait_for("sent 201", 1.0), "{}", h.dump());
        h.rt.set_offline(true);
        h.sync();
        assert!(h.sees("Offline"), "{}", h.dump());
        h.tap("Pay").unwrap();
        h.pass(0.0);
        assert!(h.sees("queued"), "{}", h.dump());
        h.tap("Pay").unwrap();
        h.pass(0.0);
        assert!(h.sees("2 waiting"), "{}", h.dump());
        h.rt.set_offline(false);
        assert!(h.wait_for("0 waiting", 2.0), "{}", h.dump());
        let sent: Vec<&String> = h.rt.log.iter().filter(|l| l.contains(" sent: ")).collect();
        assert_eq!(sent.len(), 2, "{:?}", h.rt.log);
        assert!(h.sees("Online"));
    }

    #[test]
    fn queued_writes_survive_a_restart() {
        let src = PAY.replace("app A {", "use device\napp A {");
        let mut h = run(
            &src,
            vec![mock("POST", "https://api.example.com/pay", 201, "")],
        );
        h.rt.set_offline(true);
        h.tap("Pay").unwrap();
        h.pass(0.0);
        assert!(h.sees("1 waiting"), "{}", h.dump());
        let kept = h.rt.storage_snapshot();
        let c = twila_types::check_single(&src);
        let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
        let mut h = Headless::new(
            m,
            Box::new(kept),
            vec![mock("POST", "https://api.example.com/pay", 201, "")],
        );
        h.launch();
        assert!(h.sees("1 waiting") || h.sees("0 waiting"), "{}", h.dump());
        assert!(h.wait_for("0 waiting", 2.0), "{}", h.dump());
        assert!(
            h.rt.log
                .iter()
                .any(|l| l == "queued POST https://api.example.com/pay sent: 201"),
            "{:?}",
            h.rt.log
        );
    }

    #[test]
    fn a_queued_write_the_server_refuses_is_dropped_and_the_next_goes() {
        let mut refused = mock("POST", "https://api.example.com/pay", 422, "declined");
        refused.times = Some(1);
        let mut h = run(
            &PAY.replace("app A {", "use device\napp A {"),
            vec![
                refused,
                mock("POST", "https://api.example.com/pay", 201, ""),
            ],
        );
        h.rt.set_offline(true);
        h.tap("Pay").unwrap();
        h.tap("Pay").unwrap();
        h.pass(0.0);
        h.rt.set_offline(false);
        assert!(h.wait_for("0 waiting", 2.0), "{}", h.dump());
        assert!(
            h.rt.log
                .iter()
                .any(|l| l.ends_with("refused: HTTP 422: Declined")),
            "{:?}",
            h.rt.log
        );
        assert!(
            h.rt.log.iter().any(|l| l.ends_with("sent: 201")),
            "{:?}",
            h.rt.log
        );
    }

    #[test]
    fn queries_are_escaped_and_joined() {
        let q = vec![
            ("q".to_string(), "rice & beans".to_string()),
            ("n".to_string(), "2".to_string()),
        ];
        assert_eq!(
            with_query("https://a.io/s", &q),
            "https://a.io/s?q=rice%20%26%20beans&n=2"
        );
        assert_eq!(
            with_query("https://a.io/s?x=1", &q[1..]),
            "https://a.io/s?x=1&n=2"
        );
        assert_eq!(with_query("https://a.io/s", &[]), "https://a.io/s");
    }

    #[test]
    fn a_clients_headers_stay_on_its_server() {
        assert!(same_origin("https://a.io/v1", "https://a.io/v1/rates"));
        assert!(same_origin("https://A.io:443/v1", "https://a.io/other?x=1"));
        assert!(same_origin("", "https://b.io/x"));
        assert!(!same_origin("https://a.io", "https://b.io/x"));
        assert!(!same_origin("https://a.io", "http://a.io/x"));
        assert!(!same_origin("https://a.io", "https://a.io.evil.com/x"));
        assert!(!same_origin("https://a.io", "https://a.io@evil.com/x"));
        assert!(!same_origin("https://a.io:8443", "https://a.io/x"));
    }

    #[test]
    fn paths_join_the_base() {
        assert_eq!(join("https://a.io/v1/", "/rates"), "https://a.io/v1/rates");
        assert_eq!(join("https://a.io", "rates"), "https://a.io/rates");
        assert_eq!(join("https://a.io", "https://b.io/x"), "https://b.io/x");
    }

    #[test]
    fn multipart_has_fields_then_files() {
        let (b, body) = multipart(
            &[("note".into(), "lunch".into())],
            &[("photo".into(), "/tmp/r.jpg".into(), vec![1, 2, 3])],
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.starts_with(&format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\nlunch\r\n"
        )));
        assert!(
            text.contains("name=\"photo\"; filename=\"r.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n")
        );
        assert!(text.ends_with(&format!("--{b}--\r\n")));
    }
}
