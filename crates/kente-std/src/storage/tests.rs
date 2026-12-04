use super::*;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kente-storage-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn commits_survive_reopening() {
    let p = dir("reopen").join("state");
    let mut s = FileStorage::open(&p);
    s.set("Todos.items", "[1,2]".into());
    s.set("Todos.name", "\"a\\tb\"".into());
    s.commit();
    s.wait();
    let s2 = FileStorage::open(&p);
    assert_eq!(s2.get("Todos.items").as_deref(), Some("[1,2]"));
    assert_eq!(s2.entries().len(), 2);
    // Uncommitted changes aren't on disk.
    s.set("Todos.items", "[]".into());
    assert_eq!(
        FileStorage::open(&p).get("Todos.items").as_deref(),
        Some("[1,2]")
    );
}

#[test]
fn a_damaged_file_is_set_aside() {
    let p = dir("damaged").join("state");
    let mut s = FileStorage::open(&p);
    s.set("A.x", "[\"i\",1]".into());
    s.commit();
    s.wait();
    let mut bytes = fs::read(&p).unwrap();
    let n = bytes.len();
    bytes[n - 3] ^= 1;
    fs::write(&p, bytes).unwrap();
    let s = FileStorage::open(&p);
    assert!(s.entries().is_empty());
    assert!(s.problem.is_some());
    assert!(p.with_extension("damaged").exists());
}

/// The child half of `killed_mid_write_never_corrupts`: commit forever.
/// Every snapshot keeps `b == 2 * a` and a payload as long as `a`.
#[test]
#[ignore]
fn writer() {
    let Some(p) = std::env::var_os("KENTE_STORAGE_WRITER") else {
        return;
    };
    let mut s = FileStorage::open(PathBuf::from(p));
    let mut a: u64 = s.get("a").and_then(|v| v.parse().ok()).unwrap_or(0);
    loop {
        a += 1;
        s.set("a", a.to_string());
        s.set("b", (2 * a).to_string());
        s.set("payload", "x".repeat((a % 5000) as usize));
        s.commit();
        s.wait();
    }
}

#[test]
fn killed_mid_write_never_corrupts() {
    let p = dir("kill").join("state");
    let exe = std::env::current_exe().unwrap();
    let mut last = 0;
    for i in 0..100u64 {
        let mut child = std::process::Command::new(&exe)
            .args([
                "--ignored",
                "--exact",
                "storage::tests::writer",
                "--nocapture",
            ])
            .env("KENTE_STORAGE_WRITER", &p)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Somewhere in the middle of a commit, at a different moment each time.
        std::thread::sleep(std::time::Duration::from_millis(15 + (i * 7) % 40));
        child.kill().unwrap();
        child.wait().unwrap();
        let s = FileStorage::open(&p);
        assert!(s.problem.is_none(), "run {i}: {:?}", s.problem);
        let a: u64 = s.get("a").map(|v| v.parse().unwrap()).unwrap_or(0);
        let b: u64 = s.get("b").map(|v| v.parse().unwrap()).unwrap_or(0);
        assert_eq!(b, 2 * a, "run {i}: a mix of two snapshots");
        assert_eq!(
            s.get("payload").map_or(0, |v| v.len() as u64),
            a % 5000,
            "run {i}"
        );
        assert!(a >= last, "run {i}: went back from {last} to {a}");
        last = a;
    }
    assert!(last > 100, "the writer barely ran: {last} commits");
}
