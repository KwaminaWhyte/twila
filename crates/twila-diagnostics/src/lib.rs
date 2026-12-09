//! One diagnostic model rendered as human text, JSON and (later) LSP.
//!
//! Every diagnostic follows docs/04 §1: a plain-words headline, the exact code
//! underlined, an optional "why", a fix-it where one exists, and an error code
//! with a `twila explain` page.

pub mod explain;
pub mod idioms;
mod json;
mod line_index;
mod render;
mod suggest;

pub use json::{quote, to_json};
pub use line_index::LineIndex;
pub use render::{Style, render};
pub use suggest::closest;

/// A byte range in one source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: u32, end: u32) -> Span {
        debug_assert!(start <= end);
        Span { start, end }
    }

    /// An empty span: a place to insert text.
    pub fn at(offset: u32) -> Span {
        Span::new(offset, offset)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// A secondary spot in the code, e.g. "declared here".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub span: Span,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    /// `twila fix` applies it without asking.
    High,
    /// `twila fix --all` applies it after showing a diff.
    Medium,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::High => "high",
            Confidence::Medium => "medium",
        }
    }
}

/// Replace `span` with `insert`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub insert: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub title: String,
    pub confidence: Confidence,
    pub edits: Vec<Edit>,
}

impl Fix {
    pub fn insert(title: impl Into<String>, at: u32, text: impl Into<String>) -> Fix {
        Fix {
            title: title.into(),
            confidence: Confidence::High,
            edits: vec![Edit {
                span: Span::at(at),
                insert: text.into(),
            }],
        }
    }

    pub fn replace(title: impl Into<String>, span: Span, text: impl Into<String>) -> Fix {
        Fix {
            title: title.into(),
            confidence: Confidence::High,
            edits: vec![Edit {
                span,
                insert: text.into(),
            }],
        }
    }

    pub fn remove(title: impl Into<String>, span: Span) -> Fix {
        Fix {
            title: title.into(),
            confidence: Confidence::High,
            edits: vec![Edit {
                span,
                insert: String::new(),
            }],
        }
    }

    pub fn medium(mut self) -> Fix {
        self.confidence = Confidence::Medium;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    /// The headline, in plain words.
    pub message: String,
    /// The main spot, underlined with `^`.
    pub span: Span,
    /// Text next to the `^` underline.
    pub label: Option<String>,
    /// Other spots, underlined with `─`.
    pub labels: Vec<Label>,
    /// Lines shown after the code, as `= ...`.
    pub notes: Vec<String>,
    pub fixes: Vec<Fix>,
}

impl Diagnostic {
    pub fn error(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic {
            code,
            severity: Severity::Error,
            message: message.into(),
            span,
            label: None,
            labels: Vec::new(),
            notes: Vec::new(),
            fixes: Vec::new(),
        }
    }

    pub fn with_label(mut self, text: impl Into<String>) -> Diagnostic {
        self.label = Some(text.into());
        self
    }

    pub fn with_secondary(mut self, span: Span, text: impl Into<String>) -> Diagnostic {
        self.labels.push(Label {
            span,
            text: text.into(),
        });
        self
    }

    pub fn with_note(mut self, text: impl Into<String>) -> Diagnostic {
        self.notes.push(text.into());
        self
    }

    pub fn with_fix(mut self, fix: Fix) -> Diagnostic {
        self.fixes.push(fix);
        self
    }
}

/// Applies edits to `src`. Edits must not overlap.
pub fn apply_edits(src: &str, edits: &[Edit]) -> String {
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse((e.span.start, e.span.end)));
    let mut out = src.to_string();
    for e in sorted {
        out.replace_range(e.span.start as usize..e.span.end as usize, &e.insert);
    }
    out
}

#[cfg(test)]
mod tests;
