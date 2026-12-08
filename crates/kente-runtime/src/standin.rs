//! The phone's part in permissions, the clipboard and hand-offs (a link
//! opened, a call, a text, the review prompt), played by the runtime where
//! no phone answers (ADR-025): headless runs, the web preview, and tests,
//! also `kente test` on a phone, so a test never dials a number or waits
//! on a system prompt. Each permission starts not asked; asked, the person
//! allows it. A test sets them with `app.setPermission(...)` and reads what
//! the app handed off with `app.handedOff()`. A test also says how a
//! sign-in turns out (`app.willSignIn(...)`, ADR-033).

use std::collections::HashMap;
use std::fmt;

use kente_vm::Value;

/// The modules the stand-in answers.
pub const MODULES: &[&str] = &[
    "permissions",
    "notifications",
    "clipboard",
    "phone",
    "store",
    "link",
];

/// The permissions, as `Permission`'s cases.
pub const PERMISSIONS: &[&str] = &[
    "camera",
    "photos",
    "notifications",
    "microphone",
    "location",
    "contacts",
];

/// `PermissionStatus`'s cases.
pub const STATUSES: &[&str] = &["granted", "denied", "notAsked", "restricted"];

/// Something the app asked the phone to do outside itself.
#[derive(Clone, Debug, PartialEq)]
pub enum HandOff {
    /// The phone's permission prompt showed.
    Asked(String),
    /// The app's page in Settings.
    Settings,
    Copied(String),
    Opened(String),
    Called(String),
    Texted {
        to: String,
        body: String,
    },
    Review,
    /// A sign-in page opened (`Auth.signIn`).
    SignIn(String),
}

/// How a test says a sign-in turns out (`SignInOutcome`'s cases).
pub const SIGN_IN_OUTCOMES: &[&str] = &["pass", "cancel", "reject", "unavailable"];

/// A test's `willSignIn(...)`: the outcome, and who signs in on `pass`.
#[derive(Clone, Debug, PartialEq)]
pub struct SignInAnswer {
    pub outcome: String,
    pub email: String,
    pub name: String,
}

impl HandOff {
    /// The address a browser opens for it (the web preview), if any.
    pub fn url(&self) -> Option<String> {
        match self {
            HandOff::Opened(u) => Some(u.clone()),
            HandOff::Called(n) => Some(format!("tel:{}", dial(n))),
            HandOff::Texted { to, body } if body.is_empty() => Some(format!("sms:{}", dial(to))),
            HandOff::Texted { to, body } => Some(format!("sms:{}?body={}", dial(to), escape(body))),
            _ => None,
        }
    }
}

impl fmt::Display for HandOff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HandOff::Asked(p) => write!(f, "asked for {p}"),
            HandOff::Settings => write!(f, "opened settings"),
            HandOff::Copied(t) => write!(f, "copied {t}"),
            HandOff::Opened(u) => write!(f, "opened {u}"),
            HandOff::Called(n) => write!(f, "called {n}"),
            HandOff::Texted { to, body } if body.is_empty() => write!(f, "texted {to}"),
            HandOff::Texted { to, body } => write!(f, "texted {to}: {body}"),
            HandOff::Review => write!(f, "asked for a review"),
            HandOff::SignIn(p) => write!(f, "sign in with {p}"),
        }
    }
}

/// A phone number as dialled: its digits and a leading `+`.
pub fn dial(number: &str) -> String {
    number
        .chars()
        .enumerate()
        .filter(|(i, c)| c.is_ascii_digit() || (*i == 0 && *c == '+'))
        .map(|(_, c)| c)
        .collect()
}

fn escape(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Default)]
pub struct StandIn {
    /// Each permission's status, when not `notAsked`.
    permissions: HashMap<String, String>,
    pub handed_off: Vec<HandOff>,
    clipboard: Option<String>,
    /// How sign-ins turn out, by provider.
    sign_ins: HashMap<String, SignInAnswer>,
}

impl StandIn {
    pub fn status(&self, kind: &str) -> &str {
        self.permissions
            .get(kind)
            .map_or("notAsked", String::as_str)
    }

    /// A test sets where the person stands on `kind`.
    pub fn set_permission(&mut self, kind: &str, status: &str) -> Result<(), String> {
        if !PERMISSIONS.contains(&kind) {
            return Err(format!(
                "`{kind}` isn't a permission: it's one of {}",
                PERMISSIONS.join(", ")
            ));
        }
        if !STATUSES.contains(&status) {
            return Err(format!(
                "`{status}` isn't a permission status: it's one of {}",
                STATUSES.join(", ")
            ));
        }
        self.permissions.insert(kind.into(), status.into());
        Ok(())
    }

    /// What a sign-in with `provider` gives, if a test said.
    pub fn sign_in(&self, provider: &str) -> Option<&SignInAnswer> {
        self.sign_ins.get(provider)
    }

