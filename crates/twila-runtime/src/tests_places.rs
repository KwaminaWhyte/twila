//! A crash while a value changes where it is (`twila-vm`'s `places.rs`).

use crate::MemoryStorage;
use crate::headless::Headless;
use crate::tests::test_app;

/// What holds a value gives it up while it changes: a change that crashes
/// gives it back as it was.
#[test]
fn a_crash_halfway_leaves_state_as_it_was() {
    for button in ["Set", "Insert", "Remove"] {
        let mut h = Headless::new(
            test_app("crash_midway.twl"),
            Box::new(MemoryStorage::default()),
            Vec::new(),
        );
        h.rt.release = true;
        h.launch();
        h.tap("Open").unwrap();
        h.tap("Fine").unwrap();
        h.tap(button).unwrap();
        assert!(h.sees("Something went wrong"), "{button}: {}", h.dump());
        h.tap("Go back").unwrap();
        assert!(h.sees("rows [1, 2] 1"), "{button}: {}", h.dump());
    }
}
