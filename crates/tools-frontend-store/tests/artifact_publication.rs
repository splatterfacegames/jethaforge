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

fn started(store: &mut Store) -> (AttemptFence, JobSubmission) {
    let req = request(store, "launch", "job-1");
    assert_eq!(
        store.admit_job(&req).unwrap().status,
        ReceiptStatus::Accepted
    );
    let host = store.begin_host_epoch("app", "fixture-host").unwrap();
    let fence = store.claim_launch(&host).unwrap().unwrap().attempt.fence;
    store.record_started(&fence, b"process-identity").unwrap();
    store.record_candidate(&fence, 1, b"candidate").unwrap();
    (fence, req)
}
fn binding() -> ResultBinding {
    ResultBinding {
        catalog_revision: "worker/v1".into(),
        kind: "actual-result/v1".into(),
        descriptor_sha256: "c".repeat(64),
        root: "FixtureResult".into(),
    }
}
fn packet(store: &Store, id: &str, bytes: &[u8]) -> ArtifactFinalization {
    ArtifactFinalization {
        finalization: finish(AttemptOutcome::Succeeded),
        result_binding: Some(binding()),
        outputs: vec![VerifiedOutput {
            artifact_id: id.into(),
            published: store
                .artifact_io()
                .unwrap()
                .publish_verified_stream(&mut &bytes[..], bytes.len() as u64, None)
                .unwrap(),
            kind: "mesh/v1".into(),
            media_type: "application/octet-stream".into(),
            verified_media_type: None,
            descriptor: Some("d".repeat(64)),
            partial: false,
        }],
    }
}
fn upload(store: &mut Store) -> ArtifactDescriptor {
    store
        .begin_upload(&UploadSpec {
            namespace: "app".into(),
            actor: "operator".into(),
            upload_id: "upload".into(),
            declared_bytes: 3,
            maximum_bytes: 3,
            expected_sha256: None,
            original_name: "original".into(),
            declared_media_type: "application/octet-stream".into(),
        })
        .unwrap();
    store
        .append_upload("app", "operator", "upload", 0, b"abc")
        .unwrap();
    store
        .seal_upload("app", "operator", "upload", "input")
        .unwrap()
}

#[test]
fn raw_blob_is_not_an_artifact_pin_and_registered_pins_match_all_fields() {
    let (_dir, mut store) = setup();
    let sha = store.publish_artifact(b"abc").unwrap();
    let mut req = request(&store, "raw", "raw-job");
    req.job.artifacts = vec![ArtifactInput {
        key: ArtifactKey {
            namespace: "app".into(),
            artifact_id: "input".into(),
        },
        blob: BlobRef {
            sha256: sha,
            byte_count: 3,
        },
    }];
    let refused = store.admit_job(&req).unwrap();
    assert_eq!(refused.status, ReceiptStatus::Rejected);
    assert_eq!(refused.error_code.as_deref(), Some("ARTIFACT_UNAVAILABLE"));
    let descriptor = upload(&mut store);
    for (index, field) in ["namespace", "id", "hash", "size"].iter().enumerate() {
        let mut altered = request(
            &store,
            &format!("wrong-{index}"),
            &format!("wrong-job-{index}"),
        );
        let mut pin = ArtifactInput {
            key: descriptor.key.clone(),
            blob: descriptor.blob.clone(),
        };
        match *field {
            "namespace" => pin.key.namespace = "other".into(),
            "id" => pin.key.artifact_id = "other".into(),
            "hash" => pin.blob.sha256 = "e".repeat(64),
            _ => pin.blob.byte_count += 1,
        }
        altered.job.artifacts = vec![pin];
        assert_eq!(
            store.admit_job(&altered).unwrap().status,
            ReceiptStatus::Rejected
        );
    }
    let mut accepted = request(&store, "valid", "valid-job");
    accepted.job.artifacts = vec![ArtifactInput {
        key: descriptor.key,
        blob: descriptor.blob,
    }];
    let receipt = store.admit_job(&accepted).unwrap();
    assert_eq!(receipt.status, ReceiptStatus::Accepted);
    store
        .submit(&source("edit", Some("rev-1"), b"changed"))
        .unwrap();
    accepted.job.artifacts[0].key.artifact_id = "missing".into();
    assert_eq!(store.admit_job(&accepted).unwrap(), receipt);
}

