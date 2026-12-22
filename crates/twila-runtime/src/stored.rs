//! `stored entity` records (ADR-027): `Payee.all`, `Payee.insert(p)`, ...
//!
//! Each stored entity has a table in [`crate::Storage`]. The runtime keeps
//! one live entity per record it has handed out (so `Payee.get(id)` twice
//! is the same record, and changing one changes what every view shows).
//! A change to a record's field marks it; marked records are written
//! before the next query of their table and at the end of the event, in
//! the event's commit. Views that read a table show again when it changes.
//!
//! The first use of a table in a launch compares the fields declared now
//! with those it was made with, and if they differ, moves every record
//! over: renamed fields (`was`) carry their values, new ones take their
//! defaults, removed ones go, and the `indexed` columns are filled anew.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use twila_vm::mir::{Program, Shape, TypeDef, TypeId, TypeKind};
use twila_vm::{Crash, Value, Vm};

use crate::Runtime;
use crate::persist;
use crate::table::{Cond, Key, Row, Test};

type Fields = Rc<RefCell<Vec<Value>>>;

/// What the runtime knows of one table this launch.
#[derive(Default)]
pub(crate) struct Table {
    /// Its fields match the declaration (moved over if they didn't).
    ready: bool,
    /// The records handed out, by id.
    live: HashMap<String, Weak<RefCell<Vec<Value>>>>,
    /// Records changed since they were last written.
    marked: Vec<Fields>,
}

/// How the table of a stored entity is named and what it was made with.
fn name(td: &TypeDef) -> &str {
    &td.name
}

