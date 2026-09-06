# Immutable Artifact Streaming Implementation Plan

> **For agentic workers:** Use `superpowers:executing-plans` for the coordinator-assigned tasks below. The coordinator assigns owned files and registers modules/dependencies. This refinement is planning only; it authorizes no production edits or publication by its author. Steps use checkbox syntax for tracking.

**Goal:** Add bounded, resumable artifact ingress and verified reads, then publish worker outputs atomically with their fenced attempt result in the existing Store authority.

**Architecture:** Keep content-addressed files beneath the existing Store root and relational metadata in its existing `authority.sqlite3`. Small metadata transactions bracket file work performed through detached handles; immutable file publication precedes every descriptor reference. Worker transport produces untrusted candidate claims, the native files layer captures bytes after confirmed containment cleanup, and the jobs layer validates the exact registered result before a fenced Store transaction.

**Tech Stack:** Rust 2024 with workspace Rust floor 1.85; existing rusqlite `=0.40.2` with bundled SQLite, sha2 `=0.11.0`, tempfile `=3.27.0`, windows-sys `=0.61.2`; existing generated runtime FlatBuffers. No additional payload serializer or database.

**Spec:** Atelier `D:/codex-workspaces/atelier/garment-authoring/docs/superpowers/plans/2026-09-06-shared-worker-runtime.md`, Tasks 2 and 6 and its later Store handoff; shared `docs/ownership.md`, `docs/implementation/reports/runtime-store.md`, `docs/implementation/reports/runtime-store-review.md`, `schemas/runtime/{artifacts,jobs,worker}.fbs`.

## Global constraints

- Work only in shared `D:/codex-workspaces/tools-frontend-stack/garment-kernel`; the coordinator owns application integration and root manifests/locks. Do not modify published B: checkouts or GameQA worktrees.
- FlatBuffers is the single serialization system. Rust storage/handle types below are not wire records. Scalar SQL columns and already-validated opaque FlatBuffer bytes are storage, not a second JSON authority.
- Preserve byte-stable migrations 0001/0002, existing receipts, source revisions and original artifact byte methods. Add migration 0003; never edit a checksummed migration already accepted by an authority.
- A SHA is content identity, not permission. External adapters authorize the caller's namespace/project before any Store lookup. Store additionally enforces exact upload actor and artifact namespace/key identity. Never expose raw digest reads as a public transport route.
- Defaults: 256 MiB per source upload, 512 MiB published output per job, 4 MiB maximum chunk/range, 64 KiB internal streaming buffer. Limits are trusted host policy; request fields may lower them but cannot raise them. Use checked u64 arithmetic and eight-byte big-endian SQLite BLOBs for all sizes, offsets and generations.
- All bulk hashing/copying/domain validation occurs outside a SQL transaction and outside an application authority mutex. Convenience synchronous Store methods remain, but adapters use the detached I/O APIs below or a dedicated blocking Store connection to the same database.
- No blob deletion/garbage collection, global quota manager, worker packaging, platform containment implementation, HTTP/Tauri routes, Python SDK implementation or application domain integration belongs to this packet. Orphans remain harmless and inspectable.
- Windows local filesystem behavior must be tested with real handles/processes. Preserve portable Store behavior; do not claim qualified worker-output capture on another platform without its equivalent handle/path and containment tests.

## Inspected implementation, 7 September 2026

