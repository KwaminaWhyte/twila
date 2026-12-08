//! Where `stored state` lives on a device. [`SqliteStorage`] is what apps
//! use (ADR-016); [`FileStorage`], below, is the older format it imports.
//!
//! `FileStorage`: one file, replaced whole on each
//! commit. A commit writes a temporary file, flushes it to disk, renames it
//! over the old one and flushes the folder, so a crash or a kill at any
//! moment leaves either the old snapshot or the new one, never a mix. A
//! checksum catches a file damaged some other way; then it's set aside and
//! the app starts fresh rather than reading garbage.
//!
//! Disk writes happen on a writer thread, never the main one (ADR-006):
//! a commit hands it the snapshot and returns. If commits come faster than
//! the disk, the writer skips to the newest snapshot.
//!
//! Format: `kente-storage 1 <entries> <fnv-1a of the rest>\n`, then
//! `key\tvalue\n` per entry (values are JSON, keys `App.name`: neither
//! holds a tab or a newline).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use kente_runtime::Storage;
use kente_runtime::table::{Cond, Key, MemTable, MemTables, Row, Test};

pub struct FileStorage {
    map: BTreeMap<String, String>,
    dirty: bool,
    /// Why loading failed, for the runtime's log.
    pub problem: Option<String>,
    writer: Arc<Writer>,
    /// Commits handed to the writer.
    sent: u64,
}

/// What the writer thread shares with the storage.
struct Writer {
    path: PathBuf,
    state: Mutex<Pending>,
    wake: Condvar,
}

#[derive(Default)]
struct Pending {
    /// The newest snapshot not yet written, and its commit number.
    next: Option<(u64, Vec<u8>)>,
    /// The last commit on disk.
    written: u64,
    /// The last write's error, if it failed.
    error: Option<String>,
}

impl Writer {
    fn run(self: Arc<Self>) {
        loop {
            let (n, bytes) = {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(job) = st.next.take() {
                        break job;
                    }
                    st = self.wake.wait(st).unwrap_or_else(|e| e.into_inner());
                }
            };
            let r = replace(&self.path, &bytes);
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match r {
                Ok(()) => {
                    st.written = n;
                    st.error = None;
                }
                Err(e) => {
                    st.error = Some(format!("couldn't save stored state: {e}"));
                    // Try again with this snapshot unless a newer one came.
                    if st.next.is_none() {
                        st.next = Some((n, bytes));
                        drop(st);
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    }
                }
            }
            self.wake.notify_all();
        }
    }
}

impl FileStorage {
    /// The storage in `path`, loaded now.
    pub fn open(path: impl Into<PathBuf>) -> FileStorage {
        let path = path.into();
        let mut problem = None;
        let map = match fs::read(&path) {
            Ok(bytes) => match parse(&bytes) {
                Some(m) => m,
                None => {
                    let aside = path.with_extension("damaged");
                    let _ = fs::rename(&path, &aside);
                    problem = Some(format!(
                        "stored state was damaged; kept it as {} and started fresh",
                        aside.display()
                    ));
                    BTreeMap::new()
                }
            },
            Err(_) => BTreeMap::new(),
        };
        let writer = Arc::new(Writer {
            path,
            state: Mutex::new(Pending::default()),
            wake: Condvar::new(),
        });
        let w = writer.clone();
        std::thread::Builder::new()
            .name("kente-storage".into())
            .spawn(move || w.run())
            .expect("a thread for saving");
        FileStorage {
            map,
            dirty: false,
            problem,
            writer,
            sent: 0,
        }
    }

