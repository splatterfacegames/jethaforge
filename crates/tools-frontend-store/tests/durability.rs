use std::sync::{Arc, Barrier};
use tools_frontend_store::*;

fn submission(id: &str, expected: Option<&str>, bytes: &[u8]) -> Submission {
    Submission {
        namespace: "atelier".into(),
        actor: "alice".into(),
        resource: "garment-1".into(),
        operation_id: id.into(),
        binding: Binding {
            catalog_revision: "catalog-1".into(),
            kind: "edit/v1".into(),
            descriptor: "schema-sha256".into(),
        },
        semantic_identity: bytes.to_vec(),
        expected_revision: expected.map(str::to_owned),
        decision: Decision::Commit {
            snapshot: bytes.to_vec(),
            result: b"result".to_vec(),
        },
    }
}
fn latest(store: &Store) -> Snapshot {
    store
        .snapshot("atelier", "garment-1", None)
        .unwrap()
        .unwrap()
}

#[test]
fn create_edit_reopen_preserves_exact_bytes_and_historical_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let first = store
        .submit(&submission("one", None, b"original\0bytes"))
        .unwrap();
    assert_eq!(first.output_revision.as_deref(), Some("rev-1"));
    store
        .submit(&submission("two", Some("rev-1"), b"changed"))
        .unwrap();
    drop(store);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(latest(&store).bytes, b"changed");
    assert_eq!(latest(&store).sequence, 2);
    assert_eq!(
        store
            .snapshot("atelier", "garment-1", Some("rev-1"))
            .unwrap()
            .unwrap()
            .bytes,
        b"original\0bytes"
    );
    assert!(
        store
            .snapshot("atelier", "garment-1", Some("rev-99"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn old_retry_after_new_edit_replays_original_even_if_recomputed_output_differs() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut one = submission("one", None, b"original");
    let receipt = store.submit(&one).unwrap();
    store
        .submit(&submission("two", Some("rev-1"), b"new"))
        .unwrap();
    one.decision = Decision::Reject {
        code: "NOW_INVALID".into(),
        detail: "new context".into(),
    };
    assert_eq!(store.submit(&one).unwrap(), receipt);
    assert_eq!(latest(&store).sequence, 2);
    drop(store);
    assert_eq!(
        Store::open(dir.path())
            .unwrap()
            .lookup("atelier", "alice", "garment-1", "one")
            .unwrap(),
        Some(receipt)
    );
}

#[test]
fn changed_semantics_binding_or_precondition_conflicts_before_revision_check() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let original = submission("one", None, b"original");
    store.submit(&original).unwrap();
    let mut changed = original.clone();
    changed.semantic_identity.push(0);
    assert!(matches!(
        store.submit(&changed),
        Err(Error::IdempotencyConflict)
    ));
    changed = original.clone();
    changed.binding.catalog_revision = "catalog-2".into();
    assert!(matches!(
        store.submit(&changed),
        Err(Error::IdempotencyConflict)
    ));
    changed = original;
    changed.expected_revision = Some("rev-1".into());
    assert!(matches!(
        store.submit(&changed),
        Err(Error::IdempotencyConflict)
    ));
    assert_eq!(latest(&store).sequence, 1);
}

#[test]
fn stale_and_domain_rejections_are_retained_without_events_or_edits() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    let stale = submission("stale", Some("rev-0"), b"bad");
    let receipt = store.submit(&stale).unwrap();
    assert_eq!(receipt.status, ReceiptStatus::Rejected);
    assert_eq!(receipt.error_code.as_deref(), Some("REVISION_CONFLICT"));
    let mut invalid = submission("invalid", Some("rev-1"), b"bad");
    invalid.decision = Decision::Reject {
        code: "DOMAIN_INVALID".into(),
        detail: "open loop".into(),
    };
    let rejected = store.submit(&invalid).unwrap();
    assert_eq!(rejected.error_code.as_deref(), Some("DOMAIN_INVALID"));
    store
        .submit(&submission("two", Some("rev-1"), b"new"))
        .unwrap();
    assert_eq!(store.submit(&stale).unwrap(), receipt);
    assert_eq!(store.submit(&invalid).unwrap(), rejected);
    assert_eq!(store.events_after(0, 99).unwrap().len(), 2);
}

