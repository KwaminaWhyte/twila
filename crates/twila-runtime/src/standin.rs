//! The phone's part in permissions, the clipboard and hand-offs (a link
//! opened, a call, a text, the review prompt), played by the runtime where
//! no phone answers (ADR-025): headless runs, the web preview, and tests,
//! also `twila test` on a phone, so a test never dials a number or waits
//! on a system prompt. Each permission starts not asked; asked, the person
//! allows it. A test sets them with `app.setPermission(...)` and reads what
//! the app handed off with `app.handedOff()`.
//!
//! It plays the phone's location, camera, pickers, scanner and audio too
//! (ADR-032): the phone is where `app.setLocation(...)` put it (nowhere
//! until then), the camera and pickers give small sample files (or what
//! `app.willPick(...)` says), and the scanner reads `app.willScan(...)`'s
//! code.
//!
//! A test also says how a sign-in turns out (`app.willSignIn(...)`,
//! ADR-033), and how a payment sheet or a checkout page does
//! (`app.willPay(...)`, `app.willCheckout(...)`, ADR-043).

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

use twila_vm::Value;

/// The modules the stand-in answers.
pub const MODULES: &[&str] = &[
    "permissions",
    "notifications",
    "clipboard",
    "phone",
    "store",
    "link",
    "contacts",
    "calendar",
    "location",
    "camera",
    "picture",
    "photos",
    "files",
    "scanner",
    "audio",
    "share",
    "esim",
];

/// The permissions, as `Permission`'s cases.
pub const PERMISSIONS: &[&str] = &[
    "camera",
    "photos",
    "notifications",
    "microphone",
    "location",
    "locationAlways",
    "contacts",
    "bluetooth",
    "calendar",
];

