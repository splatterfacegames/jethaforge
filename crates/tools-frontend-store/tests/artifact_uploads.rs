use rusqlite::Connection;
use sha2::{Digest, Sha256};
use tools_frontend_store::*;
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn spec() -> UploadSpec {
    UploadSpec {
        namespace: "n".into(),
        actor: "a".into(),
        upload_id: "u1".into(),
        declared_bytes: 6,
        maximum_bytes: 6,
        expected_sha256: None,
        original_name: "original.pdf".into(),
        declared_media_type: "application/pdf".into(),
    }
}
fn setup() -> (tempfile::TempDir, Store) {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path()).unwrap();
    (root, store)
}
fn key(id: &str) -> ArtifactKey {
    ArtifactKey {
        namespace: "n".into(),
        artifact_id: id.into(),
    }
}
fn read(store: &Store, id: &str) -> Vec<u8> {
    let d = store.artifact_descriptor(&key(id)).unwrap().unwrap();
    let mut out = vec![];
    store
        .copy_artifact_range(&key(id), 0, d.blob.byte_count as u32, &mut out)
        .unwrap();
    out
}

#[test]
fn append_replay_restart_seal_preserves_exact_bytes_and_source_separation() {
    let (root, mut store) = setup();
    let s = spec();
    assert_eq!(store.begin_upload(&s).unwrap().offset, 0);
    assert_eq!(
        store
            .append_upload("n", "a", "u1", 0, b"abc")
            .unwrap()
            .offset,
        3
    );
    assert_eq!(
        store
            .append_upload("n", "a", "u1", 0, b"abc")
            .unwrap()
            .offset,
        3
    );
    assert!(store.append_upload("n", "a", "u1", 0, b"abd").is_err());
    assert!(store.append_upload("n", "a", "u1", 4, b"de").is_err());
    assert!(store.append_upload("n", "a", "u1", 2, b"de").is_err());
    store.append_upload("n", "a", "u1", 3, b"def").unwrap();
    drop(store);
    let mut store = Store::open(root.path()).unwrap();
    assert_eq!(store.begin_upload(&s).unwrap().offset, 6);
    let descriptor = store.seal_upload("n", "a", "u1", "a1").unwrap();
    assert_eq!(descriptor.blob.sha256, hash(b"abcdef"));
    assert_eq!(descriptor.original_name.as_deref(), Some("original.pdf"));
    assert_eq!(descriptor.verified_media_type, None);
    assert_eq!(descriptor.producer_attempt, None);
    assert!(descriptor.sources.is_empty());
    assert!(!descriptor.partial);
    assert_eq!(store.seal_upload("n", "a", "u1", "a1").unwrap(), descriptor);
    assert_eq!(read(&store, "a1"), b"abcdef");
    assert!(store.seal_upload("n", "a", "u1", "other").is_err());
    assert!(store.append_upload("n", "a", "u1", 6, b"x").is_err());
    assert!(store.snapshot("n", "resource", None).unwrap().is_none());
    assert!(store.events_after(0, 10).unwrap().is_empty());
}

