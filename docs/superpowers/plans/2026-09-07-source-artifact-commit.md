# Synchronous source commits with immutable artifacts

Planning-only extension of [artifact streaming Task 3](2026-09-07-artifact-streaming.md), 2026-09-07. The coordinator approved this bounded Store extension after review; implementation follows the artifact owner's Task 2 freeze. The artifact Store owner retains source ownership; this refinement changes no schema, production code or migration.

## Required behavior and existing gap

Applications also produce artifacts during synchronous revisioned source operations. Atelier's first provider-body create/shape/bind/pose commands are such operations: no worker job/attempt exists. Publishing raw blob bytes followed by `Store::submit` does not register a namespaced descriptor. Registering a descriptor separately would allow descriptor visibility without a successful source/receipt commit. The job-only `finish_attempt_with_artifacts` cannot establish truthful operation provenance for this path.

Add a generic Store transaction that attaches verified artifact publications to the existing source operation. Keep `Submission`, `Decision`, `Receipt`, `Store::submit`, job admission/finalization and existing replay behavior source compatible. Do not expose `Connection`, require application SQL, invent a job/attempt, or add another payload serializer.

Existing evidence inspected: `operation_tx::submit_in_tx` performs exact semantic/binding/expected-revision replay before current-source checks, then commits opaque source bytes/revision/head/event/receipt in one existing transaction. `PublishedBlob` is already a private-field root/ref/file/directory capability constructed by `ArtifactIo::publish_verified_stream` or recovery verification. Task 2's planned `ArtifactDescriptor` and descriptor SQL helpers are the shared metadata authority. This extension must consume those types/helpers instead of reimplementing them.

## Proposed additive API

```rust
// Ordinary Rust storage/ownership records, not another wire representation.
pub struct SourceArtifactOutput {
    pub descriptor: ArtifactDescriptor,
    pub published: PublishedBlob,
}
pub struct SourceArtifactSubmission {
    pub submission: Submission,
    pub inputs: Vec<RevisionPin>,
    pub outputs: Vec<SourceArtifactOutput>,
    pub result_binding: Option<ResultBinding>,
}
pub struct SourceArtifactLimits {
    pub maximum_outputs: u32,
    pub maximum_total_bytes: u64,
}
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
    ) -> Result<Receipt>;

    pub fn source_artifact_publication(
        &self,
        namespace: &str,
        actor: &str,
        resource: &str,
        operation_id: &str,
    ) -> Result<Option<SourceArtifactPublication>>;
}
```

The existing `ArtifactIo::publish_verified_stream` performs bounded artifact copying/hashing before this API, outside the application authority mutex and SQL transaction. The output packet retains every same-root `PublishedBlob` guard until the transaction finishes. An application-owned evaluated operation carries the guards, not just copied hashes. Here **same authority root means the actual retained authority file/directory identity**, established through held handles and the Store's live authority binding; equality of canonical path strings alone is insufficient. Separate Store connections may accept a guard only when that identity matches. A replaced authority at the same pathname must not accept the old authority's guard, and a different authority must not acquire provenance through an alias. Task 1's original path-only ownership check had this gap; its independently reviewed correction now uses fallible `Store::artifact_io() -> Result<ArtifactIo>`, retained Arc-owned directory/database guards and opened-file identities. `owns_publication` compares those identities as well as the canonical root. Reuse that corrected authority predicate and preserve its [replacement/alias/lifetime tests](../../implementation/reports/artifact-streaming-review.md); this source extension does not reimplement it. Reopen recovery can use `open_verified_blob` to reacquire guards, but normal operation replay must be checked before recovery/file work is required.

`SourceArtifactLimits` is trusted host policy, not an unverified operation payload or a new wire table. Maximum outputs is within 1..1024; maximum total bytes is positive. Sum exact guarded byte counts with checked u64 arithmetic and reject overflow/excess. A conservative generic default may use 1024 outputs/512 MiB, while Atelier supplies the smaller actual body-output count and 16 MiB artifact budget. Per-artifact publication limits remain enforced before bytes are copied; this aggregate limit does not permit raising the body codec's byte/structural limits. Inputs and descriptor sources are bounded to 1024 and metadata strings to the existing 8192-byte ceiling.

The metadata query returns a recorded source publication, including its exact ordered inputs, full ordered output descriptors and result binding. It performs no bulk file verification and grants no external read permission. `None` means no publication row; callers use existing receipt lookup to distinguish an absent operation from a legacy/rejected operation that has no publication. Actual delivery still resolves the descriptor key and uses the verified/bounded artifact read APIs. Do not advertise this new query or descriptor reads as already implemented.

