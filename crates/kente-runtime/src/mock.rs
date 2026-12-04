//! Canned HTTP responses, for runs with no network: headless, tests, and
//! dev builds on a device.

use kente_vm::Value;

use crate::Mock;

impl Mock {
    /// A list of mocks as JSON:
    /// `[{"method": "POST", "url": "https://api.example.com/pay",
    ///    "status": 200, "body": {"id": "r-1"}, "delay": 1}]`
    pub fn parse_list(text: &str) -> Result<Vec<Mock>, String> {
        let bad = || {
            "isn't a list of mocks: [{\"method\", \"url\", \"status\", \"body\", \"delay\"}]"
                .to_string()
        };
        let Some(Value::List(items)) = kente_vm::json::parse(text) else {
            return Err(bad());
        };
        let mut out = Vec::new();
        for item in items.iter() {
            let Value::Map(kv) = item else {
                return Err(bad());
            };
            let get = |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
            // A native function's answer (ADR-017): `{"native": "Wallet.balance", "result": 120}`.
            if let Some(native) = get("native").and_then(Value::as_str) {
                out.push(Mock {
                    method: "NATIVE".into(),
                    url: native.to_string(),
                    status: 200,
                    body: get("result").map_or_else(|| "null".into(), json),
                    delay: get("delay").and_then(Value::as_f64).unwrap_or(0.0),
                });
                continue;
            }
            out.push(Mock {
                method: get("method")
                    .and_then(Value::as_str)
                    .unwrap_or("GET")
                    .to_uppercase(),
                url: get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(bad)?
                    .to_string(),
                status: get("status").and_then(Value::as_int).unwrap_or(200),
                body: match get("body") {
                    Some(Value::Str(s)) => s.to_string(),
                    Some(v) => json(v),
                    None => String::new(),
                },
                delay: get("delay").and_then(Value::as_f64).unwrap_or(0.5),
            });
        }
        Ok(out)
    }
}

/// Write parsed JSON back out.
fn json(v: &Value) -> String {
    match v {
        Value::None => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(x) => x.to_string(),
        Value::Str(s) => quote(s),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Map(kv) => {
            let parts: Vec<String> = kv
                .iter()
                .map(|(k, v)| {
                    let key = k
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| k.to_string());
                    format!("{}:{}", quote(&key), json(v))
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        v => quote(&v.to_string()),
    }
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use crate::Mock;

    #[test]
    fn json_bodies_keep_their_keys() {
        let m =
            Mock::parse_list(r#"[{"url": "u", "body": {"id": "r-1", "n": [1, true]}}]"#).unwrap();
        assert_eq!(m[0].body, r#"{"id":"r-1","n":[1,true]}"#);
        assert_eq!((m[0].method.as_str(), m[0].status), ("GET", 200));
        assert!(Mock::parse_list("{}").is_err());
    }
}
