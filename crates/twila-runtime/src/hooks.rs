//! Analytics and feature flags (ADR-030): `track("sent money", ...)` goes
//! to the app's `on track(event)`, and `flags.enabled("newHome")` reads
//! the flags the app last set with `flags.set(...)`, kept between launches.

use std::collections::BTreeMap;
use std::rc::Rc;

use twila_vm::{Object, Value};

use crate::Runtime;

/// Where the flags are kept, beside stored state.
const KEY: &str = "twila.flags";
/// How many event names a test can look back on.
const TRACKED: usize = 500;

impl Runtime {
    /// `track(name, props)`: noted for tests, and handed to the app's
    /// `on track(event)` once the code that tracked it returns.
    pub(crate) fn track(&mut self, name: &str, props: Value) {
        if self.tracked.len() == TRACKED {
            self.tracked.remove(0);
        }
        self.tracked.push(name.to_string());
        let Some(app) = self.app else {
            return;
        };
        let ui = self.instances[&app].ui;
        if let Some(h) = self.vm.module.program.ui(ui).handler("track") {
            let props = match props {
                Value::Map(m) => Value::Map(m),
                _ => Value::Map(Rc::new(Vec::new())),
            };
            let event = Object::value(
                "Tracked",
                vec![("name", Value::str(name)), ("props", props)],
            );
            self.queued.push((app, h, vec![event]));
        }
    }

    /// The names `track` was called with since launch, oldest first
    /// (`app.tracked()` in a test).
    pub fn tracked(&self) -> &[String] {
        &self.tracked
    }

    fn flag_values(&mut self) -> &BTreeMap<String, bool> {
        if self.flags.is_none() {
            let text = self.storage.get(KEY).unwrap_or_default();
            let flags = text
                .lines()
                .filter_map(|l| {
                    let (k, v) = l.rsplit_once('=')?;
                    Some((k.to_string(), v == "1"))
                })
                .collect();
            self.flags = Some(flags);
        }
        self.flags.as_ref().expect("loaded above")
    }

    /// `flags.enabled(name)`: off unless the app turned it on.
    pub(crate) fn flag(&mut self, name: &str) -> bool {
        self.flag_values().get(name).copied().unwrap_or(false)
    }

    /// `flags.set([...])`: these flags take these values (others stay), are
    /// kept for the next launch, and every view draws again with them.
    pub fn set_flags(&mut self, values: &[(String, bool)]) {
        let mut flags = self.flag_values().clone();
        for (k, v) in values {
            flags.insert(k.clone(), *v);
        }
        let text: String = flags
            .iter()
            .map(|(k, v)| format!("{k}={}\n", if *v { 1 } else { 0 }))
            .collect();
        self.storage.set(KEY, text);
        self.storage.commit();
        self.flags = Some(flags);
        crate::invalidate(&mut self.instances);
        self.full = true;
        self.dirty = true;
    }
}

/// A `Map<String, Bool>` as (name, value) pairs.
pub(crate) fn flag_pairs(v: &Value) -> Vec<(String, bool)> {
    match v {
        Value::Map(m) => m
            .iter()
            .filter_map(|(k, v)| Some((k.as_str()?.to_string(), matches!(v, Value::Bool(true)))))
            .collect(),
        _ => Vec::new(),
    }
}
