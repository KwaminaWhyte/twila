//! MCP server that lets AI agents check, run and drive Twila apps.
//!
//! The Model Context Protocol over stdio: one JSON-RPC 2.0 message per
//! line in, one per line out (docs/05 §5, ADR-039). This crate speaks the
//! protocol; the tools themselves are the `twila` CLI's own code paths, which
//! `twila mcp` hands in as a [`Tools`].

pub mod docs;
pub mod json;

use std::io::{BufRead, Write};

pub use json::Json;

/// The protocol version this server speaks first.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Versions a client may ask for; it gets the one it asked for.
pub const SUPPORTED: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// One tool as `tools/list` shows it.
pub struct Tool {
    pub name: String,
    pub title: String,
    pub description: String,
    /// A JSON Schema object for the arguments.
    pub input_schema: Json,
    /// Tools that only read (`check`, `drive_tree`): clients may run them
    /// without asking.
    pub read_only: bool,
}

/// What a tool call gives back.
#[derive(Debug, Default)]
pub struct Reply {
    pub content: Vec<Content>,
    /// The tool ran but failed (a build error, no app running): the agent
    /// reads why and tries again.
    pub is_error: bool,
}

#[derive(Debug)]
pub enum Content {
    Text(String),
    /// A picture: its bytes and MIME type (`image/png`).
    Image(Vec<u8>, &'static str),
}

impl Reply {
    pub fn text(t: impl Into<String>) -> Reply {
        Reply {
            content: vec![Content::Text(t.into())],
            is_error: false,
        }
    }

    pub fn error(t: impl Into<String>) -> Reply {
        Reply {
            content: vec![Content::Text(t.into())],
            is_error: true,
        }
    }

    pub fn image(png: Vec<u8>, caption: impl Into<String>) -> Reply {
        Reply {
            content: vec![
                Content::Image(png, "image/png"),
                Content::Text(caption.into()),
            ],
            is_error: false,
        }
    }

    fn to_json(&self) -> Json {
        let content: Vec<Json> = self
            .content
            .iter()
            .map(|c| match c {
                Content::Text(t) => {
                    Json::obj([("type", "text".into()), ("text", t.as_str().into())])
                }
                Content::Image(bytes, mime) => Json::obj([
                    ("type", "image".into()),
                    ("data", json::base64(bytes).into()),
                    ("mimeType", (*mime).into()),
                ]),
            })
            .collect();
        Json::obj([
            ("content", content.into()),
            ("isError", self.is_error.into()),
        ])
    }
}

/// The tools a server offers.
pub trait Tools {
    fn list(&self) -> Vec<Tool>;
    /// Run a tool. `None`: there's no tool by that name.
    fn call(&mut self, name: &str, args: &Json) -> Option<Reply>;
}

/// Who the server is, for `initialize`.
pub struct Info {
    pub name: &'static str,
    pub version: &'static str,
    /// Told to the agent once, at the start: how to use the tools together.
    pub instructions: &'static str,
}

/// Answer requests from `input` on `output` until `input` ends.
pub fn serve(tools: &mut dyn Tools, info: &Info, input: impl BufRead, mut output: impl Write) {
    for line in input.lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = handle(tools, info, &line) {
            let _ = writeln!(output, "{answer}");
            let _ = output.flush();
        }
    }
}

