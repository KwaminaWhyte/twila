//! `Auth`: sign-in through the phone's browser (OAuth 2.0 with PKCE,
//! OpenID Connect) and Sign in with Apple (ADR-033).
//!
//! The runtime runs the protocol, the same on every host: it makes the
//! code verifier, its challenge, a `state` and a `nonce`, builds the
//! authorize address, checks what comes back, and trades the code for
//! tokens with its own `http` (so mocks and offline work as for any
//! request). A host only does what needs the phone:
//!
//! - `auth.browse {url, redirect, scheme}`: show `url` in the system's
//!   sign-in browser (ASWebAuthenticationSession, a Custom Tab, a popup
//!   in the web preview) and answer with the address it came back to, or
//!   `null` when the person closed it.
//! - `auth.apple {nonce, scopes}` (iOS): Apple's own sheet; answers
//!   `{user, idToken, code, email, name}`, `null` when cancelled, or
//!   `{error}`.
//!
//! Tests stand in for the browser (`app.willSignIn(...)`, see
//! [`crate::standin`]); a sign-in a test didn't answer is cancelled.

use std::collections::HashMap;
use std::rc::Rc;

use kente_vm::mir::AuthProvider;
use kente_vm::{Object, Value};

use crate::native::Answer;
use crate::net::HttpReply;
use crate::{Runtime, Timer, standin};

/// A `Credential`'s fields, in order (also how stored state keeps one).
pub const CREDENTIAL: [&str; 9] = [
    "provider",
    "user",
    "email",
    "name",
    "idToken",
    "accessToken",
    "refreshToken",
    "expires",
    "code",
];

/// Sign-in's part of the runtime.
pub struct AuthState {
    /// Sign-ins and refreshes under way, by the id their task waits on.
    flows: HashMap<u64, Flow>,
    /// A native call or a request out for a flow: its id, and the flow's.
    waits: HashMap<u64, u64>,
    /// Endpoints read from each issuer's discovery document.
    discovered: HashMap<String, (String, String)>,
    /// The browser may open for a sign-in a test didn't answer. A test on
    /// a phone turns it off: it never opens a page by itself.
    pub browser: bool,
    /// Where the web preview's sign-in comes back to: the dev server's
    /// `/auth` (`kente dev --web`).
    pub web_redirect: Option<String>,
}

impl Default for AuthState {
    fn default() -> AuthState {
        AuthState {
            flows: HashMap::new(),
            waits: HashMap::new(),
            discovered: HashMap::new(),
            browser: true,
            web_redirect: None,
        }
    }
}

impl AuthState {
    /// A new runtime's, after a hot reload: what was learnt, not what was
    /// under way (its tasks are gone).
    pub fn carried(&self) -> AuthState {
        AuthState {
            discovered: self.discovered.clone(),
            browser: self.browser,
            web_redirect: self.web_redirect.clone(),
            ..AuthState::default()
        }
    }

    /// A task waits on this flow (the host needn't poll while a browser
    /// is open: it calls back).
    pub(crate) fn waits_on_person(&self, id: u64) -> bool {
        self.flows
            .get(&id)
            .is_some_and(|f| matches!(f.step, Step::Browse | Step::Apple))
    }
}

struct Flow {
    provider: AuthProvider,
    client: String,
    redirect: String,
    verifier: String,
    state: String,
    nonce: String,
    step: Step,
    /// A refresh: the credential it renews.
    old: Option<Value>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Discover,
    Browse,
    Token,
    Apple,
    Refresh,
}

/// The platform this runs on: which client id and redirect to use.
pub fn platform() -> &'static str {
    if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "android") {
        "android"
    } else {
        "web"
    }
}

fn error(message: impl Into<String>) -> Value {
    Value::Err(Rc::new(Object::value(
        "AuthError",
        vec![("message", Value::str(&message.into()))],
    )))
}

fn opt(s: Option<String>) -> Value {
    match s {
        Some(s) if !s.is_empty() => Value::str(&s),
        _ => Value::None,
    }
}

impl Runtime {
    fn provider(&self, name: &str) -> Option<AuthProvider> {
        self.vm
            .module
            .program
            .auth
            .iter()
            .find(|p| p.name == name)
            .cloned()
    }