| Already present | Missing in this increment |
| --- | --- |
| `Store { root, connection }`, one `authority.sqlite3`, private connection, `BEGIN IMMEDIATE`, FULL synchronous rollback journal, checksummed migration preflight | Artifact descriptor/upload/chunk/output tables and their atomic transitions |
| `publish_artifact(&[u8])`, `read_artifact(digest)` with whole-buffer SHA checks, same-directory tempfile, file sync, no-clobber publication | Streaming publication/read verification and detached handle APIs; the current existing-destination check also reads the entire blob |
| Windows `MoveFileExW(MOVEFILE_WRITE_THROUGH)` without replace; Unix directory sync | Protected artifact readers, per-upload cross-process serialization, staged-length reconciliation and output path/handle checks |
| Migration 0002: `jobs`, `job_inputs`, **input-only** `job_artifacts`, `job_attempts`, outbox/events/host epochs/control receipts | `artifacts`, `artifact_sources`, `artifact_uploads`, `artifact_chunks`, `job_attempt_outputs`, result-binding columns |
| `jobs/types.rs`: `BlobRef`, `ArtifactKey`, `ArtifactInput`, `RevisionPin`, `AttemptFence`, `Finalization` without outputs | Full descriptor storage and output-aware finalization type/method |
| `admit_job` verifies immutable revision pins; its artifact check currently checks only digest-path file existence and length | Exact descriptor-key-to-blob admission check; a guessed hash or another namespace's artifact ID must not admit input |
| `finish_attempt` checks current attempt/generation/controller epoch/launch, immutable candidate and process identity, zero exit for success, tree-empty evidence; exact terminal replay compares result/evidence/diagnostic | Output registration and exact output/result-binding replay in the same transaction |
| Generated `ArtifactDescriptor`, `BeginUpload`, `UploadView`, `SealUpload`, `ArtifactRead`; generated `WorkerOutputToken` has claimed hash/size and partial status | Runtime adapters from these records to Store; no new schema is required for core ingress/read behavior |

The workers and jobs crates were absent when this refinement was inspected. The separate Rust transport owner is implementing only framing/session/limits. That owner confirmed it will expose generated candidate bytes/output-token claims separately from direct-process exit observations, and will not implement `files.rs`, publish artifacts, finalize Store, or fabricate process-tree-empty evidence. Do not make its completion contingent on this artifact implementation.

## Owned file boundaries

| Owner/task | Files |
| --- | --- |
| Artifact Store implementation | New `crates/tools-frontend-store/src/artifacts/{mod,types,blob,uploads,read,platform}.rs`; small owned edits to `src/lib.rs`; new `migrations/0003_artifacts.sql`, small migration registration; `tests/{artifact_streaming,artifact_uploads,artifact_publication}.rs` |
| Store finalization integration, same artifact owner or sequential coordinator assignment | `src/jobs/{types,mod,execution,read}.rs`; existing `tests/{jobs,migration_safety,durability}.rs` only where integration requires it |
| Native file capture, later coordinator-assigned owner | New `crates/tools-frontend-workers/src/files.rs`, `src/files/{windows,unsupported}.rs`, `tests/artifact_escape.rs`; no edits to transport-owned framing/session/limits |
| Result orchestration, later coordinator-assigned owner | New `crates/tools-frontend-jobs/src/finalize.rs`, `tests/result_publication.rs`; coordinator creates/registers jobs crate and registry interfaces |
| Coordinator | Module exports/root manifests/locks, dependency features, application routes/native integration, publication and consumer pin |

`jobs/read.rs` is the existing query module. Keep related SQL helpers within these modules instead of exposing `Connection`. Use `artifacts/mod.rs` as a small API facade; do not grow the existing Store `lib.rs` into a second large subsystem.

## Types and API refinement

Reuse `jobs::{ArtifactKey, BlobRef, ArtifactInput, RevisionPin}` rather than duplicating their definitions. Re-export them through `artifacts` if useful. Add these ordinary Rust types:

```rust
pub struct ArtifactLimits {
    pub source_bytes: u64, pub job_output_bytes: u64,
    pub chunk_bytes: u32, // 1..=4*1024*1024
}
pub struct UploadSpec {
    pub namespace: String, pub actor: String, pub upload_id: String,
    pub declared_bytes: u64, pub maximum_bytes: u64,
    pub expected_sha256: Option<String>, pub original_name: String,
    pub declared_media_type: String,
}
pub struct UploadView {
    pub upload_id: String, pub offset: u64,
    pub sealed_artifact_id: Option<String>,
}
pub struct ArtifactDescriptor {
    pub key: ArtifactKey, pub blob: BlobRef,
    pub original_name: Option<String>, pub declared_media_type: String,
    pub verified_media_type: Option<String>, pub producer_attempt: Option<String>,
    pub sources: Vec<RevisionPin>, pub kind: Option<String>,
    pub descriptor: Option<String>, pub partial: bool,
}
pub struct ResultBinding {
    pub catalog_revision: String, pub kind: String,
    pub descriptor_sha256: String, pub root: String,
}
pub struct VerifiedOutput {
    pub artifact_id: String, pub published: PublishedBlob,
    pub kind: String, pub media_type: String,
    pub verified_media_type: Option<String>, pub descriptor: Option<String>,
    pub partial: bool,
}
pub struct ArtifactFinalization {
    pub finalization: crate::jobs::Finalization,
    pub result_binding: Option<ResultBinding>, pub outputs: Vec<VerifiedOutput>,
}
```

