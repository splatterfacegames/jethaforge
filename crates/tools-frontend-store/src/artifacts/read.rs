use super::{ArtifactDescriptor, ArtifactIo, PublishedBlob, metadata, upload_types};
use crate::{ArtifactKey, Error, Result, Store};
use std::io::Write;

/// Captured metadata intent. No artifact bytes are trusted until verify succeeds.
pub struct ArtifactRead {
    descriptor: ArtifactDescriptor,
    io: ArtifactIo,
    chunk_limit: u32,
}
pub struct VerifiedArtifactRead {
    descriptor: ArtifactDescriptor,
    blob: PublishedBlob,
    chunk_limit: u32,
}
impl ArtifactRead {
    pub fn verify(self) -> Result<VerifiedArtifactRead> {
        let blob = self.io.open_verified_blob(&self.descriptor.blob)?;
        Ok(VerifiedArtifactRead {
            descriptor: self.descriptor,
            blob,
            chunk_limit: self.chunk_limit,
        })
    }
}
impl VerifiedArtifactRead {
    pub fn descriptor(&self) -> &ArtifactDescriptor {
        &self.descriptor
    }
    pub fn copy_range<W: Write + ?Sized>(
        &mut self,
        offset: u64,
        count: u32,
        writer: &mut W,
    ) -> Result<u32> {
        if count > self.chunk_limit {
            return Err(Error::InvalidInput(
                "artifact range exceeds admitted chunk policy".into(),
            ));
        }
        self.blob.copy_range(offset, count, writer)
    }
}
impl Store {
    pub fn prepare_artifact_read(&self, key: &ArtifactKey) -> Result<ArtifactRead> {
        upload_types::scope(&key.namespace)?;
        upload_types::id(&key.artifact_id)?;
        let descriptor = metadata::read(&self.connection, key)?.ok_or_else(|| {
            Error::InvalidInput("artifact key is absent in authorized namespace".into())
        })?;
        Ok(ArtifactRead {
            descriptor,
            io: self.artifact_io()?,
            chunk_limit: self.artifact_limits.chunk_bytes,
        })
    }
    pub fn artifact_descriptor(&self, key: &ArtifactKey) -> Result<Option<ArtifactDescriptor>> {
        let Some(descriptor) = metadata::read(&self.connection, key)? else {
            return Ok(None);
        };
        self.artifact_io()?.open_verified_blob(&descriptor.blob)?;
        Ok(Some(descriptor))
    }
    pub fn copy_artifact_range<W: Write + ?Sized>(
        &self,
        key: &ArtifactKey,
        offset: u64,
        count: u32,
        writer: &mut W,
    ) -> Result<u32> {
        let read = self.prepare_artifact_read(key)?;
        let end = offset
            .checked_add(u64::from(count))
            .ok_or_else(|| Error::InvalidInput("artifact range overflow".into()))?;
        if count > read.chunk_limit
            || offset > read.descriptor.blob.byte_count
            || end > read.descriptor.blob.byte_count
        {
            return Err(Error::InvalidInput("artifact range exceeds bounds".into()));
        }
        read.verify()?.copy_range(offset, count, writer)
    }
}
