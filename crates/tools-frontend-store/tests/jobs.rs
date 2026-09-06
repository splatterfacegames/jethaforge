use tools_frontend_store::*;

fn source(id: &str, revision: Option<&str>, bytes: &[u8]) -> Submission {
    Submission {
        namespace: "app".into(),
        actor: "operator".into(),
        resource: "document".into(),
        operation_id: id.into(),
        binding: Binding {
            catalog_revision: "source/v1".into(),
            kind: "source.edit/v1".into(),
            descriptor: "source-descriptor".into(),
        },
        semantic_identity: bytes.to_vec(),
        expected_revision: revision.map(str::to_owned),
        decision: Decision::Commit {
            snapshot: bytes.to_vec(),
            result: b"edited".to_vec(),
        },
    }
}
fn request(store: &Store, operation_id: &str, job_id: &str) -> JobSubmission {
    let snapshot = store.snapshot("app", "document", None).unwrap().unwrap();
    JobSubmission {
        operation: OperationIdentity {
            namespace: "app".into(),
            actor: "operator".into(),
            resource: "document".into(),
            operation_id: operation_id.into(),
            binding: Binding {
                catalog_revision: "jobs/v1".into(),
                kind: "decode/v1".into(),
                descriptor: "decode-descriptor".into(),
            },
            semantic_identity: operation_id.as_bytes().to_vec(),
            expected_revision: Some(snapshot.revision.clone()),
        },
        job: NewJob {
            job_id: job_id.into(),
            attempt_id: format!("{job_id}-attempt-1"),
            inputs: vec![RevisionPin {
                namespace: "app".into(),
                resource: "document".into(),
                revision: snapshot.revision,
                snapshot_sha256: snapshot.digest,
            }],
            artifacts: vec![],
            executor: ExecutorBinding {
                executor_id: "fixture".into(),
                executor_version: "1".into(),
                bundle_sha256: "a".repeat(64),
                catalog_revision: "worker/v1".into(),
                kind: "echo/v1".into(),
                input_descriptor: "b".repeat(64),
                result_descriptor: "c".repeat(64),
            },
            parameters: b"typed-parameters".to_vec(),
            semantic_fingerprint: b"fingerprint".to_vec(),
            budget: JobBudget {
                wall_time_ms: 1000,
                process_memory_bytes: 1048576,
                scratch_bytes: 1048576,
                output_bytes: 1048576,
                output_count: 4,
                max_processes: 2,
            },
        },
        source_commit: None,
        accepted_result: format!("accepted:{job_id}").into_bytes(),
    }
}
fn setup() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&source("create", None, b"original")).unwrap();
    (dir, store)
}
fn control(store: &Store, id: &str, job_id: &str, action: JobControl) -> ControlSubmission {
    let job = store.job("app", job_id).unwrap().unwrap();
    ControlSubmission {
        operation: OperationIdentity {
            namespace: "app".into(),
            actor: "operator".into(),
            resource: format!("job/{job_id}"),
            operation_id: id.into(),
            binding: Binding {
                catalog_revision: "jobs/v1".into(),
                kind: "control/v1".into(),
                descriptor: "control-descriptor".into(),
            },
            semantic_identity: id.as_bytes().to_vec(),
            expected_revision: Some(job.revision),
        },
        job_id: job_id.into(),
        control: action,
        accepted_result: format!("control:{id}").into_bytes(),
    }
}
fn finish(outcome: AttemptOutcome) -> Finalization {
    Finalization {
        outcome,
        result: b"typed-result".to_vec(),
        evidence: TerminationEvidence {
            process_identity: b"process-identity".to_vec(),
            exit_code: Some(0),
            process_tree_empty: true,
            reason: "observed exit".into(),
            observed_at_ms: 9007199254740993,
        },
        diagnostic: None,
    }
}

