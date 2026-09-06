# Packaged Python worker adoption check

The extracted npm package passed an independent live Python worker adoption check on 2026-09-07. The host and callback scripts were outside the package and source checkout. SDK/contract imports came exclusively from the extracted package, and all package file hashes remained unchanged.

## Exact package and environment

- Root-provided staged tree: `1f54e6c7085179eadc5e95bfa0c2d3163b9e8321`.
- Clean export: `D:/codex-build/shared-sdk-checkpoint-20260907`.
- Tarball: `artifacts/jethac-tools-frontend-stack-0.1.0.tgz`, SHA-256 `27d86ba5f5445769c7a6fba8fad412d2a38315f020ef2d37921ffe18454af4d3`.
- Extracted package: `D:/codex-build/shared-sdk-checkpoint-20260907/consumer/package`.
- Interpreter: `C:/Program Files/Python311/python.exe`, CPython 3.11.9, Windows AMD64.
- Host and worker ran with `-I -B` and `PYTHONDONTWRITEBYTECODE=1`. Neither user-site discovery nor checkout paths were enabled.

The initial strict isolated import failed with `ModuleNotFoundError: flatbuffers`: the existing Python dependency is installed in the user site, which `-I` excludes. The successful probe explicitly loaded only that dependency's verified package initializer through `importlib`, without adding the user-site directory to `sys.path`. It used Python `flatbuffers` 25.12.19 at `C:/Users/jetha/AppData/Roaming/Python/Python311/site-packages/flatbuffers/__init__.py`.

This package supplies SDK code and generated resources. It is not a self-contained Python runtime; npm's JavaScript `flatbuffers` dependency does not install Python `flatbuffers`. No dependency was installed, downloaded or changed during the check.

## Consumer resolution and generated resources

Node package self-reference resolution inside the extracted package produced:

| Export | Extracted target |
| --- | --- |
| `@jethac/tools-frontend-stack/workers/python` | `packages/workers/python/tools_frontend_worker/__init__.py` |
| `@jethac/tools-frontend-stack/contracts/python` | `packages/contracts/python/tools_frontend_contracts/__init__.py` |

Python `__file__` values matched those targets. All loaded SDK, contract and generated `ToolsFrontend` modules were checked to remain beneath the extracted package: 24 modules in the host and 22 in the worker. The probe did not import the source tests or their support helpers. Independent read-only resource review found all 36 runtime metadata object modules and eight common metadata object modules, plus the required metadata resources.

The packaged runtime catalog contained all 22 roots. The facade metadata exactly matched `schemas/runtime/generated/projection.json`, and each catalog descriptor digest matched a packaged BFBS resource:

| Resource | SHA-256 |
| --- | --- |
| `schemas/runtime/generated/artifacts/artifacts.bfbs` | `7ffa23cedb2078c84e96ef96bfe4cd3411e693b91714c57a43351877085bf6e3` |
| `schemas/runtime/generated/jobs/jobs.bfbs` | `ae52562222d2db48f7b0bcad8c2253444f678781d7d2164d5738b69c66318a21` |
| `schemas/runtime/generated/worker/worker.bfbs` | `79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb` |

## Actual subprocess exchange

An independent external host launched an external callback script through real stdin/stdout pipes. Both used the packaged generated facade for body serialization; the host separately implemented the u32 little-endian stream prefix. No JSON was sent on the worker control stream. JSON evidence below is an external test report only.

Ready arrived in 1.703 seconds, within the probe's ten-second launch-to-Ready deadline. Its nonce/executor/limits matched Hello, and its capabilities excluded the offered but unregistered `kill_process_tree` claim. A single Start pinned an actual staged input hash/token, the exact executor/input/result tuple, and all six fence fields. Generation and controller epoch were both `18446744073709551615`.

The callback exercised `input_path`, bounded `input_bytes`, two charged output writes through `new_output`, and structured progress before returning a typed result. It reversed the input bytes and appended `:packed`. The host independently read and hashed the candidate file, verified the original input remained unchanged, and checked that the output was a single regular private file with a generated flat token and `partial=false`.

| Received root | Sender sequence | Correlation |
| --- | ---: | --- |
| WorkerReady | 1 | `reply_to=hello-packed-1` |
| WorkerPong | 2 | `reply_to=ping-packed-1`; exact nonce and active fence |
| WorkerProgress | 3 | Event; exact fence, stage `copy`, completed `0` |
| WorkerProgress | 4 | Event; exact fence and final progress |
| WorkerCompleted | 5 | `reply_to=start-packed-1`; exact fence and result tuple |

The worker exited 0 and stdout reached clean EOF after the single terminal frame. The candidate output was 59 bytes, SHA-256 `0af39dd64ee523f865d1fa24b42be3c07c9ee4828639d70e2dec308094da9628`; the typed result contained that same independently recomputed digest. Input SHA-256 was `573d36ff87edaa77562e3f87f5b1a3e214ad9dd17e8aa4575f72ee58a985b90e`.

## Reproduction and immutability evidence

The external probe is `D:/codex-build/shared-sdk-checkpoint-20260907/python-worker-package-probe.py`, SHA-256 `88adcfae861bd3838169111fdb0431075f2a5bc34fdf77f90f15aa33dfbfbe42`. Run it with:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'
python -I -B D:/codex-build/shared-sdk-checkpoint-20260907/python-worker-package-probe.py D:/codex-build/shared-sdk-checkpoint-20260907/consumer/package C:/Users/jetha/AppData/Roaming/Python/Python311/site-packages/flatbuffers/__init__.py
```

The successful command exited 0. Evidence lives outside the package under `python-worker-package-evidence/`: `package-before.json`, `package-after.json`, and `result.json`. The result file SHA-256 is `979f01db0eeb7740cb2d4c010951f05cf924703072af062c5bdbc72c32d94726`.

All 344 package files had identical before/after SHA-256 mappings, including the snapshot taken before the initial isolated import failure. Both mapping digests were `cdf2e01bcdbce7adcd7d0321c7553b98c9d9a35c9b3e0992d578c15a568035db` (the probe hashes sorted `relative_path + NUL + file_sha256 + newline` records). No bytecode, generated resources or other files were written into the package. No production file or existing SDK report changed, and the full 44-test source gate was not rerun for this bounded package check.

This validates packaged import/resource resolution and one live SDK attempt. Completion remains a transmitted candidate observation; native containment, process-tree termination, durable publication and authoritative job success remain host responsibilities.
