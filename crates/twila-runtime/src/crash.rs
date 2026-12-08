//! Crash reports and the app's log (ADR-029).
//!
//! A crash in the program (a `fail(...)`, an index out of range) shows the
//! crash view and leaves a report: when, which screen, the message, the
//! `.twl` functions it went through, and the last lines the app wrote with
//! `log(...)`. The host stores every report (`twila/crashes.log`); an app
//! with `on crash(report)` also gets each one, to send where it likes.
//! A report waits in storage until its handler has finished, so one the app
//! couldn't send (it closed, or the handler crashed) comes again at the
//! next launch, up to three times.

use twila_vm::{Crash, Object, Value};

use crate::{Runtime, Task};

/// How many `log(...)` lines the app keeps (and a report carries).
pub(crate) const LOG_LINES: usize = 100;
/// How many reports wait to be handed to `on crash` at most.
const PENDING: usize = 10;
/// Where waiting reports are kept, beside stored state.
pub(crate) const KEY: &str = "twila.crashes";
/// How many times a report is handed over before it's dropped.
const TRIES: u32 = 3;

/// A report waiting for the app's `on crash`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pending {
    pub id: u64,
    pub tries: u32,
    pub at: f64,
    pub screen: String,
    pub message: String,
    pub trace: Vec<String>,
    pub logs: Vec<String>,
}

impl Pending {
    /// The report as text, as the crash log and `report.text` have it.
    pub fn text(&self) -> String {
        let (y, mo, d, h, mi, s, _) = twila_vm::value::date_parts(self.at);
        let mut r = format!(
            "{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02} crash on {}: {}",
            self.screen, self.message
        );
        for t in &self.trace {
            r.push_str("\n  in ");
            r.push_str(t);
        }
        for l in self.logs.iter().rev().take(20).rev() {
            r.push_str("\n  log ");
            r.push_str(l);
        }
        r
    }

    /// The `CrashReport` the app's `on crash` gets.
    fn value(&self) -> Value {
        let texts = |v: &[String]| Value::list(v.iter().map(|s| Value::str(s)).collect());
        Object::value(
            "CrashReport",
            vec![
                ("message", Value::str(&self.message)),
                ("screen", Value::str(&self.screen)),
                ("trace", texts(&self.trace)),
                ("logs", texts(&self.logs)),
                ("at", Value::Date(self.at)),
                ("text", Value::str(&self.text())),
            ],
        )
    }
}

/// Reports as one text for storage: fields apart by U+1F, lists by U+1D,
/// reports by U+1E (none of them shows up in messages).
pub(crate) fn encode(list: &[Pending]) -> String {
    list.iter()
        .map(|p| {
            [
                p.id.to_string(),
                p.tries.to_string(),
                p.at.to_string(),
                p.screen.clone(),
                p.message.clone(),
                p.trace.join("\u{1d}"),
                p.logs.join("\u{1d}"),
            ]
            .join("\u{1f}")
        })
        .collect::<Vec<_>>()
        .join("\u{1e}")
}

fn decode(text: &str) -> Vec<Pending> {
    let list = |s: &str| {
        if s.is_empty() {
            Vec::new()
        } else {
            s.split('\u{1d}').map(str::to_string).collect()
        }
    };
    text.split('\u{1e}')
        .filter_map(|r| {
            let f: Vec<&str> = r.split('\u{1f}').collect();
            let [id, tries, at, screen, message, trace, logs] = f.as_slice() else {
                return None;
            };
            Some(Pending {
                id: id.parse().ok()?,
                tries: tries.parse().ok()?,
                at: at.parse().ok()?,
                screen: screen.to_string(),
                message: message.to_string(),
                trace: list(trace),
                logs: list(logs),
            })
        })
        .collect()
}

impl Runtime {
    /// `log("...")`: a line for the app's log, newest last. Dev builds show
    /// it with `twila dev` and `twila drive logs`; every build keeps the
    /// last ones for crash reports.
    pub(crate) fn log_line(&mut self, message: &str) {
        let (_, _, _, h, mi, s, _) = twila_vm::value::date_parts(now());
        let line = format!("{h:02}:{mi:02}:{s:02} {message}");
        if !self.release {
            self.log.push(format!("log: {message}"));
        }
        if self.logs.len() == LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
    }

    /// The lines the app wrote with `log(...)`, oldest first.
    pub fn logs(&self) -> Vec<String> {
        self.logs.iter().cloned().collect()
    }

