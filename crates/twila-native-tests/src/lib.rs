//! The examples, built for release (generated Rust plus the embedded
//! module), so tests can run them on both backends.

pub struct Program {
    pub name: &'static str,
    pub path: &'static str,
    pub module: &'static [u8],
    pub natives: &'static [Option<twila_vm::Native>],
}

include!(concat!(env!("OUT_DIR"), "/programs.rs"));

#[cfg(test)]
mod perf;
#[cfg(test)]
mod tests;