    /// `auth.signIn`, `auth.refresh`, `auth.available`.
    pub(crate) fn auth_call(&mut self, name: &str, args: &[Value]) -> kente_vm::Result<Value> {
        let text = args
            .first()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match name {
            "available" => Ok(Value::Bool(self.sign_in_available(&text))),
            "signIn" => Ok(self.sign_in(&text)),
            "refresh" => Ok(self.refresh_credential(args.first().cloned().unwrap_or_default())),
            _ => Err(kente_vm::Crash::new(format!("`Auth` has no `{name}`"))),
        }
    }

    fn sign_in_available(&self, name: &str) -> bool {
        let Some(p) = self.provider(name) else {
            return false;
        };
        if let Some(s) = &self.stand_in {
            // Tests and previews: as a phone with it set up, unless a test
            // says otherwise.
            return s.sign_in(name).is_none_or(|a| a.outcome != "unavailable");
        }
        if p.name == "apple" {
            return platform() == "ios";
        }
        !client_for(&p).is_empty()
    }

    /// Answer task `id` with `v` on the next tick (the task may not be
    /// waiting yet).
    fn finish(&mut self, id: u64, v: Value) {
        self.auth.flows.remove(&id);
        self.timers.insert(id, (self.now, Timer::Ready(v)));
    }

    fn sign_in(&mut self, name: &str) -> Value {
        self.log.push(format!("sign in with {name}"));
        if let Some(s) = self.stand_in.as_mut() {
            s.handed_off
                .push(standin::HandOff::SignIn(name.to_string()));
        }
        self.next_pending += 1;
        let id = self.next_pending;
        let Some(provider) = self.provider(name) else {
            self.finish(
                id,
                error(format!(
                    "kente.toml has no `[auth.{name}]`: add it to sign in with {name}"
                )),
            );
            return Value::Pending(id);
        };
        // A test's `willSignIn(...)` answers before anything opens.
        if let Some(answer) = self
            .stand_in
            .as_ref()
            .and_then(|s| s.sign_in(name))
            .cloned()
        {
            let v = self.stood_in(&provider, &answer);
            self.finish(id, v);
            return Value::Pending(id);
        }
        if !self.auth.browser {
            self.log.push(format!(
                "sign-in with {name} is cancelled: a test says how it turns out with app.willSignIn(\"{name}\", ...)"
            ));
            self.finish(id, Value::None);
            return Value::Pending(id);
        }
        let verifier = random_text(32);
        let flow = Flow {
            client: client_for(&provider),
            redirect: match platform() {
                "ios" => provider.redirect_ios.clone(),
                "android" => provider.redirect_android.clone(),
                _ => self
                    .auth
                    .web_redirect
                    .clone()
                    .unwrap_or_else(|| "http://localhost/auth".into()),
            },
            provider,
            verifier,
            state: random_text(16),
            nonce: random_text(16),
            step: Step::Browse,
            old: None,
        };
        let apple = flow.provider.name == "apple";
        if !apple && flow.client.is_empty() {
            let v = error(format!(
                "kente.toml's `[auth.{name}]` has no client id for {}: add `{} = \"...\"` or `client = \"...\"`",
                platform(),
                platform()
            ));
            self.finish(id, v);
            return Value::Pending(id);
        }
        self.auth.flows.insert(id, flow);
        if apple {
            self.apple(id);
        } else {
            self.browse_or_discover(id);
        }
        Value::Pending(id)
    }

    /// Sign in with Apple: the phone's own sheet. Only an iPhone has it;
    /// Apple's web flow needs a server to finish (ADR-033).
    fn apple(&mut self, id: u64) {
        let Some(flow) = self.auth.flows.get_mut(&id) else {
            return;
        };
        flow.step = Step::Apple;
        let args = format!(
            "{{\"nonce\":{},\"scopes\":{}}}",
            kente_vm::json::quote(&kente_vm::sha256_hex(flow.nonce.as_bytes())),
            kente_vm::json::quote(&flow.provider.scopes)
        );
        match self.ask_native(id, "apple", &args) {
            Some(Answer::Now(reply)) => self.apple_answered(id, &reply),
            Some(Answer::Later) => {}
            _ => self.finish(
                id,
                error("Sign in with Apple isn't available here: it needs an iPhone"),
            ),
        }
    }

    /// Call the host's `auth.<name>` for flow `id`.
    fn ask_native(&mut self, id: u64, name: &str, args: &str) -> Option<Answer> {
        self.next_pending += 1;
        let call = self.next_pending;
        let answer = self.native.as_mut()?.call(call, "auth", name, args);
        if matches!(answer, Answer::Later) {
            self.auth.waits.insert(call, id);
        }
        Some(answer)
    }