`ArtifactDescriptor` matches all current generated fields, including ordered sources and partial status omitted from the older proposed Rust example. Upload metadata sets producer/kind/descriptor to absent, sources empty, partial false, and verified media type absent. An uploaded filename/media declaration is retained as a claim, not trusted format detection. Descriptor IDs and upload IDs must match ASCII `[A-Za-z0-9][A-Za-z0-9_-]{0,127}`. Namespace/actor are bounded nonempty UTF-8 SQL values, never path components; original name is bounded display metadata, never a destination path. Bound metadata strings to 8192 bytes and sources/outputs to at most 1024 records in addition to the job's smaller output count.

`ArtifactIo`, `PublishedBlob`, `UploadSession`, `ArtifactRead` and `VerifiedArtifactRead` have private fields. Fallible I/O capture retains Arc-owned directory and authority.sqlite3 handles immediately, recording actual filesystem identities rather than only a pathname. `PublishedBlob` retains those same authority guards plus its authoritative BlobRef and protected published-file handle through descriptor commit, even if the originating Store/ArtifactIo is dropped. Its `blob(&self) -> &BlobRef` getter exposes metadata without granting a caller-supplied digest publication authority. It is not serialized or accepted from a worker. Authority binding permits separate connections/canonical aliases to the same actual directory/database, not a token that follows a replacement at the old pathname.

```rust
impl Store {
    // Existing open uses default limits; this variant sets trusted host policy.
    pub fn open_with_artifact_limits(root: impl AsRef<Path>, limits: ArtifactLimits)
        -> Result<Self>;
    pub fn artifact_io(&self) -> Result<ArtifactIo>;
    pub fn begin_upload(&mut self, spec: &UploadSpec) -> Result<UploadView>;
    pub fn upload_session(&self, namespace: &str, actor: &str, upload_id: &str)
        -> Result<UploadSession>;
    pub fn prepare_artifact_read(&self, key: &ArtifactKey) -> Result<ArtifactRead>;
    pub fn finish_attempt_with_artifacts(&mut self, fence: &AttemptFence,
        packet: &ArtifactFinalization) -> Result<FinishDisposition>;
    pub fn attempt_artifacts(&self, namespace: &str, attempt_id: &str)
        -> Result<Vec<ArtifactDescriptor>>;
}
impl ArtifactIo {
    pub fn publish_verified_stream<R: Read + ?Sized>(&self, reader: &mut R,
        maximum_bytes: u64, expected: Option<&BlobRef>) -> Result<PublishedBlob>;
}
impl UploadSession {
    pub fn view(&mut self) -> Result<UploadView>;
    pub fn append(&mut self, offset: u64, bytes: &[u8]) -> Result<UploadView>;
    pub fn seal(&mut self, artifact_id: &str) -> Result<ArtifactDescriptor>;
}
impl ArtifactRead {
    pub fn verify(self) -> Result<VerifiedArtifactRead>;
}
impl VerifiedArtifactRead {
    pub fn descriptor(&self) -> &ArtifactDescriptor;
    pub fn copy_range(&mut self, offset: u64, count: u32,
        writer: &mut impl Write) -> Result<u32>;
}
```

`UploadSession` owns a separate connection to the **same** authority database plus validated upload scope, not a second database or a borrowed application mutex. Its retained authority guards must survive the complete session as well as its detached blob work. It opens no SQL transaction while waiting for its per-upload filesystem lock. `artifact_io` and `prepare_artifact_read` capture the small immutable metadata/root/handle work needed before leaving an application guard; capture errors propagate rather than being unwrapped as impossible. `verify`, `publish_verified_stream`, upload byte I/O and result validation run on blocking workers after that guard has been dropped.

Keep the approved convenience methods `append_upload`, `seal_upload`, `artifact_descriptor`, `copy_artifact_range`, and `publish_artifact_stream` as wrappers with the exact signatures in the parent plan. `artifact_descriptor` returns `None` only for an absent key; a present missing/corrupt blob is an error after verification. `publish_artifact_stream` returns `BlobRef`, and old `publish_artifact(&[u8])` returns its digest; neither alone creates a namespaced descriptor. Existing `read_artifact(digest)` stays a trusted in-process compatibility method. Preserve its behavior without exposing it through transport.

