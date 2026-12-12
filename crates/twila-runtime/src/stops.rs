//! Stops (ADR-059): `Location.watchStops(after:)` has the phone notice
//! when it stays somewhere, and the app's `on stop(stop)` runs when it has
//! stopped and again when it leaves, with the app open, behind or closed.
//!
//! The runtime keeps the switch and the stop the phone is at now in
//! storage beside stored state, and tells the phone (`location.stops`) at
//! launch and when it changes. iOS has stops of its own (`CLVisit`);
//! Android's host works them out from rough fixes a few minutes apart.
//! Both wake the app through [`Runtime::device_event`] (`"stop"`). The
//! runtime gives a stop its id, so the arrival and the leaving are told as
//! one, and drops what's told twice.
//!
//! In tests the stand-in plays the phone: `app.stopHere(minutes:)` has
//! been where `setLocation` put it for so long, `app.leaveHere()` goes.

use twila_vm::{Object, Value};

use crate::Runtime;
use crate::standin::HandOff;

/// The switch: how many seconds count as a stop; empty when off.
pub(crate) const KEY: &str = "twila.stops";
/// The stop the phone is at: `latitude longitude accuracy arrived`.
pub(crate) const NOW: &str = "twila.stop.now";

/// How long counts as a stop unless the app says.
const AFTER: f64 = 300.0;
/// Two reports this close, in metres, are the same stop.
const SAME: f64 = 250.0;

/// Somewhere the phone stayed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy: f64,
    /// Seconds since 1970.
    pub arrived: f64,
    pub left: Option<f64>,
}

impl Stop {
    /// From the phone's JSON: `{"latitude":..., "longitude":...,
    /// "accuracy":..., "arrived":..., "left":...}`. A phone that doesn't
    /// know when it arrived leaves `arrived` out: now, then.
    pub fn parse(json: &str, now: f64) -> Result<Stop, String> {
        let Some(Value::Map(kv)) = twila_vm::json::parse(json) else {
            return Err(format!("a stop is a JSON object: {json}"));
        };
        let num = |k: &str| {
            kv.iter()
                .find(|e| e.0.as_str() == Some(k))
                .and_then(|e| e.1.as_f64())
        };
        let (Some(latitude), Some(longitude)) = (num("latitude"), num("longitude")) else {
            return Err(format!("a stop needs latitude and longitude: {json}"));
        };
        let left = num("left");
        Ok(Stop {
            latitude,
            longitude,
            accuracy: num("accuracy").unwrap_or(0.0),
            arrived: num("arrived").unwrap_or_else(|| left.unwrap_or(now)),
            left,
        })
    }

    fn kept(&self) -> String {
        format!(
            "{} {} {} {}",
            self.latitude, self.longitude, self.accuracy, self.arrived
        )
    }

    fn from_kept(text: &str) -> Option<Stop> {
        let n: Vec<f64> = text.split(' ').filter_map(|w| w.parse().ok()).collect();
        let [latitude, longitude, accuracy, arrived] = n[..] else {
            return None;
        };
        Some(Stop {
            latitude,
            longitude,
            accuracy,
            arrived,
            left: None,
        })
    }

    fn near(&self, other: &Stop) -> bool {
        let metres = 111_320.0;
        let north = (self.latitude - other.latitude) * metres;
        let east = (self.longitude - other.longitude) * metres * self.latitude.to_radians().cos();
        north.hypot(east) <= SAME
    }

    /// As the app's `on stop(stop)` gets it.
    fn value(&self, now: f64) -> Value {
        Object::value(
            "Stop",
            vec![
                // Arrivals are seconds apart at least, so this tells stops
                // apart and stays the same from arriving to leaving.
                (
                    "id",
                    Value::str(&format!("{}", self.arrived.round() as i64)),
                ),
                (
                    "location",
                    twila_vm::location(self.latitude, self.longitude, self.accuracy),
                ),
                ("arrived", Value::Date(self.arrived)),
                ("left", self.left.map_or(Value::None, Value::Date)),
                (
                    "stayed",
                    Value::Duration((self.left.unwrap_or(now) - self.arrived).max(0.0)),
                ),
            ],
        )
    }
}

impl Runtime {
    /// `Location.watchStops()` is on: how many seconds count as one.
    pub fn watching_stops(&self) -> Option<f64> {
        self.storage.get(KEY)?.parse().ok()
    }

    /// `Location.watchStops`, `stopWatchingStops` and `watchingStops`.
    pub(crate) fn stops_call(&mut self, name: &str, args: &[Value]) -> twila_vm::Result<Value> {
        let before = self.watching_stops();
        let now = match name {
            "watchingStops" => return Ok(Value::Bool(before.is_some())),
            "watchStops" => Some(match args.first() {
                Some(Value::Duration(s)) => s.max(60.0),
                _ => AFTER,
            }),
            _ => None,
        };
        if now == before {
            return Ok(Value::Unit);
        }
        self.storage
            .set(KEY, now.map(|s| s.to_string()).unwrap_or_default());
        if now.is_none() {
            self.storage.set(NOW, String::new());
        }
        self.storage.commit();
        if before.is_some() != now.is_some()
            && let Some(s) = self.stand_in.as_mut()
        {
            s.handed_off.push(if now.is_some() {
                HandOff::Watching("stops".into())
            } else {
                HandOff::StoppedWatching("stops".into())
            });
        }
        crate::invalidate(&mut self.instances);
        self.full = true;
        self.dirty = true;
        self.tell_phone_stops();
        Ok(Value::Unit)
    }

