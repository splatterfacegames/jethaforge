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

fn limits() -> SourceArtifactLimits {
    SourceArtifactLimits {
        maximum_outputs: 4,
        maximum_total_bytes: 64,
    }
}
fn packet(
    store: &Store,
    operation: &str,
    revision: Option<&str>,
    id: &str,
    inputs: Vec<RevisionPin>,
) -> SourceArtifactSubmission {
    let published = store
        .artifact_io()
        .unwrap()
        .publish_verified_stream(&mut &b"artifact"[..], 8, None)
        .unwrap();
    let descriptor = ArtifactDescriptor {
        key: ArtifactKey {
            namespace: "app".into(),
            artifact_id: id.into(),
        },
        blob: published.blob().clone(),
        original_name: None,
        declared_media_type: "application/octet-stream".into(),
        verified_media_type: None,
        producer_attempt: None,
        sources: inputs.clone(),
        kind: Some("mesh/v1".into()),
        descriptor: Some("d".repeat(64)),
        partial: false,
    };
    SourceArtifactSubmission {
        submission: source(operation, revision, operation.as_bytes()),
        inputs,
        outputs: vec![SourceArtifactOutput {
            descriptor,
            published,
        }],
        result_binding: Some(ResultBinding {
            catalog_revision: "result/v1".into(),
            kind: "actual-result/v1".into(),
            descriptor_sha256: "c".repeat(64),
            root: "FixtureResult".into(),
        }),
    }
}
fn pin(store: &Store, resource: &str, revision: Option<&str>) -> RevisionPin {
    let snapshot = store.snapshot("app", resource, revision).unwrap().unwrap();
    RevisionPin {
        namespace: "app".into(),
        resource: resource.into(),
        revision: snapshot.revision,
        snapshot_sha256: snapshot.digest,
    }
}

