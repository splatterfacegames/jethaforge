use crate::BlobRef;
use std::{fs::File, path::PathBuf, sync::Arc};

pub(super) const IO_BYTES: usize = 64 * 1024;
pub(super) const MAX_CHUNK: u32 = 4 * 1024 * 1024;

/// Trusted in-process file capability. A digest is never an external read grant.
#[derive(Clone, Debug)]
pub struct ArtifactIo {
    pub(super) root: PathBuf,
    pub(super) authority: Arc<super::platform::AuthorityGuard>,
}

/// An immutable file verified through its retained handle, bound to its authority root.
/// Fields are private so a worker's claimed hash cannot manufacture publication evidence.
#[derive(Debug)]
pub struct PublishedBlob {
    pub(super) root: PathBuf,
    pub(super) reference: BlobRef,
    pub(super) file: File,
    pub(super) _directories: Vec<File>,
    pub(super) authority: Arc<super::platform::AuthorityGuard>,
}
impl PublishedBlob {
    pub fn blob(&self) -> &BlobRef {
        &self.reference
    }
}
impl ArtifactIo {
    /// Checks a sealed publication's authority without exposing a filesystem path.
    pub fn owns_publication(&self, blob: &PublishedBlob) -> bool {
        self.root == blob.root && self.authority.identity == blob.authority.identity
    }
}