    fn tell_phone_stops(&mut self) {
        if self.stand_in.is_some() {
            return;
        }
        let after = self.watching_stops();
        self.log.push(match after {
            Some(s) => format!("stops on, after {s} s"),
            None => "stops off".into(),
        });
        if let Some(n) = self.native.as_mut() {
            let args = format!(
                "{{\"on\":{},\"after\":{}}}",
                after.is_some(),
                after.unwrap_or(AFTER)
            );
            n.call(0, "location", "stops", &args);
        }
    }

    /// At launch: the phone hears the switch if the app uses stops.
    pub(crate) fn launch_stops(&mut self) {
        if self.app_handler("stop").is_some() || self.watching_stops().is_some() {
            self.tell_phone_stops();
        }
    }

    /// The phone stopped somewhere, or left (`"stop"`, [`Stop::parse`]'s
    /// JSON).
    pub(crate) fn stop_event(&mut self, args: &str) -> Result<(), String> {
        let stop = Stop::parse(args, self.now_secs())?;
        self.stopped(stop);
        Ok(())
    }

    /// The phone is stopped at `stop`, or has left it.
    pub fn stopped(&mut self, mut stop: Stop) {
        let Some(after) = self.watching_stops() else {
            self.log
                .push("stop: not watched, so the phone stops".into());
            self.tell_phone_stops();
            self.woken_done("stop", true);
            self.end_event();
            return;
        };
        let here = self.storage.get(NOW).and_then(|s| Stop::from_kept(&s));
        let known = here.filter(|h| h.near(&stop));
        let news = match (known, stop.left) {
            // Told when it arrived; only leaving is news.
            (Some(_), None) => false,
            (Some(h), Some(left)) => {
                stop.arrived = h.arrived;
                left >= h.arrived
            }
            (None, None) => true,
            // Never heard of it: worth telling if it was long enough.
            (None, Some(left)) => left - stop.arrived >= after,
        };
        if !news {
            self.log.push("stop: nothing new".into());
            self.woken_done("stop", true);
            self.end_event();
            return;
        }
        let kept = match stop.left {
            Some(_) => String::new(),
            None => stop.kept(),
        };
        self.storage.set(NOW, kept);
        self.storage.commit();
        self.log.push(format!(
            "stop {}",
            if stop.left.is_some() {
                "left"
            } else {
                "arrived"
            }
        ));
        self.crash = None;
        let now = self.now_secs();
        self.wake("stop", vec![stop.value(now)]);
        self.end_event();
    }

    /// A test's `app.stopHere(minutes:)`: the phone has been where
    /// `setLocation` put it for `minutes`.
    pub fn stop_here(&mut self, minutes: f64) {
        let Some((latitude, longitude, accuracy)) = self.stop_place("stopHere") else {
            return;
        };
        // Somewhere else than last time: it left there as it came here.
        let arrived = self.now_secs() - minutes.max(0.0) * 60.0;
        let stop = Stop {
            latitude,
            longitude,
            accuracy,
            arrived,
            left: None,
        };
        if let Some(h) = self.storage.get(NOW).and_then(|s| Stop::from_kept(&s))
            && !h.near(&stop)
        {
            self.stopped(Stop {
                left: Some(arrived.max(h.arrived)),
                ..h
            });
        }
        self.stopped(stop);
    }

    /// A test's `app.leaveHere()`: the phone goes from where it stopped.
    pub fn leave_here(&mut self) {
        if self.stop_place("leaveHere").is_none() {
            return;
        }
        match self.storage.get(NOW).and_then(|s| Stop::from_kept(&s)) {
            Some(h) => self.stopped(Stop {
                left: Some(self.now_secs()),
                ..h
            }),
            None => self.log.push("leaveHere: the phone isn't stopped".into()),
        }
    }

    /// Where the stand-in's phone is, if the app may hear of stops. On a
    /// phone (`twila drive stopHere`) there is no stand-in: the last place
    /// it heard of.
    fn stop_place(&mut self, what: &str) -> Option<(f64, f64, f64)> {
        let (allowed, at) = match &self.stand_in {
            Some(s) => (s.status("locationAlways") == "granted", s.location),
            None => (true, self.last_location),
        };
        let why = if !allowed {
            "`.locationAlways` isn't allowed, so the phone notices nothing"
        } else if self.watching_stops().is_none() {
            "the app doesn't watch stops"
        } else {
            return Some(at.unwrap_or((0.0, 0.0, 0.0)));
        };
        self.log.push(format!("{what}: {why}"));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_reads_from_the_phone_and_storage() {
        let s = Stop::parse(
            r#"{"latitude":5.55,"longitude":-0.18,"accuracy":30,"arrived":100}"#,
            500.0,
        )
        .unwrap();
        assert_eq!((s.arrived, s.left), (100.0, None));
        assert_eq!(Stop::from_kept(&s.kept()), Some(s));
        let vague = Stop::parse(r#"{"latitude":5.55,"longitude":-0.18}"#, 500.0).unwrap();
        assert_eq!(vague.arrived, 500.0);
        assert!(Stop::parse(r#"{"latitude":5.55}"#, 0.0).is_err());
        assert_eq!(Stop::from_kept(""), None);
    }

    #[test]
    fn the_same_stop_is_within_a_few_hundred_metres() {
        let osu = Stop::parse(r#"{"latitude":5.55,"longitude":-0.18}"#, 0.0).unwrap();
        let next_door = Stop {
            latitude: 5.5515,
            ..osu
        };
        let across_town = Stop {
            longitude: -0.21,
            ..osu
        };
        assert!(osu.near(&next_door));
        assert!(!osu.near(&across_town));
    }
}