The old `Finalization` layout and `finish_attempt` remain source compatible. Their implementation calls the common transaction path with no outputs/binding. The new jobs result adapter always calls `finish_attempt_with_artifacts`; success there requires `result_binding`. A legacy empty-output replay must not compare equal to an attempt completed with output rows or a result binding.

## Migration 0003 and relational invariants

Add the following tables/columns; encode u64 using the existing eight-byte BLOB helpers and preserve ordered array positions as bounded integers:

| Relation | Required fields and invariants |
| --- | --- |
| `artifacts` | PK `(namespace,artifact_id)`; lowercase SHA-256, byte_count; original/declared/verified media metadata; producer_attempt nullable, kind/descriptor nullable, partial boolean; private origin_upload_id nullable. Immutable after insert. Producer references `(namespace,attempt_id)` when present. |
| `artifact_sources` | PK `(namespace,artifact_id,position)`; ordered exact source namespace/resource/revision/hash; FK descriptor. No invented current revision. |
| `artifact_uploads` | PK `(namespace,upload_id)`; actor and all exact UploadSpec fields; host-clamped admitted maximum; random private staging token unique; committed offset; state `open/sealing/sealed/aborted`; selected artifact_id; seal_generation BLOB; stable failure code/detail when aborted. State checks constrain nullable fields. |
| `artifact_chunks` | PK `(namespace,upload_id,offset)`; nonzero length bounded by chunk policy and SHA-256; FK upload. Expected-offset transaction enforces append-only, contiguous committed history. |
| `job_attempt_outputs` | PK `(namespace,attempt_id,position)`; unique `(namespace,attempt_id,artifact_id)`; FKs attempt and descriptor. Records ordered outputs, including explicit partial outputs. |
| `job_attempts` additive columns | nullable result_catalog_revision/result_kind/result_descriptor_sha256/result_root; all absent for migrated history, otherwise all present. Do not reinterpret old result bytes under a new binding. |

No receipt/source/event-table rebuild is necessary. Runtime `finished` events already identify job/attempt and atomically order result visibility; no separate artifact event stream is needed for this increment. Upload seal returns its descriptor directly. Source provenance and producer linkage remain queryable relational facts.

`migrations.rs` currently recognizes exactly two checksummed migrations. Extend the list to three and its expected-schema construction/preflight accordingly. Reject collisions with unknown pre-existing artifact table names before mutation. Test both direct original-baseline upgrade and 0002-to-0003 upgrade; retain all original migration safety refusal cases.

## Algorithms and failure boundaries

### Streaming publication and reads

Use a 64 KiB buffer and checked byte accumulation; retry interrupted I/O, propagate other I/O errors. If the admitted maximum is reached, probe at most one additional byte to distinguish exact EOF from oversize, without computing `maximum + 1` in u64. Hash and write every admitted byte once to a same-directory tempfile. Compare exact expected count/hash if supplied, sync the file, publish with no replace, then verify/open the protected target handle. A pre-existing target must be fully streamed and checked for both length and hash; never overwrite corrupt content at a digest name. Sync the directory on Unix and retain the existing Windows no-replace/write-through semantics. Faults before SQL leave at most unreferenced immutable content.

Reads resolve the exact namespace/key in metadata before opening the derived digest path. Open a regular protected file, verify the **entire** file hash/length in bounded memory, then seek/read the requested range through that same handle. Do not reopen by path between verification and delivery and do not cache verification by mtime. Check `offset <= length`, `count <= chunk_limit`, and checked `offset + count <= length`; return exactly count bytes or an error. `(length,0)` is valid, including the empty artifact. A writer failure may have emitted partial transport bytes but never becomes a successful complete response.

### Upload begin, append and seal

