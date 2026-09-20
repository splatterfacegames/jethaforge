use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use tools_frontend_store::*;
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn historical(version: u32) -> (tempfile::TempDir, Connection) {
    let root = tempfile::tempdir().unwrap();
    let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
    let baseline = include_str!("../migrations/0001_baseline.sql");
    let runtime = include_str!("../migrations/0002_runtime.sql");
    db.execute_batch(baseline).unwrap();
    let seq = 9007199254740993u64.to_be_bytes();
    let sha = hash(b"old source\0bytes");
    std::fs::create_dir_all(root.path().join("blobs/source")).unwrap();
    std::fs::write(
        root.path().join("blobs/source").join(&sha),
        b"old source\0bytes",
    )
    .unwrap();
    db.execute(
        "INSERT INTO resources VALUES('n','r','rev-old',?1)",
        [seq.as_slice()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO revisions VALUES('n','r','rev-old',?1,?2,NULL,'old-op','a')",
        params![seq.as_slice(), sha],
    )
    .unwrap();
    db.execute("INSERT INTO receipts VALUES('n','a','r','old-op','old-catalog','old-kind','old-descriptor',X'000102',NULL,'rev-old',?1,?1,'succeeded',X'004455',NULL,NULL)",[seq.as_slice()]).unwrap();
    db.execute(
        "INSERT INTO events VALUES(?1,'n','r','a','old-op',NULL,'rev-old',?1)",
        [seq.as_slice()],
    )
    .unwrap();
    if version == 2 {
        db.execute_batch(runtime).unwrap();
        db.execute_batch(
            "CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, sha256 TEXT NOT NULL);",
        )
        .unwrap();
        for (n, text) in [(1, baseline), (2, runtime)] {
            db.execute(
                "INSERT INTO schema_migrations VALUES(?1,?2)",
                params![n, hash(text.as_bytes())],
            )
            .unwrap();
        }
        db.execute("INSERT INTO jobs(namespace,job_id,initial_attempt_id,current_attempt_id,generation,sequence,cancel_requested,executor_id,executor_version,bundle_sha256,catalog_revision,kind,input_descriptor,result_descriptor,parameters,fingerprint,wall_time_ms,memory_bytes,scratch_bytes,output_bytes,output_count,max_processes) VALUES('n','old-job','old-attempt','old-attempt',?1,?1,0,'executor','v1',?2,'catalog','kind','input','result',X'001122',X'0033',?1,?1,?1,?1,1,1)",params![seq.as_slice(),"0".repeat(64)]).unwrap();
        db.execute("INSERT INTO job_attempts(namespace,job_id,attempt_id,generation,controller_epoch,launch_id,observation,cleanup) VALUES('n','old-job','old-attempt',?1,?2,'launch:old-attempt','queued',0)",params![seq.as_slice(),0u64.to_be_bytes().as_slice()]).unwrap();
        db.execute(
            "INSERT INTO job_outbox VALUES('n','launch:old-attempt','old-attempt','pending',?1)",
            [0u64.to_be_bytes().as_slice()],
        )
        .unwrap();
    }
    (root, db)
}
#[test]
fn both_original_and_runtime_authorities_upgrade_without_reinterpreting_old_records() {
    for version in [1, 2] {
        let (root, db) = historical(version);
        let store = Store::open(root.path()).unwrap();
        let snapshot = store.snapshot("n", "r", None).unwrap().unwrap();
        assert_eq!(snapshot.bytes, b"old source\0bytes");
        assert_eq!(snapshot.sequence, 9007199254740993);
        let receipt = store.lookup("n", "a", "r", "old-op").unwrap().unwrap();
        assert_eq!(receipt.binding.descriptor, "old-descriptor");
        assert_eq!(receipt.binding.catalog_revision, "old-catalog");
        assert_eq!(receipt.result, b"\0DU");
        assert_eq!(receipt.sequence, Some(9007199254740993));
        assert_eq!(
            store.events_after(0, 2).unwrap()[0].cursor,
            9007199254740993
        );
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 4);
        for (n, expected) in [
            (
                1,
                "ef455e56db31918dfe6e5b13213c42b89f9903e5e6af856f530e9aded74b343b",
            ),
            (
                2,
                "39ee6ef0747a607b24b828b91adc76ee54dc824e18298f6e78fd18ccfff10e16",
            ),
        ] {
            let actual: String = db
                .query_row(
                    "SELECT sha256 FROM schema_migrations WHERE version=?1",
                    [n],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(actual, expected);
        }
        if version == 2 {
            let job = store.job("n", "old-job").unwrap().unwrap();
            assert_eq!(job.generation, 9007199254740993);
            assert_eq!(job.intent.parameters, b"\0\x11\x22");
            assert_eq!(job.observation, JobObservation::Queued);
            let result_binding: Option<String> = db
                .query_row(
                    "SELECT result_descriptor_sha256 FROM job_attempts",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(result_binding, None);
        }
        drop(store);
        Store::open(root.path()).unwrap();
    }
}
#[test]
fn a_runtime_database_with_an_unknown_artifact_relation_refuses_before_migration() {
    let (root, db) = historical(2);
    db.execute_batch(
        "CREATE TABLE artifacts(note TEXT);INSERT INTO artifacts VALUES('foreign relation');",
    )
    .unwrap();
    assert!(matches!(
        Store::open(root.path()),
        Err(Error::CorruptMetadata(_))
    ));
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2);
    let note: String = db
        .query_row("SELECT note FROM artifacts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(note, "foreign relation");
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE name='artifact_uploads'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
#[test]
fn a_runtime_database_with_an_unknown_source_publication_relation_refuses_before_migration() {
    for name in [
        "source_operation_publications",
        "source_operation_inputs",
        "source_operation_artifacts",
    ] {
        let (root, db) = historical(2);
        db.execute_batch(&format!(
            "CREATE TABLE {name}(note TEXT);INSERT INTO {name} VALUES('foreign relation');",
        ))
        .unwrap();
        assert!(
            matches!(Store::open(root.path()), Err(Error::CorruptMetadata(_))),
            "{name}"
        );
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM sqlite_schema WHERE name='artifacts'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
    let (root, db) = historical(2);
    db.execute_batch(include_str!("../migrations/0003_artifacts.sql"))
        .unwrap();
    let artifacts = include_str!("../migrations/0003_artifacts.sql");
    db.execute(
        "INSERT INTO schema_migrations VALUES(3,?1)",
        params![hash(artifacts.as_bytes())],
    )
    .unwrap();
    db.execute_batch(
        "CREATE TABLE source_operation_publications(note TEXT);INSERT INTO source_operation_publications VALUES('foreign relation');",
    )
    .unwrap();
    assert!(matches!(
        Store::open(root.path()),
        Err(Error::CorruptMetadata(_))
    ));
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 3);
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE name='source_operation_inputs'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