#[test]
fn scope_exact_spec_and_path_like_ids_are_not_reinterpreted() {
    let (_root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    for (actor, namespace) in [("b", "n"), ("a", "other")] {
        assert!(
            store
                .append_upload(namespace, actor, "u1", 0, b"abc")
                .is_err()
        );
        assert!(store.seal_upload(namespace, actor, "u1", "a1").is_err());
    }
    let mut changed = spec();
    changed.maximum_bytes = 7;
    assert!(store.begin_upload(&changed).is_err());
    changed = spec();
    changed.original_name = "changed.pdf".into();
    assert!(store.begin_upload(&changed).is_err());
    changed = spec();
    changed.actor = "b".into();
    assert!(store.begin_upload(&changed).is_err());
    for id in ["../x", "..", "C:stream", "dir/file", "dir\\file", "", "a.b"] {
        let mut s = spec();
        s.upload_id = id.into();
        assert!(store.begin_upload(&s).is_err());
        assert!(store.seal_upload("n", "a", "u1", id).is_err());
    }
    assert!(
        store
            .artifact_descriptor(&ArtifactKey {
                namespace: "other".into(),
                artifact_id: "a1".into()
            })
            .unwrap()
            .is_none()
    );
}

#[test]
fn empty_input_and_incomplete_or_invalid_chunk_bounds() {
    let (_root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    assert!(store.append_upload("n", "a", "u1", 0, b"").is_err());
    assert!(store.append_upload("n", "a", "u1", u64::MAX, b"x").is_err());
    assert!(store.append_upload("n", "a", "u1", 0, b"toolong").is_err());
    assert!(
        store
            .append_upload("n", "a", "u1", 0, &vec![0; 4 * 1024 * 1024 + 1])
            .is_err()
    );
    assert!(store.seal_upload("n", "a", "u1", "incomplete").is_err());
    let mut empty = spec();
    empty.upload_id = "empty".into();
    empty.declared_bytes = 0;
    empty.maximum_bytes = 0;
    empty.expected_sha256 = Some(hash(b""));
    store.begin_upload(&empty).unwrap();
    let d = store
        .seal_upload("n", "a", "empty", "empty_artifact")
        .unwrap();
    assert_eq!(d.blob.byte_count, 0);
    assert_eq!(read(&store, "empty_artifact"), b"");
}

#[test]
fn expected_hash_failure_aborts_without_descriptor_and_is_stable() {
    let (root, mut store) = setup();
    let mut s = spec();
    s.expected_sha256 = Some(hash(b"xxxxxx"));
    store.begin_upload(&s).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
    let failure = store
        .seal_upload("n", "a", "u1", "a1")
        .unwrap_err()
        .to_string();
    drop(store);
    let mut store = Store::open(root.path()).unwrap();
    assert_eq!(
        store
            .seal_upload("n", "a", "u1", "a1")
            .unwrap_err()
            .to_string(),
        failure
    );
    assert!(store.begin_upload(&s).is_err());
    assert!(store.artifact_descriptor(&key("a1")).unwrap().is_none());
}

#[test]
fn failed_chunk_commit_recovers_only_committed_offset() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abc").unwrap();
    let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER fail_chunk BEFORE INSERT ON artifact_chunks BEGIN SELECT RAISE(ABORT,'injected chunk commit'); END;").unwrap();
    assert!(store.append_upload("n", "a", "u1", 3, b"XXX").is_err());
    db.execute_batch("DROP TRIGGER fail_chunk;").unwrap();
    drop(store);
    let mut store = Store::open(root.path()).unwrap();
    assert_eq!(store.begin_upload(&spec()).unwrap().offset, 3);
    store.append_upload("n", "a", "u1", 3, b"def").unwrap();
    store.seal_upload("n", "a", "u1", "a1").unwrap();
    assert_eq!(read(&store, "a1"), b"abcdef");
}

#[test]
fn failed_descriptor_commit_resumes_same_seal_with_safe_orphan() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
    let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER fail_descriptor BEFORE INSERT ON artifacts BEGIN SELECT RAISE(ABORT,'injected descriptor commit'); END;").unwrap();
    assert!(store.seal_upload("n", "a", "u1", "a1").is_err());
    assert!(
        root.path()
            .join("blobs/artifact")
            .join(hash(b"abcdef"))
            .is_file()
    );
    assert!(store.artifact_descriptor(&key("a1")).unwrap().is_none());
    db.execute_batch("DROP TRIGGER fail_descriptor;").unwrap();
    drop(store);
    let mut store = Store::open(root.path()).unwrap();
    assert!(store.seal_upload("n", "a", "u1", "other").is_err());
    store.seal_upload("n", "a", "u1", "a1").unwrap();
    assert_eq!(read(&store, "a1"), b"abcdef");
}