1. Begin validates scope/metadata and `declared_bytes <= min(spec.maximum_bytes, host.source_bytes)`. A repeated `(namespace,upload_id)` must match actor and every original spec field exactly; changed fields conflict. Persist the originally requested maximum separately if it differs from the admitted clamp, so exact replay is not weakened. Use a host-generated random staging token, never upload/artifact/name strings as filenames. Create and sync its empty private staging file before committing the upload row; failed admission can leave an unreferenced staging file.
2. Serialize each upload across connections/processes using an OS lock on a fixed private lock file derived only from the staging token. On Windows use an exclusive `LockFileEx` lock; never delete/recreate lock files, which would split lock ownership. Use the matching Unix advisory-lock implementation for cooperative Store sessions. Rust 1.85 cannot rely on later stabilized `std::fs::File::lock`; the coordinator registers the necessary target dependency/features. Return a retryable busy error on failed try-lock, rather than holding a SQL write transaction while waiting.
3. With that lock held, read the latest row/actor/state. Reconcile staging length: extra uncommitted tail is truncated to the committed offset and synced; a shorter file is corruption, never reconstructed from claimed chunk metadata. Only `open` accepts appends.
4. Reject zero-size chunks, chunks over the limit, checked offset/count overflow, gaps and overlaps. For an earlier offset require an exact recorded offset/length/hash replay, and verify that stored staging range still matches it. It must not append again. At the next offset, write and sync bytes **without a SQL transaction**, then `BEGIN IMMEDIATE`, recheck unchanged scope/state/committed offset/staging token, insert the chunk, advance the offset, and commit. Keep the filesystem lock through commit. A failed commit leaves unacknowledged trailing bytes that the next session truncates.
5. Seal locks the same upload and requires committed offset equals declared total. In a short transaction change `open` to `sealing`, reserve the requested final artifact ID and increment seal_generation. `sealing` rejects further chunks. Same seal ID resumes the same intent after a crash; a different final ID conflicts.
6. While still holding only the upload lock, stream and verify the declared total and optional expected SHA from staging, publish immutable content, and retain a PublishedBlob guard. Then a short transaction rechecks token/generation/state/actor/final ID, inserts descriptor and marks `sealed` atomically. Conflicting existing artifact ID is an error even if bytes match another upload; only the same persisted seal origin replays. Descriptor-commit failure leaves a resumable sealing row and safe orphan blob.
7. Persist unrecoverable content failures (wrong expected hash, missing/short committed staging data) as `aborted` with stable typed cause; they never produce an artifact descriptor. Infrastructure failures remain retryable/reconcilable and do not fabricate abort success. `UploadView` retains its existing wire shape; queries on aborted uploads return the saved failure rather than misrepresent an open upload. Repeated sealed operations verify the resulting immutable content before returning its descriptor. No automatic staging deletion ships here.

Native file picker lifetime is a separate adapter concern. Once an upload row is admitted, its ownership is actor/namespace rather than an ephemeral window; it can resume after closing/reopening the UI.

### Descriptor-bound input admission and output finalization

Replace the `admit_job` digest-path-only artifact check with a metadata lookup for each exact ArtifactKey in the current operation transaction. Require stored SHA/size equal the ArtifactInput pin and reject `partial` input unless a future explicit registration allows that class. Do not infer access from a hash or silently register old raw blobs. The trusted caller authorizes any cross-namespace source/artifact reference separately; Store enforces the key's namespace rather than assuming it equals the job namespace. Full byte verification happens during protected input staging outside admission, as already intended.

`finish_attempt_with_artifacts` prepares bounded metadata before opening a transaction. Require each PublishedBlob to belong to this authority root, unique valid artifact IDs, checked logical total bytes, count <= both 1024 and the admitted job output_count, and total <= both host job-output limit and the admitted job output_bytes. Count each declared output even if two share a content hash. Derive producer_attempt and ordered RevisionPin sources from the immutable job, not worker-supplied metadata. Failure/cancel/timeout outputs must be marked partial; partial outputs cannot satisfy a successful result dependency. The initial success path requires all outputs nonpartial.

Then perform one `BEGIN IMMEDIATE`:

```text
read current job + attempt + runtime host epoch
compare complete AttemptFence/current generation/current attempt
if stale: StaleAttempt, with no descriptor rows
if terminal: compare full finalization, result binding and ordered descriptors;
             ExactReplay only if every persisted field matches, else AlreadyTerminal
validate existing termination/candidate/process identity requirements
validate exact result descriptor/catalog against admitted executor binding
insert immutable artifact descriptors + ordered sources + attempt output rows
write result bytes + explicit result binding + terminal/cleanup evidence
finish outbox + append the existing runtime finished event
commit once
```

