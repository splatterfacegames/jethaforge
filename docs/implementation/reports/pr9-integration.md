# Docking lifecycle and codec-v2 integration

On 2026-09-07, upstream main `f68b751d96327ab97478fd79aff238c1cdcff7c9` merged [PR #9](https://github.com/jethac/tools-frontend-stack/pull/9). The coordinator preserved that history while combining it with the reviewed codec-v2 commit `412ab46`.

The clean combined candidate tree `b6b0a3a82238b1eeb6e0ca15e6992e92ae654c1c` passes all **91** repository docking, WorkspaceShell and host-session tests, typecheck, and production build. It reused the unchanged dependency installation from the preceding clean codec-v2 export. The earlier independent PR review additionally exercised two external lifecycle probes. These checks qualify the shared source; matching native application adoption remains a separate gate.

The codec and numerical code is unchanged from the clean **319-test Rust workspace** gate recorded in [codec-v2-review.md](codec-v2-review.md). In-progress worker and artifact-store implementations are excluded from this checkpoint. PRs #6–#8 are also excluded pending resolution of the context-menu focus finding in #7.
