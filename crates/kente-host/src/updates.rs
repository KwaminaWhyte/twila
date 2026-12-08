//! Over-the-air updates of a release app's program (ADR-035).
//!
//! No server of Kente's: an update is files on any static host (S3, R2,
//! GitHub Releases). `kente publish-update` writes a bundle (the compiled
//! program and the app's assets) and, per channel, a `manifest.json`
//! naming the update to run, signed with ed25519. Editing a manifest
//! (`kente updates promote`, `rollout`, `rollback`) gives what a portal
//! would: channels, staged rollouts and rollbacks.
//!
//! A release app carries the public key, the address, its channel and
//! what it is ([`Config`]). The host (Swift, Kotlin) downloads; everything
//! else is here:
//!
//! - [`wants`]: whether a manifest asks for anything, and what to download.
//! - [`stage`]: check a downloaded bundle and keep it for the next launch.
//! - [`launch`]: at launch, pick the program to run. An update that didn't
//!   reach its first screen [`MAX_TRIES`] launches in a row is rolled back
//!   and never taken again.
//! - [`reached`]: the first screen is up; the update is good.
//!
//! A manifest has a `sequence` that counts up with every edit: the phone
//! acts on one only if it's later than the last it acted on, so an old
//! signed manifest served again can't take an app backwards. A later one
//! may name a lower version (a rollback), or version 0: the program built
//! into the app. `rollout` (0-100) takes the update on that share of
//! phones, by a random number each install keeps.
//!
//! Store rules: an update changes only the program and assets. It names
//! the native code it was built against ([`Config::native`]), and an app
//! whose native code differs refuses it, as it refuses one for a newer
//! app version (`minHost`) or an older one.
//!
//! On the phone, in the app's files folder:
//! ```text
//! updates/next/      downloaded, checked; taken at the next launch
//! updates/current/   running
//! updates/previous/  the one before, to fall back to
//! updates/state      `tries 1`, `bad 3 5`, `seq 7`, `bucket 42`
//! ```

use std::path::{Path, PathBuf};

use ed25519_dalek::{Digest, Sha512, Signature, Verifier, VerifyingKey};

/// Launches an update gets to reach its first screen before it's rolled
/// back: one more than one, so a launch the person cut short doesn't
/// count against it.
pub const MAX_TRIES: u32 = 2;

/// What a release app knows about its updates, from its build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Where the channels' manifests and the bundles are: kente.toml's
    /// `[updates] url`.
    pub url: String,
    /// The ed25519 public key updates are signed with, as 64 hex digits.
    pub key: String,
    /// The channel this build follows: `production`, `staging`.
    pub channel: String,
    /// This app's version (kente.toml `version`): `1.2.0`.
    pub app: String,
    /// A hash of the native code built in (see `kente publish-update`).
    pub native: String,
}

/// What a channel's `manifest.json` says: the update to run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The update: 1, 2, 3 as they're published; 0 is the program built
    /// into the app (no bundle).
    pub version: u64,
    /// The channel it's for.
    pub channel: String,
    /// Counts up with every edit of the channel's manifest.
    pub sequence: u64,
    /// The share of phones that take it, 0 to 100.
    pub rollout: u64,
    /// The app version it was made from: it runs on that version.
    pub app: String,
    /// The oldest app version it runs on.
    pub min_host: String,
    /// The native code it was made against ([`Config::native`]).
    pub native: String,
    /// The bundle's file name, at the top of the updates address.
    pub bundle: String,
    /// The bundle's SHA-512, hex.
    pub sha512: String,
    pub size: u64,
    /// ed25519 over [`Manifest::signed`], hex.
    pub signature: String,
}

