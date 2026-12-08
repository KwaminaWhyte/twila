#![no_main]
//! Name resolution and the type checker never crash, whatever the input.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let checked = twila_types::check_single(text);
    for (id, _) in checked.user_files() {
        let _ = checked.diagnostics(id);
    }
});
