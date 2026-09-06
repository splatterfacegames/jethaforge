//! Durable authority for already validated FlatBuffer snapshots. Domain validation,
//! typed semantic identity, authorization and wire projections belong to adapters.
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    fmt, fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub catalog_revision: String,
    pub kind: String,
    pub descriptor: String,
}
#[derive(Clone, Debug)]
pub enum Decision {
    Commit { snapshot: Vec<u8>, result: Vec<u8> },
    Reject { code: String, detail: String },
}
#[derive(Clone, Debug)]
pub struct Submission {
    pub namespace: String,
    pub actor: String,
    pub resource: String,
    pub operation_id: String,
    pub binding: Binding,
    pub semantic_identity: Vec<u8>,
    pub expected_revision: Option<String>,
    pub decision: Decision,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiptStatus {
    Succeeded,
    Rejected,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub namespace: String,
    pub actor: String,
    pub resource: String,
    pub operation_id: String,
    pub binding: Binding,
    pub input_revision: Option<String>,
    pub output_revision: Option<String>,
    pub sequence: Option<u64>,
    pub event_cursor: Option<u64>,
    pub status: ReceiptStatus,
    pub result: Vec<u8>,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub revision: String,
    pub sequence: u64,
    pub digest: String,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub cursor: u64,
    pub namespace: String,
    pub resource: String,
    pub actor: String,
    pub operation_id: String,
    pub previous_revision: Option<String>,
    pub revision: String,
    pub sequence: u64,
}
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
    IdempotencyConflict,
    InvalidInput(String),
    MissingBlob(String),
    CorruptBlob(String),
    CorruptMetadata(String),
    SequenceExhausted,
}
pub type Result<T> = std::result::Result<T, Error>;
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "store I/O: {e}"),
            Self::Sqlite(e) => write!(f, "store database: {e}"),
            Self::IdempotencyConflict => {
                f.write_str("operation identity has different semantics or binding")
            }
            Self::InvalidInput(s) => write!(f, "invalid store input: {s}"),
            Self::MissingBlob(s) => write!(f, "missing immutable blob: {s}"),
            Self::CorruptBlob(s) => write!(f, "corrupt immutable blob: {s}"),
            Self::CorruptMetadata(s) => write!(f, "corrupt store metadata: {s}"),
            Self::SequenceExhausted => f.write_str("u64 sequence exhausted"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sqlite(e)
    }
}