impl Manifest {
    /// The text the signature covers: every other field, one per line.
    pub fn signed(&self) -> String {
        format!(
            "kente-update 1\nversion {}\nchannel {}\nsequence {}\nrollout {}\napp {}\nminHost {}\nnative {}\nbundle {}\nsha512 {}\nsize {}\n",
            self.version,
            self.channel,
            self.sequence,
            self.rollout,
            self.app,
            self.min_host,
            self.native,
            self.bundle,
            self.sha512,
            self.size
        )
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"version\": {},\n  \"channel\": \"{}\",\n  \"sequence\": {},\n  \"rollout\": {},\n  \"app\": \"{}\",\n  \"minHost\": \"{}\",\n  \"native\": \"{}\",\n  \"bundle\": \"{}\",\n  \"sha512\": \"{}\",\n  \"size\": {},\n  \"signature\": \"{}\"\n}}\n",
            self.version,
            self.channel,
            self.sequence,
            self.rollout,
            self.app,
            self.min_host,
            self.native,
            self.bundle,
            self.sha512,
            self.size,
            self.signature
        )
    }

    /// A manifest from its JSON: a flat object of texts and numbers.
    pub fn parse(json: &str) -> Result<Manifest, String> {
        let body = json
            .trim()
            .strip_prefix('{')
            .and_then(|b| b.strip_suffix('}'))
            .ok_or("the manifest isn't a JSON object")?;
        let mut fields = std::collections::HashMap::new();
        for part in body.split(',') {
            let Some((k, v)) = part.split_once(':') else {
                continue;
            };
            let k = k.trim().trim_matches('"').to_string();
            fields.insert(k, v.trim().trim_matches('"').to_string());
        }
        let text = |k: &str| {
            fields
                .get(k)
                .cloned()
                .ok_or(format!("the manifest has no `{k}`"))
        };
        let number = |k: &str| -> Result<u64, String> {
            text(k)?
                .parse()
                .map_err(|_| format!("the manifest's `{k}` isn't a whole number"))
        };
        Ok(Manifest {
            version: number("version")?,
            channel: text("channel")?,
            sequence: number("sequence")?,
            rollout: number("rollout")?.min(100),
            app: text("app")?,
            min_host: text("minHost")?,
            native: text("native")?,
            bundle: text("bundle")?,
            sha512: text("sha512")?,
            size: number("size")?,
            signature: text("signature")?,
        })
    }
}

/// Why an update isn't taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not signed with the app's key, or changed since.
    Signature,
    /// The bundle isn't the one the manifest names.
    Hash,
    /// For another channel.
    Channel(String),
    /// Made for a newer app than this one: it may need native code this
    /// one doesn't have.
    NeedsNewerApp(String),
    /// Made from an older app version than this one, whose own program is
    /// newer.
    Older(String),
    /// Made against other native code.
    Native,
    /// Rolled back once: never again.
    Bad,
    /// The app isn't set up for updates, or the files are unreadable.
    Broken(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Signature => f.write_str("its signature doesn't match the app's key"),
            Refusal::Hash => f.write_str("the bundle isn't the one the manifest names"),
            Refusal::Channel(c) => write!(f, "it's for the channel `{c}`"),
            Refusal::NeedsNewerApp(v) => {
                write!(f, "it needs app version {v} or newer from the store")
            }
            Refusal::Older(v) => write!(f, "it was made for app version {v}, older than this one"),
            Refusal::Native => f.write_str("it was made against other native code"),
            Refusal::Bad => f.write_str("it was rolled back before"),
            Refusal::Broken(e) => f.write_str(e),
        }
    }
}

