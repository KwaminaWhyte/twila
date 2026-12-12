//! Sockets and server-sent events: `http.socket(url, receive:)` and
//! `http.events(url, receive:)`. A [`Stream`] is one connection the app
//! keeps open; each try to connect is a *wire*, with its own id, so what an
//! old wire says after it was dropped is ignored. Connecting again after a
//! drop (0.5 s, doubling to 30 s) and when the phone is back online runs on
//! the runtime's clock, so mocks and tests see what a phone does.

use std::cell::RefCell;
use std::rc::Rc;

use twila_vm::{Crash, Object, Value};

use crate::net::{OFFLINE, StreamEvent, StreamRequest};
use crate::{InstanceId, Runtime, Timer};

/// The first wait before connecting again, in seconds; it doubles.
const BACKOFF: f64 = 0.5;
/// The longest wait between tries.
const MAX_BACKOFF: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Status {
    Connecting,
    Open,
    Closed,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::Connecting => "connecting",
            Status::Open => "open",
            Status::Closed => "closed",
        }
    }
}

/// What a stream's timer does when it fires.
#[derive(Debug)]
pub(crate) enum Step {
    /// A mock accepted the connection.
    Open,
    /// A mock sends its message `k`.
    Message(usize),
    /// It couldn't connect: why.
    Failed(String),
    /// Time to try again.
    Reconnect,
}

pub(crate) struct Stream {
    socket: bool,
    url: String,
    headers: Vec<(String, String)>,
    /// `api.events(...)`: its headers go under the stream's at each try,
    /// so a refreshed token is used.
    client: Option<Rc<RefCell<Object>>>,
    /// The `Socket` or `EventStream` the app holds.
    object: Rc<RefCell<Object>>,
    receive: Option<Value>,
    /// The screen that opened it: it closes when that screen goes.
    owner: InstanceId,
    status: Status,
    /// The try in progress or open, if any.
    wire: Option<u64>,
    backoff: f64,
    /// An event stream's last event id, sent when it connects again.
    last_id: Option<String>,
    /// A socket's messages sent while it wasn't open: they go when it is.
    outbox: Vec<String>,
    /// The mock answering it, and how many of its messages it has sent.
    mock: Option<usize>,
    sent: usize,
    /// "Nothing can connect here" was said once already.
    warned: bool,
}

