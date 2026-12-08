//! Typed Swift and Kotlin for an app's `extern module`s and `extern
//! component`s (ADR-017), written by `kente build`. The app implements them
//! in `native/ios` and `native/android`:
//!
//! - `extern module Wallet` is a protocol (Swift) or interface (Kotlin)
//!   `WalletModule`; the app's `WalletNative` implements it, with a
//!   no-argument init. An `async` function takes a `reply` to call once.
//! - `extern component Stars` is `StarsComponent`, with typed `StarsProps`
//!   (its arguments, and a method per `fn(...)` parameter, its events). On
//!   iOS `StarsNative` is a SwiftUI view made `init(props:)`; on Android
//!   `StarsNative` makes a `View` (a `ComposeView` for Compose).
//!
//! `Int`, `Float`, `Bool`, `String` and `Duration` (seconds) are typed, also
//! in lists, maps and optionals; records, enums, money and dates arrive as
//! parsed JSON.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use kente_vm::mir::{NativeDef, Program, Shape};

/// The Kotlin package the generated code and the app's native code share.
pub const KOTLIN_PACKAGE: &str = "kente.app";

/// The app's own native declarations, by module or component, in order.
fn groups(p: &Program) -> Vec<(&str, bool, Vec<&NativeDef>)> {
    let mut out: Vec<(&str, bool, Vec<&NativeDef>)> = Vec::new();
    for n in p.natives.iter().filter(|n| !n.std) {
        match out.iter_mut().find(|g| g.0 == n.module) {
            Some(g) => g.2.push(n),
            None => out.push((&n.module, n.component, vec![n])),
        }
    }
    out
}

/// The app's native files for `platform` (`ios`, `android`) with extension
/// `ext`, checked to implement every declaration: `WalletNative` for
/// `extern module Wallet`.
pub fn native_files(
    app: &Path,
    p: &Program,
    platform: &str,
    ext: &str,
) -> Result<Vec<PathBuf>, String> {
    let dir = app
        .parent()
        .unwrap_or(Path::new("."))
        .join("native")
        .join(platform);
    // Absolute: Xcode resolves a project's file paths from its own folder.
    let dir = std::path::absolute(&dir).unwrap_or(dir);
    let mut files: Vec<PathBuf> = Vec::new();
    // The app's own, then each package's (ADR-035).
    for d in std::iter::once(dir.clone()).chain(package_native_dirs(app, platform)) {
        let mut found: Vec<PathBuf> = match std::fs::read_dir(&d) {
            Ok(d) => d
                .filter_map(|e| Some(e.ok()?.path()))
                .filter(|f| f.extension().is_some_and(|x| x == ext))
                .collect(),
            Err(_) => Vec::new(),
        };
        found.sort();
        files.extend(found);
    }
    // Builds copy them into one folder: two with one name would collide.
    let mut names = std::collections::HashSet::new();
    for f in &files {
        if !names.insert(f.file_name()) {
            return Err(format!(
                "two native files are called `{}`: rename one (the app's or a package's, in {})",
                f.file_name().unwrap_or_default().to_string_lossy(),
                f.parent().unwrap_or(Path::new("")).display()
            ));
        }
    }
    let text: String = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .collect();
    for (name, component, _) in groups(p) {
        let want = format!("{name}Native");
        if !text.contains(&want) {
            let what = if component {
                "extern component"
            } else {
                "extern module"
            };
            return Err(format!(
                "`{what} {name}` needs native code: add `{want}` in {} (see docs/02 §14)",
                dir.display()
            ));
        }
    }
    Ok(files)
}

/// The `native/<platform>` folders of the app's packages (kente.lock),
/// absolute, that exist.
pub fn package_native_dirs(app: &Path, platform: &str) -> Vec<PathBuf> {
    kente_types::packages_of(app)
        .dirs
        .values()
        .map(|d| d.join("native").join(platform))
        .filter(|d| d.is_dir())
        .map(|d| std::path::absolute(&d).unwrap_or(d))
        .collect()
}