/// `1.2.0` as numbers, for comparing.
fn version(v: &str) -> Vec<u64> {
    let mut n: Vec<u64> = v.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    n.resize(3, 0);
    n
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// A bundle's SHA-512, hex.
pub fn sha512(bytes: &[u8]) -> String {
    hex(&Sha512::digest(bytes))
}

/// Whether the update fits this app: its channel, its versions and native
/// code, and that it wasn't rolled back before. Version 0 (the built-in
/// program) always fits.
pub fn fits(cfg: &Config, m: &Manifest, bad: &[u64]) -> Result<(), Refusal> {
    if m.channel != cfg.channel {
        return Err(Refusal::Channel(m.channel.clone()));
    }
    if m.version == 0 {
        return Ok(());
    }
    let host = version(&cfg.app);
    if version(&m.min_host) > host {
        return Err(Refusal::NeedsNewerApp(m.min_host.clone()));
    }
    if version(&m.app) < host {
        return Err(Refusal::Older(m.app.clone()));
    }
    if m.native != cfg.native {
        return Err(Refusal::Native);
    }
    if bad.contains(&m.version) {
        return Err(Refusal::Bad);
    }
    Ok(())
}

/// Whether the manifest is signed with the app's key.
pub fn verify_manifest(cfg: &Config, m: &Manifest) -> Result<(), Refusal> {
    let key = unhex::<32>(&cfg.key)
        .and_then(|k| VerifyingKey::from_bytes(&k).ok())
        .ok_or(Refusal::Broken("the app's update key isn't a key".into()))?;
    let sig = unhex::<64>(&m.signature).ok_or(Refusal::Signature)?;
    key.verify(m.signed().as_bytes(), &Signature::from_bytes(&sig))
        .map_err(|_| Refusal::Signature)
}

/// [`verify_manifest`], and that `bundle` is the one it names.
pub fn verify(cfg: &Config, m: &Manifest, bundle: &[u8]) -> Result<(), Refusal> {
    verify_manifest(cfg, m)?;
    if bundle.len() as u64 != m.size || sha512(bundle) != m.sha512 {
        return Err(Refusal::Hash);
    }
    Ok(())
}

// --------------------------------------------------------------- the bundle

const MAGIC: &[u8] = b"kente-update 1\n";

/// One file: the program is `program`, assets are `assets/<name>`.
pub type Entry = (String, Vec<u8>);

/// The bundle's bytes: each file's name and length on a line, then it.
pub fn pack(files: &[Entry]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for (name, bytes) in files {
        out.extend_from_slice(format!("{name} {}\n", bytes.len()).as_bytes());
        out.extend_from_slice(bytes);
    }
    out
}

pub fn unpack(mut bytes: &[u8]) -> Option<Vec<Entry>> {
    bytes = bytes.strip_prefix(MAGIC)?;
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let nl = bytes.iter().position(|b| *b == b'\n')?;
        let head = std::str::from_utf8(&bytes[..nl]).ok()?;
        let (name, len) = head.rsplit_once(' ')?;
        let len: usize = len.parse().ok()?;
        // No way out of the update's folder.
        if name.split('/').any(|p| p == ".." || p.is_empty()) {
            return None;
        }
        let end = (nl + 1).checked_add(len)?;
        let body = bytes.get(nl + 1..end)?;
        out.push((name.to_string(), body.to_vec()));
        bytes = &bytes[end..];
    }
    Some(out)
}

// ---------------------------------------------------------------- the phone

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State {
    /// Launches of `current` since it last reached its first screen.
    tries: u32,
    /// Versions rolled back.
    bad: Vec<u64>,
    /// The last manifest `sequence` acted on.
    seq: u64,
    /// This install's place in a rollout, 0 to 99, kept for good.
    bucket: Option<u64>,
}

impl State {
    fn read(dir: &Path) -> State {
        let text = std::fs::read_to_string(dir.join("state")).unwrap_or_default();
        let mut s = State::default();
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("tries", n)) => s.tries = n.trim().parse().unwrap_or(0),
                Some(("seq", n)) => s.seq = n.trim().parse().unwrap_or(0),
                Some(("bucket", n)) => s.bucket = n.trim().parse().ok(),
                Some(("bad", list)) => {
                    s.bad = list.split(' ').filter_map(|v| v.parse().ok()).collect()
                }
                _ => {}
            }
        }
        s
    }

    fn write(&self, dir: &Path) {
        let bad: Vec<String> = self.bad.iter().map(u64::to_string).collect();
        let mut text = format!(
            "tries {}\nbad {}\nseq {}\n",
            self.tries,
            bad.join(" "),
            self.seq
        );
        if let Some(b) = self.bucket {
            text.push_str(&format!("bucket {b}\n"));
        }
        let _ = std::fs::create_dir_all(dir);
        let tmp = dir.join("state.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, dir.join("state"));
        }
    }

    /// This install's rollout number, made the first time it's asked for.
    fn bucket(&mut self, dir: &Path) -> u64 {
        if let Some(b) = self.bucket {
            return b;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = format!("{now} {} {}", std::process::id(), dir.display());
        let h = Sha512::digest(seed.as_bytes());
        let b = u64::from_le_bytes(h[..8].try_into().expect("8 bytes")) % 100;
        self.bucket = Some(b);
        b
    }
}

/// An update kept on the phone: its manifest and files, checked.
struct Kept {
    manifest: Manifest,
    files: Vec<Entry>,
}

fn read_manifest(dir: &Path, slot: &str) -> Option<Manifest> {
    let text = std::fs::read_to_string(dir.join(slot).join("manifest.json")).ok()?;
    Manifest::parse(&text).ok()
}