    /// Keep a report of `c` for the host to store, and for the app's
    /// `on crash` if it has one.
    pub(crate) fn report(&mut self, c: &Crash) {
        let screen = self
            .screen()
            .and_then(|i| self.ui_name(i))
            .unwrap_or("app")
            .to_string();
        self.next_report += 1;
        let p = Pending {
            id: (now() * 1000.0) as u64 + self.next_report,
            tries: 0,
            at: now(),
            screen,
            message: c.message.clone(),
            trace: c.trace.clone(),
            logs: self.logs(),
        };
        self.crash_reports.push(p.text());
        // A release app keeps the last few; the host stores them.
        if self.crash_reports.len() > 20 {
            self.crash_reports.remove(0);
        }
        // A crash in `on crash` itself isn't handed to it again.
        if self.delivering || self.crash_handler().is_none() {
            return;
        }
        let mut list = self.pending_crashes();
        list.push(p);
        while list.len() > PENDING {
            list.remove(0);
        }
        self.save_crashes(&list);
        self.deliver = true;
    }

    /// The app's `on crash`, and the app it belongs to.
    fn crash_handler(&self) -> Option<(twila_vm::InstanceId, twila_vm::mir::FnId)> {
        let app = self.app?;
        let ui = self.instances.get(&app)?.ui;
        Some((app, self.vm.module.program.ui(ui).handler("crash")?))
    }

    fn pending_crashes(&self) -> Vec<Pending> {
        self.storage
            .get(KEY)
            .map(|t| decode(&t))
            .unwrap_or_default()
    }

    fn save_crashes(&mut self, list: &[Pending]) {
        self.storage.set(KEY, encode(list));
        self.storage.commit();
    }

    /// Hand each waiting report to the app's `on crash`, once at a time:
    /// at launch, and after a crash. A report goes when its handler ends.
    pub(crate) fn deliver_crashes(&mut self) {
        let Some((app, f)) = self.crash_handler() else {
            return;
        };
        let mut list = self.pending_crashes();
        if list.iter().all(|p| self.sending.contains(&p.id)) {
            return;
        }
        let vm = self.vm.clone();
        let mut i = 0;
        while i < list.len() {
            let p = list[i].clone();
            if self.sending.contains(&p.id) {
                i += 1;
                continue;
            }
            list[i].tries += 1;
            self.save_crashes(&list);
            self.delivering = true;
            let before = self.acting.replace(app);
            let r = vm.start_fn(f, vec![Value::Instance(app), p.value()], self);
            self.acting = before;
            self.delivering = false;
            match r {
                Ok(twila_vm::Outcome::Done(_)) => {
                    list.remove(i);
                    continue;
                }
                Ok(twila_vm::Outcome::Waiting(fiber, id)) => {
                    self.sending.insert(p.id);
                    self.tasks.insert(
                        id,
                        Task {
                            fiber,
                            screen: app,
                            refresh: None,
                            then: None,
                            crash: Some(p.id),
                            watch: None,
                        },
                    );
                }
                Err(c) => self.crashed_reporting(p.id, &c, &mut list),
            }
            i += 1;
        }
        self.save_crashes(&list);
    }

    /// The `on crash` handling report `id` finished: the report goes, or
    /// on a crash, waits for another try (at most [`TRIES`]).
    pub(crate) fn delivered(&mut self, id: u64, crashed: Option<&Crash>) {
        self.sending.remove(&id);
        let mut list = self.pending_crashes();
        match crashed {
            None => list.retain(|p| p.id != id),
            Some(c) => self.crashed_reporting(id, c, &mut list),
        }
        self.save_crashes(&list);
    }

    /// `on crash` crashed on report `id`: logged, never shown; the report
    /// waits for the next launch unless it's had its tries.
    fn crashed_reporting(&mut self, id: u64, c: &Crash, list: &mut Vec<Pending>) {
        self.log.push(format!("crash in `on crash`: {c}"));
        self.crash_reports
            .push(format!("crash in `on crash`: {}", c.message));
        list.retain(|p| p.id != id || p.tries < TRIES);
        // Not again this launch.
        self.sending.insert(id);
    }

    /// Reports waiting for `on crash` (tests).
    pub fn crashes_waiting(&self) -> usize {
        self.pending_crashes().len()
    }
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_round_trip_through_storage() {
        let p = Pending {
            id: 7,
            tries: 1,
            at: 1_765_000_000.5,
            screen: "Send".into(),
            message: "index 3 is past the end".into(),
            trace: vec![
                "Send.pay (send.twl:29)".into(),
                "Send.view (send.twl:12)".into(),
            ],
            logs: vec!["10:00:01 opened Send".into()],
        };
        let q = Pending {
            trace: Vec::new(),
            logs: Vec::new(),
            ..p.clone()
        };
        assert_eq!(decode(&encode(&[p.clone(), q.clone()])), [p.clone(), q]);
        let t = p.text();
        assert!(t.contains("crash on Send: index 3 is past the end"), "{t}");
        assert!(t.contains("\n  in Send.pay (send.twl:29)"), "{t}");
        assert!(t.contains("\n  log 10:00:01 opened Send"), "{t}");
    }
}