#[test]
fn admission_is_durable_and_replays_after_new_source_edits_without_changing_source() {
    let (dir, mut store) = setup();
    let req = request(&store, "launch", "job-1");
    let receipt = store.admit_job(&req).unwrap();
    assert_eq!(receipt.status, ReceiptStatus::Accepted);
    assert_eq!(receipt.output_revision, None);
    assert_eq!(
        store
            .snapshot("app", "document", None)
            .unwrap()
            .unwrap()
            .sequence,
        1
    );
    assert_eq!(store.events_after(0, 50).unwrap().len(), 1);
    assert_eq!(store.runtime_events_after("app", 0, 50).unwrap().len(), 1);
    store
        .submit(&source("edit", Some("rev-1"), b"new"))
        .unwrap();
    drop(store);
    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(store.admit_job(&req).unwrap(), receipt);
    let job = store.job("app", "job-1").unwrap().unwrap();
    assert_eq!(job.intent, req.job);
    assert_eq!(job.observation, JobObservation::Queued);
    assert_eq!(store.attempts("app", "job-1", 0, 50).unwrap().len(), 1);
    let mut changed = req;
    changed.operation.binding.descriptor.push('x');
    assert!(matches!(
        store.admit_job(&changed),
        Err(Error::IdempotencyConflict)
    ));
}