#[test]
fn finalization_persists_ordered_outputs_binding_and_old_source_pins_atomically() {
    let (dir, mut store) = setup();
    let (fence, req) = started(&mut store);
    store
        .submit(&source("edit", Some("rev-1"), b"changed"))
        .unwrap();
    let source_before = store.snapshot("app", "document", None).unwrap().unwrap();
    let source_events = store.events_after(0, 100).unwrap();
    let mut value = packet(&store, "result-a", b"first");
    value
        .outputs
        .extend(packet(&store, "result-b", b"second").outputs);
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
        FinishDisposition::Applied
    );
    let outputs = store.attempt_artifacts("app", &fence.attempt_id).unwrap();
    assert_eq!(outputs.len(), 2);
    for (index, output) in outputs.iter().enumerate() {
        assert_eq!(output.key.artifact_id, value.outputs[index].artifact_id);
        assert_eq!(output.blob, *value.outputs[index].published.blob());
        assert_eq!(output.sources, req.job.inputs);
        assert_eq!(
            output.producer_attempt.as_deref(),
            Some(fence.attempt_id.as_str())
        );
        assert!(!output.partial);
    }
    assert_eq!(
        store
            .attempt_result_binding("app", &fence.attempt_id)
            .unwrap(),
        Some(binding())
    );
    assert_eq!(
        store.snapshot("app", "document", None).unwrap().unwrap(),
        source_before
    );
    assert_eq!(store.events_after(0, 100).unwrap(), source_events);
    assert_eq!(
        store
            .runtime_events_after("app", 0, 100)
            .unwrap()
            .iter()
            .filter(|e| e.kind == "finished")
            .count(),
        1
    );
    let sql = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    assert_eq!(
        sql.query_row("SELECT state FROM job_outbox", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "finished"
    );
    drop(store);
    let mut reopened = Store::open(dir.path()).unwrap();
    let mut replay = packet(&reopened, "result-a", b"first");
    replay
        .outputs
        .extend(packet(&reopened, "result-b", b"second").outputs);
    assert_eq!(
        reopened
            .finish_attempt_with_artifacts(&fence, &replay)
            .unwrap(),
        FinishDisposition::ExactReplay
    );
    assert_eq!(
        reopened
            .finish_attempt(&fence, &replay.finalization)
            .unwrap(),
        FinishDisposition::AlreadyTerminal
    );
    replay.outputs.swap(0, 1);
    assert_eq!(
        reopened
            .finish_attempt_with_artifacts(&fence, &replay)
            .unwrap(),
        FinishDisposition::AlreadyTerminal
    );
}

#[test]
fn invalid_output_packets_and_stale_fences_leave_no_descriptor_or_terminal_effects() {
    let (_dir, mut store) = setup();
    let (fence, _) = started(&mut store);
    let (_other_dir, other) = setup();
    for mode in 0..8 {
        let mut value = packet(&store, "result", b"bytes");
        match mode {
            0 => value.result_binding = None,
            1 => value
                .result_binding
                .as_mut()
                .unwrap()
                .catalog_revision
                .push('x'),
            2 => value.result_binding.as_mut().unwrap().descriptor_sha256 = "b".repeat(64),
            3 => value.outputs[0].partial = true,
            4 => value
                .outputs
                .extend(packet(&store, "result", b"other").outputs),
            5 => value.outputs = packet(&other, "foreign", b"bytes").outputs,
            6 => value.outputs[0].artifact_id = "../escape".into(),
            _ => value.outputs[0].media_type = "x".repeat(8193),
        }
        assert!(
            store.finish_attempt_with_artifacts(&fence, &value).is_err(),
            "mode {mode}"
        );
        assert!(
            store
                .attempt_artifacts("app", &fence.attempt_id)
                .unwrap()
                .is_empty()
        );
        assert_eq!(store.job("app", "job-1").unwrap().unwrap().outcome, None);
    }
    let value = packet(&store, "result", b"bytes");
    for field in 0..3 {
        let mut stale = fence.clone();
        match field {
            0 => stale.generation += 1,
            1 => stale.controller_epoch += 1,
            _ => stale.launch_id.push('x'),
        }
        assert_eq!(
            store.finish_attempt_with_artifacts(&stale, &value).unwrap(),
            FinishDisposition::StaleAttempt
        );
    }
}

