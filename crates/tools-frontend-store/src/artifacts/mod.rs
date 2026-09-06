//! Bounded immutable artifact file I/O and namespace metadata.
mod blob;
mod platform;
mod types;
use crate::{BlobRef, Result, Store};
use std::io::Read;
pub use types::{ArtifactIo, PublishedBlob};

impl Store {
    /// Detaches file I/O from the database connection and any caller mutex.
    pub fn artifact_io(&self) -> Result<ArtifactIo> {
        ArtifactIo::capture(&self.root)
    }
    /// Publishes bytes only; this does not create a namespaced artifact descriptor.
    pub fn publish_artifact_stream<R: Read + ?Sized>(
        &self,
        reader: &mut R,
        maximum_bytes: u64,
        expected: Option<&BlobRef>,
    ) -> Result<BlobRef> {
        Ok(self
            .artifact_io()?
            .publish_verified_stream(reader, maximum_bytes, expected)?
            .blob()
            .clone())
    }
}