    /// Block until every commit so far is on disk (tests, shutting down).
    pub fn wait(&self) {
        let mut st = self.writer.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.written < self.sent && st.error.is_none() {
            st = self.writer.wake.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Why the last save failed, if it did.
    pub fn save_error(&self) -> Option<String> {
        self.writer.state.lock().ok()?.error.clone()
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.map
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn serialize(map: &BTreeMap<String, String>) -> Vec<u8> {
    let mut body = String::new();
    for (k, v) in map {
        body.push_str(k);
        body.push('\t');
        body.push_str(v);
        body.push('\n');
    }
    let mut out = format!(
        "kente-storage 1 {} {:016x}\n",
        map.len(),
        fnv(body.as_bytes())
    )
    .into_bytes();
    out.extend(body.into_bytes());
    out
}

fn parse(bytes: &[u8]) -> Option<BTreeMap<String, String>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let (head, body) = text.split_once('\n')?;
    let mut h = head.split(' ');
    if h.next()? != "kente-storage" || h.next()? != "1" {
        return None;
    }
    let n: usize = h.next()?.parse().ok()?;
    let sum = u64::from_str_radix(h.next()?, 16).ok()?;
    if fnv(body.as_bytes()) != sum {
        return None;
    }
    let map: BTreeMap<String, String> = body
        .lines()
        .map(|l| {
            l.split_once('\t')
                .map(|(k, v)| (k.to_string(), v.to_string()))
        })
        .collect::<Option<_>>()?;
    (map.len() == n).then_some(map)
}

/// Replace `path` with `bytes`, durably and all at once.
fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    // The rename itself is only durable once the folder is.
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}

impl Storage for FileStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: String) {
        if self.map.get(key) != Some(&value) {
            self.map.insert(key.to_string(), value);
            self.dirty = true;
        }
    }

    fn clear(&mut self) {
        if !self.map.is_empty() {
            self.map.clear();
            self.dirty = true;
        }
    }

    fn commit(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.sent += 1;
        let bytes = serialize(&self.map);
        let mut st = self.writer.state.lock().unwrap_or_else(|e| e.into_inner());
        st.next = Some((self.sent, bytes));
        self.writer.wake.notify_all();
    }
}

/// Stored state in SQLite (ADR-016): one row per stored value, so a
/// commit writes only what changed. Reads come from memory; the writer
/// thread applies each commit's changes in one transaction, and SQLite's
/// journal makes it all or nothing across crashes.
///
/// The first open imports a [`FileStorage`] file left by an older build.
pub struct SqliteStorage {
    map: BTreeMap<String, String>,
    /// Changes since the last commit: a value, or `None` for removed.
    changes: BTreeMap<String, Option<String>>,
    cleared: bool,
    pub problem: Option<String>,
    writer: Arc<SqlWriter>,
    sent: u64,
    /// Reads the tables of stored entities (ADR-027) on the main thread.
    /// In WAL mode the writer never blocks it.
    reader: Option<rusqlite::Connection>,
    /// Each table's schema and `indexed` columns, as made.
    schemas: BTreeMap<String, (String, Vec<String>)>,
    /// Table changes the writer hasn't written yet, oldest first, each
    /// with its commit number (the next one, while uncommitted). Reads
    /// see them over what the database holds.
    pending: Vec<(u64, TableOp)>,
    /// The next `seq` (a row's place) per table.
    seqs: BTreeMap<String, i64>,
}

/// A change to the tables, in the order made.
#[derive(Clone, Debug)]
enum TableOp {
    Make {
        table: String,
        schema: String,
        keys: Vec<String>,
    },
    Put {
        table: String,
        row: Row,
        seq: i64,
    },
    Delete {
        table: String,
        id: String,
    },
    Clear {
        table: String,
    },
    /// `storage.clear()`: every table goes.
    ClearAll,
}

impl TableOp {
    /// Whether, from here on, `table` holds nothing older.
    fn empties(&self, table: &str) -> bool {
        match self {
            TableOp::Make { table: t, .. } | TableOp::Clear { table: t } => t == table,
            TableOp::ClearAll => true,
            _ => false,
        }
    }
}

/// The SQL name of a stored entity's table and of its key columns.
fn sql_table(table: &str) -> String {
    format!("\"rec_{table}\"")
}

fn sql_key(key: &str) -> String {
    format!("\"k_{key}\"")
}

