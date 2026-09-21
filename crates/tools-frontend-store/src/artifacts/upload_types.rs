use crate::{ArtifactKey, BlobRef, Error, Result, RevisionPin};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactLimits {
    pub source_bytes: u64,
    pub job_output_bytes: u64,
    pub chunk_bytes: u32,
}
impl Default for ArtifactLimits {
    fn default() -> Self {
        Self {
            source_bytes: 256 * 1024 * 1024,
            job_output_bytes: 512 * 1024 * 1024,
            chunk_bytes: 4 * 1024 * 1024,
        }
    }
}
impl ArtifactLimits {
    pub(super) fn validate(&self) -> Result<()> {
        if self.chunk_bytes == 0 || self.chunk_bytes > super::types::MAX_CHUNK {
            return Err(Error::InvalidInput("invalid artifact chunk policy".into()));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadSpec {
    pub namespace: String,
    pub actor: String,
    pub upload_id: String,
    pub declared_bytes: u64,
    pub maximum_bytes: u64,
    pub expected_sha256: Option<String>,
    pub original_name: String,
    pub declared_media_type: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadView {
    pub upload_id: String,
    pub offset: u64,
    pub sealed_artifact_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactDescriptor {
    pub key: ArtifactKey,
    pub blob: BlobRef,
    pub original_name: Option<String>,
    pub declared_media_type: String,
    pub verified_media_type: Option<String>,
    pub producer_attempt: Option<String>,
    pub sources: Vec<RevisionPin>,
    pub kind: Option<String>,
    pub descriptor: Option<String>,
    pub partial: bool,
}
pub(super) fn id(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 128
        || !value.as_bytes()[0].is_ascii_alphanumeric()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(Error::InvalidInput(
            "artifact/upload ID must be a flat ASCII identifier".into(),
        ));
    }
    Ok(())
}
pub(super) fn scope(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 8192 || value.contains('\0') {
        return Err(Error::InvalidInput("invalid artifact scope".into()));
    }
    Ok(())
}
pub(super) fn text(value: &str) -> Result<()> {
    if value.len() > 8192 || value.contains('\0') {
        return Err(Error::InvalidInput(
            "artifact metadata exceeds bounds".into(),
        ));
    }
    Ok(())
}
pub(super) fn hash(value: &str) -> Result<()> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::InvalidInput(
            "digest must be lowercase SHA-256 hex".into(),
        ));
    }
    Ok(())
}