#[test]
fn another_upload_cannot_rebind_an_existing_artifact_id() {
    let (_root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
    let original = store.seal_upload("n", "a", "u1", "a1").unwrap();
    let mut second = spec();
    second.upload_id = "u2".into();
    store.begin_upload(&second).unwrap();
    store.append_upload("n", "a", "u2", 0, b"abcdef").unwrap();
    assert!(store.seal_upload("n", "a", "u2", "a1").is_err());
    assert_eq!(
        store.artifact_descriptor(&key("a1")).unwrap().unwrap(),
        original
    );
}

#[test]
fn detached_upload_session_survives_store_drop_and_enforces_its_scope() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    let mut session = store.upload_session("n", "a", "u1").unwrap();
    drop(store);
    assert_eq!(session.append(0, b"abcdef").unwrap().offset, 6);
    session.seal("a1").unwrap();
    let store = Store::open(root.path()).unwrap();
    assert_eq!(read(&store, "a1"), b"abcdef");
    assert!(store.upload_session("n", "other", "u1").is_err());
}

#[test]
fn admitted_upload_replay_retains_original_policy_when_new_admission_limit_changes() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::open_with_artifact_limits(
        root.path(),
        ArtifactLimits {
            source_bytes: 6,
            job_output_bytes: 8,
            chunk_bytes: 3,
        },
    )
    .unwrap();
    let mut original = spec();
    original.maximum_bytes = 10;
    store.begin_upload(&original).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abc").unwrap();
    drop(store);
    let mut store = Store::open_with_artifact_limits(
        root.path(),
        ArtifactLimits {
            source_bytes: 1,
            job_output_bytes: 8,
            chunk_bytes: 1,
        },
    )
    .unwrap();
    assert_eq!(store.begin_upload(&original).unwrap().offset, 3);
    store.append_upload("n", "a", "u1", 3, b"def").unwrap();
    store.seal_upload("n", "a", "u1", "a1").unwrap();
    let mut new = spec();
    new.upload_id = "new_upload".into();
    assert!(store.begin_upload(&new).is_err());
}

#[test]
fn range_errors_precede_file_access_and_corruption_is_still_explicit_for_valid_ranges() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
    let d = store.seal_upload("n", "a", "u1", "a1").unwrap();
    std::fs::write(
        root.path().join("blobs/artifact").join(d.blob.sha256),
        b"broken",
    )
    .unwrap();
    assert!(matches!(
        store.copy_artifact_range(&key("a1"), u64::MAX, 1, &mut vec![]),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        store.copy_artifact_range(&key("a1"), 0, 6, &mut vec![]),
        Err(Error::CorruptBlob(_))
    ));
    assert!(matches!(
        store.artifact_descriptor(&key("a1")),
        Err(Error::CorruptBlob(_))
    ));
}

#[test]
fn committed_staging_corruption_or_shortening_aborts_and_trailing_unacknowledged_bytes_are_truncated()
 {
    for mode in ["corrupt", "short", "tail"] {
        let (root, mut store) = setup();
        store.begin_upload(&spec()).unwrap();
        store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
        let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
        let token: String = db
            .query_row("SELECT staging_token FROM artifact_uploads", [], |r| {
                r.get(0)
            })
            .unwrap();
        let path = root.path().join("staging/uploads").join(token);
        std::fs::write(
            &path,
            match mode {
                "corrupt" => b"abcxef".as_slice(),
                "short" => b"abc".as_slice(),
                _ => b"abcdefUNACK".as_slice(),
            },
        )
        .unwrap();
        if mode == "tail" {
            store.seal_upload("n", "a", "u1", "a1").unwrap();
            assert_eq!(read(&store, "a1"), b"abcdef");
            assert_eq!(std::fs::metadata(path).unwrap().len(), 6);
        } else {
            assert!(store.seal_upload("n", "a", "u1", "a1").is_err());
            assert!(store.artifact_descriptor(&key("a1")).unwrap().is_none());
            assert!(store.append_upload("n", "a", "u1", 0, b"abcdef").is_err());
        }
    }
}

