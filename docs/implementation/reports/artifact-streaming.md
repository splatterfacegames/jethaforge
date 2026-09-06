# Artifact streaming Store packet

7 September 2026. Implements coordinator-approved Tasks 1–3 of [the refinement](../../superpowers/plans/2026-09-07-artifact-streaming.md) sequentially. **Current checkpoint: Task 1 implemented and independently cleared; Tasks 2–3 are not yet integrated.** Native output capture remains gated on a real supervisor stop capability and is not part of this Store checkpoint.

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
