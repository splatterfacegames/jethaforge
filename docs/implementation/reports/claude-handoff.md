# Shared implementation checkpoint for the Atelier handoff

7 September 2026. The user requested semantic commits and transfer of Atelier to Claude. Another agent owns the filed shared-library PRs; this checkpoint does not merge or repair those PRs. Full product intent and continuation instructions are in Atelier's root `GOAL_CLAUDE.md` and `IMPLEMENTATION_GUIDE_CLAUDE.md`.

## Release boundary

Atelier consumes immutable shared commit `32200198c7d962f5997dccba33cdd7a31ac57194`, published on `implement/garment-kernel`. It contains the independently reviewed streaming core from `24b57bd` and exact width-step offset fix. Shared main is not advanced by the handoff; another agent may advance it independently.

The later Store upload/publication packet and Rust worker transport are committed to the feature branch for continuation. They are excluded from Atelier's dependency. Passing their local gates does not substitute for the outstanding independent review or actual application adoption.

## Fresh root verification

- Staged geometry tree `38c6561f1df566c8e70f35729355bccc0a22f318` was exported to a new clean directory. `cargo test --locked -p tools-frontend-geometry --test offset_span --test offset --test restriction` passed 47 tests: 18 offset-span, 20 native offset and 9 restriction. Log: `D:/codex-build/claude-handoff-offset.log`. The implementation and independent review reports accompany commit `32200198`.
- After root registered the owner's Task 3 module/reexports, shared validation module, source-publication module/reexports and migration 0004, `cargo test --locked -p tools-frontend-store` passed **75 tests**: 2 artifact migration, 11 artifact publication, 10 streaming, 15 uploads, 14 durability, 12 jobs, 5 migration safety and 6 source publication. No ignored tests. `cargo clippy --locked -p tools-frontend-store --all-targets --no-deps -- -D warnings` passed. Log: `D:/codex-build/claude-handoff-store-final.log`.
- The first combined Store gate compiled, then failed because the existing upgrade fixture expected three ledger rows after migration 0004 was registered. Its expected count was advanced to four; the original migration digest and old record assertions remain intact. Final gate above supersedes that failure. No migration 0001/0002 bytes changed.
- Rust transport owner recorded 37 tests and strict scoped Clippy at frozen source `B8F4788E12D3559FB4EF114FEEFCAB986D6CCFAAFE7B18A70A80913A9CB9F0D6` (`src/session.rs`). See `rust-worker-transport.md`; this is explicitly an uncontained transport with narrower source-review acceptance. The new broad independent reviewer did not start because of an account usage limit.

The clean whole shared workspace gate of 329 tests belongs to the earlier Task 1 snapshot. This handoff does not claim a fresh combined entire shared workspace test run, new native host verification, or a reviewed supervisor.

## Incomplete review and implementation

1. Independently review Task 2 descriptor identity/read authorization, upload limit/replay semantics, staging locks, corrupt/torn recovery, transaction faults and migration preflight. Its recorded nine frozen hashes precede root migration/module registration; read the final actual source, not only the historical hashes.
2. Independently review Task 3 admission and output publication with actual process races, every immutable output field/result binding, host/job limits, stale fences, cleanup evidence and rollback. Verify unchanged legacy finalization semantics.
3. Independently review `artifacts/source_commit.rs` and migration 0004. Check source replay ordering, durable historical input pins, same-authority `PublishedBlob`, descriptor reuse/collision, source/receipt/event/association atomicity, and reserved relation migration behavior. Six tests passing is a candidate gate, not complete review. Migration 0004 is newly introduced in this feature packet; no production body workflow uses it yet.
4. Review Rust transport deadline, protocol, ownership and partial-setup/stop/drain behavior independently. Preserve the distinction between direct-child termination, protocol candidate and process-tree cleanup. Implement the actual contained launcher/supervisor before native output capture or Store success integration.
5. Execute `docs/superpowers/plans/2026-09-07-geometry-artifact-contracts.md`: additive raw verification/dispatch, generated geometry/reference payload contracts, exact float/u64/presence handling, typed adapters, packed consumers and retained policy capture. Implementation had not started at transfer.

No workers, uploads, source-publication endpoints or body actions are advertised as shipped by this report. The separate PR integration agent owns current UI PR decisions. Historical isolated PR10/PR11 candidates are not merged by this handoff.
