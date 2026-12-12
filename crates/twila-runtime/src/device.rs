//! What the phone tells the app by itself, beside the connection
//! (`set_connected`) and streams: where it is, for `Location.current()` and
//! `on location` (ADR-032). The runtime follows the phone only while a view
//! with `on location` shows, and never asks for permission by itself.
//! Tests and `twila drive` move the stand-in's phone, and choose what the
//! pickers and scanner give.

use twila_vm::Value;

use crate::{InstanceId, Runtime};

impl Runtime {
    /// Start or stop the phone's location updates as views with `on
    /// location` come and go, and give the last place to any that haven't
    /// heard it. True when a handler was queued.
    pub(crate) fn follow_location(&mut self) -> bool {
        let program = &self.vm.module.program;
        let listening: Vec<(InstanceId, twila_vm::mir::FnId)> = self
            .instances
            .iter()
            .filter_map(|(id, i)| Some((*id, program.ui(i.ui).handler("location")?)))
            .collect();
        let want = !listening.is_empty();
        if want != self.watching_location {
            self.watching_location = want;
            self.log.push(format!(
                "location updates {}",
                if want { "on" } else { "off" }
            ));
            if self.stand_in.is_none()
                && let Some(n) = self.native.as_mut()
            {
                n.call(0, "location", "watch", &format!("{{\"on\":{want}}}"));
            }
        }
        // The stand-in tells where it is once location is allowed, as a
        // phone does (it never asks by itself).
        if let Some(s) = &self.stand_in
            && self.watching_location
            && s.status("location") == "granted"
            && s.location.is_some()
            && s.location != self.last_location
        {
            self.last_location = s.location;
            self.location_heard.clear();
        }
        self.location_heard
            .retain(|id| self.instances.contains_key(id));
        let Some((lat, lng, acc)) = self.last_location else {
            return false;
        };
        let mut queued = false;
        for (id, h) in listening {
            if self.location_heard.insert(id) {
                self.queued
                    .push((id, h, vec![twila_vm::location(lat, lng, acc)]));
                queued = true;
            }
        }
        queued
    }

    /// Something the phone tells the app by itself (ADR-032):
    /// `"location"` with `{"latitude":..., "longitude":..., "accuracy":...}`,
    /// where it is now; each `on location` showing hears it. `"region"`
    /// with `{"id":..., "entered":...}`: a watched region crossed (ADR-037).
    /// Push and refresh events go to `push_event` (ADR-034).
    pub fn device_event(&mut self, name: &str, args: &str) -> Result<(), String> {
        match name {
            "location" => {
                let parsed = twila_vm::json::parse(args);
                let num = |k: &str| match &parsed {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some(k))
                        .and_then(|e| e.1.as_f64()),
                    _ => None,
                };
                let (Some(lat), Some(lng)) = (num("latitude"), num("longitude")) else {
                    return Err(format!("a location needs latitude and longitude: {args}"));
                };
                self.moved_to(lat, lng, num("accuracy").unwrap_or(0.0));
                Ok(())
            }
            "region" => self.region_event(args),
            // The phone arrived in another city or country (ADR-044).
            "visit" => self.visit_event(args),
            // It stopped somewhere, or left (ADR-059).
            "stop" => self.stop_event(args),
            // A purchase that completed outside `Store.buy` (ADR-036).
            "purchase" => self.purchase_event(args),
            // A Bluetooth device found, a characteristic's value (ADR-056).
            "bluetooth.found" | "bluetooth.reading" => self.bluetooth_event(name, args),
            _ => self.push_event(name, args),
        }
    }

    /// The phone is somewhere new: `on location` handlers showing hear it.
    fn moved_to(&mut self, lat: f64, lng: f64, accuracy: f64) {
        self.last_location = Some((lat, lng, accuracy));
        self.location_heard.clear();
        self.crash = None;
        self.end_event();
    }

    /// What the camera, pickers and recorder give from now on
    /// (`app.willPick`): these files, or `[]` for cancelling.
    pub fn will_pick(&mut self, files: Vec<String>) {
        self.stand_in.get_or_insert_with(Default::default).picks = Some(files);
    }

    /// How eSIM installs turn out from now on (`app.willInstallESim`,
    /// ADR-044). Views that ask `ESim.available()` draw again.
    pub fn will_install_esim(&mut self, outcome: &str) -> Result<(), String> {
        self.stand_in
            .get_or_insert_with(Default::default)
            .will_install_esim(outcome)?;
        crate::invalidate(&mut self.instances);
        self.full = true;
        self.dirty = true;
        self.end_event();
        Ok(())
    }

    /// The code the scanner reads from now on (`app.willScan`); none
    /// closes it unread.
    pub fn will_scan(&mut self, code: Option<String>) {
        self.stand_in.get_or_insert_with(Default::default).code = code;
    }

    /// A test puts the phone at a place (`app.setLocation`): `Location.current()`
    /// gives it, and while the app follows the phone (with location
    /// allowed) each `on location` hears it.
    pub fn set_location(&mut self, lat: f64, lng: f64, accuracy: f64) {
        let s = self.stand_in.get_or_insert_with(Default::default);
        s.location = Some((lat, lng, accuracy));
        self.crash = None;
        self.end_event();
    }
}
