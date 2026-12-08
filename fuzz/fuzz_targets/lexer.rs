#![no_main]
//! The lexer never crashes, and its tokens cover the input exactly.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let lexed = twila_syntax::lex(text);
    let total: usize = lexed.tokens.iter().map(|t| t.len as usize).sum();
    assert_eq!(total, text.len());
});