    fn browse_or_discover(&mut self, id: u64) {
        let Some(flow) = self.auth.flows.get_mut(&id) else {
            return;
        };
        let issuer = flow.provider.issuer.clone();
        if flow.provider.authorize.is_empty() || flow.provider.token.is_empty() {
            if let Some((a, t)) = self.auth.discovered.get(&issuer).cloned() {
                flow.provider.authorize = a;
                flow.provider.token = t;
            } else {
                flow.step = Step::Discover;
                let url = format!("{issuer}/.well-known/openid-configuration");
                let call = self.own_call("GET", &url, Vec::new(), None, 2);
                self.auth.waits.insert(call, id);
                return;
            }
        }
        self.browse(id);
    }

    fn browse(&mut self, id: u64) {
        let Some(flow) = self.auth.flows.get_mut(&id) else {
            return;
        };
        flow.step = Step::Browse;
        let url = authorize_url(flow);
        let scheme = flow
            .redirect
            .split_once(':')
            .map_or("", |s| s.0)
            .to_string();
        let args = format!(
            "{{\"url\":{},\"redirect\":{},\"scheme\":{}}}",
            kente_vm::json::quote(&url),
            kente_vm::json::quote(&flow.redirect),
            kente_vm::json::quote(&scheme)
        );
        let name = flow.provider.name.clone();
        match self.ask_native(id, "browse", &args) {
            Some(Answer::Now(reply)) => self.browsed(id, &reply),
            Some(Answer::Later) => {}
            _ => {
                self.log.push(format!(
                    "nothing here opens a browser, so sign-in with {name} is cancelled"
                ));
                self.finish(id, Value::None);
            }
        }
    }

    /// The host answered `auth.browse` or `auth.apple` (its call `call`):
    /// true when it was sign-in's.
    pub(crate) fn auth_native_reply(&mut self, call: u64, reply: &str) -> bool {
        let Some(id) = self.auth.waits.remove(&call) else {
            return false;
        };
        self.log.push(format!("native reply {call} (sign-in)"));
        match self.auth.flows.get(&id).map(|f| f.step) {
            Some(Step::Apple) => self.apple_answered(id, reply),
            Some(Step::Browse) => self.browsed(id, reply),
            _ => {}
        }
        true
    }