#[test]
fn concurrent_instances_reconcile_equal_and_competing_operations() {
    for equal in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        Store::open(dir.path())
            .unwrap()
            .submit(&submission("create", None, b"initial"))
            .unwrap();
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|i| {
                let root = dir.path().to_owned();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let mut store = Store::open(root).unwrap();
                    barrier.wait();
                    store
                        .submit(&submission(
                            if equal || i == 0 { "edit-a" } else { "edit-b" },
                            Some("rev-1"),
                            if equal || i == 0 { b"A" } else { b"B" },
                        ))
                        .unwrap()
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        if equal {
            assert_eq!(results[0], results[1]);
        } else {
            assert_eq!(
                results
                    .iter()
                    .filter(|r| r.status == ReceiptStatus::Succeeded)
                    .count(),
                1
            );
        }
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(latest(&store).sequence, 2);
        assert_eq!(store.events_after(0, 10).unwrap().len(), 2);
    }
}

#[test]
fn missing_and_corrupt_source_blobs_are_explicit_errors() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    let snap = latest(&store);
    let path = dir.path().join("blobs/source").join(&snap.digest);
    std::fs::write(&path, b"corrupted").unwrap();
    assert!(matches!(
        store.snapshot("atelier", "garment-1", None),
        Err(Error::CorruptBlob(_))
    ));
    std::fs::remove_file(path).unwrap();
    assert!(matches!(
        store.snapshot("atelier", "garment-1", None),
        Err(Error::MissingBlob(_))
    ));
}

#[test]
fn ordered_events_survive_restart_and_page_without_gaps() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"A")).unwrap();
    store
        .submit(&submission("two", Some("rev-1"), b"B"))
        .unwrap();
    store
        .submit(&submission("three", Some("rev-2"), b"C"))
        .unwrap();
    drop(store);
    let store = Store::open(dir.path()).unwrap();
    let page = store.events_after(0, 2).unwrap();
    assert_eq!(page.iter().map(|e| e.cursor).collect::<Vec<_>>(), [1, 2]);
    let tail = store.events_after(2, 2).unwrap();
    assert_eq!(tail[0].cursor, 3);
    assert_eq!(tail[0].previous_revision.as_deref(), Some("rev-2"));
    assert_eq!(tail[0].operation_id, "three");
}

