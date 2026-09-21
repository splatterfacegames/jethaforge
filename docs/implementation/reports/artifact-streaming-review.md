# Artifact streaming independent review

7 September 2026. Reviewer: `shared_mesh_surface`. Scope: Task 1 in [the approved artifact plan](../../superpowers/plans/2026-09-07-artifact-streaming.md), including the Store artifact wrappers, bounded streaming publication, protected verification/range delivery, detached authority identity and Windows directory guards. No implementation files were edited by this reviewer. Task 2 metadata/uploads, worker capture/containment, descriptor authorization and migration changes are outside this review.

**Accepted at the corrected six-file freeze below. S1 is independently closed; no blocking Task 1 finding remains.** All 13 external tests, 23 focused Store tests and strict all-target Store Clippy pass. The original finding and its red reproduction are retained below; the final gate distinguishes reviewer-run evidence from the owner's complete 256 MiB run.

## S1 — detached capability silently follows a replacement authority

Priority: P2; **closed by independent recheck**. At the original freeze, `ArtifactIo` contained only a canonical `PathBuf`; its directory guards were first acquired inside publication/verification. Detach it, drop the Store, rename the authority directory, and create a new Store at its former path. Publishing through the old detached capability then wrote into the new authority, and the replacement authority's `owns_publication` accepted its token. Canonical spelling alone did not preserve the original authority binding across this supported detached lifetime.

The independent Windows public-API regression is `tests::detached_io_does_not_silently_switch_to_replacement_authority` in `D:/codex-build/artifact-streaming-review/src/lib.rs`:

```powershell
cargo test --manifest-path D:/codex-build/artifact-streaming-review/Cargo.toml --target-dir D:/codex-build/artifact-streaming-review/target tests::detached_io_does_not_silently_switch_to_replacement_authority -- --exact --nocapture
```

The regression accepts either denied rename while the old capability remains live or a refused operation after replacement. The original frozen implementation allowed the rename and returned `Ok(PublishedBlob)` from the old capability; `replacement.artifact_io().owns_publication(&blob)` returned `true`. The owner and coordinator received the exact reproduction before any correction. The corrected implementation denies that rename while the detached capability is retained, and the unchanged behavioral expectation now passes. Only the external factory callsites were adapted to the new fallible API.

`Store::artifact_io() -> Result<ArtifactIo>` now captures and retains an Arc-owned authority guard at detachment. It carries open handles for the root, both blob directories and the authority database, plus identities obtained from those handles. Windows identity uses the volume serial and 128-bit file ID; Unix uses device/inode. Each operation checks the current identities, and publication tokens retain the original guard. The database handle shares ordinary reads and writes while denying delete/rename. This is compatible with real SQLite commits and closes the replacement interval without hiding a capture failure. The owner also reproduced a same-root database replacement before the repair; the reviewer independently checked its repaired protection and lifecycle.

## Independent evidence at the original freeze

The external harness uses a path dependency on the actual Store crate and a dedicated Cargo target, avoiding stale workspace rlibs. Ten external tests pass (one is the child-process entry); the eleventh is the confirmed S1 red. These are focused adversarial checks rather than a repetition of the owner's 256 MiB benchmark.

- For caps 0, 1, 65535, 65536, 65537 and 131072, an oversized generated reader consumes exactly cap plus one bytes, never receives a buffer larger than 65536 and leaves no tempfile. Invalid expected identities/counts are rejected without reading. A `u64::MAX` cap on a short stream succeeds without cap-sized allocation or overflow.
- A controlled panic after an interrupted read and a partial byte unwinds through tempfile cleanup. The artifact directory can then be renamed, showing the temporary guards were released. This is an expected caught panic, not a test failure.
- A partial writer followed by `WriteZero` produces an error; a subsequent range on the same verified handle returns the exact independently expected bytes.
- Same-length corrupt digest targets and directory targets are refused and remain unchanged, with no leftover tempfile.
- Real Windows sharing tests reject an already-open writer during verification, and recover after that writer closes. A retained publication blocks writes through a hardlink alias. Renames of the artifact directory, blobs directory, authority root and its parent are all denied while that handle is retained.
- An actual second process fails to open the retained blob for writing, rename it or delete it. The parent subsequently copies the unchanged expected bytes through its original verified handle.
- A real artifact-directory junction is rejected, leaving an external sentinel and directory contents unchanged. A canonical junction alias to a Unicode/spaced root is accepted as the same authority, while a separate root is refused. Junction creation is required by the probes; none silently skip the fixture.

The source audit confirms 64 KiB publication/verification buffers, checked publication count and range addition, a one-byte EOF probe at the cap, full existing-target hash verification, no-replace publication, and retained-file range reads. Source snapshot storage functions are unchanged. The legacy byte wrappers preserve their signatures and exact returned bytes under ordinary immutable-authority ownership; the read wrapper still intentionally allocates the requested complete `Vec`. Windows sharing restrictions are an intentional tightening. Unix no-follow opens are not evidence of equivalent hostile-writer exclusion; that limitation is explicit in the implementation report.