#[test]
fn partial_failure_outputs_are_inspectable_but_cannot_be_job_inputs() {
    let (_dir, mut store) = setup();
    let (fence, _) = started(&mut store);
    let mut value = packet(&store, "partial", b"partial");
    value.finalization.outcome = AttemptOutcome::Failed;
    value.outputs[0].partial = true;
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
        FinishDisposition::Applied
    );
    let descriptor = store
        .attempt_artifacts("app", &fence.attempt_id)
        .unwrap()
        .remove(0);
    assert!(descriptor.partial);
    let mut req = request(&store, "partial-input", "job-partial");
    req.job.artifacts = vec![ArtifactInput {
        key: descriptor.key,
        blob: descriptor.blob,
    }];
    assert_eq!(
        store.admit_job(&req).unwrap().status,
        ReceiptStatus::Rejected
    );
}

#[test]
fn a_descriptor_or_terminal_transaction_fault_rolls_back_all_relational_effects() {
    for trigger in [
        "CREATE TRIGGER injected AFTER INSERT ON artifact_sources BEGIN SELECT RAISE(ABORT,'source-row'); END;",
        "CREATE TRIGGER injected AFTER UPDATE OF outcome ON job_attempts BEGIN SELECT RAISE(ABORT,'terminal'); END;",
        "CREATE TRIGGER injected AFTER INSERT ON job_events WHEN NEW.kind='finished' BEGIN SELECT RAISE(ABORT,'event'); END;",
    ] {
        let (dir, mut store) = setup();
        let (fence, _) = started(&mut store);
        let value = packet(&store, "result", b"bytes");
        let sql = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
        sql.execute_batch(trigger).unwrap();
        assert!(matches!(
            store.finish_attempt_with_artifacts(&fence, &value),
            Err(Error::Sqlite(_))
        ));
        for table in ["artifacts", "artifact_sources", "job_attempt_outputs"] {
            assert_eq!(
                sql.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                0
            );
        }
        assert_eq!(store.job("app", "job-1").unwrap().unwrap().outcome, None);
        assert_eq!(
            store
                .attempt_result_binding("app", &fence.attempt_id)
                .unwrap(),
            None
        );
        assert!(
            store
                .runtime_events_after("app", 0, 100)
                .unwrap()
                .iter()
                .all(|e| e.kind != "finished")
        );
        sql.execute_batch("DROP TRIGGER injected").unwrap();
        assert_eq!(
            store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
            FinishDisposition::Applied
        );
    }
}