## Admission and provenance rules

- Validate the existing operation identity using the original Store admission policy. Inside `BEGIN IMMEDIATE`, exact operation replay comes first. Compare namespace/actor/resource/operation ID, semantic identity, catalog/kind/descriptor binding and expected revision exactly as existing submission does. On equality return the original receipt, ignoring newly supplied decisions, inputs, outputs and result binding. Changed operation semantics still produce `IdempotencyConflict`. A new derived-output comparison must not change source-operation replay into job-finalization replay.
- A fresh expected-revision conflict follows existing durable `REVISION_CONFLICT` rejection behavior with no descriptor/publication rows. A fresh `Decision::Reject` follows existing rejection behavior and ignores candidate artifacts. No source operation reporting rejection publishes its outputs.
- A fresh `Decision::Commit` through the new method requires `Some(result_binding)`, even for an empty output list. Validate its bounded exact catalog/kind/descriptor/root fields, but do not infer the result kind from the operation kind. The application has already validated result bytes against this generated binding outside the transaction.
- Every output key's namespace equals the submission namespace; its ID obeys existing flat `[A-Za-z0-9][A-Za-z0-9_-]{0,127}` artifact rules. Duplicate output keys reject even if their payloads are equal. The descriptor blob exactly equals `published.blob()` and its guard belongs to this Store root. No hash-only claim substitutes for a guard.
- Synchronous successful source outputs have `producer_attempt=None` and `partial=false`. Their producing operation is recorded by the new association below. The remaining original/declared/verified media, kind and descriptor fields retain their existing metadata semantics and bounds. This API does not turn a claimed media type or an opaque descriptor string into a verified domain format.
- For this bounded API, every output descriptor's ordered `sources` equals the packet's ordered `inputs` exactly. This matches the job-output rule that derives provenance from admitted immutable inputs. No silent sorting, duplicate merging, source inference from current heads or caller-added output-specific source lies is allowed. A future API supporting separately declared per-output input subsets requires an explicit refinement.
- Inputs are unique exact revision pins. Each `(namespace,resource,revision)` resolves to an existing immutable revision whose stored digest equals `snapshot_sha256`. Do not compare a historical auxiliary input with that resource's latest head. The application verifies/authorizes the actual input bytes and dependency closure before transaction entry; Store checks relational pin identity. If `expected_revision` is present, include the exact submitted target's input revision/hash among the pins. Creation has no target input pin; it may consume other existing input pins. Missing/mismatched pin admission produces a durable `INPUT_REVISION_MISMATCH` rejection with no artifact rows.
- Sources cannot reference the proposed output snapshot: it does not yet exist and its digest would be circular. Store pins refer only to immutable input revisions. Provider bundles or other non-Store dependencies belong to the domain's typed provenance rather than fabricated revision rows.
- An existing artifact key is reusable only if the complete stored descriptor, including ordered sources, equals the proposed descriptor. Reuse adds the source-operation association without overwriting the descriptor. Changed metadata under an existing key is a typed Store error and rolls back the entire fresh publication. Source-associated descriptors, uploaded descriptors and job-produced descriptors share one identity authority.

The application validates that its candidate source/result bytes reference exactly the intended output and input artifacts and that its domain headers bind the admitted operation. Store continues treating those validated FlatBuffers as opaque. This API establishes their atomic persistence with descriptor metadata; it does not privately parse body records or create a second domain validator.

## Additive metadata relations

Use the next unused checksummed migration, provisionally **0004_source_artifact_publications.sql** after 0003_artifacts. Do not modify 0003 once it has been applied/frozen; the coordinator chooses the final number if another migration lands first. Preserve existing receipt/history/event rows and migration digests.

| Relation | Required invariants |
| --- | --- |
| `source_operation_publications` | PK `(namespace,actor,resource,operation_id)` and FK to the existing receipt key; exact result catalog/kind/descriptor/root columns. Present only for successful new-method source commits. |
| `source_operation_inputs` | FK to publication; PK operation key + bounded position; ordered source namespace/resource/revision/hash. Exact immutable input pins; no output snapshot hash. |
| `source_operation_artifacts` | FK to publication and `(artifact_namespace,artifact_id)` descriptor; PK operation key + bounded position; unique artifact key within that publication. Preserves the output list order. |

The existing `artifacts`/`artifact_sources` tables remain the descriptor authority. Use the same internal compare/insert/read helper as upload sealing and job finalization. Store descriptor fields in existing scalar SQL columns and retain already-validated result FlatBuffers unchanged. There is no JSON metadata blob or new wire encoding.