fn headers_of(v: Option<&Value>) -> Vec<(String, String)> {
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

impl Runtime {
    /// `http.socket(url, headers:, receive:)` and `http.events(...)`, or a
    /// client's `events` (`client` its object).
    pub(crate) fn open_stream(
        &mut self,
        socket: bool,
        client: Option<Rc<RefCell<Object>>>,
        args: &[Value],
    ) -> Value {
        let mut url = args
            .first()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if let Some(base) = client
            .as_ref()
            .and_then(|c| c.borrow().get("base").cloned())
            .as_ref()
            .and_then(Value::as_str)
        {
            url = crate::http::join(base, &url);
        }
        // A client's headers go to its own server only (ADR-049).
        let client = client.filter(|c| {
            let base = c.borrow().get("base").cloned();
            crate::http::same_origin(base.as_ref().and_then(Value::as_str).unwrap_or(""), &url)
        });
        if let Some((from, to)) = self.rewrites.iter().find(|r| url.starts_with(&r.0)) {
            url = format!("{to}{}", &url[from.len()..]);
        }
        let receive = match args.get(2) {
            None | Some(Value::Missing | Value::None | Value::Unit) => None,
            Some(f) => Some(f.clone()),
        };
        self.next_pending += 1;
        let id = self.next_pending;
        let Value::Object(object) = Object::value(
            if socket { "Socket" } else { "EventStream" },
            vec![
                ("url", Value::str(&url)),
                ("status", self.connection(Status::Connecting)),
                ("stream", Value::Int(id as i64)),
            ],
        ) else {
            unreachable!("Object::value makes an object")
        };
        let owner = self
            .acting
            .or_else(|| self.screens.last().copied())
            .or(self.app)
            .unwrap_or(InstanceId(0));
        self.streams.insert(
            id,
            Stream {
                socket,
                url,
                headers: headers_of(args.get(1)),
                client,
                object: object.clone(),
                receive,
                owner,
                status: Status::Connecting,
                wire: None,
                backoff: BACKOFF,
                last_id: None,
                outbox: Vec::new(),
                mock: None,
                sent: 0,
                warned: false,
            },
        );
        self.connect(id);
        Value::Object(object)
    }

    /// A `Connection` case, as the app's code compares it.
    fn connection(&self, s: Status) -> Value {
        let program = &self.vm.module.program;
        match program.types.iter().position(|t| t.name == "Connection") {
            Some(t) => match program.types[t]
                .cases
                .iter()
                .position(|c| c.name == s.name())
            {
                Some(k) => Value::Case(
                    twila_vm::mir::TypeId(t as u32),
                    k as u32,
                    Rc::new(Vec::new()),
                ),
                None => Value::Token(s.name().into()),
            },
            None => Value::Token(s.name().into()),
        }
    }

    fn set_status(&mut self, id: u64, s: Status) {
        let Some(st) = self.streams.get_mut(&id) else {
            return;
        };
        if st.status == s {
            return;
        }
        st.status = s;
        let object = st.object.clone();
        let v = self.connection(s);
        object.borrow_mut().set("status", v);
        self.redraw();
    }

    /// Views that ask (`status`, `device.online()`, `http.queued()`) draw
    /// again.
    pub(crate) fn redraw(&mut self) {
        crate::invalidate(&mut self.instances);
        self.full = true;
        self.dirty = true;
    }

    /// Try to connect stream `id` (again).
    fn connect(&mut self, id: u64) {
        let offline = self.is_offline();
        let Some(st) = self.streams.get_mut(&id) else {
            return;
        };
        if st.status == Status::Closed || st.wire.is_some() {
            return;
        }
        // Offline it waits: coming back online connects it.
        if offline {
            return;
        }
        self.next_pending += 1;
        let wire = self.next_pending;
        let st = self.streams.get_mut(&id).expect("found above");
        st.wire = Some(wire);
        self.wires.insert(wire, id);
        let method = if st.socket { "SOCKET" } else { "EVENTS" };
        let url = st.url.clone();
        self.log.push(format!("{method} {url}"));
        let found = crate::most_specific(
            self.mocks
                .iter()
                .enumerate()
                .filter(|(_, m)| m.method == method && url.starts_with(&m.url))
                .map(|(i, m)| (i, m.url.len())),
        );
        if let Some(i) = found {
            let m = &self.mocks[i];
            let step = if m.status == 0 {
                Step::Failed(OFFLINE.into())
            } else {
                Step::Open
            };
            let at = self.clock() + m.delay;
            if let Some(st) = self.streams.get_mut(&id) {
                st.mock = Some(i);
            }
            self.stream_timer(at, wire, step);
            return;
        }
        let mut headers: Vec<(String, String)> = Vec::new();
        let st = &self.streams[&id];
        let client = st
            .client
            .as_ref()
            .map(|c| headers_of(c.borrow().get("headers")))
            .unwrap_or_default();
        for (k, v) in client.into_iter().chain(st.headers.iter().cloned()) {
            headers.retain(|h: &(String, String)| !h.0.eq_ignore_ascii_case(&k));
            headers.push((k, v));
        }
        if !st.socket {
            headers.push(("Accept".into(), "text/event-stream".into()));
            if let Some(last) = &st.last_id {
                headers.push(("Last-Event-ID".into(), last.clone()));
            }
        }
        let req = StreamRequest {
            socket: st.socket,
            url: url.clone(),
            headers,
        };
        let opened = self.net.as_mut().is_some_and(|n| n.open(wire, req));
        if !opened {
            // Nothing here can connect: no use trying again.
            self.wires.remove(&wire);
            if let Some(st) = self.streams.get_mut(&id) {
                st.wire = None;
                if !st.warned {
                    st.warned = true;
                    self.log.push(format!(
                        "no network in this preview: add a mock for {url} ({{\"{}\": \"{url}\"}})",
                        if method == "SOCKET" {
                            "socket"
                        } else {
                            "events"
                        }
                    ));
                }
            }
        }
    }

    fn stream_timer(&mut self, at: f64, wire: u64, step: Step) {
        self.next_pending += 1;
        let t = self.next_pending;
        self.timers.insert(t, (at, Timer::Stream(wire, step)));
    }

    /// A stream's timer fired (a mock, or the wait before trying again).
    pub(crate) fn stream_step(&mut self, wire: u64, step: Step) {
        match step {
            Step::Reconnect => {
                // `wire` is the stream's id here: it has no wire while waiting.
                self.connect(wire);
            }
            Step::Open => self.on_stream(wire, StreamEvent::Opened),
            Step::Failed(why) => self.on_stream(wire, StreamEvent::Closed(why)),
            Step::Message(k) => {
                let Some(id) = self.wires.get(&wire).copied() else {
                    return;
                };
                let Some(m) = self
                    .streams
                    .get(&id)
                    .and_then(|s| s.mock)
                    .and_then(|i| self.mocks.get(i))
                    .and_then(|m| m.messages.get(k))
                    .cloned()
                else {
                    return;
                };
                if let Some(st) = self.streams.get_mut(&id) {
                    st.sent = st.sent.max(k + 1);
                }
                self.on_stream(
                    wire,
                    StreamEvent::Message {
                        event: m.event,
                        data: m.body,
                        id: None,
                    },
                );
            }
        }
    }

    /// What a socket or event stream said (a host, on the main thread):
    /// `wire` is the id [`Net::open`](crate::Net::open) was given.
    pub fn stream_event(&mut self, wire: u64, e: StreamEvent) {
        self.on_stream(wire, e);
        self.end_event();
    }

    fn on_stream(&mut self, wire: u64, e: StreamEvent) {
        let Some(id) = self.wires.get(&wire).copied() else {
            return;
        };
        match e {
            StreamEvent::Opened => {
                let Some(st) = self.streams.get_mut(&id) else {
                    return;
                };
                st.backoff = BACKOFF;
                let outbox = std::mem::take(&mut st.outbox);
                let url = st.url.clone();
                // A mock sends what it hasn't yet, spaced as it says.
                let mut at = self.now + self.late;
                let mut steps = Vec::new();
                if let Some(m) = st.mock.and_then(|i| self.mocks.get(i)) {
                    for (k, msg) in m.messages.iter().enumerate().skip(st.sent) {
                        at += msg.delay.max(0.0);
                        steps.push((at, k));
                    }
                }
                for (at, k) in steps {
                    self.stream_timer(at, wire, Step::Message(k));
                }
                self.log.push(format!("open {url}"));
                self.set_status(id, Status::Open);
                for text in outbox {
                    self.send_on(id, text);
                }
            }
            StreamEvent::Message {
                event,
                data,
                id: event_id,
            } => {
                let Some(st) = self.streams.get_mut(&id) else {
                    return;
                };
                if event_id.is_some() {
                    st.last_id = event_id;
                }
                let Some(f) = st.receive.clone() else {
                    return;
                };
                let message = Object::value(
                    "Message",
                    vec![("event", Value::str(&event)), ("body", Value::str(&data))],
                );
                let owner = st.owner;
                let before = self.acting.replace(owner);
                let vm = self.vm.clone();
                self.guard(|rt| vm.call(&f, vec![message], rt));
                self.acting = before;
            }
            StreamEvent::Closed(why) => {
                self.wires.remove(&wire);
                let offline = self.is_offline();
                let Some(st) = self.streams.get_mut(&id) else {
                    return;
                };
                if st.wire != Some(wire) {
                    return;
                }
                st.wire = None;
                let wait = st.backoff;
                st.backoff = (st.backoff * 2.0).min(MAX_BACKOFF);
                let url = st.url.clone();
                self.log.push(format!("closed {url}: {why}"));
                self.set_status(id, Status::Connecting);
                // Offline, coming back connects it; else after the wait.
                if !offline {
                    self.next_pending += 1;
                    let t = self.next_pending;
                    self.timers
                        .insert(t, (self.clock() + wait, Timer::Stream(id, Step::Reconnect)));
                }
            }
        }
    }

    /// `socket.send(text)`, `close()`.
    pub(crate) fn stream_method(
        &mut self,
        object: &Rc<RefCell<Object>>,
        name: &str,
        args: &[Value],
    ) -> twila_vm::Result<Value> {
        let id = object
            .borrow()
            .get("stream")
            .and_then(Value::as_int)
            .unwrap_or(0) as u64;
        match name {
            "send" => {
                let text = match args.first() {
                    Some(Value::Str(s)) => s.to_string(),
                    Some(v) => v.to_string(),
                    None => String::new(),
                };
                match self.streams.get_mut(&id) {
                    Some(st) if st.status == Status::Open => self.send_on(id, text),
                    Some(st) => st.outbox.push(text),
                    None => self.log.push("send on a closed socket".into()),
                }
                Ok(Value::Unit)
            }
            "close" => {
                self.close_stream(id);
                Ok(Value::Unit)
            }
            _ => Err(Crash::new(format!("a socket has no `{name}`"))),
        }
    }

    fn send_on(&mut self, id: u64, text: String) {
        let Some(st) = self.streams.get(&id) else {
            return;
        };
        let (url, wire, mocked) = (st.url.clone(), st.wire, st.mock.is_some());
        self.log.push(format!("send {url} {text}"));
        if let (Some(wire), false) = (wire, mocked)
            && let Some(net) = self.net.as_mut()
        {
            net.send_text(wire, &text);
        }
    }

    /// Stream `id` closes for good (the app's `close()`, or its screen went).
    pub(crate) fn close_stream(&mut self, id: u64) {
        self.set_status(id, Status::Closed);
        let Some(st) = self.streams.remove(&id) else {
            return;
        };
        if let Some(wire) = st.wire {
            self.wires.remove(&wire);
            if let Some(net) = self.net.as_mut() {
                net.close(wire);
            }
        }
    }

    /// Streams whose screen went close with it.
    pub(crate) fn drop_streams(&mut self) {
        let gone: Vec<u64> = self
            .streams
            .iter()
            .filter(|(_, s)| !self.instances.contains_key(&s.owner))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            self.close_stream(id);
        }
    }

    /// Every stream, closed: the runtime is being replaced.
    pub(crate) fn close_streams(&mut self) {
        let all: Vec<u64> = self.streams.keys().copied().collect();
        for id in all {
            self.close_stream(id);
        }
    }

    /// The connection went: streams drop, and wait to connect again.
    pub(crate) fn streams_offline(&mut self) {
        let ids: Vec<u64> = self.streams.keys().copied().collect();
        for id in ids {
            if let Some(wire) = self.streams.get_mut(&id).and_then(|s| s.wire.take()) {
                self.wires.remove(&wire);
                if let Some(net) = self.net.as_mut() {
                    net.close(wire);
                }
            }
            self.set_status(id, Status::Connecting);
        }
        // Tries waiting to connect again wait for the connection instead.
        self.timers
            .retain(|_, t| !matches!(t.1, Timer::Stream(_, Step::Reconnect)));
    }

    /// The connection is back: streams connect again at once.
    pub(crate) fn streams_online(&mut self) {
        self.timers
            .retain(|_, t| !matches!(t.1, Timer::Stream(_, Step::Reconnect)));
        let ids: Vec<u64> = self.streams.keys().copied().collect();
        for id in ids {
            if let Some(st) = self.streams.get_mut(&id) {
                st.backoff = BACKOFF;
            }
            self.connect(id);
        }
    }

    /// A test's `app.receive(text, from:, event:)`: the server sends `text`
    /// on each open stream whose address starts with `from`.
    pub fn receive(&mut self, text: &str, from: &str, event: &str) -> Result<(), String> {
        let wires: Vec<u64> = self
            .streams
            .values()
            .filter(|s| s.status == Status::Open && s.url.starts_with(from))
            .filter_map(|s| s.wire)
            .collect();
        if wires.is_empty() {
            let open: Vec<String> = self.streams.values().map(|s| s.url.clone()).collect();
            return Err(if open.is_empty() {
                format!("no socket or event stream is open to \"{from}\"")
            } else {
                format!(
                    "no socket or event stream is open to \"{from}\" (open: {})",
                    open.join(", ")
                )
            });
        }
        let event = if event.is_empty() { "message" } else { event };
        for wire in wires {
            self.on_stream(
                wire,
                StreamEvent::Message {
                    event: event.to_string(),
                    data: text.to_string(),
                    id: None,
                },
            );
        }
        self.end_event();
        Ok(())
    }

    /// A stream is waiting on a timer (a mock's next message, the wait
    /// before connecting again): the host must keep time.
    pub(crate) fn streams_waiting(&self) -> bool {
        self.timers
            .values()
            .any(|t| matches!(t.1, Timer::Stream(..)))
    }
}

