//! Visits, for a travel journal (ADR-044): `Location.watchVisits()` has
//! the phone follow where it goes, and the app's `on visit(place)` runs
//! each time it arrives in another city or country, with the app open,
//! behind or closed.
//!
//! The runtime keeps the switch (and the last place the app heard) in
//! storage beside stored state, and tells the phone (`location.visits`)
//! at launch and when it changes. The phone notices big moves (iOS's
//! significant changes, Android's low-power location updates), names the
//! place on the phone itself, and wakes the app through
//! [`Runtime::device_event`] (`"visit"`) with the city, the country and
//! where it was. The runtime drops a place the same as the last one, so
//! `on visit` hears arrivals, not every move. The handler runs as a woken
//! one, as `on region` does, and the phone hears when it ends.
//!
//! In tests the stand-in plays the phone: `app.visit(city:, country:)`
//! arrives somewhere, once visits are watched and `.locationAlways` is
//! allowed.

use twila_vm::{Object, Value};

use crate::Runtime;
use crate::standin::HandOff;

/// Where the switch is kept, beside stored state.
pub(crate) const KEY: &str = "twila.visits";
/// The last place `on visit` heard: `city|country code`.
pub(crate) const LAST: &str = "twila.visit.last";

/// A place the phone arrived in, as the phone names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub city: Option<String>,
    pub country: String,
    pub country_code: String,
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy: f64,
    /// Seconds since 1970, when the phone was there.
    pub at: f64,
}