// ---------------------------------------------------------------- Swift

const SWIFT_KEYWORDS: &[&str] = &[
    "class", "default", "func", "in", "init", "let", "protocol", "repeat", "return", "self",
    "struct", "switch", "var", "where", "while", "case", "do", "for", "if", "is", "as", "import",
];

fn swift_name(n: &str) -> String {
    if SWIFT_KEYWORDS.contains(&n) {
        format!("`{n}`")
    } else {
        n.to_string()
    }
}

/// The Swift type for a shape, if it's one Swift types directly.
fn swift_plain(s: &Shape) -> Option<String> {
    Some(match s {
        Shape::Int => "Int".into(),
        Shape::Float | Shape::Duration => "Double".into(),
        Shape::Bool => "Bool".into(),
        Shape::Str | Shape::Id => "String".into(),
        Shape::List(t) => format!("[{}]", swift_plain(t)?),
        Shape::Map(t) => format!("[String: {}]", swift_plain(t)?),
        _ => return None,
    })
}

fn swift_ty(s: &Shape) -> String {
    match s {
        Shape::Optional(t) => swift_plain(t).map_or("Any?".into(), |t| format!("{t}?")),
        s => swift_plain(s).unwrap_or_else(|| "Any?".into()),
    }
}

/// Read a JSON value `v` (an `Any?`) as shape `s`.
fn swift_read(v: &str, s: &Shape) -> String {
    match s {
        Shape::Optional(t) => match swift_plain(t) {
            Some(t) => format!("{v} as? {t}"),
            None => v.into(),
        },
        s => match (swift_plain(s), s) {
            (Some(t), Shape::Int) => format!("{v} as? {t} ?? 0"),
            (Some(t), Shape::Float | Shape::Duration) => format!("{v} as? {t} ?? 0"),
            (Some(t), Shape::Bool) => format!("{v} as? {t} ?? false"),
            (Some(t), Shape::Str | Shape::Id) => format!("{v} as? {t} ?? \"\""),
            (Some(t), Shape::List(_)) => format!("{v} as? {t} ?? []"),
            (Some(t), _) => format!("{v} as? {t} ?? [:]"),
            (None, _) => v.into(),
        },
    }
}

