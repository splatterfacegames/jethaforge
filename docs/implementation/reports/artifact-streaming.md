# Artifact streaming Store packet

7 September 2026. Implements coordinator-approved Tasks 1–3 of [the refinement](../../superpowers/plans/2026-09-07-artifact-streaming.md) sequentially. **Handoff checkpoint: Task 1 independently cleared; Tasks 2/3 and the synchronous source-publication candidate are implemented and registered, with 75 actual Store tests and strict all-target Clippy passing. Independent review of Tasks 2/3/source publication remains open.** Native output capture remains gated on a real supervisor stop capability. The historical frozen hashes and narrower gates below precede the combined handoff registration; see [the handoff report](claude-handoff.md) for current scope.

## Task 1 API and behavior

`Store::artifact_io() -> Result<ArtifactIo>` detaches immutable file work from the database connection and propagates capture failures. It captures Arc-owned root/blob-directory and authority.sqlite3 identity handles immediately. `ArtifactIo::publish_verified_stream<R: Read + ?Sized>` admits an explicit maximum and optional exact BlobRef, copies/hashes through a 64 KiB buffer, syncs the tempfile and uses the existing same-volume no-clobber publication helper. Existing target content is streamed and verified; corrupt content is never overwritten. Limit admission distinguishes exact EOF from one extra byte without overflowing maximum+1.

`ArtifactIo::open_verified_blob(&BlobRef)` reopens and fully checks exact size/SHA through a retained handle. Private-field `PublishedBlob` exposes `blob()`, bounded `copy_range()`, and `ArtifactIo::owns_publication()` checks its canonical authority root without accepting a fabricated blob capability. Range delivery reads through the same handle and rejects overflow/out-of-range/counts above4MiB. These low-level methods are trusted in-process APIs, not external digest authorization. Descriptor-key reads depend on Task 2 and are deliberately absent here.

On Windows, ordinary artifact file handles deny write/delete sharing throughout verification and delivery. Held root/blobs/artifact directory handles deny delete sharing and reject reparse directories. The retained database handle permits legitimate SQLite writes but denies deletion/rename; actual volume and128-bit file identities bind the capability. PublishedBlob retains these authority guards after originating objects drop. Leaf handles reject nonordinary/reparse files. Unix uses no-follow opens, device/inode comparisons and ordinary immutable-authority ownership; Windows handle tests are not claims of equivalent hostile-writer exclusion on Unix. The identity guard addresses file/directory replacement, not malicious in-place rewriting of database content by a process already permitted to write that authority. No worker output capture or containment proof is created by these methods.

Independent review found that the initial path-only detached capability could follow a replacement root after Store was dropped. The implementation reproduced that defect and also reproduced replacement of authority.sqlite3 within the same directory. Both regressions failed before the retained-identity repair and pass after it. Final independent re-review clears the repaired frozen snapshot below: 13 external probes, 23 focused Store tests, and strict all-target Clippy pass. See [artifact-streaming-review.md](artifact-streaming-review.md).

Existing `publish_artifact`/`read_artifact` wrappers now delegate to this streaming core. Original source snapshot blob behavior is unchanged. The byte-read wrapper still intentionally returns a complete Vec for compatibility; bounded transport consumers use ranges instead.

## Fresh implementation verification

Six compiling skeleton tests first failed with explicit not-implemented errors. Their implementation gate then passed, including a generated 256MiB reader that refuses buffer requests over65536 bytes and has no full-file backing allocation. It verified publication, reopening, full copied SHA and an independently generated pattern SHA. Added actual two-process publication confirms equal-content races converge without replacing immutable content.

Final Task 1 command:

```powershell
$env:CARGO_TARGET_DIR = 'D:/codex-build/artifact-store-harness/target'
cargo test -p tools-frontend-store
cargo clippy -p tools-frontend-store --all-targets --no-deps -- -D warnings
```

**41 tests passed after the authority-identity repair:** 10 streaming (including one process fixture entry), 14 original durability, 12 existing jobs and 5 migration-safety tests. Strict all-target Clippy passed. The ten-test streaming group took58.80s; no ignored tests. Owned files were formatted with exact-file rustfmt, not workspace-wide formatting. The initial 39-test checkpoint was superseded by this repair and its two red-to-green identity regressions.

Windows tests exercise real file sharing: a retained verified handle prevents write opens and rename, still delivers exact bytes, and releases write exclusion when dropped. A paused reader test proves another thread can acquire the same application `Mutex<Store>` and commit, and a second Store connection can commit while bulk publication is paused. Error tests cover empty/exact/over-limit input, expected SHA/size mismatch, missing/corrupt existing blobs, interrupted/short/failing reads and writes, and range overflow.

These gates use the actual current shared Store crate and existing dependencies. The initial scratch harness was only a test preparation aid; final green evidence is from `cargo test -p tools-frontend-store`, not a source copy. Coordinator owns registration/dependency changes. No schema, migration, job lifecycle or application integration changes were made in Task 1.

## Frozen Task 1 hashes

Paths are relative to `crates/tools-frontend-store/`.

| File | SHA256 |
| --- | --- |
| `src/lib.rs` | `60f16fa7711fb0795aef6677f4b459191f6d3a44d0d4484516a52255dd0c64bf` |
| `src/artifacts/mod.rs` | `08cfc90ddf4981118538a22871639e73f6b60e79507fdc69a09e6501e6524213` |
| `src/artifacts/types.rs` | `7cd449692b3b4d8f033d4bdbb3caad43f06a1088c2f4184090cc75b6a3a29493` |
| `src/artifacts/blob.rs` | `993eb574d7ca8cd8b16720c88a5a813a5a902ff20968a2e8573e68f402e50e72` |
| `src/artifacts/platform.rs` | `dcfa63d5498f14f4a4e1396097a15c82948cf4379067abf539886993ad3646fa` |
| `tests/artifact_streaming.rs` | `851c92c04518fa701b657e7a04d2875e640ba33af14203e32cab1926b5e9ff73` |