/// The update in `slot` (`next`, `current`, `previous`), if it's there and
/// checks against `cfg`.
fn read_slot(dir: &Path, slot: &str, cfg: &Config) -> Option<Kept> {
    let manifest = read_manifest(dir, slot)?;
    let bundle = std::fs::read(dir.join(slot).join("bundle")).ok()?;
    verify(cfg, &manifest, &bundle).ok()?;
    fits(cfg, &manifest, &[]).ok()?;
    let files = unpack(&bundle)?;
    Some(Kept { manifest, files })
}

/// The version the app will run at its next launch: `next`'s, else
/// `current`'s, else 0.
fn coming(dir: &Path) -> u64 {
    read_manifest(dir, "next")
        .or_else(|| read_manifest(dir, "current"))
        .map_or(0, |m| m.version)
}

/// Replace slot `to` with slot `from` (gone afterwards).
fn shift(dir: &Path, from: &str, to: &str) {
    let _ = std::fs::remove_dir_all(dir.join(to));
    let _ = std::fs::rename(dir.join(from), dir.join(to));
}

/// The update to run at launch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    /// The program's bytes; `None` runs the one built in.
    pub program: Option<Vec<u8>>,
    /// The update's own assets folder, when it has assets.
    pub assets: Option<PathBuf>,
    /// The update's version; 0 for the one built in.
    pub version: u64,
}

/// Pick what to run, in `dir` (the app's `updates` folder): take what the
/// last manifest asked for, roll back an update that keeps failing to
/// start, and count this launch against the one picked until [`reached`]
/// says it started.
pub fn launch(dir: &Path, cfg: &Config) -> Launch {
    let mut state = State::read(dir);
    if let Some(m) = read_manifest(dir, "next") {
        let good_now = state.tries == 0 && dir.join("current").is_dir();
        if m.version == 0 && verify_manifest(cfg, &m).is_ok() {
            // Back to the built-in program, as the manifest says.
            if good_now {
                shift(dir, "current", "previous");
            }
            let _ = std::fs::remove_dir_all(dir.join("current"));
            state.tries = 0;
        } else if read_slot(dir, "next", cfg).is_some() && !state.bad.contains(&m.version) {
            if good_now {
                shift(dir, "current", "previous");
            }
            shift(dir, "next", "current");
            state.tries = 0;
        }
        let _ = std::fs::remove_dir_all(dir.join("next"));
    }
    loop {
        if !dir.join("current").is_dir() {
            state.tries = 0;
            state.write(dir);
            return Launch::default();
        }
        let current = read_slot(dir, "current", cfg);
        let failing = state.tries >= MAX_TRIES;
        match current {
            Some(k) if !failing && !state.bad.contains(&k.manifest.version) => {
                state.tries += 1;
                state.write(dir);
                let assets_dir = dir.join("current").join("assets");
                let mut program = None;
                let mut has_assets = false;
                for (name, bytes) in k.files {
                    if name == "program" {
                        program = Some(bytes);
                    } else if let Some(rest) = name.strip_prefix("assets/") {
                        has_assets = true;
                        let to = assets_dir.join(rest);
                        if !to.exists() {
                            if let Some(p) = to.parent() {
                                let _ = std::fs::create_dir_all(p);
                            }
                            let _ = std::fs::write(&to, bytes);
                        }
                    }
                }
                return Launch {
                    program,
                    assets: has_assets.then_some(assets_dir),
                    version: k.manifest.version,
                };
            }
            other => {
                // Roll back: it kept failing to start, or doesn't check.
                if failing
                    && let Some(v) = other
                        .map(|k| k.manifest.version)
                        .or(read_manifest(dir, "current").map(|m| m.version))
                {
                    state.bad.push(v);
                }
                let _ = std::fs::remove_dir_all(dir.join("current"));
                if dir.join("previous").is_dir() {
                    shift(dir, "previous", "current");
                }
                state.tries = 0;
            }
        }
    }
}

/// The program picked at launch drew its first screen: it's good.
pub fn reached(dir: &Path) {
    let mut state = State::read(dir);
    if state.tries != 0 {
        state.tries = 0;
        state.write(dir);
    }
}