/// Answer one JSON-RPC message; notifications get no answer.
pub fn handle(tools: &mut dyn Tools, info: &Info, line: &str) -> Option<Json> {
    let msg = match Json::parse(line) {
        Ok(m) => m,
        Err(e) => return Some(error(Json::Null, -32700, &format!("parse error: {e}"))),
    };
    let Json::Obj(_) = msg else {
        return Some(error(Json::Null, -32600, "a request is one JSON object"));
    };
    let id = msg.get("id").cloned();
    let Some(method) = msg.get("method").and_then(Json::as_str) else {
        // A response to something we never ask: ignore it.
        return None;
    };
    let empty = Json::Obj(Vec::new());
    let params = msg.get("params").unwrap_or(&empty);
    // Notifications (`notifications/initialized`, `notifications/cancelled`).
    let id = id?;
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Json::as_str);
            let version = match asked {
                Some(v) if SUPPORTED.contains(&v) => v,
                _ => PROTOCOL_VERSION,
            };
            Ok(Json::obj([
                ("protocolVersion", version.into()),
                (
                    "capabilities",
                    Json::obj([("tools", Json::obj([("listChanged", false.into())]))]),
                ),
                (
                    "serverInfo",
                    Json::obj([
                        ("name", info.name.into()),
                        ("title", "Twila".into()),
                        ("version", info.version.into()),
                    ]),
                ),
                ("instructions", info.instructions.into()),
            ]))
        }
        "ping" => Ok(Json::Obj(Vec::new())),
        "tools/list" => {
            let list: Vec<Json> = tools
                .list()
                .into_iter()
                .map(|t| {
                    Json::obj([
                        ("name", t.name.into()),
                        ("title", t.title.into()),
                        ("description", t.description.into()),
                        ("inputSchema", t.input_schema),
                        (
                            "annotations",
                            Json::obj([
                                ("readOnlyHint", t.read_only.into()),
                                ("openWorldHint", false.into()),
                            ]),
                        ),
                    ])
                })
                .collect();
            Ok(Json::obj([("tools", list.into())]))
        }
        "tools/call" => match params.get("name").and_then(Json::as_str) {
            None => Err((-32602, "`tools/call` needs a tool `name`".to_string())),
            Some(name) => {
                let args = params.get("arguments").unwrap_or(&empty);
                let list = tools.list();
                let wrong = list
                    .iter()
                    .find(|t| t.name == name)
                    .and_then(|t| wrong_arguments(t, args));
                match wrong {
                    Some(why) => Ok(Reply::error(why).to_json()),
                    None => match tools.call(name, args) {
                        Some(reply) => Ok(reply.to_json()),
                        None => {
                            let near = twila_diagnostics::closest(
                                name,
                                list.iter().map(|t| t.name.as_str()),
                            )
                            .map(|n| format!(": did you mean `{n}`?"))
                            .unwrap_or_default();
                            Err((-32602, format!("there's no tool called `{name}`{near}")))
                        }
                    },
                }
            }
        },
        // Nothing to list, but clients ask.
        "resources/list" => Ok(Json::obj([("resources", Json::Arr(Vec::new()))])),
        "prompts/list" => Ok(Json::obj([("prompts", Json::Arr(Vec::new()))])),
        other => Err((-32601, format!("method `{other}` isn't supported"))),
    };
    Some(match result {
        Ok(r) => Json::obj([("jsonrpc", "2.0".into()), ("id", id), ("result", r)]),
        Err((code, m)) => error(id, code, &m),
    })
}

fn error(id: Json, code: i64, message: &str) -> Json {
    Json::obj([
        ("jsonrpc", "2.0".into()),
        ("id", id),
        (
            "error",
            Json::obj([("code", code.into()), ("message", message.into())]),
        ),
    ])
}

/// A JSON Schema for an object with these properties. Each is
/// `(name, schema, required)`.
pub fn schema(props: &[(&str, Json, bool)]) -> Json {
    let properties = Json::Obj(
        props
            .iter()
            .map(|(n, s, _)| (n.to_string(), s.clone()))
            .collect(),
    );
    let required: Vec<Json> = props
        .iter()
        .filter(|(_, _, r)| *r)
        .map(|(n, _, _)| Json::from(*n))
        .collect();
    let mut out = Json::obj([
        ("type", "object".into()),
        ("properties", properties),
        ("additionalProperties", false.into()),
    ]);
    if !required.is_empty() {
        out.insert("required", required.into());
    }
    out
}

