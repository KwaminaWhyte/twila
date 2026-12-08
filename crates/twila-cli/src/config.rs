//! `twila.toml` beside the app's `.twl` file: what release builds call the
//! app and show on the home screen.
//!
//! ```toml
//! [app]
//! name = "Todos"              # under the icon (default: the `app`'s name)
//! id = "com.example.todos"    # bundle / application id
//! version = "1.2.0"           # what the stores show (default 1.0.0)
//! icon = "icon.png"           # square PNG, 1024 x 1024: home screen and splash
//! background = "#0E5A43"     # the splash screen's colour, behind Android's adaptive icon
//! logo = "logo.png"           # optional: a transparent mark for the splash and adaptive icon
//! scheme = "todos"            # links like todos://list/3 open the app
//! domains = ["todos.example"] # and https://todos.example/... (universal / app links)
//!
//! [ios]
//! team = "ABCDE12345"         # the Apple Developer team that signs it (else --team, TWILA_TEAM)
//!
//! [android]
//! compose = true              # native views in native/android use Jetpack Compose
//! keystore = "~/.twila-keys/todos/upload.jks"   # the upload key: signs release builds
//! keyAlias = "upload"         # the key's name in it (default: upload)
//!
//! [permissions]               # why the app asks; the phone shows it (ADR-025)
//! camera = "To scan a QR code to pay"
//! [maps]
//! style = "https://tiles.example/style.json"   # Android's and the preview's map tiles
//! [push]                      # `on push`, `on pushToken` (ADR-034)
//! android = "google-services.json"   # FCM's config for the app, from Firebase
//! [background]                # `on backgroundRefresh` (ADR-034)
//! refresh = 30                # minutes at least between refreshes (15 or more)
//! location = true             # `on location` goes on with the app behind (ADR-037)
//! ```
//!
//! Only this much TOML is read: `[sections]`, `key = "text"`, `key = true`,
//! a list of texts (`["a", "b"]`) and comments.

use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq)]
pub struct AppConfig {
    pub name: Option<String>,
    pub id: Option<String>,
    pub version: Option<String>,
    /// Resolved against the file's folder.
    pub icon: Option<PathBuf>,
    /// `background = "#0E5A43"`: the splash screen's colour, and what
    /// Android's adaptive icon sits on. White when not given.
    pub background: Option<String>,
    /// `logo = "logo.png"`: a square PNG with a transparent background,
    /// shown on the splash screen and as Android's adaptive icon in place
    /// of the icon. Resolved against the file's folder.
    pub logo: Option<PathBuf>,
    /// `[android] compose`: build Jetpack Compose in (ADR-017).
    pub compose: bool,
    /// `[android] keystore`: the upload key that signs release builds for
    /// Google Play, kept outside the project (`~` is the home folder). Its
    /// password never goes in twila.toml: see `twila build android --help`.
    pub keystore: Option<PathBuf>,
    /// `[android] keyAlias`: the key's name in the keystore (`upload`).
    pub key_alias: Option<String>,
    /// `[ios] team`: the Apple Developer team that signs iPhone builds.
    pub team: Option<String>,
    /// Links with this scheme (`ridge://card/9967`) open the app.
    pub scheme: Option<String>,
    /// Web links on these domains open the app: universal links on iOS,
    /// app links on Android.
    pub domains: Vec<String>,
    /// `"portrait"` or `"landscape"` keeps a phone that way; `None` (or
    /// `"any"`) turns with it. Tablets always turn.
    pub orientation: Option<String>,
    /// `tablets = true`: an iOS build for iPad too (the App Store then
    /// wants iPad screenshots). Android apps run on tablets anyway.
    pub tablets: bool,
    /// `[permissions]`: each permission the app asks for, and why (what
    /// the phone shows when it asks), in the order written.
    pub permissions: Vec<(String, String)>,
    /// `[maps] style`: the MapLibre style a `Map` draws with on Android and
    /// in the web preview (iOS draws Apple's maps). None: OpenFreeMap's.
    pub map_style: Option<String>,
    /// `[push] android`: the app's google-services.json, which Firebase
    /// Cloud Messaging needs on Android. Resolved against the file's folder.
    pub push_android: Option<PathBuf>,
    /// `[background] refresh`: the least minutes between background
    /// refreshes (30 when not given).
    pub refresh_minutes: Option<u32>,
    /// `[background] location = true`: `on location` goes on hearing the
    /// phone while the app is behind (ADR-037).
    pub background_location: bool,
}

