//! `twila add`, `twila remove` and `twila install` (ADR-035): packages in
//! twila.toml's `[dependencies]`, resolved to one version each and written
//! to twila.lock. Git does the fetching (`git ls-remote`, `clone`); the
//! files go to the cache, `~/.twila/packages/<name>/<commit>`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use twila_types::packages::{
    self, Dep, LOCK, Locked, Manifest, Req, Source, Version, parse_lock, parse_manifest, write_lock,
};

const ADD_USAGE: &str = "\
Usage: twila add <name>[@range] [--git URL [--tag T | --rev R]] [--path DIR]
       twila add <git URL>
  twila add charts                     # newest version in the registry (`[registry] index`)
  twila add charts@^1.2                # a version range
  twila add charts --git https://github.com/twila-pkgs/charts
  twila add charts --git https://... --tag v1.2.0
  twila add shared --path ../shared    # a folder on this computer";

pub fn add(args: &[&str]) -> ExitCode {
    let dep = match parse_add(args) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}\n\n{ADD_USAGE}");
            return ExitCode::FAILURE;
        }
    };
    report(add_in(&project_dir(), dep))
}

pub fn remove(args: &[&str]) -> ExitCode {
    let [name] = args else {
        eprintln!("error: `twila remove` takes a package's name\n\n  twila remove charts");
        return ExitCode::FAILURE;
    };
    report(remove_in(&project_dir(), name))
}

pub fn install(args: &[&str]) -> ExitCode {
    if let Some(a) = args.first() {
        eprintln!("error: `twila install` doesn't take `{a}`");
        return ExitCode::FAILURE;
    }
    report(install_in(&project_dir()))
}

