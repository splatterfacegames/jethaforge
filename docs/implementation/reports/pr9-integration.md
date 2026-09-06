# Docking lifecycle and codec-v2 integration

On 2026-09-07, upstream main `f68b751d96327ab97478fd79aff238c1cdcff7c9` merged [PR #9](https://github.com/jethac/tools-frontend-stack/pull/9). The coordinator preserved that history while combining it with the reviewed codec-v2 commit `412ab46`.

The clean combined candidate tree `b6b0a3a82238b1eeb6e0ca15e6992e92ae654c1c` passes all **91** repository docking, WorkspaceShell and host-session tests, typecheck, and production build. It reused the unchanged dependency installation from the preceding clean codec-v2 export. The earlier independent PR review additionally exercised two external lifecycle probes. These checks qualify the shared source; matching native application adoption remains a separate gate.

Upstream then merged [PR #6](https://github.com/jethac/tools-frontend-stack/pull/6) at `70091e95b13c4bd36273634dee3bc50197255ef7`, adding panel error isolation. The coordinator's clean combined candidate tree `1c5fa92ad18499c281a18046764136644385d2f9` passes **94** docking, panel-boundary, WorkspaceShell and host-session tests, typecheck, and production build. It preserves the separately reviewed PR #6 and PR #9 changes.

The codec and numerical code is unchanged from the clean **319-test Rust workspace** gate recorded in [codec-v2-review.md](codec-v2-review.md). In-progress worker and artifact-store implementations are excluded from this checkpoint. PRs #7–#8 are also excluded pending resolution of the context-menu focus finding in #7.
