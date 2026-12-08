//! Push notifications and background refresh (ADR-034): what the phone
//! wakes the app for. The app's `on pushToken(token)` hears the phone's
//! push token (APNs on iOS, FCM on Android), `on push(message)` a message
//! that came while the app was open, and `on backgroundRefresh` runs when
//! the phone gives the app a moment in the background. A tapped
//! notification's `link` opens through `on open(link)`, as any link does.
//!
//! The phone speaks through [`Runtime::device_event`]; the runtime asks it
//! for a token and for refreshes at launch, and says when a refresh ends,
//! as native calls (`push.register`, `background.schedule`,
//! `background.done`). Tests stand in for the phone: a launch gets
//! [`TEST_TOKEN`], and `app.push(...)` and `app.backgroundRefresh()` play
//! the rest.

use std::collections::HashSet;
use std::rc::Rc;

use twila_vm::{Object, Outcome, Value};

use crate::{Runtime, Task, link};

/// A handler the phone woke the app for, running: what it is
/// (`refresh`, `region`), the tasks it waits on, and whether it crashed.
pub(crate) struct Woken {
    what: &'static str,
    waiting: HashSet<u64>,
    ok: bool,
}

/// The push token a test's app gets, in place of the phone's.
pub const TEST_TOKEN: &str = "twila-test-push-token";

/// A push message as the phone gives it: `{"title": ..., "body": ...,
/// "data": {"link": "ridge://receipt/77", ...}}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Push {
    pub title: String,
    pub body: String,
    pub data: Vec<(String, String)>,
}

