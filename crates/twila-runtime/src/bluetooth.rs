//! `Bluetooth`: Bluetooth Low Energy devices nearby (ADR-056).
//!
//! The runtime checks each call's ids and bytes, writes UUIDs one way, and
//! hands the phone plain calls:
//!
//! - `bluetooth.scan {services}`: answers `null` once scanning, then sends
//!   `device_event("bluetooth.found", {id, name, rssi, services})` for
//!   each advertisement. The runtime runs `on found` once per device per
//!   scan (again when a name comes later), and stops the scan when nothing
//!   showing has `on found`.
//! - `bluetooth.stopScan {}`, `bluetooth.disconnect {device}`: nothing to
//!   answer.
//! - `bluetooth.connect {device, timeout}` (10 seconds), `bluetooth.write
//!   {device, service, characteristic, bytes}` (with a response when the
//!   characteristic gives one), `bluetooth.subscribe {...}`: `null` when
//!   done.
//! - `bluetooth.read {device, service, characteristic}`: the bytes, `[1, 2]`.
//! - A failure is `{"error": "<case>"}`, a `BluetoothError` case.
//! - `device_event("bluetooth.reading", {device, service, characteristic,
//!   bytes})`: a subscribed characteristic's new value, for `on reading`.
//!
//! Tests stand in for the phone: `app.willFind(...)` puts a device nearby,
//! `app.setCharacteristic(...)` gives it a value (heard at once when
//! subscribed), `app.setBluetooth(enabled:)` and `app.loseDevice(id)` take the
//! radio or a device away. The web preview has no Bluetooth: every call
//! fails with `.unsupported`, and the log says why.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use twila_vm::{Crash, Object, Value};

use crate::native::Answer;
use crate::standin::HandOff;
use crate::{InstanceId, Runtime, Timer};

/// `BluetoothError`'s cases.
pub const ERRORS: &[&str] = &[
    "off",
    "denied",
    "unsupported",
    "notFound",
    "disconnected",
    "failed",
];

/// Calls out on the phone, and what the scan has found.
#[derive(Default)]
pub struct BleState {
    /// A native call out: its id, the task waiting, and the call's name.
    waits: HashMap<u64, (u64, String)>,
    /// Scanning now.
    pub(crate) scanning: bool,
    /// The services the scan looks for (empty: any).
    filter: Vec<String>,
    /// Devices `on found` heard this scan, with the name it heard.
    heard: HashMap<String, Option<String>>,
}

impl BleState {
    /// A task waits on the phone (it calls back: no need to poll).
    pub(crate) fn waits_on_phone(&self, id: u64) -> bool {
        self.waits.values().any(|w| w.0 == id)
    }
}

/// A device a test put nearby (`app.willFind`).
#[derive(Clone, Debug, Default)]
pub struct FakeDevice {
    pub id: String,
    pub name: Option<String>,
    pub rssi: i64,
    pub services: Vec<String>,
    /// Each characteristic's value, by (service, characteristic).
    values: HashMap<(String, String), Vec<u8>>,
}

/// The stand-in's Bluetooth: the radio, the devices nearby, what's
/// connected and subscribed.
#[derive(Default)]
pub struct FakeBle {
    /// The radio is off (`app.setBluetooth(enabled: false)`).
    pub off: bool,
    pub devices: Vec<FakeDevice>,
    connected: HashSet<String>,
    subscribed: HashSet<(String, String, String)>,
}

impl FakeBle {
    fn device(&self, id: &str) -> Option<&FakeDevice> {
        self.devices.iter().find(|d| d.id == id)
    }

    /// What a hand-off line calls the device: its name, else its id.
    fn called(&self, id: &str) -> String {
        self.device(id)
            .and_then(|d| d.name.clone())
            .unwrap_or_else(|| id.to_string())
    }
}

