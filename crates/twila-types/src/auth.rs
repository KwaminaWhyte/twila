//! Sign-in providers: `[auth.<name>]` tables in the `twila.toml` beside
//! the app, used as `Auth.signIn("google")` (ADR-033).
//!
//! ```toml
//! [app]
//! scheme = "ridge"            # sign-in comes back to ridge:/auth
//!
//! [auth.google]               # a client id from Google Cloud's console
//! client = "1234-abcd.apps.googleusercontent.com"
//! web = "1234-efgh.apps.googleusercontent.com"   # the web preview's
//!
//! [auth.apple]                # iPhone: the app's own id; nothing to give
//!
//! [auth.ridge]                # any OpenID Connect provider
//! issuer = "https://login.ridge.example"
//! client = "ridge-app"
//! scopes = "openid profile email offline_access"
//! ```
//!
//! Each provider resolves here to what the runtime needs on each platform:
//! its endpoints (or an issuer to discover them from), a client id and a
//! redirect address for iOS, Android and the web preview.

/// Google's endpoints and Apple's, built in.
pub const GOOGLE_ISSUER: &str = "https://accounts.google.com";
pub const GOOGLE_AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN: &str = "https://oauth2.googleapis.com/token";

/// The keys a provider's table takes.
const KEYS: &str = "client, ios, android, web, issuer, authorize, token, scopes and redirect";
const KEY_LIST: [&str; 9] = [
    "client",
    "ios",
    "android",
    "web",
    "issuer",
    "authorize",
    "token",
    "scopes",
    "redirect",
];

/// One sign-in provider, resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Provider {
    /// The table's name: `google`, `apple`, `ridge`.
    pub name: String,
    /// Where discovery is read from (`<issuer>/.well-known/openid-configuration`)
    /// when `authorize` and `token` aren't given.
    pub issuer: String,
    pub authorize: String,
    pub token: String,
    /// Space-separated, as OAuth sends them.
    pub scopes: String,
    /// The client id on iOS, Android and in the web preview ("" for none).
    pub ios: String,
    pub android: String,
    pub web: String,
    /// Where the browser comes back to on iOS and Android
    /// (`ridge:/auth`). The web preview's is the dev server's.
    pub redirect_ios: String,
    pub redirect_android: String,
}

impl Provider {
    /// The redirect schemes a build registers for this provider.
    pub fn schemes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in [&self.redirect_ios, &self.redirect_android] {
            if let Some((s, _)) = r.split_once(':')
                && !s.is_empty()
                && !out.iter().any(|o: &String| o == s)
            {
                out.push(s.to_string());
            }
        }
        out
    }
}

/// The `[auth]` tables of a twila.toml.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthSpec {
    pub providers: Vec<Provider>,
    /// What's wrong with the tables, with line numbers.
    pub errors: Vec<String>,
}

impl AuthSpec {
    pub fn names(&self) -> Vec<&str> {
        self.providers.iter().map(|p| p.name.as_str()).collect()
    }

    /// Every redirect scheme, once: what iOS and Android builds register.
    pub fn schemes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.providers.iter().flat_map(Provider::schemes) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }
}

/// A table as written, before it's resolved.
#[derive(Default)]
struct Raw {
    name: String,
    at: usize,
    keys: Vec<(String, String, usize)>,
}

impl Raw {
    fn get(&self, key: &str) -> Option<&str> {
        self.keys
            .iter()
            .rev()
            .find(|k| k.0 == key)
            .map(|k| k.1.as_str())
    }
}