The Windows sharing interpretation is checked against [Microsoft's CreateFileW documentation](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew); the composed directory and cross-process claims above come from actual Windows tests, rather than assuming ancestor behavior from the leaf flag description.

## Original freeze

All six hashes below were independently checked before the external probes. Paths are relative to `crates/tools-frontend-store/`.

| File | SHA256 |
| --- | --- |
| `src/lib.rs` | `acd92ef39da2fd5529fef33e2263dd258bd7fd1bacb832a28bf6a5b5eb7db466` |
| `src/artifacts/mod.rs` | `97b54bb470184c53f04b10c4390d88feeb72d3b8c70e43d84e8024640a0cd046` |
| `src/artifacts/types.rs` | `f7737facb977b907f49c04a7218f8f054fafd1e56e5f838a9df1d121c2639bcc` |
| `src/artifacts/blob.rs` | `affb19426863766ca9ed799687bedc81bae7f7a2564027fd4216b72945de7452` |
| `src/artifacts/platform.rs` | `b72d1599ad0f3667213da5d1d9d91ddee3ed63fec07c3a247c34a61be42a5b0f` |
| `tests/artifact_streaming.rs` | `74facbedd9f9f91cbcddb2123fd8341bb181f7b88a6e11d17a06779c47309685` |

The owner's original 39-test checkpoint was superseded by its repaired 41-test gate in [the implementation report](artifact-streaming.md), including the bounded 256 MiB reader, two-process equal publication, original durability and migration/job suites, plus strict Clippy. Those full-suite results are owner-run evidence.

## Corrected freeze and independent final gate

The reviewer read the complete correction, including the native handle-identity query, sharing flags, Arc ownership, identity comparison, fallible factory and wrapper propagation. All six corrected hashes matched before and after independent tests and Clippy:

| File | SHA256 |
| --- | --- |
| `src/lib.rs` | `60f16fa7711fb0795aef6677f4b459191f6d3a44d0d4484516a52255dd0c64bf` |
| `src/artifacts/mod.rs` | `08cfc90ddf4981118538a22871639e73f6b60e79507fdc69a09e6501e6524213` |
| `src/artifacts/types.rs` | `7cd449692b3b4d8f033d4bdbb3caad43f06a1088c2f4184090cc75b6a3a29493` |
| `src/artifacts/blob.rs` | `993eb574d7ca8cd8b16720c88a5a813a5a902ff20968a2e8573e68f402e50e72` |
| `src/artifacts/platform.rs` | `dcfa63d5498f14f4a4e1396097a15c82948cf4379067abf539886993ad3646fa` |
| `tests/artifact_streaming.rs` | `851c92c04518fa701b657e7a04d2875e640ba33af14203e32cab1926b5e9ff73` |

Fresh independent commands all exited zero:

```powershell
cargo test --manifest-path D:/codex-build/artifact-streaming-review/Cargo.toml --target-dir D:/codex-build/artifact-streaming-review/target -- --nocapture
cargo test -p tools-frontend-store --test artifact_streaming --test durability --locked --target-dir D:/codex-build/artifact-streaming-review/target-store -- --skip streams_256_mib_with_64_kib_buffers_and_reopens_exact_bytes
cargo clippy -p tools-frontend-store --all-targets --no-deps --locked --target-dir D:/codex-build/artifact-streaming-review/target-store -- -D warnings
```

Results: **13 external tests passed** (including the second-process entry); **9 streaming and 14 durability tests passed**; strict all-target Clippy passed. The intentional skip avoids repeating the owner's full 256 MiB generated-stream benchmark. The independently run streaming tests include actual two-process publication and paused-copy commits through both the application mutex and a second Store connection.

The external rerun preserves the original cap, corruption, alias, sharing and S1 assertions. The directory-junction fixture now prepares substitution before fallible capture, and the panic cleanup fixture drops its intentionally retained detached capability before expecting directory rename to succeed. New lifecycle tests prove that an I/O clone protects database identity after Store and the original I/O object drop; a `PublishedBlob` retains both root and database protection after the last I/O clone drops; range delivery still returns exact bytes; and dropping the final publication releases the guards. Another independent test commits exact snapshots through two separate Store connections while the detached database guard is retained, then checks publication ownership across those connections.

Acceptance is limited to the reviewed Task 1 API and the explicit Windows integrity model. It does not claim protection against in-place database rewriting by an actor already authorized to write that database, equivalent hostile-writer exclusion on Unix, or worker-output containment. Later changes to these frozen authority/streaming primitives require a relevant recheck.