impl Place {
    /// From the phone's JSON: `{"city": "Lisbon", "country": "Portugal",
    /// "countryCode": "PT", "latitude": ..., "longitude": ..., "at": ...}`.
    pub fn parse(json: &str, now: f64) -> Result<Place, String> {
        let Some(Value::Map(kv)) = twila_vm::json::parse(json) else {
            return Err(format!("a visit is a JSON object: {json}"));
        };
        let field = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
        let text = |k: &str| {
            field(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let num = |k: &str| field(k).and_then(Value::as_f64);
        let country = text("country").or_else(|| text("countryCode"));
        let Some(country) = country else {
            return Err(format!("a visit needs `country`: {json}"));
        };
        Ok(Place {
            city: text("city"),
            country_code: text("countryCode").unwrap_or_default().to_uppercase(),
            country,
            latitude: num("latitude").unwrap_or(0.0),
            longitude: num("longitude").unwrap_or(0.0),
            accuracy: num("accuracy").unwrap_or(0.0),
            at: num("at").unwrap_or(now),
        })
    }

    /// What tells one place from another: the city, and the country.
    fn key(&self) -> String {
        let country = if self.country_code.is_empty() {
            &self.country
        } else {
            &self.country_code
        };
        format!("{}|{country}", self.city.as_deref().unwrap_or(""))
    }

    /// As the app's `on visit(place)` gets it.
    fn value(&self) -> Value {
        Object::value(
            "Visit",
            vec![
                ("city", self.city.as_deref().map_or(Value::None, Value::str)),
                ("country", Value::str(&self.country)),
                ("countryCode", Value::str(&self.country_code)),
                (
                    "location",
                    twila_vm::location(self.latitude, self.longitude, self.accuracy),
                ),
                ("at", Value::Date(self.at)),
            ],
        )
    }

    /// The place as one line: `Lisbon, Portugal`.
    pub fn name(&self) -> String {
        match &self.city {
            Some(c) => format!("{c}, {}", self.country),
            None => self.country.clone(),
        }
    }
}

impl Runtime {
    /// `Location.watchVisits()` is on.
    pub fn watching_visits(&self) -> bool {
        self.storage.get(KEY).as_deref() == Some("on")
    }

    /// `Location.watchVisits`, `stopWatchingVisits` and `watchingVisits`.
    pub(crate) fn visits_call(&mut self, name: &str) -> twila_vm::Result<Value> {
        let on = match name {
            "watchingVisits" => return Ok(Value::Bool(self.watching_visits())),
            "watchVisits" => true,
            _ => false,
        };
        if on != self.watching_visits() {
            if on {
                self.storage.set(KEY, "on".into());
            } else {
                // Watching again later starts afresh: the next place is news.
                self.storage.set(KEY, String::new());
                self.storage.set(LAST, String::new());
                self.last_visit = None;
            }
            self.storage.commit();
            if let Some(s) = self.stand_in.as_mut() {
                s.handed_off.push(if on {
                    HandOff::Watching("visits".into())
                } else {
                    HandOff::StoppedWatching("visits".into())
                });
            }
            crate::invalidate(&mut self.instances);
            self.full = true;
            self.dirty = true;
            self.tell_phone_visits();
        }
        Ok(Value::Unit)
    }

    /// Tell the phone whether to follow visits.
    fn tell_phone_visits(&mut self) {
        if self.stand_in.is_some() {
            return;
        }
        let on = self.watching_visits();
        self.log
            .push(format!("visits {}", if on { "on" } else { "off" }));
        if let Some(n) = self.native.as_mut() {
            n.call(0, "location", "visits", &format!("{{\"on\":{on}}}"));
        }
    }

    /// At launch: the phone hears the switch if the app uses visits.
    pub(crate) fn launch_visits(&mut self) {
        if self.app_handler("visit").is_some() || self.watching_visits() {
            self.tell_phone_visits();
        }
    }

    /// The phone arrived somewhere (`"visit"`, from [`Place::parse`]'s
    /// JSON): the app's `on visit(place)` runs if it's another city or
    /// country than the last, and the phone hears when it's done.
    pub(crate) fn visit_event(&mut self, args: &str) -> Result<(), String> {
        let place = Place::parse(args, self.now_secs())?;
        self.arrived(place);
        Ok(())
    }

    /// The phone is at `place`.
    pub fn arrived(&mut self, place: Place) {
        if !self.watching_visits() {
            self.log.push(format!(
                "visit {}: not watched, so the phone stops",
                place.name()
            ));
            self.tell_phone_visits();
            self.woken_done("visit", true);
            self.end_event();
            return;
        }
        if self.last_visit.is_none() {
            self.last_visit = Some(self.storage.get(LAST).unwrap_or_default());
        }
        let key = place.key();
        if self.last_visit.as_deref() == Some(key.as_str()) {
            self.log
                .push(format!("visit {}: still there", place.name()));
            self.woken_done("visit", true);
            self.end_event();
            return;
        }
        self.storage.set(LAST, key.clone());
        self.storage.commit();
        self.last_visit = Some(key);
        self.log.push(format!("visit {}", place.name()));
        self.crash = None;
        self.wake("visit", vec![place.value()]);
        self.end_event();
    }

    /// A test's `app.visit(city:, country:)`: the stand-in's phone arrives
    /// there, at the place `setLocation` gave (or nowhere in particular).
    /// Nothing happens unless the app watches visits and `.locationAlways`
    /// is allowed, as on a phone.
    pub fn visit(&mut self, city: &str, country: &str, country_code: &str) {
        // In tests the stand-in answers for the phone. On a phone (`twila
        // drive visit`) there is none: the phone itself said yes or no when
        // the app asked, so a stand-in made here would answer wrongly from
        // then on.
        let (allowed, here) = match &self.stand_in {
            Some(s) => (s.status("locationAlways") == "granted", s.location),
            None => (true, None),
        };
        let (latitude, longitude, accuracy) = here.unwrap_or((0.0, 0.0, 0.0));
        if !allowed {
            self.log.push(
                "visit: `.locationAlways` isn't allowed, so the phone follows nothing".into(),
            );
            return;
        }
        let city = city.trim();
        let place = Place {
            city: (!city.is_empty()).then(|| city.to_string()),
            country: country.trim().to_string(),
            country_code: country_code.trim().to_uppercase(),
            latitude,
            longitude,
            accuracy,
            at: self.now_secs(),
        };
        if !self.watching_visits() {
            self.log.push(format!(
                "visit {}: the app doesn't watch visits",
                place.name()
            ));
            return;
        }
        self.arrived(place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_reads_from_the_phone() {
        let p = Place::parse(
            r#"{"city":"Lisbon","country":"Portugal","countryCode":"pt","latitude":38.72,"longitude":-9.14,"at":100}"#,
            5.0,
        )
        .unwrap();
        assert_eq!(p.city.as_deref(), Some("Lisbon"));
        assert_eq!(p.country_code, "PT");
        assert_eq!(p.at, 100.0);
        assert_eq!(p.key(), "Lisbon|PT");
        assert_eq!(p.name(), "Lisbon, Portugal");
        let sea = Place::parse(r#"{"city":"","countryCode":"GH"}"#, 5.0).unwrap();
        assert_eq!(sea.city, None);
        assert_eq!(sea.country, "GH");
        assert_eq!(sea.at, 5.0);
        assert!(Place::parse(r#"{"city":"Nowhere"}"#, 0.0).is_err());
        assert!(Place::parse("[]", 0.0).is_err());
    }
}
