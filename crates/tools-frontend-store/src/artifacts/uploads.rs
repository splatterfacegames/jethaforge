use super::{
    ArtifactDescriptor, ArtifactIo, ArtifactLimits, UploadSpec, UploadView, metadata, upload_files,
    upload_types,
};
use crate::{ArtifactKey, Error, Result, Store, decode_sequence};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    time::Duration,
};

#[derive(Clone)]
struct Row {
    spec: UploadSpec,
    admitted: u64,
    chunk_bytes: u32,
    token: String,
    offset: u64,
    state: String,
    artifact_id: Option<String>,
    generation: u64,
    failure: Option<String>,
}
impl Row {
    fn view(&self) -> Result<UploadView> {
        self.check()?;
        Ok(UploadView {
            upload_id: self.spec.upload_id.clone(),
            offset: self.offset,
            sealed_artifact_id: if self.state == "sealed" {
                self.artifact_id.clone()
            } else {
                None
            },
        })
    }
    fn check(&self) -> Result<()> {
        if let Some(reason) = &self.failure {
            return Err(aborted(reason));
        }
        if self.offset > self.spec.declared_bytes
            || self.spec.declared_bytes > self.admitted
            || self.chunk_bytes == 0
            || self.chunk_bytes > super::types::MAX_CHUNK
        {
            return Err(Error::CorruptMetadata(
                "invalid upload size metadata".into(),
            ));
        }
        Ok(())
    }
}
fn aborted(reason: &str) -> Error {
    Error::InvalidInput(format!("upload aborted: {reason}"))
}
fn row(c: &Connection, namespace: &str, id: &str) -> Result<Option<Row>> {
    c.query_row(
        "SELECT * FROM artifact_uploads WHERE namespace=?1 AND upload_id=?2",
        params![namespace, id],
        |r| {
            Ok((|| -> Result<Row> {
                Ok(Row {
                    spec: UploadSpec {
                        namespace: r.get("namespace")?,
                        actor: r.get("actor")?,
                        upload_id: r.get("upload_id")?,
                        declared_bytes: decode_sequence(&r.get::<_, Vec<u8>>("declared_bytes")?)?,
                        maximum_bytes: decode_sequence(&r.get::<_, Vec<u8>>("maximum_bytes")?)?,
                        expected_sha256: r.get("expected_sha256")?,
                        original_name: r.get("original_name")?,
                        declared_media_type: r.get("declared_media_type")?,
                    },
                    admitted: decode_sequence(&r.get::<_, Vec<u8>>("admitted_maximum")?)?,
                    chunk_bytes: r.get("chunk_bytes")?,
                    token: r.get("staging_token")?,
                    offset: decode_sequence(&r.get::<_, Vec<u8>>("committed_offset")?)?,
                    state: r.get("state")?,
                    artifact_id: r.get("artifact_id")?,
                    generation: decode_sequence(&r.get::<_, Vec<u8>>("seal_generation")?)?,
                    failure: r.get("failure")?,
                })
            })())
        },
    )
    .optional()?
    .transpose()
}
fn validate(spec: &UploadSpec, limits: &ArtifactLimits) -> Result<u64> {
    limits.validate()?;
    upload_types::scope(&spec.namespace)?;
    upload_types::scope(&spec.actor)?;
    upload_types::id(&spec.upload_id)?;
    upload_types::text(&spec.original_name)?;
    upload_types::scope(&spec.declared_media_type)?;
    if let Some(hash) = &spec.expected_sha256 {
        upload_types::hash(hash)?;
    }
    let admitted = spec.maximum_bytes.min(limits.source_bytes);
    if spec.declared_bytes > admitted {
        return Err(Error::InvalidInput(
            "upload exceeds admitted source byte limit".into(),
        ));
    }
    Ok(admitted)
}
fn hash_range(file: &mut File, offset: u64, count: u64) -> Result<String> {
    file.seek(SeekFrom::Start(offset))?;
    let mut remaining = count;
    let mut buffer = [0u8; super::types::IO_BYTES];
    let mut hash = Sha256::new();
    while remaining != 0 {
        let n = (remaining.min(buffer.len() as u64)) as usize;
        file.read_exact(&mut buffer[..n])?;
        hash.update(&buffer[..n]);
        remaining -= n as u64;
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Scoped resumable upload connection to the same authority; contains no application guard.
pub struct UploadSession {
    connection: Connection,
    io: ArtifactIo,
    namespace: String,
    actor: String,
    id: String,
}
impl Store {
    pub fn open_with_artifact_limits(
        root: impl AsRef<Path>,
        limits: ArtifactLimits,
    ) -> Result<Self> {
        limits.validate()?;
        let mut store = Self::open(root)?;
        store.artifact_limits = limits;
        Ok(store)
    }
    pub fn begin_upload(&mut self, spec: &UploadSpec) -> Result<UploadView> {
        upload_types::scope(&spec.namespace)?;
        upload_types::scope(&spec.actor)?;
        upload_types::id(&spec.upload_id)?;
        upload_types::text(&spec.original_name)?;
        upload_types::scope(&spec.declared_media_type)?;
        if let Some(existing) = row(&self.connection, &spec.namespace, &spec.upload_id)? {
            if existing.spec != *spec {
                return Err(Error::IdempotencyConflict);
            }
            return existing.view();
        }
        let admitted = validate(spec, &self.artifact_limits)?;
        let _authority = self.artifact_io()?;
        let token = upload_files::create(&self.root)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(existing) = row(&tx, &spec.namespace, &spec.upload_id)? {
            if existing.spec != *spec {
                return Err(Error::IdempotencyConflict);
            }
            return existing.view();
        }
        tx.execute("INSERT INTO artifact_uploads(namespace,upload_id,actor,declared_bytes,maximum_bytes,admitted_maximum,chunk_bytes,expected_sha256,original_name,declared_media_type,staging_token,committed_offset,state,artifact_id,seal_generation,failure) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,'open',NULL,?12,NULL)",params![spec.namespace,spec.upload_id,spec.actor,spec.declared_bytes.to_be_bytes().as_slice(),spec.maximum_bytes.to_be_bytes().as_slice(),admitted.to_be_bytes().as_slice(),self.artifact_limits.chunk_bytes,spec.expected_sha256,spec.original_name,spec.declared_media_type,token,0u64.to_be_bytes().as_slice()])?;
        tx.commit()?;
        Ok(UploadView {
            upload_id: spec.upload_id.clone(),
            offset: 0,
            sealed_artifact_id: None,
        })
    }
    pub fn upload_session(&self, namespace: &str, actor: &str, id: &str) -> Result<UploadSession> {
        upload_types::scope(namespace)?;
        upload_types::scope(actor)?;
        upload_types::id(id)?;
        let existing = row(&self.connection, namespace, id)?
            .ok_or_else(|| Error::InvalidInput("upload unavailable in authorized scope".into()))?;
        if existing.spec.actor != actor {
            return Err(Error::InvalidInput(
                "upload unavailable in authorized scope".into(),
            ));
        }
        let io = self.artifact_io()?;
        let connection = Connection::open(self.root.join("authority.sqlite3"))?;
        connection.busy_timeout(Duration::from_secs(30))?;
        connection.execute_batch("PRAGMA foreign_keys=ON;PRAGMA synchronous=FULL;")?;
        Ok(UploadSession {
            connection,
            io,
            namespace: namespace.into(),
            actor: actor.into(),
            id: id.into(),
        })
    }
    pub fn append_upload(
        &mut self,
        namespace: &str,
        actor: &str,
        id: &str,
        offset: u64,
        bytes: &[u8],
    ) -> Result<UploadView> {
        self.upload_session(namespace, actor, id)?
            .append(offset, bytes)
    }
    pub fn seal_upload(
        &mut self,
        namespace: &str,
        actor: &str,
        id: &str,
        artifact_id: &str,
    ) -> Result<ArtifactDescriptor> {
        self.upload_session(namespace, actor, id)?.seal(artifact_id)
    }
}
impl UploadSession {
    fn load(&self) -> Result<Row> {
        let row = row(&self.connection, &self.namespace, &self.id)?
            .ok_or_else(|| Error::InvalidInput("upload unavailable in authorized scope".into()))?;
        if row.spec.actor != self.actor {
            return Err(Error::InvalidInput(
                "upload unavailable in authorized scope".into(),
            ));
        }
        row.check()?;
        Ok(row)
    }
    fn abort<T>(&mut self, reason: &str) -> Result<T> {
        self.connection.execute("UPDATE artifact_uploads SET state='aborted',failure=?3 WHERE namespace=?1 AND upload_id=?2 AND state IN ('open','sealing')",params![self.namespace,self.id,reason])?;
        Err(aborted(reason))
    }
    fn lock(&mut self, current: &Row) -> Result<upload_files::LockedUpload> {
        match upload_files::lock(&self.io.root, &current.token) {
            Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                self.abort("committed staging file is missing")
            }
            result => result,
        }
    }
    fn reconcile(&mut self, current: &Row, file: &mut File) -> Result<()> {
        let length = file.metadata()?.len();
        if length < current.offset {
            return self.abort("committed staging file is truncated");
        }
        if length > current.offset {
            file.set_len(current.offset)?;
            file.sync_all()?;
        }
        Ok(())
    }
    pub fn view(&mut self) -> Result<UploadView> {
        let first = self.load()?;
        if first.state == "sealed" {
            self.sealed(&first)?;
            return first.view();
        }
        let mut locked = self.lock(&first)?;
        let current = self.load()?;
        if current.token != first.token {
            return Err(Error::CorruptMetadata(
                "upload staging identity changed".into(),
            ));
        }
        self.reconcile(&current, &mut locked.file)?;
        current.view()
    }
    pub fn append(&mut self, offset: u64, bytes: &[u8]) -> Result<UploadView> {
        let first = self.load()?;
        if bytes.is_empty() || bytes.len() > first.chunk_bytes as usize {
            return Err(Error::InvalidInput("invalid upload chunk length".into()));
        }
        let end = offset
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| Error::InvalidInput("upload chunk offset overflow".into()))?;
        let mut locked = self.lock(&first)?;
        let current = self.load()?;
        if current.token != first.token {
            return Err(Error::CorruptMetadata(
                "upload staging identity changed".into(),
            ));
        }
        if current.state != "open" {
            return Err(Error::InvalidInput("upload is not open".into()));
        }
        self.reconcile(&current, &mut locked.file)?;
        if end > current.spec.declared_bytes {
            return Err(Error::InvalidInput(
                "chunk exceeds declared upload length".into(),
            ));
        }
        let sha = crate::digest(bytes);
        if offset < current.offset {
            let previous:Option<(u32,String)>=self.connection.query_row("SELECT byte_count,sha256 FROM artifact_chunks WHERE namespace=?1 AND upload_id=?2 AND offset=?3",params![self.namespace,self.id,offset.to_be_bytes().as_slice()],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
            if previous != Some((bytes.len() as u32, sha.clone())) {
                return Err(Error::IdempotencyConflict);
            }
            if hash_range(&mut locked.file, offset, bytes.len() as u64)? != sha {
                return self.abort("acknowledged staging chunk is corrupt");
            }
            return current.view();
        }
        if offset != current.offset {
            return Err(Error::InvalidInput(
                "upload chunk is not at committed offset".into(),
            ));
        }
        locked.file.seek(SeekFrom::Start(offset))?;
        locked.file.write_all(bytes)?;
        locked.file.sync_all()?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let latest = row(&tx, &self.namespace, &self.id)?
            .ok_or_else(|| Error::CorruptMetadata("upload vanished".into()))?;
        if latest.state != "open"
            || latest.offset != offset
            || latest.token != current.token
            || latest.spec.actor != self.actor
        {
            return Err(Error::IdempotencyConflict);
        }
        tx.execute("INSERT INTO artifact_chunks(namespace,upload_id,offset,byte_count,sha256) VALUES(?1,?2,?3,?4,?5)",params![self.namespace,self.id,offset.to_be_bytes().as_slice(),bytes.len() as u32,sha])?;
        tx.execute(
            "UPDATE artifact_uploads SET committed_offset=?3 WHERE namespace=?1 AND upload_id=?2",
            params![self.namespace, self.id, end.to_be_bytes().as_slice()],
        )?;
        tx.commit()?;
        Ok(UploadView {
            upload_id: self.id.clone(),
            offset: end,
            sealed_artifact_id: None,
        })
    }
    fn sealed(&self, current: &Row) -> Result<ArtifactDescriptor> {
        let id = current
            .artifact_id
            .as_ref()
            .ok_or_else(|| Error::CorruptMetadata("sealed artifact identity absent".into()))?;
        let descriptor = metadata::read(
            &self.connection,
            &ArtifactKey {
                namespace: self.namespace.clone(),
                artifact_id: id.clone(),
            },
        )?
        .ok_or_else(|| Error::CorruptMetadata("sealed artifact descriptor absent".into()))?;
        let origin: Option<String> = self.connection.query_row(
            "SELECT origin_upload_id FROM artifacts WHERE namespace=?1 AND artifact_id=?2",
            params![self.namespace, id],
            |r| r.get(0),
        )?;
        if origin.as_deref() != Some(&self.id) {
            return Err(Error::CorruptMetadata(
                "sealed artifact belongs to another upload".into(),
            ));
        }
        self.io.open_verified_blob(&descriptor.blob)?;
        Ok(descriptor)
    }
    fn verify_chunks(&mut self, file: &mut File, expected: u64) -> Result<()> {
        let mut cursor = 0u64;
        loop {
            // Finish each bounded metadata query before hashing its file ranges: no live SQLite cursor spans I/O.
            let chunks = {
                let mut q=self.connection.prepare("SELECT offset,byte_count,sha256 FROM artifact_chunks WHERE namespace=?1 AND upload_id=?2 AND offset>=?3 ORDER BY offset LIMIT 128")?;
                let mut rows = q.query(params![
                    self.namespace,
                    self.id,
                    cursor.to_be_bytes().as_slice()
                ])?;
                let mut values = Vec::new();
                while let Some(r) = rows.next()? {
                    values.push((
                        decode_sequence(&r.get::<_, Vec<u8>>(0)?)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, String>(2)?,
                    ));
                }
                values
            };
            if chunks.is_empty() {
                if cursor != expected {
                    return self.abort("acknowledged chunk history is incomplete");
                }
                return Ok(());
            }
            for (offset, count, sha) in chunks {
                let end = offset
                    .checked_add(u64::from(count))
                    .ok_or_else(|| Error::CorruptMetadata("chunk history overflow".into()))?;
                if offset != cursor || count == 0 || end > expected {
                    return self.abort("acknowledged chunk history is inconsistent");
                }
                if hash_range(file, offset, u64::from(count))? != sha {
                    return self.abort("acknowledged staging chunk is corrupt");
                }
                cursor = end;
            }
        }
    }
    pub fn seal(&mut self, artifact_id: &str) -> Result<ArtifactDescriptor> {
        upload_types::id(artifact_id)?;
        let first = self.load()?;
        if first
            .artifact_id
            .as_ref()
            .is_some_and(|id| id != artifact_id)
        {
            return Err(Error::IdempotencyConflict);
        }
        if first.state == "sealed" {
            return self.sealed(&first);
        }
        let mut locked = self.lock(&first)?;
        let mut current = self.load()?;
        if current.token != first.token {
            return Err(Error::CorruptMetadata(
                "upload staging identity changed".into(),
            ));
        }
        if current
            .artifact_id
            .as_ref()
            .is_some_and(|id| id != artifact_id)
        {
            return Err(Error::IdempotencyConflict);
        }
        if current.state == "sealed" {
            return self.sealed(&current);
        }
        self.reconcile(&current, &mut locked.file)?;
        if current.offset != current.spec.declared_bytes {
            return Err(Error::InvalidInput("upload total is incomplete".into()));
        }
        if current.state == "open" {
            let generation = current
                .generation
                .checked_add(1)
                .ok_or(Error::SequenceExhausted)?;
            let tx = self
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let changed=tx.execute("UPDATE artifact_uploads SET state='sealing',artifact_id=?3,seal_generation=?4 WHERE namespace=?1 AND upload_id=?2 AND state='open' AND committed_offset=?5 AND staging_token=?6 AND actor=?7",params![self.namespace,self.id,artifact_id,generation.to_be_bytes().as_slice(),current.offset.to_be_bytes().as_slice(),current.token,self.actor])?;
            if changed != 1 {
                return Err(Error::IdempotencyConflict);
            }
            tx.commit()?;
            current.state = "sealing".into();
            current.artifact_id = Some(artifact_id.into());
            current.generation = generation;
        }
        if current.state != "sealing" {
            return Err(Error::InvalidInput(
                "upload cannot seal in current state".into(),
            ));
        }
        self.verify_chunks(&mut locked.file, current.offset)?;
        let actual_hash = hash_range(&mut locked.file, 0, current.spec.declared_bytes)?;
        if current
            .spec
            .expected_sha256
            .as_ref()
            .is_some_and(|expected| expected != &actual_hash)
        {
            return self.abort("expected SHA-256 does not match uploaded bytes");
        }
        let expected = crate::BlobRef {
            sha256: actual_hash,
            byte_count: current.spec.declared_bytes,
        };
        locked.file.seek(SeekFrom::Start(0))?;
        let published = self.io.publish_verified_stream(
            &mut locked.file,
            current.spec.declared_bytes,
            Some(&expected),
        )?;
        if published.blob().byte_count != current.spec.declared_bytes {
            return self.abort("uploaded byte count changed during seal");
        }
        let descriptor = ArtifactDescriptor {
            key: ArtifactKey {
                namespace: self.namespace.clone(),
                artifact_id: artifact_id.into(),
            },
            blob: published.blob().clone(),
            original_name: Some(current.spec.original_name.clone()),
            declared_media_type: current.spec.declared_media_type.clone(),
            verified_media_type: None,
            producer_attempt: None,
            sources: vec![],
            kind: None,
            descriptor: None,
            partial: false,
        };
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let latest = row(&tx, &self.namespace, &self.id)?
            .ok_or_else(|| Error::CorruptMetadata("upload vanished during seal".into()))?;
        if latest.state != "sealing"
            || latest.token != current.token
            || latest.generation != current.generation
            || latest.artifact_id.as_deref() != Some(artifact_id)
            || latest.spec.actor != self.actor
        {
            return Err(Error::IdempotencyConflict);
        }
        if metadata::read(&tx, &descriptor.key)?.is_some() {
            return Err(Error::IdempotencyConflict);
        }
        metadata::insert(&tx, &descriptor, Some(&self.id))?;
        tx.execute(
            "UPDATE artifact_uploads SET state='sealed' WHERE namespace=?1 AND upload_id=?2",
            params![self.namespace, self.id],
        )?;
        tx.commit()?;
        Ok(descriptor)
    }
}
