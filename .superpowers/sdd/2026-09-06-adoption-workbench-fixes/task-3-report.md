# Task 3 integration report

Date: 2026-09-07 (Asia/Tokyo)
Worktree: `D:\gameqa-frontend-retarget-worktrees\shared-adoption-fixes`
Branch: `feat/adoption-workbench-fixes`

## Integration

The starting worktree was clean at `68d35d2d3b59903a686c61d57984ed9b0fad4e07`.
Both requested source integrations were normal clean merges; no conflict side
was discarded:

- `git merge --no-edit 3a753b9ba34cabd5269117e03ded2e4a4b7df90a` produced
  `edd0e746956316bf45f69164275d4c744eb5e4cc`.
- `git merge --no-edit 17f3418f9ff470a32ffaa6485148b3deb30a8fc9` produced
  `b60c085fa4be66ba4cd9040f8e65527d51e247b1`.

The final commit has parents `edd0e746956316bf45f69164275d4c744eb5e4cc`
(reviewed Task2) and `17f3418f9ff470a32ffaa6485148b3deb30a8fc9` (frozen
current main). The reviewed Task2 commits `916525fcfaafb8558460181efbdb6e2f354e41e0`,
`2c56b68c38eeeaa58afb09165246468eda54209b`, and `3a753b9ba34cabd5269117e03ded2e4a4b7df90a`,
and upstream `f4c8c0a52cdeb11e272c72ccc8b4cdfbe2c0010d` are all ancestors of
the final head.

## Verification

The first attempted UI command was rejected before test collection because
Vitest 5 does not support `--minWorkers`:

```text
npx vitest run packages/ui/src --maxWorkers=1 --minWorkers=1
CACError: Unknown option `--minWorkers`
```

The actual one-worker UI gate used the supported flags:

```text
npx vitest run packages/ui/src --maxWorkers=1 --fileParallelism=false
Test Files  11 passed (11)
Tests       131 passed (131)
Duration    96.66s
```

The required package checks were run once on the integrated tree:

```text
npm run typecheck
> tsc --noEmit
exit code 0

npm run build
vite v8.2.2 building client environment for production...
✓ 98 modules transformed.
✓ built in 683ms
exit code 0
```

The host cross-language fixture was cold, so the referenced example was
prebuilt in the ignored D: worktree target:

```text
$env:CARGO_TARGET_DIR = 'D:\gameqa-frontend-retarget-worktrees\shared-adoption-fixes\target'
cargo build --quiet -p tools-frontend-host-tauri --example host_codec_roundtrip
exit code 0
```

The root JavaScript suite then ran once with one worker and the explicit D:
Cargo target. It passed the host TS/Rust/TS conformance test:

```text
CARGO_TARGET_DIR=D:\gameqa-frontend-retarget-worktrees\shared-adoption-fixes\target npm test -- --maxWorkers=1 --fileParallelism=false
Test Files  23 passed (23)
Tests       202 passed | 1 skipped (203)
Duration    63.98s
exit code 0
```

The skipped test is the opt-in runtime matrix test, guarded by
`RUNTIME_MATRIX_DIR`; no matrix directory was supplied. This is not a claim
of native, full Rust, CI, or consumer-runtime coverage.

## Public API and behavior audit

- Built UI declarations export `DockCommand` and `DockCommandResult` from the
  public `ui` entrypoint; `DockWorkspaceProps` contains command/result props,
  `WorkspaceShellProps` forwards them, and `DockingRegistration` contains
  `reportUnknownPanels?: boolean`.
- `ModalProps` retains standard `aria-label`/`aria-labelledby` props, with the
  documented nonblank precedence and `Dialog` fallback. `SettingsScreen` and
  `WorkspaceShell` retain the `defaultPrevented`, IME, and legacy keyCode 229
  Escape guards.
- Built contracts declarations retain configurable `DecodeLimits` on
  `createCodec`, `createCodecV1`, and the common codec exports. The upstream
  Rust contracts crate continues to export `DecodeLimits`/`DecodeBudget` from
  its public root.
- The combined diff contains the reviewed shared UI changes and frozen main's
  existing shared geometry/contracts/runtime adoption. No new GameQA route,
  domain implementation, copied app UI, credential, release, deployment, or
  native-bridge implementation was added by this integration.

## Lockfile and worktree status

No dependency installation was needed; the existing installed dependencies
matched the committed lock. Relative to the pre-main feature base, the only
lockfile change is frozen main's 11-line `@tools-frontend/runtime-contracts`
workspace entry (and its matching package metadata); Task1/Task2 introduced no
lock edits. `git diff --check` is clean. Build output and the Rust target are
ignored; no tracked generated output was changed.

## Concerns and publication status

- No merge conflicts or source blockers occurred.
- Native runtime packaging, consumer installation, and full Rust integration
  remain unproved and are intentionally deferred to their owning tasks.
- No remote push, pull request, release, deployment, or branch modification
  was performed. The controller's Sol whole-change review must run before
  publication.
