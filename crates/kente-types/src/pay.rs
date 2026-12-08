//! Apple Pay and Google Pay: the `[pay]` table in the `kente.toml` beside
//! the app, used by `Pay.request(...)` (ADR-043).
//!
//! ```toml
//! [pay]
//! merchant = "merchant.com.clickesim.mobile"  # Apple Pay's merchant id
//! name = "Click Mobile"         # who's paid, as the sheets show it
//! country = "GH"                # where the merchant's account is
//! networks = ["visa", "mastercard"]   # cards taken (default visa, mastercard, amex)
//! google = "test"               # Google Pay's environment: test or production
//! googleMerchant = "BCR2DN4T..."      # Google Pay's merchant id, for production
//!
//! [pay.gateway]                 # Google Pay's tokenization, as the provider says
//! gateway = "stripe"
//! "stripe:version" = "2020-08-27"
//! "stripe:publishableKey" = "pk_test_..."
//! ```
//!
//! Kente charges nothing itself: the phone's wallet gives a token, and the
//! app's server charges it through its payment provider.

/// The cards a `[pay]` table may name.
pub const NETWORKS: [&str; 7] = [
    "visa",
    "mastercard",
    "amex",
    "discover",
    "jcb",
    "maestro",
    "interac",
];

const KEYS: &str = "merchant, name, country, networks, google and googleMerchant";

/// The `[pay]` table, resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PayConfig {
    /// Apple Pay's merchant id (`merchant.com.example`); "" for none.
    pub merchant: String,
    /// Who's paid, as the sheets show it ("" for the app's name).
    pub name: String,
    /// The merchant's country, two capital letters (ISO 3166).
    pub country: String,
    /// The cards taken, lower case (`visa`).
    pub networks: Vec<String>,
    /// Google Pay's environment: `test` or `production`.
    pub google: String,
    /// Google Pay's merchant id ("" for none; production needs it).
    pub google_merchant: String,
    /// `[pay.gateway]`: Google Pay's tokenization parameters, in order.
    pub gateway: Vec<(String, String)>,
}

/// The `[pay]` table of a kente.toml: none when it has no `[pay]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaySpec {
    pub config: Option<PayConfig>,
    /// What's wrong with the table, with line numbers.
    pub errors: Vec<String>,
}

/// Read `[pay]` and `[pay.gateway]` (and `[app] name`, the default
/// `name`); other tables are skipped.
pub fn parse(text: &str) -> PaySpec {
    let mut spec = PaySpec::default();
    let mut c = PayConfig {
        google: "test".into(),
        ..PayConfig::default()
    };
    let mut app_name = String::new();
    let mut seen = false;
    let mut at_table = 0;
    // 0: skipped, 1: `[app]`, 2: `[pay]`, 3: `[pay.gateway]`.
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
                "pay" => {
                    seen = true;
                    at_table = at;
                    2
                }
                "pay.gateway" => {
                    seen = true;
                    3
                }
                n if n.starts_with("pay.") => {
                    spec.errors.push(format!(
                        "line {at}: `[{n}]` isn't a table Kente reads: `[pay]` and `[pay.gateway]` are"
                    ));
                    0
                }
                _ => 0,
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
        let key = key.trim();
        let key = key
            .strip_prefix('"')
            .and_then(|k| k.strip_suffix('"'))
            .unwrap_or(key);
        let value = value.trim();
        let text = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .filter(|v| !v.contains('"'));
        match into {
            1 => {
                if key == "name"
                    && let Some(t) = text
                {
                    app_name = t.to_string();
                }
            }
            2 => {
                if key == "networks" {
                    match list(value) {
                        Some(items) => {
                            for i in &items {
                                if !NETWORKS.contains(&i.as_str()) {
                                    spec.errors.push(format!(
                                        "line {at}: `{i}` isn't a card network Kente knows: it's one of {}",
                                        NETWORKS.join(", ")
                                    ));
                                }
                            }
                            if items.is_empty() {
                                spec.errors.push(format!(
                                    "line {at}: `networks` names at least one card, like `networks = [\"visa\"]`"
                                ));
                            }
                            c.networks = items;
                        }
                        None => spec.errors.push(format!(
                            "line {at}: `networks` is a list, like `networks = [\"visa\", \"mastercard\"]`"
                        )),
                    }
                    continue;
                }
                let Some(v) = text else {
                    spec.errors.push(format!(
                        "line {at}: `{key}` is text in quotes, like `{key} = \"...\"`"
                    ));
                    continue;
                };
                match key {
                    "merchant" if v.starts_with("merchant.") && v.len() > "merchant.".len() => {
                        c.merchant = v.to_string();
                    }
                    "merchant" => spec.errors.push(format!(
                        "line {at}: `merchant` is Apple Pay's merchant id, which starts `merchant.`, like `merchant = \"merchant.com.example.shop\"`"
                    )),
                    "name" => c.name = v.to_string(),
                    "country" if v.len() == 2 && v.chars().all(|ch| ch.is_ascii_uppercase()) => {
                        c.country = v.to_string();
                    }
                    "country" => spec.errors.push(format!(
                        "line {at}: `country` is two capital letters (ISO 3166), like `country = \"GH\"`"
                    )),
                    "google" if v == "test" || v == "production" => c.google = v.to_string(),
                    "google" => spec.errors.push(format!(
                        "line {at}: `google` is Google Pay's environment: `\"test\"` or `\"production\"`"
                    )),
                    "googleMerchant" => c.google_merchant = v.to_string(),
                    _ => spec.errors.push(format!(
                        "line {at}: `[pay]` has no `{key}`: it takes {KEYS}; Google Pay's gateway goes in `[pay.gateway]`"
                    )),
                }
            }
            _ => match text {
                Some(v) => c.gateway.push((key.to_string(), v.to_string())),
                None => spec.errors.push(format!(
                    "line {at}: `{key}` is text in quotes, like `\"{key}\" = \"...\"`"
                )),
            },
        }
    }
    if !seen {
        return spec;
    }
    if c.country.is_empty() {
        spec.errors.push(format!(
            "line {at_table}: `[pay]` needs the merchant's country: `country = \"GH\"`"
        ));
    }
    if !c.gateway.is_empty() && !c.gateway.iter().any(|(k, _)| k == "gateway") {
        spec.errors.push(
            "`[pay.gateway]` needs `gateway`, your payment provider's name for Google Pay, like `gateway = \"stripe\"`".into(),
        );
    }
    if c.networks.is_empty() {
        c.networks = ["visa", "mastercard", "amex"].map(String::from).to_vec();
    }
    if c.name.is_empty() {
        c.name = app_name;
    }
    spec.config = Some(c);
    spec
}

