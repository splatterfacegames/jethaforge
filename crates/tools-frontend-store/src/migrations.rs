use crate::{Error, Result};
use rusqlite::{Connection, OptionalExtension};

const LEDGER_SQL: &str = "CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, sha256 TEXT NOT NULL);";
const MIGRATIONS: [(i64, &str); 4] = [
    (1, include_str!("../migrations/0001_baseline.sql")),
    (2, include_str!("../migrations/0002_runtime.sql")),
    (3, include_str!("../migrations/0003_artifacts.sql")),
    (
        4,
        include_str!("../migrations/0004_source_artifact_publications.sql"),
    ),
];

fn unsupported(detail: impl Into<String>) -> Error {
    Error::CorruptMetadata(format!("unsupported authority schema: {}", detail.into()))
}

/// Normalize SQL layout/keyword case while preserving quoted literal bytes.
/// This intentionally recognizes the shipped definitions, not arbitrary equivalent DDL.
fn normalized_sql(sql: &str) -> String {
    let mut normalized = String::new();
    let mut quoted = None;
    let mut chars = sql.chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(end) = quoted {
            normalized.push(ch);
            if ch == end {
                if chars.peek() == Some(&end) {
                    normalized.push(chars.next().unwrap());
                } else {
                    quoted = None;
                }
            }
        } else if matches!(ch, '\'' | '"' | '`' | '[') {
            quoted = Some(if ch == '[' { ']' } else { ch });
            normalized.push(ch);
        } else if !ch.is_ascii_whitespace() {
            normalized.push(ch.to_ascii_lowercase());
        }
    }
    normalized
}

type ColumnShape = (String, String, bool, Option<String>, i64, i64);
fn columns(connection: &Connection, table: &str) -> Result<Vec<ColumnShape>> {
    Ok(connection
        .prepare("SELECT name,type,\"notnull\",dflt_value,pk,hidden FROM pragma_table_xinfo(?1) ORDER BY cid")?
        .query_map([table], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

fn primary_indexes(connection: &Connection, table: &str) -> Result<Vec<(String, bool, bool)>> {
    Ok(connection
        .prepare("SELECT origin,\"unique\",partial FROM pragma_index_list(?1) WHERE origin!='c' ORDER BY origin,\"unique\",partial")?
        .query_map([table], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

fn table_sql(connection: &Connection, table: &str) -> Result<Option<String>> {
    Ok(connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name=?1",
            [table],
            |r| r.get(0),
        )
        .optional()?)
}

fn check_table(connection: &Connection, expected: &Connection, table: &str) -> Result<()> {
    let actual = table_sql(connection, table)?
        .ok_or_else(|| unsupported(format!("missing table {table}")))?;
    let reference = table_sql(expected, table)?
        .ok_or_else(|| unsupported(format!("missing reference table {table}")))?;
    if columns(connection, table)? != columns(expected, table)?
        || primary_indexes(connection, table)? != primary_indexes(expected, table)?
        || normalized_sql(&actual) != normalized_sql(&reference)
    {
        return Err(unsupported(format!(
            "unrecognized definition for table {table}"
        )));
    }
    Ok(())
}

/// Runs under the write reservation, before installing a ledger or performing DDL.
/// Legacy extensions are refused where the receipt rebuild cannot preserve them.
fn preflight(connection: &Connection) -> Result<()> {
    let expected = Connection::open_in_memory()?;
    expected.execute_batch(LEDGER_SQL)?;
    let has_ledger = table_sql(connection, "schema_migrations")?.is_some();
    let mut applied = Vec::new();
    if has_ledger {
        check_table(connection, &expected, "schema_migrations")?;
        let mut query =
            connection.prepare("SELECT version,sha256 FROM schema_migrations ORDER BY version")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let version: i64 = row.get(0)?;
            let checksum: String = row.get(1)?;
            let Some((known, sql)) = MIGRATIONS.get(applied.len()) else {
                return Err(unsupported("unknown migration version"));
            };
            if version != *known || checksum != crate::digest(sql.as_bytes()) {
                return Err(unsupported(format!(
                    "unknown migration history at version {version}"
                )));
            }
            applied.push(version);
        }
    }
    // GLOB treats '_' literally. LIKE 'sqlite_%' would also hide legal user
    // objects such as sqliteXreceipt_audit and bypass dependency refusal.
    let objects = connection
        .prepare("SELECT type,name,tbl_name FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' AND name!='schema_migrations' ORDER BY type,name")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if objects.is_empty() && applied.is_empty() {
        return Ok(());
    }
    // A nonempty unversioned database must be the complete recognized baseline.
    let current = applied.last().copied().unwrap_or(1);
    // Reserved names for every migration not yet recorded. Foreign objects
    // colliding with them must be refused here, not by a mid-apply DDL error.
    for (version, names) in [
        (
            3,
            [
                "artifacts",
                "artifact_sources",
                "artifact_uploads",
                "artifact_chunks",
                "job_attempt_outputs",
            ]
            .as_slice(),
        ),
        (
            4,
            [
                "source_operation_publications",
                "source_operation_inputs",
                "source_operation_artifacts",
            ]
            .as_slice(),
        ),
    ] {
        if current < version {
            for (_, name, _) in &objects {
                if names.contains(&name.as_str()) {
                    return Err(unsupported(format!(
                        "artifact migration name {name} already belongs to an unknown schema object"
                    )));
                }
            }
        }
    }
    for (version, sql) in MIGRATIONS {
        if version <= current {
            expected.execute_batch(sql)?;
        }
    }
    let tables = expected
        .prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT GLOB 'sqlite_*' AND name!='schema_migrations' ORDER BY name")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for table in &tables {
        check_table(connection, &expected, table)?;
    }
    if current < 2 {
        for (kind, name, table) in objects {
            match kind.as_str() {
                "table" if tables.contains(&name) => {}
                "index" if tables.contains(&table) => {
                    let is_unique: bool = connection.query_row(
                        "SELECT \"unique\" FROM pragma_index_list(?1) WHERE name=?2",
                        [&table, &name],
                        |r| r.get(0),
                    )?;
                    if is_unique {
                        return Err(unsupported(format!("additional unique index {name}")));
                    }
                }
                // Receipt-owned triggers are captured and recreated after the copy.
                "trigger" if table == "receipts" => {}
                _ => {
                    return Err(unsupported(format!(
                        "legacy {kind} {name} requires an explicit migration"
                    )));
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn apply(connection: &mut Connection) -> Result<()> {
    connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
    let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // Serializes first opens before any schema observation or migration DDL.
    preflight(&tx)?;
    tx.execute_batch(LEDGER_SQL)?;
    for (version, sql) in MIGRATIONS {
        let expected = crate::digest(sql.as_bytes());
        let existing: Option<String> = tx
            .query_row(
                "SELECT sha256 FROM schema_migrations WHERE version=?1",
                [version],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(actual) = existing {
            if actual != expected {
                return Err(Error::CorruptMetadata(format!(
                    "migration {version} digest mismatch"
                )));
            }
            continue;
        }
        if version == 2 {
            let mut q = tx.prepare("SELECT sql FROM sqlite_master WHERE tbl_name='receipts' AND type IN ('index','trigger') AND sql IS NOT NULL")?;
            let retained = q
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            drop(q);
            tx.execute_batch(sql)?;
            for definition in retained {
                tx.execute_batch(&definition)?;
            }
        } else {
            tx.execute_batch(sql)?;
        }
        tx.execute(
            "INSERT INTO schema_migrations(version,sha256) VALUES(?1,?2)",
            rusqlite::params![version, expected],
        )?;
    }
    tx.commit()?;
    Ok(())
}