#[cfg(test)]
mod tests {
    use crate::headless::Headless;
    use crate::{MemoryStorage, Mock, MockMessage};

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

    fn stream(method: &str, url: &str, messages: &[(&str, &str, f64)]) -> Mock {
        Mock {
            method: method.into(),
            url: url.into(),
            status: 101,
            delay: 0.2,
            messages: messages
                .iter()
                .map(|(event, body, delay)| MockMessage {
                    delay: *delay,
                    event: event.to_string(),
                    body: body.to_string(),
                })
                .collect(),
            ..Mock::default()
        }
    }

    const CHAT: &str = r#"use http
app A {
  view { Screen(title: "Home") { Button("Chat") { go Chat() } } }
}
screen Chat {
  state heard: List<String> = []
  state socket: Socket? = none
  view {
    Screen(title: "Chat") {
      Text(if socket?.status == .open { "Live" } else { "Connecting" })
      Text("Heard {heard.join()}")
      Button("Say hi") { socket?.send("hi") }
    }
  }
  on appear {
    socket = http.socket("wss://chat.example.com/room", receive: { m in heard.append(m.text()) })
  }
}"#;

    /// Like Ridge's Home: a tab's page asks a function for its stream's
    /// status, and the host only moves the clock (as `twila dev` does).
    #[test]
    fn a_tab_page_shows_its_stream_opening() {
        let src = r#"use http
app A {
  view { Tabs { Tab("Home", icon: "house") { Home() } } }
}
component Home {
  state live: EventStream? = none
  on appear {
    live = http.events("https://api.example.com/live", receive: { m in })
  }
  fn label() -> String {
    if live?.status == .open { "Live" } else { "Connecting" }
  }
  view { Screen(title: "Home") { Text(label()) } }
}"#;
        let mut h = run(
            src,
            vec![stream("EVENTS", "https://api.example.com/live", &[])],
        );
        // The page's `on appear` ran with the launch: the stream is asked
        // for, so the host has something to wake for.
        assert!(
            h.rt.log
                .iter()
                .any(|l| l == "EVENTS https://api.example.com/live"),
            "{:?}",
            h.rt.log
        );
        assert!(h.rt.wake_in().is_some());
        assert!(h.sees("Connecting"), "{}", h.dump());
        for _ in 0..10 {
            h.rt.advance(0.05);
            h.sync();
        }
        assert!(h.sees("Live"), "{}\n{:?}", h.dump(), h.rt.log);
    }

