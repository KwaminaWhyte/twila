//! Over-the-air updates (ADR-035): `twila publish-update` signs a new
//! program for apps already in people's hands, and release builds carry
//! what the app needs to take it ([`host_call`]).
//!
//! ```toml
//! [updates]
//! url = "https://updates.ridge.example/bank"  # bundles and <channel>/manifest.json go here
//! key = "3b6a27bc..."                         # public; `--new-key` writes it
//! signingKey = "RIDGE_UPDATE_KEY"              # the variable, or .env line, with the private key
//! channel = "beta"                            # optional: else the environment built (production, staging)
//! ```
//!
//! No server: the output folder (`build/updates/<app>`) is what goes on
//! any static host, as it is:
//!
//! ```text
//! update-3.kub            a bundle: the program and assets
//! update-3.json           what it is (version, app versions, hash): for `twila updates`
//! production/manifest.json  signed: the update production phones run, and for how many
//! production/history      the versions the channel pointed at, for `rollback`
//! staging/...
//! ```
//!
//! `twila updates list | promote | rollout | rollback` edit the channels'
//! manifests, so channels, staged rollouts and rollbacks need no portal;
//! a hosted dashboard could later sit on these same files.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ed25519_dalek::{Signer, SigningKey};
use twila_host::updates::{self, Manifest};

/// The variable the private key is read from when twila.toml doesn't name one.
const DEFAULT_VAR: &str = "TWILA_UPDATE_KEY";

const USAGE: &str = "\
Usage: twila publish-update [app] [--channel C] [--rollout PCT] [--min-host 1.2.0] [--env NAME] [--out DIR]
       twila publish-update --new-key [app]
  (app: the entry file or the project folder; in the project folder, leave it out)

  Signs the app's program and assets for apps already installed and points
  the channel (default: the environment, production) at it: upload what's
  in the output folder (default build/updates/<app>) to `[updates] url`.
  Apps check at launch and when they come back, and take it at the next
  launch. Only the program and assets change; native code needs the store.";

const UPDATES_USAGE: &str = "\
Usage: twila updates list [app]
       twila updates promote <version> --to <channel> [app] [--rollout PCT]
       twila updates rollout <pct> [app] [--channel C]
       twila updates rollback [app] [--channel C] [--to VERSION]
  (app: the entry file or the project folder; in the project folder, leave it out)
  (each takes --out DIR, default build/updates/<app>; upload the folder again after)

  Edit what each channel's manifest.json asks phones to run: promote an
  update from staging to production, take it on a share of phones, or go
  back to an earlier update (`--to 0`: the program built into the app).";

/// twila.toml's `[updates]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub url: String,
    /// The public key, hex.
    pub key: String,
    /// The variable with the private key.
    pub var: String,
    /// `channel = "beta"`: the channel builds follow, in place of the
    /// environment's name.
    pub channel: Option<String>,
}

/// `[updates]` in the twila.toml beside `app`, if it has one.
pub fn settings(app: &Path) -> Result<Option<Settings>, String> {
    let path = twila_types::project_dir(app).join("twila.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    parse_settings(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_settings(text: &str) -> Result<Option<Settings>, String> {
    let mut section = String::new();
    let mut found = false;
    let mut s = Settings {
        var: DEFAULT_VAR.into(),
        ..Settings::default()
    };
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split(" #").next().unwrap_or(raw).trim();
        if let Some(name) = line.strip_prefix('[') {
            section = name.trim_end_matches(']').to_string();
            found |= section == "updates";
            continue;
        }
        if section != "updates" || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = n + 1;
        let (k, v) = line
            .split_once('=')
            .ok_or(format!("line {at}: write `key = \"value\"`"))?;
        let v = v
            .trim()
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or(format!("line {at}: `{}` needs text in quotes", k.trim()))?;
        match k.trim() {
            "url" if v.starts_with("https://") || v.starts_with("http://localhost") => {
                s.url = v.trim_end_matches('/').into()
            }
            "url" => {
                return Err(format!(
                    "line {at}: `[updates] url` is an https address, like `url = \"https://updates.example.com/app\"`"
                ));
            }
            "key" => s.key = v.into(),
            "signingKey" => s.var = v.into(),
            "channel" if valid_channel(v) => s.channel = Some(v.into()),
            "channel" => {
                return Err(format!(
                    "line {at}: a channel is a lowercase word, like `channel = \"beta\"`"
                ));
            }
            other => {
                return Err(format!(
                    "line {at}: `[updates]` has no `{other}`: it takes url, key, signingKey and channel"
                ));
            }
        }
    }
    if !found {
        return Ok(None);
    }
    if s.url.is_empty() {
        return Err("`[updates]` needs `url = \"https://...\"`".into());
    }
    Ok(Some(s))
}