    /// The browser came back: to the redirect with a code, or closed.
    fn browsed(&mut self, id: u64, reply: &str) {
        let Some(Value::Str(back)) = kente_vm::json::parse(reply) else {
            // Closed: no sign-in, no error.
            return self.finish(id, Value::None);
        };
        let Some(flow) = self.auth.flows.get(&id) else {
            return;
        };
        let params = redirect_params(&back);
        let get = |k: &str| params.iter().find(|p| p.0 == k).map(|p| p.1.clone());
        if get("state").as_deref() != Some(flow.state.as_str()) {
            let v = error("the sign-in page answered a different request: try again");
            return self.finish(id, v);
        }
        if let Some(e) = get("error") {
            // The person said no on the provider's page: as if closed.
            if e == "access_denied" {
                return self.finish(id, Value::None);
            }
            let why = get("error_description").unwrap_or(e);
            let v = error(format!("{} said no: {why}", flow.provider.name));
            return self.finish(id, v);
        }
        let Some(code) = get("code") else {
            let v = error("the sign-in page came back without a code");
            return self.finish(id, v);
        };
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &flow.redirect),
            ("client_id", &flow.client),
            ("code_verifier", &flow.verifier),
        ]);
        let token = flow.provider.token.clone();
        self.post_tokens(id, &token, body, Step::Token);
    }

    fn post_tokens(&mut self, id: u64, url: &str, body: String, step: Step) {
        if let Some(f) = self.auth.flows.get_mut(&id) {
            f.step = step;
        }
        let headers = vec![(
            "Content-Type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        )];
        let call = self.own_call("POST", url, headers, Some(body.into_bytes()), 0);
        self.auth.waits.insert(call, id);
    }

    /// A request sign-in made answered (see [`Runtime::own_call`]): true
    /// when it was sign-in's.
    pub(crate) fn auth_answered(&mut self, call: u64, reply: &HttpReply) -> bool {
        let Some(id) = self.auth.waits.remove(&call) else {
            return false;
        };
        let now = self.wall();
        let Some(flow) = self.auth.flows.get_mut(&id) else {
            return true;
        };
        let name = flow.provider.name.clone();
        let json = kente_vm::json::parse(&reply.body);
        let field = |k: &str| field(json.as_ref(), k);
        if !(200..300).contains(&reply.status) {
            let why = match (reply.status, field("error_description").or(field("error"))) {
                (0, _) => reply.body.clone(),
                (_, Some(e)) => e,
                (s, None) => format!("HTTP {s}"),
            };
            let v = error(format!("signing in with {name} didn't work: {why}"));
            self.finish(id, v);
            return true;
        }
        match flow.step {
            Step::Discover => {
                let (Some(a), Some(t)) = (field("authorization_endpoint"), field("token_endpoint"))
                else {
                    let v = error(format!(
                        "{}'s discovery document has no authorization or token endpoint",
                        flow.provider.issuer
                    ));
                    self.finish(id, v);
                    return true;
                };
                self.auth
                    .discovered
                    .insert(flow.provider.issuer.clone(), (a.clone(), t.clone()));
                flow.provider.authorize = a;
                flow.provider.token = t;
                self.browse(id);
            }
            Step::Token | Step::Refresh => {
                let Some(access) = field("access_token") else {
                    let v = error(format!("{name} answered without an access token"));
                    self.finish(id, v);
                    return true;
                };
                let id_token = field("id_token");
                let claims = id_token.as_deref().and_then(claims);
                let claim = |k: &str| self::field(claims.as_ref(), k);
                // A new sign-in's id token must carry this request's nonce.
                if flow.step == Step::Token && claim("nonce").is_some_and(|n| n != flow.nonce) {
                    let v = error("the id token wasn't for this sign-in");
                    self.finish(id, v);
                    return true;
                }
                let old = |k: &str| match &flow.old {
                    Some(Value::Object(o)) => o.borrow().get(k).cloned().unwrap_or(Value::None),
                    _ => Value::None,
                };
                let or_old = |v: Option<String>, k: &str| match v {
                    Some(s) if !s.is_empty() => Value::str(&s),
                    _ => old(k),
                };
                let expires = json
                    .as_ref()
                    .and_then(|j| map_get(j, "expires_in"))
                    .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()))
                    .map_or(Value::None, |s| Value::Date(now + s));
                let v = credential([
                    Value::str(&name),
                    or_old(claim("sub"), "user"),
                    or_old(claim("email"), "email"),
                    or_old(claim("name"), "name"),
                    or_old(id_token, "idToken"),
                    Value::str(&access),
                    or_old(field("refresh_token"), "refreshToken"),
                    expires,
                    Value::None,
                ]);
                self.finish(id, v);
            }
            Step::Browse | Step::Apple => {}
        }
        true
    }

    fn apple_answered(&mut self, id: u64, reply: &str) {
        let json = kente_vm::json::parse(reply);
        let field = |k: &str| field(json.as_ref(), k);
        let v = match &json {
            None | Some(Value::None) => Value::None,
            _ if field("error").is_some() => error(format!(
                "Sign in with Apple didn't work: {}",
                field("error").unwrap_or_default()
            )),
            _ => credential([
                Value::str("apple"),
                Value::str(&field("user").unwrap_or_default()),
                opt(field("email")),
                opt(field("name")),
                opt(field("idToken")),
                Value::str(""),
                Value::None,
                Value::None,
                opt(field("code")),
            ]),
        };
        self.finish(id, v);
    }

    /// `Auth.refresh(credential)`.
    fn refresh_credential(&mut self, old: Value) -> Value {
        self.next_pending += 1;
        let id = self.next_pending;
        let get = |k: &str| match &old {
            Value::Object(o) => o.borrow().get(k).and_then(Value::as_str).map(String::from),
            _ => None,
        };
        let name = get("provider").unwrap_or_default();
        let Some(provider) = self.provider(&name) else {
            self.finish(id, error(format!("kente.toml has no `[auth.{name}]`")));
            return Value::Pending(id);
        };
        if let Some(answer) = self
            .stand_in
            .as_ref()
            .and_then(|s| s.sign_in(&name))
            .cloned()
        {
            let v = match answer.outcome.as_str() {
                "pass" => match &old {
                    Value::Object(o) => {
                        let mut o = o.borrow().clone();
                        o.set("accessToken", Value::str("test-access-token-refreshed"));
                        o.set("expires", Value::Date(self.wall() + 3600.0));
                        Value::Object(Rc::new(std::cell::RefCell::new(o)))
                    }
                    _ => error("nothing to refresh"),
                },
                _ => error(format!(
                    "{name} wouldn't refresh the sign-in: sign in again"
                )),
            };
            self.finish(id, v);
            return Value::Pending(id);
        }
        if name == "apple" {
            let v = error(
                "Apple's tokens are renewed by your server, with the code Sign in with Apple gave",
            );
            self.finish(id, v);
            return Value::Pending(id);
        }
        let Some(refresh) = get("refreshToken") else {
            self.finish(
                id,
                error(format!(
                    "this sign-in has no refresh token: sign in with {name} again (some providers give one only with the `offline_access` scope)"
                )),
            );
            return Value::Pending(id);
        };
        let flow = Flow {
            client: client_for(&provider),
            redirect: String::new(),
            provider,
            verifier: String::new(),
            state: String::new(),
            nonce: String::new(),
            step: Step::Refresh,
            old: Some(old),
        };
        let body = form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &flow.client),
        ]);
        let token = flow.provider.token.clone();
        let issuer = flow.provider.issuer.clone();
        self.auth.flows.insert(id, flow);
        let token = if token.is_empty() {
            match self.auth.discovered.get(&issuer) {
                Some((_, t)) => t.clone(),
                None => {
                    self.finish(
                        id,
                        error(format!(
                            "{name}'s token endpoint isn't known yet: sign in first, or give `token` in kente.toml"
                        )),
                    );
                    return Value::Pending(id);
                }
            }
        } else {
            token
        };
        self.post_tokens(id, &token, body, Step::Refresh);
        Value::Pending(id)
    }

    /// What a test's `willSignIn(...)` makes a sign-in give.
    fn stood_in(&mut self, p: &AuthProvider, a: &standin::SignInAnswer) -> Value {
        match a.outcome.as_str() {
            "cancel" => Value::None,
            "reject" => error(format!("{} said no", p.name)),
            "unavailable" => error(format!(
                "signing in with {} isn't available on this phone",
                p.name
            )),
            _ => {
                let apple = p.name == "apple";
                credential([
                    Value::str(&p.name),
                    Value::str(&format!("test-{}", a.email)),
                    opt(Some(a.email.clone())),
                    opt(Some(a.name.clone())),
                    Value::str("test-id-token"),
                    Value::str(if apple { "" } else { "test-access-token" }),
                    if apple {
                        Value::None
                    } else {
                        Value::str("test-refresh-token")
                    },
                    if apple {
                        Value::None
                    } else {
                        Value::Date(self.wall() + 3600.0)
                    },
                    if apple {
                        Value::str("test-code")
                    } else {
                        Value::None
                    },
                ])
            }
        }
    }

    /// A test's `app.willSignIn(provider, outcome:, email:, name:)`: from
    /// now on sign-ins with `provider` turn out so. Views that ask
    /// `Auth.available` draw again.
    pub fn will_sign_in(
        &mut self,
        provider: &str,
        outcome: &str,
        email: &str,
        name: &str,
    ) -> Result<(), String> {
        if self.provider(provider).is_none() {
            return Err(format!(
                "kente.toml has no `[auth.{provider}]` to sign in with"
            ));
        }
        self.stand_in
            .get_or_insert_with(Default::default)
            .will_sign_in(provider, outcome, email, name)?;
        self.full = true;
        self.dirty = true;
        self.end_event();
        Ok(())
    }
}

