//! `Browser` and `Pay`: pages over the app, hosted checkout that comes
//! back to it, and Apple Pay or Google Pay (ADR-043).
//!
//! The runtime decides what each call does and builds what the phone
//! needs; a host only shows the sheet:
//!
//! - `browser.open {url}`: the in-app browser (SFSafariViewController, a
//!   Custom Tab). Answers `null` when the person closes it.
//! - `browser.checkout {url, returnsTo, scheme}`: the sign-in browser of
//!   ADR-033 (ASWebAuthenticationSession, a Custom Tab whose return the
//!   activity catches). Answers the address it came back to, or `null`.
//! - `pay.available {...}` and `pay.request {...}`: PassKit's sheet on an
//!   iPhone, Google Pay's on Android. The runtime writes Google Pay's
//!   request JSON itself, from twila.toml's `[pay]`, so Android only
//!   passes it on. A payment answers `{token, card, network, wallet}`
//!   (iOS) or `{googlePay: "<PaymentData JSON>"}` (Android); `null` when
//!   the person closed the sheet, `{error}` when it failed.
//!
//! Where no phone answers (tests, headless runs) the stand-in plays the
//! sheets: `app.willPay(...)` and `app.willCheckout(...)` say how they turn
//! out, and a sheet a test didn't answer is closed, as with sign-in. The
//! web preview asks the person in the browser instead.

use std::collections::HashMap;
use std::rc::Rc;

use twila_vm::mir::PayConfig;
use twila_vm::{Crash, Object, Value};

use crate::native::Answer;
use crate::standin::HandOff;
use crate::{Runtime, Timer};

/// `PayOutcome`'s cases.
pub const PAY_OUTCOMES: &[&str] = &["pass", "cancel", "decline", "unavailable"];

