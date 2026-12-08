//! The server's state and how it answers each message.
//!
//! A workspace is an app's folder (the nearest with a kente.toml) or, for a
//! file outside any app, the file's folder. Each holds one [`Driver`] with
//! the folder's programs, grouped as `kente check` groups them, so the
//! editor shows exactly what `kente check` prints. An edit changes one
//! file in the driver; the next idle moment rechecks what read it and
//! publishes the diagnostics that changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kente_diagnostics::{Diagnostic, Severity, Span};
use kente_driver::{Driver, workspace};
use kente_types::Checked;

use crate::analysis::{Analysis, Completion, Target};
use crate::json::{Json, obj};
use crate::text::{self, path_to_uri, range_json, uri_to_path};

/// The name a completion tries where the cursor is.
const PLACEHOLDER: &str = "kenteComplete";

/// A workspace folder bigger than this, with no kente.toml, isn't an app:
/// only the open file and what it imports are checked.
const MAX_FILES: usize = 2000;

struct Doc {
    text: String,
}

struct Space {
    folder: PathBuf,
    driver: Driver,
    /// The `.kn` files of the folder.
    files: Vec<PathBuf>,
    /// What each of those imports, to know when the programs change.
    imports: HashMap<PathBuf, Vec<PathBuf>>,
}

impl Space {
    fn regroup(&mut self) {
        let imports: Vec<Vec<PathBuf>> = self
            .files
            .iter()
            .map(|f| self.imports.get(f).cloned().unwrap_or_default())
            .collect();
        self.driver
            .set_programs(workspace::programs_from(&self.files, &imports));
    }

    /// Program `i`, checked.
    fn checked(&self, i: usize) -> Arc<Checked> {
        self.driver.checked_program(i)
    }

    /// The first program that has `path`, as `kente check` reports it.
    fn program_of(&self, path: &Path) -> Option<(usize, Arc<Checked>)> {
        (0..self.driver.programs().len()).find_map(|i| {
            let c = self.checked(i);
            c.program
                .files
                .iter()
                .any(|f| f.path == path)
                .then_some((i, c))
        })
    }
}

pub struct Server {
    docs: HashMap<PathBuf, Doc>,
    spaces: Vec<Space>,
    /// What was last published for each URI.
    published: HashMap<String, String>,
    dirty: bool,
    pub exit: bool,
}

impl Default for Server {
    fn default() -> Self {
        Server::new()
    }
}

fn response(id: &Json, result: Json) -> Json {
    obj([
        ("jsonrpc", "2.0".into()),
        ("id", id.clone()),
        ("result", result),
    ])
}

fn error(id: &Json, code: i32, message: &str) -> Json {
    obj([
        ("jsonrpc", "2.0".into()),
        ("id", id.clone()),
        (
            "error",
            obj([
                ("code", Json::Num(code as f64)),
                ("message", message.into()),
            ]),
        ),
    ])
}

fn notification(method: &str, params: Json) -> Json {
    obj([
        ("jsonrpc", "2.0".into()),
        ("method", method.into()),
        ("params", params),
    ])
}

fn location(path: &Path, text: &str, span: Span) -> Json {
    obj([
        ("uri", path_to_uri(path).into()),
        ("range", range_json(text, span)),
    ])
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
        && kente_syntax::SyntaxKind::from_keyword(s).is_none()
}

fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Server {
    pub fn new() -> Server {
        Server {
            docs: HashMap::new(),
            spaces: Vec::new(),
            published: HashMap::new(),
            dirty: false,
            exit: false,
        }
    }

    /// Answer one message: the responses and notifications to send.
    pub fn handle(&mut self, msg: &Json) -> Vec<Json> {
        let method = msg.get("method").str().unwrap_or("");
        let id = msg.get("id");
        let params = msg.get("params");
        // A response to something the server asked: nothing to do.
        if method.is_empty() {
            return Vec::new();
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.dispatch(method, params)
        }));
        match (id.is_null(), result) {
            (true, _) => Vec::new(),
            (false, Ok(Some(r))) => vec![response(id, r)],
            (false, Ok(None)) => vec![error(id, -32601, &format!("no method `{method}`"))],
            (false, Err(_)) => vec![error(id, -32603, &format!("`{method}` failed"))],
        }
    }

    /// `None` for a method the server doesn't have.
    fn dispatch(&mut self, method: &str, p: &Json) -> Option<Json> {
        let uri = p.at(&["textDocument", "uri"]).str().unwrap_or("");
        let path = uri_to_path(uri);
        let pos = p.get("position");
        Some(match method {
            "initialize" => initialize_result(),
            "initialized" | "$/cancelRequest" | "$/setTrace" => Json::Null,
            "shutdown" => Json::Null,
            "exit" => {
                self.exit = true;
                Json::Null
            }
            "textDocument/didOpen" => {
                let text = p.at(&["textDocument", "text"]).str().unwrap_or("");
                if let Some(path) = path {
                    self.open(path, text.to_string());
                }
                Json::Null
            }
            "textDocument/didChange" => {
                if let Some(path) = path
                    && let Some(doc) = self.docs.get_mut(&path)
                {
                    for change in p.get("contentChanges").arr() {
                        text::apply_change(&mut doc.text, change);
                    }
                    let t = doc.text.clone();
                    self.set_text(&path, t);
                }
                Json::Null
            }
            "textDocument/didClose" => {
                if let Some(path) = path {
                    self.docs.remove(&path);
                    // What's on disk is the file again.
                    if let Ok(t) = std::fs::read_to_string(&path) {
                        self.set_text(&path, t);
                    }
                }
                Json::Null
            }
            "textDocument/didSave" => {
                for s in &mut self.spaces {
                    s.driver.disk_changed();
                }
                self.dirty = true;
                Json::Null
            }
            "workspace/didChangeWatchedFiles" => {
                for change in p.get("changes").arr() {
                    if let Some(path) = change.get("uri").str().and_then(uri_to_path) {
                        self.watched(&path, change.get("type").u32() == Some(3));
                    }
                }
                Json::Null
            }
            "workspace/didChangeConfiguration" | "workspace/didChangeWorkspaceFolders" => {
                Json::Null
            }
            "textDocument/hover" => self.hover(&path?, pos),
            "textDocument/definition" => self.definition(&path?, pos),
            "textDocument/references" => self.references(
                &path?,
                pos,
                p.at(&["context", "includeDeclaration"])
                    .bool()
                    .unwrap_or(true),
            ),
            "textDocument/prepareRename" => self.prepare_rename(&path?, pos),
            "textDocument/rename" => self.rename(&path?, pos, p.get("newName").str().unwrap_or("")),
            "textDocument/completion" => self.completion(&path?, pos),
            "textDocument/codeAction" => self.code_actions(&path?, p.get("range")),
            "textDocument/formatting" => self.format(&path?),
            "textDocument/documentSymbol" => self.symbols(&path?),
            _ if method.starts_with("$/") => Json::Null,
            _ => return None,
        })
    }

    // ---------------------------------------------------------- documents

    fn open(&mut self, path: PathBuf, text: String) {
        self.docs.insert(path.clone(), Doc { text: text.clone() });
        if !self.spaces.iter().any(|s| s.files.contains(&path)) {
            self.add_space(&path);
        }
        self.set_text(&path, text);
    }

    fn add_space(&mut self, path: &Path) {
        let folder = workspace::app_folder(path)
            .or_else(|| path.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        if let Some(s) = self.spaces.iter_mut().find(|s| s.folder == folder) {
            // A new file in a folder already open.
            s.files.push(path.to_path_buf());
            s.files.sort();
            return;
        }
        let mut files = Vec::new();
        workspace::collect(&folder, &mut files);
        if files.len() > MAX_FILES {
            files.clear();
        }
        let mut files: Vec<PathBuf> = files.iter().map(|f| workspace::normalize(f)).collect();
        if !files.iter().any(|f| f == path) {
            files.push(path.to_path_buf());
        }
        files.sort();
        files.dedup();
        let mut driver = Driver::workspace();
        let mut imports = HashMap::new();
        for f in &files {
            let text = match self.docs.get(f) {
                Some(d) => d.text.clone(),
                None => std::fs::read_to_string(f).unwrap_or_default(),
            };
            imports.insert(f.clone(), workspace::imports_of(f, &text));
            driver.set_file(f.clone(), text);
        }
        let mut space = Space {
            folder,
            driver,
            files,
            imports,
        };
        space.regroup();
        self.spaces.push(space);
    }

    /// `path` now reads `text`, in every workspace that has it.
    fn set_text(&mut self, path: &Path, text: String) {
        for s in &mut self.spaces {
            if s.files.iter().any(|f| f == path) {
                let imports = workspace::imports_of(path, &text);
                s.driver.set_file(path.to_path_buf(), text.clone());
                if s.imports.get(path) != Some(&imports) {
                    s.imports.insert(path.to_path_buf(), imports);
                    s.regroup();
                }
            } else if s.driver.text(path).is_some() {
                s.driver.set_file(path.to_path_buf(), text.clone());
            } else {
                // A package or a file outside the folder: read from disk by
                // the checker, so hold it to follow its edits.
                let read = (0..s.driver.programs().len())
                    .any(|i| s.checked(i).program.files.iter().any(|f| f.path == path));
                if read {
                    s.driver.set_file(path.to_path_buf(), text.clone());
                }
            }
        }
        self.dirty = true;
    }

    /// A file changed on disk (not through the editor).
    fn watched(&mut self, path: &Path, deleted: bool) {
        self.dirty = true;
        if path.extension().is_some_and(|e| e == "kn") {
            if self.docs.contains_key(path) {
                return;
            }
            if deleted {
                for s in &mut self.spaces {
                    if s.files.iter().any(|f| f == path) {
                        s.files.retain(|f| f != path);
                        s.imports.remove(path);
                        s.driver.remove_file(path);
                        s.regroup();
                    }
                }
                return;
            }
            let Ok(text) = std::fs::read_to_string(path) else {
                return;
            };
            for s in &mut self.spaces {
                if path.starts_with(&s.folder) && !s.files.iter().any(|f| f == path) {
                    s.files.push(path.to_path_buf());
                    s.files.sort();
                }
            }
            self.set_text(path, text);
            return;
        }
        // kente.toml, kente.lock, fonts, translations.
        for s in &mut self.spaces {
            s.driver.disk_changed();
        }
    }

    fn space_of(&self, path: &Path) -> Option<&Space> {
        self.spaces
            .iter()
            .find(|s| s.files.iter().any(|f| f == path))
            .or_else(|| self.spaces.iter().find(|s| s.driver.text(path).is_some()))
    }

    /// The analysis of `path` in the first program that has it.
    fn analysis<R>(&self, path: &Path, f: impl FnOnce(&Analysis) -> R) -> Option<R> {
        let (_, c) = self.space_of(path)?.program_of(path)?;
        let a = Analysis::of(&c, path)?;
        Some(f(&a))
    }

    fn offset(&self, path: &Path, pos: &Json) -> Option<usize> {
        let text = &self.docs.get(path)?.text;
        Some(text::offset(
            text,
            pos.get("line").u32()?,
            pos.get("character").u32()?,
        ))
    }

    // ---------------------------------------------------------- diagnostics

    /// Publish the diagnostics that changed since the last call. The
    /// serving loop calls it when no message is waiting.
    pub fn idle(&mut self) -> Vec<Json> {
        if !self.dirty {
            return Vec::new();
        }
        self.dirty = false;
        let mut now: Vec<(String, String)> = Vec::new();
        let mut seen: Vec<PathBuf> = Vec::new();
        for s in &self.spaces {
            for i in 0..s.driver.programs().len() {
                let c = s.checked(i);
                for (id, f) in c.user_files() {
                    if seen.contains(&f.path) {
                        continue;
                    }
                    seen.push(f.path.clone());
                    let ds: Vec<Json> = c
                        .diagnostics(id)
                        .into_iter()
                        .chain(c.warnings(id))
                        .map(|d| diagnostic_json(d, &f.path, &f.text))
                        .collect();
                    now.push((path_to_uri(&f.path), Json::Arr(ds).to_string()));
                }
                // kente.toml's mistakes (ADR-028, ADR-033), at its top.
                if let Some(entry) = c.user_files().next().map(|(_, f)| f.path.clone()) {
                    let toml = entry.parent().unwrap_or(Path::new("")).join("kente.toml");
                    if !seen.contains(&toml) && toml.is_file() {
                        seen.push(toml.clone());
                        let ds: Vec<Json> = c
                            .env
                            .errors
                            .iter()
                            .chain(&c.auth.errors)
                            .chain(&c.pay.errors)
                            .map(|e| {
                                obj([
                                    ("range", range_json("", Span::at(0))),
                                    ("severity", 1u32.into()),
                                    ("source", "kente".into()),
                                    ("message", e.as_str().into()),
                                ])
                            })
                            .collect();
                        now.push((path_to_uri(&toml), Json::Arr(ds).to_string()));
                    }
                }
            }
        }
        let mut out = Vec::new();
        for (uri, ds) in now {
            if self.published.get(&uri) == Some(&ds) {
                continue;
            }
            let params = obj([
                ("uri", uri.as_str().into()),
                (
                    "diagnostics",
                    crate::json::parse(&ds).unwrap_or(Json::Arr(Vec::new())),
                ),
            ]);
            self.published.insert(uri, ds);
            out.push(notification("textDocument/publishDiagnostics", params));
        }
        out
    }

    /// The diagnostics `path` shows, as `kente check` gives them.
    fn diagnostics_of(&self, path: &Path) -> Option<(Vec<Diagnostic>, String)> {
        let (_, c) = self.space_of(path)?.program_of(path)?;
        let (id, f) = c.user_files().find(|(_, f)| f.path == path)?;
        let ds = c
            .diagnostics(id)
            .into_iter()
            .chain(c.warnings(id))
            .cloned()
            .collect();
        Some((ds, f.text.clone()))
    }

    // ---------------------------------------------------------- requests

    fn hover(&self, path: &Path, pos: &Json) -> Json {
        let Some(at) = self.offset(path, pos) else {
            return Json::Null;
        };
        self.analysis(path, |a| {
            let (span, value) = a.hover(at)?;
            Some(obj([
                (
                    "contents",
                    obj([("kind", "markdown".into()), ("value", value.into())]),
                ),
                ("range", range_json(a.text(), span)),
            ]))
        })
        .flatten()
        .unwrap_or(Json::Null)
    }

    fn definition(&self, path: &Path, pos: &Json) -> Json {
        let Some(at) = self.offset(path, pos) else {
            return Json::Null;
        };
        let Some(t) = self.analysis(path, |a| a.at(at)).flatten() else {
            return Json::Null;
        };
        if t.target.is_std() {
            return Json::Null;
        }
        let text = self.text_of(&t.target.path);
        location(&t.target.path, &text, t.target.span)
    }

    /// A file's text: the editor's if it's open, else the driver's or disk's.
    fn text_of(&self, path: &Path) -> String {
        if let Some(d) = self.docs.get(path) {
            return d.text.clone();
        }
        for s in &self.spaces {
            if let Some(t) = s.driver.text(path) {
                return t.to_string();
            }
        }
        std::fs::read_to_string(path).unwrap_or_default()
    }

    /// Every place in the workspace that names `target`, by file.
    fn uses(&self, path: &Path, target: &Target) -> Vec<(PathBuf, String, Vec<Span>)> {
        let Some(space) = self.space_of(path) else {
            return Vec::new();
        };
        let mut out: Vec<(PathBuf, String, Vec<Span>)> = Vec::new();
        for i in 0..space.driver.programs().len() {
            let c = space.checked(i);
            for (id, f) in c.user_files() {
                let a = Analysis { c: &c, file: id };
                let spans = a.references(target);
                if spans.is_empty() {
                    continue;
                }
                match out.iter_mut().find(|(p, _, _)| *p == f.path) {
                    Some((_, _, have)) => {
                        have.extend(spans);
                        have.sort_by_key(|s| (s.start, s.end));
                        have.dedup();
                    }
                    None => out.push((f.path.clone(), f.text.clone(), spans)),
                }
            }
        }
        out
    }

    fn references(&self, path: &Path, pos: &Json, with_decl: bool) -> Json {
        let Some(at) = self.offset(path, pos) else {
            return Json::Null;
        };
        let Some(o) = self.analysis(path, |a| a.at(at)).flatten() else {
            return Json::Arr(Vec::new());
        };
        let mut out = Vec::new();
        for (p, text, spans) in self.uses(path, &o.target) {
            for s in spans {
                if !with_decl && p == o.target.path && s == o.target.span {
                    continue;
                }
                out.push(location(&p, &text, s));
            }
        }
        Json::Arr(out)
    }

    /// What a rename at `pos` would rename, if it can.
    fn renamable(&self, path: &Path, pos: &Json) -> Option<(Span, Target)> {
        let at = self.offset(path, pos)?;
        let o = self.analysis(path, |a| a.at(at)).flatten()?;
        if o.import || o.target.is_std() {
            return None;
        }
        Some((o.span, o.target))
    }

    fn prepare_rename(&self, path: &Path, pos: &Json) -> Json {
        match self.renamable(path, pos) {
            Some((span, _)) => {
                let text = self.text_of(path);
                range_json(&text, span)
            }
            None => Json::Null,
        }
    }

    fn rename(&self, path: &Path, pos: &Json, new_name: &str) -> Json {
        if !is_ident(new_name) {
            return Json::Null;
        }
        let Some((_, target)) = self.renamable(path, pos) else {
            return Json::Null;
        };
        let changes: Vec<(String, Json)> = self
            .uses(path, &target)
            .into_iter()
            .map(|(p, text, spans)| {
                let edits = spans
                    .into_iter()
                    .map(|s| {
                        obj([
                            ("range", range_json(&text, s)),
                            ("newText", new_name.into()),
                        ])
                    })
                    .collect();
                (path_to_uri(&p), Json::Arr(edits))
            })
            .collect();
        obj([("changes", Json::Obj(changes))])
    }

    fn completion(&self, path: &Path, pos: &Json) -> Json {
        let items = self.complete(path, pos).unwrap_or_default();
        let items: Vec<Json> = items
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let mut fields = vec![
                    ("label".to_string(), Json::from(c.label.as_str())),
                    ("kind".to_string(), Json::from(c.kind as u32)),
                    ("sortText".to_string(), format!("{i:04}").into()),
                ];
                if !c.detail.is_empty() {
                    fields.push(("detail".to_string(), c.detail.into()));
                }
                if let Some(t) = c.insert {
                    fields.push(("insertText".to_string(), t.into()));
                }
                Json::Obj(fields)
            })
            .collect();
        obj([("isIncomplete", false.into()), ("items", Json::Arr(items))])
    }

    fn complete(&self, path: &Path, pos: &Json) -> Option<Vec<Completion>> {
        let text = &self.docs.get(path)?.text;
        let at = self.offset(path, pos)?;
        let start = text[..at]
            .char_indices()
            .rev()
            .take_while(|(_, c)| ident_char(*c))
            .last()
            .map_or(at, |(i, _)| i);
        let end = text[at..]
            .char_indices()
            .find(|(_, c)| !ident_char(*c))
            .map_or(text.len(), |(i, _)| at + i);
        if in_comment_or_text(text, start) {
            return Some(Vec::new());
        }
        let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
        if text[line_start..start].trim() == "use" {
            return Some(Analysis::std_modules());
        }
        let tried = format!("{}{PLACEHOLDER}{}", &text[..start], &text[end..]);
        let space = self.space_of(path)?;
        let (i, _) = space.program_of(path)?;
        let c = space.driver.checked_with(i, path, &tried);
        let a = Analysis::of(&c, path)?;
        Some(a.complete(start, PLACEHOLDER))
    }

    fn code_actions(&self, path: &Path, range: &Json) -> Json {
        let Some((ds, text)) = self.diagnostics_of(path) else {
            return Json::Arr(Vec::new());
        };
        let (a, b) = text::range_offsets(&text, range);
        let uri = path_to_uri(path);
        let mut out = Vec::new();
        for d in ds {
            let (s, e) = (d.span.start as usize, d.span.end as usize);
            if e < a || s > b {
                continue;
            }
            for (i, fix) in d.fixes.iter().enumerate() {
                let edits: Vec<Json> = fix
                    .edits
                    .iter()
                    .map(|e| {
                        obj([
                            ("range", range_json(&text, e.span)),
                            ("newText", e.insert.as_str().into()),
                        ])
                    })
                    .collect();
                out.push(obj([
                    ("title", fix.title.as_str().into()),
                    ("kind", "quickfix".into()),
                    (
                        "diagnostics",
                        Json::Arr(vec![diagnostic_json(&d, path, &text)]),
                    ),
                    (
                        "isPreferred",
                        (i == 0 && fix.confidence == kente_diagnostics::Confidence::High).into(),
                    ),
                    (
                        "edit",
                        obj([("changes", Json::Obj(vec![(uri.clone(), Json::Arr(edits))]))]),
                    ),
                ]));
            }
        }
        Json::Arr(out)
    }

    fn format(&self, path: &Path) -> Json {
        let Some(doc) = self.docs.get(path) else {
            return Json::Null;
        };
        let text = &doc.text;
        match kente_syntax::fmt::format(text) {
            Some(out) if out != *text && kente_syntax::fmt::same_tokens(text, &out) => {
                Json::Arr(vec![obj([
                    ("range", range_json(text, Span::new(0, text.len() as u32))),
                    ("newText", out.into()),
                ])])
            }
            _ => Json::Arr(Vec::new()),
        }
    }

    fn symbols(&self, path: &Path) -> Json {
        self.analysis(path, crate::symbols::document_symbols)
            .unwrap_or(Json::Arr(Vec::new()))
    }
}