pub fn swift(p: &Program) -> String {
    let mut out = String::from(
        "// Generated by `kente build ios` from the app's `extern` declarations\n\
         // (ADR-017); rewritten on each build. The app implements them in native/ios.\n\
         import Combine\nimport SwiftUI\nimport UIKit\n",
    );
    let mut register = String::new();
    for (name, component, defs) in groups(p) {
        let var = format!("native{name}");
        if component {
            let Some(init) = defs.iter().find(|d| d.name == "init") else {
                continue;
            };
            let _ = write!(
                out,
                "\n/// `extern component {name}`: `struct {name}Native: {name}Component`,\n\
                 /// a SwiftUI view, in native/ios.\n\
                 protocol {name}Component: View {{\n    init(props: {name}Props)\n}}\n\n\
                 /// `{name}`'s arguments as they change, and its events.\n\
                 final class {name}Props: ObservableObject {{\n\
                 \x20   let raw: KenteProps\n\
                 \x20   init(_ raw: KenteProps) {{ self.raw = raw }}\n\
                 \x20   var objectWillChange: ObservableObjectPublisher {{ raw.objectWillChange }}\n"
            );
            for prm in &init.params {
                let n = swift_name(&prm.name);
                match &prm.event {
                    Some(args) => {
                        let ps: Vec<String> = args
                            .iter()
                            .enumerate()
                            .map(|(i, a)| format!("_ a{i}: {}", swift_ty(a)))
                            .collect();
                        let vals: Vec<String> = (0..args.len()).map(|i| format!("a{i}")).collect();
                        let _ = writeln!(
                            out,
                            "    func {n}({}) {{ raw.send({:?}, [{}]) }}",
                            ps.join(", "),
                            prm.name,
                            vals.join(", ")
                        );
                    }
                    None => {
                        let get = match &prm.shape {
                            Shape::Int => format!("raw.int({:?})", prm.name),
                            Shape::Float | Shape::Duration => format!("raw.double({:?})", prm.name),
                            Shape::Bool => format!("raw.bool({:?})", prm.name),
                            Shape::Str | Shape::Id => format!("raw.string({:?})", prm.name),
                            s => swift_read(&format!("raw.json({:?})", prm.name), s),
                        };
                        let _ = writeln!(out, "    var {n}: {} {{ {get} }}", swift_ty(&prm.shape));
                    }
                }
            }
            out.push_str("}\n");
            let _ = writeln!(
                register,
                "        KenteBridge.register(component: {name:?}, swiftUI: {{ {name}Native(props: {name}Props($0)) }})"
            );
            continue;
        }
        let _ = write!(
            out,
            "\n/// `extern module {name}`: `final class {name}Native: {name}Module` in native/ios.\n\
             protocol {name}Module {{\n    init()\n"
        );
        let _ = writeln!(register, "        let {var} = {name}Native()");
        for d in defs {
            let mut ps: Vec<String> = d
                .params
                .iter()
                .map(|a| format!("{}: {}", swift_name(&a.name), swift_ty(&a.shape)))
                .collect();
            let ret = d.ret.as_ref().map(swift_ty);
            if d.is_async {
                ps.push(format!(
                    "reply: @escaping ({}) -> Void",
                    ret.clone().unwrap_or_default()
                ));
            }
            let arrow = match (&ret, d.is_async) {
                (Some(r), false) => format!(" -> {r}"),
                _ => String::new(),
            };
            let _ = writeln!(
                out,
                "    func {}({}){arrow}",
                swift_name(&d.name),
                ps.join(", ")
            );
            let mut args: Vec<String> = d
                .params
                .iter()
                .map(|a| {
                    format!(
                        "{}: {}",
                        a.name,
                        swift_read(&format!("args[{:?}]", a.name), &a.shape)
                    )
                })
                .collect();
            let call =
                |args: &[String]| format!("{var}.{}({})", swift_name(&d.name), args.join(", "));
            let body = if d.is_async {
                args.push(if ret.is_some() {
                    "reply: { reply($0) }".into()
                } else {
                    "reply: { reply(nil) }".into()
                });
                format!("{}; return .later", call(&args))
            } else if ret.is_some() {
                format!(".now({})", call(&args))
            } else {
                format!("{}; return .now(nil)", call(&args))
            };
            let used = if d.params.is_empty() { "_" } else { "args" };
            let reply = if d.is_async { "reply" } else { "_" };
            let _ = writeln!(
                register,
                "        KenteBridge.register({name:?}, {:?}) {{ {used}, {reply} in {body} }}",
                d.name
            );
        }
        out.push_str("}\n");
    }
    let _ = write!(
        out,
        "\nenum KenteNatives {{\n    /// The app's native code, before the runtime starts.\n    static func register() {{\n{register}    }}\n}}\n"
    );
    out
}

// --------------------------------------------------------------- Kotlin

const KOTLIN_KEYWORDS: &[&str] = &[
    "as",
    "class",
    "fun",
    "in",
    "is",
    "object",
    "package",
    "return",
    "typealias",
    "val",
    "var",
    "when",
    "while",
    "interface",
    "null",
    "true",
    "false",
    "this",
    "throw",
    "try",
    "typeof",
];

fn kotlin_name(n: &str) -> String {
    if KOTLIN_KEYWORDS.contains(&n) {
        format!("`{n}`")
    } else {
        n.to_string()
    }
}

