//! One running app: the runtime plus layout, without JNI, so it can be
//! tested on the desktop.

use kente_layout::{Layout, Measure};
use kente_runtime::{MemoryStorage, Runtime};
use kente_vm::bytecode::Module;

pub struct App {
    pub rt: Runtime,
    pub layout: Layout,
}

impl App {
    pub fn new(module: Module, width: f32, height: f32) -> App {
        App {
            rt: Runtime::new(module, Box::new(MemoryStorage::default())),
            layout: Layout::new(width, height),
        }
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
        let mut ops = self.rt.take_ops();
        self.layout.apply(&ops);
        self.layout.compute(m);
        ops.extend(self.layout.frame_ops());
        kente_ui_proto::encode(&ops)
    }
}

#[cfg(test)]
mod tests {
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