/// A channel's name: a lowercase word (`production`, `beta-testers`).
fn valid_channel(c: &str) -> bool {
    !c.is_empty()
        && c.chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

/// What an update must not change, one fact a line: the runtime, the
/// native code and its bindings, and what the app's store build declares.
/// Its hash is the app's `native` (see [`updates::Config::native`]).
pub fn host_description(
    app: &Path,
    module: &twila_vm::bytecode::Module,
    config: &crate::config::AppConfig,
) -> String {
    let mut lines = vec![format!("twila {}", crate::VERSION)];
    for (k, why) in &config.permissions {
        lines.push(format!("permission {k} {why}"));
    }
    if let Some(s) = &config.scheme {
        lines.push(format!("scheme {s}"));
    }
    for d in &config.domains {
        lines.push(format!("domain {d}"));
    }
    lines.push(format!("compose {}", config.compose));
    lines.push(format!("game {}", crate::build::has_game(module)));
    lines.push(format!(
        "lottie {}",
        crate::build::makes_view(module, "Lottie")
    ));
    lines.push(format!(
        "review {}",
        crate::build::calls(module, "store", "askForReview")
    ));
    let short = |t: &[u8]| updates::sha512(t)[..16].to_string();
    lines.push(format!(
        "bindings swift {}",
        short(crate::bindings::swift(&module.program).as_bytes())
    ));
    lines.push(format!(
        "bindings kotlin {}",
        short(crate::bindings::kotlin(&module.program).as_bytes())
    ));
    let dir = twila_types::project_dir(app);
    let mut roots: Vec<(String, PathBuf)> = vec![(String::new(), dir.join("native"))];
    for (name, d) in twila_types::packages_of(app).dirs {
        roots.push((format!("{name}/"), d.join("native")));
    }
    for (prefix, root) in roots {
        let mut files = Vec::new();
        walk(&root, &mut files);
        files.sort();
        for f in files {
            let rel = f
                .strip_prefix(&root)
                .unwrap_or(&f)
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read(&f).unwrap_or_default();
            lines.push(format!("file {prefix}native/{rel} {}", short(&text)));
        }
    }
    lines.join("\n") + "\n"
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// The hash of a [`host_description`].
pub fn fingerprint(description: &str) -> String {
    updates::sha512(description.as_bytes())[..32].to_string()
}

/// Where a release build records what it was made with, so
/// `publish-update` can say what an update would change.
fn record_path(app: &Path, version: &str) -> PathBuf {
    twila_types::project_dir(app)
        .join(".twila/hosts")
        .join(format!("{version}.txt"))
}

/// For a release build: the Rust statement its generated crate runs at
/// load to set up updates (`krate` is `twila_ios` or `twila_android`), or
/// "" when twila.toml has no `[updates]`. Records the build for
/// `publish-update`.
pub fn host_call(
    app: &Path,
    module: &twila_vm::bytecode::Module,
    config: &crate::config::AppConfig,
    krate: &str,
    env: &str,
) -> Result<String, String> {
    let Some(s) = settings(app)? else {
        return Ok(String::new());
    };
    if s.key.is_empty() {
        return Err(format!(
            "error[E0235]: `[updates]` has no `key`: run `twila publish-update --new-key {}` to make one",
            app.display()
        ));
    }
    let version = config.version.clone().unwrap_or_else(|| "1.0.0".into());
    let description = host_description(app, module, config);
    let record = record_path(app, &version);
    if let Some(d) = record.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&record, &description);
    let channel = s.channel.clone().unwrap_or_else(|| env.to_string());
    Ok(format!(
        "\x20   {krate}::embed_updates({:?}, {:?}, {:?}, {:?}, {:?});\n",
        s.url,
        s.key,
        channel,
        version,
        fingerprint(&description)
    ))
}

/// A signing key: 32 bytes as hex.
fn read_key(hex: &str) -> Option<SigningKey> {
    let hex = hex.trim();
    if hex.len() != 64 {
        return None;
    }
    let mut b = [0u8; 32];
    for (i, o) in b.iter_mut().enumerate() {
        *o = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(SigningKey::from_bytes(&b))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn run(args: &[&str], color: bool) -> ExitCode {
    let mut f = match Flags::parse(
        args,
        &["--out", "--min-host", "--env", "--channel", "--rollout"],
    ) {
        Ok(f) => f,
        Err(e) => return fail(&format!("error: {e}\n\n{USAGE}")),
    };
    if f.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let new_key = f.switches.iter().any(|s| s == "--new-key");
    if f.free.len() > 1 {
        return fail(&format!(
            "error: `twila publish-update` takes one app\n\n{USAGE}"
        ));
    }
    let file = match crate::project::entry(f.free.first().map(Path::new), "publish-update") {
        Ok(f) => f,
        Err(e) => return fail(&format!("error: {e}")),
    };
    let result = if new_key {
        make_key(&file)
    } else {
        let env = f.take("--env").unwrap_or_else(|| "production".into());
        let rollout = match f.take("--rollout").map(|r| percent(&r)).transpose() {
            Ok(r) => r.unwrap_or(100),
            Err(e) => return fail(&e),
        };
        let channel = f.take("--channel");
        publish(
            &file,
            f.out(&file),
            f.take("--min-host"),
            &env,
            channel,
            rollout,
            color,
        )
    };
    report(result)
}

/// `twila updates ...`: edit the channels' manifests.
pub fn updates_cmd(args: &[&str]) -> ExitCode {
    let mut f = match Flags::parse(args, &["--out", "--channel", "--to", "--rollout"]) {
        Ok(f) => f,
        Err(e) => return fail(&format!("error: {e}\n\n{UPDATES_USAGE}")),
    };
    if f.help || f.free.is_empty() {
        println!("{UPDATES_USAGE}");
        return if f.help {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let words: Vec<String> = f.free.clone();
    // The app: a `.twl` file or a folder; the other words are the command.
    let is_app = |w: &String| w.ends_with(".twl") || Path::new(w).is_dir();
    let app =
        match crate::project::entry(words.iter().find(|w| is_app(w)).map(Path::new), "updates") {
            Ok(a) => a,
            Err(e) => return fail(&format!("error: {e}\n\n{UPDATES_USAGE}")),
        };
    let rest: Vec<&str> = words
        .iter()
        .filter(|w| !is_app(w))
        .map(String::as_str)
        .collect();
    let out = f.out(&app);
    let result = match rest.as_slice() {
        ["list"] => list(&out),
        ["promote", v] => match (v.parse::<u64>(), f.take("--to")) {
            (Ok(v), Some(to)) => {
                let rollout = match f.take("--rollout").map(|r| percent(&r)).transpose() {
                    Ok(r) => r.unwrap_or(100),
                    Err(e) => return fail(&e),
                };
                edit(&app, &out, &to, Edit::Point(v, rollout))
            }
            (Err(_), _) => Err(format!(
                "error: `{v}` isn't an update's version: `twila updates list` shows them"
            )),
            (_, None) => {
                Err("error: `promote` needs `--to <channel>`, like `--to production`".into())
            }
        },
        ["rollout", p] => match percent(p) {
            Ok(p) => {
                let ch = f.take("--channel").unwrap_or_else(|| "production".into());
                edit(&app, &out, &ch, Edit::Rollout(p))
            }
            Err(e) => Err(e),
        },
        ["rollback"] => {
            let ch = f.take("--channel").unwrap_or_else(|| "production".into());
            match f.take("--to").map(|t| t.parse::<u64>()) {
                Some(Err(_)) => Err(
                    "error: `--to` is an update's version, or 0 for the program built into the app"
                        .into(),
                ),
                Some(Ok(v)) => edit(&app, &out, &ch, Edit::Point(v, 100)),
                None => edit(&app, &out, &ch, Edit::Back),
            }
        }
        _ => Err(format!(
            "error: `twila updates` doesn't know that\n\n{UPDATES_USAGE}"
        )),
    };
    report(result)
}

fn fail(e: &str) -> ExitCode {
    eprintln!("{e}");
    ExitCode::FAILURE
}

fn report(r: Result<String, String>) -> ExitCode {
    match r {
        Ok(msg) => {
            print!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => fail(&e),
    }
}

fn percent(p: &str) -> Result<u64, String> {
    match p.trim_end_matches('%').parse::<u64>() {
        Ok(n) if n <= 100 => Ok(n),
        _ => Err(format!(
            "error: `{p}` isn't a share of phones: give a whole number from 0 to 100, like `25`"
        )),
    }
}

/// Command-line flags: `--name value` pairs, switches and plain words.
struct Flags {
    values: Vec<(String, String)>,
    switches: Vec<String>,
    free: Vec<String>,
    help: bool,
}

impl Flags {
    fn parse(args: &[&str], with_value: &[&str]) -> Result<Flags, String> {
        let mut f = Flags {
            values: Vec::new(),
            switches: Vec::new(),
            free: Vec::new(),
            help: false,
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match *a {
                "--help" | "-h" => f.help = true,
                "--new-key" => f.switches.push(a.to_string()),
                flag if with_value.contains(&flag) => {
                    let v = it.next().ok_or(format!("`{flag}` needs a value"))?;
                    f.values.push((flag.to_string(), v.to_string()));
                }
                flag if flag.starts_with("--") => {
                    return Err(format!("`{flag}` isn't a flag here"));
                }
                word => f.free.push(word.to_string()),
            }
        }
        Ok(f)
    }

    fn take(&mut self, name: &str) -> Option<String> {
        let i = self.values.iter().position(|(k, _)| k == name)?;
        Some(self.values.remove(i).1)
    }

    /// `--out`, or `build/updates/<app>`.
    fn out(&mut self, app: &Path) -> PathBuf {
        self.take("--out").map_or_else(
            || {
                let stem = app
                    .file_stem()
                    .map_or("app".into(), |s| s.to_string_lossy().to_lowercase());
                PathBuf::from("build/updates").join(stem)
            },
            PathBuf::from,
        )
    }
}

/// `--new-key`: a key pair; the public half into twila.toml, the private
/// half into `.env` beside it (which stays out of git).
fn make_key(app: &Path) -> Result<String, String> {
    let dir = twila_types::project_dir(app);
    let toml_path = dir.join("twila.toml");
    let text = std::fs::read_to_string(&toml_path)
        .map_err(|_| format!("error: there's no twila.toml beside `{}`", app.display()))?;
    let s = parse_settings(&text)?.ok_or(
        "error: twila.toml has no `[updates]`: add it with the address apps check, `[updates]\\nurl = \"https://updates.example.com/app\"`",
    )?;
    if !s.key.is_empty() {
        return Err("error: twila.toml has an update key already: apps in people's hands only take updates signed with it. To start over, remove `key` (installed apps then need a store update first)"
                .to_string());
    }
    let mut seed = [0u8; 32];
    use std::io::Read;
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut seed))
        .map_err(|e| format!("error: can't read random bytes for a key: {e}"))?;
    let key = SigningKey::from_bytes(&seed);
    let public = hex(key.verifying_key().as_bytes());
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let at = lines
        .iter()
        .position(|l| l.trim() == "[updates]")
        .unwrap_or(0);
    lines.insert(at + 1, format!("key = \"{public}\""));
    std::fs::write(&toml_path, lines.join("\n") + "\n")
        .map_err(|e| format!("error: can't write `{}`: {e}", toml_path.display()))?;
    let env_path = dir.join(".env");
    let mut env = std::fs::read_to_string(&env_path).unwrap_or_default();
    if !env.is_empty() && !env.ends_with('\n') {
        env.push('\n');
    }
    env.push_str(&format!("{}={}\n", s.var, hex(&seed)));
    std::fs::write(&env_path, env)
        .map_err(|e| format!("error: can't write `{}`: {e}", env_path.display()))?;
    keep_secret(dir, &env_path);
    Ok(format!(
        "Made an update key: the public half is in twila.toml, the private half in {} as {}.\nKeep that one secret and safe (a password manager, your CI's secrets): without it there are no more updates for apps built with this key.\n",
        env_path.display(),
        s.var
    ))
}

/// A secrets file stays this person's: readable by them alone, and out of
/// git (`.env` in `.gitignore`, added if it's missing).
pub fn keep_secret(dir: &Path, file: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600));
    }
    let ignore = dir.join(".gitignore");
    let text = std::fs::read_to_string(&ignore).unwrap_or_default();
    let ignored = text
        .lines()
        .any(|l| matches!(l.trim(), ".env" | "/.env" | ".env*" | "*.env"));
    if !ignored {
        let mut text = text;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(".env\n");
        let _ = std::fs::write(&ignore, text);
    }
}

/// The signing key from the variable twila.toml names, checked against
/// its public key (E0235).
fn signing_key(app: &Path, env: &str) -> Result<(Settings, SigningKey), String> {
    let s = settings(app)?.ok_or(
        "error: twila.toml has no `[updates]`: add `[updates]` with `url = \"https://...\"`, then run `twila publish-update --new-key app.twl`",
    )?;
    let dir = twila_types::project_dir(app);
    let secret = crate::build::secret(dir, env, &s.var).ok_or(format!(
        "error[E0235]: there's no update signing key: set {} (or a line `{}=...` in .env beside twila.toml)",
        s.var, s.var
    ))?;
    let key = read_key(&secret).ok_or(format!(
        "error[E0235]: {} isn't a signing key: it's 64 hex digits, as `--new-key` made it",
        s.var
    ))?;
    if hex(key.verifying_key().as_bytes()) != s.key {
        return Err(format!(
            "error[E0235]: {} doesn't match `key` in twila.toml: apps would refuse what it signs",
            s.var
        ));
    }
    Ok((s, key))
}

fn publish(
    app: &Path,
    out: PathBuf,
    min_host: Option<String>,
    env: &str,
    channel: Option<String>,
    rollout: u64,
    color: bool,
) -> Result<String, String> {
    let (s, key) = signing_key(app, env)?;
    let channel = channel
        .or(s.channel.clone())
        .unwrap_or_else(|| env.to_string());
    if !valid_channel(&channel) {
        return Err(format!(
            "error: `{channel}` can't be a channel: use a lowercase word"
        ));
    }
    let config = crate::config::load(app)?;
    let b = crate::build::build_env(&[app.to_path_buf()], color, env, true)?;
    let app_version = config.version.clone().unwrap_or_else(|| "1.0.0".into());
    let min_host = min_host.unwrap_or_else(|| app_version.clone());
    // What the store build of `min_host` was made with, if it was built
    // here: say what this update would change.
    let description = host_description(app, &b.module, &config);
    if let Ok(was) = std::fs::read_to_string(record_path(app, &min_host))
        && was != description
    {
        let changed: Vec<&str> = description
            .lines()
            .filter(|l| !was.lines().any(|w| w == *l))
            .chain(
                was.lines()
                    .filter(|w| !description.lines().any(|l| l == *w)),
            )
            .collect();
        return Err(native_changed(&min_host, &changed));
    }
    let version = releases(&out).last().map_or(1, |m| m.version + 1);
    let mut files = vec![("program".to_string(), b.module.to_bytes())];
    if let Some(assets) = crate::build::assets_dir(app) {
        let mut found = Vec::new();
        walk(&assets, &mut found);
        found.sort();
        for f in found {
            let rel = f
                .strip_prefix(&assets)
                .unwrap_or(&f)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&f)
                .map_err(|e| format!("error: can't read `{}`: {e}", f.display()))?;
            files.push((format!("assets/{rel}"), bytes));
        }
    }
    let (release, bundle) = release(
        version,
        &app_version,
        &min_host,
        &fingerprint(&description),
        &files,
    );
    write(&out.join(&release.bundle), &bundle)?;
    write(
        &out.join(format!("update-{version}.json")),
        release.to_json().as_bytes(),
    )?;
    let m = point(&out, &key, &channel, &release, rollout)?;
    Ok(format!(
        "Update {version} for {app_version} (apps from {min_host}): {} KB, on {channel} for {rollout} % of phones (edit {})\nUpload {} to {}/: the bundle first, then {channel}/manifest.json.\nApps check {}/{channel}/manifest.json at launch and when they come back, and take it at the next launch.\n",
        bundle.len().div_ceil(1024),
        m.sequence,
        out.display(),
        s.url,
        s.url
    ))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)
            .map_err(|e| format!("error: can't create `{}`: {e}", d.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("error: can't write `{}`: {e}", path.display()))
}

