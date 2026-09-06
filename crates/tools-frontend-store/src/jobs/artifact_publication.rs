use super::*;
use crate::artifacts::{metadata, validation};
use std::collections::HashSet;

/// Exact opaque result binding supplied by the registered result validator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultBinding {
    pub catalog_revision: String,
    pub kind: String,
    pub descriptor_sha256: String,
    pub root: String,
}

#[derive(Debug)]
pub struct VerifiedOutput {
    pub artifact_id: String,
    pub published: PublishedBlob,
    pub kind: String,
    pub media_type: String,
    pub verified_media_type: Option<String>,
    pub descriptor: Option<String>,
    pub partial: bool,
}

#[derive(Debug)]
pub struct ArtifactFinalization {
    pub finalization: Finalization,
    pub result_binding: Option<ResultBinding>,
    pub outputs: Vec<VerifiedOutput>,
}

impl Store {
    pub fn finish_attempt_with_artifacts(
        &mut self,
        fence: &AttemptFence,
        packet: &ArtifactFinalization,
    ) -> Result<FinishDisposition> {
        finish_with_outputs(
            self,
            fence,
            &packet.finalization,
            packet.result_binding.as_ref(),
            &packet.outputs,
            true,
        )
    }

    /// Metadata only; does not grant an artifact byte read.
    pub fn attempt_artifacts(
        &self,
        namespace: &str,
        attempt_id: &str,
    ) -> Result<Vec<ArtifactDescriptor>> {
        let tx = self.connection.unchecked_transaction()?;
        outputs(&tx, namespace, attempt_id)
    }

    pub fn attempt_result_binding(
        &self,
        namespace: &str,
        attempt_id: &str,
    ) -> Result<Option<ResultBinding>> {
        result_binding(&self.connection, namespace, attempt_id)
    }
}

fn result_binding(c: &Connection, namespace: &str, attempt: &str) -> Result<Option<ResultBinding>> {
    let value: Option<[Option<String>; 4]> = c.query_row(
        "SELECT result_catalog_revision,result_kind,result_descriptor_sha256,result_root FROM job_attempts WHERE namespace=?1 AND attempt_id=?2",
        params![namespace,attempt], |r| Ok([r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?]),
    ).optional()?;
    match value {
        None | Some([None, None, None, None]) => Ok(None),
        Some(
            [
                Some(catalog_revision),
                Some(kind),
                Some(descriptor_sha256),
                Some(root),
            ],
        ) => Ok(Some(ResultBinding {
            catalog_revision,
            kind,
            descriptor_sha256,
            root,
        })),
        _ => Err(Error::CorruptMetadata(
            "incomplete attempt result binding".into(),
        )),
    }
}

fn outputs(c: &Connection, namespace: &str, attempt: &str) -> Result<Vec<ArtifactDescriptor>> {
    let mut query=c.prepare("SELECT artifact_id,position FROM job_attempt_outputs WHERE namespace=?1 AND attempt_id=?2 ORDER BY position")?;
    let mut rows = query.query(params![namespace, attempt])?;
    let mut values = Vec::new();
    while let Some(row) = rows.next()? {
        let position: u32 = row.get(1)?;
        if values.len() >= 1024 || position as usize != values.len() {
            return Err(Error::CorruptMetadata(
                "attempt output order/count is invalid".into(),
            ));
        }
        let key = ArtifactKey {
            namespace: namespace.into(),
            artifact_id: row.get(0)?,
        };
        values.push(
            metadata::read(c, &key)?.ok_or_else(|| {
                Error::CorruptMetadata("attempt output descriptor missing".into())
            })?,
        );
    }
    Ok(values)
}

fn descriptors(
    fence: &AttemptFence,
    job: &NewJob,
    values: &[VerifiedOutput],
) -> Vec<ArtifactDescriptor> {
    values
        .iter()
        .map(|value| ArtifactDescriptor {
            key: ArtifactKey {
                namespace: fence.namespace.clone(),
                artifact_id: value.artifact_id.clone(),
            },
            blob: value.published.blob().clone(),
            original_name: None,
            declared_media_type: value.media_type.clone(),
            verified_media_type: value.verified_media_type.clone(),
            producer_attempt: Some(fence.attempt_id.clone()),
            sources: job.inputs.clone(),
            kind: Some(value.kind.clone()),
            descriptor: value.descriptor.clone(),
            partial: value.partial,
        })
        .collect()
}

fn validate_before_copy(job: &NewJob, values: &[VerifiedOutput]) -> Result<()> {
    if values.len() > 1024 || job.inputs.len() > 1024 {
        return Err(Error::InvalidInput(
            "publication metadata count exceeds bounds".into(),
        ));
    }
    for pin in &job.inputs {
        validation::pin(pin)?;
    }
    for value in values {
        validation::output_fields(
            &value.artifact_id,
            &value.kind,
            &value.media_type,
            value.verified_media_type.as_deref(),
            value.descriptor.as_deref(),
        )?;
    }
    Ok(())
}

