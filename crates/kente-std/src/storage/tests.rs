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

/// Both kinds of storage, for the tests that hold for each.
trait Durable: Storage {
    fn wait_all(&self);
    fn problem(&self) -> Option<String>;
}

impl Durable for FileStorage {
    fn wait_all(&self) {
        self.wait()
    }
    fn problem(&self) -> Option<String> {
        self.problem.clone()
    }
}

impl Durable for SqliteStorage {
    fn wait_all(&self) {
        self.wait()
    }
    fn problem(&self) -> Option<String> {
        self.problem.clone()
    }
}

fn open(kind: &str, p: &Path) -> Box<dyn Durable> {
    match kind {
        "sqlite" => Box::new(SqliteStorage::open(p)),
        _ => Box::new(FileStorage::open(p)),
    }
}

#[test]
fn sqlite_commits_survive_reopening_and_clear() {
    let p = dir("sqlite").join("state.db");
    let mut s = SqliteStorage::open(&p);
    assert!(s.problem.is_none(), "{:?}", s.problem);
    s.set("Todos.items", "[1,2]".into());
    s.set("Todos.name", "\"a\\tb\"".into());
    s.commit();
    s.set("Todos.items", "[1,2,3]".into());
    s.commit();
    s.wait();
    let s2 = SqliteStorage::open(&p);
    assert_eq!(s2.get("Todos.items").as_deref(), Some("[1,2,3]"));
    assert_eq!(s2.entries().len(), 2);
    drop(s2);
    // Uncommitted changes aren't on disk; a clear then a set keeps the set.
    s.set("Todos.items", "[]".into());
    assert_eq!(
        SqliteStorage::open(&p).get("Todos.items").as_deref(),
        Some("[1,2,3]")
    );
    s.clear();
    s.set("Todos.name", "\"b\"".into());
    s.commit();
    s.wait();
    let s3 = SqliteStorage::open(&p);
    assert_eq!(s3.entries().len(), 1);
    assert_eq!(s3.get("Todos.name").as_deref(), Some("\"b\""));
}

#[test]
fn sqlite_imports_an_older_builds_file() {
    let d = dir("import");
    let mut old = FileStorage::open(d.join("state"));
    old.set("Todos.items", "[7]".into());
    old.commit();
    old.wait();
    drop(old);
    let s = SqliteStorage::open(d.join("state.db"));
    assert_eq!(s.get("Todos.items").as_deref(), Some("[7]"));
    assert!(!d.join("state").exists() && d.join("state.imported").exists());
    drop(s);
    assert_eq!(
        SqliteStorage::open(d.join("state.db"))
            .get("Todos.items")
            .as_deref(),
        Some("[7]")
    );
}

#[test]
fn a_file_that_isnt_a_database_is_set_aside() {
    let p = dir("notdb").join("state.db");
    fs::write(
        &p,
        b"this is not sqlite, just some text that is long enough to have a header",
    )
    .unwrap();
    let s = SqliteStorage::open(&p);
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
    let kind = std::env::var("KENTE_STORAGE_KIND").unwrap_or_default();
    let mut s = open(&kind, &PathBuf::from(p));
    let mut a: u64 = s.get("a").and_then(|v| v.parse().ok()).unwrap_or(0);
    loop {
        a += 1;
        s.set("a", a.to_string());
        s.set("b", (2 * a).to_string());
        s.set("payload", "x".repeat((a % 5000) as usize));
        s.commit();
        s.wait_all();
    }
}

#[test]
fn killed_mid_write_never_corrupts() {
    kill_test("file");
}

#[test]
fn sqlite_killed_mid_write_never_corrupts() {
    kill_test("sqlite");
}

fn kill_test(kind: &str) {
    let p = dir(&format!("kill-{kind}")).join("state.db");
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
            .env("KENTE_STORAGE_KIND", kind)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Somewhere in the middle of a commit, at a different moment each time.
        std::thread::sleep(std::time::Duration::from_millis(15 + (i * 7) % 40));
        child.kill().unwrap();
        child.wait().unwrap();
        let s = open(kind, &p);
        assert!(s.problem().is_none(), "run {i}: {:?}", s.problem());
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
    assert!(last > 100, "{kind}: the writer barely ran: {last} commits");
}
