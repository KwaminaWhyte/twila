//! The tables of `stored entity`s (ADR-027), as storage sees them: rows of
//! tagged JSON under an id, plus the values of the `indexed` fields, which
//! queries test before the record's own test runs.

use std::collections::BTreeMap;

/// One record: its id, the record as tagged JSON (see `persist`), and the
/// values of its `indexed` fields, in the order the table was made with.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub data: String,
    pub keys: Vec<Key>,
}

/// An indexed field's value, as SQLite keeps it: `Bool` is 0 or 1, a
/// `Date` or `Duration` is seconds, an `Id` or a case of an enum is text.
#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Null,
    Int(i64),
    Float(f64),
    Text(String),
}

/// How a condition compares a row's key with its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Contains,
    StartsWith,
}

impl Test {
    pub fn parse(op: &str) -> Option<Test> {
        Some(match op {
            "==" => Test::Eq,
            "!=" => Test::Ne,
            "<" => Test::Lt,
            "<=" => Test::Le,
            ">" => Test::Gt,
            ">=" => Test::Ge,
            "contains" => Test::Contains,
            "startsWith" => Test::StartsWith,
            _ => return None,
        })
    }
}

/// `key <test> value`, for the key at `key`. A query keeps the rows where
/// every condition holds; a condition may keep more than the record's own
/// test would (never fewer), since that test decides in the end.
#[derive(Clone, Debug, PartialEq)]
pub struct Cond {
    pub key: usize,
    pub test: Test,
    pub value: Key,
}

impl Cond {
    /// A condition both SQLite and [`Cond::holds`] check the same way:
    /// `none` only with `==` and `!=`, order only between numbers, and
    /// `contains` and `startsWith` only on text.
    pub fn usable(&self) -> bool {
        match (&self.value, self.test) {
            (Key::Null, t) => matches!(t, Test::Eq | Test::Ne),
            (Key::Text(_), Test::Eq | Test::Ne | Test::Contains | Test::StartsWith) => true,
            (Key::Text(_), _) => false,
            (_, Test::Contains | Test::StartsWith) => false,
            _ => true,
        }
    }

    /// Whether a row with these keys passes.
    pub fn holds(&self, keys: &[Key]) -> bool {
        let Some(k) = keys.get(self.key) else {
            return true;
        };
        use std::cmp::Ordering::*;
        let order = || match (k, &self.value) {
            (Key::Int(a), Key::Int(b)) => Some(a.cmp(b)),
            (Key::Int(a), Key::Float(b)) => (*a as f64).partial_cmp(b),
            (Key::Float(a), Key::Int(b)) => a.partial_cmp(&(*b as f64)),
            (Key::Float(a), Key::Float(b)) => a.partial_cmp(b),
            (Key::Text(a), Key::Text(b)) => Some(a.cmp(b)),
            _ => None,
        };
        match self.test {
            Test::Eq => match (k, &self.value) {
                (Key::Null, Key::Null) => true,
                (Key::Null, _) | (_, Key::Null) => false,
                _ => order() == Some(Equal),
            },
            Test::Ne => match (k, &self.value) {
                (Key::Null, Key::Null) => false,
                (Key::Null, _) | (_, Key::Null) => true,
                _ => order() != Some(Equal),
            },
            Test::Lt => order() == Some(Less),
            Test::Le => matches!(order(), Some(Less | Equal)),
            Test::Gt => order() == Some(Greater),
            Test::Ge => matches!(order(), Some(Greater | Equal)),
            Test::Contains => {
                matches!((k, &self.value), (Key::Text(a), Key::Text(b)) if a.contains(b.as_str()))
            }
            Test::StartsWith => {
                matches!((k, &self.value), (Key::Text(a), Key::Text(b)) if a.starts_with(b.as_str()))
            }
        }
    }
}

/// A table in memory: [`crate::MemoryStorage`]'s, and a copy of a
/// database's for tests that restart an app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemTable {
    pub schema: String,
    pub keys: Vec<String>,
    /// Oldest first.
    pub rows: Vec<Row>,
}

impl MemTable {
    pub fn rows(&self, conds: &[Cond]) -> Vec<Row> {
        self.rows
            .iter()
            .filter(|r| conds.iter().all(|c| c.holds(&r.keys)))
            .cloned()
            .collect()
    }

    pub fn put(&mut self, row: Row) {
        match self.rows.iter_mut().find(|r| r.id == row.id) {
            Some(r) => *r = row,
            None => self.rows.push(row),
        }
    }

    pub fn delete(&mut self, id: &str) {
        self.rows.retain(|r| r.id != id);
    }
}

pub type MemTables = BTreeMap<String, MemTable>;