fn report(r: Result<String, String>) -> ExitCode {
    match r {
        Ok(msg) => {
            print!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The folder with the app's twila.toml: this one or the nearest above.
fn project_dir() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    cwd.ancestors()
        .find(|d| d.join("twila.toml").is_file())
        .map(Path::to_path_buf)
        .unwrap_or(cwd)
}

/// What `twila add` was asked for. `name` is empty for `twila add <url>`
/// (the package's own twila.toml names it).
fn parse_add(args: &[&str]) -> Result<Dep, String> {
    let mut it = args.iter();
    let Some(first) = it.next() else {
        return Err("`twila add` needs a package".into());
    };
    let (mut git, mut tag, mut rev, mut path) = (None, None, None, None);
    let (name, range) = if first.contains("://") || first.ends_with(".git") {
        git = Some(first.to_string());
        (String::new(), None)
    } else {
        match first.split_once('@') {
            Some((n, r)) => (n.to_string(), Some(r.to_string())),
            None => (first.to_string(), None),
        }
    };
    while let Some(flag) = it.next() {
        let value = || -> Result<String, String> {
            Ok(it
                .clone()
                .next()
                .ok_or(format!("`{flag}` needs a value"))?
                .to_string())
        };
        match *flag {
            "--git" => git = Some(value()?),
            "--tag" => tag = Some(value()?),
            "--rev" => rev = Some(value()?),
            "--path" => path = Some(value()?),
            _ => return Err(format!("`twila add` doesn't take `{flag}`")),
        }
        it.next();
    }
    if !name.is_empty() && !packages::valid_name(&name) {
        return Err(format!(
            "`{name}` can't be a package's name: use lowercase letters, digits, `-` and `_`"
        ));
    }
    let req = match &range {
        Some(r) => Req::parse(r).ok_or(format!(
            "`{r}` isn't a version range: write `^1.2`, `~1.2.3`, `=1.2.3` or `>=1.2, <2`"
        ))?,
        None => Req::any(),
    };
    let source = match (git, path) {
        (Some(_), Some(_)) => return Err("give `--git` or `--path`, not both".into()),
        (Some(url), None) => Source::Git { url, tag, rev },
        (None, Some(p)) => Source::Path(p),
        (None, None) if tag.is_some() || rev.is_some() => {
            return Err("`--tag` and `--rev` go with `--git`".into());
        }
        (None, None) => Source::Registry,
    };
    Ok(Dep { name, req, source })
}

/// `twila add` in `dir`: resolve with the new package, then write
/// twila.toml and twila.lock.
pub fn add_in(dir: &Path, mut dep: Dep) -> Result<String, String> {
    let toml_path = dir.join("twila.toml");
    let text = std::fs::read_to_string(&toml_path).unwrap_or_default();
    let manifest = parse_manifest(&text);
    if let Some(e) = manifest.errors.first() {
        return Err(format!("error: {}: {e}", toml_path.display()));
    }
    if dep.name.is_empty() {
        // `twila add <url>`: the package names itself.
        let Source::Git { url, tag, rev } = &dep.source else {
            unreachable!("only a git url comes without a name")
        };
        let at = match (tag, rev) {
            (Some(t), _) => tag_rev(url, t)?,
            (_, Some(r)) => r.clone(),
            _ => newest_tag(url)?.map_or("HEAD".into(), |(_, r)| r),
        };
        let probe = checkout("package", url, &at)?;
        let m = read_manifest(&probe)?;
        let Some((name, _)) = m.package else {
            return Err(format!(
                "error: `{url}` isn't a Twila package: its twila.toml needs `[package] name = \"...\"`"
            ));
        };
        dep.name = name;
    }
    if let Some(p) = manifest.package.as_ref().filter(|p| p.0 == dep.name) {
        return Err(format!("error: `{}` is this package itself", p.0));
    }
    let mut deps = manifest.deps.clone();
    deps.retain(|d| d.name != dep.name);
    deps.push(dep.clone());
    let lock = read_lock(dir);
    let chosen = resolve(dir, &deps, manifest.registry.as_deref(), &lock)?;
    // Written as asked, or as the range from what was chosen: `^1.2.0`.
    let got = chosen
        .iter()
        .find(|c| c.name == dep.name)
        .map(|c| c.version)
        .expect("resolve chose every direct dependency");
    let floats = matches!(
        &dep.source,
        Source::Registry
            | Source::Git {
                tag: None,
                rev: None,
                ..
            }
    );
    if dep.req.is_any() && floats {
        dep.req = Req::parse(&format!("^{got}")).expect("a version is a range");
    }
    std::fs::write(&toml_path, set_dep(&text, &dep))
        .map_err(|e| format!("error: can't write `{}`: {e}", toml_path.display()))?;
    write_lock_file(dir, &chosen)?;
    Ok(format!(
        "Added {} {got}{}\n",
        dep.name,
        summary(&chosen, &lock, &dep.name)
    ))
}

pub fn remove_in(dir: &Path, name: &str) -> Result<String, String> {
    let toml_path = dir.join("twila.toml");
    let text = std::fs::read_to_string(&toml_path)
        .map_err(|_| format!("error: there's no twila.toml in {}", dir.display()))?;
    let Some(new) = remove_dep(&text, name) else {
        let m = parse_manifest(&text);
        let names: Vec<&str> = m.deps.iter().map(|d| d.name.as_str()).collect();
        let hint = twila_diagnostics::closest(name, names.iter().copied())
            .map(|n| format!(": did you mean `{n}`?"))
            .unwrap_or_default();
        return Err(format!(
            "error: twila.toml has no package `{name}` in `[dependencies]`{hint}"
        ));
    };
    let manifest = parse_manifest(&new);
    let lock = read_lock(dir);
    let chosen = resolve(dir, &manifest.deps, manifest.registry.as_deref(), &lock)?;
    std::fs::write(&toml_path, new)
        .map_err(|e| format!("error: can't write `{}`: {e}", toml_path.display()))?;
    write_lock_file(dir, &chosen)?;
    Ok(format!("Removed {name}\n"))
}

pub fn install_in(dir: &Path) -> Result<String, String> {
    let toml_path = dir.join("twila.toml");
    let text = std::fs::read_to_string(&toml_path)
        .map_err(|_| format!("error: there's no twila.toml in {}", dir.display()))?;
    let manifest = parse_manifest(&text);
    if let Some(e) = manifest.errors.first() {
        return Err(format!("error: {}: {e}", toml_path.display()));
    }
    let lock = read_lock(dir);
    let chosen = resolve(dir, &manifest.deps, manifest.registry.as_deref(), &lock)?;
    write_lock_file(dir, &chosen)?;
    let n = chosen.len();
    Ok(format!(
        "Installed {n} package{}\n",
        if n == 1 { "" } else { "s" }
    ))
}

/// Before a check or build: fetch the git packages twila.lock pins that
/// aren't in the cache yet (a fresh clone of the app, say). Quiet when
/// there's nothing to do.
pub fn ensure(entry: &Path) -> Result<(), String> {
    let dir = twila_types::project_dir(entry);
    let Ok(text) = std::fs::read_to_string(dir.join(LOCK)) else {
        return Ok(());
    };
    let locked = parse_lock(&text).map_err(|e| format!("error: {e}"))?;
    for p in &locked {
        if let (Some(url), Some(rev)) = (p.git(), &p.rev)
            && !packages::locked_dir(dir, p).is_dir()
        {
            eprintln!("Fetching {} {}", p.name, p.version);
            checkout(&p.name, url, rev)?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ resolving

/// Who asked for a package, and how.
#[derive(Clone)]
struct Want {
    /// `your app`, or `charts 1.2.0`.
    by: String,
    /// The package asking, or `None` for the app.
    from: Option<String>,
    dep: Dep,
    /// The folder a `path` is from.
    base: PathBuf,
}

/// Choose one version of every package `deps` need, directly or not,
/// keeping what twila.lock has where it still fits.
fn resolve(
    dir: &Path,
    deps: &[Dep],
    registry: Option<&str>,
    lock: &[Locked],
) -> Result<Vec<Locked>, String> {
    let mut wants: BTreeMap<String, Vec<Want>> = BTreeMap::new();
    let mut chosen: BTreeMap<String, Locked> = BTreeMap::new();
    let mut queue: Vec<Want> = deps
        .iter()
        .map(|d| Want {
            by: "your app".into(),
            from: None,
            dep: d.clone(),
            base: dir.to_path_buf(),
        })
        .collect();
    let mut rounds = 0;
    while let Some(w) = queue.pop() {
        rounds += 1;
        if rounds > 10_000 {
            return Err("error: the packages' versions keep changing each other: give exact versions with `twila add name@=1.2.3`".into());
        }
        let name = w.dep.name.clone();
        let list = wants.entry(name.clone()).or_default();
        list.push(w);
        if let Some(c) = chosen.get(&name)
            && list.iter().all(|w| fits(c, w))
        {
            continue;
        }
        let list = list.clone();
        let pick = choose(&name, &list, registry, lock)?;
        // Its old version's own wants go: the new version brings its own.
        for ws in wants.values_mut() {
            ws.retain(|w| w.from.as_deref() != Some(name.as_str()));
        }
        let pkg_dir = packages::locked_dir(dir, &pick);
        let m = read_manifest(&pkg_dir)?;
        let mut pick = pick;
        pick.deps = m.deps.iter().map(|d| d.name.clone()).collect();
        for d in &m.deps {
            queue.push(Want {
                by: format!("{name} {}", pick.version),
                from: Some(name.clone()),
                dep: d.clone(),
                base: pkg_dir.clone(),
            });
        }
        chosen.insert(name, pick);
        // A package chosen earlier may not fit what was asked since.
        for (n, ws) in &wants {
            if let Some(c) = chosen.get(n)
                && !ws.iter().all(|w| fits(c, w))
                && let Some(w) = ws.last()
            {
                queue.push(w.clone());
                let n = n.clone();
                wants.get_mut(&n).map(Vec::pop);
                break;
            }
        }
    }
    // Only what's still used: packages dropped with an old version go.
    let mut used: Vec<String> = deps.iter().map(|d| d.name.clone()).collect();
    let mut i = 0;
    while i < used.len() {
        if let Some(c) = chosen.get(&used[i]) {
            for d in &c.deps {
                if !used.contains(d) {
                    used.push(d.clone());
                }
            }
        }
        i += 1;
    }
    chosen.retain(|n, _| used.contains(n));
    Ok(chosen.into_values().collect())
}

/// Whether the chosen package is what `w` asks for.
fn fits(c: &Locked, w: &Want) -> bool {
    w.dep.req.matches(c.version) && same_source(c, &w.dep, &w.base)
}

fn same_source(c: &Locked, d: &Dep, base: &Path) -> bool {
    match &d.source {
        Source::Path(p) => c
            .path()
            .is_some_and(|q| same_folder(&base.join(p), Path::new(q), base)),
        Source::Git { url, tag, rev } => {
            c.git() == Some(url.as_str())
                && match (tag, rev, &c.rev) {
                    (_, Some(r), Some(have)) => have.starts_with(r.as_str()),
                    (Some(t), _, Some(have)) => tag_rev(url, t).is_ok_and(|r| &r == have),
                    _ => true,
                }
        }
        Source::Registry => c.git().is_some(),
    }
}

/// Whether the folders are the same once resolved (`q` from the app's
/// folder, `p` already joined).
fn same_folder(p: &Path, q: &Path, _base: &Path) -> bool {
    let canon = |x: &Path| std::fs::canonicalize(x).ok();
    match (canon(p), canon(q)) {
        (Some(a), Some(b)) => a == b,
        _ => packages::normalize(p) == packages::normalize(q),
    }
}

/// The version of `name` to use, given everyone who wants it.
fn choose(
    name: &str,
    wants: &[Want],
    registry: Option<&str>,
    lock: &[Locked],
) -> Result<Locked, String> {
    let first = &wants[0];
    // Everyone must name the same place.
    for w in &wants[1..] {
        if !same_place(&first.dep, &first.base, &w.dep, &w.base) {
            return Err(conflict_sources(name, first, w));
        }
    }
    let ok = |v: Version| wants.iter().all(|w| w.dep.req.matches(v));
    match &first.dep.source {
        Source::Path(p) => {
            let folder = packages::normalize(&first.base.join(p));
            let m = read_manifest(&folder)?;
            let Some((pname, version)) = m.package else {
                return Err(format!(
                    "error: `{}` isn't a Twila package: its twila.toml needs `[package] name` and `version`",
                    folder.display()
                ));
            };
            if pname != name {
                return Err(format!(
                    "error: the package in `{}` is called `{pname}`, not `{name}`: write `{pname} = {{ path = \"{p}\" }}`",
                    folder.display()
                ));
            }
            if !ok(version) {
                return Err(conflict(name, wants, &[version]));
            }
            Ok(Locked {
                name: name.into(),
                version,
                source: format!("path+{}", folder.display()),
                rev: None,
                deps: Vec::new(),
            })
        }
        Source::Git { url, tag, rev } => {
            let pinned = match (tag, rev) {
                (Some(t), _) => Some(tag_rev(url, t)?),
                (_, Some(r)) => Some(r.clone()),
                _ => None,
            };
            if let Some(at) = pinned {
                let folder = checkout(name, url, &at)?;
                let full = git_out(&folder, &["rev-parse", "HEAD"]).unwrap_or(at);
                let version = package_version(name, &folder)?;
                if !ok(version) {
                    return Err(conflict(name, wants, &[version]));
                }
                return Ok(Locked {
                    name: name.into(),
                    version,
                    source: format!("git+{url}"),
                    rev: Some(full),
                    deps: Vec::new(),
                });
            }
            pick_tag(name, url, wants, lock)
        }
        Source::Registry => {
            let Some(index) = registry else {
                return Err(format!(
                    "error: there's no registry to find `{name}` in\n\nhelp: add it from git, `twila add {name} --git https://...`, or a folder, `twila add {name} --path ../{name}`; or name a registry index in twila.toml: `[registry] index = \"https://...\"`"
                ));
            };
            let url = registry_url(index, name)?;
            pick_tag(name, &url, wants, lock)
        }
    }
}

/// The newest tag of `url` that fits every want, or the locked one if it
/// still fits.
fn pick_tag(name: &str, url: &str, wants: &[Want], lock: &[Locked]) -> Result<Locked, String> {
    let ok = |v: Version| wants.iter().all(|w| w.dep.req.matches(v));
    if let Some(l) = lock
        .iter()
        .find(|l| l.name == name && l.git() == Some(url) && ok(l.version))
    {
        let mut l = l.clone();
        l.deps.clear();
        let rev = l.rev.clone().unwrap_or_default();
        checkout(name, url, &rev)?;
        return Ok(l);
    }
    let mut tags = tags(url)?;
    tags.sort_by_key(|t| std::cmp::Reverse(t.0));
    let Some((version, rev)) = tags.iter().find(|(v, _)| ok(*v)).cloned() else {
        if tags.is_empty() {
            return Err(format!(
                "error: `{url}` has no version tags (like `v1.0.0`)\n\nhelp: tag a release in it, or pick a commit: `twila add {name} --git {url} --rev <commit>`"
            ));
        }
        let all: Vec<Version> = tags.iter().map(|t| t.0).collect();
        return Err(conflict(name, wants, &all));
    };
    let folder = checkout(name, url, &rev)?;
    let declared = package_version(name, &folder)?;
    if declared != version {
        return Err(format!(
            "error: the tag for {name} {version} has `version = \"{declared}\"` in its twila.toml: the package's author should make them agree"
        ));
    }
    Ok(Locked {
        name: name.into(),
        version,
        source: format!("git+{url}"),
        rev: Some(rev),
        deps: Vec::new(),
    })
}

fn same_place(a: &Dep, abase: &Path, b: &Dep, bbase: &Path) -> bool {
    match (&a.source, &b.source) {
        (Source::Path(p), Source::Path(q)) => same_folder(&abase.join(p), &bbase.join(q), abase),
        (Source::Git { url: u, .. }, Source::Git { url: v, .. }) => u == v,
        (Source::Registry, Source::Registry) => true,
        _ => false,
    }
}

/// E0233: no version fits everyone.
fn conflict(name: &str, wants: &[Want], have: &[Version]) -> String {
    let mut out = format!("error[E0233]: no version of `{name}` fits every package that uses it\n");
    for w in wants {
        out.push_str(&format!("  {} wants {name} {}\n", w.by, w.dep.req));
    }
    let shown: Vec<String> = have.iter().take(8).map(Version::to_string).collect();
    out.push_str(&format!("  {name} has {}\n", shown.join(", ")));
    // A version every package fits but the app's own range: widen it.
    let others = |v: Version| {
        wants
            .iter()
            .filter(|w| w.from.is_some())
            .all(|w| w.dep.req.matches(v))
    };
    let app_wants = wants.iter().any(|w| w.from.is_none());
    let help = match have.iter().find(|v| others(**v)) {
        Some(v) if app_wants => format!(
            "help: the packages that use `{name}` take {v}: ask for it with `twila add {name}@^{v}`"
        ),
        _ => {
            let users: Vec<&str> = wants.iter().filter_map(|w| w.from.as_deref()).collect();
            if users.is_empty() {
                format!(
                    "help: ask for a version it has, like `twila add {name}@^{}`",
                    have.first().map_or("1.0.0".into(), Version::to_string)
                )
            } else {
                format!(
                    "help: pick versions of {} that agree on `{name}` (`twila add {}@<version>`), or ask their authors to",
                    users.join(" and "),
                    users[0]
                )
            }
        }
    };
    out.push_str(&format!("\n{help}\n"));
    out
}

fn conflict_sources(name: &str, a: &Want, b: &Want) -> String {
    let place = |w: &Want| match &w.dep.source {
        Source::Path(p) => format!("the folder `{p}`"),
        Source::Git { url, .. } => format!("`{url}`"),
        Source::Registry => "the registry".into(),
    };
    format!(
        "error[E0233]: two packages want `{name}` from different places\n  {} wants it from {}\n  {} wants it from {}\n\nhelp: a program has one `{name}`: make them name the same place (in twila.toml's `[dependencies]`)\n",
        a.by,
        place(a),
        b.by,
        place(b)
    )
}

// ------------------------------------------------------------------- git

fn git(args: &[&str], at: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    if let Some(dir) = at {
        cmd.arg("-C").arg(dir);
    }
    let out = cmd
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("error: packages need `git`, which didn't run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "error: `git {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn git_out(dir: &Path, args: &[&str]) -> Option<String> {
    git(args, Some(dir)).ok().map(|s| s.trim().to_string())
}

/// `url`'s version tags (`v1.2.0` or `1.2.0`) and their commits.
fn tags(url: &str) -> Result<Vec<(Version, String)>, String> {
    let out = git(&["ls-remote", "--tags", "--", url], None)?;
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for line in out.lines() {
        let Some((rev, r)) = line.split_once('\t') else {
            continue;
        };
        let Some(tag) = r.strip_prefix("refs/tags/") else {
            continue;
        };
        // An annotated tag's `^{}` line names the commit itself.
        match tag.strip_suffix("^{}") {
            Some(t) => {
                found.insert(t.to_string(), rev.to_string());
            }
            None => {
                found
                    .entry(tag.to_string())
                    .or_insert_with(|| rev.to_string());
            }
        }
    }
    Ok(found
        .into_iter()
        .filter_map(|(t, r)| Some((Version::parse(&t)?, r)))
        .collect())
}

fn newest_tag(url: &str) -> Result<Option<(Version, String)>, String> {
    Ok(tags(url)?.into_iter().max_by(|a, b| a.0.cmp(&b.0)))
}

/// The commit tag `t` names.
fn tag_rev(url: &str, t: &str) -> Result<String, String> {
    let out = git(&["ls-remote", "--tags", "--", url], None)?;
    let mut plain = None;
    for line in out.lines() {
        let Some((rev, r)) = line.split_once('\t') else {
            continue;
        };
        if r == format!("refs/tags/{t}^{{}}") {
            return Ok(rev.to_string());
        }
        if r == format!("refs/tags/{t}") {
            plain = Some(rev.to_string());
        }
    }
    plain.ok_or(format!("error: `{url}` has no tag `{t}`"))
}

/// The files of `url` at commit (or tag, or `HEAD`) `at`, in the cache.
fn checkout(name: &str, url: &str, at: &str) -> Result<PathBuf, String> {
    // Never a folder outside the cache, or an option for git (ADR-049).
    if !packages::valid_name(name) || !packages::safe_git_url(url) || at.starts_with('-') {
        return Err(format!(
            "error: won't fetch `{name}` from `{url}` at `{at}`: not a package name, git address and commit"
        ));
    }
    if at.len() >= 12 && at.chars().all(|c| c.is_ascii_hexdigit()) {
        let dest = packages::git_dir(name, at);
        if dest.is_dir() {
            return Ok(dest);
        }
    }
    let root = packages::cache_root().join("packages").join(name);
    std::fs::create_dir_all(&root)
        .map_err(|e| format!("error: can't create `{}`: {e}", root.display()))?;
    let tmp = root.join(format!(".fetch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let tmp_s = tmp.to_string_lossy().into_owned();
    git(
        &["clone", "--quiet", "--no-checkout", "--", url, &tmp_s],
        None,
    )?;
    let done = (|| {
        git(&["checkout", "--quiet", at], Some(&tmp))?;
        let full = git_out(&tmp, &["rev-parse", "HEAD"]).unwrap_or_else(|| at.to_string());
        let dest = packages::git_dir(name, &full);
        let _ = std::fs::remove_dir_all(tmp.join(".git"));
        if dest.is_dir() {
            let _ = std::fs::remove_dir_all(&tmp);
        } else {
            std::fs::rename(&tmp, &dest)
                .map_err(|e| format!("error: can't move `{}`: {e}", dest.display()))?;
        }
        Ok(dest)
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    done
}

/// The git repository the registry's index gives for `name`: its
/// `<name>.toml` has `git = "https://..."` (ADR-035).
fn registry_url(index: &str, name: &str) -> Result<String, String> {
    let folder = if Path::new(index).is_dir() {
        PathBuf::from(index)
    } else {
        let key: String = index
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let folder = packages::cache_root().join("index").join(key);
        if folder.is_dir() {
            git(&["pull", "--quiet", "--ff-only"], Some(&folder))?;
        } else {
            let s = folder.to_string_lossy().into_owned();
            git(&["clone", "--quiet", "--depth", "1", "--", index, &s], None)?;
        }
        folder
    };
    let entry = folder.join(format!("{name}.toml"));
    let text = std::fs::read_to_string(&entry)
        .map_err(|_| format!("error: the registry has no package `{name}`"))?;
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == "git")
        .and_then(|(_, v)| {
            v.trim()
                .strip_prefix('"')?
                .strip_suffix('"')
                .map(String::from)
        })
        .ok_or(format!(
            "error: the registry's `{name}.toml` needs `git = \"https://...\"`"
        ))
}

// ------------------------------------------------------------------- files

fn read_manifest(dir: &Path) -> Result<Manifest, String> {
    let path = dir.join("twila.toml");
    let text = std::fs::read_to_string(&path).map_err(|_| {
        format!(
            "error: `{}` isn't a Twila package: it has no twila.toml",
            dir.display()
        )
    })?;
    let m = parse_manifest(&text);
    if let Some(e) = m.errors.first() {
        return Err(format!("error: {}: {e}", path.display()));
    }
    Ok(m)
}

fn package_version(name: &str, dir: &Path) -> Result<Version, String> {
    let m = read_manifest(dir)?;
    match m.package {
        Some((n, v)) if n == name => Ok(v),
        Some((n, _)) => Err(format!(
            "error: that repository's package is called `{n}`, not `{name}`"
        )),
        None => Err(format!(
            "error: `{name}` isn't a Twila package: its twila.toml needs `[package] name` and `version`"
        )),
    }
}

fn read_lock(dir: &Path) -> Vec<Locked> {
    std::fs::read_to_string(dir.join(LOCK))
        .ok()
        .and_then(|t| parse_lock(&t).ok())
        .unwrap_or_default()
}

/// twila.lock, with path packages written from the app's folder.
fn write_lock_file(dir: &Path, chosen: &[Locked]) -> Result<(), String> {
    let all: Vec<Locked> = chosen
        .iter()
        .map(|c| {
            let mut c = c.clone();
            if let Some(p) = c.path() {
                c.source = format!("path+{}", relative(dir, Path::new(p)));
            }
            c
        })
        .collect();
    let path = dir.join(LOCK);
    if all.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    std::fs::write(&path, write_lock(&all))
        .map_err(|e| format!("error: can't write `{}`: {e}", path.display()))
}

/// `to` from `from`'s point of view, `/`-separated.
fn relative(from: &Path, to: &Path) -> String {
    let abs =
        |p: &Path| std::path::absolute(p).map_or(p.to_path_buf(), |a| packages::normalize(&a));
    let (a, b) = (abs(from), abs(to));
    let ac: Vec<_> = a.components().collect();
    let bc: Vec<_> = b.components().collect();
    let same = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    let mut out: Vec<String> = vec!["..".into(); ac.len() - same];
    out.extend(
        bc[same..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    if out.is_empty() {
        ".".into()
    } else {
        out.join("/")
    }
}

/// What else changed: packages added or moved along with `name`.
fn summary(chosen: &[Locked], before: &[Locked], name: &str) -> String {
    let mut out = String::new();
    for c in chosen.iter().filter(|c| c.name != name) {
        match before.iter().find(|b| b.name == c.name) {
            None => out.push_str(&format!("\n  with {} {}", c.name, c.version)),
            Some(b) if b.version != c.version => {
                out.push_str(&format!("\n  {} {} -> {}", c.name, b.version, c.version))
            }
            _ => {}
        }
    }
    out
}

/// twila.toml's text with `dep`'s line in `[dependencies]`, replacing one
/// for the same name, adding the table if there isn't one.
pub fn set_dep(text: &str, dep: &Dep) -> String {
    let line = dep.toml();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let Some(start) = lines.iter().position(|l| l.trim() == "[dependencies]") else {
        let mut out = text.trim_end().to_string();
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&format!("[dependencies]\n{line}\n"));
        return out;
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |i| start + 1 + i);
    let key = |l: &str| l.split('=').next().map(|k| k.trim().to_string());
    if let Some(i) = (start + 1..end).find(|&i| key(&lines[i]).as_deref() == Some(&dep.name)) {
        lines[i] = line;
    } else {
        // After the table's last line, before blank lines and the next table.
        let mut at = end;
        while at > start + 1 && lines[at - 1].trim().is_empty() {
            at -= 1;
        }
        lines.insert(at, line);
    }
    lines.join("\n") + "\n"
}

/// twila.toml's text without `name` in `[dependencies]`; `None` if it isn't there.
pub fn remove_dep(text: &str, name: &str) -> Option<String> {
    let mut section = String::new();
    let mut found = false;
    let mut out = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            section = t.to_string();
        } else if section == "[dependencies]" && l.split('=').next().map(str::trim) == Some(name) {
            found = true;
            continue;
        }
        out.push(l);
    }
    found.then(|| out.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temporary folder, removed afterwards.
    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Temp {
            let p = std::env::temp_dir().join(format!("twila-pkg-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Temp(std::fs::canonicalize(&p).unwrap())
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    /// A git repository with a package `name` tagged at each version, its
    /// `lib.twl` saying which version it is; `deps` goes in every
    /// version's twila.toml.
    fn repo(root: &Path, name: &str, versions: &[&str], deps: &str) -> String {
        let dir = root.join(format!("{name}-repo"));
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "--quiet"]);
        for v in versions {
            write(
                &dir.join("twila.toml"),
                &format!(
                    "[package]\nname = \"{name}\"\nversion = \"{v}\"\n\n[dependencies]\n{deps}"
                ),
            );
            write(
                &dir.join("lib.twl"),
                &format!(
                    "pub fn {}Version() -> String {{\n  \"{v}\"\n}}\n",
                    name.replace('-', "")
                ),
            );
            write(&dir.join("native/ios/Glow.swift"), "// GlowNative\n");
            sh(&dir, &["add", "."]);
            sh(&dir, &["commit", "--quiet", "-m", v]);
            sh(&dir, &["tag", &format!("v{v}")]);
        }
        dir.to_string_lossy().into_owned()
    }

    fn app(dir: &Path, uses: &str) {
        write(&dir.join("twila.toml"), "[app]\nname = \"Demo\"\n");
        write(
            &dir.join("app.twl"),
            &format!("{uses}\n\napp Demo {{\n  view {{\n    Text(\"hi\")\n  }}\n}}\n"),
        );
    }

    fn errors(entry: &Path) -> Vec<String> {
        let c = twila_types::check_files(&[entry.to_path_buf()]);
        c.user_files()
            .flat_map(|(id, f)| {
                c.diagnostics(id)
                    .into_iter()
                    .map(|d| format!("{}: {} {}", f.path.display(), d.code, d.message))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// A package in a folder: `twila add --path`, then the app imports it
    /// by name and the checker finds it; `twila remove` takes it away.
    #[test]
    fn a_path_package() {
        let t = Temp::new("path");
        let app_dir = t.0.join("app");
        app(
            &app_dir,
            "use \"shared\" { greet }\nlet hello = greet(\"Ama\")",
        );
        write(
            &t.0.join("shared/twila.toml"),
            "[package]\nname = \"shared\"\nversion = \"0.1.0\"\n",
        );
        write(
            &t.0.join("shared/lib.twl"),
            "use \"./words\" { hi }\n\npub fn greet(name: String) -> String {\n  \"{hi()} {name}\"\n}\n",
        );
        write(
            &t.0.join("shared/words.twl"),
            "pub fn hi() -> String {\n  \"Hello\"\n}\n",
        );
        let entry = app_dir.join("app.twl");
        // Not a package yet: a missing file, with a hint.
        let before = errors(&entry);
        assert!(before[0].contains("E0602"), "{before:?}");
        // In twila.toml but not installed: E0232.
        write(
            &app_dir.join("twila.toml"),
            "[app]\nname = \"Demo\"\n\n[dependencies]\nshared = { path = \"../shared\" }\n",
        );
        let e = errors(&entry);
        assert!(e.iter().any(|e| e.contains("E0232")), "{e:?}");
        std::fs::write(app_dir.join("twila.toml"), "[app]\nname = \"Demo\"\n").unwrap();

        let dep = parse_add(&["shared", "--path", "../shared"]).unwrap();
        let msg = add_in(&app_dir, dep).unwrap();
        assert!(msg.contains("Added shared 0.1.0"), "{msg}");
        let toml = std::fs::read_to_string(app_dir.join("twila.toml")).unwrap();
        assert!(
            toml.ends_with("[dependencies]\nshared = { path = \"../shared\" }\n"),
            "{toml}"
        );
        let lock = std::fs::read_to_string(app_dir.join(LOCK)).unwrap();
        assert!(lock.contains("source = \"path+../shared\""), "{lock}");
        assert_eq!(errors(&entry), Vec::<String>::new());

        // `use shared` is E0231, with the names the package offers.
        std::fs::write(
            &entry,
            "use shared\n\napp Demo {\n  view {\n    Text(\"hi\")\n  }\n}\n",
        )
        .unwrap();
        let e = errors(&entry);
        assert!(e.iter().any(|e| e.contains("E0231")), "{e:?}");

        remove_in(&app_dir, "shared").unwrap();
        assert!(!app_dir.join(LOCK).exists());
        let e = remove_in(&app_dir, "shard").unwrap_err();
        assert!(e.contains("no package `shard`"), "{e}");
    }

    /// Git packages: the newest tag that fits, a pinned tag, a package
    /// that uses another, the lock kept, and a conflict explained.
    #[test]
    fn git_packages() {
        let t = Temp::new("git");
        // The cache goes in the temp folder; no other test uses one.
        let cache = t.0.join("cache");
        packages::set_cache_root(&cache);
        let spark = repo(&t.0, "spark", &["1.0.0", "1.4.0", "2.1.0"], "");
        let charts = repo(
            &t.0,
            "charts",
            &["1.0.0", "1.2.0"],
            &format!("spark = {{ git = \"{spark}\", version = \"^1.0\" }}\n"),
        );
        let app_dir = t.0.join("app");
        app(
            &app_dir,
            "use \"charts\" { chartsVersion }\nuse \"spark\" { sparkVersion }\nlet v = chartsVersion()",
        );
        let msg = add_in(&app_dir, parse_add(&["charts", "--git", &charts]).unwrap()).unwrap();
        assert!(msg.contains("Added charts 1.2.0"), "{msg}");
        assert!(msg.contains("with spark 1.4.0"), "{msg}");
        let toml = std::fs::read_to_string(app_dir.join("twila.toml")).unwrap();
        assert!(
            toml.contains(&format!(
                "charts = {{ git = \"{charts}\", version = \"^1.2.0\" }}"
            )),
            "{toml}"
        );
        let lock = parse_lock(&std::fs::read_to_string(app_dir.join(LOCK)).unwrap()).unwrap();
        assert_eq!(lock.len(), 2);
        assert_eq!(lock[0].deps, vec!["spark".to_string()]);
        let entry = app_dir.join("app.twl");
        // The app uses spark too, through charts: the checker finds both.
        assert_eq!(errors(&entry), Vec::<String>::new());
        // Their native code goes into builds.
        let ios = crate::bindings::package_native_dirs(&entry, "ios");
        assert_eq!(ios.len(), 2, "{ios:?}");

        // The app asks for spark 2: charts wants 1.x. A conflict, with
        // the way out.
        let e = add_in(&app_dir, parse_add(&["spark@^2", "--git", &spark]).unwrap()).unwrap_err();
        assert!(e.contains("E0233"), "{e}");
        assert!(e.contains("your app wants spark ^2"), "{e}");
        assert!(e.contains("charts 1.2.0 wants spark ^1.0"), "{e}");
        assert!(e.contains("twila add spark@^1.4.0"), "{e}");
        // twila.toml and the lock didn't change.
        assert_eq!(
            std::fs::read_to_string(app_dir.join("twila.toml")).unwrap(),
            toml
        );

        // A pinned tag; the lock keeps charts as it was.
        add_in(
            &app_dir,
            parse_add(&["spark", "--git", &spark, "--tag", "v1.0.0"]).unwrap(),
        )
        .unwrap();
        let lock = parse_lock(&std::fs::read_to_string(app_dir.join(LOCK)).unwrap()).unwrap();
        let s = lock.iter().find(|l| l.name == "spark").unwrap();
        assert_eq!(s.version, Version::new(1, 0, 0));

        // A fresh clone has the lock but not the cache: `ensure` fetches.
        std::fs::remove_dir_all(cache.join("packages")).unwrap();
        ensure(&entry).unwrap();
        assert_eq!(errors(&entry), Vec::<String>::new());

        // `twila add <url>`: the package names itself.
        let other = t.0.join("other");
        app(&other, "");
        let url = format!("file://{spark}");
        let msg = add_in(&other, parse_add(&[&url]).unwrap()).unwrap();
        assert!(msg.contains("Added spark 2.1.0"), "{msg}");

        // A registry index: a folder (or git repo) of `<name>.toml`.
        let index = t.0.join("index");
        write(&index.join("spark.toml"), &format!("git = \"{spark}\"\n"));
        let reg = t.0.join("reg");
        app(&reg, "");
        std::fs::write(
            reg.join("twila.toml"),
            format!(
                "[app]\nname = \"Demo\"\n\n[registry]\nindex = \"{}\"\n",
                index.display()
            ),
        )
        .unwrap();
        let msg = add_in(&reg, parse_add(&["spark@~1.0"]).unwrap()).unwrap();
        assert!(msg.contains("Added spark 1.0.0"), "{msg}");
        let toml = std::fs::read_to_string(reg.join("twila.toml")).unwrap();
        assert!(toml.contains("spark = \"~1.0\""), "{toml}");
    }

    #[test]
    fn edits_the_dependencies_table() {
        let dep = parse_add(&["charts@^1.2", "--git", "https://x/c"]).unwrap();
        let t = set_dep("[app]\nname = \"A\"\n", &dep);
        assert_eq!(
            t,
            "[app]\nname = \"A\"\n\n[dependencies]\ncharts = { git = \"https://x/c\", version = \"^1.2\" }\n"
        );
        let t2 = set_dep(
            &format!("{t}\n[env]\na = 1\n"),
            &parse_add(&["b", "--path", "../b"]).unwrap(),
        );
        assert!(
            t2.contains("version = \"^1.2\" }\nb = { path = \"../b\" }\n\n[env]"),
            "{t2}"
        );
        let t3 = remove_dep(&t2, "charts").unwrap();
        assert!(!t3.contains("charts"));
        assert!(remove_dep(&t3, "charts").is_none());
        assert!(parse_add(&["Charts"]).is_err());
        assert!(parse_add(&["c", "--tag", "v1"]).is_err());
    }
}