    #[test]
    fn a_socket_hears_its_mock_and_sends() {
        let mut h = run(
            CHAT,
            vec![stream(
                "SOCKET",
                "wss://chat.example.com",
                &[("message", "hello", 1.0), ("message", "there", 1.0)],
            )],
        );
        h.tap("Chat").unwrap();
        assert!(h.sees("Connecting"), "{}", h.dump());
        assert!(h.wait_for("Live", 1.0), "{}", h.dump());
        assert!(h.wait_for("Heard hello", 1.5), "{}", h.dump());
        assert!(h.wait_for("Heard hello, there", 1.5), "{}", h.dump());
        h.tap("Say hi").unwrap();
        assert!(
            h.rt.log
                .iter()
                .any(|l| l == "send wss://chat.example.com/room hi"),
            "{:?}",
            h.rt.log
        );
        h.rt.receive("from a test", "wss://chat.example.com", "")
            .unwrap();
        h.sync();
        assert!(h.sees("Heard hello, there, from a test"), "{}", h.dump());
        // It closes with its screen.
        h.back().unwrap();
        assert!(h.rt.streams.is_empty());
        assert!(h.rt.receive("late", "wss://chat.example.com", "").is_err());
    }

    #[test]
    fn offline_drops_the_socket_and_back_online_it_connects_again() {
        let mut h = run(
            CHAT,
            vec![stream(
                "SOCKET",
                "wss://chat.example.com",
                &[("message", "one", 0.5), ("message", "two", 5.0)],
            )],
        );
        h.tap("Chat").unwrap();
        assert!(h.wait_for("Heard one", 2.0), "{}", h.dump());
        h.rt.set_offline(true);
        h.sync();
        assert!(h.sees("Connecting"), "{}", h.dump());
        // Offline, nothing comes and nothing tries.
        h.pass(10.0);
        assert!(h.sees("Heard one"), "{}", h.dump());
        assert!(!h.sees("two"), "{}", h.dump());
        // A message sent while it's down goes once it's open again.
        h.tap("Say hi").unwrap();
        h.rt.set_offline(false);
        assert!(h.wait_for("Live", 1.0), "{}", h.dump());
        assert!(
            h.rt.log.iter().any(|l| l.ends_with(" hi")),
            "{:?}",
            h.rt.log
        );
        // The mock carries on where it was: "one" isn't sent twice.
        assert!(h.wait_for("Heard one, two", 6.0), "{}", h.dump());
    }