/// The bundle for `files`, and what it is (an unsigned manifest with no
/// channel: `update-N.json`).
pub fn release(
    version: u64,
    app: &str,
    min_host: &str,
    native: &str,
    files: &[updates::Entry],
) -> (Manifest, Vec<u8>) {
    let bundle = updates::pack(files);
    let m = Manifest {
        version,
        app: app.into(),
        min_host: min_host.into(),
        native: native.into(),
        bundle: format!("update-{version}.kub"),
        sha512: updates::sha512(&bundle),
        size: bundle.len() as u64,
        ..Manifest::default()
    };
    (m, bundle)
}

/// Every update published to `out`, oldest first.
fn releases(out: &Path) -> Vec<Manifest> {
    let mut all: Vec<Manifest> = std::fs::read_dir(out)
        .map(|d| {
            d.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.starts_with("update-") && n.ends_with(".json")
                })
                .filter_map(|e| Manifest::parse(&std::fs::read_to_string(e.path()).ok()?).ok())
                .collect()
        })
        .unwrap_or_default();
    all.sort_by_key(|m| m.version);
    all
}

/// The channels in `out` and their manifests.
fn channels(out: &Path) -> Vec<(String, Manifest)> {
    let mut all: Vec<(String, Manifest)> = std::fs::read_dir(out)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| {
                    let text = std::fs::read_to_string(e.path().join("manifest.json")).ok()?;
                    Some((
                        e.file_name().to_string_lossy().into_owned(),
                        Manifest::parse(&text).ok()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// Point `channel` at `release` (version 0: the built-in program) for
/// `rollout` % of phones: a new signed manifest, one edit later.
fn point(
    out: &Path,
    key: &SigningKey,
    channel: &str,
    release: &Manifest,
    rollout: u64,
) -> Result<Manifest, String> {
    let dir = out.join(channel);
    let before = std::fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|t| Manifest::parse(&t).ok());
    let mut m = Manifest {
        channel: channel.into(),
        sequence: before.as_ref().map_or(0, |b| b.sequence) + 1,
        rollout,
        signature: String::new(),
        ..release.clone()
    };
    m.signature = hex(&key.sign(m.signed().as_bytes()).to_bytes());
    write(&dir.join("manifest.json"), m.to_json().as_bytes())?;
    if before.as_ref().map(|b| b.version) != Some(m.version) {
        let mut history = std::fs::read_to_string(dir.join("history")).unwrap_or_default();
        history.push_str(&format!("{}\n", m.version));
        write(&dir.join("history"), history.as_bytes())?;
    }
    Ok(m)
}

enum Edit {
    /// Run this version (0: the built-in program), on this share of phones.
    Point(u64, u64),
    /// Change the share.
    Rollout(u64),
    /// The version the channel ran before this one.
    Back,
}

fn edit(app: &Path, out: &Path, channel: &str, what: Edit) -> Result<String, String> {
    let (_, key) = signing_key(app, "production")?;
    let all = releases(out);
    let now = channels(out)
        .into_iter()
        .find(|(c, _)| c == channel)
        .map(|(_, m)| m);
    let find = |v: u64| -> Result<Manifest, String> {
        if v == 0 {
            return Ok(Manifest::default());
        }
        all.iter().find(|m| m.version == v).cloned().ok_or(format!(
            "error: there's no update {v} in {}: `twila updates list` shows them",
            out.display()
        ))
    };
    let (target, rollout) = match what {
        Edit::Point(v, r) => (find(v)?, r),
        Edit::Rollout(r) => {
            let now = now.ok_or(format!("error: the channel `{channel}` has no update yet: `twila updates promote <version> --to {channel}`"))?;
            (find(now.version)?, r)
        }
        Edit::Back => {
            let now = now.ok_or(format!(
                "error: the channel `{channel}` has no update to roll back"
            ))?;
            let history: Vec<u64> = std::fs::read_to_string(out.join(channel).join("history"))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| l.trim().parse().ok())
                .collect();
            let at = history.iter().rposition(|v| *v == now.version);
            let before = at
                .and_then(|i| history[..i].iter().rev().find(|v| **v != now.version))
                .copied();
            (find(before.unwrap_or(0))?, 100)
        }
    };
    let m = point(out, &key, channel, &target, rollout)?;
    let what = if m.version == 0 {
        "the program built into the app".to_string()
    } else {
        format!("update {}", m.version)
    };
    Ok(format!(
        "{channel} now runs {what} on {} % of phones (edit {}). Upload {channel}/manifest.json again.\n",
        m.rollout, m.sequence
    ))
}

fn list(out: &Path) -> Result<String, String> {
    let all = releases(out);
    if all.is_empty() {
        return Ok(format!(
            "No updates in {} yet: `twila publish-update app.twl` makes one.\n",
            out.display()
        ));
    }
    let mut text = String::from("Updates:\n");
    for m in &all {
        text.push_str(&format!(
            "  {}  for app {} (from {}), {} KB\n",
            m.version,
            m.app,
            m.min_host,
            m.size.div_ceil(1024)
        ));
    }
    text.push_str("Channels:\n");
    for (c, m) in channels(out) {
        let what = if m.version == 0 {
            "built-in program".to_string()
        } else {
            format!("update {}", m.version)
        };
        text.push_str(&format!(
            "  {c}: {what}, {} % of phones, edit {}\n",
            m.rollout, m.sequence
        ));
    }
    Ok(text)
}

/// E0234: the update would change what only a store build can.
fn native_changed(min_host: &str, changed: &[&str]) -> String {
    let mut out = format!(
        "error[E0234]: this update changes what only a store build can, so apps from {min_host} would refuse it\n"
    );
    for c in changed.iter().take(12) {
        out.push_str(&format!("  {c}\n"));
    }
    out.push_str(
        "\nhelp: ship this as a new version through the stores (raise `version` in twila.toml and `twila build`), or undo the native change; an update changes only the program and assets\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_updates_table() {
        assert_eq!(parse_settings("[app]\nname = \"A\"\n"), Ok(None));
        let s = parse_settings(
            "[updates]\nurl = \"https://u.example/bank/\" # where\nkey = \"ab\"\nsigningKey = \"RIDGE_KEY\"\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(s.url, "https://u.example/bank");
        assert_eq!(s.var, "RIDGE_KEY");
        assert!(
            parse_settings("[updates]\nurl = \"ftp://x\"\n")
                .unwrap_err()
                .contains("https")
        );
        assert!(
            parse_settings("[updates]\nkey = \"ab\"\n")
                .unwrap_err()
                .contains("needs `url")
        );
        assert!(
            parse_settings("[updates]\nurl = \"https://x\"\nchannels = \"beta\"\n")
                .unwrap_err()
                .contains("no `channels`")
        );
    }

    #[test]
    fn a_new_key_stays_private_and_out_of_git() {
        let dir = std::env::temp_dir().join(format!("twila-keep-secret-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".gitignore"), "target/").unwrap();
        let env = dir.join(".env");
        std::fs::write(&env, "KEY=1\n").unwrap();
        keep_secret(&dir, &env);
        keep_secret(&dir, &env);
        let ignore = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert_eq!(ignore, "target/\n.env\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&env).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What `publish-update` signs, an app built with the same key takes;
    /// the native hash keeps it from apps with other native code. Then
    /// `twila updates` promotes, rolls out and rolls back by editing the
    /// channels' manifests, and phones follow.
    #[test]
    fn channels_rollouts_and_rollbacks_are_manifest_edits() {
        let t = std::env::temp_dir().join(format!("twila-ota-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        let key = SigningKey::from_bytes(&[3u8; 32]);
        let public = hex(key.verifying_key().as_bytes());
        std::fs::write(
            t.join("twila.toml"),
            format!("[app]\nversion = \"1.0.0\"\n\n[updates]\nurl = \"https://u.example\"\nkey = \"{public}\"\nsigningKey = \"TWILA_TEST_OTA_KEY_UNSET\"\n"),
        )
        .unwrap();
        std::fs::write(
            t.join(".env"),
            format!("TWILA_TEST_OTA_KEY_UNSET={}\n", hex(&[3u8; 32])),
        )
        .unwrap();
        let app = t.join("app.twl");
        let out = t.join("out");

        let src = "app A {\n  view {\n    Text(\"v2\")\n  }\n}\n";
        let c = twila_types::check_single(src);
        let m = twila_vm::bytecode::compile(twila_mir::lower(&c));
        let desc = host_description(&app, &m, &crate::config::AppConfig::default());
        assert!(desc.contains("lottie false"), "{desc}");
        let native = fingerprint(&desc);
        let files = [("program".to_string(), m.to_bytes())];
        for v in 1..=2 {
            let (r, b) = release(v, "1.0.0", "1.0.0", &native, &files);
            write(&out.join(&r.bundle), &b).unwrap();
            write(
                &out.join(format!("update-{v}.json")),
                r.to_json().as_bytes(),
            )
            .unwrap();
            point(&out, &key, "staging", &r, 100).unwrap();
        }
        let cfg = updates::Config {
            url: "https://u.example".into(),
            key: public,
            channel: "production".into(),
            app: "1.0.0".into(),
            native,
        };
        let manifest = |ch: &str| {
            Manifest::parse(&std::fs::read_to_string(out.join(ch).join("manifest.json")).unwrap())
                .unwrap()
        };
        let bundle = |v: u64| std::fs::read(out.join(format!("update-{v}.kub"))).unwrap();

        // Staging's manifest is for staging phones only.
        let staged = manifest("staging");
        assert_eq!((staged.version, staged.sequence), (2, 2));
        assert_eq!(updates::verify(&cfg, &staged, &bundle(2)), Ok(()));
        assert_eq!(
            updates::fits(&cfg, &staged, &[]),
            Err(updates::Refusal::Channel("staging".into()))
        );
        let program = &updates::unpack(&bundle(2)).unwrap()[0].1;
        assert!(twila_vm::bytecode::Module::from_bytes(program).is_some());

        // Promote 2 to production, for a quarter of phones, then everyone.
        edit(&app, &out, "production", Edit::Point(2, 25)).unwrap();
        let p = manifest("production");
        assert_eq!((p.version, p.rollout, p.sequence), (2, 25, 1));
        edit(&app, &out, "production", Edit::Rollout(100)).unwrap();
        assert_eq!(manifest("production").sequence, 2);
        // A phone takes it.
        let phone = t.join("phone");
        let json = manifest("production").to_json();
        assert!(updates::wants(&phone, &cfg, &json).unwrap().is_some());
        updates::stage(&phone, &cfg, &json, &bundle(2)).unwrap();
        assert_eq!(updates::launch(&phone, &cfg).version, 2);

        // Roll back: production had only 2, so back to the built-in program.
        let msg = edit(&app, &out, "production", Edit::Back).unwrap();
        assert!(msg.contains("the program built into the app"), "{msg}");
        let json = manifest("production").to_json();
        assert_eq!(updates::wants(&phone, &cfg, &json), Ok(None));
        assert_eq!(updates::launch(&phone, &cfg).version, 0);
        // Staging rolls back from 2 to 1.
        edit(&app, &out, "staging", Edit::Back).unwrap();
        assert_eq!(manifest("staging").version, 1);
        let l = list(&out).unwrap();
        assert!(
            l.contains("staging: update 1, 100 % of phones, edit 3"),
            "{l}"
        );
        assert!(l.contains("production: built-in program"), "{l}");
        assert!(
            edit(&app, &out, "production", Edit::Point(9, 100))
                .unwrap_err()
                .contains("no update 9")
        );

        let e = native_changed("1.0.0", &["lottie true", "lottie false"]);
        assert!(e.contains("E0234") && e.contains("lottie true"), "{e}");
        assert!(read_key("zz").is_none());
        let _ = std::fs::remove_dir_all(&t);
    }
}
