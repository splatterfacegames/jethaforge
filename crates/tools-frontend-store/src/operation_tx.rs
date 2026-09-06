use crate::*;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub(crate) fn submit_in_tx(root: &Path, tx: &Connection, s: &Submission) -> Result<Receipt> {
    if let Some(receipt) = lookup(tx, &s.namespace, &s.actor, &s.resource, &s.operation_id)? {
        let identity: Vec<u8> = tx.query_row(
                "SELECT semantic_identity FROM receipts WHERE namespace=?1 AND actor=?2 AND resource=?3 AND operation_id=?4",
                params![s.namespace, s.actor, s.resource, s.operation_id], |r| r.get(0))?;
        if identity != s.semantic_identity
            || receipt.binding != s.binding
            || receipt.input_revision != s.expected_revision
        {
            return Err(Error::IdempotencyConflict);
        }
        return Ok(receipt);
    }
    let current: Option<(String, Vec<u8>)> = tx
        .query_row(
            "SELECT revision,sequence FROM resources WHERE namespace=?1 AND resource=?2",
            params![s.namespace, s.resource],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let current_revision = current.as_ref().map(|(r, _)| r.clone());
    let mut receipt = Receipt {
        namespace: s.namespace.clone(),
        actor: s.actor.clone(),
        resource: s.resource.clone(),
        operation_id: s.operation_id.clone(),
        binding: s.binding.clone(),
        input_revision: s.expected_revision.clone(),
        output_revision: None,
        sequence: None,
        event_cursor: None,
        status: ReceiptStatus::Rejected,
        result: Vec::new(),
        error_code: None,
        error_detail: None,
    };
    if current_revision != s.expected_revision {
        receipt.error_code = Some("REVISION_CONFLICT".into());
        receipt.error_detail = Some(format!(
            "expected {:?}; current {:?}",
            s.expected_revision, current_revision
        ));
    } else {
        match &s.decision {
            Decision::Reject { code, detail } => {
                receipt.error_code = Some(code.clone());
                receipt.error_detail = Some(detail.clone());
            }
            Decision::Commit { snapshot, result } => {
                // Missing/corrupt current source cannot silently be repaired by an edit.
                if let Some(revision) = &current_revision {
                    let digest: String = tx.query_row("SELECT digest FROM revisions WHERE namespace=?1 AND resource=?2 AND revision=?3",
                            params![s.namespace, s.resource, revision], |r| r.get(0))?;
                    read_blob(&root.join("blobs/source"), &digest)?;
                }
                let sequence = current
                    .as_ref()
                    .map(|(_, n)| decode_sequence(n))
                    .transpose()?
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or(Error::SequenceExhausted)?;
                let last_cursor: Option<Vec<u8>> = tx
                    .query_row(
                        "SELECT cursor FROM events ORDER BY cursor DESC LIMIT 1",
                        [],
                        |r| r.get(0),
                    )
                    .optional()?;
                let cursor = last_cursor
                    .as_deref()
                    .map(decode_sequence)
                    .transpose()?
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or(Error::SequenceExhausted)?;
                let revision = format!("rev-{sequence}");
                // Fully published bytes precede every database reference to them.
                let digest = publish_blob(&root.join("blobs/source"), snapshot)?;
                tx.execute("INSERT INTO revisions(namespace,resource,revision,sequence,digest,previous_revision,operation_id,actor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![s.namespace, s.resource, revision, sequence.to_be_bytes().as_slice(), digest, current_revision, s.operation_id, s.actor])?;
                tx.execute("INSERT INTO resources(namespace,resource,revision,sequence) VALUES(?1,?2,?3,?4) ON CONFLICT(namespace,resource) DO UPDATE SET revision=excluded.revision,sequence=excluded.sequence",
                        params![s.namespace, s.resource, revision, sequence.to_be_bytes().as_slice()])?;
                tx.execute("INSERT INTO events(cursor,namespace,resource,actor,operation_id,previous_revision,revision,sequence) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![cursor.to_be_bytes().as_slice(), s.namespace, s.resource, s.actor, s.operation_id, current_revision, revision, sequence.to_be_bytes().as_slice()])?;
                receipt.status = ReceiptStatus::Succeeded;
                receipt.output_revision = Some(revision);
                receipt.sequence = Some(sequence);
                receipt.event_cursor = Some(cursor);
                receipt.result = result.clone();
            }
        }
    }
    tx.execute("INSERT INTO receipts(namespace,actor,resource,operation_id,catalog_revision,kind,descriptor,semantic_identity,input_revision,output_revision,sequence,event_cursor,status,result,error_code,error_detail)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
            params![s.namespace, s.actor, s.resource, s.operation_id, s.binding.catalog_revision, s.binding.kind, s.binding.descriptor,
                s.semantic_identity, receipt.input_revision, receipt.output_revision, receipt.sequence.map(|n| n.to_be_bytes().to_vec()),
                receipt.event_cursor.map(|n| n.to_be_bytes().to_vec()), if receipt.status == ReceiptStatus::Succeeded { "succeeded" } else { "rejected" },
                receipt.result, receipt.error_code, receipt.error_detail])?;
    Ok(receipt)
}