    /// A test says how sign-ins with `provider` turn out: `outcome` is
    /// `pass` (the default), `cancel`, `reject` or `unavailable`.
    pub fn will_sign_in(
        &mut self,
        provider: &str,
        outcome: &str,
        email: &str,
        name: &str,
    ) -> Result<(), String> {
        let outcome = match outcome.trim_start_matches('.') {
            "" => "pass",
            o if SIGN_IN_OUTCOMES.contains(&o) => o,
            o => {
                return Err(format!(
                    "a sign-in turns out `.pass`, `.cancel`, `.reject` or `.unavailable`, not `{o}`"
                ));
            }
        };
        let or = |s: &str, d: &str| if s.is_empty() { d } else { s }.to_string();
        self.sign_ins.insert(
            provider.to_string(),
            SignInAnswer {
                outcome: outcome.into(),
                email: or(email, "ama@example.com"),
                name: or(name, "Ama Mensah"),
            },
        );
        Ok(())
    }

    /// Ask for `kind`: the prompt shows if it wasn't asked before, and the
    /// person allows it. True when it's allowed.
    fn ask(&mut self, kind: &str) -> bool {
        if self.status(kind) == "notAsked" {
            self.handed_off.push(HandOff::Asked(kind.into()));
            self.permissions.insert(kind.into(), "granted".into());
        }
        self.status(kind) == "granted"
    }

    /// Answer `module.name` with `args` (a JSON object): the reply as JSON,
    /// or `None` when it isn't the stand-in's to answer.
    pub fn answer(&mut self, module: &str, name: &str, args: &str) -> Option<String> {
        let parsed = kente_vm::json::parse(args);
        let arg = |key: &str| -> String {
            match &parsed {
                Some(Value::Map(kv)) => kv
                    .iter()
                    .find(|e| e.0.as_str() == Some(key))
                    .and_then(|e| e.1.as_str().map(str::to_string))
                    .unwrap_or_default(),
                _ => String::new(),
            }
        };
        let json = |s: &str| kente_vm::json::quote(s);
        Some(match (module, name) {
            ("permissions", "status") => json(self.status(&arg("kind"))),
            ("permissions", "ask") => self.ask(&arg("kind")).to_string(),
            ("notifications", "ask") => self.ask("notifications").to_string(),
            ("permissions", "openSettings") => {
                self.handed_off.push(HandOff::Settings);
                "null".into()
            }
            ("clipboard", "copy") => {
                let text = arg("text");
                self.handed_off.push(HandOff::Copied(text.clone()));
                self.clipboard = Some(text);
                "null".into()
            }
            ("clipboard", "text") => match &self.clipboard {
                Some(t) => json(t),
                None => "null".into(),
            },
            ("link", "open") => {
                self.handed_off.push(HandOff::Opened(arg("url")));
                "null".into()
            }
            ("phone", "call") => {
                self.handed_off.push(HandOff::Called(arg("number")));
                "null".into()
            }
            ("phone", "text") => {
                self.handed_off.push(HandOff::Texted {
                    to: arg("to"),
                    body: arg("body"),
                });
                "null".into()
            }
            ("store", "askForReview") => {
                self.handed_off.push(HandOff::Review);
                "null".into()
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_once_then_gives_the_answer() {
        let mut s = StandIn::default();
        let kind = r#"{"kind":"camera"}"#;
        assert_eq!(
            s.answer("permissions", "status", kind).unwrap(),
            "\"notAsked\""
        );
        assert_eq!(s.answer("permissions", "ask", kind).unwrap(), "true");
        assert_eq!(s.answer("permissions", "ask", kind).unwrap(), "true");
        assert_eq!(
            s.answer("permissions", "status", kind).unwrap(),
            "\"granted\""
        );
        assert_eq!(s.handed_off, [HandOff::Asked("camera".into())]);
        s.set_permission("photos", "denied").unwrap();
        assert_eq!(
            s.answer("permissions", "ask", r#"{"kind":"photos"}"#)
                .unwrap(),
            "false"
        );
        assert_eq!(s.handed_off.len(), 1);
        assert!(s.set_permission("bluetooth", "denied").is_err());
        assert!(s.set_permission("camera", "maybe").is_err());
    }

    #[test]
    fn hand_offs_read_plainly_and_open_in_a_browser() {
        let mut s = StandIn::default();
        s.answer("clipboard", "copy", r#"{"text":"1020"}"#);
        assert_eq!(s.answer("clipboard", "text", "{}").unwrap(), "\"1020\"");
        s.answer("phone", "text", r#"{"to":"1515","body":"BAL now"}"#);
        s.answer("phone", "call", r#"{"number":"+233 302 000 000"}"#);
        let said: Vec<String> = s.handed_off.iter().map(|h| h.to_string()).collect();
        assert_eq!(
            said,
            [
                "copied 1020",
                "texted 1515: BAL now",
                "called +233 302 000 000"
            ]
        );
        assert_eq!(s.handed_off[1].url().unwrap(), "sms:1515?body=BAL%20now");
        assert_eq!(s.handed_off[2].url().unwrap(), "tel:+233302000000");
        assert_eq!(s.answer("http", "get", "{}"), None);
    }
}