fn sql_value(k: &Key) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match k {
        Key::Null => V::Null,
        Key::Int(n) => V::Integer(*n),
        Key::Float(x) => V::Real(*x),
        Key::Text(s) => V::Text(s.clone()),
    }
}

fn key_value(v: rusqlite::types::ValueRef) -> Key {
    use rusqlite::types::ValueRef as V;
    match v {
        V::Integer(n) => Key::Int(n),
        V::Real(x) => Key::Float(x),
        V::Text(t) => Key::Text(String::from_utf8_lossy(t).into_owned()),
        _ => Key::Null,
    }
}

/// `WHERE` for `conds` over `keys`, and its parameters.
fn sql_where(keys: &[String], conds: &[Cond]) -> (String, Vec<rusqlite::types::Value>) {
    let mut parts = Vec::new();
    let mut params = Vec::new();
    for c in conds {
        let Some(k) = keys.get(c.key).map(|k| sql_key(k)) else {
            continue;
        };
        let v = sql_value(&c.value);
        let null = matches!(c.value, Key::Null);
        parts.push(match (c.test, null) {
            (Test::Eq, true) => format!("{k} IS NULL"),
            (Test::Ne, true) => format!("{k} IS NOT NULL"),
            (_, true) => continue,
            (Test::Eq, _) => format!("{k} = ?"),
            (Test::Ne, _) => format!("({k} != ? OR {k} IS NULL)"),
            (Test::Lt, _) => format!("{k} < ?"),
            (Test::Le, _) => format!("{k} <= ?"),
            (Test::Gt, _) => format!("{k} > ?"),
            (Test::Ge, _) => format!("{k} >= ?"),
            (Test::Contains, _) => format!("instr({k}, ?) > 0"),
            (Test::StartsWith, _) => {
                params.push(v.clone());
                format!("substr({k}, 1, length(?)) = ?")
            }
        });
        params.push(v);
    }
    if parts.is_empty() {
        (String::new(), params)
    } else {
        (format!(" WHERE {}", parts.join(" AND ")), params)
    }
}

fn apply_table_op(tx: &rusqlite::Transaction, op: &TableOp) -> rusqlite::Result<()> {
    match op {
        TableOp::Make {
            table,
            schema,
            keys,
        } => {
            let t = sql_table(table);
            let cols: String = keys.iter().map(|k| format!(", {}", sql_key(k))).collect();
            tx.execute_batch(&format!(
                "DROP TABLE IF EXISTS {t};
                 CREATE TABLE {t} (id TEXT PRIMARY KEY, seq INTEGER NOT NULL, data TEXT NOT NULL{cols});
                 CREATE INDEX \"rec_{table}_seq\" ON {t} (seq);"
            ))?;
            for k in keys {
                tx.execute_batch(&format!(
                    "CREATE INDEX \"rec_{table}_{k}\" ON {t} ({})",
                    sql_key(k)
                ))?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO kente_tables (name, schema, keys) VALUES (?1, ?2, ?3)",
                (table, schema, keys.join(",")),
            )?;
        }
        TableOp::Put { table, row, seq } => {
            let keys: Vec<String> = tx
                .query_row(
                    "SELECT keys FROM kente_tables WHERE name = ?1",
                    [table],
                    |r| r.get::<_, String>(0),
                )
                .map(|k| split_keys(&k))?;
            let cols: String = keys.iter().map(|k| format!(", {}", sql_key(k))).collect();
            let marks: String = keys.iter().map(|_| ", ?").collect();
            let sets: String = keys
                .iter()
                .map(|k| format!(", {0} = excluded.{0}", sql_key(k)))
                .collect();
            let mut params: Vec<rusqlite::types::Value> = vec![
                row.id.clone().into(),
                (*seq).into(),
                row.data.clone().into(),
            ];
            params.extend(row.keys.iter().map(sql_value));
            params.resize(3 + keys.len(), rusqlite::types::Value::Null);
            tx.prepare_cached(&format!(
                "INSERT INTO {} (id, seq, data{cols}) VALUES (?, ?, ?{marks})
                 ON CONFLICT(id) DO UPDATE SET data = excluded.data{sets}",
                sql_table(table)
            ))?
            .execute(rusqlite::params_from_iter(params))?;
        }
        TableOp::Delete { table, id } => {
            tx.prepare_cached(&format!("DELETE FROM {} WHERE id = ?1", sql_table(table)))?
                .execute([id])?;
        }
        TableOp::Clear { table } => {
            tx.execute(&format!("DELETE FROM {}", sql_table(table)), [])?;
        }
        TableOp::ClearAll => {
            let names: Vec<String> = tx
                .prepare("SELECT name FROM kente_tables")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for n in names {
                tx.execute_batch(&format!("DROP TABLE IF EXISTS {}", sql_table(&n)))?;
            }
            tx.execute("DELETE FROM kente_tables", [])?;
        }
    }
    Ok(())
}