#[test]
fn cancellation_and_retry_keep_output_ownership_on_the_winning_attempt() {
    let (_dir, mut store) = setup();
    let (fence, _) = started(&mut store);
    let cancel = control(
        &store,
        "cancel",
        "job-1",
        JobControl::Cancel {
            attempt_id: fence.attempt_id.clone(),
            generation: fence.generation,
        },
    );
    store.control_job(&cancel).unwrap();
    let mut value = packet(&store, "partial", b"partial");
    value.finalization.outcome = AttemptOutcome::Cancelled;
    value.outputs[0].partial = true;
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
        FinishDisposition::Applied
    );
    let retry = control(
        &store,
        "retry",
        "job-1",
        JobControl::Retry {
            prior_attempt_id: fence.attempt_id.clone(),
            generation: 1,
            new_attempt_id: "attempt-2".into(),
        },
    );
    store.control_job(&retry).unwrap();
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
        FinishDisposition::StaleAttempt
    );
    assert_eq!(
        store
            .attempt_artifacts("app", &fence.attempt_id)
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .attempt_artifacts("app", "attempt-2")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn aggregate_host_and_job_limits_and_artifact_collisions_refuse_before_any_effect() {
    let (dir, mut store) = setup();
    upload(&mut store);
    let (fence, _) = started(&mut store);
    let collision = packet(&store, "input", b"abc");
    assert!(matches!(
        store.finish_attempt_with_artifacts(&fence, &collision),
        Err(Error::IdempotencyConflict)
    ));
    let mut excessive = packet(&store, "one", b"a");
    for id in ["two", "three", "four", "five"] {
        excessive.outputs.extend(packet(&store, id, b"a").outputs);
    }
    assert!(
        store
            .finish_attempt_with_artifacts(&fence, &excessive)
            .is_err()
    );
    let excessive_bytes = packet(&store, "big", &vec![0; 1048577]);
    assert!(
        store
            .finish_attempt_with_artifacts(&fence, &excessive_bytes)
            .is_err()
    );
    drop(store);
    let mut store = Store::open_with_artifact_limits(
        dir.path(),
        ArtifactLimits {
            job_output_bytes: 5,
            ..ArtifactLimits::default()
        },
    )
    .unwrap();
    let mut total = packet(&store, "one", b"abc");
    total.outputs.extend(packet(&store, "two", b"abc").outputs);
    assert!(store.finish_attempt_with_artifacts(&fence, &total).is_err());
    assert!(
        store
            .attempt_artifacts("app", &fence.attempt_id)
            .unwrap()
            .is_empty()
    );
    total.outputs.pop();
    total.outputs.extend(packet(&store, "two", b"ab").outputs);
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &total).unwrap(),
        FinishDisposition::Applied
    );
    assert_eq!(
        store
            .attempt_artifacts("app", &fence.attempt_id)
            .unwrap()
            .iter()
            .map(|d| d.blob.byte_count)
            .sum::<u64>(),
        5
    );
}

