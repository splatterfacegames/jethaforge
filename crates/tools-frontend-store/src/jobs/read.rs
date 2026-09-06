use super::*;

pub(super) fn u64_at(row: &rusqlite::Row<'_>, name: &str) -> Result<u64> {
    decode_sequence(&row.get::<_, Vec<u8>>(name)?)
}
pub(super) fn optional_u64(row: &rusqlite::Row<'_>, name: &str) -> Result<Option<u64>> {
    row.get::<_, Option<Vec<u8>>>(name)?
        .as_deref()
        .map(decode_sequence)
        .transpose()
}
pub(super) fn observation(value: &str) -> Result<JobObservation> {
    Ok(match value {
        "queued" => JobObservation::Queued,
        "starting" => JobObservation::Starting,
        "running" => JobObservation::Running,
        "cancelling" => JobObservation::Cancelling,
        "unreachable" => JobObservation::Unreachable,
        "terminal" => JobObservation::Terminal,
        _ => return Err(Error::CorruptMetadata("unknown job observation".into())),
    })
}
pub(super) fn outcome(value: &str) -> Result<AttemptOutcome> {
    Ok(match value {
        "succeeded" => AttemptOutcome::Succeeded,
        "failed" => AttemptOutcome::Failed,
        "cancelled" => AttemptOutcome::Cancelled,
        "timed_out" => AttemptOutcome::TimedOut,
        "refused" => AttemptOutcome::Refused,
        _ => return Err(Error::CorruptMetadata("unknown attempt outcome".into())),
    })
}
pub(super) fn outcome_name(value: AttemptOutcome) -> &'static str {
    match value {
        AttemptOutcome::Succeeded => "succeeded",
        AttemptOutcome::Failed => "failed",
        AttemptOutcome::Cancelled => "cancelled",
        AttemptOutcome::TimedOut => "timed_out",
        AttemptOutcome::Refused => "refused",
    }
}
pub(super) fn attempt_row(row: &rusqlite::Row<'_>) -> Result<AttemptView> {
    let evidence_time = optional_u64(row, "evidence_time")?;
    Ok(AttemptView {
        fence: AttemptFence {
            namespace: row.get("namespace")?,
            job_id: row.get("job_id")?,
            attempt_id: row.get("attempt_id")?,
            generation: u64_at(row, "generation")?,
            controller_epoch: u64_at(row, "controller_epoch")?,
            launch_id: row.get("launch_id")?,
        },
        observation: observation(&row.get::<_, String>("observation")?)?,
        outcome: row
            .get::<_, Option<String>>("outcome")?
            .as_deref()
            .map(outcome)
            .transpose()?,
        cleanup: if row.get::<_, bool>("cleanup")? {
            CleanupState::Confirmed
        } else {
            CleanupState::Unknown
        },
        predecessor_attempt_id: row.get("predecessor")?,
        process_identity: row.get("process_identity")?,
        candidate: row.get("candidate")?,
        candidate_sequence: optional_u64(row, "candidate_sequence")?,
        result: row.get("result")?,
        diagnostic: row.get("diagnostic")?,
        evidence: evidence_time
            .map(|time| -> Result<_> {
                Ok(TerminationEvidence {
                    process_identity: row.get("evidence_identity")?,
                    exit_code: row.get("evidence_exit_code")?,
                    process_tree_empty: row.get("evidence_empty")?,
                    reason: row.get("evidence_reason")?,
                    observed_at_ms: time,
                })
            })
            .transpose()?,
    })
}
pub(super) fn read_attempt(
    c: &Connection,
    namespace: &str,
    id: &str,
) -> Result<Option<AttemptView>> {
    c.query_row(
        "SELECT * FROM job_attempts WHERE namespace=?1 AND attempt_id=?2",
        params![namespace, id],
        |row| Ok(attempt_row(row)),
    )
    .optional()?
    .transpose()
}
pub(super) fn read_job(c: &Connection, namespace: &str, id: &str) -> Result<Option<JobView>> {
    let job = c.query_row("SELECT * FROM jobs WHERE namespace=?1 AND job_id=?2", params![namespace,id], |row| Ok((|| -> Result<JobView> {
        let attempt_id: String = row.get("current_attempt_id")?;
        let attempt = read_attempt(c, namespace, &attempt_id)?.ok_or_else(|| Error::CorruptMetadata("job current attempt missing".into()))?;
        let mut inputs = Vec::new();
        let mut q = c.prepare("SELECT source_namespace,resource,revision,sha256 FROM job_inputs WHERE namespace=?1 AND job_id=?2 ORDER BY position")?;
        let mut rows = q.query(params![namespace,id])?;
        while let Some(r) = rows.next()? { inputs.push(RevisionPin { namespace: r.get(0)?, resource: r.get(1)?, revision: r.get(2)?, snapshot_sha256: r.get(3)? }); }
        let mut artifacts = Vec::new();
        let mut q = c.prepare("SELECT artifact_namespace,artifact_id,sha256,byte_count FROM job_artifacts WHERE namespace=?1 AND job_id=?2 ORDER BY position")?;
        let mut rows = q.query(params![namespace,id])?;
        while let Some(r) = rows.next()? { artifacts.push(ArtifactInput { key: ArtifactKey { namespace: r.get(0)?, artifact_id: r.get(1)? },
            blob: BlobRef { sha256: r.get(2)?, byte_count: decode_sequence(&r.get::<_, Vec<u8>>(3)?)? } }); }
        let sequence = u64_at(row,"sequence")?;
        let generation = u64_at(row,"generation")?;
        if attempt.fence.job_id != id || attempt.fence.generation != generation { return Err(Error::CorruptMetadata("job/attempt lineage mismatch".into())); }
        Ok(JobView { namespace: namespace.into(), job_id: id.into(), revision: format!("job-rev-{sequence}"), sequence,
            generation, current_attempt_id: attempt_id, cancel_requested: row.get("cancel_requested")?,
            observation: attempt.observation, outcome: attempt.outcome, cleanup: attempt.cleanup,
            intent: NewJob { job_id: id.into(), attempt_id: row.get("initial_attempt_id")?, inputs, artifacts,
                executor: ExecutorBinding { executor_id: row.get("executor_id")?, executor_version: row.get("executor_version")?,
                    bundle_sha256: row.get("bundle_sha256")?, catalog_revision: row.get("catalog_revision")?, kind: row.get("kind")?,
                    input_descriptor: row.get("input_descriptor")?, result_descriptor: row.get("result_descriptor")? },
                parameters: row.get("parameters")?, semantic_fingerprint: row.get("fingerprint")?,
                budget: JobBudget { wall_time_ms: u64_at(row,"wall_time_ms")?, process_memory_bytes: u64_at(row,"memory_bytes")?,
                    scratch_bytes: u64_at(row,"scratch_bytes")?, output_bytes: u64_at(row,"output_bytes")?,
                    output_count: row.get("output_count")?, max_processes: row.get("max_processes")? } } })
    })())).optional()?;
    job.transpose()
}