/// Inside a comment or a string's text, where no completion makes sense.
fn in_comment_or_text(text: &str, at: usize) -> bool {
    use kente_syntax::SyntaxKind::*;
    let lexed = kente_syntax::lex(text);
    let mut start = 0usize;
    for t in &lexed.tokens {
        let end = start + t.len as usize;
        if start < at && at <= end {
            return matches!(t.kind, COMMENT | DOC_COMMENT | STRING_TEXT)
                || (t.kind == STRING_START && at == end);
        }
        start = end;
    }
    false
}

fn diagnostic_json(d: &Diagnostic, path: &Path, text: &str) -> Json {
    let mut message = d.message.clone();
    if let Some(l) = &d.label {
        message.push_str(&format!("\n{l}"));
    }
    for n in &d.notes {
        message.push_str(&format!("\n= {n}"));
    }
    let related: Vec<Json> = d
        .labels
        .iter()
        .map(|l| {
            obj([
                ("location", location(path, text, l.span)),
                ("message", l.text.as_str().into()),
            ])
        })
        .collect();
    obj([
        ("range", range_json(text, d.span)),
        (
            "severity",
            match d.severity {
                Severity::Error => 1u32,
                Severity::Warning => 2,
            }
            .into(),
        ),
        ("code", d.code.into()),
        ("source", "kente".into()),
        ("message", message.into()),
        ("relatedInformation", Json::Arr(related)),
    ])
}

fn initialize_result() -> Json {
    obj([
        (
            "capabilities",
            obj([
                ("positionEncoding", "utf-16".into()),
                (
                    "textDocumentSync",
                    obj([
                        ("openClose", true.into()),
                        ("change", 2u32.into()),
                        ("save", obj([("includeText", false.into())])),
                    ]),
                ),
                (
                    "completionProvider",
                    obj([("triggerCharacters", Json::Arr(vec![".".into()]))]),
                ),
                ("hoverProvider", true.into()),
                ("definitionProvider", true.into()),
                ("referencesProvider", true.into()),
                ("renameProvider", obj([("prepareProvider", true.into())])),
                ("documentFormattingProvider", true.into()),
                ("documentSymbolProvider", true.into()),
                (
                    "codeActionProvider",
                    obj([("codeActionKinds", Json::Arr(vec!["quickfix".into()]))]),
                ),
            ]),
        ),
        (
            "serverInfo",
            obj([
                ("name", "kente-lsp".into()),
                ("version", env!("CARGO_PKG_VERSION").into()),
            ]),
        ),
    ])
}