fn worker(root: &std::path::Path, mode: &str) -> std::process::Child {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "upload_process_worker", "--nocapture"])
        .env("ARTIFACT_UPLOAD_TEST_ROOT", root)
        .env("ARTIFACT_UPLOAD_TEST_MODE", mode)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap()
}
fn join(child: std::process::Child) {
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
#[test]
fn upload_process_worker() {
    let Some(root) = std::env::var_os("ARTIFACT_UPLOAD_TEST_ROOT") else {
        return;
    };
    let mode = std::env::var("ARTIFACT_UPLOAD_TEST_MODE").unwrap();
    let root = std::path::PathBuf::from(root);
    let mut store = Store::open(&root).unwrap();
    #[cfg(windows)]
    if mode == "hold" {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{Storage::FileSystem::*, System::IO::OVERLAPPED};
        let db = Connection::open(root.join("authority.sqlite3")).unwrap();
        let token: String = db
            .query_row("SELECT staging_token FROM artifact_uploads", [], |r| {
                r.get(0)
            })
            .unwrap();
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("staging/uploads").join(format!("{token}-lock")))
            .unwrap();
        unsafe {
            let mut overlap: OVERLAPPED = std::mem::zeroed();
            assert_ne!(
                LockFileEx(
                    file.as_raw_handle(),
                    LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                    0,
                    1,
                    0,
                    &mut overlap
                ),
                0
            );
        }
        std::fs::write(root.join("lock-ready"), b"ready").unwrap();
        loop {
            std::thread::park();
        }
    }
    for _ in 0..200 {
        let result = if let Some(artifact_id) = mode.strip_prefix("seal-") {
            store.seal_upload("n", "a", "u1", artifact_id).map(|_| ())
        } else {
            let value = if mode == "append-a" {
                b"AAAAAA"
            } else {
                b"BBBBBB"
            };
            store.append_upload("n", "a", "u1", 0, value).map(|_| ())
        };
        match result {
            Ok(()) | Err(Error::IdempotencyConflict) => return,
            Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(5))
            }
            Err(e) => panic!("{e}"),
        }
    }
    panic!("upload worker did not settle");
}

#[test]
fn two_processes_compete_on_one_offset_without_interleaving_bytes() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    let a = worker(root.path(), "append-a");
    let b = worker(root.path(), "append-b");
    join(a);
    join(b);
    assert_eq!(store.begin_upload(&spec()).unwrap().offset, 6);
    store.seal_upload("n", "a", "u1", "a1").unwrap();
    let bytes = read(&store, "a1");
    assert!(bytes == b"AAAAAA" || bytes == b"BBBBBB");
}

#[test]
fn two_processes_seal_one_immutable_artifact_identity() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
    let a = worker(root.path(), "seal-a1");
    let b = worker(root.path(), "seal-b1");
    join(a);
    join(b);
    let a = store.artifact_descriptor(&key("a1")).unwrap();
    let b = store.artifact_descriptor(&key("b1")).unwrap();
    assert_ne!(a.is_some(), b.is_some());
}

#[cfg(windows)]
#[test]
fn operating_system_lock_refuses_other_writer_and_releases_after_process_exit() {
    let (root, mut store) = setup();
    store.begin_upload(&spec()).unwrap();
    let mut child = worker(root.path(), "hold");
    for _ in 0..200 {
        if root.path().join("lock-ready").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    if !root.path().join("lock-ready").exists() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("lock fixture did not start");
    }
    let result = store.append_upload("n", "a", "u1", 0, b"abcdef");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(matches!(result,Err(Error::Io(e)) if e.kind()==std::io::ErrorKind::WouldBlock));
    store.append_upload("n", "a", "u1", 0, b"abcdef").unwrap();
    store.seal_upload("n", "a", "u1", "a1").unwrap();
    assert_eq!(read(&store, "a1"), b"abcdef");
}