/// The fields as declared, for telling whether a table needs moving over:
/// `id Id, indexed name String, phone String`.
pub(crate) fn schema(p: &Program, td: &TypeDef) -> String {
    td.fields
        .iter()
        .map(|f| {
            format!(
                "{}{} {}",
                if f.indexed { "indexed " } else { "" },
                f.name,
                shape_name(p, &f.shape)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn shape_name(p: &Program, s: &Shape) -> String {
    match s {
        Shape::Any => "Any".into(),
        Shape::Int => "Int".into(),
        Shape::Float => "Float".into(),
        Shape::Bool => "Bool".into(),
        Shape::Str => "String".into(),
        Shape::Id => "Id".into(),
        Shape::Date => "Date".into(),
        Shape::Duration => "Duration".into(),
        Shape::Money => "Money".into(),
        Shape::List(s) => format!("List<{}>", shape_name(p, s)),
        Shape::Map(s) => format!("Map<String, {}>", shape_name(p, s)),
        Shape::Optional(s) => format!("{}?", shape_name(p, s)),
        Shape::Type(t) => p.ty(*t).name.clone(),
        Shape::Token => "Case".into(),
        Shape::Fields(_) => "Any".into(),
        Shape::Location => "Location".into(),
        // As stored.lock files already say it.
        Shape::Set(_) => "Any".into(),
    }
}

fn keys_of(td: &TypeDef) -> Vec<String> {
    td.fields
        .iter()
        .filter(|f| f.indexed)
        .map(|f| f.name.clone())
        .collect()
}

/// The value `v` has in an index column.
fn key(p: &Program, v: &Value) -> Key {
    match v {
        Value::None => Key::Null,
        Value::Int(n) => Key::Int(*n),
        Value::Bool(b) => Key::Int(*b as i64),
        Value::Float(x) | Value::Date(x) | Value::Duration(x) => Key::Float(*x),
        Value::Str(s) | Value::Id(s) | Value::Token(s) => Key::Text(s.to_string()),
        Value::Case(t, k, vals) if vals.is_empty() => {
            Key::Text(p.ty(*t).cases[*k as usize].name.clone())
        }
        _ => Key::Null,
    }
}

/// Whether `v` is a value of `shape` (a record saved before a field's
/// type changed isn't).
fn fits(shape: &Shape, v: &Value) -> bool {
    match (shape, v) {
        (Shape::Any, _) => true,
        (Shape::Optional(_), Value::None) => true,
        (Shape::Optional(s), v) => fits(s, v),
        (Shape::Int, Value::Int(_))
        | (Shape::Float, Value::Float(_))
        | (Shape::Bool, Value::Bool(_))
        | (Shape::Str, Value::Str(_))
        | (Shape::Id, Value::Id(_))
        | (Shape::Date, Value::Date(_))
        | (Shape::Duration, Value::Duration(_))
        | (Shape::Money, Value::Money(..)) => true,
        (Shape::List(s), Value::List(items)) => items.iter().all(|x| fits(s, x)),
        (Shape::Set(s), Value::Set(items) | Value::List(items)) => items.iter().all(|x| fits(s, x)),
        (Shape::Map(s), Value::Map(kv)) => kv.iter().all(|(_, x)| fits(s, x)),
        (Shape::Type(t), Value::Record(u, _) | Value::Entity(u, _) | Value::Case(u, ..)) => t == u,
        _ => false,
    }
}

/// A value of `shape` for a record that has none: `""`, `0`, `[]`, `none`.
fn empty(shape: &Shape) -> Value {
    match shape {
        Shape::Id => Value::Id("".into()),
        Shape::Date => Value::Date(0.0),
        Shape::Duration => Value::Duration(0.0),
        s => crate::native::empty(Some(s)),
    }
}

fn id_of(p: &Program, t: TypeId, fields: &[Value]) -> String {
    let td = p.ty(t);
    match td.field("id").and_then(|i| fields.get(i)) {
        Some(Value::Id(s) | Value::Str(s)) => s.to_string(),
        Some(v) => v.to_string(),
        None => String::new(),
    }
}

fn table_of(v: Option<&Value>) -> Result<TypeId, Crash> {
    match v {
        Some(Value::Int(t)) => Ok(TypeId(*t as u32)),
        _ => Err(Crash::new("not a table")),
    }
}

/// The row that keeps a record with these fields.
fn record_row(p: &Program, t: TypeId, fields: &[Value]) -> Row {
    let td = p.ty(t);
    Row {
        id: id_of(p, t, fields),
        data: persist::encode(p, &Value::Entity(t, Rc::new(RefCell::new(fields.to_vec())))),
        keys: td
            .fields
            .iter()
            .zip(fields)
            .filter(|(f, _)| f.indexed)
            .map(|(_, v)| key(p, v))
            .collect(),
    }
}

impl Runtime {
    /// `Payee.all`, `Payee.insert(p)`, ...: `args[0]` is the table.
    pub(crate) fn table_call(
        &mut self,
        vm: &Vm,
        op: &str,
        args: &[Value],
    ) -> twila_vm::Result<Value> {
        if op == "changed" {
            if let Some(Value::Entity(t, f)) = args.first() {
                self.mark(*t, f);
            }
            return Ok(Value::Unit);
        }
        let t = table_of(args.first())?;
        self.ready(vm, t)?;
        self.write_marked(t);
        let p = &vm.module.program;
        let td = p.ty(t);
        let table = name(td).to_string();
        let record = |i: usize| match args.get(i) {
            Some(Value::Entity(u, f)) if *u == t => Ok(f.clone()),
            _ => Err(Crash::new(format!("not a {}", td.name))),
        };
        Ok(match op {
            "all" => {
                let rows = self.storage.rows(&table, &[]);
                self.records(vm, t, rows)?
            }
            "count" if args.len() == 1 => Value::Int(self.storage.count_rows(&table) as i64),
            "isEmpty" => Value::Bool(self.storage.count_rows(&table) == 0),
            "get" => {
                let id = match args.get(1) {
                    Some(Value::Id(s) | Value::Str(s)) => s.to_string(),
                    _ => return Ok(Value::None),
                };
                match self.storage.row(&table, &id) {
                    Some(row) => self.record(vm, t, row)?,
                    None => Value::None,
                }
            }
            "contains" => {
                let f = record(1)?;
                let id = id_of(p, t, &f.borrow());
                Value::Bool(self.storage.row(&table, &id).is_some())
            }
            "filter" | "find" | "count" | "removeWhere" => {
                let test = args.get(1).cloned().unwrap_or_default();
                let conds = self.conds(p, t, args.get(2));
                let rows = self.storage.rows(&table, &conds);
                let mut kept = Vec::new();
                for row in rows {
                    let r = self.record(vm, t, row)?;
                    if vm.call(&test, vec![r.clone()], self)?.truthy() {
                        kept.push(r);
                        if op == "find" {
                            break;
                        }
                    }
                }
                match op {
                    "filter" => Value::List(Rc::new(kept)),
                    "find" => kept.into_iter().next().unwrap_or(Value::None),
                    "count" => Value::Int(kept.len() as i64),
                    _ => {
                        for r in &kept {
                            if let Value::Entity(_, f) = r {
                                let id = id_of(p, t, &f.borrow());
                                self.forget(t, &id);
                                self.storage.delete_row(&table, &id);
                            }
                        }
                        if !kept.is_empty() {
                            self.table_changed(t);
                        }
                        Value::Unit
                    }
                }
            }
            "insert" => {
                let f = record(1)?;
                let id = id_of(p, t, &f.borrow());
                let row = record_row(p, t, &f.borrow());
                self.tables
                    .entry(t.0)
                    .or_default()
                    .live
                    .insert(id, Rc::downgrade(&f));
                self.storage.put_row(&table, row);
                self.table_changed(t);
                Value::Unit
            }
            "remove" => {
                let f = record(1)?;
                let id = id_of(p, t, &f.borrow());
                self.forget(t, &id);
                self.storage.delete_row(&table, &id);
                self.table_changed(t);
                Value::Unit
            }
            "clear" => {
                if let Some(tb) = self.tables.get_mut(&t.0) {
                    tb.live.clear();
                    tb.marked.clear();
                }
                self.storage.clear_table(&table);
                self.table_changed(t);
                Value::Unit
            }
            _ => return Err(Crash::new(format!("a table has no `{op}`"))),
        })
    }

    /// The query's conditions, from the compiler's plan: `[field, op,
    /// value]` for each comparison of an `indexed` field.
    fn conds(&self, p: &Program, t: TypeId, plan: Option<&Value>) -> Vec<Cond> {
        let Some(Value::List(items)) = plan else {
            return Vec::new();
        };
        let keys = keys_of(p.ty(t));
        items
            .iter()
            .filter_map(|c| {
                let Value::List(parts) = c else { return None };
                let field = parts.first()?.as_str()?;
                let test = Test::parse(parts.get(1)?.as_str()?)?;
                let cond = Cond {
                    key: keys.iter().position(|k| k == field)?,
                    test,
                    value: key(p, parts.get(2)?),
                };
                cond.usable().then_some(cond)
            })
            .collect()
    }

    /// A record of a table changed (`p.name = "Ama"`): written before the
    /// next query and at the end of the event. Only records the table
    /// holds; a new one isn't kept until it's inserted.
    fn mark(&mut self, t: TypeId, f: &Fields) {
        let p = &self.vm.module.program;
        let id = id_of(p, t, &f.borrow());
        let Some(tb) = self.tables.get_mut(&t.0) else {
            return;
        };
        let held = tb
            .live
            .get(&id)
            .and_then(Weak::upgrade)
            .is_some_and(|l| Rc::ptr_eq(&l, f));
        if !held {
            return;
        }
        if !tb.marked.iter().any(|m| Rc::ptr_eq(m, f)) {
            tb.marked.push(f.clone());
        }
        self.table_changed(t);
    }

    fn table_changed(&mut self, t: TypeId) {
        self.records_unsaved = true;
        self.changed_tables.insert(t.0);
        crate::invalidate(&mut self.instances);
        self.dirty = true;
    }

    fn forget(&mut self, t: TypeId, id: &str) {
        let vm = self.vm.clone();
        let p = &vm.module.program;
        if let Some(tb) = self.tables.get_mut(&t.0) {
            tb.live.remove(id);
            tb.marked.retain(|m| id_of(p, t, &m.borrow()) != id);
        }
    }

    /// Write table `t`'s changed records.
    fn write_marked(&mut self, t: TypeId) {
        let Some(tb) = self.tables.get_mut(&t.0) else {
            return;
        };
        let marked = std::mem::take(&mut tb.marked);
        if marked.is_empty() {
            return;
        }
        let vm = self.vm.clone();
        let p = &vm.module.program;
        let table = name(p.ty(t));
        for f in marked {
            let row = record_row(p, t, &f.borrow());
            self.storage.put_row(table, row);
        }
    }

    /// Write every changed record; the caller commits.
    pub(crate) fn save_records(&mut self) {
        let ts: Vec<u32> = self.tables.keys().copied().collect();
        for t in ts {
            self.write_marked(TypeId(t));
        }
    }

    fn records(&mut self, vm: &Vm, t: TypeId, rows: Vec<Row>) -> twila_vm::Result<Value> {
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(self.record(vm, t, row)?);
        }
        Ok(Value::List(Rc::new(out)))
    }

    /// The live record for `row`: the one handed out before, or a new one.
    fn record(&mut self, vm: &Vm, t: TypeId, row: Row) -> twila_vm::Result<Value> {
        if let Some(f) = self
            .tables
            .get(&t.0)
            .and_then(|tb| tb.live.get(&row.id))
            .and_then(Weak::upgrade)
        {
            return Ok(Value::Entity(t, f));
        }
        let fields = self.decode(vm, t, &row.data)?;
        let f = Rc::new(RefCell::new(fields));
        self.tables
            .entry(t.0)
            .or_default()
            .live
            .insert(row.id, Rc::downgrade(&f));
        Ok(Value::Entity(t, f))
    }

    /// A record's fields from its saved JSON, matched to the fields
    /// declared now: by name, else by the name it `was`, else the field's
    /// default, else an empty value (logged: the compiler stops changes
    /// that need one, E0217, but a phone may skip versions).
    fn decode(&mut self, vm: &Vm, t: TypeId, data: &str) -> twila_vm::Result<Vec<Value>> {
        let p = &vm.module.program;
        let td = p.ty(t);
        let saved = persist::decode_fields(p, data).unwrap_or_default();
        let mut out = Vec::with_capacity(td.fields.len());
        for f in &td.fields {
            let found = saved
                .iter()
                .find(|(n, _)| *n == f.name)
                .or_else(|| {
                    let was = f.was.as_deref()?;
                    saved.iter().find(|(n, _)| n == was)
                })
                .and_then(|(_, v)| v.clone())
                .filter(|v| fits(&f.shape, v));
            let v = match (found, f.default) {
                (Some(v), _) => v,
                (None, Some(d)) => vm.call_fn(d, Vec::new(), self)?,
                (None, None) => {
                    if !matches!(f.shape, Shape::Optional(_)) {
                        self.log.push(format!(
                            "warning: a stored {} has no `{}` it can use; it reads as empty",
                            td.name, f.name
                        ));
                    }
                    empty(&f.shape)
                }
            };
            out.push(v);
        }
        Ok(out)
    }

    /// Make table `t` ready for this launch: made, and its records moved
    /// over if its fields changed.
    fn ready(&mut self, vm: &Vm, t: TypeId) -> twila_vm::Result<()> {
        if self.tables.get(&t.0).is_some_and(|tb| tb.ready) {
            return Ok(());
        }
        let p = &vm.module.program;
        let td = p.ty(t);
        if td.kind != TypeKind::Entity || !td.stored {
            return Err(Crash::new(format!("`{}` isn't a stored entity", td.name)));
        }
        let table = name(td).to_string();
        let want = schema(p, td);
        let had = self.storage.table_schema(&table);
        self.tables.entry(t.0).or_default().ready = true;
        if had.as_deref() == Some(want.as_str()) {
            return Ok(());
        }
        let old = if had.is_some() {
            self.storage.rows(&table, &[])
        } else {
            Vec::new()
        };
        let mut moved = Vec::with_capacity(old.len());
        for row in &old {
            let fields = self.decode(vm, t, &row.data)?;
            moved.push(record_row(p, t, &fields));
        }
        self.storage.make_table(&table, &want, &keys_of(td));
        for row in moved {
            self.storage.put_row(&table, row);
        }
        if had.is_some() {
            self.log.push(format!(
                "moved {} stored {} record{} to its new fields",
                old.len(),
                td.name,
                if old.len() == 1 { "" } else { "s" }
            ));
        }
        self.records_unsaved = true;
        Ok(())
    }

    /// `storage.clear()` emptied the tables too.
    pub(crate) fn forget_tables(&mut self) {
        let ts: Vec<u32> = self.tables.keys().copied().collect();
        self.changed_tables.extend(ts);
        self.tables.clear();
        crate::invalidate(&mut self.instances);
        self.dirty = true;
    }
}
