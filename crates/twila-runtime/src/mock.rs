//! Canned HTTP responses, for runs with no network: headless, tests, and
//! dev builds on a device.

use twila_vm::Value;

use crate::{Mock, MockMessage};

impl Mock {
    /// A list of mocks as JSON:
    /// `[{"method": "POST", "url": "https://api.example.com/pay",
    ///    "status": 200, "body": {"id": "r-1"}, "delay": 1}]`
    /// and, each optional: `"headers": {"ETag": "7"}` on the response,
    /// `"times": 1` to answer only the first request, `"offline": true`
    /// for no answer at all (status 0). A socket or event stream:
    /// `{"socket": "wss://api.example.com/chat", "messages": [{"body": "hi",
    /// "delay": 1}]}`, or `"events": url` with `"event": "balance"` on each.
    pub fn parse_list(text: &str) -> Result<Vec<Mock>, String> {
        let bad = || {
            "isn't a list of mocks: [{\"method\", \"url\", \"status\", \"body\", \"delay\"}]"
                .to_string()
        };
        let Some(Value::List(items)) = twila_vm::json::parse(text) else {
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
                    ..Mock::default()
                });
                continue;
            }
            // A socket or event stream: `{"socket": "wss://...", "messages":
            // [{"body": ..., "delay": 1}]}`, or `"events"` with an `"event"` each.
            let stream = [("socket", "SOCKET"), ("events", "EVENTS")]
                .into_iter()
                .find_map(|(k, m)| Some((m, get(k)?.as_str()?)));
            if let Some((method, url)) = stream {
                let mut messages = Vec::new();
                if let Some(Value::List(list)) = get("messages") {
                    for m in list.iter() {
                        let Value::Map(kv) = m else {
                            return Err(format!(
                                "{url}: each message is {{\"body\": ..., \"delay\": 1}}"
                            ));
                        };
                        let get =
                            |k: &str| kv.iter().find(|e| e.0.as_str() == Some(k)).map(|e| &e.1);
                        messages.push(MockMessage {
                            delay: get("delay").and_then(Value::as_f64).unwrap_or(1.0),
                            event: get("event")
                                .and_then(Value::as_str)
                                .unwrap_or("message")
                                .to_string(),
                            body: match get("body") {
                                Some(Value::Str(s)) => s.to_string(),
                                Some(v) => json(v),
                                None => String::new(),
                            },
                        });
                    }
                }
                out.push(Mock {
                    method: method.into(),
                    url: url.to_string(),
                    status: match get("offline") {
                        Some(Value::Bool(true)) => 0,
                        _ => 101,
                    },
                    delay: get("delay").and_then(Value::as_f64).unwrap_or(0.2),
                    messages,
                    ..Mock::default()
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
                status: match get("offline") {
                    Some(Value::Bool(true)) => 0,
                    _ => get("status").and_then(Value::as_int).unwrap_or(200),
                },
                body: match get("body") {
                    Some(Value::Str(s)) => s.to_string(),
                    Some(v) => json(v),
                    None => String::new(),
                },
                delay: get("delay").and_then(Value::as_f64).unwrap_or(0.5),
                headers: match get("headers") {
                    Some(Value::Map(h)) => h
                        .iter()
                        .filter_map(|(k, v)| {
                            let v = match v {
                                Value::Str(s) => s.to_string(),
                                v => json(v),
                            };
                            Some((k.as_str()?.to_lowercase(), v))
                        })
                        .collect(),
                    _ => Vec::new(),
                },
                times: get("times")
                    .and_then(Value::as_int)
                    .map(|n| n.clamp(0, u32::MAX as i64) as u32),
                messages: Vec::new(),
                request: match get("request") {
                    Some(Value::Map(kv)) => kv
                        .iter()
                        .filter_map(|(k, v)| Some((k.as_str()?.to_string(), json(v))))
                        .collect(),
                    Some(_) => {
                        return Err(
                            "`request` is the fields a request's JSON body must have: {\"email\": \"a@example.com\"}".into(),
                        );
                    }
                    None => Vec::new(),
                },
            });
        }
        Ok(out)
    }

    /// Whether a request with this body is one this mock answers: always,
    /// unless it has `request` fields, which the body's JSON object must
    /// have with the same values.
    pub fn matches_body(&self, body: Option<&[u8]>) -> bool {
        if self.request.is_empty() {
            return true;
        }
        let Some(Value::Map(kv)) = body
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(twila_vm::json::parse)
        else {
            return false;
        };
        self.request.iter().all(|(k, want)| {
            kv.iter()
                .find(|e| e.0.as_str() == Some(k))
                .is_some_and(|e| json(&e.1) == *want)
        })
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
        let m = Mock::parse_list(
            r#"[{"url": "u", "status": 503, "times": 1, "headers": {"Retry-After": 2}},
                {"url": "v", "offline": true}]"#,
        )
        .unwrap();
        assert_eq!(m[0].times, Some(1));
        assert_eq!(m[0].headers, vec![("retry-after".into(), "2".into())]);
        assert_eq!((m[1].status, m[1].times), (0, None));
        // `request` picks out one body: other requests go to the next mock.
        let m = Mock::parse_list(
            r#"[{"method": "POST", "url": "u", "status": 401, "request": {"email": "a@x.io", "n": 2}}]"#,
        )
        .unwrap();
        assert!(m[0].matches_body(Some(br#"{"n": 2, "email": "a@x.io", "pin": "1"}"#)));
        assert!(!m[0].matches_body(Some(br#"{"email": "b@x.io", "n": 2}"#)));
        assert!(!m[0].matches_body(Some(br#"{"email": "a@x.io"}"#)));
        assert!(!m[0].matches_body(None));
        assert!(Mock::parse_list(r#"[{"url": "u", "request": 1}]"#).is_err());
        let m = Mock::parse_list(
            r#"[{"events": "https://a.io/live", "messages": [{"event": "balance", "body": {"n": 1}}, {"body": "hi", "delay": 2}]},
                {"socket": "wss://a.io/chat"}]"#,
        )
        .unwrap();
        assert_eq!(
            (m[0].method.as_str(), m[0].url.as_str()),
            ("EVENTS", "https://a.io/live")
        );
        assert_eq!(m[0].messages[0].event, "balance");
        assert_eq!(m[0].messages[0].body, r#"{"n":1}"#);
        assert_eq!(
            (m[0].messages[1].delay, m[0].messages[1].event.as_str()),
            (2.0, "message")
        );
        assert_eq!((m[1].method.as_str(), m[1].messages.len()), ("SOCKET", 0));
    }
}