fn kotlin_plain(s: &Shape) -> Option<String> {
    Some(match s {
        Shape::Int => "Long".into(),
        Shape::Float | Shape::Duration => "Double".into(),
        Shape::Bool => "Boolean".into(),
        Shape::Str | Shape::Id => "String".into(),
        Shape::List(t) => format!("List<{}>", kotlin_plain(t)?),
        _ => return None,
    })
}

fn kotlin_ty(s: &Shape) -> String {
    match s {
        Shape::Optional(t) => kotlin_plain(t).map_or("Any?".into(), |t| format!("{t}?")),
        s => kotlin_plain(s).unwrap_or_else(|| "Any?".into()),
    }
}

/// An item of `KenteProps.list` (an `Any?`, numbers as Double) as shape `s`.
fn kotlin_item(s: &Shape) -> Option<&'static str> {
    Some(match s {
        Shape::Int => "(it as? Number)?.toLong() ?: 0L",
        Shape::Float | Shape::Duration => "(it as? Number)?.toDouble() ?: 0.0",
        Shape::Bool => "it as? Boolean ?: false",
        Shape::Str | Shape::Id => "it as? String ?: \"\"",
        _ => return None,
    })
}

/// Read argument `n` of JSONObject `o` as shape `s`.
fn kotlin_read(o: &str, n: &str, s: &Shape) -> String {
    let plain = |s: &Shape| match s {
        Shape::Int => Some(format!("{o}.optLong({n:?})")),
        Shape::Float | Shape::Duration => Some(format!("{o}.optDouble({n:?}, 0.0)")),
        Shape::Bool => Some(format!("{o}.optBoolean({n:?})")),
        Shape::Str | Shape::Id => Some(format!("{o}.optString({n:?})")),
        _ => None,
    };
    let list = |s: &Shape| {
        match s {
        Shape::List(t) => kotlin_item(t).map(|item| {
            format!(
                "({o}.optJSONArray({n:?})?.let {{ a -> List(a.length()) {{ a.opt(it) }} }} ?: emptyList()).map {{ {item} }}"
            )
        }),
        _ => None,
    }
    };
    match s {
        Shape::Optional(t) => match plain(t) {
            Some(r) => format!("(if ({o}.isNull({n:?})) null else {r})"),
            None => format!("{o}.opt({n:?})"),
        },
        s => plain(s)
            .or_else(|| list(s))
            .unwrap_or_else(|| format!("{o}.opt({n:?})")),
    }
}