The jobs registry validator checks result kind/root and exact nested descriptor binding; Store can compare the admitted executor catalog/result descriptor but must not invent a result kind by equating it with the executor's operation kind. Preserve typed result bytes as the validator supplied them. No domain decode, SHA scan or bulk file copy runs in this transaction. The output guards remain held throughout it.

Reuse/refactor `finish_in_tx` so recovery/cancellation and the legacy finalizer retain their semantics. Replay compares persisted output metadata, not handle identity. A legacy `finish_attempt` call after output-aware completion is not ExactReplay. Reopening and recovering publication can reacquire verified blob guards and compare the same persisted result/output sequence. Failed fenced commits leave only orphan blobs, not visible outputs.

Pinned source revision equality means equality to the job's immutable input intent, not equality to the document's latest head. A document may advance while a valid old-input computation finishes. Its evidence remains attached to those old pins; applying a result is a separate revision-checked domain edit. This increment never advances source revision/history/events for upload or output publication.

## Native files interface and Windows requirements

The transport's `Candidate` is an untrusted generated WorkerCompleted/Failed/Cancelled message. Its `claimed_sha256` and `claimed_bytes` remain optional integrity assertions. It is not a PublishedBlob and a direct child exit is not proof that output writers have stopped.

The later workers files API should expose private-field `AttemptDirectory`, `StoppedAttemptFiles` and `CapturedOutput` capabilities:

```rust
// Constructed only by the native supervisor after observing its exact containment empty.
pub struct StoppedAttemptFiles { /* private fence, directory handles, stop evidence */ }
pub struct OutputClaim {
    pub token: String, pub kind: String, pub media_type: String,
    pub claimed_sha256: Option<String>, pub claimed_bytes: Option<u64>, pub partial: bool,
}
pub struct CapturedOutput { /* private protected file, claim and actual byte count */ }
impl StoppedAttemptFiles {
    pub fn capture(&self, claims: &[OutputClaim], budget: &JobBudget)
        -> Result<Vec<CapturedOutput>>;
}
impl CapturedOutput {
    pub fn claim(&self) -> &OutputClaim;
    pub fn byte_count(&self) -> u64;
    pub fn reader(&mut self) -> &mut dyn Read;
}
```

The stream publisher's `R: Read + ?Sized` accepts `CapturedOutput::reader()` directly. No public constructor accepts a caller-supplied `TerminationEvidence { process_tree_empty: true }` as a native stop capability. The existing Store evidence remains a trusted supervisor record; its type alone is not the OS proof.

Inputs are verified through ArtifactRead and **copied**, never hard-linked, into host-created per-attempt files with fixed opaque token names. Worker input access never points into `blobs/artifact`. Output tokens use the same flat ASCII ID grammar and are resolved only beneath the recorded private output directory; forbid separators, dot components, colon/ADS, devices and caller filenames. Unlisted files are not outputs. Capture every declared output after verified tree emptiness, reject duplicate tokens before opening, and reject directories, reparse/symlink leaves or multiple-hard-link files.

For Windows use non-inheritable `CreateFileW` handles, `OPEN_EXISTING`, `FILE_FLAG_OPEN_REPARSE_POINT`, and regular-file validation. Open output/blob leaf readers with `GENERIC_READ` and only `FILE_SHARE_READ`, denying concurrent write/delete opens through capture/hash/delivery. Hold validated directory ancestry handles without delete sharing so a checked directory cannot be swapped by rename; inspect every ancestry component rather than applying an unsafe lexical prefix check after a single canonicalization. Directory handles require `FILE_FLAG_BACKUP_SEMANTICS`. These choices follow documented sharing/reparse semantics; native tests must prove the composed behavior. [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew).

Query attributes, size, volume/file identity and link count from the opened handle; require exactly one link for worker outputs. Verify ancestry/root identity through held handles, not a second unprotected path lookup. A sharing violation, unsupported metadata query or unresolved path must fail capture rather than fall back to ordinary `fs::read`. [BY_HANDLE_FILE_INFORMATION](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information).

Upload locks are host-private and automatically lose ownership when the handle/process closes; explicitly unlock on normal return. They serialize cooperating Store processes and do not replace output file sharing/containment. [LockFileEx](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-lockfileex). Preserve same-volume, no-replace Windows blob movement and do not add cross-volume copy fallback. [MoveFileExW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw).

