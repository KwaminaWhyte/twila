//! Stored state over a restart, as a phone does it: `set_files` first, which
//! opens the database on another thread, then the app. In a test of its own
//! because the folder is set once per process.

use twila_host::{App, Drive, compile, set_files};

const APP: &str = r#"
app Count {
  stored state n = 0
  view {
    Button("count {n}") { n += 1 }
  }
}
"#;

fn start() -> App {
    let mut app = App::new(compile(APP).unwrap(), 360.0, 640.0);
    app.launch();
    app.flush(&mut twila_layout::Approx);
    app
}

fn drive(app: &mut App, what: &str, text: &str) -> bool {
    let done = matches!(app.drive(&[what.into(), text.into()]), Drive::Done(_));
    app.flush(&mut twila_layout::Approx);
    done
}

#[test]
fn stored_state_is_there_at_the_next_start() {
    let dir = std::env::temp_dir().join(format!("twila-stored-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    set_files(dir.clone());
    // A second call (Android makes one for each window) changes nothing.
    set_files(dir.join("elsewhere"));

    let mut app = start();
    assert!(drive(&mut app, "tap", "count 0"));
    assert!(drive(&mut app, "sees", "count 1"));
    drop(app);
    assert!(dir.join("twila").join("state.db").exists());
    assert!(!dir.join("elsewhere").exists());

    // This one opens it on its own.
    let mut app = start();
    assert!(drive(&mut app, "sees", "count 1"));
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}
