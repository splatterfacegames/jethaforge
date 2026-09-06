use super::{ArtifactDescriptor, upload_types};
use crate::{ArtifactKey, BlobRef, Error, Result, RevisionPin, decode_sequence};
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) fn read(c: &Connection, key: &ArtifactKey) -> Result<Option<ArtifactDescriptor>> {
    upload_types::scope(&key.namespace)?;
    upload_types::id(&key.artifact_id)?;
    let descriptor=c.query_row("SELECT sha256,byte_count,original_name,declared_media_type,verified_media_type,producer_attempt,kind,descriptor,partial FROM artifacts WHERE namespace=?1 AND artifact_id=?2",params![key.namespace,key.artifact_id],|r|Ok((||->Result<ArtifactDescriptor>{
        let mut sources=Vec::new();let mut query=c.prepare("SELECT source_namespace,resource,revision,sha256 FROM artifact_sources WHERE namespace=?1 AND artifact_id=?2 ORDER BY position")?;
        let mut rows=query.query(params![key.namespace,key.artifact_id])?;while let Some(row)=rows.next()? {if sources.len()>=1024{return Err(Error::CorruptMetadata("artifact sources exceed bounds".into()));}sources.push(RevisionPin{namespace:row.get(0)?,resource:row.get(1)?,revision:row.get(2)?,snapshot_sha256:row.get(3)?});}
        Ok(ArtifactDescriptor{key:key.clone(),blob:BlobRef{sha256:r.get(0)?,byte_count:decode_sequence(&r.get::<_,Vec<u8>>(1)?)?},original_name:r.get(2)?,declared_media_type:r.get(3)?,verified_media_type:r.get(4)?,producer_attempt:r.get(5)?,kind:r.get(6)?,descriptor:r.get(7)?,partial:r.get(8)?,sources})
    })())).optional()?;
    descriptor.transpose()
}
pub(crate) fn insert(
    c: &Connection,
    d: &ArtifactDescriptor,
    origin_upload: Option<&str>,
) -> Result<()> {
    upload_types::scope(&d.key.namespace)?;
    upload_types::id(&d.key.artifact_id)?;
    upload_types::hash(&d.blob.sha256)?;
    if d.sources.len() > 1024 {
        return Err(Error::InvalidInput(
            "artifact source count exceeds bounds".into(),
        ));
    }
    c.execute("INSERT INTO artifacts(namespace,artifact_id,sha256,byte_count,original_name,declared_media_type,verified_media_type,producer_attempt,kind,descriptor,partial,origin_upload_id) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![d.key.namespace,d.key.artifact_id,d.blob.sha256,d.blob.byte_count.to_be_bytes().as_slice(),d.original_name,d.declared_media_type,d.verified_media_type,d.producer_attempt,d.kind,d.descriptor,d.partial,origin_upload])?;
    for (i, pin) in d.sources.iter().enumerate() {
        c.execute("INSERT INTO artifact_sources(namespace,artifact_id,position,source_namespace,resource,revision,sha256) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![d.key.namespace,d.key.artifact_id,i as u32,pin.namespace,pin.resource,pin.revision,pin.snapshot_sha256])?;
    }
    Ok(())
}