/// What a manifest asks of this phone.
enum Ask {
    /// Nothing new for it (an old manifest, the version it has, or not in
    /// the rollout yet).
    Nothing,
    /// Remember the manifest: it's acted on.
    Done,
    /// Download the bundle.
    Download,
}

fn ask(dir: &Path, cfg: &Config, m: &Manifest, state: &mut State) -> Result<Ask, Refusal> {
    verify_manifest(cfg, m)?;
    if m.sequence <= state.seq {
        return Ok(Ask::Nothing);
    }
    fits(cfg, m, &state.bad)?;
    if state.bucket(dir) >= m.rollout {
        return Ok(Ask::Nothing);
    }
    if m.version == coming(dir) {
        return Ok(Ask::Done);
    }
    Ok(if m.version == 0 {
        Ask::Done
    } else {
        Ask::Download
    })
}

/// Whether to download the update `manifest` (its JSON) asks for: the
/// bundle's address if so, `Ok(None)` when there's nothing to download,
/// and why not when it doesn't fit this app. A manifest that names the
/// built-in program (version 0) is kept for the next launch here.
pub fn wants(dir: &Path, cfg: &Config, manifest: &str) -> Result<Option<String>, Refusal> {
    let m = Manifest::parse(manifest).map_err(Refusal::Broken)?;
    let mut state = State::read(dir);
    let asked = ask(dir, cfg, &m, &mut state);
    // The rollout number is kept whatever happens.
    let out = match asked? {
        Ask::Nothing => None,
        Ask::Done => {
            if m.version == 0 && coming(dir) != 0 {
                keep(dir, &m, None)?;
            } else if m.version == read_manifest(dir, "current").map_or(0, |c| c.version) {
                // Rolled back to what runs: forget a download waiting.
                let _ = std::fs::remove_dir_all(dir.join("next"));
            }
            state.seq = m.sequence;
            None
        }
        Ask::Download => Some(format!("{}/{}", cfg.url.trim_end_matches('/'), m.bundle)),
    };
    state.write(dir);
    Ok(out)
}

/// Keep a downloaded update for the next launch, once it checks.
pub fn stage(dir: &Path, cfg: &Config, manifest: &str, bundle: &[u8]) -> Result<u64, Refusal> {
    let m = Manifest::parse(manifest).map_err(Refusal::Broken)?;
    let mut state = State::read(dir);
    let asked = ask(dir, cfg, &m, &mut state);
    state.write(dir);
    if !matches!(asked?, Ask::Download) {
        return Err(Refusal::Broken("the manifest doesn't ask for it".into()));
    }
    verify(cfg, &m, bundle)?;
    unpack(bundle).ok_or(Refusal::Broken("the bundle can't be read".into()))?;
    keep(dir, &m, Some(bundle))?;
    state.seq = m.sequence;
    state.write(dir);
    Ok(m.version)
}

/// Write `next`: the manifest, and the bundle (none for the built-in
/// program).
fn keep(dir: &Path, m: &Manifest, bundle: Option<&[u8]>) -> Result<(), Refusal> {
    let tmp = dir.join("next.tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&tmp)?;
        if let Some(b) = bundle {
            std::fs::write(tmp.join("bundle"), b)?;
        }
        std::fs::write(tmp.join("manifest.json"), m.to_json())?;
        Ok(())
    };
    write().map_err(|e| Refusal::Broken(format!("can't keep the update: {e}")))?;
    shift(dir, "next.tmp", "next");
    Ok(())
}

// --------------------------------------------------------------- the host

/// The release app's update settings, from its generated code.
static CONFIG: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
/// What [`launch_here`] picked.
static PICKED: std::sync::Mutex<Option<Launch>> = std::sync::Mutex::new(None);

/// Called by a release build's generated code when kente.toml has
/// `[updates]`.
pub fn configure(cfg: Config) {
    let _ = CONFIG.set(cfg);
}

pub fn config() -> Option<&'static Config> {
    CONFIG.get()
}

/// The app's `updates` folder, once the host has given its files folder.
pub fn folder() -> Option<PathBuf> {
    Some(crate::FILES.get()?.join("updates"))
}

/// At launch, after the files folder is set: pick the program. Gives the
/// update's assets folder when it has one, for the host to use in place
/// of the built-in assets.
pub fn launch_here() -> Option<PathBuf> {
    let (cfg, dir) = (CONFIG.get()?, folder()?);
    let picked = launch(&dir, cfg);
    let assets = picked.assets.clone();
    if let Ok(mut p) = PICKED.lock() {
        *p = Some(picked);
    }
    assets
}

