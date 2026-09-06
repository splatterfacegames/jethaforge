# Runtime Store review

Reviewed 6 September 2026 against shared baseline `d4262e42` and the Store handoff in `D:/codex-workspaces/atelier/garment-authoring/docs/superpowers/plans/2026-09-06-shared-worker-runtime.md`.

Recheck completed 6 September 2026: **R1 and R2 are resolved for the supported schema policy. No material findings remain open in this Store review.** The final independent run passed 31 Store tests (14 durability, 12 jobs, five migration safety) and all four external preservation probes. Unsupported legacy dependencies and shapes are refused before writes; they are not automatically migrated.

## Fix verification

The final `preflight` runs inside the immediate transaction before ledger installation or migration DDL. It checks the shipped table definitions, columns, keys, implicit indexes and contiguous known migration hashes, and refuses legacy extension objects that the receipt rebuild cannot preserve. The original supported baseline, its safe nonunique indexes and receipt-owned triggers continue to migrate in the compatibility test.

The reviewer independently repeated the original view, cascading-FK and missing-primary-key fixtures through the public `Store::open`. All now return `CorruptMetadata`; complete SQLite schema definitions and the entire `authority.sqlite3` file remain byte-for-byte unchanged. No migration ledger appears. The receipt result remains `X'0203'`, the audit note remains `retain me`, its FK parent remains `receipts`, and the view still returns the original operation.

The first preflight revision fixed those three fixtures but had one remaining R1 bypass: `name NOT LIKE 'sqlite_%'` treated the underscore as a wildcard and skipped the legal user table `sqliteXreceipt_audit`. An independent probe reproduced `audit rows=0, parent=receipts_before_runtime`. The owner corrected both object-discovery filters to `name NOT GLOB 'sqlite_*'` and added a regression. The same independent probe now refuses the upgrade and confirms unchanged database bytes/schema, retained receipt data and no ledger. This bypass is included in the resolved R1 finding, not left open.

Final reviewer commands/results:

- `cargo test -p tools-frontend-store`: **31 passed, zero failed**, including both actual subprocess harnesses and all five migration-safety cases.
- External `--test recheck`: **four passed, zero failed**: original view, original cascading FK, original missing PK, and the SQLite-prefix lookalike table.
- `git diff --check -- crates/tools-frontend-store`: passed for the tracked diff.

Re-run the fixed-behavior probes:

```powershell
cargo test --manifest-path 'C:/Users/jetha/AppData/Local/Temp/runtime-store-review-65f747e6782848fbbd8d753c3c644ee2/Cargo.toml' --target-dir 'D:/codex-build/atelier-stack/target' --test recheck -- --nocapture
```

Final reviewed `src/migrations.rs` SHA-256: `d7b68b74db131ea45e4c36302b6da672c1b45b4842b908a27bcb431a66399898`. `0002_runtime.sql` is unchanged at `39ee6ef0747a607b24b828b91adc76ee54dc824e18298f6e78fd18ccfff10e16`; the preflight prevents the unsafe rebuild from running on unsupported extensions. No implementation edits were made by the reviewer.

The original findings and exact before-fix reproductions follow for traceability. Neither original reproduction occurs on a pristine database containing only the four exact baseline tables; both concern the required legacy-schema recognition/preservation boundary.

## Findings

### R1 — Resolved, original P1: Receipt rebuild deletes dependent data

Location: `crates/tools-frontend-store/migrations/0002_runtime.sql:1` and `:11`; dependency preservation in `src/migrations.rs:29`.

The migration renames `receipts` to `receipts_before_runtime` with foreign keys enabled, creates a replacement, copies the rows and drops the renamed table. SQLite updates existing foreign keys, views and triggers on other tables to reference the renamed table. Only indexes and triggers whose `tbl_name` is `receipts` are saved and restored. A referencing table with `ON DELETE CASCADE` loses its rows when the renamed table is dropped; its foreign key still targets a nonexistent table afterward. A dependent view likewise becomes unusable. `Store::open` nevertheless returns success and commits both migration records.

Exact reproduction, executed against the actual public `Store::open` in an external Rust consumer:

1. Create a temporary `authority.sqlite3` using the checked-in `0001_baseline.sql`.
2. Execute this SQL before opening Store:

```sql
PRAGMA foreign_keys=ON;
INSERT INTO receipts VALUES(
 'app','operator','document','original',
 'old/v1','edit/v1','old-descriptor',X'01',
 NULL,NULL,NULL,NULL,'rejected',X'0203','REJECTED','old reason'
);
CREATE TABLE receipt_audit(
 namespace TEXT, actor TEXT, resource TEXT, operation_id TEXT, note TEXT,
 FOREIGN KEY(namespace,actor,resource,operation_id)
 REFERENCES receipts(namespace,actor,resource,operation_id) ON DELETE CASCADE
);
INSERT INTO receipt_audit VALUES(
 'app','operator','document','original','retain me'
);
```

3. Close that connection, then call `Store::open(temp_directory)`.
4. Reopen the database and inspect the two tables and `sqlite_master`.

Observed: `receipts=1`, `receipt_audit=0`; the audit table definition now references `"receipts_before_runtime"`. The audit row was deleted by the migration, not by test cleanup. In a separate baseline fixture, `CREATE VIEW receipt_audit_view AS SELECT namespace, operation_id FROM receipts` worked before migration and failed afterward with `no such table: main.receipts_before_runtime`.

