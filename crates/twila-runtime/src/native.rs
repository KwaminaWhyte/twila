//! Native code (ADR-017): an app's `extern module`s and `extern
//! component`s, and the built-in modules only a phone can do (`sound`,
//! `haptics`, `share`, `camera`, `notifications`). Calls cross as JSON:
//! the arguments as one object keyed by parameter name, the reply fitted to
//! the declared type the way `json.decode` fits it.
//!
//! Without native code (headless runs, tests, previews, a dev host that
//! lacks the app's own code) a call is logged and answered from the app's
//! mocks (`{"native": "Wallet.balance", "result": 120}`), or else with
//! the type's empty value.

use twila_ui_proto::NodeId;
use twila_vm::mir::{NativeDef, Shape};
use twila_vm::{Value, Vm};

use crate::{Crash, Runtime, Timer};

/// The host's native code.
pub trait Native {
    /// Run `module.name` with `args` (a JSON object). `id` names the call
    /// for an answer that comes later ([`Runtime::native_reply`]).
    fn call(&mut self, id: u64, module: &str, name: &str, args: &str) -> Answer;
}

/// What native code did with a call.
pub enum Answer {
    /// The reply, as JSON (`null` for a function that gives nothing).
    Now(String),
    /// It will answer through [`Runtime::native_reply`] with this call's id.
    Later,
    /// This host has no such function: mocked or empty, as in a preview.
    Missing,
}

impl Runtime {
    /// Call native function `def` with `args` (from the VM).
    pub(crate) fn native_call(
        &mut self,
        vm: &Vm,
        def: &NativeDef,
        args: &[Value],
    ) -> twila_vm::Result<Value> {
        let what = format!("{}.{}", def.module, def.name);
        let json = encode_args(vm, def, args);
        self.log.push(format!("native {what} {json}"));
        self.next_pending += 1;
        let id = self.next_pending;
        let mock = self
            .mocks
            .iter()
            .find(|m| m.method == "NATIVE" && m.url == what)
            .cloned();
        let now = self.now_secs();
        if let Some(s) = self.stand_in.as_mut() {
            s.store.now = now;
        }
        let files = self.files_dir.clone();
        let stood_in = match (&mock, self.stand_in.as_mut()) {
            (None, Some(s)) if def.std => {
                if s.samples.is_none() {
                    s.samples = files.map(|d| d.join("twila-samples"));
                }
                s.answer(&def.module, &def.name, &json)
            }
            _ => None,
        };
        // A test's `app.biometrics(...)` answers before mocks and the phone.
        let fake = match (
            def.module.as_str(),
            def.name.as_str(),
            &self.fake_biometrics,
        ) {
            ("biometrics", "check", Some((pass, kind))) => Some(
                (if *pass && kind.is_some() {
                    "true"
                } else {
                    "false"
                })
                .to_string(),
            ),
            ("biometrics", "kind", Some((_, kind))) => Some(match kind {
                Some(k) => twila_vm::json::quote(k),
                None => "null".into(),
            }),
            _ => None,
        };
        let answer = match (&mock, self.native.as_mut()) {
            _ if fake.is_some() => fake.map(|f| (f, 0.0)),
            (Some(m), _) => Some((m.body.clone(), m.delay)),
            _ if stood_in.is_some() => stood_in.map(|r| (r, 0.0)),
            (None, Some(n)) => match n.call(id, &def.module, &def.name, &json) {
                Answer::Now(reply) => Some((reply, 0.0)),
                Answer::Later => {
                    self.native_waits.insert(id, def.ret.clone());
                    return Ok(Value::Pending(id));
                }
                Answer::Missing => None,
            },
            (None, None) => None,
        };
        let Some((reply, delay)) = answer else {
            // The built-in modules do nothing in a preview, as expected.
            if !def.std && self.native_warned.insert(what.clone()) {
                self.log.push(format!(
                    "warning: nothing here answers {what}: it gives an empty value (mock it with {{\"native\": \"{what}\", \"result\": ...}})"
                ));
            }
            let v = empty(def.ret.as_ref());
            return Ok(if def.is_async {
                self.pending(0.0, Timer::Native(Ok(v)))
            } else {
                v
            });
        };
        let v = self.fit_reply(vm, def.ret.as_ref(), &reply, &what);
        if def.is_async {
            Ok(self.pending(delay, Timer::Native(v)))
        } else {
            v.map_err(Crash::new)
        }
    }

    /// Parse native code's JSON `reply` into the declared type.
    fn fit_reply(
        &mut self,
        vm: &Vm,
        ret: Option<&Shape>,
        reply: &str,
        what: &str,
    ) -> Result<Value, String> {
        let Some(shape) = ret else {
            return Ok(Value::Unit);
        };
        let parsed = twila_vm::json::parse(reply)
            .ok_or_else(|| format!("{what} answered with something that isn't JSON: {reply}"))?;
        twila_vm::json::fit(vm, self, shape, parsed, "")
            .map_err(|e| format!("{what} answered with the wrong shape: {e}"))
    }

