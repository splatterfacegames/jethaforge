#!/usr/bin/env bash
# Full parity run on the build box: Slint renders (Xvfb), React renders
# (Chromium), comparison. Renders land in tests/parity/renders/.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
only=("$@")
cd "$repo"
[ -d node_modules ] || npm ci --no-audit --no-fund
(cd "$here" && [ -d node_modules ] || npm install --no-audit --no-fund)
rm -rf "$here/renders"
SLINT_SCALE_FACTOR=1 xvfb-run -a -s "-screen 0 2560x1600x24" \
  cargo run -q --manifest-path "$repo/crates/tools-frontend-slint/Cargo.toml" -p tools-frontend-slint-parity -- --out "$here/renders/slint" ${only:+--only "${only[0]}"}
node "$here/capture.mjs" --out "$here/renders/react" ${only:+--only "${only[0]}"}
node "$here/compare.mjs"