/// The update's program to run in place of the built-in one, if launch
/// picked one. Its bytes are only read once.
pub fn picked_program() -> Option<Vec<u8>> {
    PICKED.lock().ok()?.as_mut()?.program.take()
}

/// After the first frame: if the program got there without crashing,
/// it's good. A crash leaves the launch counted.
pub fn started(crashed: bool) {
    let running = PICKED
        .lock()
        .ok()
        .and_then(|p| p.as_ref().map(|l| l.version))
        .unwrap_or(0);
    if running > 0
        && !crashed
        && let Some(dir) = folder()
    {
        reached(&dir);
    }
}

/// The program picked at launch stopped the runtime before its first
/// screen (a panic the host caught): if it's an update, roll it back at
/// the next launch rather than try it again.
pub fn failed_to_start() {
    let running = PICKED
        .lock()
        .ok()
        .and_then(|p| p.as_ref().map(|l| l.version))
        .unwrap_or(0);
    if running > 0 {
        unusable();
    }
}

/// The program picked at launch can't run on this runtime: roll it back
/// at the next launch.
pub fn unusable() {
    if let Some(dir) = folder() {
        let mut state = State::read(&dir);
        state.tries = MAX_TRIES;
        state.write(&dir);
    }
}

/// Where the host looks for news: `<url>/<channel>/manifest.json`. `None`
/// when the app isn't set up for updates.
pub fn manifest_url() -> Option<String> {
    let c = CONFIG.get()?;
    Some(format!(
        "{}/{}/manifest.json",
        c.url.trim_end_matches('/'),
        c.channel
    ))
}

/// [`wants`] for this app: the bundle's address to download, or `None`
/// (nothing to download, or it doesn't fit: logged).
pub fn wants_here(manifest: &str) -> Option<String> {
    let (cfg, dir) = (CONFIG.get()?, folder()?);
    match wants(&dir, cfg, manifest) {
        Ok(url) => url,
        Err(e) => {
            eprintln!("Kente: update not taken: {e}");
            None
        }
    }
}

