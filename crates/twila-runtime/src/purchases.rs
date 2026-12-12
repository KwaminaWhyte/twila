//! In-app purchases, the contact picker and the calendar editor (ADR-036).
//!
//! On a phone the host answers `Store.products`, `buy`, `entitlements` and
//! `restore` with StoreKit 2 or Google Play Billing, `Contacts.pick` with
//! the system picker and `Calendar.add` with the system editor. Where no
//! phone answers (headless runs, the web preview, every `twila test`), the
//! stand-in plays the store: it sells any product, each buy goes through
//! unless a test said otherwise (`app.willBuy(.pending)`), and what the app
//! did shows in `app.handedOff()` ("bought ridge.premium").
//!
//! A purchase that completes outside `Store.buy` (a parent approves it, a
//! payment clears, a subscription renews) comes to the app's
//! `on purchase(t)`: from the host through [`Runtime::device_event`], or from
//! a test's `app.completePurchase(...)`.

use twila_vm::Value;
use twila_vm::mir::Shape;

use crate::Runtime;
use crate::standin::HandOff;

/// `PurchaseStatus`'s cases.
pub const OUTCOMES: &[&str] = &["purchased", "pending", "cancelled", "failed"];

/// The store, the contact picker and the calendar where the runtime
/// stands in for the phone.
#[derive(Default)]
pub struct StoreStandIn {
    /// The product ids the store sells (`app.products([...])`); `None`:
    /// any id asked for.
    products: Option<Vec<String>>,
    /// How a buy turns out (`app.willBuy(...)`); `None`: it goes through.
    outcome: Option<String>,
    /// What the person owns, as transactions (JSON), oldest first.
    owned: Vec<(String, String)>,
    /// Transactions made so far, for their ids.
    made: u32,
    /// Who the person picks next in the contact picker (`app.willPickContact`).
    pick: Option<(String, String)>,
    /// The time now, seconds since 1970: the runtime's clock, which a
    /// test can move.
    pub now: f64,
}

impl StoreStandIn {
    /// A new transaction for `product`, as JSON; the person owns it.
    fn transaction(&mut self, product: &str) -> String {
        self.made += 1;
        let n = self.made;
        let json = format!(
            "{{\"id\":\"test-{n}\",\"product\":{},\"at\":{},\"expires\":null,\"receipt\":\"test-receipt-{n}\",\"store\":\"test\"}}",
            twila_vm::json::quote(product),
            twila_vm::value::float(self.now),
        );
        self.owned.retain(|(p, _)| p != product);
        self.owned.push((product.to_string(), json.clone()));
        json
    }

    fn owned(&self) -> String {
        let all: Vec<&str> = self.owned.iter().map(|(_, j)| j.as_str()).collect();
        format!("[{}]", all.join(","))
    }

    fn sells(&self, id: &str) -> bool {
        self.products
            .as_ref()
            .is_none_or(|ids| ids.iter().any(|p| p == id))
    }