/// A UUID as Twila writes it: upper case, and the short form ("180D",
/// "2A37") for the Bluetooth SIG's own, which phones write either way.
/// None when it isn't one.
pub fn uuid(text: &str) -> Option<String> {
    let t = text.trim().to_ascii_uppercase();
    let hex = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit());
    const BASE: &str = "-0000-1000-8000-00805F9B34FB";
    match t.len() {
        4 if hex(&t) => Some(t),
        8 if hex(&t) => Some(t.strip_prefix("0000").map_or(t.clone(), str::to_string)),
        36 => {
            let parts: Vec<&str> = t.split('-').collect();
            let sizes = [8, 4, 4, 4, 12];
            let ok =
                parts.len() == 5 && parts.iter().zip(sizes).all(|(p, n)| p.len() == n && hex(p));
            if !ok {
                return None;
            }
            match t.strip_suffix(BASE) {
                Some(head) if head.starts_with("0000") => Some(head[4..].to_string()),
                Some(head) => Some(head.to_string()),
                None => Some(t),
            }
        }
        _ => None,
    }
}

/// Bytes as a hand-off line shows them: `01 FF`.
fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn error(case: &str) -> Value {
    Value::Err(Rc::new(Value::Token(case.into())))
}

fn bytes_value(bytes: &[u8]) -> Value {
    Value::list(bytes.iter().map(|b| Value::Int(i64::from(*b))).collect())
}

fn device_value(d: &FakeDevice) -> Value {
    Object::value(
        "BluetoothDevice",
        vec![
            ("id", Value::str(&d.id)),
            ("name", d.name.as_deref().map_or(Value::None, Value::str)),
            ("rssi", Value::Int(d.rssi)),
            (
                "services",
                Value::list(d.services.iter().map(|s| Value::str(s)).collect()),
            ),
        ],
    )
}

fn reading_value(device: &str, service: &str, characteristic: &str, bytes: &[u8]) -> Value {
    Object::value(
        "BluetoothReading",
        vec![
            ("device", Value::str(device)),
            ("service", Value::str(service)),
            ("characteristic", Value::str(characteristic)),
            ("bytes", bytes_value(bytes)),
        ],
    )
}

/// A phone's reply as what the call gives: `null` (done), bytes for a
/// read, or `{"error": case}`.
fn replied(reply: &str, reads: bool) -> Value {
    let parsed = twila_vm::json::parse(reply);
    if let Some(Value::Map(kv)) = &parsed
        && let Some(e) = kv.iter().find(|e| e.0.as_str() == Some("error"))
    {
        let case = e.1.as_str().unwrap_or("failed");
        return error(if ERRORS.contains(&case) {
            case
        } else {
            "failed"
        });
    }
    if !reads {
        return Value::Unit;
    }
    match parsed {
        Some(Value::List(items)) => match items
            .iter()
            .map(|v| v.as_int().and_then(|n| u8::try_from(n).ok()))
            .collect::<Option<Vec<u8>>>()
        {
            Some(b) => bytes_value(&b),
            None => error("failed"),
        },
        _ => error("failed"),
    }
}

/// Text in a phone's event, by key.
fn field(v: &Value, key: &str) -> Option<Value> {
    match v {
        Value::Map(kv) => kv
            .iter()
            .find(|e| e.0.as_str() == Some(key))
            .map(|e| e.1.clone()),
        _ => None,
    }
}

