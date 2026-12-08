#![no_main]
//! `twila fmt` never crashes, never changes a program's tokens, and is
//! idempotent.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Some(once) = twila_syntax::fmt::format(text) {
        let twice = twila_syntax::fmt::format(&once).expect("formatted code still parses");
        assert_eq!(once, twice, "not idempotent");
        assert!(twila_syntax::fmt::same_tokens(text, &once), "changed the program");
    }
});