/// The map style a `Map` uses without `[maps] style`: OpenFreeMap's, free
/// and without a key (ADR-021).
pub const DEFAULT_MAP_STYLE: &str = "https://tiles.openfreemap.org/styles/liberty";

impl AppConfig {
    /// The splash screen's colour: `background`, or white.
    pub fn background(&self) -> &str {
        self.background.as_deref().unwrap_or("#FFFFFF")
    }

    /// What the splash screen shows in its middle, and Android's adaptive
    /// icon draws on `background`: the `logo`, else the icon. None without
    /// an icon: then the app keeps the platform's plain launch screen.
    pub fn mark(&self) -> Option<Mark> {
        self.icon.as_ref()?;
        Some(match &self.logo {
            Some(l) => Mark {
                path: l.clone(),
                logo: true,
            },
            None => Mark {
                path: self.icon.clone()?,
                logo: false,
            },
        })
    }

    /// The map style to draw with: `[maps] style`, or OpenFreeMap's.
    pub fn map_style(&self) -> &str {
        self.map_style.as_deref().unwrap_or(DEFAULT_MAP_STYLE)
    }
}

const KEYS: &str =
    "name, id, version, icon, background, logo, scheme, domains, orientation and tablets";

/// A path from twila.toml: `~/...` is in the home folder, a relative one
/// is from the project folder.
pub fn home_path(v: &str, dir: &Path) -> PathBuf {
    match (v.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => dir.join(v),
    }
}