fn texts(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// A test's or a call's bytes, each 0 to 255.
pub fn byte_list(v: Option<&Value>) -> Result<Vec<u8>, String> {
    let Some(Value::List(items)) = v else {
        return Ok(Vec::new());
    };
    items
        .iter()
        .map(|v| match v.as_int() {
            Some(n) => u8::try_from(n).map_err(|_| format!("a byte is 0 to 255, not {n}")),
            None => Err(format!("a byte is a whole number 0 to 255, not {v}")),
        })
        .collect()
}

impl Runtime {
    /// Answer a new task with `v` on the next tick.
    fn ble_now(&mut self, v: Value) -> Value {
        self.next_pending += 1;
        let id = self.next_pending;
        self.timers.insert(id, (self.now, Timer::Ready(v)));
        Value::Pending(id)
    }

    /// Ask the phone; answer the task when it does.
    fn ble_ask(&mut self, name: &str, args: String, reads: bool) -> Value {
        self.next_pending += 1;
        let id = self.next_pending;
        self.next_pending += 1;
        let call = self.next_pending;
        let answer = match self.native.as_mut() {
            Some(n) => n.call(call, "bluetooth", name, &args),
            None => Answer::Missing,
        };
        let v = match answer {
            Answer::Later => {
                self.ble.waits.insert(call, (id, name.to_string()));
                return Value::Pending(id);
            }
            Answer::Now(reply) => replied(&reply, reads),
            Answer::Missing => {
                self.log.push(format!(
                    "nothing here has Bluetooth, so Bluetooth.{name} fails with .unsupported"
                ));
                error("unsupported")
            }
        };
        self.ble_answer(id, name, v);
        Value::Pending(id)
    }

    /// Answer task `id`, the phone's reply to `name`: a scan that failed
    /// isn't scanning.
    fn ble_answer(&mut self, id: u64, name: &str, v: Value) {
        if name == "scan" && matches!(v, Value::Err(_)) {
            self.ble.scanning = false;
        }
        self.timers.insert(id, (self.now, Timer::Ready(v)));
    }

    /// Tell the phone something that needs no answer.
    fn ble_tell(&mut self, name: &str, args: String) {
        self.next_pending += 1;
        let call = self.next_pending;
        if let Some(n) = self.native.as_mut() {
            n.call(call, "bluetooth", name, &args);
        }
    }

    /// The phone answered call `call`: true when it was a Bluetooth one.
    pub(crate) fn ble_native_reply(&mut self, call: u64, reply: &str) -> bool {
        let Some((id, name)) = self.ble.waits.remove(&call) else {
            return false;
        };
        self.log
            .push(format!("native reply {call} (bluetooth.{name}) {reply}"));
        let v = replied(reply, name == "read");
        self.ble_answer(id, &name, v);
        true
    }

    /// `Bluetooth.scan`, `connect`, `read`...
    pub(crate) fn bluetooth_call(&mut self, name: &str, args: &[Value]) -> twila_vm::Result<Value> {
        let text = |i: usize| {
            args.get(i)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let id_of = |i: usize| -> twila_vm::Result<String> {
            let id = text(i);
            if id.trim().is_empty() {
                return Err(Crash::new(format!(
                    "`Bluetooth.{name}` needs the device's id, as `on found` gave it"
                )));
            }
            Ok(id)
        };
        let uuid_of = |i: usize, what: &str| -> twila_vm::Result<String> {
            let t = text(i);
            uuid(&t).ok_or_else(|| {
                Crash::new(format!(
                    "\"{t}\" isn't a Bluetooth {what} UUID: use the short form (\"180D\") or the full one (\"0000180D-0000-1000-8000-00805F9B34FB\")"
                ))
            })
        };
        let q = |s: &str| twila_vm::json::quote(s);
        // The web preview has no Bluetooth; say so once per kind of call.
        if self.stand_in.as_ref().is_some_and(|s| s.browser) {
            if !matches!(name, "stopScan" | "disconnect")
                && self.native_warned.insert(format!("bluetooth.{name}"))
            {
                self.log.push(format!(
                    "Bluetooth isn't in the web preview: Bluetooth.{name} fails with .unsupported. Run it on a phone, or fake devices in a test with app.willFind(...)"
                ));
            }
            return Ok(match name {
                "stopScan" | "disconnect" => Value::Unit,
                _ => self.ble_now(error("unsupported")),
            });
        }
        match name {
            "scan" => {
                let mut services = Vec::new();
                for s in texts(args.first()) {
                    services.push(uuid(&s).ok_or_else(|| {
                        Crash::new(format!("\"{s}\" isn't a Bluetooth service UUID: use the short form (\"180D\") or the full one"))
                    })?);
                }
                Ok(self.ble_scan(services))
            }
            "stopScan" => {
                self.ble_stop_scan();
                Ok(Value::Unit)
            }
            "connect" => {
                let device = id_of(0)?;
                // Long enough for a device that advertises slowly.
                let timeout = 10;
                if let Some(s) = self.stand_in.as_mut() {
                    let f = &mut s.ble;
                    let v = if f.off {
                        error("off")
                    } else if f.device(&device).is_none() {
                        error("notFound")
                    } else {
                        if f.connected.insert(device.clone()) {
                            let called = f.called(&device);
                            s.handed_off
                                .push(HandOff::Bluetooth(format!("connected to {called}")));
                        }
                        Value::Unit
                    };
                    return Ok(self.ble_now(v));
                }
                Ok(self.ble_ask(
                    "connect",
                    format!("{{\"device\":{},\"timeout\":{timeout}}}", q(&device)),
                    false,
                ))
            }
            "disconnect" => {
                let device = id_of(0)?;
                if let Some(s) = self.stand_in.as_mut() {
                    let f = &mut s.ble;
                    if f.connected.remove(&device) {
                        f.subscribed.retain(|k| k.0 != device);
                        let called = f.called(&device);
                        s.handed_off
                            .push(HandOff::Bluetooth(format!("disconnected from {called}")));
                    }
                    return Ok(Value::Unit);
                }
                self.ble_tell("disconnect", format!("{{\"device\":{}}}", q(&device)));
                Ok(Value::Unit)
            }
            "read" | "write" | "subscribe" => {
                let device = id_of(0)?;
                let service = uuid_of(1, "service")?;
                let ch = uuid_of(2, "characteristic")?;
                let bytes = if name == "write" {
                    byte_list(args.get(3)).map_err(Crash::new)?
                } else {
                    Vec::new()
                };
                if self.stand_in.is_some() {
                    return Ok(self.ble_fake(name, device, service, ch, bytes));
                }
                let mut json = format!(
                    "{{\"device\":{},\"service\":{},\"characteristic\":{}",
                    q(&device),
                    q(&service),
                    q(&ch)
                );
                if name == "write" {
                    let list: Vec<String> = bytes.iter().map(u8::to_string).collect();
                    json += &format!(",\"bytes\":[{}]", list.join(","));
                }
                json.push('}');
                Ok(self.ble_ask(name, json, name == "read"))
            }
            _ => Err(Crash::new(format!("`Bluetooth` has no `{name}`"))),
        }
    }

    fn ble_scan(&mut self, services: Vec<String>) -> Value {
        self.log.push(if services.is_empty() {
            "bluetooth scan".to_string()
        } else {
            format!("bluetooth scan for {}", services.join(", "))
        });
        if let Some(s) = self.stand_in.as_mut() {
            if s.ble.off {
                return self.ble_now(error("off"));
            }
            if !s.ask("bluetooth") {
                return self.ble_now(error("denied"));
            }
            let said = if services.is_empty() {
                "scanning for Bluetooth devices".to_string()
            } else {
                format!(
                    "scanning for Bluetooth devices with {}",
                    services.join(", ")
                )
            };
            s.handed_off.push(HandOff::Bluetooth(said));
            self.ble.scanning = true;
            self.ble.filter = services;
            self.ble.heard.clear();
            let devices = self
                .stand_in
                .as_ref()
                .map(|s| s.ble.devices.clone())
                .unwrap_or_default();
            for d in devices {
                self.ble_found(&d);
            }
            return self.ble_now(Value::Unit);
        }
        self.ble.scanning = true;
        self.ble.filter = services.clone();
        self.ble.heard.clear();
        let list: Vec<String> = services.iter().map(|s| twila_vm::json::quote(s)).collect();
        self.ble_ask(
            "scan",
            format!("{{\"services\":[{}]}}", list.join(",")),
            false,
        )
    }

    fn ble_stop_scan(&mut self) {
        if !std::mem::take(&mut self.ble.scanning) {
            return;
        }
        self.log.push("bluetooth scan stopped".into());
        if let Some(s) = self.stand_in.as_mut() {
            s.handed_off
                .push(HandOff::Bluetooth("stopped scanning".into()));
            return;
        }
        self.ble_tell("stopScan", "{}".into());
    }

    /// A read, write or subscription on the stand-in's phone.
    fn ble_fake(
        &mut self,
        name: &str,
        device: String,
        service: String,
        ch: String,
        bytes: Vec<u8>,
    ) -> Value {
        let Some(s) = self.stand_in.as_mut() else {
            return Value::Unit;
        };
        let f = &mut s.ble;
        let v = if f.off {
            error("off")
        } else if !f.connected.contains(&device) {
            error("disconnected")
        } else {
            let key = (service.clone(), ch.clone());
            let called = f.called(&device);
            let d = f.devices.iter_mut().find(|d| d.id == device);
            match (name, d) {
                (_, None) => error("disconnected"),
                ("read", Some(d)) => match d.values.get(&key) {
                    Some(b) => bytes_value(b),
                    None => error("notFound"),
                },
                ("write", Some(d)) => {
                    s.handed_off.push(HandOff::Bluetooth(format!(
                        "wrote {} to {ch} on {called}",
                        hex(&bytes)
                    )));
                    d.values.insert(key, bytes);
                    Value::Unit
                }
                (_, Some(_)) => {
                    f.subscribed.insert((device, service, ch));
                    Value::Unit
                }
            }
        };
        self.ble_now(v)
    }

    /// Run `event`'s handler on everything showing that has one.
    fn ble_hear(&mut self, event: &str, v: &Value) -> bool {
        let program = &self.vm.module.program;
        let mut listening: Vec<(InstanceId, twila_vm::mir::FnId)> = self
            .instances
            .iter()
            .filter_map(|(id, i)| Some((*id, program.ui(i.ui).handler(event)?)))
            .collect();
        listening.sort_by_key(|l| l.0.0);
        for (id, h) in &listening {
            self.queued.push((*id, *h, vec![v.clone()]));
        }
        !listening.is_empty()
    }

    /// A device found while scanning: `on found` hears it once, and again
    /// if its name came later.
    fn ble_found(&mut self, d: &FakeDevice) {
        if !self.ble.scanning {
            return;
        }
        let f = &self.ble.filter;
        if !f.is_empty() && !d.services.iter().any(|s| f.contains(s)) {
            return;
        }
        match self.ble.heard.get(&d.id) {
            Some(name) if *name == d.name || d.name.is_none() => return,
            _ => {}
        }
        self.ble.heard.insert(d.id.clone(), d.name.clone());
        self.ble_hear("found", &device_value(d));
    }

    /// The phone found a device (`"bluetooth.found"`) or a subscribed
    /// characteristic changed (`"bluetooth.reading"`).
    pub(crate) fn bluetooth_event(&mut self, name: &str, args: &str) -> Result<(), String> {
        let v = twila_vm::json::parse(args)
            .ok_or_else(|| format!("the phone sent `{name}` with something that isn't JSON"))?;
        let text = |k: &str| field(&v, k).and_then(|x| x.as_str().map(str::to_string));
        match name {
            "bluetooth.found" => {
                let id = text("id").ok_or("a device found needs its id")?;
                let services = texts(field(&v, "services").as_ref())
                    .iter()
                    .filter_map(|s| uuid(s))
                    .collect();
                let d = FakeDevice {
                    id,
                    name: text("name").filter(|n| !n.is_empty()),
                    rssi: field(&v, "rssi").and_then(|r| r.as_int()).unwrap_or(0),
                    services,
                    values: HashMap::new(),
                };
                // The phone filtered already; the filter is for the stand-in.
                let filter = std::mem::take(&mut self.ble.filter);
                self.ble_found(&d);
                self.ble.filter = filter;
            }
            "bluetooth.reading" => {
                let device = text("device").ok_or("a reading needs its device")?;
                let service = text("service").and_then(|s| uuid(&s)).unwrap_or_default();
                let ch = text("characteristic")
                    .and_then(|s| uuid(&s))
                    .ok_or("a reading needs its characteristic")?;
                let bytes = byte_list(field(&v, "bytes").as_ref())?;
                self.ble_hear("reading", &reading_value(&device, &service, &ch, &bytes));
            }
            _ => return Err(format!("no Bluetooth event `{name}`")),
        }
        self.crash = None;
        self.end_event();
        Ok(())
    }

    /// Stop scanning once nothing showing has `on found`, so a scan the
    /// app forgot doesn't run the battery down.
    pub(crate) fn follow_bluetooth(&mut self) {
        if !self.ble.scanning {
            return;
        }
        let program = &self.vm.module.program;
        let listening = self
            .instances
            .values()
            .any(|i| program.ui(i.ui).handler("found").is_some());
        if !listening {
            self.ble_stop_scan();
        }
    }

    /// A test's `app.willFind(...)`: a device nearby, found at once if the
    /// app scans.
    pub fn will_find(
        &mut self,
        id: &str,
        name: &str,
        services: &[String],
        rssi: i64,
    ) -> Result<(), String> {
        if id.trim().is_empty() {
            return Err(
                "a device nearby needs an id: `willFind(\"hr-1\", name: \"Polar H10\")`".into(),
            );
        }
        let mut uuids = Vec::new();
        for s in services {
            uuids.push(uuid(s).ok_or_else(|| format!("\"{s}\" isn't a Bluetooth service UUID"))?);
        }
        let s = self.stand_in.get_or_insert_with(Default::default);
        let f = &mut s.ble;
        let d = match f.devices.iter_mut().position(|d| d.id == id) {
            Some(i) => &mut f.devices[i],
            None => {
                f.devices.push(FakeDevice {
                    id: id.to_string(),
                    ..Default::default()
                });
                f.devices.last_mut().expect("just pushed")
            }
        };
        d.name = (!name.is_empty()).then(|| name.to_string());
        d.services = uuids;
        d.rssi = rssi;
        let d = d.clone();
        let off = f.off;
        if !off {
            self.ble_found(&d);
        }
        self.end_event();
        Ok(())
    }

    /// A test's `app.setCharacteristic(...)`: the device holds `bytes`
    /// there; a subscription hears them now.
    pub fn set_characteristic(
        &mut self,
        id: &str,
        service: &str,
        characteristic: &str,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        let service =
            uuid(service).ok_or_else(|| format!("\"{service}\" isn't a Bluetooth service UUID"))?;
        let ch = uuid(characteristic)
            .ok_or_else(|| format!("\"{characteristic}\" isn't a Bluetooth characteristic UUID"))?;
        let s = self.stand_in.get_or_insert_with(Default::default);
        let f = &mut s.ble;
        let Some(d) = f.devices.iter_mut().find(|d| d.id == id) else {
            return Err(format!(
                "no device \"{id}\" is nearby: put it there first with `willFind(\"{id}\")`"
            ));
        };
        d.values
            .insert((service.clone(), ch.clone()), bytes.clone());
        let hears = !f.off
            && f.connected.contains(id)
            && f.subscribed
                .contains(&(id.to_string(), service.clone(), ch.clone()));
        if hears {
            self.ble_hear("reading", &reading_value(id, &service, &ch, &bytes));
        }
        self.end_event();
        Ok(())
    }

    /// A test's `app.setBluetooth(enabled:)`: off, calls fail with `.off`,
    /// the scan stops and devices drop.
    pub fn set_bluetooth(&mut self, on: bool) {
        let s = self.stand_in.get_or_insert_with(Default::default);
        s.ble.off = !on;
        if !on {
            s.ble.connected.clear();
            s.ble.subscribed.clear();
            self.ble.scanning = false;
        }
        self.end_event();
    }

    /// A test's `app.loseDevice(id)`: out of range, so it drops and isn't
    /// found again.
    pub fn lose_device(&mut self, id: &str) {
        let s = self.stand_in.get_or_insert_with(Default::default);
        let f = &mut s.ble;
        f.devices.retain(|d| d.id != id);
        f.connected.remove(id);
        f.subscribed.retain(|k| k.0 != id);
        self.end_event();
    }
}

/// A test's Bluetooth call (`willFind`, `setCharacteristic`,
/// `setBluetooth`, `loseDevice`) as a drive command's words, so a phone's
/// test run says the same: `willFind hr-1 "Polar H10" -60 180D`.
pub fn drive_words(name: &str, args: &[Value]) -> Result<Vec<String>, String> {
    let text = |i: usize| match args.get(i) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let mut words = vec![name.to_string()];
    match name {
        "willFind" => {
            let rssi = args.get(4).and_then(Value::as_int).unwrap_or(-60);
            words.extend([text(1), text(2), rssi.to_string()]);
            words.extend(texts(args.get(3)));
        }
        "setCharacteristic" => {
            words.extend([text(1), text(2), text(3)]);
            words.extend(byte_list(args.get(4))?.iter().map(u8::to_string));
        }
        "setBluetooth" => {
            let on = !matches!(args.get(1), Some(Value::Bool(false)));
            words.push(if on { "on" } else { "off" }.to_string());
        }
        _ => words.push(text(1)),
    }
    Ok(words)
}

/// A drive command for Bluetooth (`twila drive`, a phone's `twila
/// test`): the reply, or `None` when it isn't one.
pub fn drive(rt: &mut Runtime, words: &[&str]) -> Option<Result<String, String>> {
    let unquote = |s: &str| s.trim_matches('"').to_string();
    Some(match words {
        ["willFind", id, rest @ ..] => {
            let name = rest.first().map(|n| unquote(n)).unwrap_or_default();
            let rssi = match rest.get(1) {
                Some(r) => match r.parse::<i64>() {
                    Ok(n) => n,
                    Err(_) => {
                        return Some(Err(format!(
                            "`{r}` isn't a signal strength in dBm, like -60"
                        )));
                    }
                },
                None => -60,
            };
            let services: Vec<String> = rest.iter().skip(2).map(|s| s.to_string()).collect();
            rt.will_find(id, &name, &services, rssi)
                .map(|()| format!("{id} is nearby\n"))
        }
        ["setCharacteristic", id, service, ch, bytes @ ..] => {
            let parsed: Result<Vec<u8>, String> = bytes
                .iter()
                .map(|b| {
                    b.parse::<u8>()
                        .map_err(|_| format!("a byte is 0 to 255, not `{b}`"))
                })
                .collect();
            match parsed {
                Ok(b) => rt
                    .set_characteristic(id, service, ch, b)
                    .map(|()| format!("{ch} on {id} is set\n")),
                Err(e) => Err(e),
            }
        }
        ["setBluetooth", on @ ("on" | "off")] => {
            rt.set_bluetooth(*on == "on");
            Ok(format!("Bluetooth is {on}\n"))
        }
        ["setBluetooth", ..] => Err("say `setBluetooth on` or `setBluetooth off`".into()),
        ["loseDevice", id] => {
            rt.lose_device(id);
            Ok(format!("{id} is out of range\n"))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_are_written_one_way() {
        assert_eq!(uuid("180d").as_deref(), Some("180D"));
        assert_eq!(uuid("0000180D").as_deref(), Some("180D"));
        assert_eq!(
            uuid("0000180d-0000-1000-8000-00805f9b34fb").as_deref(),
            Some("180D")
        );
        assert_eq!(
            uuid("6e400001-b5a3-f393-e0a9-e50e24dcca9e").as_deref(),
            Some("6E400001-B5A3-F393-E0A9-E50E24DCCA9E")
        );
        assert_eq!(uuid("heart"), None);
        assert_eq!(uuid("6e400001-b5a3-f393-e0a9"), None);
    }

    #[test]
    fn replies_become_values_or_errors() {
        assert_eq!(replied("null", false), Value::Unit);
        assert_eq!(
            replied("[1,255]", true),
            Value::list(vec![Value::Int(1), Value::Int(255)])
        );
        let said = |v: Value| format!("{v:?}");
        assert_eq!(
            said(replied(r#"{"error":"off"}"#, false)),
            said(error("off"))
        );
        assert_eq!(
            said(replied(r#"{"error":"what"}"#, false)),
            said(error("failed"))
        );
        assert_eq!(said(replied("[300]", true)), said(error("failed")));
    }

    #[test]
    fn bytes_are_checked() {
        let ok = Value::list(vec![Value::Int(0), Value::Int(255)]);
        assert_eq!(byte_list(Some(&ok)).unwrap(), vec![0, 255]);
        let bad = Value::list(vec![Value::Int(256)]);
        assert!(byte_list(Some(&bad)).unwrap_err().contains("0 to 255"));
        assert_eq!(hex(&[1, 0xff]), "01 FF");
    }
}