/// Why `args` don't fit the tool's schema, if they don't: an argument it
/// doesn't have (with the one it's likely a typo of), or one it needs
/// that's missing. An agent that sends `path` for `paths` hears so,
/// rather than having it ignored.
fn wrong_arguments(tool: &Tool, args: &Json) -> Option<String> {
    let names: Vec<&str> = match tool.input_schema.get("properties") {
        Some(Json::Obj(kv)) => kv.iter().map(|(k, _)| k.as_str()).collect(),
        _ => Vec::new(),
    };
    let takes = if names.is_empty() {
        "it takes none".to_string()
    } else {
        format!(
            "it takes {}",
            names
                .iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if let Json::Obj(given) = args {
        for (k, _) in given {
            if !names.contains(&k.as_str()) {
                let near = twila_diagnostics::closest(k, names.iter().copied())
                    .map(|n| format!("did you mean `{n}`? "))
                    .unwrap_or_default();
                return Some(format!(
                    "`{}` has no argument `{k}`: {near}{takes}",
                    tool.name
                ));
            }
        }
    }
    let required = tool
        .input_schema
        .get("required")
        .and_then(Json::as_array)
        .unwrap_or_default();
    for r in required.iter().filter_map(Json::as_str) {
        if args.get(r).is_none_or(|v| *v == Json::Null) {
            return Some(format!("`{}` needs `{r}`", tool.name));
        }
    }
    None
}

/// `{"type": "string", "description": ...}`
pub fn string(description: &str) -> Json {
    Json::obj([
        ("type", "string".into()),
        ("description", description.into()),
    ])
}

/// A string that's one of `values`.
pub fn one_of(description: &str, values: &[&str]) -> Json {
    Json::obj([
        ("type", "string".into()),
        (
            "enum",
            values
                .iter()
                .map(|v| Json::from(*v))
                .collect::<Vec<_>>()
                .into(),
        ),
        ("description", description.into()),
    ])
}

pub fn number(description: &str) -> Json {
    Json::obj([
        ("type", "number".into()),
        ("description", description.into()),
    ])
}

pub fn boolean(description: &str) -> Json {
    Json::obj([
        ("type", "boolean".into()),
        ("description", description.into()),
    ])
}

/// A list of strings.
pub fn strings(description: &str) -> Json {
    Json::obj([
        ("type", "array".into()),
        ("items", Json::obj([("type", "string".into())])),
        ("description", description.into()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;

    impl Tools for Echo {
        fn list(&self) -> Vec<Tool> {
            vec![Tool {
                name: "echo".into(),
                title: "Echo".into(),
                description: "Says it back.".into(),
                input_schema: schema(&[("text", string("What to say."), true)]),
                read_only: true,
            }]
        }

        fn call(&mut self, name: &str, args: &Json) -> Option<Reply> {
            (name == "echo").then(|| match args.get("text").and_then(Json::as_str) {
                Some(t) => Reply::text(t),
                None => Reply::error("`text` is missing"),
            })
        }
    }

    const INFO: Info = Info {
        name: "test",
        version: "0",
        instructions: "be kind",
    };

    fn run(lines: &[&str]) -> Vec<Json> {
        let input = lines.join("\n");
        let mut out = Vec::new();
        serve(&mut Echo, &INFO, input.as_bytes(), &mut out);
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| Json::parse(l).unwrap())
            .collect()
    }

    #[test]
    fn a_session() {
        let out = run(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":"three","method":"tools/call","params":{"name":"echo","arguments":{"text":"hi"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"echo","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nope"}}"#,
            r#"{"jsonrpc":"2.0","id":6,"method":"bogus"}"#,
            r#"{not json"#,
            r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#,
        ]);
        assert_eq!(out.len(), 8, "the notification gets no answer");
        let text = |j: &Json| {
            j.get("result")
                .unwrap()
                .get("content")
                .unwrap()
                .as_array()
                .unwrap()[0]
                .get("text")
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(text(&out[3]), "`echo` needs `text`");
        let init = out[0].get("result").unwrap();
        assert_eq!(
            init.get("protocolVersion").unwrap().as_str(),
            Some("2025-03-26")
        );
        assert_eq!(init.get("instructions").unwrap().as_str(), Some("be kind"));
        let tools = out[1].get("result").unwrap().get("tools").unwrap();
        assert_eq!(tools.as_array().unwrap().len(), 1);
        assert_eq!(
            out[2].to_string(),
            r#"{"jsonrpc":"2.0","id":"three","result":{"content":[{"type":"text","text":"hi"}],"isError":false}}"#
        );
        assert_eq!(
            out[3].get("result").unwrap().get("isError"),
            Some(&Json::Bool(true))
        );
        let code = |j: &Json| j.get("error").unwrap().get("code").unwrap().as_f64();
        assert_eq!(code(&out[4]), Some(-32602.0));
        assert_eq!(code(&out[5]), Some(-32601.0));
        assert_eq!(code(&out[6]), Some(-32700.0));
        assert_eq!(out[7].get("result"), Some(&Json::Obj(Vec::new())));
    }

    #[test]
    fn a_mistyped_argument_or_tool_is_named() {
        let out = run(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"echo","arguments":{"txt":"hi"}}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ecko","arguments":{}}}"#,
        ]);
        let result = out[0].get("result").unwrap();
        assert_eq!(result.get("isError"), Some(&Json::Bool(true)));
        assert!(
            result
                .to_string()
                .contains("`echo` has no argument `txt`: did you mean `text`? it takes `text`"),
            "{result}"
        );
        let error = out[1].get("error").unwrap().get("message").unwrap();
        assert_eq!(
            error.as_str(),
            Some("there's no tool called `ecko`: did you mean `echo`?")
        );
    }

    #[test]
    fn unknown_versions_get_ours() {
        let out = run(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
        ]);
        let v = out[0]
            .get("result")
            .unwrap()
            .get("protocolVersion")
            .unwrap();
        assert_eq!(v.as_str(), Some(PROTOCOL_VERSION));
    }

    #[test]
    fn images_are_base64() {
        let r = Reply::image(b"foo".to_vec(), "shot").to_json();
        assert!(
            r.to_string()
                .contains(r#"{"type":"image","data":"Zm9v","mimeType":"image/png"}"#)
        );
    }
}