#[test]
fn orphan_files_never_advance_source_and_artifacts_cannot_replace_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    let artifact = store.publish_artifact(b"abc").unwrap();
    assert_eq!(
        artifact,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(store.read_artifact(&artifact).unwrap(), b"abc");
    std::fs::write(dir.path().join("blobs/source/orphan"), b"never committed").unwrap();
    drop(store);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(latest(&store).bytes, b"original");
    assert_eq!(store.events_after(0, 10).unwrap().len(), 1);
    assert!(matches!(
        store.read_artifact("../authority.sqlite3"),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn creation_collision_and_empty_stable_target_cannot_overwrite_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    assert_eq!(
        store
            .submit(&submission("two", None, b"replacement"))
            .unwrap()
            .error_code
            .as_deref(),
        Some("REVISION_CONFLICT")
    );
    let mut invalid = submission("bad", None, b"data");
    invalid.resource.clear();
    assert!(matches!(
        store.submit(&invalid),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(latest(&store).bytes, b"original");
}

#[test]
fn database_failure_after_blob_publication_rolls_back_source_receipt_and_event() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    let db = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_receipt BEFORE INSERT ON receipts BEGIN SELECT RAISE(ABORT, 'injected disk commit failure'); END;").unwrap();
    assert!(matches!(
        store.submit(&submission("two", Some("rev-1"), b"orphan bytes")),
        Err(Error::Sqlite(_))
    ));
    drop(store);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(latest(&store).bytes, b"original");
    assert_eq!(store.events_after(0, 10).unwrap().len(), 1);
    assert!(
        store
            .lookup("atelier", "alice", "garment-1", "two")
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .snapshot("atelier", "garment-1", Some("rev-2"))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("blobs/source"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn full_u64_sequences_round_trip_and_overflow_cannot_commit() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    let db = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    let high = 9_223_372_036_854_775_808_u64;
    db.execute(
        "UPDATE resources SET sequence=?1",
        [high.to_be_bytes().as_slice()],
    )
    .unwrap();
    db.execute(
        "UPDATE events SET cursor=?1",
        [high.to_be_bytes().as_slice()],
    )
    .unwrap();
    let receipt = store
        .submit(&submission("two", Some("rev-1"), b"next"))
        .unwrap();
    assert_eq!(receipt.sequence, Some(9_223_372_036_854_775_809));
    assert_eq!(receipt.event_cursor, Some(9_223_372_036_854_775_809));
    drop(store);
    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(latest(&store).sequence, 9_223_372_036_854_775_809);
    assert_eq!(
        store.events_after(high, 10).unwrap()[0].cursor,
        9_223_372_036_854_775_809
    );
    db.execute(
        "UPDATE resources SET sequence=?1",
        [u64::MAX.to_be_bytes().as_slice()],
    )
    .unwrap();
    assert!(matches!(
        store.submit(&submission(
            "overflow",
            Some("rev-9223372036854775809"),
            b"bad"
        )),
        Err(Error::SequenceExhausted)
    ));
    assert_eq!(latest(&store).bytes, b"next");
    assert!(
        store
            .lookup("atelier", "alice", "garment-1", "overflow")
            .unwrap()
            .is_none()
    );
}

#[test]
fn process_worker() {
    let Some(root) = std::env::var_os("ATELIER_STORE_TEST_ROOT") else {
        return;
    };
    let id = std::env::var("ATELIER_STORE_TEST_ID").unwrap();
    let mut store = Store::open(root).unwrap();
    let mut start = [0];
    std::io::Read::read_exact(&mut std::io::stdin(), &mut start).unwrap();
    store
        .submit(&submission(&id, Some("rev-1"), b"process snapshot"))
        .unwrap();
}

#[test]
fn separate_processes_share_transactional_identity_and_revision_protection() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    for equal in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        Store::open(dir.path())
            .unwrap()
            .submit(&submission("create", None, b"initial"))
            .unwrap();
        let mut children: Vec<_> = (0..2)
            .map(|i| {
                Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "process_worker", "--nocapture"])
                    .env("ATELIER_STORE_TEST_ROOT", dir.path())
                    .env(
                        "ATELIER_STORE_TEST_ID",
                        if equal || i == 0 { "op-a" } else { "op-b" },
                    )
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::inherit())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for child in &mut children {
            child.stdin.take().unwrap().write_all(b"!").unwrap();
        }
        for child in &mut children {
            assert!(child.wait().unwrap().success());
        }
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(latest(&store).sequence, 2);
        assert_eq!(store.events_after(0, 10).unwrap().len(), 2);
        if !equal {
            let a = store
                .lookup("atelier", "alice", "garment-1", "op-a")
                .unwrap()
                .unwrap();
            let b = store
                .lookup("atelier", "alice", "garment-1", "op-b")
                .unwrap()
                .unwrap();
            assert_ne!(a.status, b.status);
        }
    }
}

#[test]
fn invalid_current_revision_pointer_reports_corruption_instead_of_absence() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&submission("one", None, b"original")).unwrap();
    let db = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    db.execute("DELETE FROM revisions", []).unwrap();
    assert!(matches!(
        store.snapshot("atelier", "garment-1", None),
        Err(Error::CorruptMetadata(_))
    ));
}