/// `ESimInstall`'s cases: how a test's eSIM installs turn out (ADR-044).
pub const ESIM_OUTCOMES: &[&str] = &[
    "installed",
    "handedOff",
    "cancelled",
    "failed",
    "unsupported",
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
    /// A notification the app scheduled (`Notifications.schedule`), by its
    /// title.
    Notified(String),
    /// A scheduled notification cancelled (`Notifications.cancel`), by
    /// what `notified:` said; none for `cancelAll`.
    Unnotified(Option<String>),
    Copied(String),
    Opened(String),
    Called(String),
    Texted {
        to: String,
        body: String,
    },
    Review,
    // In-app purchases, contacts and calendar (ADR-036).
    Bought(String),
    /// A buy that didn't go through: the product and how it turned out.
    NotBought(String, String),
    Restored,
    /// The contact picker showed: who was picked, or none.
    PickedContact(Option<String>),
    AddedEvent(String),
    /// The camera: a photo (or a video) taken, or closed without one.
    Camera {
        video: bool,
        took: bool,
    },
    /// A picker showed: how many of what were picked.
    Picked {
        what: &'static str,
        count: usize,
    },
    /// The scanner read a code, or was closed.
    Scanned(Option<String>),
    /// Audio: `playing x`, `paused`, `resumed`, `stopped`.
    Audio(String),
    /// The microphone started recording, or stopped.
    Recording(bool),
    /// A sign-in page opened (`Auth.signIn`).
    SignIn(String),
    /// The phone watches a region (`Location.watch`), or stopped.
    Watching(String),
    StoppedWatching(String),
    /// A file shared (`Share.file`): its name.
    Shared(String),
    /// Text shared (`Share.text`): the text, then the link if it had one.
    SharedText(String),
    /// A view drawn and shared (`Share.image`): what it says.
    SharedView(String),
    /// An eSIM install, and how it turned out (ADR-044).
    ESim(String),
    /// The phone's mobile data settings.
    MobileSettings,
    /// A page in the in-app browser (`Browser.open`, ADR-043).
    Browsed(String),
    /// A hosted checkout page opened (`Browser.checkout`).
    Checkout(String),
    /// Apple Pay or Google Pay took a payment: the amount, and what for.
    Paid(String, String),
    /// A payment sheet that didn't pay: the amount, what for, and how it
    /// turned out (`cancel`, `decline`, `unavailable`).
    NotPaid(String, String, String),
    /// Bluetooth (ADR-056): scanning, connecting, a write, as said.
    Bluetooth(String),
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
            HandOff::Opened(u) | HandOff::Browsed(u) => Some(u.clone()),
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
            HandOff::Notified(title) => write!(f, "notified: {title}"),
            HandOff::Unnotified(Some(title)) => write!(f, "cancelled notification: {title}"),
            HandOff::Unnotified(None) => write!(f, "cancelled all notifications"),
            HandOff::Copied(t) => write!(f, "copied {t}"),
            HandOff::Opened(u) => write!(f, "opened {u}"),
            HandOff::Called(n) => write!(f, "called {n}"),
            HandOff::Texted { to, body } if body.is_empty() => write!(f, "texted {to}"),
            HandOff::Texted { to, body } => write!(f, "texted {to}: {body}"),
            HandOff::Review => write!(f, "asked for a review"),
            HandOff::Bought(p) => write!(f, "bought {p}"),
            HandOff::NotBought(p, how) => write!(f, "tried to buy {p}: {how}"),
            HandOff::Restored => write!(f, "restored purchases"),
            HandOff::PickedContact(Some(name)) => write!(f, "picked {name}"),
            HandOff::PickedContact(None) => write!(f, "closed the contact picker"),
            HandOff::AddedEvent(title) => write!(f, "added {title} to the calendar"),
            HandOff::Camera { video, took } => match (video, took) {
                (false, true) => write!(f, "took a photo"),
                (true, true) => write!(f, "recorded a video"),
                _ => write!(f, "closed the camera"),
            },
            HandOff::Picked { count: 0, .. } => write!(f, "closed the picker"),
            HandOff::Picked { what, count: 1 } => write!(f, "picked 1 {what}"),
            HandOff::Picked { what, count } => write!(f, "picked {count} {what}s"),
            HandOff::Scanned(Some(code)) => write!(f, "scanned {code}"),
            HandOff::Scanned(None) => write!(f, "closed the scanner"),
            HandOff::Audio(what) => write!(f, "{what}"),
            HandOff::Recording(true) => write!(f, "recording audio"),
            HandOff::Recording(false) => write!(f, "recorded audio"),
            HandOff::SignIn(p) => write!(f, "sign in with {p}"),
            HandOff::Watching(id) => write!(f, "watching {id}"),
            HandOff::StoppedWatching(id) => write!(f, "stopped watching {id}"),
            HandOff::Shared(name) => write!(f, "shared {name}"),
            HandOff::SharedText(text) => write!(f, "shared text: {text}"),
            HandOff::SharedView(words) if words.is_empty() => write!(f, "shared a picture"),
            HandOff::SharedView(words) => write!(f, "shared a picture: {words}"),
            HandOff::ESim(how) => match how.as_str() {
                "installed" => write!(f, "installed an eSIM"),
                "handedOff" => write!(f, "opened the eSIM setup"),
                "cancelled" => write!(f, "cancelled the eSIM install"),
                "failed" => write!(f, "couldn't install the eSIM"),
                _ => write!(f, "can't install an eSIM here"),
            },
            HandOff::MobileSettings => write!(f, "opened mobile data settings"),
            HandOff::Browsed(u) => write!(f, "browsed {u}"),
            HandOff::Checkout(u) => write!(f, "checkout {u}"),
            HandOff::Paid(amount, label) => write!(f, "paid {amount} for {label}"),
            HandOff::NotPaid(amount, label, how) => {
                write!(f, "tried to pay {amount} for {label}: {how}")
            }
            HandOff::Bluetooth(said) => write!(f, "{said}"),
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

use twila_vm::value::url_encode as escape;

#[derive(Default)]
pub struct StandIn {
    /// Each permission's status, when not `notAsked`.
    permissions: HashMap<String, String>,
    pub handed_off: Vec<HandOff>,
    /// What's in the phone's calendar (`app.addEvent`): start and end in
    /// seconds since 1970, and the event as JSON, earliest first.
    pub(crate) events: Vec<(f64, f64, String)>,
    /// What `Location.name` answers, as JSON (`app.setPlace`).
    pub(crate) place: Option<String>,
    clipboard: Option<String>,
    /// The store, contact picker and calendar (ADR-036).
    pub store: crate::purchases::StoreStandIn,
    /// Where the phone is: latitude, longitude, accuracy in metres
    /// (`app.setLocation`). None: it can't tell.
    pub location: Option<(f64, f64, f64)>,
    /// What the camera and pickers give (`app.willPick`); none: samples.
    pub picks: Option<Vec<String>>,
    /// The code the scanner reads (`app.willScan`); none: it's closed.
    pub code: Option<String>,
    /// Where sample files go. None: a folder in the system's temporary one.
    pub samples: Option<PathBuf>,
    /// Sample files made so far, for their numbers.
    made: usize,
    /// Notifications scheduled so far, for their ids.
    notified: usize,
    /// Each pending notification's id and what `notified:` said.
    pending: Vec<(String, String)>,
    /// What's playing, where it is in seconds, and whether it's paused.
    playing: Option<(String, f64, bool)>,
    recording: bool,
    /// The browser answers the camera, pickers and the scanner (the web
    /// preview): they aren't the stand-in's.
    pub browser: bool,
    /// How sign-ins turn out, by provider.
    sign_ins: HashMap<String, SignInAnswer>,
    /// How eSIM installs turn out (`app.willInstallESim`); none:
    /// installed.
    esim: Option<String>,
    /// How payment sheets turn out (`app.willPay`): the outcome and the
    /// token. None: a test didn't say (ADR-043).
    pub pay: Option<(String, String)>,
    /// Where checkout pages come back to (`app.willCheckout`): none
    /// inside closes them. None: a test didn't say.
    pub checkout: Option<Option<String>>,
    /// The radio and the Bluetooth devices nearby (ADR-056).
    pub ble: crate::bluetooth::FakeBle,
}

/// Sample files the camera and pickers give in tests.
const SAMPLE_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x08, 0x02, 0x00, 0x00, 0x00, 0x4b, 0x6d, 0x29,
    0xdc, 0x00, 0x00, 0x00, 0x11, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x90, 0xcf, 0x8f, 0xc2,
    0x8a, 0x18, 0x86, 0x96, 0x04, 0x00, 0x9b, 0x52, 0x3a, 0x01, 0xc7, 0xb1, 0xbe, 0x47, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];
