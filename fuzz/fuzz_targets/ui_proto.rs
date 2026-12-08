#![no_main]
//! Hosts read op buffers from the runtime: decoding never crashes, what
//! decodes re-encodes to the same bytes, and applying it to a tree either
//! works or gives an error.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(ops) = twila_ui_proto::decode(bytes) {
        assert_eq!(twila_ui_proto::encode(&ops), bytes);
        let mut tree = twila_ui_proto::Tree::default();
        for op in &ops {
            let _ = tree.apply(op);
        }
        let _ = tree.dump();
    }
});
