//! Where `stored state` lives on a device: one file, replaced whole on each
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

#[cfg(test)]
mod tests;