#[test]
fn terminal_replay_compares_every_output_field_and_binding_and_completion_can_win_cancel() {
    let (_dir, mut store) = setup();
    let (fence, _) = started(&mut store);
    let value = packet(&store, "result", b"bytes");
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
        FinishDisposition::Applied
    );
    for mode in 0..13 {
        let mut altered = packet(&store, "result", b"bytes");
        match mode {
            0 => altered.outputs[0].artifact_id.push('x'),
            1 => altered.outputs[0].kind.push('x'),
            2 => altered.outputs[0].media_type.push('x'),
            3 => altered.outputs[0].verified_media_type = Some("application/octet-stream".into()),
            4 => altered.outputs[0].descriptor = None,
            5 => altered.outputs[0].partial = true,
            6 => altered.outputs = packet(&store, "result", b"other").outputs,
            7 => altered.result_binding.as_mut().unwrap().kind.push('x'),
            8 => altered.result_binding.as_mut().unwrap().root.push('x'),
            9 => altered.result_binding = None,
            10 => altered.finalization.result.push(0),
            11 => altered.finalization.evidence.observed_at_ms += 1,
            _ => altered.outputs.clear(),
        }
        assert_eq!(
            store
                .finish_attempt_with_artifacts(&fence, &altered)
                .unwrap(),
            FinishDisposition::AlreadyTerminal,
            "mode {mode}"
        );
    }
    let cancel = control(
        &store,
        "too-late",
        "job-1",
        JobControl::Cancel {
            attempt_id: fence.attempt_id.clone(),
            generation: fence.generation,
        },
    );
    assert_eq!(
        store.control_job(&cancel).unwrap().1,
        ControlDisposition::CancellationTooLate
    );
    assert_eq!(
        store.job("app", "job-1").unwrap().unwrap().outcome,
        Some(AttemptOutcome::Succeeded)
    );
    assert_eq!(
        store
            .attempt_artifacts("app", &fence.attempt_id)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn failed_attempt_requires_partial_outputs_and_legacy_completion_stays_compatible() {
    let (_dir, mut store) = setup();
    let (fence, _) = started(&mut store);
    let mut value = packet(&store, "result", b"bytes");
    value.finalization.outcome = AttemptOutcome::Failed;
    assert!(store.finish_attempt_with_artifacts(&fence, &value).is_err());
    value.outputs.clear();
    value.result_binding = None;
    assert_eq!(
        store.finish_attempt(&fence, &value.finalization).unwrap(),
        FinishDisposition::Applied
    );
    assert_eq!(
        store.finish_attempt(&fence, &value.finalization).unwrap(),
        FinishDisposition::ExactReplay
    );
    assert_eq!(
        store.finish_attempt_with_artifacts(&fence, &value).unwrap(),
        FinishDisposition::ExactReplay
    );
    assert!(
        store
            .attempt_artifacts("app", &fence.attempt_id)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store
            .attempt_result_binding("app", &fence.attempt_id)
            .unwrap(),
        None
    );
}

#[test]
fn publication_process_worker() {
    let Ok(root) = std::env::var("ARTIFACT_FINALIZE_PROCESS_ROOT") else {
        return;
    };
    let mode = std::env::var("ARTIFACT_FINALIZE_PROCESS_MODE").unwrap();
    let slot = std::env::var("ARTIFACT_FINALIZE_PROCESS_SLOT").unwrap();
    let mut store = Store::open(&root).unwrap();
    let fence = store
        .attempts("app", "job-1", 0, 10)
        .unwrap()
        .remove(0)
        .fence;
    let mut value = packet(&store, &mode, mode.as_bytes());
    if mode == "cancelled" {
        value.finalization.outcome = AttemptOutcome::Cancelled;
        value.outputs[0].partial = true;
    }
    let directory = std::path::Path::new(&root);
    std::fs::write(directory.join(format!("ready-{slot}")), b"ready").unwrap();
    while !directory.join("release-finalizers").exists() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let result = store.finish_attempt_with_artifacts(&fence, &value).unwrap();
    std::fs::write(
        directory.join(format!("result-{slot}")),
        format!("{result:?}"),
    )
    .unwrap();
}

#[test]
fn separate_processes_reconcile_equal_and_competing_finalization_without_leaking_loser_outputs() {
    for modes in [["succeeded", "succeeded"], ["succeeded", "cancelled"]] {
        let (dir, mut store) = setup();
        let (fence, _) = started(&mut store);
        let mut children = Vec::new();
        for (slot, mode) in modes.iter().enumerate() {
            children.push(
                std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "publication_process_worker", "--nocapture"])
                    .env("ARTIFACT_FINALIZE_PROCESS_ROOT", dir.path())
                    .env("ARTIFACT_FINALIZE_PROCESS_MODE", mode)
                    .env("ARTIFACT_FINALIZE_PROCESS_SLOT", slot.to_string())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::inherit())
                    .spawn()
                    .unwrap(),
            );
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while !(dir.path().join("ready-0").exists() && dir.path().join("ready-1").exists()) {
            if std::time::Instant::now() > deadline {
                for child in &mut children {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                panic!("owned finalizer processes did not reach barrier");
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        std::fs::write(dir.path().join("release-finalizers"), b"go").unwrap();
        for child in &mut children {
            assert!(child.wait().unwrap().success());
        }
        let mut outcomes = [
            std::fs::read_to_string(dir.path().join("result-0")).unwrap(),
            std::fs::read_to_string(dir.path().join("result-1")).unwrap(),
        ];
        outcomes.sort();
        assert_eq!(
            outcomes,
            if modes[0] == modes[1] {
                ["Applied", "ExactReplay"]
            } else {
                ["AlreadyTerminal", "Applied"]
            }
        );
        let outputs = store.attempt_artifacts("app", &fence.attempt_id).unwrap();
        assert_eq!(outputs.len(), 1);
        let sql = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
        assert_eq!(
            sql.query_row("SELECT COUNT(*) FROM artifacts", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .runtime_events_after("app", 0, 100)
                .unwrap()
                .iter()
                .filter(|e| e.kind == "finished")
                .count(),
            1
        );
        assert_eq!(
            outputs[0].partial,
            store.job("app", "job-1").unwrap().unwrap().outcome == Some(AttemptOutcome::Cancelled)
        );
    }
}