/// [`stage`] for this app. Says why not when it isn't kept.
pub fn stage_here(manifest: &str, bundle: &[u8]) -> Result<u64, String> {
    let (cfg, dir) = (
        CONFIG.get().ok_or("this app isn't set up for updates")?,
        folder().ok_or("the files folder isn't set")?,
    );
    stage(&dir, cfg, manifest, bundle).map_err(|e| format!("update not taken: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Temp {
            let p = std::env::temp_dir().join(format!("kente-ota-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            Temp(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn signer() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn cfg() -> Config {
        Config {
            url: "https://updates.example/bank/".into(),
            key: hex(signer().verifying_key().as_bytes()),
            channel: "production".into(),
            app: "1.2.0".into(),
            native: "n1".into(),
        }
    }

    fn sign(mut m: Manifest, key: &SigningKey) -> Manifest {
        m.signature = hex(&key.sign(m.signed().as_bytes()).to_bytes());
        m
    }

    /// Update `version` as `kente publish-update` makes it, in manifest
    /// edit `sequence`, for everyone on production.
    fn update(version: u64, sequence: u64, key: &SigningKey) -> (Manifest, Vec<u8>) {
        let bundle = pack(&[
            ("program".into(), format!("v{version}").into_bytes()),
            ("assets/logo.png".into(), vec![1, 2, 3]),
        ]);
        let m = Manifest {
            version,
            channel: "production".into(),
            sequence,
            rollout: 100,
            app: "1.2.0".into(),
            min_host: "1.2.0".into(),
            native: "n1".into(),
            bundle: format!("update-{version}.kub"),
            sha512: sha512(&bundle),
            size: bundle.len() as u64,
            signature: String::new(),
        };
        (sign(m, key), bundle)
    }

    fn running(l: &Launch) -> Option<String> {
        l.program
            .as_ref()
            .map(|p| String::from_utf8_lossy(p).into_owned())
    }

    /// Ask, download, keep: what the host does with a manifest.
    fn fetch(dir: &Path, c: &Config, m: &Manifest, b: &[u8]) -> Result<Option<u64>, Refusal> {
        match wants(dir, c, &m.to_json())? {
            Some(_) => stage(dir, c, &m.to_json(), b).map(Some),
            None => Ok(None),
        }
    }

    #[test]
    fn checks_the_signature_and_the_hash() {
        let (m, b) = update(1, 1, &signer());
        let parsed = Manifest::parse(&m.to_json()).unwrap();
        assert_eq!(parsed, m);
        assert_eq!(verify(&cfg(), &parsed, &b), Ok(()));
        // Another key signed it.
        let (m2, b2) = update(1, 1, &SigningKey::from_bytes(&[9u8; 32]));
        assert_eq!(verify(&cfg(), &m2, &b2), Err(Refusal::Signature));
        // A changed bundle.
        let mut evil = b.clone();
        *evil.last_mut().unwrap() ^= 1;
        assert_eq!(verify(&cfg(), &parsed, &evil), Err(Refusal::Hash));
        // A changed manifest (a wider rollout) breaks the signature.
        let lie = Manifest {
            rollout: 50,
            ..parsed.clone()
        };
        assert_eq!(verify(&cfg(), &lie, &b), Err(Refusal::Signature));
        assert_eq!(unpack(&b).unwrap()[0], ("program".into(), b"v1".to_vec()));
        assert!(unpack(&pack(&[("../x".into(), vec![])])).is_none());
        assert!(unpack(&pack(&[("/etc/x".into(), vec![])])).is_none());
        assert!(unpack(&pack(&[("assets/a/../../x".into(), vec![])])).is_none());
        // A length that runs past the end, or past what a number holds.
        assert!(unpack(b"kente-update 1\nprogram 5\nab").is_none());
        let huge = format!("kente-update 1\nprogram {}\nab", usize::MAX);
        assert!(unpack(huge.as_bytes()).is_none());
    }

    #[test]
    fn refuses_what_doesnt_fit_the_app() {
        let (m, _) = update(3, 1, &signer());
        let c = cfg();
        assert_eq!(fits(&c, &m, &[]), Ok(()));
        assert_eq!(fits(&c, &m, &[3]), Err(Refusal::Bad));
        let staging = Manifest {
            channel: "staging".into(),
            ..m.clone()
        };
        assert_eq!(
            fits(&c, &staging, &[]),
            Err(Refusal::Channel("staging".into()))
        );
        let newer = Manifest {
            min_host: "1.3.0".into(),
            app: "1.3.0".into(),
            ..m.clone()
        };
        assert_eq!(
            fits(&c, &newer, &[]),
            Err(Refusal::NeedsNewerApp("1.3.0".into()))
        );
        let old = Manifest {
            app: "1.1.0".into(),
            min_host: "1.0.0".into(),
            ..m.clone()
        };
        assert_eq!(fits(&c, &old, &[]), Err(Refusal::Older("1.1.0".into())));
        let native = Manifest {
            native: "n2".into(),
            ..m
        };
        assert_eq!(fits(&c, &native, &[]), Err(Refusal::Native));
    }

    /// Download, take at the next launch, start; a newer one that crashes
    /// on start twice is rolled back to the one before, and never taken
    /// again.
    #[test]
    fn takes_updates_and_rolls_back_one_that_crashes() {
        let t = Temp::new("launch");
        let dir = t.0.join("updates");
        let c = cfg();
        // Nothing downloaded: the built-in program.
        assert_eq!(launch(&dir, &c), Launch::default());

        let (m1, b1) = update(1, 1, &signer());
        assert_eq!(
            wants(&dir, &c, &m1.to_json()),
            Ok(Some("https://updates.example/bank/update-1.kub".into()))
        );
        assert_eq!(stage(&dir, &c, &m1.to_json(), &b1), Ok(1));
        // The same manifest again: nothing to do.
        assert_eq!(wants(&dir, &c, &m1.to_json()), Ok(None));
        let l = launch(&dir, &c);
        assert_eq!(running(&l).as_deref(), Some("v1"));
        assert_eq!(
            std::fs::read(l.assets.unwrap().join("logo.png")).unwrap(),
            [1, 2, 3]
        );
        reached(&dir);

        // Update 2 crashes before its first screen.
        let (m2, b2) = update(2, 2, &signer());
        assert_eq!(fetch(&dir, &c, &m2, &b2), Ok(Some(2)));
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v2"));
        // (crashed: no `reached`)
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v2"));
        // Twice: back to update 1.
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v1"));
        reached(&dir);
        let (m2b, _) = update(2, 3, &signer());
        assert_eq!(wants(&dir, &c, &m2b.to_json()), Err(Refusal::Bad));

        // A tampered download is refused and nothing changes.
        let (m3, mut b3) = update(3, 4, &signer());
        b3[20] ^= 1;
        assert_eq!(fetch(&dir, &c, &m3, &b3), Err(Refusal::Hash));
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v1"));

        // The store installs app 1.3.0: update 1 was for 1.2.0, so the
        // new app's own program runs.
        let newer = Config {
            app: "1.3.0".into(),
            ..c.clone()
        };
        assert_eq!(launch(&dir, &newer), Launch::default());
    }

    #[test]
    fn an_update_that_never_starts_falls_back_to_the_built_in_program() {
        let t = Temp::new("first");
        let dir = t.0.join("updates");
        let c = cfg();
        let (m, b) = update(1, 1, &signer());
        fetch(&dir, &c, &m, &b).unwrap();
        for _ in 0..MAX_TRIES {
            assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v1"));
        }
        assert_eq!(launch(&dir, &c), Launch::default());
        let (again, _) = update(1, 2, &signer());
        assert_eq!(wants(&dir, &c, &again.to_json()), Err(Refusal::Bad));
    }

    /// The publisher points the manifest back at an earlier update, or at
    /// the built-in program: phones follow, signed. An old manifest served
    /// again changes nothing.
    #[test]
    fn a_manifest_rolls_back() {
        let t = Temp::new("rollback");
        let dir = t.0.join("updates");
        let c = cfg();
        let (m1, b1) = update(1, 1, &signer());
        let (m2, b2) = update(2, 2, &signer());
        fetch(&dir, &c, &m1, &b1).unwrap();
        launch(&dir, &c);
        reached(&dir);
        fetch(&dir, &c, &m2, &b2).unwrap();
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v2"));
        reached(&dir);

        // `kente updates rollback`: version 1 again, in edit 3.
        let back = sign(
            Manifest {
                sequence: 3,
                ..m1.clone()
            },
            &signer(),
        );
        assert_eq!(fetch(&dir, &c, &back, &b1), Ok(Some(1)));
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v1"));
        reached(&dir);
        // Someone serves edit 2 again: ignored.
        assert_eq!(fetch(&dir, &c, &m2, &b2), Ok(None));
        assert_eq!(running(&launch(&dir, &c)).as_deref(), Some("v1"));

        // Back to the program built into the app.
        let builtin = sign(
            Manifest {
                version: 0,
                channel: "production".into(),
                sequence: 4,
                rollout: 100,
                ..Manifest::default()
            },
            &signer(),
        );
        assert_eq!(wants(&dir, &c, &builtin.to_json()), Ok(None));
        assert_eq!(launch(&dir, &c), Launch::default());
        // Unsigned, it does nothing.
        let forged = Manifest {
            sequence: 9,
            signature: String::new(),
            ..builtin
        };
        assert_eq!(wants(&dir, &c, &forged.to_json()), Err(Refusal::Signature));
    }

    /// A rollout takes the update on its share of phones; widening it
    /// reaches the rest.
    #[test]
    fn a_rollout_reaches_its_share_of_phones() {
        let t = Temp::new("rollout");
        let c = cfg();
        let mut took = 0;
        for i in 0..200 {
            let dir = t.0.join(format!("phone{i}"));
            let (m, b) = update(1, 1, &signer());
            let ten = sign(
                Manifest {
                    rollout: 10,
                    ..m.clone()
                },
                &signer(),
            );
            if fetch(&dir, &c, &ten, &b).unwrap().is_some() {
                took += 1;
                continue;
            }
            // Not in the 10 %: the same manifest stays a no.
            assert_eq!(fetch(&dir, &c, &ten, &b), Ok(None));
            let all = sign(Manifest { sequence: 2, ..m }, &signer());
            assert_eq!(fetch(&dir, &c, &all, &b), Ok(Some(1)));
        }
        assert!(
            (5..=45).contains(&took),
            "{took} of 200 took a 10 % rollout"
        );
    }
}