pub(super) fn finish_with_outputs(
    store: &mut Store,
    fence: &AttemptFence,
    result: &Finalization,
    binding: Option<&ResultBinding>,
    values: &[VerifiedOutput],
    require_binding: bool,
) -> Result<FinishDisposition> {
    let tx = store
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Some(attempt) = execution::live_attempt(&tx, fence)? else {
        return Ok(FinishDisposition::StaleAttempt);
    };
    let job = read_job(&tx, &fence.namespace, &fence.job_id)?
        .ok_or_else(|| Error::CorruptMetadata("live attempt job missing".into()))?
        .intent;
    if let Some(outcome) = attempt.outcome {
        if outcome != result.outcome
            || attempt.result.as_ref() != Some(&result.result)
            || attempt.evidence.as_ref() != Some(&result.evidence)
            || attempt.diagnostic != result.diagnostic
            || result_binding(&tx, &fence.namespace, &fence.attempt_id)?.as_ref() != binding
            || values.len() > 1024
        {
            return Ok(FinishDisposition::AlreadyTerminal);
        }
        if validate_before_copy(&job, values).is_err() {
            return Ok(FinishDisposition::AlreadyTerminal);
        }
        let proposed = descriptors(fence, &job, values);
        return Ok(
            if outputs(&tx, &fence.namespace, &fence.attempt_id)? == proposed {
                FinishDisposition::ExactReplay
            } else {
                FinishDisposition::AlreadyTerminal
            },
        );
    }
    execution::check_evidence(&attempt, result)?;
    validate_before_copy(&job, values)?;
    if values.len() > 1024 || values.len() > job.budget.output_count as usize {
        return Err(Error::InvalidInput(
            "attempt output count exceeds budget".into(),
        ));
    }
    if require_binding && result.outcome == AttemptOutcome::Succeeded && binding.is_none() {
        return Err(Error::InvalidInput(
            "successful artifact finalization requires result binding".into(),
        ));
    }
    if let Some(binding) = binding {
        validation::result_binding(binding)?;
        if binding.catalog_revision != job.executor.catalog_revision
            || binding.descriptor_sha256 != job.executor.result_descriptor
        {
            return Err(Error::InvalidInput(
                "result binding differs from admitted executor".into(),
            ));
        }
    }
    // Handle capture is bounded metadata work; blob hashing/copying already finished.
    let authority = if values.is_empty() {
        None
    } else {
        Some(validation::authority(&store.root)?)
    };
    let mut total = 0u64;
    let mut ids = HashSet::new();
    for value in values {
        if !ids.insert(value.artifact_id.as_str())
            || !authority
                .as_ref()
                .is_some_and(|io| io.owns_publication(&value.published))
        {
            return Err(Error::InvalidInput(
                "duplicate output or foreign publication authority".into(),
            ));
        }
        if value.partial == (result.outcome == AttemptOutcome::Succeeded) {
            return Err(Error::InvalidInput(
                "output partial state disagrees with attempt outcome".into(),
            ));
        }
        total = total
            .checked_add(value.published.blob().byte_count)
            .ok_or_else(|| Error::InvalidInput("attempt output total overflow".into()))?;
        if total
            > job
                .budget
                .output_bytes
                .min(store.artifact_limits.job_output_bytes)
        {
            return Err(Error::InvalidInput(
                "attempt output bytes exceed budget".into(),
            ));
        }
    }
    let proposed = descriptors(fence, &job, values);
    for descriptor in &proposed {
        validation::descriptor(descriptor)?;
        if metadata::read(&tx, &descriptor.key)?.is_some() {
            return Err(Error::IdempotencyConflict);
        }
    }
    for (index, descriptor) in proposed.iter().enumerate() {
        metadata::insert(&tx, descriptor, None)?;
        tx.execute("INSERT INTO job_attempt_outputs(namespace,attempt_id,position,artifact_id) VALUES(?1,?2,?3,?4)",params![fence.namespace,fence.attempt_id,index as u32,descriptor.key.artifact_id])?;
    }
    if let Some(binding) = binding {
        tx.execute("UPDATE job_attempts SET result_catalog_revision=?3,result_kind=?4,result_descriptor_sha256=?5,result_root=?6 WHERE namespace=?1 AND attempt_id=?2",params![fence.namespace,fence.attempt_id,binding.catalog_revision,binding.kind,binding.descriptor_sha256,binding.root])?;
    }
    execution::finish_in_tx(&tx, fence, result, "finished")?;
    tx.commit()?;
    Ok(FinishDisposition::Applied)
}