    #[test]
    fn a_dropped_stream_tries_again_with_backoff() {
        let src = r#"use http
app A {
  state shown = "none"
  state live: EventStream? = none
  view { Text("{live?.status == .open} {shown}") }
  on appear {
    live = http.events("https://api.example.com/live", receive: { m in shown = "{m.event}: {m.text()}" })
  }
}"#;
        let mut down = stream("EVENTS", "https://api.example.com/live", &[]);
        down.status = 0;
        let mut h = run(src, vec![down]);
        // 0.2 s to fail, wait 0.5, 0.2 s, wait 1, 0.2 s, wait 2...
        h.pass(3.0);
        let tries = h.rt.log.iter().filter(|l| l.starts_with("EVENTS ")).count();
        assert_eq!(tries, 3, "{:?}", h.rt.log);
        h.rt.mocks[0].status = 101;
        h.rt.mocks[0].messages = vec![MockMessage {
            delay: 0.1,
            event: "balance".into(),
            body: "120".into(),
        }];
        assert!(h.wait_for("true balance: 120", 4.0), "{}", h.dump());
    }

    /// A stream can be the state itself: it opens when the screen first
    /// shows it, and after a reload it opens again from its declaration.
    #[test]
    fn a_stream_declared_as_state_opens_again_after_a_reload() {
        let src = r#"use http
app A {
  state shown = "nothing"
  state live = http.events("https://api.example.com/live", receive: { m in shown = m.text() })
  view { Text("{live.status == .open} {shown}") }
}"#;
        let mut h = run(
            src,
            vec![stream(
                "EVENTS",
                "https://api.example.com/live",
                &[("message", "hi", 0.5)],
            )],
        );
        assert!(h.wait_for("true hi", 2.0), "{}", h.dump());
        let c = twila_types::check_single(&src.replace("{shown}", "now {shown}"));
        h.reload(twila_vm::bytecode::compile(twila_mir::lower(&c)));
        assert!(h.wait_for("true now hi", 2.0), "{}", h.dump());
        let opened = h.rt.log.iter().filter(|l| l.starts_with("EVENTS ")).count();
        assert_eq!(opened, 2, "{:?}", h.rt.log);
        assert_eq!(h.rt.streams.len(), 1);
    }

    #[test]
    fn without_a_mock_or_network_it_says_so_once_and_waits() {
        let mut h = run(CHAT, Vec::new());
        h.tap("Chat").unwrap();
        h.pass(60.0);
        assert!(h.sees("Connecting"));
        let said = h.rt.log.iter().filter(|l| l.contains("add a mock")).count();
        assert_eq!(said, 1, "{:?}", h.rt.log);
        assert!(!h.rt.busy());
    }
}