#[test]
fn job_outbox_receipt_and_optional_source_edit_roll_back_together() {
    let (dir, mut store) = setup();
    let mut req = request(&store, "launch", "job-1");
    req.source_commit = Some(PreparedSourceCommit {
        snapshot: b"new".to_vec(),
        result: b"edit".to_vec(),
    });
    let sql = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    sql.execute_batch("CREATE TRIGGER fail_job_receipt AFTER INSERT ON job_outbox WHEN NEW.attempt_id='job-1-attempt-1' BEGIN SELECT RAISE(ABORT,'injected'); END;").unwrap();
    assert!(matches!(store.admit_job(&req), Err(Error::Sqlite(_))));
    assert!(store.job("app", "job-1").unwrap().is_none());
    assert!(
        store
            .lookup("app", "operator", "document", "launch")
            .unwrap()
            .is_none()
    );
    assert_eq!(
        store
            .snapshot("app", "document", None)
            .unwrap()
            .unwrap()
            .sequence,
        1
    );
    assert!(store.runtime_events_after("app", 0, 20).unwrap().is_empty());
    assert_eq!(
        sql.query_row("SELECT COUNT(*) FROM job_outbox", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    sql.execute_batch("DROP TRIGGER fail_job_receipt").unwrap();
    let result = store.admit_job(&req).unwrap();
    assert_eq!(result.status, ReceiptStatus::Accepted);
    assert_eq!(result.output_revision.as_deref(), Some("rev-2"));
}

#[test]
fn stale_source_and_mismatched_revision_pin_are_rejected_without_jobs() {
    let (_dir, mut store) = setup();
    let mut req = request(&store, "launch", "job-1");
    req.job.inputs[0].snapshot_sha256 = "d".repeat(64);
    let rejected = store.admit_job(&req).unwrap();
    assert_eq!(rejected.status, ReceiptStatus::Rejected);
    assert_eq!(
        rejected.error_code.as_deref(),
        Some("INPUT_REVISION_MISMATCH")
    );
    assert!(store.job("app", "job-1").unwrap().is_none());
    let stale = request(&store, "stale", "job-2");
    store
        .submit(&source("edit", Some("rev-1"), b"new"))
        .unwrap();
    assert_eq!(
        store.admit_job(&stale).unwrap().error_code.as_deref(),
        Some("REVISION_CONFLICT")
    );
}

#[test]
fn completion_can_win_cancel_and_old_controls_never_target_retry() {
    let (_dir, mut store) = setup();
    let launch = request(&store, "launch", "job-1");
    let admitted = store.admit_job(&launch).unwrap();
    let host = store.begin_host_epoch("app", "host-1").unwrap();
    let claim = store.claim_launch(&host).unwrap().unwrap();
    store
        .record_started(&claim.attempt.fence, b"process-identity")
        .unwrap();
    store
        .record_candidate(&claim.attempt.fence, 1, b"candidate")
        .unwrap();
    let cancel = control(
        &store,
        "cancel",
        "job-1",
        JobControl::Cancel {
            attempt_id: claim.attempt.fence.attempt_id.clone(),
            generation: 1,
        },
    );
    assert_eq!(
        store.control_job(&cancel).unwrap().1,
        ControlDisposition::Requested
    );
    assert_eq!(
        store
            .finish_attempt(&claim.attempt.fence, &finish(AttemptOutcome::Succeeded))
            .unwrap(),
        FinishDisposition::Applied
    );
    assert_eq!(
        store.job("app", "job-1").unwrap().unwrap().outcome,
        Some(AttemptOutcome::Succeeded)
    );
    assert_eq!(
        store.control_job(&cancel).unwrap().1,
        ControlDisposition::Requested
    );
    assert_eq!(store.admit_job(&launch).unwrap(), admitted);
    let late = control(
        &store,
        "cancel-too-late",
        "job-1",
        JobControl::Cancel {
            attempt_id: claim.attempt.fence.attempt_id.clone(),
            generation: 1,
        },
    );
    assert_eq!(
        store.control_job(&late).unwrap().1,
        ControlDisposition::CancellationTooLate
    );
}

#[test]
fn retry_fences_old_results_and_stale_cancellation_then_preserves_history() {
    let (_dir, mut store) = setup();
    store
        .admit_job(&request(&store, "launch", "job-1"))
        .unwrap();
    let host = store.begin_host_epoch("app", "host-1").unwrap();
    let old = store.claim_launch(&host).unwrap().unwrap().attempt.fence;
    store.record_started(&old, b"process-identity").unwrap();
    let stale_cancel = control(
        &store,
        "stale-cancel",
        "job-1",
        JobControl::Cancel {
            attempt_id: old.attempt_id.clone(),
            generation: 1,
        },
    );
    store
        .finish_attempt(&old, &finish(AttemptOutcome::Failed))
        .unwrap();
    let retry = control(
        &store,
        "retry",
        "job-1",
        JobControl::Retry {
            prior_attempt_id: old.attempt_id.clone(),
            generation: 1,
            new_attempt_id: "attempt-2".into(),
        },
    );
    store.control_job(&retry).unwrap();
    assert_eq!(
        store
            .finish_attempt(&old, &finish(AttemptOutcome::Succeeded))
            .unwrap(),
        FinishDisposition::StaleAttempt
    );
    assert_eq!(
        store
            .control_job(&stale_cancel)
            .unwrap()
            .0
            .error_code
            .as_deref(),
        Some("REVISION_CONFLICT")
    );
    assert_eq!(
        store
            .job("app", "job-1")
            .unwrap()
            .unwrap()
            .current_attempt_id,
        "attempt-2"
    );
    assert_eq!(store.attempts("app", "job-1", 0, 10).unwrap().len(), 2);
    assert_eq!(
        store.control_job(&retry).unwrap().0.status,
        ReceiptStatus::Accepted
    );
}

#[test]
fn restart_requires_old_process_cleanup_before_another_launch() {
    let (_dir, mut store) = setup();
    store
        .admit_job(&request(&store, "launch-1", "job-1"))
        .unwrap();
    store
        .admit_job(&request(&store, "launch-2", "job-2"))
        .unwrap();
    let old_host = store.begin_host_epoch("app", "host-1").unwrap();
    let old = store
        .claim_launch(&old_host)
        .unwrap()
        .unwrap()
        .attempt
        .fence;
    store.record_started(&old, b"process-identity").unwrap();
    let current = store.begin_host_epoch("app", "host-2").unwrap();
    assert!(matches!(
        store.claim_launch(&old_host),
        Err(Error::StaleFence)
    ));
    assert!(store.claim_launch(&current).unwrap().is_none());
    assert_eq!(
        store
            .finish_attempt(&old, &finish(AttemptOutcome::Succeeded))
            .unwrap(),
        FinishDisposition::StaleAttempt
    );
    let mut evidence = finish(AttemptOutcome::Failed).evidence;
    evidence.process_tree_empty = false;
    assert!(store.recover_attempt(&current, &old, &evidence).is_err());
    evidence.process_tree_empty = true;
    store.recover_attempt(&current, &old, &evidence).unwrap();
    assert!(store.claim_launch(&current).unwrap().is_some());
}

#[test]
fn queued_cancel_never_launches_and_success_requires_actual_candidate_and_zero_exit() {
    let (_dir, mut store) = setup();
    store
        .admit_job(&request(&store, "launch-1", "job-1"))
        .unwrap();
    let cancel = control(
        &store,
        "cancel",
        "job-1",
        JobControl::Cancel {
            attempt_id: "job-1-attempt-1".into(),
            generation: 1,
        },
    );
    store.control_job(&cancel).unwrap();
    let host = store.begin_host_epoch("app", "host-1").unwrap();
    assert!(store.claim_launch(&host).unwrap().is_none());
    assert_eq!(
        store.job("app", "job-1").unwrap().unwrap().outcome,
        Some(AttemptOutcome::Cancelled)
    );
    store
        .admit_job(&request(&store, "launch-2", "job-2"))
        .unwrap();
    let fence = store.claim_launch(&host).unwrap().unwrap().attempt.fence;
    assert!(
        store
            .finish_attempt(&fence, &finish(AttemptOutcome::Succeeded))
            .is_err()
    );
    store.record_started(&fence, b"process-identity").unwrap();
    assert!(
        store
            .finish_attempt(&fence, &finish(AttemptOutcome::Succeeded))
            .is_err()
    );
    store
        .record_candidate(&fence, 9007199254740993, b"candidate")
        .unwrap();
    let mut result = finish(AttemptOutcome::Succeeded);
    result.evidence.exit_code = Some(5);
    assert!(store.finish_attempt(&fence, &result).is_err());
    result.evidence.exit_code = Some(0);
    assert_eq!(
        store.finish_attempt(&fence, &result).unwrap(),
        FinishDisposition::Applied
    );
    assert_eq!(
        store.finish_attempt(&fence, &result).unwrap(),
        FinishDisposition::ExactReplay
    );
    assert_eq!(
        store.attempts("app", "job-2", 0, 10).unwrap()[0].candidate_sequence,
        Some(9007199254740993)
    );
}

#[test]
fn job_sequences_preserve_unsigned_range_and_exhaustion_rolls_back_claim() {
    let (dir, mut store) = setup();
    store
        .admit_job(&request(&store, "launch", "job-1"))
        .unwrap();
    let db = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    let high = i64::MAX as u64 + 9;
    db.execute(
        "UPDATE jobs SET sequence=?1",
        [high.to_be_bytes().as_slice()],
    )
    .unwrap();
    db.execute(
        "UPDATE job_events SET cursor=?1",
        [high.to_be_bytes().as_slice()],
    )
    .unwrap();
    let host = store.begin_host_epoch("app", "host").unwrap();
    let claim = store.claim_launch(&host).unwrap().unwrap();
    assert_eq!(
        store.job("app", "job-1").unwrap().unwrap().sequence,
        high + 1
    );
    assert_eq!(
        store.runtime_events_after("app", high, 10).unwrap()[0].cursor,
        high + 1
    );
    store
        .record_started(&claim.attempt.fence, b"process-identity")
        .unwrap();
    db.execute(
        "UPDATE jobs SET sequence=?1",
        [u64::MAX.to_be_bytes().as_slice()],
    )
    .unwrap();
    assert!(matches!(
        store.record_candidate(&claim.attempt.fence, 1, b"candidate"),
        Err(Error::SequenceExhausted)
    ));
    assert!(
        store.attempts("app", "job-1", 0, 10).unwrap()[0]
            .candidate
            .is_none()
    );
}

#[test]
fn migration_preserves_original_database_receipts_indexes_and_triggers() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().unwrap();
    let blob_root = dir.path().join("blobs/source");
    std::fs::create_dir_all(&blob_root).unwrap();
    let digest = Sha256::digest(b"old bytes")
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    std::fs::write(blob_root.join(&digest), b"old bytes").unwrap();
    let db = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    db.execute_batch(include_str!("../migrations/0001_baseline.sql"))
        .unwrap();
    let sequence = 1u64.to_be_bytes();
    db.execute(
        "INSERT INTO resources VALUES('app','document','rev-1',?1)",
        [sequence.as_slice()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO revisions VALUES('app','document','rev-1',?1,?2,NULL,'original','operator')",
        rusqlite::params![sequence.as_slice(), digest],
    )
    .unwrap();
    db.execute("INSERT INTO receipts VALUES('app','operator','document','original','old/v1','edit/v1','old-descriptor',X'01',NULL,'rev-1',?1,?1,'succeeded',X'0203',NULL,NULL)",[sequence.as_slice()]).unwrap();
    db.execute_batch("CREATE INDEX original_receipt_kind ON receipts(kind); CREATE TRIGGER original_receipts_no_delete BEFORE DELETE ON receipts BEGIN SELECT RAISE(ABORT,'preserve'); END;").unwrap();
    drop(db);
    let store = Store::open(dir.path()).unwrap();
    let receipt = store
        .lookup("app", "operator", "document", "original")
        .unwrap()
        .unwrap();
    assert_eq!(receipt.result, vec![2, 3]);
    assert_eq!(receipt.binding.descriptor, "old-descriptor");
    assert_eq!(receipt.sequence, Some(1));
    assert_eq!(
        store
            .snapshot("app", "document", None)
            .unwrap()
            .unwrap()
            .bytes,
        b"old bytes"
    );
    let db = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    assert_eq!(db.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('original_receipt_kind','original_receipts_no_delete')",[],|r|r.get::<_,i64>(0)).unwrap(),2);
    assert!(db.execute("DELETE FROM receipts", []).is_err());
    drop(store);
    assert_eq!(
        Store::open(dir.path())
            .unwrap()
            .lookup("app", "operator", "document", "original")
            .unwrap(),
        Some(receipt)
    );
}

#[test]
fn job_process_worker() {
    let Some(root) = std::env::var_os("TOOLS_RUNTIME_STORE_TEST_ROOT") else {
        return;
    };
    let mut store = Store::open(&root).unwrap();
    let req = request(&store, "launch", "job-1");
    store.admit_job(&req).unwrap();
    let host = HostEpoch {
        namespace: "app".into(),
        value: 1,
        owner_id: "owner".into(),
    };
    if store.claim_launch(&host).unwrap().is_some() {
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(std::path::PathBuf::from(&root).join("one-launch"))
            .unwrap();
        file.sync_all().unwrap();
    }
}

#[test]
fn separate_processes_admit_one_job_and_claim_one_launch() {
    use std::process::{Command, Stdio};
    let (dir, mut store) = setup();
    store.begin_host_epoch("app", "owner").unwrap();
    let mut children: Vec<_> = (0..2)
        .map(|_| {
            let mut cmd = Command::new(std::env::current_exe().unwrap());
            cmd.args(["--exact", "job_process_worker", "--nocapture"])
                .env("TOOLS_RUNTIME_STORE_TEST_ROOT", dir.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            cmd.spawn().unwrap()
        })
        .collect();
    for child in children.drain(..) {
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert!(dir.path().join("one-launch").exists());
    assert_eq!(store.attempts("app", "job-1", 0, 20).unwrap().len(), 1);
    assert_eq!(store.runtime_events_after("app", 0, 20).unwrap().len(), 2);
}

#[test]
fn new_host_discovers_lost_attempts_and_old_host_cannot_change_observation() {
    let (_dir, mut store) = setup();
    store
        .admit_job(&request(&store, "launch", "job-1"))
        .unwrap();
    let old = store.begin_host_epoch("app", "host-1").unwrap();
    let fence = store.claim_launch(&old).unwrap().unwrap().attempt.fence;
    store.record_started(&fence, b"process-identity").unwrap();
    store.record_unreachable(&fence, b"transport lost").unwrap();
    assert_eq!(
        store.job("app", "job-1").unwrap().unwrap().observation,
        JobObservation::Unreachable
    );
    let new = store.begin_host_epoch("app", "host-2").unwrap();
    assert!(matches!(
        store.record_unreachable(&fence, b"late event"),
        Err(Error::StaleFence)
    ));
    assert!(matches!(
        store.recovery_attempts(&old, None, 10),
        Err(Error::StaleFence)
    ));
    let items = store.recovery_attempts(&new, None, 10).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].fence, fence);
    assert!(
        store
            .recovery_attempts(&new, Some(&fence.attempt_id), 10)
            .unwrap()
            .is_empty()
    );
    store
        .recover_attempt(&new, &fence, &finish(AttemptOutcome::Failed).evidence)
        .unwrap();
    assert!(store.recovery_attempts(&new, None, 10).unwrap().is_empty());
}
