#![no_main]
//! The parser never crashes, and its tree is lossless.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let parse = kente_syntax::parse(text);
    assert_eq!(parse.syntax().to_string(), text);
});
