# Runtime store implementation report

6 September 2026. Scope: the durable Store portion of the shared worker runtime plan. No commits or publication were performed by this worker.

## Implemented behavior

`Store::admit_job` records immutable executor/input bindings, the initial attempt, a durable launch outbox row, Accepted operation receipt and job event in one immediate SQLite transaction. A job admission without a source commit does not change the garment revision, source history or source event stream. An explicitly supplied source commit participates in that same transaction. Exact replay retains the original receipt and IDs after later source edits, completion and retry.

The existing source transaction body moved into `operation_tx.rs`; its public `submit`, snapshot, lookup, source events and existing artifact APIs remain compatible. `ReceiptStatus` now additionally includes `Accepted`; consumers with exhaustive status mapping must add that case. Initial receipts remain immutable; applications must derive current job status from the job query rather than overwrite the initial receipt.

Migrations first validate the recognized table definitions, columns, primary indexes and migration history under an immediate transaction, then install a checksummed ledger and upgrade the recognized original unversioned database. Unsupported legacy tables, views, non-receipt triggers and additional unique constraints are refused before any ledger/DDL write. This prevents receipt-table renaming from rewriting unknown dependencies or cascading away their rows. The receipt table now permits Accepted while retaining old values, keys, explicit indexes and triggers. Runtime records use separate jobs, attempts, input/artifact pin, outbox, host epoch, control receipt and event tables in the existing `authority.sqlite3`. No JSON serializer, runtime contract dependency or second database was introduced. Source and runtime event cursor streams remain distinct.

Job control operations check job revision and attempt/generation. Queued cancellation records confirmed no-launch termination; running cancellation records desired stop. A valid completion can win while cancel is requested, while already-terminal attempts cannot be overwritten. Retry creates a new attempt/generation and preserves initial inputs. It requires a nonsuccess terminal predecessor with confirmed cleanup. Executor-specific retry availability must additionally be validated by the application/job registry adapter.

Launch claims are persisted before execution and serialized across Store instances/processes. A host epoch fences stale writers, and unresolved starting/running/cancelling/unreachable attempts block another launch in the namespace. Fresh hosts can enumerate old attempts through bounded `recovery_attempts`; `recover_attempt` requires matching lineage and positive process-tree-empty evidence before clearing the old execution. No worker process is launched by this crate.

Successful finalization requires a previously recorded process identity and candidate, zero exit code, matching process identity and an empty process tree. These are trusted supervisor observations: the Store cannot independently inspect an OS process or validate the domain result. Candidate bytes are bounded and immutable after first recording. Worker-unreachable observations are durable and do not imply failure or cleanup.

All sequence/generation/epoch/timestamp/budget u64 storage uses eight-byte big-endian BLOBs. Checked sequence exhaustion rolls back the attempted transition. Job/attempt queries return typed Rust storage views; the shared runtime adapter is responsible for generated FlatBuffers projections.

## Files and interface handoff

- `crates/tools-frontend-store/src/lib.rs`: migration invocation, public exports, Accepted status and StaleFence error; existing artifact methods preserved.
- `crates/tools-frontend-store/src/operation_tx.rs`: existing source transaction body reusable inside atomic job admission.
- `crates/tools-frontend-store/src/migrations.rs` and `migrations/0001_baseline.sql`, `0002_runtime.sql`: migration authority and relational schema.
- `crates/tools-frontend-store/src/jobs/types.rs`: actual public storage API types. This file is the concrete handoff for the runtime-contract and supervisor owners.
- `crates/tools-frontend-store/src/jobs/mod.rs`: admission, pin checks, immutable intent/read projections and event queries.
- `crates/tools-frontend-store/src/jobs/controls.rs`: cancel/retry receipt and revision/attempt rules.
- `crates/tools-frontend-store/src/jobs/execution.rs`: host epochs, launch claims, observations, finalization and recovery.
- `crates/tools-frontend-store/src/jobs/read.rs`: relational views and exact u64 decoding.
- `crates/tools-frontend-store/tests/jobs.rs`: original runtime acceptance tests and actual subprocess race harness.
- `crates/tools-frontend-store/tests/migration_safety.rs`: unsupported dependency/shape refusal with unchanged schema, retained foreign-key evidence and intact views.

In addition to the planned APIs, the implementation provides:

```rust
Store::recovery_attempts(&self, host: &HostEpoch,
    after_attempt_id: Option<&str>, limit: u32) -> Result<Vec<AttemptView>>;
Store::record_unreachable(&mut self, fence: &AttemptFence,
    diagnostic: &[u8]) -> Result<()>;
```

Queries cap items at 200. Candidate/result bodies cap at 1 MiB; process identity and termination reason at 8 KiB; diagnostic at 16 KiB. Transport adapters must also cap aggregate response bytes. The current per-authority execution concurrency is one unresolved attempt per namespace.

Queued attempt fences have generation 1 or greater, controller epoch 0 and a durable `launch:<attempt_id>` identity. Queued cancellation keeps epoch 0 in its historical terminal view. Live worker authorization requires a positive claimed epoch. Therefore structural query validators must not reject every epoch-0 fence.

## Integration work deliberately outside this increment

`begin_host_epoch` documents that its caller must hold the canonical authority root's non-inheritable OS host lock. No OS lock or process containment exists in this Store increment. A database epoch alone is insufficient to advertise nonoverlapping native execution.

Artifact inputs currently check digest syntax and existing blob length using the original artifact blob store. The forthcoming artifact owner must bind namespace/artifact ID to its authoritative descriptor and authorization before job admission. Worker staging must hash actual input bytes outside the source transaction. Existing `publish_artifact` and `read_artifact` still accept/return full byte vectors; streaming upload/read is not implemented here.

`Finalization` currently contains outcome, validated result bytes, termination evidence and optional diagnostics. Atomic output descriptor registration extends the same transaction when the artifact schema lands. This report does not claim result/artifact publication integration complete.

The worker host, FlatBuffers runtime adapters, Python runtime SDK/bundle, process limits and termination verification, UI/HTTP/Tauri job/file routes, registry capability/retry policy, progress persistence and automatic recovery attempts remain separate implementation work. The Store tests do not establish window-close survival, PDF/OCR correctness, mannequin/solver execution or native package completeness.

## Verification

The initial runtime target failed because the new Store API did not yet exist. The first six integration tests then passed against the implementation. Further tests cover legacy migration, actual two-process launch claim, unsigned boundaries, queued cancellation, candidate/exit prerequisites and fresh-host discovery.

Final gates completed successfully:

- `cargo test -p tools-frontend-store`: 14 existing durability tests, 12 runtime tests and five migration safety tests passed; no failures. Each target includes one subprocess entrypoint test, with the parent race test asserting actual independent-process behavior.
- `cargo clippy -p tools-frontend-store --all-targets -- -D warnings`: passed.
- `cargo fmt -p tools-frontend-store -- --check`: passed.
- `git diff --check -- crates/tools-frontend-store`: passed for the tracked diff. New owned files were separately checked for trailing whitespace.

The rollback fixture injects a SQLite trigger failure after outbox insertion, proving rollback of the already-written optional source revision/receipt plus job/attempt/outbox/event. The subprocess race starts two actual test processes: both admit the same operation and compete for its one persisted launch; a create-new output sentinel rejects duplicate launch ownership. Migration tests construct the original pre-runtime SQL schema and receipt bytes before opening the upgraded Store. Native worker execution is not part of these tests.


## Migration review correction

Independent review found that `ALTER TABLE receipts RENAME ...` could rewrite external view/FK references, and dropping that renamed table could silently cascade-delete dependent evidence. It also demonstrated an unrecognized baseline without its resource primary key being stamped as migrated. Those were defects; baseline shape validation was not intentionally deferred.

Four new regressions failed against the original migration: a dependent receipt view, a cascading receipt-audit FK table, a missing resource primary key and a missing sequence CHECK with matching columns/keys. After the preflight correction, all four pass. Each rejection compares the complete before/after SQLite schema, proving no migration ledger was installed; view/FK tests additionally read the retained evidence and original parent reference. The recognized original database, its safe nonunique indexes and receipt-owned triggers still migrate and pass their existing compatibility test. Arbitrary legacy schema extensions require their own explicit migration rather than a destructive best-effort upgrade.


The review recheck found a reserved-prefix filter bypass: SQL `LIKE 'sqlite_%'` treats its underscore as a wildcard, hiding the legal user table `sqliteXreceipt_audit`. Both schema enumeration queries now use `GLOB 'sqlite_*'`, whose underscore is literal. The exact lookalike audit table was added as a fifth failing regression before the fix; it now rejects with its row, foreign-key parent and schema unchanged. The complete Store gate now passes 31 tests (14 durability, 12 jobs, five migration safety).
