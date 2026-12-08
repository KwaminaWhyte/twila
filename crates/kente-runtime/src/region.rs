//! Regions the phone watches (ADR-037): `Location.watch(Region(...))`,
//! `Location.stopWatching(id)` and `Location.watching()`, and the app's
//! `on region(crossing)` each time the phone goes into or out of one.
//!
//! The runtime keeps the list, in storage beside stored state, and gives
//! all of it to the phone (`location.regions`) at launch and whenever it
//! changes; the phone watches them with the app closed too, and wakes the
//! app through [`Runtime::device_event`] (`"region"`). A crossing runs as
//! a woken handler, as a background refresh does: the phone is told when
//! it has finished (`background.done`), so it can put the app to sleep.
//!
//! The stand-in plays the phone in tests: moving it (`app.setLocation`)
//! into or out of a watched region runs `on region`, once
//! `.locationAlways` is allowed.

use kente_vm::{Crash, Object, Value};

use crate::Runtime;
use crate::standin::HandOff;

/// The most regions an app watches at once: iOS's limit (Android allows
/// 100), kept on both phones so an app behaves the same on each.
pub const MAX_REGIONS: usize = 20;

/// Where the list is kept, beside stored state.
pub(crate) const KEY: &str = "kente.regions";

/// A region the app watches.
#[derive(Clone, Debug, PartialEq)]
pub struct Watched {
    pub id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radius: f64,
    /// The stand-in's phone is inside it; `None` until it knows where the
    /// phone is.
    inside: Option<bool>,
}

impl Watched {
    fn value(&self) -> Value {
        kente_vm::region(
            &self.id,
            kente_vm::location(self.latitude, self.longitude, 0.0),
            self.radius,
        )
    }

    fn json(&self) -> String {
        format!(
            "{{\"id\":{},\"latitude\":{},\"longitude\":{},\"radius\":{}}}",
            kente_vm::json::quote(&self.id),
            self.latitude,
            self.longitude,
            self.radius
        )
    }

    /// From a `Region` value.
    fn from_value(v: &Value) -> Option<Watched> {
        let Value::Object(o) = v else { return None };
        let o = o.borrow();
        let num = |o: &Object, k: &str| o.get(k).and_then(Value::as_f64);
        let (latitude, longitude) = match o.get("center") {
            Some(Value::Object(c)) => {
                let c = c.borrow();
                (num(&c, "latitude")?, num(&c, "longitude")?)
            }
            _ => return None,
        };
        Some(Watched {
            id: o.get("id")?.as_str()?.to_string(),
            latitude,
            longitude,
            radius: num(&o, "radius")?,
            inside: None,
        })
    }

    /// From the phone's JSON (`{"id":..., "latitude":..., ...}`).
    fn from_json(v: &Value) -> Option<Watched> {
        let Value::Map(kv) = v else { return None };
        let field = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
        let num = |k: &str| field(k).and_then(Value::as_f64);
        Some(Watched {
            id: field("id")?.as_str()?.to_string(),
            latitude: num("latitude")?,
            longitude: num("longitude")?,
            radius: num("radius")?,
            inside: None,
        })
    }
}

/// The list as JSON: what storage keeps and the phone is given.
fn list_json(list: &[Watched]) -> String {
    let items: Vec<String> = list.iter().map(Watched::json).collect();
    format!("[{}]", items.join(","))
}

impl Runtime {
    /// The regions watched, read from storage the first time.
    fn regions(&mut self) -> &mut Vec<Watched> {
        if self.regions.is_none() {
            let text = self.storage.get(KEY).unwrap_or_default();
            let list = match kente_vm::json::parse(&text) {
                Some(Value::List(items)) => items.iter().filter_map(Watched::from_json).collect(),
                _ => Vec::new(),
            };
            self.regions = Some(list);
        }
        self.regions.as_mut().expect("loaded above")
    }

    /// `Location.watch`, `stopWatching` and `watching`.
    pub(crate) fn region_call(&mut self, name: &str, args: &[Value]) -> kente_vm::Result<Value> {
        match name {
            "watch" => {
                let w = args
                    .first()
                    .and_then(Watched::from_value)
                    .ok_or_else(|| Crash::new("`Location.watch` needs a Region"))?;
                if w.id.is_empty() {
                    return Err(Crash::new(
                        "a watched region needs an id: `Region(\"home\", center: here)`",
                    ));
                }
                if !(w.radius.is_finite() && w.radius > 0.0) {
                    return Err(Crash::new(format!(
                        "region `{}` has a radius of {}: it's metres, above 0 (100 or more works best)",
                        w.id, w.radius
                    )));
                }
                if w.latitude.abs() > 90.0 || w.longitude.abs() > 180.0 {
                    return Err(Crash::new(format!(
                        "region `{}` is centred off the Earth: latitude is -90 to 90, longitude -180 to 180",
                        w.id
                    )));
                }
                let list = self.regions();
                match list.iter().position(|r| r.id == w.id) {
                    Some(i) => list[i] = w.clone(),
                    None if list.len() >= MAX_REGIONS => {
                        return Err(Crash::new(format!(
                            "can't watch region `{}`: {MAX_REGIONS} are watched already, the most a phone allows. Stop one first with `Location.stopWatching(id)`",
                            w.id
                        )));
                    }
                    None => list.push(w.clone()),
                }
                if let Some(s) = self.stand_in.as_mut() {
                    s.handed_off.push(HandOff::Watching(w.id));
                }
                self.regions_changed();
                Ok(Value::Unit)
            }
            "stopWatching" => {
                let id = args.first().and_then(Value::as_str).unwrap_or_default();
                let list = self.regions();
                let before = list.len();
                list.retain(|r| r.id != id);
                if list.len() != before {
                    if let Some(s) = self.stand_in.as_mut() {
                        s.handed_off.push(HandOff::StoppedWatching(id.to_string()));
                    }
                    self.regions_changed();
                }
                Ok(Value::Unit)
            }
            "watching" => Ok(Value::list(
                self.regions().iter().map(Watched::value).collect(),
            )),
            _ => Err(Crash::new(format!("`Location.{name}` isn't known"))),
        }
    }