const SAMPLE_PDF: &str = "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n";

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

    /// A test says how eSIM installs turn out: one of [`ESIM_OUTCOMES`].
    pub fn will_install_esim(&mut self, outcome: &str) -> Result<(), String> {
        let outcome = outcome.trim_start_matches('.');
        if !ESIM_OUTCOMES.contains(&outcome) {
            return Err(format!(
                "an eSIM install turns out `.installed`, `.handedOff`, `.cancelled`, `.failed` or `.unsupported`, not `{outcome}`"
            ));
        }
        self.esim = Some(outcome.into());
        Ok(())
    }

    /// Ask for `kind`: the prompt shows if it wasn't asked before, and the
    /// person allows it. True when it's allowed.
    pub fn ask(&mut self, kind: &str) -> bool {
        // The phone asks for location while in use first (ADR-037).
        if kind == "locationAlways" && !self.ask("location") {
            return false;
        }
        if self.status(kind) == "notAsked" {
            self.handed_off.push(HandOff::Asked(kind.into()));
            self.permissions.insert(kind.into(), "granted".into());
        }
        self.status(kind) == "granted"
    }

    /// Answer `module.name` with `args` (a JSON object): the reply as JSON,
    /// or `None` when it isn't the stand-in's to answer.
    /// The events between two moments (ISO 8601), as a JSON list.
    fn calendar_events(&self, from: &str, to: &str) -> String {
        let at = |s: &str| twila_vm::json::parse_iso(s).unwrap_or(0.0);
        let (from, to) = (at(from), at(to));
        let found: Vec<&str> = self
            .events
            .iter()
            .filter(|(starts, ends, _)| *starts < to && (*ends > from || *starts >= from))
            .map(|e| e.2.as_str())
            .collect();
        format!("[{}]", found.join(","))
    }

    /// A test's `app.addEvent(...)`: an event in the phone's calendar.
    pub fn add_event(&mut self, title: &str, starts: f64, ends: f64, all_day: bool, place: &str) {
        let json = twila_vm::json::quote;
        let id = self.events.len() + 1;
        let place = if place.is_empty() {
            "null".to_string()
        } else {
            json(place)
        };
        let event = format!(
            "{{\"id\":\"event-{id}\",\"title\":{},\"starts\":{},\"ends\":{},\"allDay\":{all_day},\"place\":{place},\"notes\":null,\"calendar\":\"Home\",\"repeats\":false}}",
            json(title),
            json(&twila_vm::json::iso(starts)),
            json(&twila_vm::json::iso(ends)),
        );
        self.events.push((starts, ends, event));
        self.events.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    /// A test's `app.setPlace(...)`: what `Location.name` answers.
    pub fn set_place(&mut self, city: &str, country: &str, code: &str, name: &str) {
        let json = twila_vm::json::quote;
        self.place = Some(format!(
            "{{\"name\":{},\"area\":null,\"city\":{},\"region\":null,\"country\":{},\"countryCode\":{}}}",
            if name.is_empty() {
                "null".into()
            } else {
                json(name)
            },
            json(city),
            json(country),
            json(code)
        ));
    }

    pub fn answer(&mut self, module: &str, name: &str, args: &str) -> Option<String> {
        let parsed = twila_vm::json::parse(args);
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
        let json = |s: &str| twila_vm::json::quote(s);
        let field = |key: &str| match &parsed {
            Some(Value::Map(kv)) => kv
                .iter()
                .find(|e| e.0.as_str() == Some(key))
                .map(|e| e.1.clone()),
            _ => None,
        };
        let num = |key: &str| field(key).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let int = |key: &str| field(key).and_then(|v| v.as_int()).unwrap_or(1);
        let list = |key: &str| -> Vec<String> {
            match field(key) {
                Some(Value::List(items)) => items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect(),
                _ => Vec::new(),
            }
        };
        Some(match (module, name) {
            ("permissions", "status") => json(self.status(&arg("kind"))),
            ("permissions", "ask") => self.ask(&arg("kind")).to_string(),
            ("notifications", "ask") => self.ask("notifications").to_string(),
            // Shown when allowed, as the phone does; either way the test
            // sees what the app tried to say.
            ("notifications", "schedule") => {
                // `every: .day` shows as "Water (every day)".
                let every = arg("every");
                let title = arg("title");
                let said = if every.is_empty() {
                    title
                } else {
                    format!("{title} (every {every})")
                };
                self.handed_off.push(HandOff::Notified(said.clone()));
                self.notified += 1;
                let id = format!("notification-{}", self.notified);
                self.pending.push((id.clone(), said));
                json(&id)
            }
            // A test sees which reminder went: "cancelled notification:
            // Water (every day)". An id that isn't pending does nothing.
            ("notifications", "cancel") => {
                let id = arg("id");
                if let Some(i) = self.pending.iter().position(|p| p.0 == id) {
                    let (_, said) = self.pending.remove(i);
                    self.handed_off.push(HandOff::Unnotified(Some(said)));
                }
                "null".into()
            }
            ("notifications", "cancelAll") => {
                self.pending.clear();
                self.handed_off.push(HandOff::Unnotified(None));
                "null".into()
            }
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
            ("phone", "hideKeyboard") => "null".into(),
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
            ("calendar", "events") => {
                if self.ask("calendar") {
                    self.calendar_events(&arg("from"), &arg("to"))
                } else {
                    "[]".into()
                }
            }
            ("location", "name") => self.place.clone().unwrap_or_else(|| "null".into()),
            // The same picture: tests and the browser draw none.
            ("picture", "crop" | "cutout") => json(&arg("path")),
            ("camera", "available") => "true".into(),
            ("store" | "contacts" | "calendar", _) => {
                return self
                    .store
                    .answer(module, name, parsed.as_ref(), &mut self.handed_off);
            }
            ("share", "text") => {
                let shared = [arg("text"), arg("url")]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                self.handed_off.push(HandOff::SharedText(shared));
                "true".into()
            }
            ("share", "file") => {
                let path = arg("path");
                let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                self.handed_off.push(HandOff::Shared(name));
                "true".into()
            }
            ("esim", "available") => (self.esim.as_deref() != Some("unsupported")).to_string(),
            ("esim", "install") => {
                let how = self.esim.clone().unwrap_or_else(|| "installed".into());
                self.handed_off.push(HandOff::ESim(how.clone()));
                json(&how)
            }
            ("esim", "openSettings") => {
                self.handed_off.push(HandOff::MobileSettings);
                "null".into()
            }
            ("location", "current") => {
                let allowed = self.ask("location");
                match self.location {
                    Some((lat, lng, acc)) if allowed => location_json(lat, lng, acc),
                    _ => "null".into(),
                }
            }
            _ if self.browser
                && matches!(
                    (module, name),
                    ("camera", _) | ("photos", "pick") | ("files", "pick") | ("scanner", "scan")
                ) =>
            {
                return None;
            }
            ("camera", "takePhoto" | "recordVideo" | "capture") => {
                let video = name == "recordVideo";
                let allowed = self.ask("camera") && (!video || self.ask("microphone"));
                let file = if allowed {
                    self.pick(if video { "video" } else { "photo" }, 1).pop()
                } else {
                    None
                };
                self.handed_off.push(HandOff::Camera {
                    video,
                    took: file.is_some(),
                });
                file.map_or("null".into(), |f| json(&f))
            }
            ("photos", "pick") => {
                let (sample, what) = match arg("kind").as_str() {
                    "videos" => ("video", "video"),
                    "any" => ("photo", "item"),
                    _ => ("photo", "image"),
                };
                let files = self.pick(sample, int("limit"));
                self.picked(what, files)
            }
            ("files", "pick") => {
                let sample = match list("types").first().map(String::as_str) {
                    Some("image") => "photo",
                    Some("video") => "video",
                    Some("audio") => "audio",
                    Some("text") => "notes",
                    _ => "document",
                };
                let files = self.pick(sample, int("limit"));
                self.picked("file", files)
            }
            ("scanner", "scan") => {
                let code = if self.ask("camera") {
                    self.code.clone()
                } else {
                    None
                };
                self.handed_off.push(HandOff::Scanned(code.clone()));
                code.map_or("null".into(), |c| json(&c))
            }
            ("audio", "play") => {
                let source = arg("source");
                self.handed_off
                    .push(HandOff::Audio(format!("playing {source}")));
                self.playing = Some((source, 0.0, false));
                "null".into()
            }
            ("audio", "pause" | "resume") => {
                if let Some(p) = self.playing.as_mut()
                    && p.2 != (name == "pause")
                {
                    p.2 = name == "pause";
                    let what = if p.2 { "paused" } else { "resumed" };
                    self.handed_off
                        .push(HandOff::Audio(format!("{what} audio")));
                }
                "null".into()
            }
            ("audio", "stop") => {
                if self.playing.take().is_some() {
                    self.handed_off.push(HandOff::Audio("stopped audio".into()));
                }
                "null".into()
            }
            ("audio", "seek") => {
                if let Some(p) = self.playing.as_mut() {
                    p.1 = num("to").max(0.0);
                }
                "null".into()
            }
            ("audio", "position") => self.playing.as_ref().map_or(0.0, |p| p.1).to_string(),
            ("audio", "duration") => "0".into(),
            ("audio", "record") => {
                let ok = self.ask("microphone");
                if ok && !self.recording {
                    self.recording = true;
                    self.handed_off.push(HandOff::Recording(true));
                }
                ok.to_string()
            }
            ("audio", "stopRecording") => {
                if !std::mem::take(&mut self.recording) {
                    return Some("null".into());
                }
                self.handed_off.push(HandOff::Recording(false));
                match self.pick("recording", 1).pop() {
                    Some(f) => json(&f),
                    None => "null".into(),
                }
            }
            _ => return None,
        })
    }

    /// Note a picker's answer, as JSON.
    fn picked(&mut self, what: &'static str, files: Vec<String>) -> String {
        self.handed_off.push(HandOff::Picked {
            what,
            count: files.len(),
        });
        let items: Vec<String> = files.iter().map(|f| twila_vm::json::quote(f)).collect();
        format!("[{}]", items.join(","))
    }

    /// What the person picks, at most `limit`: `app.willPick`'s files, or
    /// a sample file of `kind`.
    fn pick(&mut self, kind: &str, limit: i64) -> Vec<String> {
        let limit = usize::try_from(limit).unwrap_or(1).max(1);
        if let Some(p) = &self.picks {
            return p.iter().take(limit).cloned().collect();
        }
        self.made += 1;
        let (ext, bytes): (&str, &[u8]) = match kind {
            "photo" => ("png", SAMPLE_PNG),
            "video" => ("mp4", b"sample video"),
            "audio" | "recording" => ("m4a", b"sample audio"),
            "notes" => ("txt", b"A sample note.\n"),
            _ => ("pdf", SAMPLE_PDF.as_bytes()),
        };
        let name = format!("{kind}-{}.{ext}", self.made);
        let dir = self.samples.clone().unwrap_or_else(|| {
            std::env::temp_dir().join(format!("twila-samples-{}", std::process::id()))
        });
        let path = dir.join(&name);
        // Best effort: a test reads the name; a missing file shows as a
        // picture that can't load.
        let _ = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, bytes));
        vec![path.display().to_string()]
    }
}

