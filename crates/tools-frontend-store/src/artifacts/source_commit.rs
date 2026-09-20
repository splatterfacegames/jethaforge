use super::{metadata, validation};
use crate::*;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::HashSet;

#[derive(Debug)]
pub struct SourceArtifactOutput {
    pub descriptor: ArtifactDescriptor,
    pub published: PublishedBlob,
}
#[derive(Debug)]
pub struct SourceArtifactSubmission {
    pub submission: Submission,
    pub inputs: Vec<RevisionPin>,
    pub outputs: Vec<SourceArtifactOutput>,
    pub result_binding: Option<ResultBinding>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceArtifactLimits {
    pub maximum_outputs: u32,
    pub maximum_total_bytes: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceArtifactPublication {
    pub result_binding: ResultBinding,
    pub inputs: Vec<RevisionPin>,
    pub outputs: Vec<ArtifactDescriptor>,
}

impl Store {
    pub fn submit_with_artifacts(
        &mut self,
        packet: &SourceArtifactSubmission,
        limits: &SourceArtifactLimits,
    ) -> Result<Receipt> {
        let source = &packet.submission;
        jobs::validate_operation(&OperationIdentity::from(source))?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Delegate immutable replay to the existing source path before touching new fields.
        if lookup(
            &tx,
            &source.namespace,
            &source.actor,
            &source.resource,
            &source.operation_id,
        )?
        .is_some()
        {
            return operation_tx::submit_in_tx(&self.root, &tx, source);
        }
        let current: Option<String> = tx
            .query_row(
                "SELECT revision FROM resources WHERE namespace=?1 AND resource=?2",
                params![source.namespace, source.resource],
                |r| r.get(0),
            )
            .optional()?;
        if current != source.expected_revision || matches!(source.decision, Decision::Reject { .. })
        {
            let receipt = operation_tx::submit_in_tx(&self.root, &tx, source)?;
            tx.commit()?;
            return Ok(receipt);
        }
        validate_limits(packet, limits)?;
        let binding = packet.result_binding.as_ref().ok_or_else(|| {
            Error::InvalidInput("source publication requires result binding".into())
        })?;
        validation::result_binding(binding)?;
        if !pins_match(&tx, source, &packet.inputs)? {
            let rejection = Submission {
                namespace: source.namespace.clone(),
                actor: source.actor.clone(),
                resource: source.resource.clone(),
                operation_id: source.operation_id.clone(),
                binding: source.binding.clone(),
                semantic_identity: source.semantic_identity.clone(),
                expected_revision: source.expected_revision.clone(),
                decision: Decision::Reject {
                    code: "INPUT_REVISION_MISMATCH".into(),
                    detail: "source publication input revision mismatch".into(),
                },
            };
            let receipt = operation_tx::submit_in_tx(&self.root, &tx, &rejection)?;
            tx.commit()?;
            return Ok(receipt);
        }
        let authority = if packet.outputs.is_empty() {
            None
        } else {
            Some(validation::authority(&self.root)?)
        };
        let mut ids = HashSet::new();
        for output in &packet.outputs {
            let d = &output.descriptor;
            validation::descriptor(d)?;
            if d.key.namespace != source.namespace
                || d.producer_attempt.is_some()
                || d.partial
                || d.sources != packet.inputs
                || d.blob != *output.published.blob()
                || !ids.insert(d.key.artifact_id.as_str())
                || !authority
                    .as_ref()
                    .is_some_and(|io| io.owns_publication(&output.published))
            {
                return Err(Error::InvalidInput(
                    "invalid source artifact provenance or publication authority".into(),
                ));
            }
            if let Some(existing) = metadata::read(&tx, &d.key)? {
                if existing != *d {
                    return Err(Error::IdempotencyConflict);
                }
            } else {
                metadata::insert(&tx, d, None)?;
            }
        }
        let receipt = operation_tx::submit_in_tx(&self.root, &tx, source)?;
        if receipt.status != ReceiptStatus::Succeeded {
            return Err(Error::CorruptMetadata(
                "admitted source publication unexpectedly rejected".into(),
            ));
        }
        tx.execute("INSERT INTO source_operation_publications(namespace,actor,resource,operation_id,result_catalog_revision,result_kind,result_descriptor_sha256,result_root) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![source.namespace,source.actor,source.resource,source.operation_id,binding.catalog_revision,binding.kind,binding.descriptor_sha256,binding.root])?;
        for (position, pin) in packet.inputs.iter().enumerate() {
            tx.execute("INSERT INTO source_operation_inputs(namespace,actor,resource,operation_id,position,source_namespace,source_resource,revision,sha256) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![source.namespace,source.actor,source.resource,source.operation_id,position as u32,pin.namespace,pin.resource,pin.revision,pin.snapshot_sha256])?;
        }
        for (position, output) in packet.outputs.iter().enumerate() {
            tx.execute("INSERT INTO source_operation_artifacts(namespace,actor,resource,operation_id,position,artifact_namespace,artifact_id) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![source.namespace,source.actor,source.resource,source.operation_id,position as u32,output.descriptor.key.namespace,output.descriptor.key.artifact_id])?;
        }
        tx.commit()?;
        Ok(receipt)
    }

    /// Metadata only; descriptor byte delivery remains separately authorized and verified.
    pub fn source_artifact_publication(
        &self,
        namespace: &str,
        actor: &str,
        resource: &str,
        operation_id: &str,
    ) -> Result<Option<SourceArtifactPublication>> {
        let tx = self.connection.unchecked_transaction()?;
        let binding=tx.query_row("SELECT result_catalog_revision,result_kind,result_descriptor_sha256,result_root FROM source_operation_publications WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4",params![namespace,actor,resource,operation_id],|r|Ok(ResultBinding {catalog_revision:r.get(0)?,kind:r.get(1)?,descriptor_sha256:r.get(2)?,root:r.get(3)?})).optional()?;
        let Some(result_binding) = binding else {
            return Ok(None);
        };
        let mut inputs = Vec::new();
        let mut query=tx.prepare("SELECT position,source_namespace,source_resource,revision,sha256 FROM source_operation_inputs WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4 ORDER BY position")?;
        let mut rows = query.query(params![namespace, actor, resource, operation_id])?;
        while let Some(row) = rows.next()? {
            check_position(inputs.len(), row.get(0)?)?;
            inputs.push(RevisionPin {
                namespace: row.get(1)?,
                resource: row.get(2)?,
                revision: row.get(3)?,
                snapshot_sha256: row.get(4)?,
            });
        }
        drop(rows);
        drop(query);
        let mut outputs = Vec::new();
        let mut query=tx.prepare("SELECT position,artifact_namespace,artifact_id FROM source_operation_artifacts WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4 ORDER BY position")?;
        let mut rows = query.query(params![namespace, actor, resource, operation_id])?;
        while let Some(row) = rows.next()? {
            check_position(outputs.len(), row.get(0)?)?;
            let key = ArtifactKey {
                namespace: row.get(1)?,
                artifact_id: row.get(2)?,
            };
            outputs.push(metadata::read(&tx, &key)?.ok_or_else(|| {
                Error::CorruptMetadata("source operation artifact descriptor missing".into())
            })?);
        }
        Ok(Some(SourceArtifactPublication {
            result_binding,
            inputs,
            outputs,
        }))
    }
}

fn check_position(count: usize, position: u32) -> Result<()> {
    if count >= 1024 || position as usize != count {
        return Err(Error::CorruptMetadata(
            "source publication order/count invalid".into(),
        ));
    }
    Ok(())
}

fn validate_limits(packet: &SourceArtifactSubmission, limits: &SourceArtifactLimits) -> Result<()> {
    if limits.maximum_outputs == 0
        || limits.maximum_outputs > 1024
        || limits.maximum_total_bytes == 0
        || packet.outputs.len() > limits.maximum_outputs as usize
        || packet.inputs.len() > 1024
    {
        return Err(Error::InvalidInput(
            "source publication metadata bounds exceeded".into(),
        ));
    }
    let mut total = 0u64;
    for output in &packet.outputs {
        total = total
            .checked_add(output.published.blob().byte_count)
            .ok_or_else(|| Error::InvalidInput("source output total overflow".into()))?;
        if total > limits.maximum_total_bytes {
            return Err(Error::InvalidInput(
                "source output bytes exceed budget".into(),
            ));
        }
    }
    Ok(())
}

fn pins_match(c: &Connection, source: &Submission, pins: &[RevisionPin]) -> Result<bool> {
    let mut unique = HashSet::new();
    let mut own = source.expected_revision.is_none();
    for pin in pins {
        validation::pin(pin)?;
        if !unique.insert((&pin.namespace, &pin.resource, &pin.revision)) {
            return Ok(false);
        }
        let digest: Option<String> = c
            .query_row(
                "SELECT digest FROM revisions WHERE namespace=?1 AND resource=?2 AND revision=?3",
                params![pin.namespace, pin.resource, pin.revision],
                |r| r.get(0),
            )
            .optional()?;
        if digest.as_ref() != Some(&pin.snapshot_sha256) {
            return Ok(false);
        }
        if pin.namespace == source.namespace
            && pin.resource == source.resource
            && Some(&pin.revision) == source.expected_revision.as_ref()
        {
            own = true;
        }
    }
    Ok(own)
}
