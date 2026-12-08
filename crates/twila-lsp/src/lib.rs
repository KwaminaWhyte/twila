//! Language server for Twila: `twila lsp` speaks the Language Server
//! Protocol (JSON-RPC over stdin and stdout) to any editor.
//!
//! It shows what `twila check` shows (the same diagnostics, with their
//! fix-its as quick fixes), formats as `twila fmt` does, and answers
//! completion, hover, go to definition, references and rename from the
//! checker's own resolved names and types. See ADR-038.

pub mod analysis;
pub mod bench;
pub mod json;
mod server;
mod symbols;
pub mod text;

#[cfg(test)]
mod tests;

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc;

pub use json::Json;
pub use server::Server;

/// Read one message: `Content-Length` headers, a blank line, the body.
/// `None` at the end of input.
pub fn read_message(r: &mut impl BufRead) -> Option<String> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            len = v.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0u8; len?];
    r.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

/// Write one message with its header.
pub fn write_message(w: &mut impl Write, body: &str) -> std::io::Result<()> {
    write!(w, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    w.flush()
}

/// Serve until the client says `exit` or closes the input. Messages are
/// read on their own thread, so a burst of edits is applied together and
/// checked once, when no message is waiting.
pub fn serve(input: impl Read + Send + 'static, mut output: impl Write) -> std::io::Result<()> {
    let (tx, rx) = mpsc::channel::<Json>();
    std::thread::spawn(move || {
        let mut r = BufReader::new(input);
        while let Some(body) = read_message(&mut r) {
            match json::parse(&body) {
                Some(msg) => {
                    if tx.send(msg).is_err() {
                        break;
                    }
                }
                None => eprintln!("twila lsp: a message that isn't JSON: {body}"),
            }
        }
    });
    let mut server = Server::new();
    let send = |out: Vec<Json>, w: &mut dyn Write| -> std::io::Result<()> {
        for m in out {
            let body = m.to_string();
            write!(w, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        }
        w.flush()
    };
    loop {
        let msg = match rx.try_recv() {
            Ok(m) => m,
            Err(mpsc::TryRecvError::Empty) => {
                send(server.idle(), &mut output)?;
                match rx.recv() {
                    Ok(m) => m,
                    Err(_) => break,
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
        };
        // A request sees the diagnostics of every edit before it.
        if !msg.get("id").is_null() {
            send(server.idle(), &mut output)?;
        }
        let out = server.handle(&msg);
        send(out, &mut output)?;
        if server.exit {
            break;
        }
    }
    Ok(())
}