fn split_keys(k: &str) -> Vec<String> {
    k.split(',')
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .collect()
}

struct SqlWriter {
    state: Mutex<SqlPending>,
    wake: Condvar,
}

#[derive(Default)]
struct SqlPending {
    /// Commits not yet written, merged: later changes replace earlier ones.
    cleared: bool,
    changes: BTreeMap<String, Option<String>>,
    /// Table changes not yet written, in order.
    tables: Vec<TableOp>,
    /// The commit number the merged changes reach.
    upto: u64,
    written: u64,
    error: Option<String>,
}

impl SqlWriter {
    fn run(self: Arc<Self>, mut db: rusqlite::Connection) {
        loop {
            let (upto, cleared, changes, tables) = {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                while st.upto == st.written {
                    st = self.wake.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                (
                    st.upto,
                    std::mem::take(&mut st.cleared),
                    std::mem::take(&mut st.changes),
                    std::mem::take(&mut st.tables),
                )
            };
            let r = write_all(&mut db, cleared, &changes, &tables);
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match r {
                Ok(()) => {
                    st.written = upto;
                    st.error = None;
                }
                Err(e) => {
                    st.error = Some(format!("couldn't save stored state: {e}"));
                    // Put them back under anything newer, and try again;
                    // a newer clear makes them moot.
                    if !st.cleared {
                        let newer = std::mem::take(&mut st.changes);
                        st.cleared = cleared;
                        st.changes = changes;
                        st.changes.extend(newer);
                    }
                    let newer = std::mem::take(&mut st.tables);
                    st.tables = tables;
                    st.tables.extend(newer);
                    drop(st);
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    continue;
                }
            }
            self.wake.notify_all();
        }
    }
}

fn write_changes(
    db: &mut rusqlite::Connection,
    cleared: bool,
    changes: &BTreeMap<String, Option<String>>,
) -> rusqlite::Result<()> {
    write_all(db, cleared, changes, &[])
}

/// One commit's changes (or several, merged), in one transaction.
fn write_all(
    db: &mut rusqlite::Connection,
    cleared: bool,
    changes: &BTreeMap<String, Option<String>>,
    tables: &[TableOp],
) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    if cleared {
        tx.execute("DELETE FROM stored", [])?;
    }
    {
        let mut put =
            tx.prepare_cached("INSERT OR REPLACE INTO stored (key, value) VALUES (?1, ?2)")?;
        let mut del = tx.prepare_cached("DELETE FROM stored WHERE key = ?1")?;
        for (k, v) in changes {
            match v {
                Some(v) => put.execute((k, v))?,
                None => del.execute([k])?,
            };
        }
    }
    for op in tables {
        apply_table_op(&tx, op)?;
    }
    tx.commit()
}

fn open_db(path: &Path) -> rusqlite::Result<rusqlite::Connection> {
    let db = rusqlite::Connection::open(path)?;
    // WAL: commits append, readers never block; FULL: each commit is on
    // disk before the next event's.
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "FULL")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS stored (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS kente_tables (name TEXT PRIMARY KEY, schema TEXT NOT NULL, keys TEXT NOT NULL)",
    )?;
    Ok(db)
}