impl Push {
    /// From the phone's JSON. Data values that aren't text come as their
    /// JSON (`2` as `"2"`).
    pub fn parse(json: &str) -> Result<Push, String> {
        let Some(Value::Map(kv)) = twila_vm::json::parse(json) else {
            return Err(format!("a push message is a JSON object: {json}"));
        };
        let field = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
        let text = |k: &str| {
            field(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let data = match field("data") {
            Some(Value::Map(d)) => d
                .iter()
                .filter_map(|(k, v)| {
                    let k = k.as_str()?.to_string();
                    let v = match v {
                        Value::Str(_) => v.as_str().unwrap_or_default().to_string(),
                        Value::Int(n) => n.to_string(),
                        Value::Float(f) => f.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => return None,
                    };
                    Some((k, v))
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(Push {
            title: text("title"),
            body: text("body"),
            data,
        })
    }

    /// A test's `app.push(title, body:, data:)`, from the call's arguments
    /// (the app first).
    pub(crate) fn from_test(args: &[Value]) -> Push {
        let text = |i: usize| {
            args.get(i)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let data = match args.get(3) {
            Some(Value::Map(m)) => m
                .iter()
                .filter_map(|(k, v)| Some((k.as_str()?.to_string(), v.as_str()?.to_string())))
                .collect(),
            _ => Vec::new(),
        };
        Push {
            title: text(1),
            body: text(2),
            data,
        }
    }

    /// As the phone sends it, for [`Push::parse`].
    pub fn to_json(&self) -> String {
        let q = twila_vm::json::quote;
        let data: Vec<String> = self
            .data
            .iter()
            .map(|(k, v)| format!("{}:{}", q(k), q(v)))
            .collect();
        format!(
            "{{\"title\":{},\"body\":{},\"data\":{{{}}}}}",
            q(&self.title),
            q(&self.body),
            data.join(",")
        )
    }

    /// The link the message carries, `data["link"]`, if any.
    pub fn link(&self) -> Option<&str> {
        self.data
            .iter()
            .find(|(k, _)| k == "link")
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }

    /// As the app's `on push(message)` gets it.
    fn value(&self) -> Value {
        let data = self
            .data
            .iter()
            .map(|(k, v)| (Value::str(k), Value::str(v)))
            .collect();
        Object::value(
            "PushMessage",
            vec![
                ("title", Value::str(&self.title)),
                ("body", Value::str(&self.body)),
                ("data", Value::Map(Rc::new(data))),
                ("link", self.link().map_or(Value::None, link)),
            ],
        )
    }
}

impl Runtime {
    /// The phone's push and refresh events, for [`Runtime::device_event`]
    /// (ADR-034): `pushToken` with `{"token": ...}`, `push` with a message
    /// ([`Push::parse`]), or `backgroundRefresh`.
    pub(crate) fn push_event(&mut self, name: &str, args: &str) -> Result<(), String> {
        match name {
            "pushToken" => {
                let token = match twila_vm::json::parse(args) {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some("token"))
                        .and_then(|e| e.1.as_str().map(str::to_string)),
                    _ => None,
                };
                let token = token.ok_or_else(|| format!("a push token needs `token`: {args}"))?;
                self.push_token(&token);
                Ok(())
            }
            "push" => {
                let message = Push::parse(args)?;
                self.push(&message, false)
            }
            "backgroundRefresh" => {
                self.background_refresh();
                Ok(())
            }
            _ => Err(format!("the app doesn't know the phone's `{name}` event")),
        }
    }

    /// The app's handler for `event`, and the app.
    pub(crate) fn app_handler(
        &self,
        event: &str,
    ) -> Option<(twila_vm::InstanceId, twila_vm::mir::FnId)> {
        let app = self.app?;
        let ui = self.instances.get(&app)?.ui;
        Some((app, self.vm.module.program.ui(ui).handler(event)?))
    }

    /// At launch: ask the phone for a push token if the app has `on
    /// pushToken`, and for background refreshes if it has `on
    /// backgroundRefresh`. A test's app gets [`TEST_TOKEN`] at once.
    pub(crate) fn ask_phone(&mut self) {
        if self.app_handler("pushToken").is_some() {
            if self.stand_in.is_some() {
                self.push_token(TEST_TOKEN);
            } else if let Some(n) = self.native.as_mut() {
                self.log.push("push: asked the phone for a token".into());
                n.call(0, "push", "register", "{}");
            }
        }
        if self.app_handler("backgroundRefresh").is_some()
            && self.stand_in.is_none()
            && let Some(n) = self.native.as_mut()
        {
            n.call(0, "background", "schedule", "{}");
        }
    }

    /// The phone's push token, new or changed: the app's `on pushToken`.
    pub fn push_token(&mut self, token: &str) {
        let Some((app, h)) = self.app_handler("pushToken") else {
            return;
        };
        self.crash = None;
        self.queued.push((app, h, vec![Value::str(token)]));
        self.end_event();
    }

    /// A push message came. With the app open (`tapped` false) its `on
    /// push(message)` runs; tapped, the message's link opens through `on
    /// open(link)`, and one without a link only brings the app forward.
    pub fn push(&mut self, message: &Push, tapped: bool) -> Result<(), String> {
        self.log.push(format!(
            "push: \"{}\"{}",
            message.title,
            if tapped { " tapped" } else { "" }
        ));
        if tapped {
            return match message.link() {
                Some(url) => self.open(url),
                None => Ok(()),
            };
        }
        let Some((app, h)) = self.app_handler("push") else {
            return Ok(());
        };
        self.crash = None;
        self.queued.push((app, h, vec![message.value()]));
        self.end_event();
        Ok(())
    }

    /// Start the app with no screen, for work in the background: the
    /// phone woke it for a refresh. Stored state and records load as they
    /// are read, writes left waiting go, and nothing is drawn. A later
    /// [`Runtime::launch`] on a new runtime shows the app as usual.
    pub fn launch_in_background(&mut self) {
        self.quiet = true;
        self.load_queue();
        self.replay();
        if let Some(app) = self.vm.module.program.app {
            let id = self.create(app, Vec::new(), None);
            self.app = Some(id);
        }
        self.end_event();
    }

    /// The phone gives the app a moment in the background: run its `on
    /// backgroundRefresh` to the end, then tell the phone
    /// (`background.done`). One at a time; with no handler it ends at once.
    pub fn background_refresh(&mut self) {
        if self.refreshing() {
            self.log
                .push("background refresh: one is running already".into());
            return;
        }
        self.log.push("background refresh".into());
        self.crash = None;
        self.wake("refresh", Vec::new());
        self.end_event();
    }

    /// Run the app handler the phone woke the app for (`refresh` runs `on
    /// backgroundRefresh`, `region` runs `on region`) with `args`, and
    /// follow its task through each `await`; when it ends, the phone hears
    /// (`background.done`) and may put the app to sleep. With no handler
    /// it ends at once.
    pub(crate) fn wake(&mut self, what: &'static str, args: Vec<Value>) {
        let event = match what {
            "refresh" => "backgroundRefresh",
            e => e,
        };
        let Some((app, f)) = self.app_handler(event) else {
            self.woken_done(what, true);
            return;
        };
        let vm = self.vm.clone();
        let before = self.acting.replace(app);
        let mut call = vec![Value::Instance(app)];
        call.extend(args);
        let started = vm.start_fn(f, call, self);
        self.acting = before;
        match started {
            Ok(Outcome::Done(_)) => self.woken_done(what, true),
            Ok(Outcome::Waiting(fiber, id)) => {
                self.tasks.insert(
                    id,
                    Task {
                        fiber,
                        screen: app,
                        refresh: None,
                        then: None,
                        crash: None,
                        watch: None,
                    },
                );
                self.woken.push(Woken {
                    what,
                    waiting: HashSet::from([id]),
                    ok: true,
                });
            }
            Err(c) => {
                self.log.push(format!("crash: {c}"));
                self.report(&c);
                self.crash = Some(c);
                self.dirty = true;
                self.woken_done(what, false);
            }
        }
    }

    /// Task `id` moved on: if a woken handler waits on it, follow it to
    /// its next wait, or end that handler's run.
    pub(crate) fn woken_step(&mut self, id: u64, outcome: &twila_vm::Result<Outcome>) {
        let Some(i) = self.woken.iter().position(|w| w.waiting.contains(&id)) else {
            return;
        };
        let run = &mut self.woken[i];
        run.waiting.remove(&id);
        match outcome {
            Ok(Outcome::Waiting(_, next)) => {
                run.waiting.insert(*next);
            }
            Ok(Outcome::Done(_)) => {}
            Err(_) => run.ok = false,
        }
        if run.waiting.is_empty() {
            let run = self.woken.remove(i);
            self.woken_done(run.what, run.ok);
        }
    }

    /// A woken handler ended (`ok` false when it crashed): the phone may
    /// put the app to sleep again.
    pub(crate) fn woken_done(&mut self, what: &str, ok: bool) {
        let how = if ok { "done" } else { "failed" };
        self.log.push(match what {
            "refresh" => format!("background refresh {how}"),
            _ => format!("{what} {how}"),
        });
        if self.stand_in.is_none()
            && let Some(n) = self.native.as_mut()
        {
            n.call(
                0,
                "background",
                "done",
                &format!("{{\"ok\":{ok},\"what\":\"{what}\"}}"),
            );
        }
    }

    /// Started by [`Runtime::launch_in_background`]: no screen shows. A
    /// link that comes now waits for the app to start for real.
    pub fn in_background(&self) -> bool {
        self.quiet
    }

    /// The app's `on backgroundRefresh` is still running.
    pub fn refreshing(&self) -> bool {
        self.woken.iter().any(|w| w.what == "refresh")
    }

    /// A handler the phone woke the app for is still running: a refresh,
    /// or `on region`.
    pub fn woken_running(&self) -> bool {
        !self.woken.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_reads_its_data_and_link() {
        let m = Push::parse(
            r#"{"title":"Money in","body":"GHS 50 from Kwame","data":{"link":"ridge://receipt/7","amount":50,"seen":false}}"#,
        )
        .unwrap();
        assert_eq!(m.title, "Money in");
        assert_eq!(m.body, "GHS 50 from Kwame");
        assert_eq!(m.link(), Some("ridge://receipt/7"));
        assert!(m.data.contains(&("amount".into(), "50".into())));
        assert!(m.data.contains(&("seen".into(), "false".into())));
        assert_eq!(Push::parse(&m.to_json()).unwrap(), m);
        let bare = Push::parse(r#"{"title":"Hi"}"#).unwrap();
        assert_eq!(bare.link(), None);
        assert!(bare.data.is_empty());
        assert!(Push::parse("[1]").is_err());
    }
}