The host computes authoritative output hashes while copying from CapturedOutput handles into artifact publication. Check a supplied worker hash/size against the actual result; do not use claims to predeclare trusted BlobRef values. Registry validation receives these actual descriptors and the exact candidate binding after capture and before Store finalization, outside any authority guard/transaction. File-size, output-count and sum overflow must fail before unbounded allocation/copy. Keep both capture and publication handles alive until validation/finalization has finished. No stronger claim of isolation from a privileged hostile process is made by these local integrity checks.

## Task 1: Streaming blobs, protected reads and detached I/O

**Files:** `src/artifacts/{mod,types,blob,read,platform}.rs`, Store `lib.rs` facade, `tests/artifact_streaming.rs`.

- [ ] Add a `PatternReader` test implementing Read without a backing full-file buffer: reject requested buffers over 65536 bytes, fill byte `position % 251`, produce exactly `256 * 1024 * 1024` bytes, and independently hash the same repeating pattern. Publish, reopen Store, verify and compare sampled ranges plus full copied SHA. Assert the recorded largest Read request remains <=65536.
- [ ] Add tests for empty input; exactly-at-cap EOF and cap+1 refusal; expected hash/count mismatch; short/interrupted/error reader and short/error writer; duplicate concurrent publication; corrupt existing digest target; protected same-handle verification/range behavior. Red gate: `cargo test -p tools-frontend-store --test artifact_streaming`.
- [ ] Implement bounded tempfile publication/protected verification and the detached API. Reimplement old artifact byte wrappers through the streaming core without changing source snapshot storage semantics.
- [ ] Pause a streaming reader on a test barrier after detaching ArtifactIo from an `Arc<Mutex<Store>>`. While the copy is paused, another thread must acquire that same mutex and commit an unrelated Store operation; a second Store connection must also commit. Release the barrier and finish publication. This directly checks that neither the application guard nor a SQLite write transaction spans bulk I/O.
- [ ] Run the target and `cargo test -p tools-frontend-store --test durability`. Record actual memory-bound reader evidence, not a zero-copy claim. Freeze API before upload owner proceeds.

## Task 2: Additive artifact metadata and resumable uploads

**Files:** `migrations/0003_artifacts.sql`, `src/migrations.rs`, `src/artifacts/uploads.rs`, `tests/{artifact_uploads,migration_safety}.rs`.

- [ ] Write failing tests beginning with real baseline and 0002 databases containing receipts/jobs. After upgrade compare exact existing receipt/result/binding/source/event bytes and counters; assert original migration SQL checksums unchanged. Unknown pre-existing artifact tables must reject without a partial migration ledger.
- [ ] Build an upload fixture with `UploadSpec { namespace:"n", actor:"a", upload_id:"u1", declared_bytes:6, maximum_bytes:6, expected_sha256:None, original_name:"original.pdf", declared_media_type:"application/pdf" }`. Append `b"abc"` at0, replay it, reject `b"abd"` at0, reject a gap at4, append `b"def"` at3, reopen and seal as `a1`; repeated seal must return the exact descriptor and verified bytes `b"abcdef"`.
- [ ] Add cases for actor/namespace mismatch, changed Begin spec, changed seal ID, chunk replay with changed size, zero/oversized chunk, overflow, path-like IDs, empty legitimate file, incomplete total, wrong expected hash, aborted replay, missing/short/corrupt staging, and no source changes. Red gate: `cargo test -p tools-frontend-store --test artifact_uploads --test migration_safety`.
- [ ] Implement the migration and locked append/seal state machine above. Add private injected fault checkpoints after chunk sync/before offset commit, after sealing intent, after blob publication/before descriptor commit, and inside descriptor transaction. Do not expose fault controls in public production API.
- [ ] Exercise each fault with reopening and two actual processes: same-offset competing append, stale view after another append, append versus seal, and two seal retries. Confirm only committed offset/descriptor rows survive and locks release after owned test-process termination. Re-run original Store gates.

## Task 3: Descriptor pin admission and atomic output publication

Coordinator-approved extension: after the Task 2 descriptor API freeze, implement the additive synchronous source transaction in [2026-09-07-source-artifact-commit.md](2026-09-07-source-artifact-commit.md). It reuses the same descriptors and guarded publications, preserves operation replay before derived-output validation, and records source-operation provenance without inventing a job. Same-authority checks mean actual retained file/directory identity, not canonical pathname equality. Migration 0004 and exports remain coordinator-owned registration steps.