pub fn kotlin(p: &Program) -> String {
    let mut out = format!(
        "// Generated by `kente build android` from the app's `extern` declarations\n\
         // (ADR-017); rewritten on each build. The app implements them in\n\
         // native/android, in package {KOTLIN_PACKAGE}.\n\
         package {KOTLIN_PACKAGE}\n\n\
         import android.content.Context\nimport android.view.View\nimport dev.kente.KenteBridge\nimport dev.kente.KenteProps\n"
    );
    let mut register = String::new();
    for (name, component, defs) in groups(p) {
        let var = format!("native{name}");
        if component {
            let Some(init) = defs.iter().find(|d| d.name == "init") else {
                continue;
            };
            let _ = write!(
                out,
                "\n/** `extern component {name}`: `class {name}Native : {name}Component` in native/android. */\n\
                 interface {name}Component {{\n    fun make(context: Context, props: {name}Props): View\n}}\n\n\
                 /** `{name}`'s arguments as they change ([watch]), and its events. */\n\
                 class {name}Props(val raw: KenteProps) {{\n\
                 \x20   /** Run [f] now and whenever an argument changes. */\n\
                 \x20   fun watch(f: () -> Unit) = raw.watch(f)\n"
            );
            for prm in &init.params {
                let n = kotlin_name(&prm.name);
                match &prm.event {
                    Some(args) => {
                        let ps: Vec<String> = args
                            .iter()
                            .enumerate()
                            .map(|(i, a)| format!("a{i}: {}", kotlin_ty(a)))
                            .collect();
                        let vals: Vec<String> = std::iter::once(format!("{:?}", prm.name))
                            .chain((0..args.len()).map(|i| format!("a{i}")))
                            .collect();
                        let _ = writeln!(
                            out,
                            "    fun {n}({}) = raw.send({})",
                            ps.join(", "),
                            vals.join(", ")
                        );
                    }
                    None => {
                        let get = match &prm.shape {
                            Shape::Int => format!("raw.double({:?}).toLong()", prm.name),
                            Shape::Float | Shape::Duration => format!("raw.double({:?})", prm.name),
                            Shape::Bool => format!("raw.bool({:?})", prm.name),
                            Shape::Str | Shape::Id => format!("raw.string({:?})", prm.name),
                            Shape::List(t) if kotlin_item(t).is_some() => format!(
                                "raw.list({:?}).map {{ {} }}",
                                prm.name,
                                kotlin_item(t).unwrap_or_default()
                            ),
                            _ => format!("raw.json({:?})", prm.name),
                        };
                        let _ =
                            writeln!(out, "    val {n}: {} get() = {get}", kotlin_ty(&prm.shape));
                    }
                }
            }
            out.push_str("}\n");
            let _ = writeln!(
                register,
                "        val {var} = {name}Native()\n        KenteBridge.register({name:?}) {{ c, p -> {var}.make(c, {name}Props(p)) }}"
            );
            continue;
        }
        let _ = write!(
            out,
            "\n/** `extern module {name}`: `class {name}Native : {name}Module` in native/android. */\ninterface {name}Module {{\n"
        );
        let _ = writeln!(register, "        val {var} = {name}Native()");
        for d in defs {
            let mut ps: Vec<String> = d
                .params
                .iter()
                .map(|a| format!("{}: {}", kotlin_name(&a.name), kotlin_ty(&a.shape)))
                .collect();
            let ret = d.ret.as_ref().map(kotlin_ty);
            if d.is_async {
                ps.push(format!(
                    "reply: ({}) -> Unit",
                    ret.clone().unwrap_or_default()
                ));
            }
            let colon = match (&ret, d.is_async) {
                (Some(r), false) => format!(": {r}"),
                _ => String::new(),
            };
            let _ = writeln!(
                out,
                "    fun {}({}){colon}",
                kotlin_name(&d.name),
                ps.join(", ")
            );
            let mut args: Vec<String> = d
                .params
                .iter()
                .map(|a| kotlin_read("args", &a.name, &a.shape))
                .collect();
            let call =
                |args: &[String]| format!("{var}.{}({})", kotlin_name(&d.name), args.join(", "));
            let body = if d.is_async {
                args.push(if ret.is_some() {
                    "{ reply(it) }".into()
                } else {
                    "{ reply(null) }".into()
                });
                format!("{}; KenteBridge.Answer.Later", call(&args))
            } else if ret.is_some() {
                format!("KenteBridge.Answer.Now({})", call(&args))
            } else {
                format!("{}; KenteBridge.Answer.Now(null)", call(&args))
            };
            let used = if d.params.is_empty() { "_" } else { "args" };
            let reply = if d.is_async { "reply" } else { "_" };
            let _ = writeln!(
                register,
                "        KenteBridge.register({name:?}, {:?}) {{ {used}, {reply} -> {body} }}",
                d.name
            );
        }
        out.push_str("}\n");
    }
    let _ = write!(
        out,
        "\nobject KenteNatives {{\n    /** The app's native code, before the runtime starts. */\n    fun register() {{\n{register}    }}\n}}\n"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program() -> Program {
        let src = "extern module Wallet {\n  fn balance(account: String) -> Int\n  fn pay(to: String, amount: Int, note: String?) async -> Bool\n  fn ping()\n  fn total(amounts: List<Float>) -> Float\n}\n\nextern component Stars {\n  fn init(count: Int, labels: List<String>, onPick: fn(Int))\n}\n\napp A {\n  view {\n    Stars(count: 3, labels: [], onPick: { n in })\n  }\n}\n";
        let c = kente_types::check_single(src);
        let files: Vec<_> = c.user_files().map(|(f, _)| f).collect();
        for f in files {
            let errors = c.diagnostics(f);
            assert!(errors.is_empty(), "{errors:?}");
        }
        kente_mir::lower(&c)
    }

    #[test]
    fn swift_bindings() {
        let s = swift(&program());
        for want in [
            "protocol WalletModule {",
            "    func balance(account: String) -> Int",
            "    func pay(to: String, amount: Int, note: String?, reply: @escaping (Bool) -> Void)",
            "    func ping()",
            "KenteBridge.register(\"Wallet\", \"pay\") { args, reply in nativeWallet.pay(to: args[\"to\"] as? String ?? \"\", amount: args[\"amount\"] as? Int ?? 0, note: args[\"note\"] as? String, reply: { reply($0) }); return .later }",
            "KenteBridge.register(\"Wallet\", \"ping\") { _, _ in nativeWallet.ping(); return .now(nil) }",
            "protocol StarsComponent: View {",
            "    var count: Int { raw.int(\"count\") }",
            "    var labels: [String] { raw.json(\"labels\") as? [String] ?? [] }",
            "    func onPick(_ a0: Int) { raw.send(\"onPick\", [a0]) }",
            "KenteBridge.register(component: \"Stars\", swiftUI: { StarsNative(props: StarsProps($0)) })",
        ] {
            assert!(s.contains(want), "missing {want:?} in\n{s}");
        }
        assert!(!s.contains("haptics"), "built-in modules aren't the app's");
    }

    #[test]
    fn kotlin_bindings() {
        let k = kotlin(&program());
        for want in [
            "package kente.app",
            "interface WalletModule {",
            "    fun balance(account: String): Long",
            "    fun pay(to: String, amount: Long, note: String?, reply: (Boolean) -> Unit)",
            "KenteBridge.register(\"Wallet\", \"balance\") { args, _ -> KenteBridge.Answer.Now(nativeWallet.balance(args.optString(\"account\"))) }",
            "(if (args.isNull(\"note\")) null else args.optString(\"note\"))",
            "    val count: Long get() = raw.double(\"count\").toLong()",
            "    fun onPick(a0: Long) = raw.send(\"onPick\", a0)",
            "KenteBridge.register(\"Stars\") { c, p -> nativeStars.make(c, StarsProps(p)) }",
            // Lists arrive typed, like Swift's `[String]`.
            "    val labels: List<String> get() = raw.list(\"labels\").map { it as? String ?: \"\" }",
            "    fun total(amounts: List<Double>): Double",
            "(args.optJSONArray(\"amounts\")?.let { a -> List(a.length()) { a.opt(it) } } ?: emptyList()).map { (it as? Number)?.toDouble() ?: 0.0 }",
        ] {
            assert!(k.contains(want), "missing {want:?} in\n{k}");
        }
    }

    #[test]
    fn missing_native_code_is_named() {
        let dir = std::env::temp_dir().join(format!("kente-native-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("native/ios")).unwrap();
        std::fs::write(
            dir.join("native/ios/Wallet.swift"),
            "final class WalletNative: WalletModule {}",
        )
        .unwrap();
        let e = native_files(&dir.join("app.kn"), &program(), "ios", "swift").unwrap_err();
        assert!(
            e.contains("`extern component Stars` needs native code: add `StarsNative`"),
            "{e}"
        );
        std::fs::write(
            dir.join("native/ios/Stars.swift"),
            "struct StarsNative: StarsComponent {}",
        )
        .unwrap();
        assert_eq!(
            native_files(&dir.join("app.kn"), &program(), "ios", "swift")
                .unwrap()
                .len(),
            2
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
