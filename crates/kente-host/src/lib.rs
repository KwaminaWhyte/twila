//! One running app on a device host: the runtime plus layout, crash log
//! and `kente drive`, with no platform code. The Android (JNI) and iOS
//! (C ABI) hosts wrap it, and it's tested on the desktop.

use kente_layout::{Layout, Measure};
use kente_runtime::{MemoryStorage, Runtime};
use kente_vm::bytecode::Module;

/// The app's private files folder, where stored state lives: set by the
/// host before the app starts.
pub static FILES: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Check and compile a dev build on the device.
#[cfg(not(feature = "dev"))]
pub fn compile(_: &str) -> Result<Module, String> {
    Err("this is a release build: it runs the program it was built with".into())
}

/// Check and compile a dev build on the device.
#[cfg(feature = "dev")]
pub fn compile(source: &str) -> Result<Module, String> {
    let checked = kente_types::check_single(source);
    let mut errors = String::new();
    for (id, file) in checked.user_files() {
        for d in checked.diagnostics(id) {
            let line = file.text[..d.span.start as usize].matches('\n').count() + 1;
            errors.push_str(&format!("{}:{line}: {}\n", d.code, d.message));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(kente_vm::bytecode::compile(kente_mir::lower(&checked)))
}

pub struct App {
    pub rt: Runtime,
    pub layout: Layout,
    /// Crash reports stored but not yet given to the host's log.
    pub unlogged: Vec<String>,
    /// Dev builds: the tree the ops built, so `kente drive` can find
    /// views by what they show.
    #[cfg(feature = "dev")]
    pub mirror: kente_ui_proto::Tree,
    /// Dev builds: log lines given to the host's log, not yet to
    /// `kente drive logs`.
    #[cfg(feature = "dev")]
    pub drive_log: Vec<String>,
}

/// What a `kente drive` command does on the device.
#[cfg(feature = "dev")]
#[derive(Debug, PartialEq)]
pub enum Drive {
    /// Done; the answer.
    Done(String),
    /// The host types this into the field, as a person would.
    Type(u32, String),
    /// The host flips this checkbox or toggle, as a person's tap would.
    Toggle(u32),
    Failed(String),
}

impl App {
    pub fn new(module: Module, width: f32, height: f32) -> App {
        App::with_vm(kente_vm::Vm::new(module), width, height)
    }

    /// A release build's app, with its native code.
    pub fn with_vm(vm: kente_vm::Vm, width: f32, height: f32) -> App {
        let mut problem = None;
        let storage: Box<dyn kente_runtime::Storage> = match FILES.get() {
            Some(dir) => {
                let s = kente_std::storage::SqliteStorage::open(dir.join("kente").join("state.db"));
                problem = s.problem.clone();
                Box::new(s)
            }
            None => Box::new(MemoryStorage::default()),
        };
        let mut rt = Runtime::with_vm(vm, storage);
        rt.files_dir = FILES.get().map(|d| d.join("files"));
        rt.log.extend(problem);
        rt.start_workers();
        // Lists are RecyclerViews: rows are bound as they show.
        rt.virtual_lists = true;
        App {
            rt,
            layout: Layout::new(width, height),
            unlogged: Vec::new(),
            #[cfg(feature = "dev")]
            mirror: Default::default(),
            #[cfg(feature = "dev")]
            drive_log: Vec::new(),
        }
    }

    /// New crash reports go to `kente/crashes.log` in the app's files
    /// (the last 64 KB are kept) and wait for the host's log.
    fn store_crashes(&mut self) {
        if self.rt.crash_reports.is_empty() {
            return;
        }
        let new = std::mem::take(&mut self.rt.crash_reports);
        if let Some(dir) = FILES.get() {
            let path = dir.join("kente").join("crashes.log");
            let mut text = std::fs::read_to_string(&path).unwrap_or_default();
            for r in &new {
                text.push_str(r);
                text.push_str("\n\n");
            }
            const KEEP: usize = 64 * 1024;
            if text.len() > KEEP {
                // Drop whole reports from the front.
                let cut = text.len() - KEEP;
                let at = text[cut..].find("\n\n").map_or(text.len(), |i| cut + i + 2);
                text.drain(..at);
            }
            let _ = std::fs::create_dir_all(path.parent().expect("has a parent"));
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, &text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
        self.unlogged.extend(new);
    }

    pub fn launch(&mut self) {
        self.rt.launch(None);
    }

    pub fn reload(&mut self, module: Module) {
        let placeholder = Runtime::new(
            kente_vm::bytecode::compile(Default::default()),
            Box::new(MemoryStorage::default()),
        );
        let old = std::mem::replace(&mut self.rt, placeholder);
        self.rt = old.reload(module);
    }

    /// A control's new value from the person using it. Dev builds note it in
    /// the mirror too: the runtime doesn't send back what a control shows.
    pub fn change(&mut self, id: u32, value: kente_ui_proto::Prop) {
        #[cfg(feature = "dev")]
        for name in self.rt.bound_props(id) {
            if let Some(n) = self.mirror.nodes.get_mut(&id) {
                n.props.insert(name, value.clone());
            }
        }
        self.event(|rt| rt.change(id, value));
    }

    /// A user event. Its failure (a stale node) is logged, not fatal.
    pub fn event(&mut self, f: impl FnOnce(&mut Runtime) -> Result<(), String>) {
        if let Err(e) = f(&mut self.rt) {
            self.rt.log.push(format!("event: {e}"));
        }
    }

    /// Ops since the last flush, with frames for what moved, encoded.
    pub fn flush(&mut self, m: &mut dyn Measure) -> Vec<u8> {
        self.store_crashes();
        let mut ops = self.rt.take_ops();

        #[cfg(feature = "dev")]
        if let Err(e) = self.mirror.apply_all(&ops) {
            self.rt.log.push(format!("host: {}", e.0));
        }
        self.layout.apply(&ops);
        self.layout.compute(m);
        // Each row a list holds is laid out on its own at the list's width.
        for (cell, list) in self.rt.bound_cells() {
            if let Some(f) = self.layout.frame(list) {
                self.layout.compute_root(cell, f.width, m);
            }
        }
        ops.extend(self.layout.frame_ops());
        kente_ui_proto::encode(&ops)
    }
}

#[cfg(feature = "dev")]
impl App {
    /// One `kente drive` command, run on the device's own runtime: what a
    /// tap or a field shows is what the phone shows.
    pub fn drive(&mut self, args: &[String]) -> Drive {
        use kente_runtime::headless::{Screen, Tap};
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        let screen = Screen {
            rt: &self.rt,
            tree: &self.mirror,
        };
        let r = match a.as_slice() {
            ["tree"] => Ok(screen.dump(&|_| String::new())),
            ["tree", "--frames"] => {
                let layout = &self.layout;
                Ok(screen.dump(&|id| match layout.frame(id) {
                    Some(f) => format!(" {f}"),
                    None => String::new(),
                }))
            }
            ["sees", text] => {
                if screen.sees(text) {
                    Ok(format!("saw \"{text}\"\n"))
                } else {
                    Err(screen.dump(&|_| String::new()))
                }
            }
            ["tap", q] => match screen.tap_target(q) {
                Ok(Tap::Flip(id, _)) => return Drive::Toggle(id),
                Ok(Tap::Tap(id)) => {
                    let what = screen.describe(id);
                    self.rt.tap(id).map(|()| format!("tapped {what}\n"))
                }
                Err(e) => Err(e),
            },
            ["type", q, text] => {
                return match screen.find(q, "change") {
                    Ok(id) => Drive::Type(id, text.to_string()),
                    Err(e) => Drive::Failed(e),
                };
            }
            ["describe", n] => Ok(n.parse().map(|id| screen.describe(id)).unwrap_or_default()),
            ["state"] => Ok(kente_runtime::headless::state(&mut self.rt)),
            ["logs"] => {
                let lines = std::mem::take(&mut self.drive_log);
                Ok(lines.iter().map(|l| format!("{l}\n")).collect())
            }
            [] => Err("no command".into()),
            [cmd, ..] => Err(format!(
                "`kente drive` doesn't understand `{cmd}` on a device"
            )),
        };
        match r {
            Ok(t) => Drive::Done(t),
            Err(e) => Drive::Failed(e),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn list_rows_get_frames() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bench/list10k.kn"
        ))
        .unwrap();
        let mut app = App::new(crate::compile(&src).unwrap(), 360.0, 640.0);
        app.launch();
        let mut tree = Tree::default();
        tree.apply_all(&decode(&app.flush(&mut kente_layout::Approx)).unwrap())
            .unwrap();
        let list = tree
            .walk()
            .into_iter()
            .find(|i| tree.nodes[i].kind == "List")
            .unwrap();
        // The list fills the screen below the toolbar.
        let f = tree.nodes[&list].frame.unwrap();
        assert!(f[3] > 400.0, "{f:?}");
        let cell = app.rt.bind_row(list, 5, None).unwrap();
        tree.apply_all(&decode(&app.flush(&mut kente_layout::Approx)).unwrap())
            .unwrap();
        let c = tree.nodes[&cell].frame.unwrap();
        assert_eq!(c[2], 360.0);
        assert!(c[3] >= 44.0 && c[3] < 80.0, "{c:?}");
    }

    use super::*;
    use kente_ui_proto::{Op, Tree, decode};

    #[test]
    fn drive_finds_and_taps_what_the_phone_shows() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/todos.kn"
        ))
        .unwrap();
        let mut app = App::new(crate::compile(&src).unwrap(), 360.0, 640.0);
        app.launch();
        app.flush(&mut kente_layout::Approx);
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let Drive::Done(tree) = app.drive(&args(&["tree"])) else {
            panic!("tree failed")
        };
        assert!(tree.contains("TextField"), "{tree}");
        // Typing is left to the host, so the real field shows the text.
        let Drive::Type(id, text) = app.drive(&args(&["type", "What needs doing?", "milk"])) else {
            panic!("type failed")
        };
        assert_eq!(text, "milk");
        app.event(|rt| rt.change(id, kente_ui_proto::Prop::Str(text)));
        app.flush(&mut kente_layout::Approx);
        assert!(matches!(app.drive(&args(&["tap", "Add"])), Drive::Done(_)));
        app.flush(&mut kente_layout::Approx);
        // The new row shows once the RecyclerView binds it.
        let list = app
            .mirror
            .walk()
            .into_iter()
            .find(|i| app.mirror.nodes[i].kind == "List")
            .unwrap();
        app.rt.bind_row(list, 0, None).unwrap();
        app.flush(&mut kente_layout::Approx);
        assert!(matches!(
            app.drive(&args(&["sees", "milk"])),
            Drive::Done(_)
        ));
        assert!(matches!(
            app.drive(&args(&["tap", "Nope"])),
            Drive::Failed(_)
        ));
    }

    #[test]
    fn todos_flush_with_frames() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/todos.kn"
        ))
        .unwrap();
        let module = crate::compile(&src).unwrap();
        let mut app = App::new(module, 360.0, 640.0);
        app.launch();
        let ops = decode(&app.flush(&mut kente_layout::Approx)).unwrap();
        let mut tree = Tree::default();
        tree.apply_all(&ops).unwrap();
        assert!(ops.iter().any(|o| matches!(o, Op::Frame { .. })));
        // Every node got a frame.
        assert!(tree.nodes.values().all(|n| n.frame.is_some()));
        assert!(crate::compile("app A { view { Text(1 + ) } }").is_err());
    }
}