## One transaction

1. Validate operation identity, begin immediate transaction, and perform exact replay lookup before inspecting new publication fields.
2. If expected revision conflicts or the submitted decision is Reject, route through existing source rejection logic and commit only that rejected receipt.
3. For a fresh eligible commit, validate bounded publication metadata, exact root-bound guards, ordered input pins and descriptor identity collisions. Any missing/mismatched input pin follows the durable rejection branch. Other malformed packet/infrastructure errors return an error with the transaction rolled back; do not fabricate success or uncertain-outcome rejection.
4. Insert/compare all descriptors and ordered artifact sources using shared helpers. Then call the common source commit path to create its source revision/head/event/receipt. It must return Succeeded for the admitted transaction; unexpected rejection aborts/rolls back the descriptor work rather than leaking it.
5. Insert the source-publication/result-binding row and ordered input/output associations linked to that receipt. Commit once.

No bulk artifact reads, SHA scans, typed payload decode or copies occur in this transaction. The existing small opaque source snapshot publication/check path may be reused without changing legacy semantics; this extension does not claim to have refactored all historical source I/O. A later source-I/O optimization must preserve its corruption checks separately. Protected artifact handles remain live through commit.

If any descriptor/source association, source revision, receipt or event insertion fails, all relational changes roll back. Raw artifact blobs published before entry may remain orphaned. Existing source blob publication may likewise leave an unreachable source blob on rollback, as today. No descriptor, publication result or new current body becomes externally visible in a partial success. If the caller loses the commit response, reconcile by the original operation identity; do not issue a replacement operation merely because publication completion was uncertain.

## Bounded implementation and tests after approval

Owner: the existing artifact Store owner or a sequential coordinator-assigned owner after its files freeze. Proposed new `src/artifacts/source_commit.rs`, source transaction helper changes in `src/operation_tx.rs`, small facade exports, additive migration and `tests/source_artifact_publication.rs`. Do not touch application schemas/service code for this shared packet. Coordinate migration registration and private descriptor helpers with Task 2; Task 3 job finalization consumes the same helpers.

- [ ] First original fixture: create a source resource with no input pin and two real published blobs, exact descriptors/result binding and small validated snapshot/result bytes. Commit through the new API; reopen and assert all descriptors, ordered sources, source publication metadata, source snapshot, receipt/result and exactly one source event agree. No job, attempt, outbox or runtime job event is created.
- [ ] Edit it using its exact current input pin plus an auxiliary historical pin. Advance the auxiliary resource first and prove the declared historical pin remains valid. Verify output descriptors retain the exact input order. Reject a wrong pin hash, missing own input pin and nonexistent proposed output pin with no publication rows.
- [ ] Replay the original operation after a newer edit using changed recomputed output metadata, empty outputs, invalid/foreign new guard inputs and different decision. Return the original receipt/publication unchanged before new-output validation. Changed semantic request or binding under that ID must still conflict. Legacy `Store::submit` replay also returns the original receipt without adding/removing publication metadata.
- [ ] Reject stale expected revision and explicit rejected decisions without registering any supplied outputs. Test foreign Store roots, same-path authority replacement, path aliases with equal versus different held authority identity, namespace mismatch, duplicate keys, partial output, producer_attempt claim, missing result binding, exact budget and one-over/count/sum overflow, and full descriptor collision versus exact descriptor reuse. A platform that cannot establish the held identity fails admission; it does not fall back to string equality.
- [ ] Inject private faults after first descriptor/source row, after source revision/event/receipt creation and after the first operation-output association. Reopen and verify complete relational rollback, unchanged prior source and no leaked descriptor/publication; only orphan raw files may remain.
- [ ] Run two real Store connections/processes racing the same operation ID and competing different operations at the same input revision. Require one immutable replay outcome or revision rejection as appropriate, one source event, and no loser-only descriptor visibility.
- [ ] While a detached streaming publisher is paused on a barrier, prove another Store connection and the same application mutex can commit unrelated source work. Retain same-root publication guards until commit; verify readonly/protected file behavior remains Task 1's guarantee.
- [ ] Run fresh/reopened/migrated authorities, all original source/job/upload/finalization tests, scoped strict lint and formatting. Publish the shared immutable revision before Atelier switches its commit path or advertises descriptor readback.

This refinement supplies synchronous **source-operation** artifact atomicity. Task 3's worker result finalization remains separate and retains its attempt fences, cleanup requirements and output-replay comparisons.
