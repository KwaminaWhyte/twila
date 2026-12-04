//! One running app: the runtime plus layout, without JNI, so it can be
//! tested on the desktop.

use kente_layout::{Layout, Measure};
use kente_runtime::{MemoryStorage, Runtime};
use kente_vm::bytecode::Module;

pub struct App {
    pub rt: Runtime,
    pub layout: Layout,
    /// Crash reports stored but not yet given to the host's log.
    pub unlogged: Vec<String>,
}

impl App {
    pub fn new(module: Module, width: f32, height: f32) -> App {
        App::with_vm(kente_vm::Vm::new(module), width, height)
    }

    /// A release build's app, with its native code.
    pub fn with_vm(vm: kente_vm::Vm, width: f32, height: f32) -> App {
        let mut problem = None;
        let storage: Box<dyn kente_runtime::Storage> = match crate::FILES.get() {
            Some(dir) => {
                let s = kente_std::storage::SqliteStorage::open(dir.join("kente").join("state.db"));
                problem = s.problem.clone();
                Box::new(s)
            }
            None => Box::new(MemoryStorage::default()),
        };
        let mut rt = Runtime::with_vm(vm, storage);
        rt.files_dir = crate::FILES.get().map(|d| d.join("files"));
        rt.log.extend(problem);
        rt.start_workers();
        // Lists are RecyclerViews: rows are bound as they show.
        rt.virtual_lists = true;
        App {
            rt,
            layout: Layout::new(width, height),
            unlogged: Vec::new(),
        }
    }

    /// New crash reports go to `kente/crashes.log` in the app's files
    /// (the last 64 KB are kept) and wait for the host's log.
    fn store_crashes(&mut self) {
        if self.rt.crash_reports.is_empty() {
            return;
        }
        let new = std::mem::take(&mut self.rt.crash_reports);
        if let Some(dir) = crate::FILES.get() {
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

#[cfg(test)]
mod tests {
    #[test]
    fn list_rows_get_frames() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../bench/list10k.kn"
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
    fn todos_flush_with_frames() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../examples/todos.kn"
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
