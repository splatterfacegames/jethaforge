use rusqlite::Connection;
use tools_frontend_store::{Error, Store};

fn legacy() -> (tempfile::TempDir, Connection) {
    let root = tempfile::tempdir().unwrap();
    let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
    db.execute_batch(include_str!("../migrations/0001_baseline.sql"))
        .unwrap();
    db.execute_batch("INSERT INTO receipts(namespace,actor,resource,operation_id,catalog_revision,kind,descriptor,semantic_identity,status,result) VALUES('app','actor','resource','operation','v1','edit','descriptor',X'01','rejected',X'02');").unwrap();
    (root, db)
}

fn schema(db: &Connection) -> Vec<(String, String, String)> {
    db.prepare("SELECT type,name,sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY type,name")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

#[test]
fn legacy_receipt_view_is_refused_without_rewriting_or_stamping_schema() {
    let (root, db) = legacy();
    db.execute_batch(
        "CREATE VIEW receipt_audit_view AS SELECT namespace,operation_id FROM receipts;",
    )
    .unwrap();
    let original = schema(&db);
    assert!(
        matches!(Store::open(root.path()), Err(Error::CorruptMetadata(_))),
        "unsupported dependent view must be refused before DDL"
    );
    assert_eq!(schema(&db), original);
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM receipt_audit_view", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn legacy_cascading_receipt_reference_is_refused_without_deleting_rows() {
    let (root, db) = legacy();
    db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE receipt_audit(namespace TEXT,actor TEXT,resource TEXT,operation_id TEXT,note TEXT,FOREIGN KEY(namespace,actor,resource,operation_id) REFERENCES receipts(namespace,actor,resource,operation_id) ON DELETE CASCADE); INSERT INTO receipt_audit VALUES('app','actor','resource','operation','keep this evidence');").unwrap();
    let original = schema(&db);
    assert!(
        matches!(Store::open(root.path()), Err(Error::CorruptMetadata(_))),
        "unsupported dependent table must be refused before DDL"
    );
    assert_eq!(schema(&db), original);
    assert_eq!(
        db.query_row("SELECT note FROM receipt_audit", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "keep this evidence"
    );
    assert_eq!(
        db.query_row(
            "SELECT \"table\" FROM pragma_foreign_key_list('receipt_audit') LIMIT 1",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "receipts"
    );
}

#[test]
fn sqlite_prefix_lookalike_table_is_not_exempt_from_dependency_checks() {
    let (root, db) = legacy();
    db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE sqliteXreceipt_audit(namespace TEXT,actor TEXT,resource TEXT,operation_id TEXT,note TEXT,FOREIGN KEY(namespace,actor,resource,operation_id) REFERENCES receipts(namespace,actor,resource,operation_id) ON DELETE CASCADE); INSERT INTO sqliteXreceipt_audit VALUES('app','actor','resource','operation','keep lookalike evidence');").unwrap();
    let original = schema(&db);
    assert!(
        matches!(Store::open(root.path()), Err(Error::CorruptMetadata(_))),
        "a user table whose name resembles sqlite_ must not bypass migration dependency checks"
    );
    assert_eq!(schema(&db), original);
    assert_eq!(
        db.query_row("SELECT note FROM sqliteXreceipt_audit", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "keep lookalike evidence"
    );
    assert_eq!(
        db.query_row(
            "SELECT \"table\" FROM pragma_foreign_key_list('sqliteXreceipt_audit') LIMIT 1",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "receipts"
    );
}

#[test]
fn missing_primary_key_is_refused_without_stamping_migration_ledger() {
    let root = tempfile::tempdir().unwrap();
    let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
    db.execute_batch("CREATE TABLE resources(namespace TEXT NOT NULL,resource TEXT NOT NULL,revision TEXT NOT NULL,sequence BLOB NOT NULL CHECK(length(sequence)=8));").unwrap();
    db.execute_batch(include_str!("../migrations/0001_baseline.sql"))
        .unwrap();
    let original = schema(&db);
    assert!(
        matches!(Store::open(root.path()), Err(Error::CorruptMetadata(_))),
        "unsupported baseline table shape must be refused before ledger installation"
    );
    assert_eq!(schema(&db), original);
}

#[test]
fn missing_check_constraint_is_refused_even_when_columns_and_keys_match() {
    let root = tempfile::tempdir().unwrap();
    let db = Connection::open(root.path().join("authority.sqlite3")).unwrap();
    let baseline =
        include_str!("../migrations/0001_baseline.sql").replace(" CHECK(length(sequence)=8)", "");
    db.execute_batch(&baseline).unwrap();
    let original = schema(&db);
    assert!(matches!(
        Store::open(root.path()),
        Err(Error::CorruptMetadata(_))
    ));
    assert_eq!(schema(&db), original);
}