/// `["a", "b"]` as its texts; none when it isn't a list of texts.
fn list(value: &str) -> Option<Vec<String>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let t = item
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .filter(|v| !v.contains('"'))?;
        out.push(t.to_ascii_lowercase());
    }
    Some(out)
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
name = "Click Mobile"

[pay]
merchant = "merchant.com.clickesim.mobile"   # Apple Pay
country = "GH"
networks = ["visa", "Mastercard"]

[pay.gateway]
gateway = "stripe"
"stripe:version" = "2020-08-27"
"stripe:publishableKey" = "pk_test_123"

[auth.google]
client = "x"
"#;

    #[test]
    fn the_table_resolves() {
        let s = parse(TOML);
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        let c = s.config.unwrap();
        assert_eq!(c.merchant, "merchant.com.clickesim.mobile");
        assert_eq!(c.name, "Click Mobile");
        assert_eq!(c.country, "GH");
        assert_eq!(c.networks, ["visa", "mastercard"]);
        assert_eq!(c.google, "test");
        assert_eq!(
            c.gateway,
            [
                ("gateway".to_string(), "stripe".to_string()),
                ("stripe:version".into(), "2020-08-27".into()),
                ("stripe:publishableKey".into(), "pk_test_123".into()),
            ]
        );
        assert_eq!(parse("[app]\nname = \"x\"\n"), PaySpec::default());
    }

    #[test]
    fn mistakes_say_what_to_write() {
        let e = |t: &str| parse(t).errors.join("\n");
        assert!(e("[pay]\n").contains("needs the merchant's country"));
        assert!(e("[pay]\ncountry = \"gh\"\n").contains("two capital letters"));
        assert!(
            e("[pay]\ncountry = \"GH\"\nmerchant = \"com.x\"\n").contains("starts `merchant.`")
        );
        assert!(e("[pay]\ncountry = \"GH\"\ngoogle = \"live\"\n").contains("`\"test\"` or"));
        assert!(
            e("[pay]\ncountry = \"GH\"\nnetworks = [\"visa\", \"amexx\"]\n").contains("`amexx`")
        );
        assert!(e("[pay]\ncountry = \"GH\"\nnetworks = \"visa\"\n").contains("is a list"));
        assert!(e("[pay]\ncountry = \"GH\"\nkey = \"x\"\n").contains("has no `key`"));
        assert!(
            e("[pay]\ncountry = \"GH\"\n[pay.gateway]\n\"stripe:version\" = \"1\"\n")
                .contains("needs `gateway`")
        );
        assert!(e("[pay.apple]\n").contains("isn't a table"));
        let c = parse("[pay]\ncountry = \"US\"\n").config.unwrap();
        assert_eq!(c.networks, ["visa", "mastercard", "amex"]);
    }
}