    /// Answer `store`, `contacts` and `calendar` calls; `None` for others.
    pub fn answer(
        &mut self,
        module: &str,
        name: &str,
        args: Option<&Value>,
        handed_off: &mut Vec<HandOff>,
    ) -> Option<String> {
        let arg = |key: &str| -> Option<Value> {
            match args {
                Some(Value::Map(kv)) => kv
                    .iter()
                    .find(|e| e.0.as_str() == Some(key))
                    .map(|e| e.1.clone()),
                _ => None,
            }
        };
        let text = |v: Option<Value>| v.and_then(|v| v.as_str().map(str::to_string));
        let quote = twila_vm::json::quote;
        Some(match (module, name) {
            ("store", "products") => {
                let ids: Vec<String> = match arg("ids") {
                    Some(Value::List(l)) => l
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect(),
                    _ => Vec::new(),
                };
                let products: Vec<String> = ids
                    .iter()
                    .filter(|id| self.sells(id))
                    .map(|id| {
                        format!(
                            "{{\"id\":{0},\"title\":{0},\"description\":\"\",\"price\":\"$0.99\",\"period\":null}}",
                            quote(id)
                        )
                    })
                    .collect();
                format!("[{}]", products.join(","))
            }
            ("store", "buy") => {
                let product = match arg("product") {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .find(|e| e.0.as_str() == Some("id"))
                        .and_then(|e| e.1.as_str().map(str::to_string))
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                let outcome = if self.sells(&product) {
                    self.outcome.clone().unwrap_or_else(|| "purchased".into())
                } else {
                    "failed".into()
                };
                if outcome == "purchased" {
                    handed_off.push(HandOff::Bought(product.clone()));
                    let t = self.transaction(&product);
                    format!("{{\"status\":\"purchased\",\"transaction\":{t},\"error\":null}}")
                } else {
                    handed_off.push(HandOff::NotBought(product.clone(), outcome.clone()));
                    let error = match outcome.as_str() {
                        "failed" if !self.sells(&product) => {
                            quote(&format!("The store doesn't sell {product}"))
                        }
                        "failed" => quote("The store couldn't take the payment"),
                        _ => "null".into(),
                    };
                    format!(
                        "{{\"status\":{},\"transaction\":null,\"error\":{error}}}",
                        quote(&outcome)
                    )
                }
            }
            ("store", "entitlements") => self.owned(),
            ("store", "restore") => {
                handed_off.push(HandOff::Restored);
                self.owned()
            }
            ("contacts", "pick") => match self.pick.take() {
                Some((name, phone)) => {
                    handed_off.push(HandOff::PickedContact(Some(name.clone())));
                    format!("{{\"name\":{},\"phone\":{}}}", quote(&name), quote(&phone))
                }
                None => {
                    handed_off.push(HandOff::PickedContact(None));
                    "null".into()
                }
            },
            ("calendar", "add") => {
                handed_off.push(HandOff::AddedEvent(text(arg("title")).unwrap_or_default()));
                "true".into()
            }
            _ => return None,
        })
    }
}

impl Runtime {
    /// The time `date.now()` gives: the wall clock, or a test's.
    pub(crate) fn now_secs(&self) -> f64 {
        let now = self.clock.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0.0, |d| d.as_secs_f64())
        });
        now + self.skipped
    }

    fn store_stand_in(&mut self) -> &mut StoreStandIn {
        &mut self.stand_in.get_or_insert_with(Default::default).store
    }

    /// A test's `app.products([...])`: the store sells only these ids.
    pub fn set_products(&mut self, ids: Vec<String>) {
        self.store_stand_in().products = Some(ids);
    }

    /// A test's `app.willBuy(outcome)`: how each `Store.buy` turns out.
    pub fn set_will_buy(&mut self, outcome: &str) -> Result<(), String> {
        let outcome = outcome.trim_start_matches('.');
        if !OUTCOMES.contains(&outcome) {
            return Err(format!(
                "a purchase is `.purchased`, `.pending`, `.cancelled` or `.failed`, not `{outcome}`"
            ));
        }
        self.store_stand_in().outcome = Some(outcome.to_string());
        Ok(())
    }

    /// A test's `app.willPickContact(name, phone:)`: who the person picks the
    /// next time the app shows the contact picker.
    pub fn set_will_pick(&mut self, name: &str, phone: &str) {
        self.store_stand_in().pick = Some((name.to_string(), phone.to_string()));
    }

    /// `addEvent` and `setPlace` from a test or `twila drive`, as words:
    /// `addEvent <title> <starts> <ends> [all-day] [place]` (seconds since
    /// 1970), `setPlace <city> <country> [code] [name]`.
    pub fn stand_in_word(&mut self, words: &[&str]) -> Result<String, String> {
        let s = self.stand_in.get_or_insert_with(Default::default);
        match words {
            ["addEvent", title, starts, ends, rest @ ..] => {
                let at = |t: &str| {
                    t.parse::<f64>()
                        .map_err(|_| format!("\"{t}\" isn't a time in seconds since 1970"))
                };
                let all_day = rest.first() == Some(&"true");
                let place = rest.get(1).copied().unwrap_or_default();
                s.add_event(title, at(starts)?, at(ends)?, all_day, place);
                Ok(format!("{title} is in the calendar\n"))
            }
            ["setPlace", city, country, rest @ ..] => {
                let word = |i: usize| rest.get(i).copied().unwrap_or_default();
                s.set_place(city, country, word(0), word(1));
                Ok(format!("places are in {city}\n"))
            }
            _ => Err("addEvent <title> <starts> <ends>, or setPlace <city> <country>".into()),
        }
    }

    /// A test's `app.completePurchase(product)`: bought outside
    /// `Store.buy`, as when a parent approves it. The person owns it, and
    /// the app's `on purchase(t)` runs.
    pub fn complete_purchase(&mut self, product: &str) -> Result<(), String> {
        let now = self.now_secs();
        let s = self.stand_in.get_or_insert_with(Default::default);
        s.store.now = now;
        let json = s.store.transaction(product);
        s.handed_off.push(HandOff::Bought(product.to_string()));
        self.purchase_event(&json)
    }

    /// The phone says a purchase completed outside `Store.buy`
    /// (`device_event("purchase", ...)`): the app's `on purchase(t)` runs
    /// with the transaction. An app without the handler ignores it.
    pub(crate) fn purchase_event(&mut self, json: &str) -> Result<(), String> {
        let event = "purchase";
        // The shape of a `Transaction`, as `Store.entitlements` gives a
        // list of them.
        let shape = match self
            .vm
            .module
            .program
            .native("store", "entitlements")
            .and_then(|d| d.ret.clone())
        {
            Some(Shape::List(s)) => *s,
            _ => Shape::Any,
        };
        self.log.push(format!("app event {event} {json}"));
        let Some(app) = self.app else {
            return Err("the app hasn't started".into());
        };
        let ui = self.instances[&app].ui;
        let Some(h) = self.vm.module.program.ui(ui).handler(event) else {
            return Ok(());
        };
        let parsed = twila_vm::json::parse(json)
            .ok_or_else(|| format!("the phone sent `{event}` with something that isn't JSON"))?;
        let vm = self.vm.clone();
        let v = twila_vm::json::fit(&vm, self, &shape, parsed, "")
            .map_err(|e| format!("the phone sent `{event}` with the wrong shape: {e}"))?;
        self.crash = None;
        self.queued.push((app, h, vec![v]));
        self.end_event();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(h: &[HandOff]) -> Vec<String> {
        h.iter().map(|h| h.to_string()).collect()
    }

    #[test]
    fn the_store_sells_buys_and_restores() {
        let mut s = StoreStandIn::default();
        let mut h = Vec::new();
        let args = |j: &str| twila_vm::json::parse(j);
        let p = s
            .answer(
                "store",
                "products",
                args(r#"{"ids":["gold"]}"#).as_ref(),
                &mut h,
            )
            .unwrap();
        assert!(p.contains("\"id\":\"gold\"") && p.contains("$0.99"));
        let buy = args(r#"{"product":{"id":"gold"}}"#);
        let r = s.answer("store", "buy", buy.as_ref(), &mut h).unwrap();
        assert!(r.starts_with("{\"status\":\"purchased\""), "{r}");
        assert!(r.contains("\"receipt\":\"test-receipt-1\""));
        s.outcome = Some("pending".into());
        let r = s.answer("store", "buy", buy.as_ref(), &mut h).unwrap();
        assert!(r.starts_with("{\"status\":\"pending\""), "{r}");
        s.products = Some(vec!["silver".into()]);
        let r = s
            .answer(
                "store",
                "products",
                args(r#"{"ids":["gold","silver"]}"#).as_ref(),
                &mut h,
            )
            .unwrap();
        assert!(!r.contains("gold") && r.contains("silver"));
        let r = s.answer("store", "restore", None, &mut h).unwrap();
        assert_eq!(r.matches("\"product\":\"gold\"").count(), 1);
        assert_eq!(
            said(&h),
            [
                "bought gold",
                "tried to buy gold: pending",
                "restored purchases"
            ]
        );
    }

    #[test]
    fn the_picker_and_the_calendar() {
        let mut s = StoreStandIn::default();
        let mut h = Vec::new();
        assert_eq!(s.answer("contacts", "pick", None, &mut h).unwrap(), "null");
        s.pick = Some(("Ama Mensah".into(), "0244 123 456".into()));
        let r = s.answer("contacts", "pick", None, &mut h).unwrap();
        assert_eq!(r, r#"{"name":"Ama Mensah","phone":"0244 123 456"}"#);
        let ev = twila_vm::json::parse(r#"{"title":"Rent due"}"#);
        assert_eq!(
            s.answer("calendar", "add", ev.as_ref(), &mut h).unwrap(),
            "true"
        );
        assert_eq!(
            said(&h),
            [
                "closed the contact picker",
                "picked Ama Mensah",
                "added Rent due to the calendar"
            ]
        );
        assert_eq!(s.answer("store", "askForReview", None, &mut h), None);
    }
}
