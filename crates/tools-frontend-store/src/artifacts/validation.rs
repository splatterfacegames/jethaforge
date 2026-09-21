//! Bounded metadata checks shared by source and job publication packets.
use super::{ArtifactDescriptor, upload_types};
use crate::{Error, Result, ResultBinding};

pub(crate) fn authority(root: &std::path::Path) -> Result<super::ArtifactIo> {
    super::ArtifactIo::capture(root)
}

pub(crate) fn output_fields(
    artifact_id: &str,
    kind: &str,
    media_type: &str,
    verified_media_type: Option<&str>,
    descriptor: Option<&str>,
) -> Result<()> {
    upload_types::id(artifact_id)?;
    upload_types::scope(kind)?;
    upload_types::scope(media_type)?;
    if let Some(value) = verified_media_type {
        upload_types::scope(value)?;
    }
    if let Some(value) = descriptor {
        upload_types::text(value)?;
    }
    Ok(())
}

pub(crate) fn pin(value: &crate::RevisionPin) -> Result<()> {
    upload_types::scope(&value.namespace)?;
    upload_types::scope(&value.resource)?;
    upload_types::scope(&value.revision)?;
    upload_types::hash(&value.snapshot_sha256)
}

pub(crate) fn result_binding(binding: &ResultBinding) -> Result<()> {
    upload_types::scope(&binding.catalog_revision)?;
    upload_types::scope(&binding.kind)?;
    upload_types::hash(&binding.descriptor_sha256)?;
    upload_types::scope(&binding.root)
}

pub(crate) fn descriptor(value: &ArtifactDescriptor) -> Result<()> {
    upload_types::scope(&value.key.namespace)?;
    upload_types::id(&value.key.artifact_id)?;
    upload_types::hash(&value.blob.sha256)?;
    upload_types::scope(&value.declared_media_type)?;
    for text in [&value.original_name, &value.descriptor]
        .into_iter()
        .flatten()
    {
        upload_types::text(text)?;
    }
    for text in [
        &value.verified_media_type,
        &value.producer_attempt,
        &value.kind,
    ]
    .into_iter()
    .flatten()
    {
        upload_types::scope(text)?;
    }
    if value.sources.len() > 1024 {
        return Err(Error::InvalidInput(
            "artifact source count exceeds bounds".into(),
        ));
    }
    for pin in &value.sources {
        self::pin(pin)?;
    }
    Ok(())
}
