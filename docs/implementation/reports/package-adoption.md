# Garment-kernel package integration checkpoint

6 September 2026. Coordinator verification in the shared feature worktree. This records an installed tarball check before the final runtime-codec review repairs and Git publication; it is not a release announcement.

`npm test` passed 116 tests with one explicitly skipped portability-fixture test. `npm run typecheck` and `npm run build` passed. The dedicated runtime contract gate generates fresh cross-language fixtures separately; its current review is recorded in [runtime-contracts-review.md](runtime-contracts-review.md).

The root package now builds and exports `runtime-contracts`, including declarations, and packages its Python facade and metadata. Document decoder source, bootstrap and pinned runtime manifest have explicit resource exports. Nested `.npmignore` files exclude Python bytecode caches from the existing broad schema/generator/contract resource directories.

The coordinator ran `npm pack --ignore-scripts` after the build, then installed the actual tarball in a separate consumer directory with React/React DOM 19.2.8. This consumer is outside both source worktrees and has no local link to either one. The checked archive contained 299 files and 2,703,806 unpacked bytes; subsequent report additions and repair builds will change those packaging totals.

Installed-package checks passed:

- Import all six JavaScript entrypoints: UI, viewports, contracts, runtime contracts, client and host.
- Resolve every concrete package export and verify every JavaScript, declaration, stylesheet and Python/metadata target exists.
- Encode a nested WorkerPing frame in JavaScript with the maximum u64 sequence as an exact decimal string, round-trip it and decode it in the installed Python facade.
- Import document modules, decode an original transparent PNG, inspect/extract/render an original PDF, and verify the pinned OCR runtime inventory through the installed module.
- Compare a SHA-256 inventory of the entire installed library before and after Python checks; resources remained unchanged. Python bytecode writing was disabled for the check.

The isolated consumer, exact smoke scripts and archive remain at `D:/codex-build/shared-package-adoption-20260906`. Commands, from that parent directory, were:

```powershell
npm install --prefix consumer --ignore-scripts --no-audit --no-fund ./jethac-tools-frontend-stack-0.1.0.tgz react@19.2.8 react-dom@19.2.8
# Working directory: consumer
node smoke.mjs
python smoke.py
```

This gate establishes packaged file closure and a small real consumer path. It does not establish a complete Python runtime bundle, worker supervision, the pending wire-validation repairs or an immutable Git dependency install. Final publication must rebuild/repack after those repairs, rerun affected gates, and restore matching npm/Cargo Git pins in Atelier with its temporary path patches removed.

## Final repaired-source gate

The subsequent coordinator gate passed **188 Rust tests** across the entire shared workspace: 10 contracts, 91 geometry, nine native window registry, 41 mesh, six runtime contracts and 31 Store tests. `npm test` passed **117 tests**, with one portability-fixture test skipped by the ordinary suite; typecheck and production build passed. Independent runtime review separately ran the required fresh **22-root × three encoders × three decoders** matrix, eight Python/eight TypeScript/six Rust runtime tests and 13 adversarial wire buffers. Both identified wire-validation defects are closed in its report. Point classification is independently reviewed with its 11 owned tests and 245 analytical/adversarial calls.

After those repairs, the coordinator rebuilt and packed again, then installed the new tarball into a second isolated consumer at `D:/codex-build/shared-package-release-20260906/consumer`. The complete `node smoke.mjs` and `python smoke.py` checks above passed again, with installed-resource hashes unchanged and no compiled Python caches in the archive. This archive contained 317 entries, 729,331 packed bytes and 3,814,143 unpacked bytes; final review/report files can alter documentation totals without changing the tested code.

The reviewed shared code is ready for its Git checkpoint. Atelier's immutable Git-installed dependency gate follows publication; its in-progress feature modules and new production authoring catalog have separate acceptance requirements.