impl SqliteStorage {
    /// The storage in the SQLite file `path`, loaded now.
    pub fn open(path: impl Into<PathBuf>) -> SqliteStorage {
        let path = path.into();
        let mut problem = None;
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let mut db = open_db(&path).or_else(|e| {
            // Not a database we can use: keep it aside, start fresh.
            let aside = path.with_extension("damaged");
            let _ = fs::rename(&path, &aside);
            problem = Some(format!(
                "stored state couldn't be opened ({e}); kept it as {} and started fresh",
                aside.display()
            ));
            open_db(&path)
        });
        let mut map = BTreeMap::new();
        if let Ok(db) = &mut db {
            let rows = db
                .prepare("SELECT key, value FROM stored")
                .and_then(|mut q| {
                    q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                        .collect::<rusqlite::Result<BTreeMap<_, _>>>()
                });
            match rows {
                Ok(m) => map = m,
                Err(e) => problem = Some(format!("couldn't read stored state: {e}")),
            }
            // An older build's file: bring it over once, then set it aside.
            let old = path.with_file_name("state");
            if map.is_empty()
                && old != path
                && let Some(m) = fs::read(&old).ok().and_then(|b| parse(&b))
            {
                let changes = m
                    .iter()
                    .map(|(k, v)| (k.clone(), Some(v.clone())))
                    .collect();
                if write_changes(db, false, &changes).is_ok() {
                    map = m;
                    let _ = fs::rename(&old, old.with_extension("imported"));
                }
            }
        }
        let mut schemas = BTreeMap::new();
        if let Ok(db) = &db {
            let rows = db
                .prepare("SELECT name, schema, keys FROM kente_tables")
                .and_then(|mut q| {
                    q.query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            (r.get::<_, String>(1)?, split_keys(&r.get::<_, String>(2)?)),
                        ))
                    })?
                    .collect::<rusqlite::Result<BTreeMap<_, _>>>()
                });
            match rows {
                Ok(m) => schemas = m,
                Err(e) => problem = Some(format!("couldn't read stored records: {e}")),
            }
        }
        let reader = db
            .as_ref()
            .ok()
            .and_then(|_| rusqlite::Connection::open(&path).ok());
        let writer = Arc::new(SqlWriter {
            state: Mutex::new(SqlPending::default()),
            wake: Condvar::new(),
        });
        match db {
            Ok(db) => {
                let w = writer.clone();
                std::thread::Builder::new()
                    .name("kente-storage".into())
                    .spawn(move || w.run(db))
                    .expect("a thread for saving");
            }
            Err(e) => {
                problem = Some(format!("stored state can't be saved on this device: {e}"));
                writer.state.lock().unwrap_or_else(|e| e.into_inner()).error = problem.clone();
            }
        }
        SqliteStorage {
            map,
            changes: BTreeMap::new(),
            cleared: false,
            problem,
            writer,
            sent: 0,
            reader,
            schemas,
            pending: Vec::new(),
            seqs: BTreeMap::new(),
        }
    }

    /// Forget table changes the writer has written: the database has them.
    fn prune(&mut self) {
        let written = self.writer.state.lock().map(|st| st.written).unwrap_or(0);
        self.pending.retain(|(n, _)| *n > written);
    }

    /// The unwritten changes to `table`: whether it was emptied (so the
    /// database's rows don't count), and each row put or deleted since,
    /// by id: its place and the row, or `None` if deleted.
    fn overlay(&mut self, table: &str) -> (bool, BTreeMap<String, (i64, Option<Row>)>) {
        self.prune();
        let start = self.pending.iter().rposition(|(_, op)| op.empties(table));
        let mut rows = BTreeMap::new();
        for (_, op) in &self.pending[start.map_or(0, |i| i + 1)..] {
            match op {
                TableOp::Put { table: t, row, seq } if t == table => {
                    rows.insert(row.id.clone(), (*seq, Some(row.clone())));
                }
                TableOp::Delete { table: t, id } if t == table => {
                    let seq = rows.get(id).map_or(0, |r: &(i64, Option<Row>)| r.0);
                    rows.insert(id.clone(), (seq, None));
                }
                _ => {}
            }
        }
        (start.is_some(), rows)
    }

    /// Rows of `table` in the database (not counting unwritten changes),
    /// with their places.
    fn db_rows(&self, table: &str, conds: &[Cond], id: Option<&str>) -> Vec<(i64, Row)> {
        let (Some(db), Some((_, keys))) = (&self.reader, self.schemas.get(table)) else {
            return Vec::new();
        };
        let (mut filter, mut params) = sql_where(keys, conds);
        if let Some(id) = id {
            filter = if filter.is_empty() {
                " WHERE id = ?".to_string()
            } else {
                format!("{filter} AND id = ?")
            };
            params.push(id.to_string().into());
        }
        let cols: String = keys.iter().map(|k| format!(", {}", sql_key(k))).collect();
        let sql = format!(
            "SELECT id, seq, data{cols} FROM {}{filter} ORDER BY seq",
            sql_table(table)
        );
        let n = keys.len();
        db.prepare_cached(&sql)
            .and_then(|mut q| {
                q.query_map(rusqlite::params_from_iter(params), |r| {
                    let mut ks = Vec::with_capacity(n);
                    for i in 0..n {
                        ks.push(key_value(r.get_ref(3 + i)?));
                    }
                    Ok((
                        r.get::<_, i64>(1)?,
                        Row {
                            id: r.get(0)?,
                            data: r.get(2)?,
                            keys: ks,
                        },
                    ))
                })?
                .collect()
            })
            .unwrap_or_default()
    }

    fn table_rows(&mut self, table: &str, conds: &[Cond], id: Option<&str>) -> Vec<(i64, Row)> {
        let (emptied, over) = self.overlay(table);
        let mut out: Vec<(i64, Row)> = if emptied {
            Vec::new()
        } else {
            self.db_rows(table, conds, id)
                .into_iter()
                .filter(|(_, r)| !over.contains_key(&r.id))
                .collect()
        };
        out.extend(over.into_values().filter_map(|(seq, row)| {
            let row = row?;
            (id.is_none_or(|id| row.id == id) && conds.iter().all(|c| c.holds(&row.keys)))
                .then_some((seq, row))
        }));
        out.sort_by_key(|(seq, _)| *seq);
        out
    }

    /// The commit number changes made now will have.
    fn next_commit(&self) -> u64 {
        self.sent + 1
    }

    /// Block until every commit so far is on disk (tests, shutting down).
    pub fn wait(&self) {
        let mut st = self.writer.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.written < self.sent && st.error.is_none() {
            st = self.writer.wake.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn save_error(&self) -> Option<String> {
        self.writer.state.lock().ok()?.error.clone()
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.map
    }
}

/// Closing waits for what's committed to be on disk: an app that's
/// reloaded or relaunched in the same process reads it back.
impl Drop for SqliteStorage {
    fn drop(&mut self) {
        self.wait();
    }
}

impl Storage for SqliteStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: String) {
        if self.map.get(key) != Some(&value) {
            self.map.insert(key.to_string(), value.clone());
            self.changes.insert(key.to_string(), Some(value));
        }
    }

    fn clear(&mut self) {
        if !self.map.is_empty() || !self.changes.is_empty() {
            self.map.clear();
            self.changes.clear();
            self.cleared = true;
        }
        if !self.schemas.is_empty() || !self.pending.is_empty() {
            self.schemas.clear();
            self.seqs.clear();
            let n = self.next_commit();
            self.pending.push((n, TableOp::ClearAll));
        }
    }

    fn commit(&mut self) {
        let n = self.next_commit();
        let tables: Vec<TableOp> = self
            .pending
            .iter()
            .filter(|(c, _)| *c == n)
            .map(|(_, op)| op.clone())
            .collect();
        if !self.cleared && self.changes.is_empty() && tables.is_empty() {
            return;
        }
        self.sent += 1;
        let mut st = self.writer.state.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::take(&mut self.cleared) {
            st.cleared = true;
            st.changes.clear();
        }
        st.changes.append(&mut self.changes);
        st.tables.extend(tables);
        st.upto = self.sent;
        self.writer.wake.notify_all();
    }

    fn table_schema(&mut self, table: &str) -> Option<String> {
        self.schemas.get(table).map(|s| s.0.clone())
    }

    fn make_table(&mut self, table: &str, schema: &str, keys: &[String]) {
        self.schemas
            .insert(table.into(), (schema.into(), keys.to_vec()));
        self.seqs.insert(table.into(), 1);
        let n = self.next_commit();
        self.pending.push((
            n,
            TableOp::Make {
                table: table.into(),
                schema: schema.into(),
                keys: keys.to_vec(),
            },
        ));
    }

    fn rows(&mut self, table: &str, conds: &[Cond]) -> Vec<Row> {
        self.table_rows(table, conds, None)
            .into_iter()
            .map(|(_, r)| r)
            .collect()
    }

    fn row(&mut self, table: &str, id: &str) -> Option<Row> {
        self.table_rows(table, &[], Some(id))
            .into_iter()
            .next()
            .map(|(_, r)| r)
    }

    fn count_rows(&mut self, table: &str) -> usize {
        self.prune();
        let touched = self.pending.iter().any(|(_, op)| match op {
            TableOp::Put { table: t, .. }
            | TableOp::Delete { table: t, .. }
            | TableOp::Make { table: t, .. }
            | TableOp::Clear { table: t } => t == table,
            TableOp::ClearAll => true,
        });
        if touched {
            return self.table_rows(table, &[], None).len();
        }
        match (&self.reader, self.schemas.contains_key(table)) {
            (Some(db), true) => db
                .query_row(
                    &format!("SELECT COUNT(*) FROM {}", sql_table(table)),
                    [],
                    |r| r.get::<_, i64>(0),
                )
                .map_or(0, |n| n as usize),
            _ => 0,
        }
    }

    fn put_row(&mut self, table: &str, row: Row) {
        if !self.schemas.contains_key(table) {
            return;
        }
        let seq = match self.table_rows(table, &[], Some(&row.id)).first() {
            Some((seq, _)) => *seq,
            None => {
                let next = match self.seqs.get(table) {
                    Some(n) => *n,
                    None => {
                        let top = self
                            .reader
                            .as_ref()
                            .and_then(|db| {
                                db.query_row(
                                    &format!("SELECT MAX(seq) FROM {}", sql_table(table)),
                                    [],
                                    |r| r.get::<_, Option<i64>>(0),
                                )
                                .ok()
                                .flatten()
                            })
                            .unwrap_or(0);
                        let over = self
                            .pending
                            .iter()
                            .filter_map(|(_, op)| match op {
                                TableOp::Put { table: t, seq, .. } if t == table => Some(*seq),
                                _ => None,
                            })
                            .max()
                            .unwrap_or(0);
                        top.max(over) + 1
                    }
                };
                self.seqs.insert(table.into(), next + 1);
                next
            }
        };
        let n = self.next_commit();
        self.pending.push((
            n,
            TableOp::Put {
                table: table.into(),
                row,
                seq,
            },
        ));
    }

    fn delete_row(&mut self, table: &str, id: &str) {
        let n = self.next_commit();
        self.pending.push((
            n,
            TableOp::Delete {
                table: table.into(),
                id: id.into(),
            },
        ));
    }

    fn clear_table(&mut self, table: &str) {
        let n = self.next_commit();
        self.pending.push((
            n,
            TableOp::Clear {
                table: table.into(),
            },
        ));
    }

    fn copy_tables(&mut self) -> MemTables {
        let names: Vec<(String, (String, Vec<String>))> = self
            .schemas
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        names
            .into_iter()
            .map(|(name, (schema, keys))| {
                let rows = self.rows(&name, &[]);
                (name, MemTable { schema, keys, rows })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