/// The `[app]` table of the `twila.toml` beside `app`, if there is one.
pub fn load(app: &Path) -> Result<AppConfig, String> {
    let dir = twila_types::project_dir(app);
    let path = dir.join("twila.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(AppConfig::default());
    };
    parse(&text, dir).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn parse(text: &str, dir: &Path) -> Result<AppConfig, String> {
    let mut c = AppConfig::default();
    let mut section = String::new();
    for (n, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        let at = n + 1;
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[') {
            let Some(name) = s.strip_suffix(']') else {
                return Err(format!("line {at}: a section is written `[app]`"));
            };
            section = name.trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {at}: write `key = \"value\"`"));
        };
        let key = key.trim();
        let value = value.trim();
        if section == "ios" {
            match key {
                "team" => {
                    let t = value.trim_matches('"');
                    if !(value.len() == 12 && value.starts_with('"') && value.ends_with('"'))
                        || !t
                            .chars()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                    {
                        return Err(format!(
                            "line {at}: `team` is a 10-character Apple team ID in quotes, like `team = \"ABCDE12345\"` (Xcode > Settings > Accounts shows it)"
                        ));
                    }
                    c.team = Some(t.to_string());
                }
                _ => {
                    return Err(format!("line {at}: `[ios]` has no `{key}`: it takes team"));
                }
            }
            continue;
        }
        if section == "android" {
            match (key, value) {
                ("compose", "true" | "false") => c.compose = value == "true",
                ("compose", _) => {
                    return Err(format!(
                        "line {at}: write `compose = true` or `compose = false`"
                    ));
                }
                ("keystore" | "keyAlias", _) => {
                    let Some(v) = value
                        .strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                        .filter(|v| !v.trim().is_empty() && !v.contains('"'))
                    else {
                        return Err(format!(
                            "line {at}: `{key}` needs text in quotes, like `keystore = \"~/.twila-keys/app/upload.jks\"`"
                        ));
                    };
                    if key == "keyAlias" {
                        c.key_alias = Some(v.to_string());
                    } else {
                        c.keystore = Some(home_path(v, dir));
                    }
                }
                _ => {
                    return Err(format!(
                        "line {at}: `[android]` has no `{key}`: it takes compose, keystore and keyAlias"
                    ));
                }
            }
            continue;
        }
        if section == "permissions" {
            let kinds = twila_runtime::standin::PERMISSIONS;
            if !kinds.contains(&key) {
                return Err(format!(
                    "line {at}: `{key}` isn't a permission: use {}",
                    kinds.join(", ")
                ));
            }
            let Some(why) = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.contains('"') && !v.trim().is_empty())
            else {
                return Err(format!(
                    "line {at}: say why the app asks, in quotes: `{key} = \"To scan a QR code to pay\"`"
                ));
            };
            c.permissions.retain(|p| p.0 != key);
            c.permissions.push((key.to_string(), why.to_string()));
            continue;
        }
        if section == "maps" {
            let style = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.contains(['"', ' ', '<', '>']));
            match (key, style) {
                ("style", Some(v)) if v.starts_with("https://") => {
                    c.map_style = Some(v.to_string())
                }
                ("style", _) => {
                    return Err(format!(
                        "line {at}: `style` is a MapLibre style's https address, like `style = \"https://tiles.openfreemap.org/styles/liberty\"`"
                    ));
                }
                _ => {
                    return Err(format!(
                        "line {at}: `[maps]` has no `{key}`: it takes style"
                    ));
                }
            }
            continue;
        }
        if section == "push" {
            let file = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.is_empty() && !v.contains('"'));
            match (key, file) {
                ("android", Some(f)) => c.push_android = Some(dir.join(f)),
                ("android", None) => {
                    return Err(format!(
                        "line {at}: `android` names the app's FCM config: `android = \"google-services.json\"`"
                    ));
                }
                _ => {
                    return Err(format!(
                        "line {at}: `[push]` has no `{key}`: it takes android (iOS needs nothing here)"
                    ));
                }
            }
            continue;
        }
        if section == "background" {
            match (key, value.parse::<u32>()) {
                ("refresh", Ok(m)) if m >= 15 => c.refresh_minutes = Some(m),
                ("refresh", _) => {
                    return Err(format!(
                        "line {at}: `refresh` is minutes, 15 or more (Android's least): `refresh = 30`"
                    ));
                }
                ("location", _) if matches!(value, "true" | "false") => {
                    c.background_location = value == "true";
                }
                ("location", _) => {
                    return Err(format!(
                        "line {at}: write `location = true` or `location = false`"
                    ));
                }
                _ => {
                    return Err(format!(
                        "line {at}: `[background]` has no `{key}`: it takes refresh and location"
                    ));
                }
            }
            continue;
        }
        if section != "app" {
            // Other tables (packages) are for later phases.
            continue;
        }
        if key == "tablets" {
            c.tablets = match value {
                "true" => true,
                "false" => false,
                _ => {
                    return Err(format!(
                        "line {at}: write `tablets = true` or `tablets = false`"
                    ));
                }
            };
            continue;
        }
        if key == "domains" {
            let list = value
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']'))
                .ok_or_else(|| {
                    format!("line {at}: `domains` is a list, like `domains = [\"example.com\"]`")
                })?;
            for d in list.split(',').map(str::trim).filter(|d| !d.is_empty()) {
                let d = d
                    .strip_prefix('"')
                    .and_then(|d| d.strip_suffix('"'))
                    .filter(|d| !d.is_empty() && !d.contains(['"', '/', ':', ' ']))
                    .ok_or_else(|| {
                        format!("line {at}: write each domain in quotes, without `https://`: `\"example.com\"`")
                    })?;
                c.domains.push(d.to_string());
            }
            continue;
        }
        let Some(value) = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .filter(|v| !v.contains('"'))
        else {
            return Err(format!(
                "line {at}: `{key}` needs text in quotes, like `{key} = \"...\"`"
            ));
        };
        let value = value.to_string();
        match key {
            "name" => c.name = Some(value),
            "id" => c.id = Some(value),
            "version" => {
                let ok = !value.is_empty()
                    && value.split('.').count() <= 3
                    && value
                        .split('.')
                        .all(|p| !p.is_empty() && p.chars().all(|ch| ch.is_ascii_digit()));
                if !ok {
                    return Err(format!(
                        "line {at}: `{value}` isn't a version: use up to three numbers, like `1.2.0`"
                    ));
                }
                c.version = Some(value);
            }
            "icon" => c.icon = Some(dir.join(value)),
            "logo" => c.logo = Some(dir.join(value)),
            "background" => {
                let ok = value.len() == 7
                    && value.starts_with('#')
                    && value[1..].chars().all(|ch| ch.is_ascii_hexdigit());
                if !ok {
                    return Err(format!(
                        "line {at}: `background` is a colour like `background = \"#0E5A43\"`"
                    ));
                }
                c.background = Some(value.to_ascii_uppercase());
            }
            "orientation" => match value.as_str() {
                "any" => c.orientation = None,
                "portrait" | "landscape" => c.orientation = Some(value),
                _ => {
                    return Err(format!(
                        "line {at}: `orientation` is \"any\", \"portrait\" or \"landscape\""
                    ));
                }
            },
            "scheme" => {
                // RFC 3986: a letter, then letters, digits, `+`, `-` or `.`.
                let ok = value
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
                    && value
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || "+-.".contains(ch));
                if !ok || matches!(value.as_str(), "http" | "https") {
                    return Err(format!(
                        "line {at}: `{value}` can't be a link scheme: use letters, like `scheme = \"ridge\"` (and `domains` for web links)"
                    ));
                }
                c.scheme = Some(value.to_ascii_lowercase());
            }
            _ => {
                return Err(format!(
                    "line {at}: `[app]` has no `{key}`: it takes {KEYS}"
                ));
            }
        }
    }
    Ok(c)
}