**Files:** `src/jobs/{types,mod,execution,read}.rs`, `src/artifacts/mod.rs`, `tests/{artifact_publication,jobs}.rs`.

- [ ] Add a job admission fixture referencing an existing raw blob under an absent artifact key; require rejection. Register a real descriptor and require exact key/hash/size agreement, rejecting wrong namespace, changed hash/count and partial input. Retain exact operation replay behavior after later source edits.
- [ ] Create a started/candidate-recorded fixture with a real PublishedBlob and exact matching termination evidence. Finalize through the new packet, then assert terminal attempt, full ordered descriptor/provenance rows, outbox and one finished event appear together, while source revision/events do not change.
- [ ] Add tests for wrong authority token, count/total/overflow limits, duplicate artifact IDs, existing artifact-ID collision, result-binding mismatch, missing success binding, invalid partial/success combination, stale launch/controller/generation, cancellation in both orderings, retry/late old output and exact/different output replay. Red gate: `cargo test -p tools-frontend-store --test artifact_publication --test jobs`.
- [ ] Implement the shared transaction path and descriptor-based input check. For private fault injection after the first artifact/source row and before terminal/event, require complete rollback. Blobs published beforehand may remain, but no namespaced descriptor/result/event can leak.
- [ ] Reopen and replay through a fresh Store connection with freshly verified guards; compare output metadata and final binding. Run the complete Store suite, including actual cross-process admission/claim races and migration safety. Freeze Store API before jobs/files integration.

## Task 4: Native output capture and result-validation orchestration

**Files:** workers `files.rs`, `files/{windows,unsupported}.rs`, `tests/artifact_escape.rs`; jobs `finalize.rs`, `tests/result_publication.rs`. This task starts only after the native supervisor can issue the actual stopped-attempt capability.

- [ ] Write Windows fixtures for regular output, missing file, directory, final reparse point, ancestor junction, hard link, alternate-stream/path token, duplicate token, existing writer handle, renamed ancestor during capture, fabricated claimed SHA/count, and output-count/size overflow. Verify reparse fixtures were actually created; an unavailable test privilege is an explicitly unqualified case, not a pass.
- [ ] Add a real worker descendant retaining a writable output handle after the direct parent exits. Capture must remain unavailable until containment empties. Keep transport's direct-exit observation insufficient by type and by test.
- [ ] Implement handle-based capture and publication handoff. Inject a held writer/new writer/rename attempt during verification and range delivery; require sharing failure or explicit capture refusal. Test user root paths containing spaces and non-ASCII characters.
- [ ] Implement registered result validation over exact admitted executor/result binding and authoritative output descriptors outside Store transaction/guard. An invalid nested payload, mismatched source pin or fabricated dependency must not reach successful finalization. Do not compare pinned sources with the newest document head.
- [ ] Run `cargo test -p tools-frontend-workers --test artifact_escape` and `cargo test -p tools-frontend-jobs --test result_publication` on Windows. Include a complete fixture result with no source edit, then a separate source operation rejected at a stale revision. Re-run Store cancellation/finalization races after integration.

## Handoff and acceptance

- [ ] Coordinator registers only the reviewed modules/dependency features and runs `cargo test -p tools-frontend-store`, scoped strict Clippy, formatting, migration compatibility and `git diff --check` before publishing the Store packet.
- [ ] Contract owner confirms existing artifact/worker generated roots remain byte-stable; the Rust additions above require no artifact schema mutation. If future upload status/output-query transport fields are needed, register a deliberate retained-catalog extension rather than silently regenerating a published descriptor.
- [ ] Independent review covers migration history, two-process upload fencing, exact descriptor authorization, output/terminal atomicity and native handle/path evidence. Test-only fault/process fixtures must be clearly separated from production entrypoints.
- [ ] Write `docs/implementation/reports/artifact-streaming.md` with exact API, dependency commit, real commands, fault/process outcomes and limits. Store task success alone must not be reported as verified Windows containment, worker durability, packaged execution or Atelier integration.

Self-review of this refinement: parent Tasks2/6 map to streaming/read Task1, upload/migration Task2, publication/fencing Task3, and capture/validation Task4. Existing Store tables and fences are extended rather than duplicated. No production/schema edits or runtime process tests were performed while writing this plan.