/// The client id for this platform.
fn client_for(p: &AuthProvider) -> String {
    match platform() {
        "ios" => p.ios.clone(),
        "android" => p.android.clone(),
        _ => p.web.clone(),
    }
}

/// A `Credential` from its fields, in [`CREDENTIAL`]'s order.
fn credential(values: [Value; 9]) -> Value {
    Object::value("Credential", CREDENTIAL.into_iter().zip(values).collect())
}

/// The address the browser opens.
fn authorize_url(f: &Flow) -> String {
    let challenge = base64url(&hex_bytes(&kente_vm::sha256_hex(f.verifier.as_bytes())));
    let mut params = vec![
        ("response_type", "code"),
        ("client_id", f.client.as_str()),
        ("redirect_uri", f.redirect.as_str()),
        ("scope", f.provider.scopes.as_str()),
        ("state", f.state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ];
    if f.provider.scopes.split(' ').any(|s| s == "openid") {
        params.push(("nonce", f.nonce.as_str()));
    }
    let sep = if f.provider.authorize.contains('?') {
        '&'
    } else {
        '?'
    };
    format!("{}{sep}{}", f.provider.authorize, form(&params))
}

/// `a=1&b=2`, each escaped.
fn form(params: &[(&str, &str)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", escape(k), escape(v)))
        .collect::<Vec<_>>()
        .join("&")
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

fn unescape(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The values a redirect carries, after `?` and after `#`.
fn redirect_params(url: &str) -> Vec<(String, String)> {
    let after = |c: char| url.split_once(c).map_or("", |p| p.1);
    let query = after('?').split('#').next().unwrap_or("");
    query
        .split('&')
        .chain(after('#').split('&'))
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (unescape(k), unescape(v))
        })
        .collect()
}

fn map_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Map(kv) => kv.iter().find(|e| e.0.as_str() == Some(key)).map(|e| &e.1),
        _ => None,
    }
}

