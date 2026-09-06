use super::*;

fn valid_host(c: &Connection, host: &HostEpoch) -> Result<()> {
    let current: Option<(Vec<u8>, String)> = c
        .query_row(
            "SELECT epoch,owner_id FROM runtime_hosts WHERE namespace=?1",
            [&host.namespace],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if current.is_some_and(|(n, id)| n == host.value.to_be_bytes() && id == host.owner_id) {
        Ok(())
    } else {
        Err(Error::StaleFence)
    }
}
fn live_attempt(c: &Connection, fence: &AttemptFence) -> Result<Option<AttemptView>> {
    let Some(attempt) = read_attempt(c, &fence.namespace, &fence.attempt_id)? else {
        return Ok(None);
    };
    let epoch: Option<Vec<u8>> = c
        .query_row(
            "SELECT epoch FROM runtime_hosts WHERE namespace=?1",
            [&fence.namespace],
            |r| r.get(0),
        )
        .optional()?;
    let Some(job) = read_job(c, &fence.namespace, &fence.job_id)? else {
        return Ok(None);
    };
    Ok((attempt.fence == *fence
        && epoch.as_deref() == Some(fence.controller_epoch.to_be_bytes().as_slice())
        && job.current_attempt_id == fence.attempt_id
        && job.generation == fence.generation)
        .then_some(attempt))
}
pub(super) fn finish_in_tx(
    c: &Connection,
    fence: &AttemptFence,
    result: &Finalization,
    kind: &str,
) -> Result<()> {
    let e = &result.evidence;
    c.execute("UPDATE job_attempts SET observation='terminal',outcome=?3,cleanup=1,result=?4,diagnostic=?5,evidence_identity=?6,evidence_exit_code=?7,evidence_empty=?8,evidence_reason=?9,evidence_time=?10 WHERE namespace=?1 AND attempt_id=?2",
        params![fence.namespace,fence.attempt_id,outcome_name(result.outcome),result.result,result.diagnostic,e.process_identity,e.exit_code,e.process_tree_empty,e.reason,e.observed_at_ms.to_be_bytes().as_slice()])?;
    c.execute(
        "UPDATE job_outbox SET state='finished' WHERE namespace=?1 AND launch_id=?2",
        params![fence.namespace, fence.launch_id],
    )?;
    event(c, &fence.namespace, &fence.job_id, &fence.attempt_id, kind)?;
    Ok(())
}
fn check_evidence(attempt: &AttemptView, result: &Finalization) -> Result<()> {
    if !result.evidence.process_tree_empty
        || result.evidence.reason.is_empty()
        || result.evidence.reason.len() > 8192
        || result.evidence.process_identity.len() > 8192
        || result.result.len() > MAX_PAYLOAD
        || result.diagnostic.as_ref().is_some_and(|d| d.len() > 16384)
    {
        return Err(Error::InvalidInput(
            "invalid termination evidence or result bounds".into(),
        ));
    }
    if attempt
        .process_identity
        .as_ref()
        .is_some_and(|id| *id != result.evidence.process_identity)
    {
        return Err(Error::InvalidInput(
            "termination evidence names another process".into(),
        ));
    }
    if result.outcome == AttemptOutcome::Succeeded
        && (result.evidence.exit_code != Some(0)
            || attempt.process_identity.is_none()
            || attempt.candidate.is_none())
    {
        return Err(Error::InvalidInput(
            "success requires candidate, started process and zero exit".into(),
        ));
    }
    Ok(())
}
impl Store {
    /// Bounded startup reconciliation. IDs are storage cursors, never revisions.
    pub fn recovery_attempts(
        &self,
        host: &HostEpoch,
        after_attempt_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<AttemptView>> {
        if limit > 200 {
            return Err(Error::InvalidInput(
                "recovery query limit exceeds 200".into(),
            ));
        }
        let tx = self.connection.unchecked_transaction()?;
        valid_host(&tx, host)?;
        let mut query = tx.prepare("SELECT a.* FROM job_attempts a JOIN jobs j ON j.namespace=a.namespace AND j.job_id=a.job_id WHERE a.namespace=?1 AND a.controller_epoch<?2 AND a.attempt_id>?3 AND a.observation IN ('starting','running','cancelling','unreachable') AND j.current_attempt_id=a.attempt_id ORDER BY a.attempt_id LIMIT ?4")?;
        let mut rows = query.query(params![
            host.namespace,
            host.value.to_be_bytes().as_slice(),
            after_attempt_id.unwrap_or(""),
            limit
        ])?;
        let mut result = Vec::new();
        while let Some(row) = rows.next()? {
            result.push(attempt_row(row)?);
        }
        Ok(result)
    }

    /// Loss of observation is durable, but is neither failure nor proof of cleanup.
    pub fn record_unreachable(&mut self, fence: &AttemptFence, diagnostic: &[u8]) -> Result<()> {
        if diagnostic.is_empty() || diagnostic.len() > 16384 {
            return Err(Error::InvalidInput(
                "unreachable diagnostic bounds invalid".into(),
            ));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let attempt = live_attempt(&tx, fence)?.ok_or(Error::StaleFence)?;
        if attempt.outcome.is_some() || attempt.observation == JobObservation::Queued {
            return Err(Error::InvalidInput(
                "attempt has no unresolved execution".into(),
            ));
        }
        if attempt.observation == JobObservation::Unreachable
            && attempt.diagnostic.as_deref() == Some(diagnostic)
        {
            return Ok(());
        }
        tx.execute("UPDATE job_attempts SET observation='unreachable',diagnostic=?3 WHERE namespace=?1 AND attempt_id=?2", params![fence.namespace,fence.attempt_id,diagnostic])?;
        event(
            &tx,
            &fence.namespace,
            &fence.job_id,
            &fence.attempt_id,
            "unreachable",
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The caller MUST hold the canonical authority's non-inheritable OS host lock.
    pub fn begin_host_epoch(&mut self, namespace: &str, owner_id: &str) -> Result<HostEpoch> {
        if namespace.is_empty() || owner_id.is_empty() {
            return Err(Error::InvalidInput("host identity required".into()));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let previous: Option<Vec<u8>> = tx
            .query_row(
                "SELECT epoch FROM runtime_hosts WHERE namespace=?1",
                [namespace],
                |r| r.get(0),
            )
            .optional()?;
        let value = previous
            .as_deref()
            .map(decode_sequence)
            .transpose()?
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(Error::SequenceExhausted)?;
        tx.execute("INSERT INTO runtime_hosts(namespace,epoch,owner_id) VALUES(?1,?2,?3) ON CONFLICT(namespace) DO UPDATE SET epoch=excluded.epoch,owner_id=excluded.owner_id",params![namespace,value.to_be_bytes().as_slice(),owner_id])?;
        tx.commit()?;
        Ok(HostEpoch {
            namespace: namespace.into(),
            value,
            owner_id: owner_id.into(),
        })
    }
    pub fn claim_launch(&mut self, host: &HostEpoch) -> Result<Option<LaunchClaim>> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        valid_host(&tx, host)?;
        let busy: bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM job_attempts WHERE namespace=?1 AND observation IN ('starting','running','cancelling','unreachable'))",[&host.namespace],|r|r.get(0))?;
        if busy {
            return Ok(None);
        }
        let id: Option<String>=tx.query_row("SELECT o.attempt_id FROM job_outbox o JOIN job_attempts a ON a.namespace=o.namespace AND a.attempt_id=o.attempt_id JOIN jobs j ON j.namespace=a.namespace AND j.job_id=a.job_id WHERE o.namespace=?1 AND o.state='pending' AND a.observation='queued' AND j.current_attempt_id=a.attempt_id AND j.cancel_requested=0 ORDER BY o.rowid LIMIT 1",[&host.namespace],|r|r.get(0)).optional()?;
        let Some(id) = id else { return Ok(None) };
        tx.execute("UPDATE job_attempts SET controller_epoch=?3,observation='starting' WHERE namespace=?1 AND attempt_id=?2",params![host.namespace,id,host.value.to_be_bytes().as_slice()])?;
        tx.execute("UPDATE job_outbox SET state='claimed',controller_epoch=?3 WHERE namespace=?1 AND attempt_id=?2",params![host.namespace,id,host.value.to_be_bytes().as_slice()])?;
        let attempt = read_attempt(&tx, &host.namespace, &id)?
            .ok_or_else(|| Error::CorruptMetadata("claimed attempt missing".into()))?;
        event(
            &tx,
            &host.namespace,
            &attempt.fence.job_id,
            &id,
            "launch_claimed",
        )?;
        let intent = read_job(&tx, &host.namespace, &attempt.fence.job_id)?
            .ok_or_else(|| Error::CorruptMetadata("claimed job missing".into()))?
            .intent;
        tx.commit()?;
        Ok(Some(LaunchClaim { attempt, intent }))
    }
    pub fn record_started(&mut self, fence: &AttemptFence, process_identity: &[u8]) -> Result<()> {
        if process_identity.is_empty() || process_identity.len() > 8192 {
            return Err(Error::InvalidInput("process identity invalid".into()));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let attempt = live_attempt(&tx, fence)?.ok_or(Error::StaleFence)?;
        if let Some(existing) = &attempt.process_identity {
            if existing == process_identity && attempt.outcome.is_none() {
                return Ok(());
            }
            return Err(Error::IdempotencyConflict);
        }
        if !matches!(
            attempt.observation,
            JobObservation::Starting | JobObservation::Cancelling
        ) {
            return Err(Error::InvalidInput("attempt is not starting".into()));
        }
        tx.execute("UPDATE job_attempts SET process_identity=?3,observation=CASE WHEN observation='cancelling' THEN 'cancelling' ELSE 'running' END WHERE namespace=?1 AND attempt_id=?2",params![fence.namespace,fence.attempt_id,process_identity])?;
        event(
            &tx,
            &fence.namespace,
            &fence.job_id,
            &fence.attempt_id,
            "started",
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn record_candidate(
        &mut self,
        fence: &AttemptFence,
        worker_sequence: u64,
        candidate: &[u8],
    ) -> Result<()> {
        if worker_sequence == 0 || candidate.is_empty() || candidate.len() > MAX_PAYLOAD {
            return Err(Error::InvalidInput("candidate bounds invalid".into()));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let attempt = live_attempt(&tx, fence)?.ok_or(Error::StaleFence)?;
        if let Some(existing) = &attempt.candidate {
            if existing == candidate && attempt.candidate_sequence == Some(worker_sequence) {
                return Ok(());
            }
            return Err(Error::IdempotencyConflict);
        }
        if !matches!(
            attempt.observation,
            JobObservation::Running | JobObservation::Cancelling | JobObservation::Unreachable
        ) {
            return Err(Error::InvalidInput("attempt is not running".into()));
        }
        tx.execute("UPDATE job_attempts SET candidate=?3,candidate_sequence=?4 WHERE namespace=?1 AND attempt_id=?2",params![fence.namespace,fence.attempt_id,candidate,worker_sequence.to_be_bytes().as_slice()])?;
        event(
            &tx,
            &fence.namespace,
            &fence.job_id,
            &fence.attempt_id,
            "candidate_received",
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn finish_attempt(
        &mut self,
        fence: &AttemptFence,
        result: &Finalization,
    ) -> Result<FinishDisposition> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some(attempt) = live_attempt(&tx, fence)? else {
            return Ok(FinishDisposition::StaleAttempt);
        };
        if let Some(outcome) = attempt.outcome {
            return Ok(
                if outcome == result.outcome
                    && attempt.result.as_ref() == Some(&result.result)
                    && attempt.evidence.as_ref() == Some(&result.evidence)
                    && attempt.diagnostic == result.diagnostic
                {
                    FinishDisposition::ExactReplay
                } else {
                    FinishDisposition::AlreadyTerminal
                },
            );
        }
        check_evidence(&attempt, result)?;
        finish_in_tx(&tx, fence, result, "finished")?;
        tx.commit()?;
        Ok(FinishDisposition::Applied)
    }
    pub fn recover_attempt(
        &mut self,
        host: &HostEpoch,
        old: &AttemptFence,
        evidence: &TerminationEvidence,
    ) -> Result<()> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        valid_host(&tx, host)?;
        if host.namespace != old.namespace || old.controller_epoch >= host.value {
            return Err(Error::StaleFence);
        }
        let attempt =
            read_attempt(&tx, &old.namespace, &old.attempt_id)?.ok_or(Error::StaleFence)?;
        let job = read_job(&tx, &old.namespace, &old.job_id)?.ok_or(Error::StaleFence)?;
        if attempt.fence != *old
            || job.current_attempt_id != old.attempt_id
            || attempt.outcome.is_some()
            || attempt.observation == JobObservation::Queued
        {
            return Err(Error::StaleFence);
        }
        let result = Finalization {
            outcome: if job.cancel_requested {
                AttemptOutcome::Cancelled
            } else {
                AttemptOutcome::Failed
            },
            result: Vec::new(),
            evidence: evidence.clone(),
            diagnostic: None,
        };
        check_evidence(&attempt, &result)?;
        finish_in_tx(&tx, old, &result, "recovered_after_stop")?;
        tx.commit()?;
        Ok(())
    }
}
