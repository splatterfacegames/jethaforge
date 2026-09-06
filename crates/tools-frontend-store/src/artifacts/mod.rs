//! Bounded immutable artifact file I/O and namespace metadata.
mod blob;
pub(crate) mod metadata;
mod platform;
mod read;
mod source_commit;
mod types;
mod upload_files;
mod upload_types;
mod uploads;
pub(crate) mod validation;
use crate::{BlobRef, Result, Store};
pub use read::{ArtifactRead, VerifiedArtifactRead};
pub use source_commit::{
    SourceArtifactLimits, SourceArtifactOutput, SourceArtifactPublication, SourceArtifactSubmission,
};
use std::io::Read;
pub use types::{ArtifactIo, PublishedBlob};
pub use upload_types::{ArtifactDescriptor, ArtifactLimits, UploadSpec, UploadView};
pub use uploads::UploadSession;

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