/// The line without a `#` comment (outside quotes).
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

/// An icon PNG's width, height and whether it has transparency, from its
/// header.
pub fn png_info(path: &Path) -> Result<(u32, u32, bool), String> {
    let bytes =
        std::fs::read(path).map_err(|_| format!("the icon `{}` doesn't exist", path.display()))?;
    if bytes.len() < 26 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return Err(format!("the icon `{}` isn't a PNG", path.display()));
    }
    let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    // Colour types 4 and 6 carry alpha; a `tRNS` chunk adds it to others.
    let alpha = matches!(bytes[25], 4 | 6) || bytes.windows(4).any(|w| w == b"tRNS");
    Ok((be(16), be(20), alpha))
}

/// Check the icon: a square PNG, 1024 x 1024 (the size the App Store asks
/// for, from which every other size is made).
pub fn check_icon(path: &Path) -> Result<bool, String> {
    let (w, h, alpha) = png_info(path)?;
    if (w, h) != (1024, 1024) {
        return Err(format!(
            "the icon `{}` is {w} x {h}: it needs to be 1024 x 1024",
            path.display()
        ));
    }
    Ok(alpha)
}

/// The image a splash screen and adaptive icon are made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub path: PathBuf,
    /// A `logo` (transparent, drawn smaller), not the full-bleed icon.
    pub logo: bool,
}

/// Check the logo: a square PNG at least 432 x 432 (Android's adaptive
/// icon at its largest).
pub fn check_logo(path: &Path) -> Result<(), String> {
    let (w, h, _) = png_info(path).map_err(|e| e.replace("the icon", "the logo"))?;
    if w != h || w < 432 {
        return Err(format!(
            "the logo `{}` is {w} x {h}: it needs to be square, at least 432 x 432 (1024 x 1024 is best)",
            path.display()
        ));
    }
    Ok(())
}