/// Read the `[auth]` tables (and `[app] scheme`, the default redirect's)
/// of a twila.toml; other tables are skipped.
pub fn parse(text: &str) -> AuthSpec {
    let mut spec = AuthSpec::default();
    let mut tables: Vec<Raw> = Vec::new();
    let mut scheme: Option<String> = None;
    let mut redirect: Option<String> = None;
    // 0: skipped, 1: `[app]`, 2: `[auth]`, 3: `[auth.<name>]` (the last).
    let mut into = 0;
    for (n, raw) in text.lines().enumerate() {
        let at = n + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[') {
            let name = s.strip_suffix(']').unwrap_or(s).trim();
            into = match name {
                "app" => 1,
                "auth" => 2,
                _ => match name.strip_prefix("auth.") {
                    Some(p) if valid_name(p) => {
                        if tables.iter().any(|t| t.name == p) {
                            spec.errors
                                .push(format!("line {at}: `[auth.{p}]` is here twice"));
                        }
                        tables.push(Raw {
                            name: p.to_string(),
                            at,
                            keys: Vec::new(),
                        });
                        3
                    }
                    Some(p) => {
                        spec.errors.push(format!(
                            "line {at}: `{p}` can't name a sign-in provider: use a word, like `[auth.google]`"
                        ));
                        0
                    }
                    None => 0,
                },
            };
            continue;
        }
        if into == 0 {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            if into != 1 {
                spec.errors
                    .push(format!("line {at}: write `key = \"value\"`"));
            }
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let text = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .filter(|v| !v.contains('"'));
        match into {
            1 => {
                if key == "scheme" {
                    scheme = text.map(str::to_ascii_lowercase);
                }
            }
            2 => match (key, text) {
                ("redirect", Some(r)) if redirect_ok(r) => redirect = Some(r.to_string()),
                ("redirect", _) => spec.errors.push(format!(
                    "line {at}: `redirect` is an address in the app's own scheme, like `redirect = \"ridge:/auth\"`"
                )),
                _ => spec.errors.push(format!(
                    "line {at}: `[auth]` has no `{key}`: it takes redirect; providers go in `[auth.<name>]`"
                )),
            },
            _ => {
                let t = tables.last_mut().expect("into 3 has a table");
                let Some(v) = text else {
                    spec.errors.push(format!(
                        "line {at}: `{key}` is text in quotes, like `{key} = \"...\"`"
                    ));
                    continue;
                };
                if !KEY_LIST.contains(&key) {
                    spec.errors.push(format!(
                        "line {at}: `[auth.{}]` has no `{key}`: it takes {KEYS}",
                        t.name
                    ));
                    continue;
                }
                t.keys.push((key.to_string(), v.to_string(), at));
            }
        }
    }
    let fallback = redirect.or_else(|| scheme.map(|s| format!("{s}:/auth")));
    for t in &tables {
        match resolve(t, fallback.as_deref()) {
            Ok(p) => spec.providers.push(p),
            Err(e) => spec.errors.push(e),
        }
    }
    spec
}

/// A table as the runtime uses it, or what's missing.
fn resolve(t: &Raw, fallback: Option<&str>) -> Result<Provider, String> {
    let at = t.at;
    let name = t.name.as_str();
    let mut p = Provider {
        name: name.to_string(),
        ..Provider::default()
    };
    for (key, v, line) in &t.keys {
        let address = matches!(key.as_str(), "issuer" | "authorize" | "token");
        if address && !v.starts_with("https://") {
            return Err(format!(
                "line {line}: `{key}` is an https address, like `{key} = \"https://login.example.com\"`"
            ));
        }
        if key == "redirect" && !redirect_ok(v) {
            return Err(format!(
                "line {line}: `redirect` is an address in the app's own scheme, like `redirect = \"ridge:/auth\"`"
            ));
        }
    }
    let client = t.get("client").unwrap_or("");
    p.ios = t.get("ios").unwrap_or(client).to_string();
    p.android = t.get("android").unwrap_or(client).to_string();
    p.web = t.get("web").unwrap_or(client).to_string();
    let own_redirect = t.get("redirect");
    match name {
        "apple" => {
            if let Some((key, _, line)) = t.keys.iter().find(|k| k.0 != "scopes") {
                return Err(format!(
                    "line {line}: `[auth.apple]` takes only `scopes`, not `{key}`: on an iPhone Sign in with Apple uses the app's own id"
                ));
            }
            p.issuer = "https://appleid.apple.com".into();
            p.scopes = t.get("scopes").unwrap_or("name email").to_string();
            return Ok(p);
        }
        "google" => {
            if p.ios.is_empty() && p.android.is_empty() && p.web.is_empty() {
                return Err(format!(
                    "line {at}: `[auth.google]` needs a client id from Google Cloud's console: `client = \"1234-abcd.apps.googleusercontent.com\"`"
                ));
            }
            p.issuer = GOOGLE_ISSUER.into();
            p.authorize = GOOGLE_AUTHORIZE.into();
            p.token = GOOGLE_TOKEN.into();
            p.scopes = t
                .get("scopes")
                .unwrap_or("openid email profile")
                .to_string();
            // Google sends a phone back to its client id, reversed.
            let google = |id: &str| match own_redirect {
                Some(r) => r.to_string(),
                None if id.is_empty() => String::new(),
                None => format!("{}:/oauthredirect", reversed(id)),
            };
            p.redirect_ios = google(&p.ios);
            p.redirect_android = google(&p.android);
            return Ok(p);
        }
        _ => {}
    }
    p.issuer = t
        .get("issuer")
        .unwrap_or("")
        .trim_end_matches('/')
        .to_string();
    p.authorize = t.get("authorize").unwrap_or("").to_string();
    p.token = t.get("token").unwrap_or("").to_string();
    if p.issuer.is_empty() && (p.authorize.is_empty() || p.token.is_empty()) {
        return Err(format!(
            "line {at}: `[auth.{name}]` needs an `issuer` (its endpoints are read from there), or both `authorize` and `token`"
        ));
    }
    if client.is_empty() && p.ios.is_empty() && p.android.is_empty() && p.web.is_empty() {
        return Err(format!(
            "line {at}: `[auth.{name}]` needs the app's client id: `client = \"...\"`"
        ));
    }
    p.scopes = t
        .get("scopes")
        .unwrap_or("openid profile email")
        .to_string();
    let Some(redirect) = own_redirect.or(fallback) else {
        return Err(format!(
            "line {at}: `[auth.{name}]` needs somewhere to come back to: `scheme = \"ridge\"` under `[app]` (sign-in comes back to ridge:/auth), or `redirect = \"ridge:/auth\"`"
        ));
    };
    p.redirect_ios = redirect.to_string();
    p.redirect_android = redirect.to_string();
    Ok(p)
}

/// `1234-abcd.apps.googleusercontent.com` as Google's redirect scheme,
/// `com.googleusercontent.apps.1234-abcd`.
pub fn reversed(client: &str) -> String {
    let mut parts: Vec<&str> = client.split('.').collect();
    parts.reverse();
    parts.join(".")
}

/// An address in a scheme of the app's own: `ridge:/auth`,
/// `ridge://auth`. Not `https:`, which the phone gives to the browser.
fn redirect_ok(r: &str) -> bool {
    match r.split_once(':') {
        Some((scheme, rest)) => {
            scheme
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
                && !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
                && !rest.is_empty()
        }
        None => false,
    }
}

fn valid_name(k: &str) -> bool {
    k.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The line without a `#` comment (outside quotes).
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = r#"
[app]
name = "Ridge"
scheme = "Ridge"

[auth.google]
client = "1234-abcd.apps.googleusercontent.com"
web = "1234-web.apps.googleusercontent.com"

[auth.apple]

[auth.ridge]   # the bank's own
issuer = "https://login.ridge.example/"
client = "ridge-app"
scopes = "openid offline_access"
"#;

    #[test]
    fn providers_resolve_for_each_platform() {
        let s = parse(TOML);
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        assert_eq!(s.names(), ["google", "apple", "ridge"]);
        let g = &s.providers[0];
        assert_eq!(g.ios, "1234-abcd.apps.googleusercontent.com");
        assert_eq!(g.web, "1234-web.apps.googleusercontent.com");
        assert_eq!(
            g.redirect_android,
            "com.googleusercontent.apps.1234-abcd:/oauthredirect"
        );
        assert_eq!(g.token, GOOGLE_TOKEN);
        assert_eq!(s.providers[1].scopes, "name email");
        let r = &s.providers[2];
        assert_eq!(r.issuer, "https://login.ridge.example");
        assert_eq!(r.authorize, "");
        assert_eq!(r.redirect_ios, "ridge:/auth");
        assert_eq!(r.scopes, "openid offline_access");
        assert_eq!(
            s.schemes(),
            ["com.googleusercontent.apps.1234-abcd", "ridge"]
        );
    }

    #[test]
    fn mistakes_say_what_to_write() {
        let e = |t: &str| parse(t).errors.join("\n");
        assert!(e("[auth.google]\n").contains("needs a client id"));
        assert!(e("[auth.okta]\nclient = \"x\"\n").contains("needs an `issuer`"));
        assert!(
            e("[auth.okta]\nissuer = \"https://o.example\"\nclient = \"x\"\n")
                .contains("somewhere to come back to")
        );
        assert!(e("[auth.okta]\nissuer = \"http://o.example\"\n").contains("https address"));
        assert!(e("[auth.apple]\nclient = \"x\"\n").contains("takes only `scopes`"));
        assert!(e("[auth.google]\nsecret = \"x\"\n").contains("has no `secret`"));
        assert!(e("[auth]\nredirect = \"https://x\"\n").contains("own scheme"));
        assert!(e("[auth.my app]\n").contains("can't name"));
        let s = parse(
            "[auth]\nredirect = \"ridge://done\"\n[auth.okta]\nissuer = \"https://o.example\"\nclient = \"x\"\n",
        );
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        assert_eq!(s.providers[0].redirect_android, "ridge://done");
    }
}