/// A driver's `location <latitude> <longitude> [accuracy]`, as numbers.
pub fn place(lat: &str, lng: &str, rest: &[&str]) -> Result<(f64, f64, f64), String> {
    let num = |s: &str, what: &str, max: f64| match s.parse::<f64>() {
        Ok(x) if x.abs() <= max => Ok(x),
        _ => Err(format!("`{s}` isn't a {what}")),
    };
    Ok((
        num(lat, "latitude (-90 to 90)", 90.0)?,
        num(lng, "longitude (-180 to 180)", 180.0)?,
        match rest.first() {
            Some(a) => num(a, "number of metres", f64::MAX)?,
            None => 0.0,
        },
    ))
}

/// A place as a native reply: what `Shape::Location` fits.
pub fn location_json(lat: f64, lng: f64, accuracy: f64) -> String {
    format!("{{\"latitude\":{lat},\"longitude\":{lng},\"accuracy\":{accuracy}}}")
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
        assert!(s.set_permission("nfc", "denied").is_err());
        assert!(s.set_permission("camera", "maybe").is_err());
    }

    #[test]
    fn a_repeating_notification_says_how_often() {
        let mut s = StandIn::default();
        s.answer(
            "notifications",
            "schedule",
            r#"{"title":"Water","body":"","after":60,"every":"day"}"#,
        );
        s.answer(
            "notifications",
            "schedule",
            r#"{"title":"Once","body":"","after":60,"every":null}"#,
        );
        let said: Vec<String> = s.handed_off.iter().map(|h| h.to_string()).collect();
        assert_eq!(said, ["notified: Water (every day)", "notified: Once"]);
    }

    #[test]
    fn a_cancelled_notification_says_which() {
        let mut s = StandIn::default();
        let water = s
            .answer(
                "notifications",
                "schedule",
                r#"{"title":"Water","body":"","after":60,"every":"day"}"#,
            )
            .unwrap();
        s.answer("notifications", "schedule", r#"{"title":"Once"}"#);
        let cancel = format!(r#"{{"id":{water}}}"#);
        s.answer("notifications", "cancel", &cancel);
        // Again: it's gone, so nothing.
        s.answer("notifications", "cancel", &cancel);
        s.answer("notifications", "cancelAll", "{}");
        let said: Vec<String> = s.handed_off.iter().map(|h| h.to_string()).collect();
        assert_eq!(
            said,
            [
                "notified: Water (every day)",
                "notified: Once",
                "cancelled notification: Water (every day)",
                "cancelled all notifications"
            ]
        );
    }

    #[test]
    fn a_scheduled_notification_shows_in_what_was_handed_off() {
        let mut s = StandIn::default();
        let first = s.answer(
            "notifications",
            "schedule",
            r#"{"title":"Kofi is nearly there","body":"A minute away","after":1}"#,
        );
        let second = s.answer("notifications", "schedule", r#"{"title":"Here"}"#);
        assert_ne!(first, second);
        let said: Vec<String> = s.handed_off.iter().map(|h| h.to_string()).collect();
        assert_eq!(said, ["notified: Kofi is nearly there", "notified: Here"]);
        assert_eq!(s.handed_off[0].url(), None);
    }

    #[test]
    fn hand_offs_read_plainly_and_open_in_a_browser() {
        let mut s = StandIn::default();
        s.answer("clipboard", "copy", r#"{"text":"1020"}"#);
        assert_eq!(s.answer("clipboard", "text", "{}").unwrap(), "\"1020\"");
        s.answer("phone", "text", r#"{"to":"1515","body":"BAL now"}"#);
        s.answer("phone", "call", r#"{"number":"+233 302 000 000"}"#);
        let shared = s.answer(
            "share",
            "text",
            r#"{"text":"Paid","url":"https://x.example/r"}"#,
        );
        assert_eq!(shared.unwrap(), "true");
        s.answer("share", "text", r#"{"text":"Hi","url":null}"#);
        let said: Vec<String> = s.handed_off.iter().map(|h| h.to_string()).collect();
        assert_eq!(
            said,
            [
                "copied 1020",
                "texted 1515: BAL now",
                "called +233 302 000 000",
                "shared text: Paid https://x.example/r",
                "shared text: Hi"
            ]
        );
        assert_eq!(s.handed_off[1].url().unwrap(), "sms:1515?body=BAL%20now");
        assert_eq!(s.handed_off[2].url().unwrap(), "tel:+233302000000");
        assert_eq!(s.answer("http", "get", "{}"), None);
    }

    #[test]
    fn samples_are_real_files_and_a_test_can_choose_or_cancel() {
        let dir = std::env::temp_dir().join(format!("twila-standin-test-{}", std::process::id()));
        let mut s = StandIn {
            samples: Some(dir.clone()),
            ..Default::default()
        };
        let reply = s
            .answer("photos", "pick", r#"{"kind":"images","limit":3}"#)
            .unwrap();
        let path = dir.join("photo-1.png");
        assert_eq!(
            reply,
            format!("[{}]", twila_vm::json::quote(&path.display().to_string()))
        );
        assert_eq!(&std::fs::read(&path).unwrap()[..4], b"\x89PNG");
        s.picks = Some(vec!["a.pdf".into(), "b.pdf".into()]);
        assert_eq!(
            s.answer("files", "pick", r#"{"types":["pdf"],"limit":1}"#)
                .unwrap(),
            r#"["a.pdf"]"#
        );
        s.picks = Some(Vec::new());
        assert_eq!(s.answer("camera", "takePhoto", "{}").unwrap(), "null");
        let said: Vec<String> = s.handed_off.iter().map(|h| h.to_string()).collect();
        assert_eq!(
            said,
            [
                "picked 1 image",
                "picked 1 file",
                "asked for camera",
                "closed the camera"
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_driver_says_where_the_phone_is() {
        assert_eq!(place("5.6", "-0.19", &[]).unwrap(), (5.6, -0.19, 0.0));
        assert_eq!(place("5.6", "-0.19", &["12"]).unwrap(), (5.6, -0.19, 12.0));
        assert!(place("95", "0", &[]).is_err());
        assert!(place("north", "0", &[]).is_err());
    }
}