    /// The list changed: keep it, give it to the phone, and draw views
    /// that read `Location.watching()` again.
    fn regions_changed(&mut self) {
        let text = list_json(self.regions());
        self.storage.set(KEY, text);
        self.storage.commit();
        crate::invalidate(&mut self.instances);
        self.full = true;
        self.dirty = true;
        self.tell_phone_regions();
    }

    /// Give the phone every region watched, so it watches those and no
    /// others. At launch, for an app that has `on region` or watches any.
    pub(crate) fn tell_phone_regions(&mut self) {
        if self.stand_in.is_some() || self.native.is_none() {
            return;
        }
        let count = self.regions().len();
        let text = list_json(self.regions());
        self.log.push(format!(
            "watching {count} region{}",
            if count == 1 { "" } else { "s" }
        ));
        if let Some(n) = self.native.as_mut() {
            n.call(0, "location", "regions", &format!("{{\"regions\":{text}}}"));
        }
    }

    /// At launch: the phone hears the list if the app uses regions.
    pub(crate) fn launch_regions(&mut self) {
        if self.app_handler("region").is_some() || !self.regions().is_empty() {
            self.tell_phone_regions();
        }
    }

    /// The phone crossed a region: `{"id": "osu", "entered": true}`.
    pub(crate) fn region_event(&mut self, args: &str) -> Result<(), String> {
        let parsed = kente_vm::json::parse(args);
        let Some(Value::Map(kv)) = &parsed else {
            return Err(format!("a region event is a JSON object: {args}"));
        };
        let field = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
        let (Some(id), Some(Value::Bool(entered))) =
            (field("id").and_then(Value::as_str), field("entered"))
        else {
            return Err(format!("a region event needs `id` and `entered`: {args}"));
        };
        let (id, entered) = (id.to_string(), *entered);
        self.crossed(&id, entered);
        Ok(())
    }

    /// The phone went into (`entered`) or out of region `id`: the app's
    /// `on region(crossing)` runs, and the phone hears when it's done. A
    /// region the app no longer watches is dropped from the phone's list.
    pub fn crossed(&mut self, id: &str, entered: bool) {
        let Some(w) = self.regions().iter().find(|r| r.id == id).cloned() else {
            self.log
                .push(format!("region {id}: not watched, so the phone stops"));
            self.tell_phone_regions();
            self.woken_done("region", true);
            self.end_event();
            return;
        };
        self.log.push(format!(
            "region {id} {}",
            if entered { "entered" } else { "left" }
        ));
        let crossing = Object::value(
            "RegionCrossing",
            vec![
                ("id", Value::str(id)),
                ("entered", Value::Bool(entered)),
                ("region", w.value()),
            ],
        );
        self.crash = None;
        self.wake("region", vec![crossing]);
        self.end_event();
    }

    /// `kente drive region enter|leave <id>`: the phone says it crossed
    /// region `id`, as when the app is behind or closed. An error when the
    /// app doesn't watch it.
    pub fn cross(&mut self, id: &str, entered: bool) -> Result<(), String> {
        let ids: Vec<String> = self.regions().iter().map(|r| r.id.clone()).collect();
        if !ids.iter().any(|i| i == id) {
            return Err(if ids.is_empty() {
                format!("the app watches no region `{id}`: it watches none")
            } else {
                format!(
                    "the app watches no region `{id}`: it watches {}",
                    ids.join(", ")
                )
            });
        }
        self.crossed(id, entered);
        Ok(())
    }

    /// The stand-in's phone moved, or a region or `.locationAlways`
    /// changed: run `on region` for each region it went into or out of.
    /// Watching a region the phone is in counts as going in, as on a
    /// phone. True when a handler ran.
    pub(crate) fn follow_regions(&mut self) -> bool {
        let Some(s) = &self.stand_in else {
            return false;
        };
        let (Some((lat, lng, _)), true) = (s.location, s.status("locationAlways") == "granted")
        else {
            return false;
        };
        if self.regions().is_empty() {
            return false;
        }
        let mut crossed = Vec::new();
        for r in self.regions() {
            let inside = kente_vm::metres_between(lat, lng, r.latitude, r.longitude) <= r.radius;
            if r.inside != Some(inside) {
                if inside || r.inside.is_some() {
                    crossed.push((r.id.clone(), inside));
                }
                r.inside = Some(inside);
            }
        }
        for (id, entered) in &crossed {
            self.crossed(id, *entered);
        }
        !crossed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_round_trips_as_json() {
        let list = vec![Watched {
            id: "osu \"east\"".into(),
            latitude: 5.556,
            longitude: -0.182,
            radius: 150.0,
            inside: Some(true),
        }];
        let text = list_json(&list);
        let Some(Value::List(items)) = kente_vm::json::parse(&text) else {
            panic!("{text}");
        };
        let back = Watched::from_json(&items[0]).unwrap();
        assert_eq!(back.id, "osu \"east\"");
        assert_eq!(
            (back.latitude, back.longitude, back.radius),
            (5.556, -0.182, 150.0)
        );
        assert_eq!(back.inside, None);
    }
}