#[test]
fn create_reopen_and_edit_with_historical_auxiliary_inputs_preserves_atomic_publication() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut create = packet(&store, "create", None, "first", vec![]);
    create
        .outputs
        .extend(packet(&store, "unused", None, "second", vec![]).outputs);
    let receipt = store.submit_with_artifacts(&create, &limits()).unwrap();
    assert_eq!(receipt.status, ReceiptStatus::Succeeded);
    assert_eq!(receipt.result, b"edited");
    let recorded = store
        .source_artifact_publication("app", "operator", "document", "create")
        .unwrap()
        .unwrap();
    assert_eq!(
        recorded.outputs,
        create
            .outputs
            .iter()
            .map(|o| o.descriptor.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(recorded.result_binding, create.result_binding.unwrap());
    drop(store);
    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(
        store
            .source_artifact_publication("app", "operator", "document", "create")
            .unwrap(),
        Some(recorded)
    );
    let mut auxiliary = source("aux-create", None, b"aux-old");
    auxiliary.resource = "auxiliary".into();
    store.submit(&auxiliary).unwrap();
    let historical = pin(&store, "auxiliary", None);
    auxiliary.operation_id = "aux-edit".into();
    auxiliary.expected_revision = Some("rev-1".into());
    auxiliary.semantic_identity = b"aux-new".to_vec();
    auxiliary.decision = Decision::Commit {
        snapshot: b"aux-new".to_vec(),
        result: vec![],
    };
    store.submit(&auxiliary).unwrap();
    let own = pin(&store, "document", None);
    let edit = packet(
        &store,
        "edit",
        Some("rev-1"),
        "third",
        vec![historical.clone(), own.clone()],
    );
    assert_eq!(
        store
            .submit_with_artifacts(&edit, &limits())
            .unwrap()
            .output_revision
            .as_deref(),
        Some("rev-2")
    );
    let published = store
        .source_artifact_publication("app", "operator", "document", "edit")
        .unwrap()
        .unwrap();
    assert_eq!(published.inputs, vec![historical, own]);
    assert_eq!(published.outputs[0].sources, published.inputs);
    assert_eq!(store.events_after(0, 100).unwrap().len(), 4);
    assert!(
        store
            .runtime_events_after("app", 0, 100)
            .unwrap()
            .is_empty()
    );
    let sql = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    for table in ["jobs", "job_attempts", "job_outbox"] {
        assert_eq!(
            sql.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}

#[test]
fn exact_source_replay_precedes_all_recomputed_outputs_decisions_pins_and_policy() {
    let dir = tempfile::tempdir().unwrap();
    let other_dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let other = Store::open(other_dir.path()).unwrap();
    let create = packet(&store, "create", None, "first", vec![]);
    let receipt = store.submit_with_artifacts(&create, &limits()).unwrap();
    let original = store
        .source_artifact_publication("app", "operator", "document", "create")
        .unwrap();
    store
        .submit(&source("edit", Some("rev-1"), b"new"))
        .unwrap();
    let mut replay = packet(&other, "create", None, "foreign", vec![]);
    replay.outputs[0].descriptor.partial = true;
    replay.outputs[0].descriptor.key.namespace = "wrong".into();
    replay.inputs.push(RevisionPin {
        namespace: "invalid".into(),
        resource: "missing".into(),
        revision: "none".into(),
        snapshot_sha256: "invalid".into(),
    });
    replay.result_binding = None;
    replay.submission.decision = Decision::Reject {
        code: "RECOMPUTED".into(),
        detail: "different".into(),
    };
    let invalid_limits = SourceArtifactLimits {
        maximum_outputs: 0,
        maximum_total_bytes: 0,
    };
    assert_eq!(
        store
            .submit_with_artifacts(&replay, &invalid_limits)
            .unwrap(),
        receipt
    );
    replay.outputs.clear();
    assert_eq!(
        store
            .submit_with_artifacts(&replay, &invalid_limits)
            .unwrap(),
        receipt
    );
    assert_eq!(store.submit(&replay.submission).unwrap(), receipt);
    assert_eq!(
        store
            .source_artifact_publication("app", "operator", "document", "create")
            .unwrap(),
        original
    );
    replay.submission.semantic_identity.push(0);
    assert!(matches!(
        store.submit_with_artifacts(&replay, &invalid_limits),
        Err(Error::IdempotencyConflict)
    ));
}

#[test]
fn missing_wrong_duplicate_and_proposed_source_pins_are_durable_rejections() {
    for mode in 0..4 {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        store.submit(&source("create", None, b"original")).unwrap();
        let mut inputs = vec![pin(&store, "document", None)];
        match mode {
            0 => inputs.clear(),
            1 => inputs[0].snapshot_sha256 = "e".repeat(64),
            2 => inputs.push(inputs[0].clone()),
            _ => inputs[0].revision = "rev-2".into(),
        }
        let value = packet(&store, "edit", Some("rev-1"), "output", inputs);
        let receipt = store.submit_with_artifacts(&value, &limits()).unwrap();
        assert_eq!(receipt.status, ReceiptStatus::Rejected, "mode {mode}");
        assert_eq!(
            receipt.error_code.as_deref(),
            Some("INPUT_REVISION_MISMATCH")
        );
        assert_eq!(
            store.submit_with_artifacts(&value, &limits()).unwrap(),
            receipt
        );
        assert_eq!(
            store
                .snapshot("app", "document", None)
                .unwrap()
                .unwrap()
                .revision,
            "rev-1"
        );
        assert!(
            store
                .artifact_descriptor(&value.outputs[0].descriptor.key)
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .source_artifact_publication("app", "operator", "document", "edit")
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn stale_and_explicit_rejections_ignore_candidate_artifacts_and_malformed_policy() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.submit(&source("create", None, b"original")).unwrap();
    let mut value = packet(&store, "stale", None, "output", vec![]);
    value.result_binding = None;
    let invalid = SourceArtifactLimits {
        maximum_outputs: 0,
        maximum_total_bytes: 0,
    };
    assert_eq!(
        store
            .submit_with_artifacts(&value, &invalid)
            .unwrap()
            .error_code
            .as_deref(),
        Some("REVISION_CONFLICT")
    );
    value.submission = source("refused", Some("rev-1"), b"refused");
    value.submission.decision = Decision::Reject {
        code: "DOMAIN_REFUSAL".into(),
        detail: "fixture".into(),
    };
    assert_eq!(
        store
            .submit_with_artifacts(&value, &invalid)
            .unwrap()
            .error_code
            .as_deref(),
        Some("DOMAIN_REFUSAL")
    );
    assert!(
        store
            .artifact_descriptor(&value.outputs[0].descriptor.key)
            .unwrap()
            .is_none()
    );
    assert_eq!(store.events_after(0, 100).unwrap().len(), 1);
}

#[test]
fn equal_descriptor_reuse_is_allowed_but_changed_identity_rolls_back_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let original = packet(&store, "create", None, "same", vec![]);
    store.submit_with_artifacts(&original, &limits()).unwrap();
    let mut reuse = packet(&store, "aux-create", None, "same", vec![]);
    reuse.submission.resource = "auxiliary".into();
    assert_eq!(
        store
            .submit_with_artifacts(&reuse, &limits())
            .unwrap()
            .status,
        ReceiptStatus::Succeeded
    );
    let mut collision = packet(&store, "other-create", None, "same", vec![]);
    collision.submission.resource = "other".into();
    collision.outputs[0].descriptor.original_name = Some("changed".into());
    assert!(matches!(
        store.submit_with_artifacts(&collision, &limits()),
        Err(Error::IdempotencyConflict)
    ));
    assert!(store.snapshot("app", "other", None).unwrap().is_none());
    assert!(
        store
            .lookup("app", "operator", "other", "other-create")
            .unwrap()
            .is_none()
    );
    assert_eq!(
        store
            .artifact_descriptor(&original.outputs[0].descriptor.key)
            .unwrap(),
        Some(original.outputs[0].descriptor.clone())
    );
}

#[test]
fn descriptor_source_receipt_event_and_association_faults_roll_back_together() {
    for trigger in [
        "CREATE TRIGGER injected AFTER INSERT ON artifacts BEGIN SELECT RAISE(ABORT,'descriptor'); END;",
        "CREATE TRIGGER injected AFTER INSERT ON receipts WHEN NEW.operation_id='create' BEGIN SELECT RAISE(ABORT,'receipt'); END;",
        "CREATE TRIGGER injected AFTER INSERT ON source_operation_artifacts BEGIN SELECT RAISE(ABORT,'association'); END;",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let value = packet(&store, "create", None, "output", vec![]);
        let sql = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
        sql.execute_batch(trigger).unwrap();
        assert!(matches!(
            store.submit_with_artifacts(&value, &limits()),
            Err(Error::Sqlite(_))
        ));
        for table in [
            "artifacts",
            "artifact_sources",
            "source_operation_publications",
            "source_operation_artifacts",
            "source_operation_inputs",
            "resources",
            "revisions",
            "receipts",
            "events",
        ] {
            assert_eq!(
                sql.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                0,
                "{table}"
            );
        }
        sql.execute_batch("DROP TRIGGER injected").unwrap();
        assert_eq!(
            store
                .submit_with_artifacts(&value, &limits())
                .unwrap()
                .status,
            ReceiptStatus::Succeeded
        );
    }
}
