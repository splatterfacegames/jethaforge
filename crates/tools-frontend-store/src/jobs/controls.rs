use super::*;

fn disposition_name(value: ControlDisposition) -> &'static str {
    match value {
        ControlDisposition::Requested => "requested",
        ControlDisposition::AlreadyTerminal => "already_terminal",
        ControlDisposition::CancellationTooLate => "too_late",
        ControlDisposition::Rejected => "rejected",
    }
}
fn disposition(value: &str) -> Result<ControlDisposition> {
    Ok(match value {
        "requested" => ControlDisposition::Requested,
        "already_terminal" => ControlDisposition::AlreadyTerminal,
        "too_late" => ControlDisposition::CancellationTooLate,
        "rejected" => ControlDisposition::Rejected,
        _ => return Err(Error::CorruptMetadata("unknown control disposition".into())),
    })
}
impl Store {
    /// Controls change durable desired state. Physical stop is established separately.
    pub fn control_job(
        &mut self,
        request: &ControlSubmission,
    ) -> Result<(Receipt, ControlDisposition)> {
        let s = &request.operation;
        validate_operation(s)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(r) = replay(&tx, s)? {
            let value: Option<String>=tx.query_row("SELECT disposition FROM job_control_receipts WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4",params![s.namespace,s.actor,s.resource,s.operation_id],|r|r.get(0)).optional()?;
            return Ok((
                r,
                disposition(&value.ok_or_else(|| {
                    Error::CorruptMetadata("control receipt metadata missing".into())
                })?)?,
            ));
        }
        if s.resource != format!("job/{}", request.job_id)
            || request.accepted_result.len() > MAX_PAYLOAD
        {
            return Err(Error::InvalidInput("control target or size invalid".into()));
        }
        let mut receipt = base_receipt(s, request.accepted_result.clone());
        let mut result = ControlDisposition::Rejected;
        if let Some(job) = read_job(&tx, &s.namespace, &request.job_id)? {
            let (attempt_id, generation) = match &request.control {
                JobControl::Cancel {
                    attempt_id,
                    generation,
                } => (attempt_id, *generation),
                JobControl::Retry {
                    prior_attempt_id,
                    generation,
                    ..
                } => (prior_attempt_id, *generation),
            };
            if s.expected_revision.as_deref() != Some(&job.revision) {
                reject(&mut receipt, "REVISION_CONFLICT");
            } else if attempt_id != &job.current_attempt_id || generation != job.generation {
                reject(&mut receipt, "ATTEMPT_CONFLICT");
            } else {
                match &request.control {
                    JobControl::Cancel { .. } => {
                        if let Some(outcome) = job.outcome {
                            receipt.status = ReceiptStatus::Succeeded;
                            result = if outcome == AttemptOutcome::Succeeded {
                                ControlDisposition::CancellationTooLate
                            } else {
                                ControlDisposition::AlreadyTerminal
                            };
                        } else {
                            tx.execute("UPDATE jobs SET cancel_requested=1 WHERE namespace=?1 AND job_id=?2",params![s.namespace,job.job_id])?;
                            if job.observation == JobObservation::Queued {
                                let attempt =
                                    read_attempt(&tx, &s.namespace, &job.current_attempt_id)?
                                        .ok_or_else(|| {
                                            Error::CorruptMetadata("queued attempt missing".into())
                                        })?;
                                let finalization = Finalization {
                                    outcome: AttemptOutcome::Cancelled,
                                    result: Vec::new(),
                                    diagnostic: None,
                                    evidence: TerminationEvidence {
                                        process_identity: Vec::new(),
                                        exit_code: None,
                                        process_tree_empty: true,
                                        reason: "cancelled before launch".into(),
                                        observed_at_ms: 0,
                                    },
                                };
                                super::execution::finish_in_tx(
                                    &tx,
                                    &attempt.fence,
                                    &finalization,
                                    "cancelled_before_launch",
                                )?;
                            } else {
                                tx.execute("UPDATE job_attempts SET observation='cancelling' WHERE namespace=?1 AND attempt_id=?2",params![s.namespace,job.current_attempt_id])?;
                                event(
                                    &tx,
                                    &s.namespace,
                                    &job.job_id,
                                    &job.current_attempt_id,
                                    "cancel_requested",
                                )?;
                            }
                            result = ControlDisposition::Requested;
                        }
                    }
                    JobControl::Retry { new_attempt_id, .. } => {
                        if job.outcome.is_none()
                            || job.cleanup != CleanupState::Confirmed
                            || job.outcome == Some(AttemptOutcome::Succeeded)
                        {
                            reject(&mut receipt, "RETRY_UNAVAILABLE");
                        } else if new_attempt_id.is_empty()
                            || new_attempt_id.len() > 512
                            || new_attempt_id.contains('\0')
                        {
                            return Err(Error::InvalidInput(
                                "retry attempt identity invalid".into(),
                            ));
                        } else {
                            let next = job
                                .generation
                                .checked_add(1)
                                .ok_or(Error::SequenceExhausted)?;
                            insert_attempt(
                                &tx,
                                &s.namespace,
                                &job.job_id,
                                new_attempt_id,
                                next,
                                Some(&job.current_attempt_id),
                            )?;
                            tx.execute("UPDATE jobs SET current_attempt_id=?3,generation=?4,cancel_requested=0 WHERE namespace=?1 AND job_id=?2",params![s.namespace,job.job_id,new_attempt_id,next.to_be_bytes().as_slice()])?;
                            event(&tx, &s.namespace, &job.job_id, new_attempt_id, "retried")?;
                            result = ControlDisposition::Requested;
                        }
                    }
                }
                if receipt.status != ReceiptStatus::Rejected {
                    let current = read_job(&tx, &s.namespace, &request.job_id)?
                        .ok_or_else(|| Error::CorruptMetadata("controlled job missing".into()))?;
                    receipt.output_revision = Some(current.revision);
                    receipt.sequence = Some(current.sequence);
                }
            }
        } else {
            reject(&mut receipt, "JOB_NOT_FOUND");
        }
        insert_receipt(&tx, s, &receipt)?;
        tx.execute("INSERT INTO job_control_receipts(namespace,actor,resource,operation_id,disposition) VALUES(?1,?2,?3,?4,?5)",params![s.namespace,s.actor,s.resource,s.operation_id,disposition_name(result)])?;
        tx.commit()?;
        Ok((receipt, result))
    }
}