/// A text (or number) field of a JSON object.
fn field(v: Option<&Value>, key: &str) -> Option<String> {
    match map_get(v?, key)? {
        Value::Str(s) => Some(s.to_string()),
        Value::Int(n) => Some(n.to_string()),
        Value::Float(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// An id token's claims (its middle part), unchecked: the app's server
/// checks the signature.
fn claims(jwt: &str) -> Option<Value> {
    let payload = jwt.split('.').nth(1)?;
    let bytes = base64url_decode(payload)?;
    kente_vm::json::parse(std::str::from_utf8(&bytes).ok()?)
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding (RFC 4648 §5), as PKCE and JWTs use it.
pub fn base64url(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut n = 0u32;
    let mut bits = 0;
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'+' => 62,
            b'/' => 63,
            _ => B64.iter().position(|b| *b == c)? as u32,
        };
        n = (n << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// `n` random bytes as base64url: the code verifier, `state` and `nonce`.
/// From the system's random source; a clock-seeded mix only if that
/// can't be read.
fn random_text(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    let read = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes));
    if read.is_err() {
        let mut z = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64)
            ^ (u64::from(std::process::id()) << 32);
        for b in &mut bytes {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut k = z;
            k = (k ^ (k >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            k = (k ^ (k >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = (k ^ (k >> 31)) as u8;
        }
    }
    base64url(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_is_rfc_7636s() {
        // RFC 7636 appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = base64url(&hex_bytes(&kente_vm::sha256_hex(verifier.as_bytes())));
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(random_text(32).len(), 43);
        assert_ne!(random_text(16), random_text(16));
    }

    #[test]
    fn base64url_goes_both_ways() {
        for s in [
            "",
            "f",
            "fo",
            "foo",
            "foob",
            "fooba",
            "foobar",
            "{\"sub\":\"1\"}",
        ] {
            assert_eq!(
                base64url_decode(&base64url(s.as_bytes())).unwrap(),
                s.as_bytes()
            );
        }
        assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64url(b"fo"), "Zm8");
    }

    #[test]
    fn redirects_give_their_values() {
        let p = redirect_params("ridge:/auth?code=a%2Fb&state=x+y#id_token=t");
        assert_eq!(
            p,
            [
                ("code".to_string(), "a/b".to_string()),
                ("state".to_string(), "x y".to_string()),
                ("id_token".to_string(), "t".to_string()),
            ]
        );
        assert_eq!(unescape("100%"), "100%");
    }

    #[test]
    fn id_token_claims_are_read() {
        let jwt = format!(
            "e30.{}.sig",
            base64url(b"{\"sub\":\"42\",\"email\":\"ama@example.com\"}")
        );
        let c = claims(&jwt);
        assert_eq!(field(c.as_ref(), "sub").as_deref(), Some("42"));
        assert_eq!(
            field(c.as_ref(), "email").as_deref(),
            Some("ama@example.com")
        );
    }

    const GOOGLE_TOKEN: &str = "https://oauth2.googleapis.com/token";

    /// What the browser was asked to open: the call, and the address.
    type Opened = Rc<std::cell::RefCell<Vec<(u64, String)>>>;

    /// The browser: notes what it was asked to open, and answers later.
    struct Browser(Opened);

    impl crate::Native for Browser {
        fn call(&mut self, id: u64, module: &str, name: &str, args: &str) -> Answer {
            if (module, name) != ("auth", "browse") {
                return Answer::Missing;
            }
            let url = field(kente_vm::json::parse(args).as_ref(), "url").unwrap_or_default();
            self.0.borrow_mut().push((id, url));
            Answer::Later
        }
    }

    const APP: &str = r#"
app A {
  secure stored state who: Credential? = none
  state error = ""

  view {
    Text("who {who?.email ?? "nobody"} {who?.refreshToken ?? "-"}")
    Text("error {error}")
    for p in ["google", "ridge"] {
      Button(p) {
        let c = await Auth.signIn(p) catch e {
          error = e.message
          return
        }
        who = c
      }
    }
    Button("Renew") {
      if let c = who {
        who = await Auth.refresh(c) catch e {
          error = e.message
          return
        }
      }
    }
  }
}
"#;

    const TOML: &str = r#"
[app]
scheme = "ridge"
[auth.google]
client = "1-a.apps.googleusercontent.com"
[auth.ridge]
issuer = "https://login.ridge.example"
client = "ridge-app"
"#;

    fn launch(mocks: Vec<crate::Mock>) -> (crate::headless::Headless, Opened) {
        let bundle = kente_types::bundle::encode(&[
            (std::path::PathBuf::from("app.kn"), APP.to_string()),
            (std::path::PathBuf::from("kente.toml"), TOML.to_string()),
        ]);
        let c = kente_types::check_bundle(&bundle);
        let module = kente_vm::bytecode::compile(kente_mir::lower(&c));
        let mut h = crate::headless::Headless::new(
            module,
            Box::new(crate::MemoryStorage::default()),
            mocks,
        );
        let opened = Rc::new(std::cell::RefCell::new(Vec::new()));
        h.rt.native = Some(Box::new(Browser(opened.clone())));
        h.rt.auth.web_redirect = Some("http://localhost:7700/auth".into());
        h.launch();
        (h, opened)
    }

    fn mock(method: &str, url: &str, status: i64, body: &str) -> crate::Mock {
        crate::Mock {
            method: method.into(),
            url: url.into(),
            status,
            body: body.into(),
            ..crate::Mock::default()
        }
    }

    fn query(url: &str, key: &str) -> String {
        redirect_params(url)
            .into_iter()
            .find(|p| p.0 == key)
            .map(|p| p.1)
            .unwrap_or_default()
    }

    #[test]
    fn signs_in_through_the_browser_with_pkce() {
        let id_token = format!(
            "e30.{}.sig",
            base64url(b"{\"sub\":\"g-42\",\"email\":\"ama@example.com\",\"name\":\"Ama\"}")
        );
        let tokens = format!(
            "{{\"access_token\":\"at-1\",\"id_token\":\"{id_token}\",\"refresh_token\":\"rt-1\",\"expires_in\":3600}}"
        );
        let (mut h, opened) = launch(vec![mock("POST", GOOGLE_TOKEN, 200, &tokens)]);
        h.tap("google").unwrap();
        h.pass(0.0);
        let (call, url) = opened.borrow()[0].clone();
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id=1-a.apps.googleusercontent.com&redirect_uri=http%3A%2F%2Flocalhost%3A7700%2Fauth&scope=openid%20email%20profile&state="), "{url}");
        assert_eq!(query(&url, "code_challenge_method"), "S256");
        assert_eq!(query(&url, "code_challenge").len(), 43);
        assert!(!query(&url, "nonce").is_empty());
        // Nothing to poll while the person is on the provider's page.
        assert_eq!(h.rt.wake_in(), None);
        // A redirect for another request is refused.
        let back = format!(
            "http://localhost:7700/auth?code=c-1&state={}",
            query(&url, "state")
        );
        h.rt.native_reply(call, &kente_vm::json::quote(&back));
        h.pass(0.1);
        assert!(h.sees("who ama@example.com rt-1"), "{}", h.dump());
        assert!(
            h.rt.log
                .iter()
                .any(|l| l == &format!("POST {GOOGLE_TOKEN}")),
            "{:?}",
            h.rt.log
        );
        assert_eq!(h.rt.handed_off(), ["sign in with google"]);
        // Kept as a whole in secure stored state.
        let kept = h.rt.secure.0.get("A.who").cloned().unwrap();
        assert!(
            kept.starts_with("[\"obj\",\"Credential\",{\"provider\":\"google\",\"user\":\"g-42\""),
            "{kept}"
        );
        let back = crate::persist::decode(h.rt.program(), &kept).unwrap();
        assert_eq!(crate::persist::encode(h.rt.program(), &back), kept);
    }

    #[test]
    fn closing_the_page_or_a_wrong_state_or_a_refusal() {
        let (mut h, opened) = launch(vec![mock(
            "POST",
            GOOGLE_TOKEN,
            400,
            "{\"error\":\"invalid_grant\"}",
        )]);
        h.tap("google").unwrap();
        let (call, _) = opened.borrow()[0].clone();
        h.rt.native_reply(call, "null");
        h.pass(0.1);
        assert!(h.sees("who nobody"), "{}", h.dump());
        assert!(h.sees("error "), "{}", h.dump());

        h.tap("google").unwrap();
        let (call, _) = opened.borrow()[1].clone();
        h.rt.native_reply(call, "\"ridge:/auth?code=x&state=forged\"");
        h.pass(0.1);
        assert!(
            h.sees("error the sign-in page answered a different request: try again"),
            "{}",
            h.dump()
        );

        h.tap("google").unwrap();
        let (call, url) = opened.borrow()[2].clone();
        let back = format!(
            "ridge:/auth?state={}&error=access_denied",
            query(&url, "state")
        );
        h.rt.native_reply(call, &kente_vm::json::quote(&back));
        h.pass(0.1);
        assert!(h.sees("who nobody"), "{}", h.dump());

        h.tap("google").unwrap();
        let (call, url) = opened.borrow()[3].clone();
        let back = format!("ridge:/auth?state={}&code=c", query(&url, "state"));
        h.rt.native_reply(call, &kente_vm::json::quote(&back));
        h.pass(0.1);
        assert!(
            h.sees("error signing in with google didn't work: invalid_grant"),
            "{}",
            h.dump()
        );
    }

    #[test]
    fn a_provider_is_discovered_then_refreshed() {
        let tokens = "{\"access_token\":\"at-1\",\"refresh_token\":\"rt-1\"}";
        let (mut h, opened) = launch(vec![
            mock(
                "GET",
                "https://login.ridge.example/.well-known/openid-configuration",
                200,
                "{\"authorization_endpoint\":\"https://login.ridge.example/authorize\",\"token_endpoint\":\"https://login.ridge.example/token\"}",
            ),
            crate::Mock {
                times: Some(1),
                ..mock("POST", "https://login.ridge.example/token", 200, tokens)
            },
            mock(
                "POST",
                "https://login.ridge.example/token",
                200,
                "{\"access_token\":\"at-2\"}",
            ),
        ]);
        h.tap("ridge").unwrap();
        h.pass(0.1);
        let (call, url) = opened.borrow()[0].clone();
        assert!(
            url.starts_with("https://login.ridge.example/authorize?"),
            "{url}"
        );
        let back = format!("ridge:/auth?code=c&state={}", query(&url, "state"));
        h.rt.native_reply(call, &kente_vm::json::quote(&back));
        h.pass(0.1);
        assert!(h.sees("who nobody rt-1"), "{}", h.dump());
        h.tap("Renew").unwrap();
        h.pass(0.1);
        // The refresh token is kept when the provider doesn't send a new one.
        assert!(h.sees("who nobody rt-1"), "{}", h.dump());
        assert!(
            h.rt.log
                .iter()
                .filter(|l| *l == "POST https://login.ridge.example/token")
                .count()
                == 2,
            "{:?}",
            h.rt.log
        );
    }

    #[test]
    fn a_test_answers_without_a_browser() {
        let (mut h, opened) = launch(Vec::new());
        h.rt.will_sign_in("google", "", "kofi@example.com", "")
            .unwrap();
        h.tap("google").unwrap();
        h.pass(0.0);
        assert!(
            h.sees("who kofi@example.com test-refresh-token"),
            "{}",
            h.dump()
        );
        h.rt.will_sign_in("ridge", ".reject", "", "").unwrap();
        h.tap("ridge").unwrap();
        h.pass(0.0);
        assert!(h.sees("error ridge said no"), "{}", h.dump());
        assert!(opened.borrow().is_empty());
        assert!(h.rt.will_sign_in("okta", "pass", "", "").is_err());
        assert!(h.rt.will_sign_in("google", "maybe", "", "").is_err());
        // A test on a phone: one it didn't answer is cancelled, not opened.
        h.rt.auth.browser = false;
        h.rt.stand_in = Some(Default::default());
        h.tap("google").unwrap();
        h.pass(0.0);
        assert!(opened.borrow().is_empty());
    }
}
