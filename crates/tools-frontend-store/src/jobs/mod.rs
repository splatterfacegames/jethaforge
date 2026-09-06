mod artifact_publication;
mod controls;
mod execution;
mod read;
mod types;
use crate::*;
pub use artifact_publication::{ArtifactFinalization, ResultBinding, VerifiedOutput};
use read::*;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
pub use types::*;

const MAX_PAYLOAD: usize = 1024 * 1024;
pub(crate) fn validate_operation(s: &OperationIdentity) -> Result<()> {
    for (name, value) in [
        ("namespace", &s.namespace),
        ("actor", &s.actor),
        ("resource", &s.resource),
        ("operation_id", &s.operation_id),
        ("catalog_revision", &s.binding.catalog_revision),
        ("kind", &s.binding.kind),
        ("descriptor", &s.binding.descriptor),
    ] {
        if value.is_empty() {
            return Err(Error::InvalidInput(format!("{name} is required")));
        }
    }
    Ok(())
}
fn replay(c: &Connection, s: &OperationIdentity) -> Result<Option<Receipt>> {
    let found = lookup(c, &s.namespace, &s.actor, &s.resource, &s.operation_id)?;
    if let Some(r) = &found {
        let identity: Vec<u8> = c.query_row("SELECT semantic_identity FROM receipts WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4",
            params![s.namespace,s.actor,s.resource,s.operation_id], |r| r.get(0))?;
        if identity != s.semantic_identity
            || r.binding != s.binding
            || r.input_revision != s.expected_revision
        {
            return Err(Error::IdempotencyConflict);
        }
    }
    Ok(found)
}
fn base_receipt(s: &OperationIdentity, result: Vec<u8>) -> Receipt {
    Receipt {
        namespace: s.namespace.clone(),
        actor: s.actor.clone(),
        resource: s.resource.clone(),
        operation_id: s.operation_id.clone(),
        binding: s.binding.clone(),
        input_revision: s.expected_revision.clone(),
        output_revision: None,
        sequence: None,
        event_cursor: None,
        status: ReceiptStatus::Accepted,
        result,
        error_code: None,
        error_detail: None,
    }
}
fn reject(r: &mut Receipt, code: &str) {
    r.status = ReceiptStatus::Rejected;
    r.result.clear();
    r.error_code = Some(code.into());
    r.error_detail = Some(code.replace('_', " "));
}
fn insert_receipt(c: &Connection, s: &OperationIdentity, r: &Receipt) -> Result<()> {
    c.execute("INSERT INTO receipts(namespace,actor,resource,operation_id,catalog_revision,kind,descriptor,semantic_identity,input_revision,output_revision,sequence,event_cursor,status,result,error_code,error_detail) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
        params![s.namespace,s.actor,s.resource,s.operation_id,s.binding.catalog_revision,s.binding.kind,s.binding.descriptor,s.semantic_identity,
            r.input_revision,r.output_revision,r.sequence.map(|n|n.to_be_bytes().to_vec()),r.event_cursor.map(|n|n.to_be_bytes().to_vec()),
            match r.status { ReceiptStatus::Accepted=>"accepted", ReceiptStatus::Succeeded=>"succeeded",ReceiptStatus::Rejected=>"rejected" },
            r.result,r.error_code,r.error_detail])?;
    Ok(())
}
fn valid_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn validate_job(j: &NewJob) -> Result<()> {
    for value in [
        &j.job_id,
        &j.attempt_id,
        &j.executor.executor_id,
        &j.executor.executor_version,
        &j.executor.catalog_revision,
        &j.executor.kind,
    ] {
        if value.is_empty() || value.len() > 512 || value.contains('\0') {
            return Err(Error::InvalidInput("job identity is invalid".into()));
        }
    }
    if ![
        &j.executor.bundle_sha256,
        &j.executor.input_descriptor,
        &j.executor.result_descriptor,
    ]
    .iter()
    .all(|s| valid_hash(s))
    {
        return Err(Error::InvalidInput(
            "executor digests must be SHA-256".into(),
        ));
    }
    if j.parameters.len() > MAX_PAYLOAD
        || j.semantic_fingerprint.len() > MAX_PAYLOAD
        || j.inputs.len() > 1024
        || j.artifacts.len() > 1024
    {
        return Err(Error::InvalidInput("job input bounds exceeded".into()));
    }
    if j.budget.wall_time_ms == 0
        || j.budget.process_memory_bytes == 0
        || j.budget.max_processes == 0
    {
        return Err(Error::InvalidInput(
            "job time, memory and process budgets must be positive".into(),
        ));
    }
    for p in &j.inputs {
        if p.namespace.is_empty()
            || p.resource.is_empty()
            || p.revision.is_empty()
            || !valid_hash(&p.snapshot_sha256)
        {
            return Err(Error::InvalidInput("invalid revision pin".into()));
        }
    }
    for a in &j.artifacts {
        if a.key.namespace.is_empty() || a.key.artifact_id.is_empty() || !valid_hash(&a.blob.sha256)
        {
            return Err(Error::InvalidInput("invalid artifact pin".into()));
        }
    }
    Ok(())
}
fn event(
    c: &Connection,
    namespace: &str,
    job_id: &str,
    attempt_id: &str,
    kind: &str,
) -> Result<(u64, u64)> {
    let bytes: Vec<u8> = c.query_row(
        "SELECT sequence FROM jobs WHERE namespace=?1 AND job_id=?2",
        params![namespace, job_id],
        |r| r.get(0),
    )?;
    let sequence = decode_sequence(&bytes)?
        .checked_add(1)
        .ok_or(Error::SequenceExhausted)?;
    let last: Option<Vec<u8>> = c
        .query_row(
            "SELECT cursor FROM job_events ORDER BY cursor DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let cursor = last
        .as_deref()
        .map(decode_sequence)
        .transpose()?
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(Error::SequenceExhausted)?;
    c.execute(
        "UPDATE jobs SET sequence=?3 WHERE namespace=?1 AND job_id=?2",
        params![namespace, job_id, sequence.to_be_bytes().as_slice()],
    )?;
    c.execute("INSERT INTO job_events(cursor,namespace,job_id,sequence,attempt_id,kind) VALUES(?1,?2,?3,?4,?5,?6)",params![cursor.to_be_bytes().as_slice(),namespace,job_id,sequence.to_be_bytes().as_slice(),attempt_id,kind])?;
    Ok((sequence, cursor))
}
fn insert_attempt(
    c: &Connection,
    namespace: &str,
    job: &str,
    attempt: &str,
    generation: u64,
    predecessor: Option<&str>,
) -> Result<()> {
    let launch = format!("launch:{attempt}");
    c.execute("INSERT INTO job_attempts(namespace,job_id,attempt_id,generation,controller_epoch,launch_id,predecessor,observation,cleanup) VALUES(?1,?2,?3,?4,?5,?6,?7,'queued',0)",
        params![namespace,job,attempt,generation.to_be_bytes().as_slice(),0u64.to_be_bytes().as_slice(),launch,predecessor])?;
    c.execute("INSERT INTO job_outbox(namespace,launch_id,attempt_id,state,controller_epoch) VALUES(?1,?2,?3,'pending',?4)",params![namespace,launch,attempt,0u64.to_be_bytes().as_slice()])?;
    Ok(())
}
fn insert_job(c: &Connection, namespace: &str, j: &NewJob) -> Result<()> {
    let e = &j.executor;
    let b = &j.budget;
    c.execute("INSERT INTO jobs(namespace,job_id,initial_attempt_id,current_attempt_id,generation,sequence,cancel_requested,executor_id,executor_version,bundle_sha256,catalog_revision,kind,input_descriptor,result_descriptor,parameters,fingerprint,wall_time_ms,memory_bytes,scratch_bytes,output_bytes,output_count,max_processes) VALUES(?1,?2,?3,?3,?4,?5,0,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
        params![namespace,j.job_id,j.attempt_id,1u64.to_be_bytes().as_slice(),0u64.to_be_bytes().as_slice(),e.executor_id,e.executor_version,e.bundle_sha256,e.catalog_revision,e.kind,e.input_descriptor,e.result_descriptor,j.parameters,j.semantic_fingerprint,b.wall_time_ms.to_be_bytes().as_slice(),b.process_memory_bytes.to_be_bytes().as_slice(),b.scratch_bytes.to_be_bytes().as_slice(),b.output_bytes.to_be_bytes().as_slice(),b.output_count,b.max_processes])?;
    for (i, p) in j.inputs.iter().enumerate() {
        c.execute("INSERT INTO job_inputs(namespace,job_id,position,source_namespace,resource,revision,sha256) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![namespace,j.job_id,i as u32,p.namespace,p.resource,p.revision,p.snapshot_sha256])?;
    }
    for (i, a) in j.artifacts.iter().enumerate() {
        c.execute("INSERT INTO job_artifacts(namespace,job_id,position,artifact_namespace,artifact_id,sha256,byte_count) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![namespace,j.job_id,i as u32,a.key.namespace,a.key.artifact_id,a.blob.sha256,a.blob.byte_count.to_be_bytes().as_slice()])?;
    }
    insert_attempt(c, namespace, &j.job_id, &j.attempt_id, 1, None)
}
impl Store {
    /// Adapter supplies authorized, schema-validated bytes. Initial replay is immutable.
    pub fn admit_job(&mut self, request: &JobSubmission) -> Result<Receipt> {
        let s = &request.operation;
        validate_operation(s)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(r) = replay(&tx, s)? {
            return Ok(r);
        }
        validate_job(&request.job)?;
        if request.accepted_result.len() > MAX_PAYLOAD {
            return Err(Error::InvalidInput("job receipt exceeds bound".into()));
        }
        let mut receipt = base_receipt(s, request.accepted_result.clone());
        let current: Option<String> = tx
            .query_row(
                "SELECT revision FROM resources WHERE namespace=?1 AND resource=?2",
                params![s.namespace, s.resource],
                |r| r.get(0),
            )
            .optional()?;
        if current != s.expected_revision {
            reject(&mut receipt, "REVISION_CONFLICT");
        }
        if receipt.status != ReceiptStatus::Rejected {
            for p in &request.job.inputs {
                let digest: Option<String>=tx.query_row("SELECT digest FROM revisions WHERE namespace=?1 AND resource=?2 AND revision=?3",params![p.namespace,p.resource,p.revision],|r|r.get(0)).optional()?;
                if digest.as_deref() != Some(p.snapshot_sha256.as_str()) {
                    reject(&mut receipt, "INPUT_REVISION_MISMATCH");
                    break;
                }
            }
        }
        if receipt.status != ReceiptStatus::Rejected {
            // Full byte verification happens outside admission, in worker input staging.
            for a in &request.job.artifacts {
                let descriptor = crate::artifacts::metadata::read(&tx, &a.key)?;
                let metadata = fs::metadata(self.root.join("blobs/artifact").join(&a.blob.sha256));
                if !descriptor.is_some_and(|d| d.blob == a.blob && !d.partial)
                    || !metadata.is_ok_and(|m| m.is_file() && m.len() == a.blob.byte_count)
                {
                    reject(&mut receipt, "ARTIFACT_UNAVAILABLE");
                    break;
                }
            }
        }
        let mut wrote_receipt = false;
        if receipt.status != ReceiptStatus::Rejected {
            if let Some(commit) = &request.source_commit {
                let source = Submission {
                    namespace: s.namespace.clone(),
                    actor: s.actor.clone(),
                    resource: s.resource.clone(),
                    operation_id: s.operation_id.clone(),
                    binding: s.binding.clone(),
                    semantic_identity: s.semantic_identity.clone(),
                    expected_revision: s.expected_revision.clone(),
                    decision: Decision::Commit {
                        snapshot: commit.snapshot.clone(),
                        result: commit.result.clone(),
                    },
                };
                receipt = operation_tx::submit_in_tx(&self.root, &tx, &source)?;
                receipt.status = ReceiptStatus::Accepted;
                receipt.result = request.accepted_result.clone();
                tx.execute("UPDATE receipts SET status='accepted',result=?5 WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4",params![s.namespace,s.actor,s.resource,s.operation_id,receipt.result])?;
                wrote_receipt = true;
            }
            insert_job(&tx, &s.namespace, &request.job)?;
            event(
                &tx,
                &s.namespace,
                &request.job.job_id,
                &request.job.attempt_id,
                "admitted",
            )?;
        }
        if !wrote_receipt {
            insert_receipt(&tx, s, &receipt)?;
        }
        tx.commit()?;
        Ok(receipt)
    }
    pub fn job(&self, namespace: &str, job_id: &str) -> Result<Option<JobView>> {
        read_job(&self.connection, namespace, job_id)
    }
    pub fn attempts(
        &self,
        namespace: &str,
        job_id: &str,
        after_generation: u64,
        limit: u32,
    ) -> Result<Vec<AttemptView>> {
        if limit > 200 {
            return Err(Error::InvalidInput(
                "attempt query limit exceeds 200".into(),
            ));
        }
        let mut q=self.connection.prepare("SELECT * FROM job_attempts WHERE namespace=?1 AND job_id=?2 AND generation>?3 ORDER BY generation LIMIT ?4")?;
        let mut rows = q.query(params![
            namespace,
            job_id,
            after_generation.to_be_bytes().as_slice(),
            limit
        ])?;
        let mut items = Vec::new();
        while let Some(row) = rows.next()? {
            items.push(attempt_row(row)?);
        }
        Ok(items)
    }
    pub fn runtime_events_after(
        &self,
        namespace: &str,
        after: u64,
        limit: u32,
    ) -> Result<Vec<RuntimeEvent>> {
        if limit > 200 {
            return Err(Error::InvalidInput("event query limit exceeds 200".into()));
        }
        let mut q = self.connection.prepare(
            "SELECT * FROM job_events WHERE namespace=?1 AND cursor>?2 ORDER BY cursor LIMIT ?3",
        )?;
        let mut rows = q.query(params![namespace, after.to_be_bytes().as_slice(), limit])?;
        let mut events = Vec::new();
        while let Some(r) = rows.next()? {
            let sequence = u64_at(r, "sequence")?;
            events.push(RuntimeEvent {
                cursor: u64_at(r, "cursor")?,
                namespace: r.get("namespace")?,
                job_id: r.get("job_id")?,
                job_revision: format!("job-rev-{sequence}"),
                job_sequence: sequence,
                attempt_id: r.get("attempt_id")?,
                kind: r.get("kind")?,
            });
        }
        Ok(events)
    }
}