/// `#0E5A43` as red, green and blue from 0 to 1.
pub fn rgb(hex: &str) -> (f64, f64, f64) {
    let c = |i: usize| {
        hex.get(i..i + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .map_or(1.0, |v| f64::from(v) / 255.0)
    };
    (c(1), c(3), c(5))
}

/// Make a `size` x `size` copy of `from` at `to` with `sips` (macOS).
pub fn resize(from: &Path, to: &Path, size: u32) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("can't create `{}`: {e}", dir.display()))?;
    }
    let out = std::process::Command::new("sips")
        .args(["-z", &size.to_string(), &size.to_string()])
        .arg(from)
        .arg("--out")
        .arg(to)
        .output()
        .map_err(|_| "resizing the icon needs `sips`, which comes with macOS".to_string())?;
    if !out.status.success() {
        return Err(format!(
            "couldn't resize the icon: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_app_table() {
        let c = parse(
            "# my app\n[app]\nname = \"Todos #1\" # shown\nid = \"com.example.todos\"\nversion = \"1.2.0\"\nicon = \"art/icon.png\"\n\n[packages]\ncharts = \"1.0\"\n",
            Path::new("/p"),
        )
        .unwrap();
        assert_eq!(c.name.as_deref(), Some("Todos #1"));
        assert_eq!(c.id.as_deref(), Some("com.example.todos"));
        assert_eq!(c.version.as_deref(), Some("1.2.0"));
        assert_eq!(c.icon, Some(PathBuf::from("/p/art/icon.png")));
    }

    #[test]
    fn says_what_is_wrong() {
        let e = |t: &str| parse(t, Path::new(".")).unwrap_err();
        assert!(
            e("[app]\ncolour = \"red\"")
                .contains("has no `colour`: it takes name, id, version, icon, background, logo, scheme, domains, orientation and tablets")
        );
        assert!(e("[app]\nname = Todos").contains("needs text in quotes"));
        assert_eq!(
            parse("[ios]\nteam = \"56AK5T534Z\"", Path::new("."))
                .unwrap()
                .team
                .as_deref(),
            Some("56AK5T534Z")
        );
        assert!(e("[ios]\nteam = \"abc\"").contains("10-character Apple team ID"));
        assert!(e("[ios]\nsigner = \"x\"").contains("`[ios]` has no `signer`"));
        assert!(e("[app]\nversion = \"1.x\"").contains("isn't a version"));
        assert!(e("[app\n").contains("line 1"));
    }

    #[test]
    fn orientation_keeps_a_phone_one_way() {
        let p = |t: &str| parse(t, Path::new("."));
        assert_eq!(
            p("[app]\norientation = \"portrait\"")
                .unwrap()
                .orientation
                .as_deref(),
            Some("portrait")
        );
        assert_eq!(p("[app]\norientation = \"any\"").unwrap().orientation, None);
        assert!(p("[app]\ntablets = true").unwrap().tablets);
        assert!(
            p("[app]\ntablets = yes")
                .unwrap_err()
                .contains("tablets = true")
        );
        assert!(
            p("[app]\norientation = \"sideways\"")
                .unwrap_err()
                .contains("is \"any\", \"portrait\" or \"landscape\"")
        );
    }

    #[test]
    fn reads_push_and_background() {
        let c = parse(
            "[push]\nandroid = \"google-services.json\"\n[background]\nrefresh = 45\n",
            Path::new("/apps/pay"),
        )
        .unwrap();
        assert_eq!(
            c.push_android,
            Some(PathBuf::from("/apps/pay/google-services.json"))
        );
        assert_eq!(c.refresh_minutes, Some(45));
        assert!(!c.background_location);
        let c = parse("[background]\nlocation = true\n", Path::new(".")).unwrap();
        assert!(c.background_location);
        let e = parse("[background]\nlocation = 1", Path::new(".")).unwrap_err();
        assert!(e.contains("location = true"), "{e}");
        let e = parse("[background]\nrefresh = 5", Path::new(".")).unwrap_err();
        assert!(e.contains("15 or more"), "{e}");
        let e = parse("[push]\nios = \"x\"", Path::new(".")).unwrap_err();
        assert!(e.contains("takes android"), "{e}");
    }

    #[test]
    fn reads_compose() {
        let c = parse(
            "[app]\nname = \"Pay\"\n[android]\ncompose = true\n",
            Path::new("."),
        )
        .unwrap();
        assert!(c.compose);
        let e = parse("[android]\ncompose = \"yes\"", Path::new(".")).unwrap_err();
        assert!(e.contains("compose = true"), "{e}");
        let e = parse("[android]\nkotlin = true", Path::new(".")).unwrap_err();
        assert!(e.contains("has no `kotlin`"), "{e}");
    }

    #[test]
    fn reads_the_upload_key() {
        let c = parse(
            "[android]\nkeystore = \"keys/upload.jks\"\nkeyAlias = \"upload\"\n",
            Path::new("/p"),
        )
        .unwrap();
        assert_eq!(c.keystore, Some(PathBuf::from("/p/keys/upload.jks")));
        assert_eq!(c.key_alias.as_deref(), Some("upload"));
        let c = parse(
            "[android]\nkeystore = \"~/.twila-keys/a/upload.jks\"\n",
            Path::new("/p"),
        )
        .unwrap();
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(c.keystore, Some(home.join(".twila-keys/a/upload.jks")));
        let e = parse("[android]\nkeystore = upload.jks", Path::new(".")).unwrap_err();
        assert!(e.contains("needs text in quotes"), "{e}");
    }

    #[test]
    fn reads_links() {
        let c = parse(
            "[app]\nscheme = \"Ridge\"\ndomains = [\"ridge.example\", \"www.ridge.example\"]\n",
            Path::new("."),
        )
        .unwrap();
        assert_eq!(c.scheme.as_deref(), Some("ridge"));
        assert_eq!(c.domains, ["ridge.example", "www.ridge.example"]);
        let e = |t: &str| parse(t, Path::new(".")).unwrap_err();
        assert!(e("[app]\nscheme = \"https\"").contains("can't be a link scheme"));
        assert!(e("[app]\nscheme = \"9x\"").contains("can't be a link scheme"));
        assert!(e("[app]\ndomains = \"a.com\"").contains("is a list"));
        assert!(e("[app]\ndomains = [\"https://a.com\"]").contains("without `https://`"));
    }

    #[test]
    fn reads_permissions() {
        let c = parse(
            "[permissions]\ncamera = \"To scan a QR code to pay\" # shown\ncontacts = \"To pick who to pay\"\n",
            Path::new("."),
        )
        .unwrap();
        assert_eq!(
            c.permissions,
            [
                ("camera".to_string(), "To scan a QR code to pay".to_string()),
                ("contacts".to_string(), "To pick who to pay".to_string())
            ]
        );
        let e = |t: &str| parse(t, Path::new(".")).unwrap_err();
        assert!(e("[permissions]\nbluetooth = \"x\"").contains("isn't a permission"));
        assert!(e("[permissions]\ncamera = true").contains("say why"));
        assert!(e("[permissions]\ncamera = \"\"").contains("say why"));
    }

    #[test]
    fn reads_the_map_style() {
        let p = |t: &str| parse(t, Path::new("."));
        assert_eq!(
            p("").unwrap().map_style(),
            "https://tiles.openfreemap.org/styles/liberty"
        );
        let c = p("[maps]\nstyle = \"https://tiles.example/style.json\"\n").unwrap();
        assert_eq!(c.map_style(), "https://tiles.example/style.json");
        assert!(
            p("[maps]\nstyle = \"http://tiles.example/s.json\"")
                .unwrap_err()
                .contains("https address")
        );
        assert!(
            p("[maps]\nkey = \"abc\"")
                .unwrap_err()
                .contains("has no `key`")
        );
    }

    #[test]
    fn reads_the_splash() {
        let c = parse(
            "[app]\nicon = \"icon.png\"\nbackground = \"#0e5a43\"\n",
            Path::new("/p"),
        )
        .unwrap();
        assert_eq!(c.background(), "#0E5A43");
        assert_eq!(
            c.mark(),
            Some(Mark {
                path: PathBuf::from("/p/icon.png"),
                logo: false
            })
        );
        let c = parse(
            "[app]\nicon = \"icon.png\"\nlogo = \"mark.png\"\n",
            Path::new("/p"),
        )
        .unwrap();
        assert_eq!(c.background(), "#FFFFFF");
        assert!(c.mark().unwrap().logo);
        assert_eq!(
            parse("[app]\nlogo = \"mark.png\"", Path::new("."))
                .unwrap()
                .mark(),
            None
        );
        assert!(
            parse("[app]\nbackground = \"green\"", Path::new("."))
                .unwrap_err()
                .contains("a colour like")
        );
        let (r, g, b) = rgb("#FF8000");
        assert_eq!((r, g), (1.0, 128.0 / 255.0));
        assert_eq!(b, 0.0);
    }

    #[test]
    fn png_header() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(1024u32.to_be_bytes());
        png.extend(1024u32.to_be_bytes());
        png.extend([8, 2, 0, 0, 0]);
        let path = std::env::temp_dir().join(format!("twila-icon-{}.png", std::process::id()));
        std::fs::write(&path, &png).unwrap();
        assert_eq!(png_info(&path).unwrap(), (1024, 1024, false));
        assert!(!check_icon(&path).unwrap());
        png[25] = 6;
        std::fs::write(&path, &png).unwrap();
        assert!(check_icon(&path).unwrap());
        let _ = std::fs::remove_file(&path);
    }
}