pub struct Store {
    root: PathBuf,
    connection: Connection,
}
impl Store {
    /// Opens an explicit local authority root. No receipts, revisions or events are evicted.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        if root.as_ref().as_os_str().is_empty() {
            return Err(Error::InvalidInput("root is required".into()));
        }
        fs::create_dir_all(root.as_ref().join("blobs/source"))?;
        fs::create_dir_all(root.as_ref().join("blobs/artifact"))?;
        let root = fs::canonicalize(root)?;
        let connection = Connection::open(root.join("authority.sqlite3"))?;
        connection.busy_timeout(Duration::from_secs(30))?;
        // The rollback journal avoids a WAL setup race on simultaneous first opens.
        connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;
            CREATE TABLE IF NOT EXISTS resources (
                namespace TEXT NOT NULL, resource TEXT NOT NULL, revision TEXT NOT NULL,
                sequence BLOB NOT NULL CHECK(length(sequence)=8),
                PRIMARY KEY(namespace,resource));
            CREATE TABLE IF NOT EXISTS revisions (
                namespace TEXT NOT NULL, resource TEXT NOT NULL, revision TEXT NOT NULL,
                sequence BLOB NOT NULL CHECK(length(sequence)=8), digest TEXT NOT NULL,
                previous_revision TEXT, operation_id TEXT NOT NULL, actor TEXT NOT NULL,
                PRIMARY KEY(namespace,resource,revision));
            CREATE TABLE IF NOT EXISTS receipts (
                namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
                catalog_revision TEXT NOT NULL, kind TEXT NOT NULL, descriptor TEXT NOT NULL,
                semantic_identity BLOB NOT NULL, input_revision TEXT, output_revision TEXT,
                sequence BLOB CHECK(sequence IS NULL OR length(sequence)=8),
                event_cursor BLOB CHECK(event_cursor IS NULL OR length(event_cursor)=8),
                status TEXT NOT NULL CHECK(status IN ('succeeded','rejected')), result BLOB NOT NULL,
                error_code TEXT, error_detail TEXT,
                PRIMARY KEY(namespace,actor,resource,operation_id));
            CREATE TABLE IF NOT EXISTS events (
                cursor BLOB PRIMARY KEY NOT NULL CHECK(length(cursor)=8), namespace TEXT NOT NULL,
                resource TEXT NOT NULL, actor TEXT NOT NULL, operation_id TEXT NOT NULL,
                previous_revision TEXT, revision TEXT NOT NULL,
                sequence BLOB NOT NULL CHECK(length(sequence)=8));")?;
        Ok(Self { root, connection })
    }

    /// Atomically compares identity, checks revision and commits a validated snapshot.
    /// The adapter must derive semantic_identity from typed request semantics under
    /// the supplied original descriptor, and validate snapshot bytes before calling.
    /// A recomputed decision is ignored on exact replay. Infrastructure errors leave
    /// outcome reconciliation to lookup; they are not fabricated rejected receipts.
    pub fn submit(&mut self, submission: &Submission) -> Result<Receipt> {
        let s = submission;
        for (name, value) in [
            ("namespace", &s.namespace),
            ("actor", &s.actor),
            ("resource", &s.resource),
            ("operation_id", &s.operation_id),
            ("catalog_revision", &s.binding.catalog_revision),
            ("kind", &s.binding.kind),
            ("descriptor", &s.binding.descriptor),
        ] {
            if value.is_empty() {
                return Err(Error::InvalidInput(format!("{name} is required")));
            }
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(receipt) = lookup(&tx, &s.namespace, &s.actor, &s.resource, &s.operation_id)? {
            let identity: Vec<u8> = tx.query_row(
                "SELECT semantic_identity FROM receipts WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4",
                params![s.namespace, s.actor, s.resource, s.operation_id], |r| r.get(0))?;
            if identity != s.semantic_identity
                || receipt.binding != s.binding
                || receipt.input_revision != s.expected_revision
            {
                return Err(Error::IdempotencyConflict);
            }
            return Ok(receipt);
        }
        let current: Option<(String, Vec<u8>)> = tx
            .query_row(
                "SELECT revision,sequence FROM resources WHERE namespace=?1 AND resource=?2",
                params![s.namespace, s.resource],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let current_revision = current.as_ref().map(|(r, _)| r.clone());
        let mut receipt = Receipt {
            namespace: s.namespace.clone(),
            actor: s.actor.clone(),
            resource: s.resource.clone(),
            operation_id: s.operation_id.clone(),
            binding: s.binding.clone(),
            input_revision: s.expected_revision.clone(),
            output_revision: None,
            sequence: None,
            event_cursor: None,
            status: ReceiptStatus::Rejected,
            result: Vec::new(),
            error_code: None,
            error_detail: None,
        };
        if current_revision != s.expected_revision {
            receipt.error_code = Some("REVISION_CONFLICT".into());
            receipt.error_detail = Some(format!(
                "expected {:?}; current {:?}",
                s.expected_revision, current_revision
            ));
        } else {
            match &s.decision {
                Decision::Reject { code, detail } => {
                    receipt.error_code = Some(code.clone());
                    receipt.error_detail = Some(detail.clone());
                }
                Decision::Commit { snapshot, result } => {
                    // Missing/corrupt current source cannot silently be repaired by an edit.
                    if let Some(revision) = &current_revision {
                        let digest: String = tx.query_row("SELECT digest FROM revisions WHERE namespace=?1 AND resource=?2 AND revision=?3",
                            params![s.namespace, s.resource, revision], |r| r.get(0))?;
                        read_blob(&self.root.join("blobs/source"), &digest)?;
                    }
                    let sequence = current
                        .as_ref()
                        .map(|(_, n)| decode_sequence(n))
                        .transpose()?
                        .unwrap_or(0)
                        .checked_add(1)
                        .ok_or(Error::SequenceExhausted)?;
                    let last_cursor: Option<Vec<u8>> = tx
                        .query_row(
                            "SELECT cursor FROM events ORDER BY cursor DESC LIMIT 1",
                            [],
                            |r| r.get(0),
                        )
                        .optional()?;
                    let cursor = last_cursor
                        .as_deref()
                        .map(decode_sequence)
                        .transpose()?
                        .unwrap_or(0)
                        .checked_add(1)
                        .ok_or(Error::SequenceExhausted)?;
                    let revision = format!("rev-{sequence}");
                    // Fully published bytes precede every database reference to them.
                    let digest = publish_blob(&self.root.join("blobs/source"), snapshot)?;
                    tx.execute("INSERT INTO revisions(namespace,resource,revision,sequence,digest,previous_revision,operation_id,actor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![s.namespace, s.resource, revision, sequence.to_be_bytes().as_slice(), digest, current_revision, s.operation_id, s.actor])?;
                    tx.execute("INSERT INTO resources(namespace,resource,revision,sequence) VALUES(?1,?2,?3,?4) ON CONFLICT(namespace,resource) DO UPDATE SET revision=excluded.revision,sequence=excluded.sequence",
                        params![s.namespace, s.resource, revision, sequence.to_be_bytes().as_slice()])?;
                    tx.execute("INSERT INTO events(cursor,namespace,resource,actor,operation_id,previous_revision,revision,sequence) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![cursor.to_be_bytes().as_slice(), s.namespace, s.resource, s.actor, s.operation_id, current_revision, revision, sequence.to_be_bytes().as_slice()])?;
                    receipt.status = ReceiptStatus::Succeeded;
                    receipt.output_revision = Some(revision);
                    receipt.sequence = Some(sequence);
                    receipt.event_cursor = Some(cursor);
                    receipt.result = result.clone();
                }
            }
        }
        tx.execute("INSERT INTO receipts(namespace,actor,resource,operation_id,catalog_revision,kind,descriptor,semantic_identity,input_revision,output_revision,sequence,event_cursor,status,result,error_code,error_detail)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
            params![s.namespace, s.actor, s.resource, s.operation_id, s.binding.catalog_revision, s.binding.kind, s.binding.descriptor,
                s.semantic_identity, receipt.input_revision, receipt.output_revision, receipt.sequence.map(|n| n.to_be_bytes().to_vec()),
                receipt.event_cursor.map(|n| n.to_be_bytes().to_vec()), if receipt.status == ReceiptStatus::Succeeded { "succeeded" } else { "rejected" },
                receipt.result, receipt.error_code, receipt.error_detail])?;
        tx.commit()?;
        Ok(receipt)
    }

    /// Exact-revision reads never fall back to current. The digest is rechecked on
    /// every read; the library treats bytes as opaque and does not verify FlatBuffers.
    pub fn snapshot(
        &self,
        namespace: &str,
        resource: &str,
        revision: Option<&str>,
    ) -> Result<Option<Snapshot>> {
        let row: Option<(String, Vec<u8>, String)> = if let Some(revision) = revision {
            self.connection.query_row("SELECT revision,sequence,digest FROM revisions WHERE namespace=?1 AND resource=?2 AND revision=?3",
                params![namespace, resource, revision], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?
        } else {
            let joined: Option<(String, Option<Vec<u8>>, Option<String>)> = self.connection.query_row(
                "SELECT r.revision,v.sequence,v.digest FROM resources r LEFT JOIN revisions v ON v.namespace=r.namespace AND v.resource=r.resource AND v.revision=r.revision WHERE r.namespace=?1 AND r.resource=?2",
                params![namespace, resource], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
            joined
                .map(|(revision, sequence, digest)| match (sequence, digest) {
                    (Some(sequence), Some(digest)) => Ok((revision, sequence, digest)),
                    _ => Err(Error::CorruptMetadata(
                        "current revision has no immutable history record".into(),
                    )),
                })
                .transpose()?
        };
        row.map(|(revision, sequence, digest)| {
            let bytes = read_blob(&self.root.join("blobs/source"), &digest)?;
            Ok(Snapshot {
                revision,
                sequence: decode_sequence(&sequence)?,
                digest,
                bytes,
            })
        })
        .transpose()
    }
    /// Callers enforce current receipt-read authorization before lookup or replay.
    pub fn lookup(
        &self,
        namespace: &str,
        actor: &str,
        resource: &str,
        operation_id: &str,
    ) -> Result<Option<Receipt>> {
        lookup(&self.connection, namespace, actor, resource, operation_id)
    }
    /// Global ordered replay; transport adapters must filter by authorized scope.
    pub fn events_after(&self, after: u64, limit: usize) -> Result<Vec<Event>> {
        let limit = i64::try_from(limit)
            .map_err(|_| Error::InvalidInput("event limit exceeds SQLite range".into()))?;
        let mut query = self.connection.prepare("SELECT cursor,namespace,resource,actor,operation_id,previous_revision,revision,sequence FROM events WHERE cursor>?1 ORDER BY cursor LIMIT ?2")?;
        let mut rows = query.query(params![after.to_be_bytes().as_slice(), limit])?;
        let mut events = Vec::new();
        while let Some(row) = rows.next()? {
            events.push(Event {
                cursor: decode_sequence(&row.get::<_, Vec<u8>>(0)?)?,
                namespace: row.get(1)?,
                resource: row.get(2)?,
                actor: row.get(3)?,
                operation_id: row.get(4)?,
                previous_revision: row.get(5)?,
                revision: row.get(6)?,
                sequence: decode_sequence(&row.get::<_, Vec<u8>>(7)?)?,
            });
        }
        Ok(events)
    }
    /// Stores immutable derived bytes without changing authored source. Artifact
    /// descriptors, provenance, manifests and authenticated retrieval are adapter work.
    pub fn publish_artifact(&self, bytes: &[u8]) -> Result<String> {
        publish_blob(&self.root.join("blobs/artifact"), bytes)
    }
    pub fn read_artifact(&self, digest: &str) -> Result<Vec<u8>> {
        read_blob(&self.root.join("blobs/artifact"), digest)
    }
}

fn decode_sequence(bytes: &[u8]) -> Result<u64> {
    Ok(u64::from_be_bytes(bytes.try_into().map_err(|_| {
        Error::CorruptMetadata("sequence must be 8 bytes".into())
    })?))
}
fn lookup(
    connection: &Connection,
    namespace: &str,
    actor: &str,
    resource: &str,
    operation_id: &str,
) -> Result<Option<Receipt>> {
    let mut query = connection.prepare("SELECT catalog_revision,kind,descriptor,input_revision,output_revision,sequence,event_cursor,status,result,error_code,error_detail FROM receipts WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4")?;
    let mut rows = query.query(params![namespace, actor, resource, operation_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let status: String = row.get(7)?;
    Ok(Some(Receipt {
        namespace: namespace.into(),
        actor: actor.into(),
        resource: resource.into(),
        operation_id: operation_id.into(),
        binding: Binding {
            catalog_revision: row.get(0)?,
            kind: row.get(1)?,
            descriptor: row.get(2)?,
        },
        input_revision: row.get(3)?,
        output_revision: row.get(4)?,
        sequence: row
            .get::<_, Option<Vec<u8>>>(5)?
            .as_deref()
            .map(decode_sequence)
            .transpose()?,
        event_cursor: row
            .get::<_, Option<Vec<u8>>>(6)?
            .as_deref()
            .map(decode_sequence)
            .transpose()?,
        status: match status.as_str() {
            "succeeded" => ReceiptStatus::Succeeded,
            "rejected" => ReceiptStatus::Rejected,
            _ => return Err(Error::CorruptMetadata("unknown receipt status".into())),
        },
        result: row.get(8)?,
        error_code: row.get(9)?,
        error_detail: row.get(10)?,
    }))
}
fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn read_blob(directory: &Path, expected: &str) -> Result<Vec<u8>> {
    if expected.len() != 64
        || !expected
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(Error::InvalidInput(
            "digest must be lowercase SHA-256 hex".into(),
        ));
    }
    let bytes = fs::read(directory.join(expected)).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::MissingBlob(expected.into())
        } else {
            Error::Io(e)
        }
    })?;
    if digest(&bytes) != expected {
        return Err(Error::CorruptBlob(expected.into()));
    }
    Ok(bytes)
}
fn publish_blob(directory: &Path, bytes: &[u8]) -> Result<String> {
    let hash = digest(bytes);
    let target = directory.join(&hash);
    if target.try_exists()? {
        read_blob(directory, &hash)?;
        return Ok(hash);
    }
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    match persist_immutable(temporary, &target) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            read_blob(directory, &hash)?;
        }
        Err(e) => return Err(Error::Io(e)),
    }
    #[cfg(unix)]
    fs::File::open(directory)?.sync_all()?;
    read_blob(directory, &hash)?;
    Ok(hash)
}

#[cfg(not(windows))]
fn persist_immutable(temporary: tempfile::NamedTempFile, target: &Path) -> std::io::Result<()> {
    temporary
        .persist_noclobber(target)
        .map_err(|e| e.error)?
        .sync_all()
}

#[cfg(windows)]
fn persist_immutable(temporary: tempfile::NamedTempFile, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
    // keep clears FILE_ATTRIBUTE_TEMPORARY. No REPLACE_EXISTING flag is set:
    // concurrent publishers can only discover an existing immutable destination.
    let (file, source) = temporary.keep().map_err(|e| e.error)?;
    let from: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: both paths are owned, NUL-terminated UTF-16 buffers, alive for this
    // synchronous call. Flags request same-volume, no-clobber, write-through move.
    let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
    if moved == 0 {
        let error = std::io::Error::last_os_error();
        drop(file);
        let _ = fs::remove_file(source);
        return Err(error);
    }
    file.sync_all()
}