Preserved migration hashes: 0001 `95d3db1ee9d3674290f2cc8277b568ad0e57d3e7f280fc6b4f40197cd4bd7a05`; 0002 `39ee6ef0747a607b24b828b91adc76ee54dc824e18298f6e78fd18ccfff10e16`. Later upload/finalization work must add migration 0003 rather than alter either file.

## Task 2 API and durable behavior

`Store::open_with_artifact_limits` sets trusted source/output/chunk policy. `begin_upload`, `upload_session`, `append_upload` and `seal_upload` use namespace, actor and a flat ASCII upload ID. `UploadSession` holds a separate connection to the same retained authority and releases the caller's application mutex before chunk/file work. Its `view`, `append` and `seal` methods resume committed state after reopening. Upload specifications preserve both the caller's original maximum and the host's admitted limit; exact Begin replay keeps that original admission after current policy changes.

Append requires the next committed offset or an exact prior chunk replay, including the actual staged bytes. Chunk data is flushed before its short metadata transaction. One permanent lock file per host-generated staging token provides actual cross-process serialization; Windows uses nonblocking `LockFileEx`, Unix uses nonblocking `flock`. Windows staging file handles exclude concurrent opens while the lock is held. An unacknowledged tail is truncated and flushed on resume; missing, shortened or corrupted acknowledged content persists an explicit aborted state. There is no staged-file or blob garbage collection.

Seal fixes the destination artifact ID and generation durably before file verification. It checks the entire acknowledged chunk history through bounded metadata pages and hashes without a live SQL cursor, compares any expected digest, publishes a protected immutable blob, then registers its descriptor and seals the upload together. A failed metadata transaction may leave an orphan blob and resumable sealing intent. Another upload cannot replace an existing artifact ID even when bytes match. Uploads never change source snapshots, receipts or source events.

`ArtifactDescriptor` includes the namespace key, actual BlobRef, declared/verified media metadata, optional kind/descriptor binding, ordered revision pins, producer attempt and partial marker. Uploads produce no attempt or source-pin claims. `prepare_artifact_read` captures namespaced metadata and detached I/O; its `verify` returns `VerifiedArtifactRead` with bounded `copy_range`. `artifact_descriptor` verifies bytes before returning a descriptor; `copy_artifact_range` rejects invalid ranges before file verification and delivers through the same retained verified handle. Raw digest APIs remain trusted in-process primitives, not namespace authorization.

Migration 0003 adds artifact descriptors/sources, upload/chunk state, attempt output associations and nullable result-binding columns for the later finalizer. It preserves original migration bytes and existing opaque receipt/result/source/event bytes. Preflight refuses unknown reserved artifact relations before applying migration 0003. No second database or serialized JSON authority was introduced.

## Task 2 verification and frozen files

Eight initial compiling behavior tests failed against the skeleton before implementation. Additional regressions first failed for replay after policy tightening, invalid-range ordering and an unknown artifact relation, then passed after their fixes. Fault fixtures use SQLite triggers rather than a production fault API: failures after chunk flush and after blob publication demonstrate retry from durable offsets and fixed sealing identity. Actual separate processes compete on one chunk offset and on two seal IDs. A child holds the actual OS lock until termination; the other process receives WouldBlock and can proceed after the owned child exits.

Fresh actual-crate commands used `CARGO_TARGET_DIR=D:/codex-build/artifact-store-harness/target`:

```powershell
cargo test -p tools-frontend-store
cargo clippy -p tools-frontend-store --all-targets -- -D warnings
```

**58 tests passed:** 10 streaming, 15 uploads (including process fixture entry), 2 artifact migration, 14 durability, 12 jobs and 5 migration-safety tests. The 256 MiB streaming group completed in 51.83 seconds. Strict all-target Clippy passed. Task 2 files received exact-file rustfmt. This checkpoint has not yet independently verified descriptor-aware job admission, atomic job output publication, source-operation publication, worker containment or an external upload transport.

Paths below are relative to `crates/tools-frontend-store/`. The Task 1 implementation files remain unchanged; its historical lib/module hashes precede coordinator-owned Task 2 registration.

| File | SHA256 |
| --- | --- |
| `src/artifacts/upload_types.rs` | `1d6bb45808e406745c7509c5a13b209ce88f0b06251d6337931e6230191225f2` |
| `src/artifacts/metadata.rs` | `7ea9f201fe61c08f317307ad43bc26060530c58318bf8f0bdd7876ad895b1d5e` |
| `src/artifacts/read.rs` | `da4279ac0314c2d512d7c68dfcea2bfcf9cb5f3065a481e9698abe11bad9f364` |
| `src/artifacts/upload_files.rs` | `121a4c12814e3b6c8552aacf61ebb5a582fe722ea2e7bf229829134b0c07313c` |
| `src/artifacts/uploads.rs` | `7e5b4b2b133eda731ef1e58020e053dab84af5dea4f27d8bc936e6773299d1e0` |
| `tests/artifact_uploads.rs` | `ac58efa4a5b73cd17ca664630245e1b36df6e521857e07c77d39c1c72907edb2` |
| `tests/artifact_migrations.rs` | `e864f91d6baf45bcd0b75f2006840f0f54f67e922cf89fdc486bde68ca2cf05b` |
| `migrations/0003_artifacts.sql` | `1fde7f89c04306abd90310877480d9270533bea7ddd1260f938bf22537c381a1` |
| `src/migrations.rs` | `2adf7c3f3d01ab8e32de7627dc36361e4bc98d8a3472a7edd05f01db5fe1e266` |