Required correction: either migrate receipt dependencies without destructive rename propagation, or detect unsupported receipt dependents before any destructive DDL and reject the migration atomically. If the Store authority deliberately forbids additional dependent schema objects, fail-closed detection is sufficient; silently deleting their data is not. Add a regression that preserves or explicitly refuses the dependent row/view while leaving the original schema, bytes and migration ledger unchanged on refusal.

Severity reflects silent data loss when the stated precondition exists; this review found no evidence that current application databases actually contain such dependencies.

### R2 — Resolved, original P2: Unsupported baseline schemas stamped as migrated

Location: `crates/tools-frontend-store/src/migrations.rs:39`–`:44` and `migrations/0001_baseline.sql:1`.

For an unversioned database, migration 1 only runs `CREATE TABLE IF NOT EXISTS`. It never verifies the existing columns, types, primary keys or required indexes before recording the baseline checksum. The checksum then attests to the migration file, not to the existing database shape. This omits the plan's explicit legacy-schema verification requirement and can report a successful upgrade that cannot perform normal Store writes.

Exact reproduction:

1. Create a temporary database from `0001_baseline.sql`, replacing its first `PRIMARY KEY(namespace,resource));` with `CHECK(length(resource)>0));`. All other baseline tables are unchanged.
2. Close the connection and call `Store::open(temp_directory)`.
3. Submit a normal source creation through `Store::submit`.

Observed: open succeeds and `SELECT count(*) FROM schema_migrations` returns `2`; source creation then fails with `ON CONFLICT clause does not match any PRIMARY KEY or UNIQUE constraint`. The migration has marked an unsupported authority schema as current. A pristine baseline migration test cannot detect this.

Required correction: recognize a genuinely empty authority separately from an existing unversioned one; validate expected table/column/key/index properties for the latter before installing the ledger or applying migration 2. Reject unsupported shapes with `CorruptMetadata` and leave the database unchanged. Named-column receipt copying would also avoid relying on an unverified positional layout.

## Reviewed guarantees and verification

Inspected the full tracked Store diff from `d4262e42`, all new `src/jobs/{types,read,mod,controls,execution}.rs`, `src/{migrations,operation_tx}.rs`, both migration SQL files, `tests/jobs.rs`, current `src/lib.rs`, and the implementation report. No geometry, contract-generator or unrelated implementation review was performed. No repository source edits or commits were made; this report is the only repository file written by the reviewer.

Initial review commands/results, before the corrections above:

- `cargo test -p tools-frontend-store`: 14 durability + 12 runtime tests passed, including the actual subprocess admission/claim harness.
- `git diff --check -- crates/tools-frontend-store`: passed for the tracked diff.
- External consumer: three `review_migration_*` reproduction tests passed their assertions of the defective behavior described above. These are reproductions, not claims that the defects are fixed.

Original defect-reproduction files are retained at `C:/Users/jetha/AppData/Local/Temp/runtime-store-review-65f747e6782848fbbd8d753c3c644ee2/{Cargo.toml,tests/review.rs}`. The consumer uses a path dependency on Store and the same pinned rusqlite version. This historical command asserts the defective behavior and is expected to fail against the corrected implementation; use `--test recheck` above for current acceptance:

```powershell
cargo test --manifest-path 'C:/Users/jetha/AppData/Local/Temp/runtime-store-review-65f747e6782848fbbd8d753c3c644ee2/Cargo.toml' --target-dir 'D:/codex-build/atelier-stack/target' review_migration -- --nocapture
```

The reviewed migration files had SHA-256 values `8ba7ea2e98c401a27c25c3a52b6de98a44fd14c47649915c6c9afd73aa51561f` (`src/migrations.rs`) and `39ee6ef0747a607b24b828b91adc76ee54dc824e18298f6e78fd18ccfff10e16` (`0002_runtime.sql`).

Admission and controls use immediate transactions; persisted replay comparison precedes current revision checks. The optional source commit, job, attempt, outbox, event and Accepted receipt roll back together in the supplied fault fixture. Retry preserves the original job intent and creates a new generation, while live lifecycle writes compare attempt lineage and current host epoch. Queued cancellation finishes its outbox without launching. A committed terminal result cannot be replaced, and successful finalization requires a recorded candidate/process identity, matching termination identity, zero exit and an empty process tree. Recovery refuses uncertain cleanup and the old epoch cannot publish current state. The checked u64 additions and big-endian BLOB ordering preserve the unsigned range and roll back on exhaustion in the tested path.

The Store's operation semantic identity remains an adapter-derived value, as in the original source API; comparing a changed recomputed `NewJob` while keeping that identity unchanged is not treated here as a proven wire-level replay defect. The generated adapter must derive identity from all relevant request semantics under the retained descriptor. Store types are internal Rust storage values, not a competing serialization format.

Artifact descriptor authorization, streaming transfers, atomic output-descriptor registration, native worker containment, root OS locking, registry retry policy and window-independent execution are explicitly unfinished integration work. The trusted supervisor supplies termination evidence; these Store tests do not independently verify it. None of those declared boundaries is presented as a completed capability or as an undisclosed defect in this increment.