    /// Native code answers call `id` (an `async` function) with `reply`.
    pub fn native_reply(&mut self, id: u64, reply: &str) {
        if self.auth_native_reply(id, reply)
            || self.pay_native_reply(id, reply)
            || self.ble_native_reply(id, reply)
            || self.activity_native_reply(id, reply)
        {
            self.end_event();
            return;
        }
        let Some(ret) = self.native_waits.remove(&id) else {
            return;
        };
        self.snapshot_done(id);
        let vm = self.vm.clone();
        self.log.push(format!("native reply {id} {reply}"));
        match self.fit_reply(&vm, ret.as_ref(), reply, "native code") {
            Ok(v) => self.complete(id, v),
            Err(e) => self.fail_task(id, Crash::new(e)),
        }
        self.end_event();
    }

    /// A native view's event: `node`'s `fn(...)` parameter `event` with
    /// `args` (a JSON list).
    pub fn native_event(&mut self, node: NodeId, event: &str, args: &str) -> Result<(), String> {
        if self.mounted_kind(node).as_deref() == Some("Map") {
            return self.map_event(node, event, args);
        }
        // A link in a `RichText`'s paragraph: `["https://..."]` (ADR-040).
        if event == "open" && self.handler(node, "link").is_some() {
            let url = match twila_vm::json::parse(args) {
                Some(Value::List(l)) => l.first().and_then(Value::as_str).map(str::to_string),
                Some(v) => v.as_str().map(str::to_string),
                None => None,
            }
            .ok_or_else(|| format!("`open` wants the link's address: {args}"))?;
            return self.open_link(node, &url);
        }
        let handlers = self.handlers.get(&node).cloned().unwrap_or_default();
        let f = handlers
            .iter()
            .filter(|h| h.0 == "event")
            .find_map(|h| match &h.1 {
                Value::List(l) if l.first().and_then(Value::as_str) == Some(event) => {
                    l.get(1).cloned()
                }
                _ => None,
            })
            .ok_or_else(|| format!("node {node} has no event `{event}`"))?;
        let kind = self
            .mounted_kind(node)
            .ok_or_else(|| format!("node {node} isn't showing"))?;
        let component = kind.trim_start_matches('+').to_string();
        let shapes = self
            .vm
            .module
            .program
            .native(&component, "init")
            .and_then(|d| d.params.iter().find(|p| p.name == event))
            .and_then(|p| p.event.clone())
            .unwrap_or_default();
        let vm = self.vm.clone();
        let parsed = match twila_vm::json::parse(args) {
            Some(Value::List(l)) => l.iter().cloned().collect::<Vec<_>>(),
            Some(Value::None) | None if args.trim().is_empty() => Vec::new(),
            Some(v) => vec![v],
            None => return Err(format!("`{event}`'s arguments aren't JSON: {args}")),
        };
        let mut values = Vec::new();
        for (i, v) in parsed.into_iter().enumerate() {
            let shape = shapes.get(i).cloned().unwrap_or(Shape::Any);
            values.push(
                twila_vm::json::fit(&vm, self, &shape, v, "")
                    .map_err(|e| format!("`{event}` argument {}: {e}", i + 1))?,
            );
        }
        self.log.push(format!("event {component}.{event} {args}"));
        self.crash = None;
        self.run_handler(f, values);
        self.end_event();
        Ok(())
    }
}

/// The arguments as one JSON object keyed by parameter name.
fn encode_args(vm: &Vm, def: &NativeDef, args: &[Value]) -> String {
    let fields: Vec<String> = def
        .params
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let value = match args.get(i) {
                Some(Value::Missing) | None => p.default.clone()?,
                Some(v) => twila_vm::json::encode(vm, v),
            };
            Some(format!("{}:{value}", twila_vm::json::quote(&p.name)))
        })
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// What a native call gives when nothing answers it.
pub(crate) fn empty(shape: Option<&Shape>) -> Value {
    match shape {
        None => Value::Unit,
        Some(Shape::Bool) => Value::Bool(false),
        Some(Shape::Int) => Value::Int(0),
        Some(Shape::Float) => Value::Float(0.0),
        Some(Shape::Str | Shape::Id) => Value::str(""),
        Some(Shape::List(_)) => Value::List(Default::default()),
        Some(Shape::Map(_)) => Value::Map(Default::default()),
        Some(Shape::Fields(fields)) => Value::Map(std::rc::Rc::new(
            fields
                .iter()
                .map(|(n, s)| (Value::str(n), empty(Some(s))))
                .collect(),
        )),
        _ => Value::None,
    }
}
