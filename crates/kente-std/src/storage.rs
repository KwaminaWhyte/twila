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
    /// The commit number the merged changes reach.
    upto: u64,
    written: u64,
    error: Option<String>,
}

impl SqlWriter {
    fn run(self: Arc<Self>, mut db: rusqlite::Connection) {
        loop {
            let (upto, cleared, changes) = {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                while st.upto == st.written {
                    st = self.wake.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                (
                    st.upto,
                    std::mem::take(&mut st.cleared),
                    std::mem::take(&mut st.changes),
                )
            };
            let r = write_changes(&mut db, cleared, &changes);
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
    tx.commit()
}

fn open_db(path: &Path) -> rusqlite::Result<rusqlite::Connection> {
    let db = rusqlite::Connection::open(path)?;
    // WAL: commits append, readers never block; FULL: each commit is on
    // disk before the next event's.
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "FULL")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS stored (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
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
        }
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
    }

    fn commit(&mut self) {
        if !self.cleared && self.changes.is_empty() {
            return;
        }
        self.sent += 1;
        let mut st = self.writer.state.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::take(&mut self.cleared) {
            st.cleared = true;
            st.changes.clear();
        }
        st.changes.append(&mut self.changes);
        st.upto = self.sent;
        self.writer.wake.notify_all();
    }
}

#[cfg(test)]
mod tests;