/// Sheets out on the phone.
#[derive(Default)]
pub struct PayState {
    /// A native call out: its id, and the task waiting (its id) and on what.
    waits: HashMap<u64, (u64, Wait)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wait {
    Open,
    Checkout,
    Available,
    /// A payment sheet: the amount and label, for the log.
    Pay,
}

impl PayState {
    /// A task waits on a sheet (the host calls back: no need to poll).
    pub(crate) fn waits_on_person(&self, id: u64) -> bool {
        self.waits.values().any(|w| w.0 == id)
    }
}

fn error(message: impl Into<String>) -> Value {
    Value::Err(Rc::new(Object::value(
        "PayError",
        vec![("message", Value::str(&message.into()))],
    )))
}

fn payment(token: &str, wallet: &str, card: &str, network: &str) -> Value {
    Object::value(
        "WalletPayment",
        vec![
            ("token", Value::str(token)),
            ("wallet", Value::str(wallet)),
            ("card", Value::str(card)),
            ("network", Value::str(network)),
        ],
    )
}

/// `25.00`: an amount in whole units, with the currency's places and no
/// grouping, as Apple Pay and Google Pay take it.
pub fn plain_amount(minor: i64, currency: &str) -> String {
    let d = twila_vm::value::money_decimals(currency);
    let sign = if minor < 0 { "-" } else { "" };
    let m = minor.unsigned_abs();
    if d == 0 {
        return format!("{sign}{m}");
    }
    let scale = 10u64.pow(d);
    format!(
        "{sign}{}.{:0width$}",
        m / scale,
        m % scale,
        width = d as usize
    )
}

/// The `scheme` of `returnsTo` when it's an address in an app's own
/// scheme (`click://payment`); none for `https:` and the like, which the
/// phone gives to the browser, not back to the app.
pub fn return_scheme(returns_to: &str) -> Option<String> {
    let (scheme, rest) = returns_to.split_once(':')?;
    let ok = scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        && !rest.is_empty();
    ok.then(|| scheme.to_ascii_lowercase())
}

/// What Google Pay calls a card network.
fn google_network(n: &str) -> String {
    n.to_ascii_uppercase()
}

/// The card networks, as Google Pay's JSON list.
fn google_networks(c: &PayConfig) -> String {
    let all: Vec<String> = c
        .networks
        .iter()
        .map(|n| twila_vm::json::quote(&google_network(n)))
        .collect();
    format!("[{}]", all.join(","))
}

/// Google Pay's card method: the networks, and the gateway that makes the
/// token. `tokenized`: with the gateway (a payment), else without (asking
/// whether the phone is ready).
fn google_card(c: &PayConfig, tokenized: bool) -> String {
    let mut out = format!(
        "{{\"type\":\"CARD\",\"parameters\":{{\"allowedAuthMethods\":[\"PAN_ONLY\",\"CRYPTOGRAM_3DS\"],\"allowedCardNetworks\":{}}}",
        google_networks(c)
    );
    if tokenized {
        let params: Vec<String> = c
            .gateway
            .iter()
            .map(|(k, v)| format!("{}:{}", twila_vm::json::quote(k), twila_vm::json::quote(v)))
            .collect();
        out += &format!(
            ",\"tokenizationSpecification\":{{\"type\":\"PAYMENT_GATEWAY\",\"parameters\":{{{}}}}}",
            params.join(",")
        );
    }
    out.push('}');
    out
}

/// Google Pay's `IsReadyToPayRequest`, as JSON.
pub fn google_ready_request(c: &PayConfig) -> String {
    format!(
        "{{\"apiVersion\":2,\"apiVersionMinor\":0,\"allowedPaymentMethods\":[{}]}}",
        google_card(c, false)
    )
}

/// Google Pay's `PaymentDataRequest` for `amount` (in whole units, as
/// text) of `currency`, for `label`, as JSON.
pub fn google_payment_request(c: &PayConfig, amount: &str, currency: &str, label: &str) -> String {
    let q = twila_vm::json::quote;
    let mut merchant = format!("\"merchantName\":{}", q(&c.name));
    if !c.google_merchant.is_empty() {
        merchant += &format!(",\"merchantId\":{}", q(&c.google_merchant));
    }
    format!(
        "{{\"apiVersion\":2,\"apiVersionMinor\":0,\"merchantInfo\":{{{merchant}}},\"allowedPaymentMethods\":[{}],\"transactionInfo\":{{\"totalPriceStatus\":\"FINAL\",\"totalPrice\":{},\"currencyCode\":{},\"countryCode\":{},\"totalPriceLabel\":{}}}}}",
        google_card(c, true),
        q(amount),
        q(currency),
        q(&c.country),
        q(label),
    )
}

/// The value at `path` in parsed JSON, if it's text.
fn text_at(v: &Value, path: &[&str]) -> Option<String> {
    let mut at = v;
    for key in path {
        let Value::Map(kv) = at else {
            return None;
        };
        at = &kv.iter().find(|e| e.0.as_str() == Some(key))?.1;
    }
    at.as_str().map(str::to_string)
}

/// `VISA` as "Visa", `AMEX` as "Amex".
fn titled(network: &str) -> String {
    let lower = network.to_ascii_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(c) => c.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// A wallet's answer as what `Pay.request` gives: a `WalletPayment`,
/// `none` (closed) or a `PayError`.
pub(crate) fn paid(reply: &str) -> Value {
    let Some(v) = twila_vm::json::parse(reply) else {
        return error(format!(
            "the wallet answered with something that isn't JSON: {reply}"
        ));
    };
    if matches!(v, Value::None) {
        return Value::None;
    }
    if let Some(e) = text_at(&v, &["error"]) {
        return error(e);
    }
    // Android: Google Pay's PaymentData, as it gave it.
    if let Some(data) = text_at(&v, &["googlePay"]) {
        let Some(d) = twila_vm::json::parse(&data) else {
            return error("Google Pay answered with something that isn't JSON");
        };
        let method = ["paymentMethodData"];
        let Some(token) = text_at(&d, &[method[0], "tokenizationData", "token"]) else {
            return error("Google Pay gave no token: check twila.toml's `[pay.gateway]`");
        };
        let network = text_at(&d, &[method[0], "info", "cardNetwork"]).unwrap_or_default();
        let last4 = text_at(&d, &[method[0], "info", "cardDetails"]).unwrap_or_default();
        let card = format!("{} {last4}", titled(&network)).trim().to_string();
        return payment(&token, "googlePay", &card, &network.to_ascii_lowercase());
    }
    match text_at(&v, &["token"]) {
        Some(token) => payment(
            &token,
            &text_at(&v, &["wallet"]).unwrap_or_else(|| "applePay".into()),
            &text_at(&v, &["card"]).unwrap_or_default(),
            &text_at(&v, &["network"])
                .unwrap_or_default()
                .to_ascii_lowercase(),
        ),
        None => error("the wallet gave no token"),
    }
}

impl Runtime {
    /// Answer task `id` with `v` on the next tick (the task may not be
    /// waiting yet).
    fn sheet_done(&mut self, id: u64, v: Value) {
        self.timers.insert(id, (self.now, Timer::Ready(v)));
    }

    /// A new task id, answered now with `v`.
    fn sheet_now(&mut self, v: Value) -> Value {
        self.next_pending += 1;
        let id = self.next_pending;
        self.sheet_done(id, v);
        Value::Pending(id)
    }

    /// Ask the phone for `module.name` for a new task: its id, and what
    /// the phone did (`None` without a phone).
    fn ask_sheet(&mut self, module: &str, name: &str, args: &str, wait: Wait) -> (u64, Answer) {
        self.next_pending += 1;
        let id = self.next_pending;
        self.next_pending += 1;
        let call = self.next_pending;
        let answer = match self.native.as_mut() {
            Some(n) => n.call(call, module, name, args),
            None => Answer::Missing,
        };
        if matches!(answer, Answer::Later) {
            self.pay.waits.insert(call, (id, wait));
        }
        (id, answer)
    }

    /// `Browser.open` and `Browser.checkout`.
    pub(crate) fn browser_call(&mut self, name: &str, args: &[Value]) -> twila_vm::Result<Value> {
        let text = |i: usize| {
            args.get(i)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let url = text(0);
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return Err(Crash::new(format!(
                "`Browser.{name}` shows web pages, so it takes an address that starts https://, not \"{url}\""
            )));
        }
        match name {
            "open" => Ok(self.browse_page(url)),
            "checkout" => {
                let returns_to = text(1);
                let Some(scheme) = return_scheme(&returns_to) else {
                    return Err(Crash::new(format!(
                        "`returnsTo` is an address in the app's own scheme, like \"shop://payment\": the browser can't come back to the app at \"{returns_to}\""
                    )));
                };
                Ok(self.checkout(url, returns_to, scheme))
            }
            _ => Err(Crash::new(format!("`Browser` has no `{name}`"))),
        }
    }

    fn browse_page(&mut self, url: String) -> Value {
        self.log.push(format!("browse {url}"));
        if let Some(s) = self.stand_in.as_mut() {
            // Tests: the person reads it and closes it at once. The web
            // preview opens it in a tab (the hand-off's address).
            s.handed_off.push(HandOff::Browsed(url));
            return self.sheet_now(Value::Unit);
        }
        let args = format!("{{\"url\":{}}}", twila_vm::json::quote(&url));
        let (id, answer) = self.ask_sheet("browser", "open", &args, Wait::Open);
        match answer {
            Answer::Later => {}
            Answer::Now(_) => self.sheet_done(id, Value::Unit),
            Answer::Missing => {
                self.log.push(format!(
                    "nothing here shows a browser, so {url} wasn't shown"
                ));
                self.sheet_done(id, Value::Unit);
            }
        }
        Value::Pending(id)
    }

    fn checkout(&mut self, url: String, returns_to: String, scheme: String) -> Value {
        self.log.push(format!("checkout {url}"));
        if let Some(s) = self.stand_in.as_mut() {
            s.handed_off.push(HandOff::Checkout(url.clone()));
            // A test's `willCheckout(...)` answers before anything opens.
            if let Some(back) = s.checkout.clone() {
                let v = back.as_deref().map_or(Value::None, crate::link);
                return self.sheet_now(v);
            }
        }
        if !self.auth.browser {
            self.log.push(format!(
                "checkout at {url} is closed: a test says where it comes back to with app.willCheckout(returning: \"{returns_to}/...\")"
            ));
            return self.sheet_now(Value::None);
        }
        let args = format!(
            "{{\"url\":{},\"returnsTo\":{},\"scheme\":{}}}",
            twila_vm::json::quote(&url),
            twila_vm::json::quote(&returns_to),
            twila_vm::json::quote(&scheme)
        );
        let (id, answer) = self.ask_sheet("browser", "checkout", &args, Wait::Checkout);
        match answer {
            Answer::Later => {}
            Answer::Now(reply) => {
                let v = came_back(&reply);
                self.sheet_done(id, v);
            }
            Answer::Missing => {
                self.log.push(format!(
                    "nothing here opens a browser, so checkout at {url} is closed"
                ));
                self.sheet_done(id, Value::None);
            }
        }
        Value::Pending(id)
    }

    /// `Pay.available` and `Pay.request`.
    pub(crate) fn pay_call(&mut self, name: &str, args: &[Value]) -> twila_vm::Result<Value> {
        match name {
            "available" => Ok(self.pay_available()),
            "request" => {
                let (minor, currency) = match args.first() {
                    Some(Value::Money(m, c)) => (*m, c.to_string()),
                    _ => return Err(Crash::new("`Pay.request` takes an amount of money")),
                };
                let label = args
                    .get(1)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                Ok(self.pay_request(minor, &currency, &label))
            }
            _ => Err(Crash::new(format!("`Pay` has no `{name}`"))),
        }
    }

    fn pay_available(&mut self) -> Value {
        if let Some(s) = &self.stand_in {
            // Tests and previews: a phone with a card, unless a test says.
            let ok = s.pay.as_ref().is_none_or(|(o, _)| o != "unavailable");
            return self.sheet_now(Value::Bool(ok));
        }
        let Some(c) = self.program().pay.clone() else {
            return self.sheet_now(Value::Bool(false));
        };
        let networks: Vec<String> = c
            .networks
            .iter()
            .map(|n| twila_vm::json::quote(n))
            .collect();
        let args = format!(
            "{{\"merchant\":{},\"networks\":[{}],\"google\":{},\"environment\":{}}}",
            twila_vm::json::quote(&c.merchant),
            networks.join(","),
            twila_vm::json::quote(&google_ready_request(&c)),
            twila_vm::json::quote(&c.google),
        );
        let (id, answer) = self.ask_sheet("pay", "available", &args, Wait::Available);
        match answer {
            Answer::Later => {}
            Answer::Now(reply) => self.sheet_done(id, Value::Bool(reply.trim() == "true")),
            Answer::Missing => self.sheet_done(id, Value::Bool(false)),
        }
        Value::Pending(id)
    }

    fn pay_request(&mut self, minor: i64, currency: &str, label: &str) -> Value {
        let shown = Value::Money(minor, currency.into()).to_string();
        self.log.push(format!("pay {shown} for {label}"));
        if minor <= 0 {
            return self.sheet_now(error(format!(
                "a payment is for more than nothing, not {shown}"
            )));
        }
        if let Some(s) = self.stand_in.as_mut()
            && let Some((outcome, token)) = s.pay.clone()
        {
            let v = match outcome.as_str() {
                "pass" => {
                    s.handed_off
                        .push(HandOff::Paid(shown.clone(), label.to_string()));
                    payment(&token, "test", "Visa 4242", "visa")
                }
                how => {
                    s.handed_off.push(HandOff::NotPaid(
                        shown.clone(),
                        label.to_string(),
                        how.to_string(),
                    ));
                    match how {
                        "decline" => error("The card was declined"),
                        "unavailable" => {
                            error("Apple Pay and Google Pay aren't set up on this phone")
                        }
                        _ => Value::None,
                    }
                }
            };
            return self.sheet_now(v);
        }
        if !self.auth.browser {
            if let Some(s) = self.stand_in.as_mut() {
                s.handed_off.push(HandOff::NotPaid(
                    shown.clone(),
                    label.to_string(),
                    "cancel".into(),
                ));
            }
            self.log.push(format!(
                "the payment sheet for {label} is closed: a test says how it turns out with app.willPay(...)"
            ));
            return self.sheet_now(Value::None);
        }
        // The web preview shows its own sheet without `[pay]`; a phone
        // needs it.
        let c = match self.program().pay.clone() {
            Some(c) => c,
            None if self.stand_in.is_some() => PayConfig {
                name: "Preview".into(),
                country: "US".into(),
                networks: vec!["visa".into()],
                google: "test".into(),
                ..PayConfig::default()
            },
            None => {
                return self.sheet_now(error(
                    "twila.toml has no `[pay]`: add it with the merchant's `country`, Apple Pay's `merchant` and Google Pay's `[pay.gateway]`",
                ));
            }
        };
        let amount = plain_amount(minor, currency);
        let q = twila_vm::json::quote;
        let networks: Vec<String> = c.networks.iter().map(|n| q(n)).collect();
        let args = format!(
            "{{\"amount\":{},\"currency\":{},\"label\":{},\"name\":{},\"merchant\":{},\"country\":{},\"networks\":[{}],\"google\":{},\"environment\":{}}}",
            q(&amount),
            q(currency),
            q(label),
            q(&c.name),
            q(&c.merchant),
            q(&c.country),
            networks.join(","),
            q(&google_payment_request(&c, &amount, currency, label)),
            q(&c.google),
        );
        let (id, answer) = self.ask_sheet("pay", "request", &args, Wait::Pay);
        match answer {
            Answer::Later => {}
            Answer::Now(reply) => {
                let v = paid(&reply);
                self.sheet_done(id, v);
            }
            Answer::Missing => {
                self.log.push(format!(
                    "nothing here shows a payment sheet, so the one for {label} is closed"
                ));
                self.sheet_done(id, Value::None);
            }
        }
        Value::Pending(id)
    }

    /// The host answered a sheet's call `call`: true when it was one of
    /// these.
    pub(crate) fn pay_native_reply(&mut self, call: u64, reply: &str) -> bool {
        let Some((id, wait)) = self.pay.waits.remove(&call) else {
            return false;
        };
        self.log.push(format!("native reply {call} ({wait:?})"));
        let v = match wait {
            Wait::Open => Value::Unit,
            Wait::Checkout => came_back(reply),
            Wait::Available => Value::Bool(reply.trim() == "true"),
            Wait::Pay => paid(reply),
        };
        self.sheet_done(id, v);
        true
    }

    /// A test's `app.willPay(outcome, token:)`: how payment sheets turn
    /// out from now on. Views that ask `Pay.available` draw again.
    pub fn will_pay(&mut self, outcome: &str, token: &str) -> Result<(), String> {
        let outcome = match outcome.trim_start_matches('.') {
            "" => "pass",
            o if PAY_OUTCOMES.contains(&o) => o,
            o => {
                return Err(format!(
                    "a payment turns out `.pass`, `.cancel`, `.decline` or `.unavailable`, not `{o}`"
                ));
            }
        };
        let token = if token.is_empty() { "tok_test" } else { token };
        self.stand_in.get_or_insert_with(Default::default).pay =
            Some((outcome.to_string(), token.to_string()));
        self.full = true;
        self.dirty = true;
        self.end_event();
        Ok(())
    }

    /// A test's `app.willCheckout(returning:)`: where checkout pages come
    /// back to from now on; none closes them.
    pub fn will_checkout(&mut self, returning: Option<String>) -> Result<(), String> {
        if let Some(r) = &returning
            && return_scheme(r).is_none()
        {
            return Err(format!(
                "a checkout comes back to an address in the app's own scheme, like \"shop://payment/success\", not \"{r}\""
            ));
        }
        self.stand_in.get_or_insert_with(Default::default).checkout = Some(returning);
        Ok(())
    }
}

/// Where a checkout page came back to, as a `Link`; `none` when closed.
fn came_back(reply: &str) -> Value {
    match twila_vm::json::parse(reply) {
        Some(Value::Str(s)) if !s.is_empty() => crate::link(&s),
        _ => Value::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> PayConfig {
        PayConfig {
            merchant: "merchant.com.example".into(),
            name: "Click Mobile".into(),
            country: "GH".into(),
            networks: vec!["visa".into(), "mastercard".into()],
            google: "test".into(),
            google_merchant: String::new(),
            gateway: vec![
                ("gateway".into(), "stripe".into()),
                ("stripe:publishableKey".into(), "pk_test_1".into()),
            ],
        }
    }

    #[test]
    fn amounts_are_plain() {
        assert_eq!(plain_amount(2500, "GHS"), "25.00");
        assert_eq!(plain_amount(129_550, "GHS"), "1295.50");
        assert_eq!(plain_amount(5, "USD"), "0.05");
        assert_eq!(plain_amount(5000, "XOF"), "5000");
        assert_eq!(plain_amount(1_234, "KWD"), "1.234");
    }

    #[test]
    fn return_addresses_are_the_apps_own() {
        assert_eq!(return_scheme("click://payment").as_deref(), Some("click"));
        assert_eq!(return_scheme("Shop:/done").as_deref(), Some("shop"));
        assert_eq!(return_scheme("https://shop.example/done"), None);
        assert_eq!(return_scheme("payment"), None);
        assert_eq!(return_scheme("click:"), None);
    }

    #[test]
    fn google_pay_requests_are_written_from_the_table() {
        let c = config();
        let r = google_payment_request(&c, "25.00", "GHS", "Ghana 5 GB");
        let v = twila_vm::json::parse(&r).expect("JSON");
        assert_eq!(
            text_at(&v, &["transactionInfo", "totalPrice"]).as_deref(),
            Some("25.00")
        );
        assert_eq!(
            text_at(&v, &["transactionInfo", "countryCode"]).as_deref(),
            Some("GH")
        );
        assert_eq!(
            text_at(&v, &["merchantInfo", "merchantName"]).as_deref(),
            Some("Click Mobile")
        );
        assert!(r.contains("\"allowedCardNetworks\":[\"VISA\",\"MASTERCARD\"]"));
        assert!(r.contains(
            "\"parameters\":{\"gateway\":\"stripe\",\"stripe:publishableKey\":\"pk_test_1\"}"
        ));
        assert!(!r.contains("merchantId"));
        let ready = google_ready_request(&c);
        assert!(twila_vm::json::parse(&ready).is_some());
        assert!(!ready.contains("tokenizationSpecification"));
    }

    #[test]
    fn wallet_answers_become_payments() {
        let field = |v: &Value, k: &str| match v {
            Value::Object(o) => o
                .borrow()
                .fields
                .iter()
                .find(|f| f.0 == k)
                .map(|f| f.1.to_string()),
            _ => None,
        };
        let apple = paid(
            r#"{"token":"{\"data\":\"x\"}","card":"Visa 0326","network":"Visa","wallet":"applePay"}"#,
        );
        assert_eq!(field(&apple, "token").as_deref(), Some("{\"data\":\"x\"}"));
        assert_eq!(field(&apple, "network").as_deref(), Some("visa"));
        let data = r#"{"apiVersion":2,"paymentMethodData":{"type":"CARD","description":"Visa •••• 1234","info":{"cardNetwork":"VISA","cardDetails":"1234"},"tokenizationData":{"type":"PAYMENT_GATEWAY","token":"{\"id\":\"tok_1\"}"}}}"#;
        let google = paid(&format!(
            "{{\"googlePay\":{}}}",
            twila_vm::json::quote(data)
        ));
        assert_eq!(
            field(&google, "token").as_deref(),
            Some("{\"id\":\"tok_1\"}")
        );
        assert_eq!(field(&google, "card").as_deref(), Some("Visa 1234"));
        assert_eq!(field(&google, "wallet").as_deref(), Some("googlePay"));
        assert!(matches!(paid("null"), Value::None));
        assert!(matches!(paid(r#"{"error":"no"}"#), Value::Err(_)));
        assert!(matches!(came_back("null"), Value::None));
        assert!(matches!(
            came_back("\"click://payment/success\""),
            Value::Object(_)
        ));
    }
}
