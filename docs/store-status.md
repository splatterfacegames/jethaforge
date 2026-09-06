# Durable store status

`tools-frontend-store` owns the shared SQLite and immutable-blob authority primitive. It moved from Atelier on 6 September 2026; this is an infrastructure extraction with the existing API and storage behavior preserved. It does not depend on Atelier or define garment models.

The package is `crates/tools-frontend-store`; Rust consumers import `tools_frontend_store`. `Store::open(root)` requires an explicit caller-selected root. `submit`, `lookup`, `snapshot`, `events_after`, `publish_artifact`, and `read_artifact` retain their existing signatures. Callers supply original descriptor/catalog binding, typed semantic identity, and validated opaque FlatBuffer snapshot bytes; internal store metadata does not add a domain serialization schema.

SQLite immediate transactions commit source pointer, immutable revision/history reference, original operation receipt, and durable ordered event together. Exact identity replay precedes revision checks and returns the retained original result. Source and derived artifact bytes are stored separately, identified by SHA-256 of exact bytes, and checked on retrieval. Windows publication uses a flushed sibling file and no-clobber `MoveFileExW(MOVEFILE_WRITE_THROUGH)`; Unix publication includes directory sync. Sequence/cursor BLOBs preserve the full `u64` range.

Migration evidence: destination was absent before copying. All three source files were SHA-256 verified against their copied counterparts before changing the package name and test import. Production `src/lib.rs` remains byte-identical, SHA-256 `afceb16a0faa5d531ab02d235f2cd9fb620e44ecd0b7ddfec78ff685b4275ad4`. Original files were removed only after destination verification, using explicit file deletions. No root manifest or public API changes were made by the store owner.

Verification in `B:\tools-frontend-stack` on Windows:

| Command | Result |
| --- | --- |
| `cargo test -p tools-frontend-store` | Pass: 14 integration tests, zero failures; includes one subprocess worker entry point and four real child-process invocations |
| `cargo clippy -p tools-frontend-store --all-targets -- -D warnings` | Pass: zero warnings |
| `cargo fmt -p tools-frontend-store -- --check` | Pass after rustfmt reordered the renamed test import |

The fixture suite covers retained replay after newer edits/restart, changed meaning/binding/precondition conflict, stale/domain rejection retention, exact historical bytes, independent connections/processes competing, missing/corrupt source, invalid current pointers, ordered replay after restart, u64 boundaries/overflow, separate artifacts, and rollback after a real SQLite trigger aborts receipt insertion following source/event statements. An orphan blob remains while all authority metadata rolls back.

This is a verified store primitive, not complete FND-02. Authorization, FlatBuffer structural/domain validation, client pending ledgers, jobs/outbox/cancellation generations, transport adapters, artifact descriptors/manifests, cursor expiry, and admission cutoffs remain outside this crate. Receipts, events, and revisions are retained indefinitely; deletion, tombstones, eviction, and garbage collection are not implemented. Infrastructure errors are returned for reconciliation rather than fabricated as rejected receipts. Physical power failure, network filesystem locking, Unix runtime behavior, backup/restore, and schema migrations were not qualified. No performance target is claimed.

The original detailed red/green implementation evidence remains in Atelier at `docs/implementation/reports/fnd-02-store.md`.

Migration cleanup note: the three original files were deleted, but automatic approval review rejected removal of their verified-empty parent directories with nonrecursive PowerShell `Remove-Item` (`blocked by policy`). The coordinator was notified to resolve remaining Atelier workspace membership/empty-directory cleanup; no alternate deletion mechanism was attempted by this task.
