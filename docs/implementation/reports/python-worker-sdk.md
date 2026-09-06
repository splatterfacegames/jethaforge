# Python worker SDK

Implemented the Python-only portion of Task 4 in the approved shared worker runtime plan. The SDK serves one trusted, statically registered engine attempt over actual binary stdin/stdout pipes. Full Task 4 and Task 5 remain open: this packet contains no Rust supervisor, Windows containment, Store integration, bundle assembly, authoritative artifact publication, or UI behavior.

## Public API and ownership

Import from `tools_frontend_worker`:

- `PayloadBinding(registration, codec)` pins the complete four-field catalog tuple: `catalog_revision`, `kind`, `descriptor_sha256`, `root`. The supplied codec implements `encode_json`/`decode_json` and exposes generated descriptor metadata. The names describe the generated Python projection API; protocol bytes are FlatBuffers, never JSON.
- `ExecutorRegistration(binding, parameters, result, execute, capabilities=frozenset(), stages=frozenset(), dependencies=())` binds the exact generated ExecutorBinding to both complete payload tuples. `execute(context, decoded_parameters)` returns a domain value for the registered result codec. Dependencies are explicit generated WorkerDependency records. Registrations copy and freeze their binding, capabilities, stages and dependencies.
- `WorkerProfile(...)` supplies trusted ceilings. `RunnerConfig(input_directory, output_directory, profile=WorkerProfile())` requires existing, distinct private directories; it rejects links/reparse points and overlapping roots.
- `WorkerRegistry(registrations, config=config)` validates descriptor metadata, including builtin payloads, and rejects duplicate executor identities or conflicting codecs for the same payload tuple.
- `run(registry, *, stdin=None, stdout=None, stderr=None) -> int` uses process streams by default. A process entrypoint must use `raise SystemExit(run(registry))`. Explicit streams support integration tests; callers must not concurrently consume them.

Host-side startup configuration supplies paths, concrete executor bindings, callbacks and codecs. A WorkerStart cannot choose a module, command, executable, environment or filesystem path. Existing generated runtime contracts and the existing shared Python contracts package are the only non-stdlib dependencies; no manifests or dependency versions changed.

## Wire and session conventions

The only framing is `u32 little-endian length || FlatBuffer WorkerFrame`. `read_frame`/`write_frame` bound transport lengths and handle fragmented reads and partial writes. The session uses the frozen generated facade before dispatch, including TFW1 identifier, physical scalar, nested descriptor and aggregate decode-budget validation. Minimum body size is 8 bytes; the hard maximum is 1,048,576 bytes. Invalid lengths fail before a body read; EOF inside a prefix/body is `WORKER_TRUNCATED_FRAME`.

The first frame must be WorkerHello. Ready echoes the host nonce and exact trusted executor, selects protocol 1, and advertises only the intersection of offered and registered capabilities. Frame/chunk/queue limits may decrease. Offered heartbeat values must fit trusted policy and are echoed exactly; the interval must be shorter than the timeout. The reader waits for negotiation before allocating subsequent bodies against the selected frame limit.

All subsequent frames bind to the same session. Sender sequences must strictly increase; gaps are allowed. Request IDs and heartbeat nonces cannot repeat, with a bounded maximum of 16,384 requests per process by default. A process accepts one Start, and checks its complete executor/input tuple and all budget ceilings before dispatch. Namespace/job/attempt/generation/controller epoch/launch bindings remain exact, including u64 maximum values.

The host initiates Ping; the SDK echoes a Pong with its request ID, nonce and exact active fence. Before Start, the fence must be absent. Unsolicited Pong/reply kinds never refresh liveness. The default heartbeat interval is 2 seconds and timeout is 10 seconds. The SDK's Ready timer begins inside `run`; the future host supervisor must enforce its launch-to-Ready deadline, including Python import/startup time.

All WorkerCompleted, WorkerFailed and WorkerCancelled observations reply to the original Start request ID. Cancel is a cooperative signal with no separate acknowledgment root. A duplicate or stale Cancel is rejected. A cancellation processed in the current iteration takes precedence over an available engine result. The loop checks results after each input message so continuous valid control traffic cannot starve completion. Before a valid Start supplies a fence, errors use a bounded stable stderr code and nonzero exit; no fence is fabricated.

There are at most eight queued incoming and outgoing control frames, with lower negotiated capacities supported. Progress uses one coalescing slot and is flushed at most every 200 ms. Terminal delivery clears pending advisory progress and supersedes queued Pongs after Ready has been flushed. Progress and terminal envelopes are checked against the negotiated frame size before any prefix is written. An oversized result produces `WORKER_RESULT_LIMIT`; oversized progress produces `WORKER_PROGRESS_LIMIT` while leaving the writer available for a bounded failure. A terminal is enqueued at most once, and a blocked/broken output pipe returns a transport failure instead of reporting successful delivery.

## Engine context and limitations

`WorkerContext` exposes:

- `input_bytes(artifact_id, maximum_bytes)` and `input_path(artifact_id)` for exact declared grants. Input artifact IDs and tokens must correspond one-to-one, use the attempt namespace, and have unique flat tokens. The SDK rejects nonregular/reparse/hard-linked inputs, verifies byte count and SHA-256, and checks the actual read handle against pinned file identity and modification time. It provides no arbitrary-path convenience. `input_path` is for libraries requiring a filename; filesystem permissions and immutable private staging remain host responsibilities.
- `new_output(kind, media_type)` returns a random flat token and sequential binary writer. The context reserves the aggregate byte budget before each write and enforces output count and the lower of admitted output/scratch byte ceilings. Writers support `write`, `flush`, `close` and context-manager use; they expose no seek/truncate/path API. Declarations are private candidate outputs, with no authoritative hash/size claims. Failure/cancellation declarations are marked partial.
- `progress(stage_id, completed=None, total=None, *, fraction=None, message=None)` permits only registered stages. Counts are exact Python integers projected as canonical u64 strings, including zero; fractions must be finite. Progress is sent only when negotiated.
- `cancelled()` and `raise_if_cancelled()` for cooperative checks. Source pins and the public attempt fence are immutable context values.

Callbacks execute on a daemon engine thread while bounded reader/writer threads and the session loop handle transport. Callback exceptions produce generated failure observations with stable bounded codes, without serializing arbitrary exception text or tracebacks. Ordinary Python stdout logging is redirected to stderr. The host still owns concurrent stderr draining and its ring/artifact limits.

Default ceilings are 15-minute wall time, 2 GiB process memory, 1 GiB scratch, 512 MiB outputs, 256 output files, eight processes, and 256 MiB per staged input. The SDK rejects larger admitted budgets, charges its own output streams, and observes wall time and cancellation deadlines. It does **not** measure or enforce process-tree memory/count, arbitrary engine scratch I/O, native code holding the GIL, or descendant lifetimes. Those capabilities need the Rust/native host.

The default cooperative-cancel grace is 2 seconds. An ignored cancel can yield `WORKER_CANCEL_LIMIT`; this does not assert that the engine or descendants stopped. Engine-thread cleanup closes normal output handles. Failure sealing never waits for a context lock or disk I/O: a blocked write can remain pending while the SDK emits a bounded failure without declaring busy outputs. Host containment and subsequent handle-based file verification remain necessary. The SDK is a trusted-engine API boundary, not a hostile-code sandbox.

## Verification

Initial Windows / Python 3.11 subprocess and unit gate (historical):

```text
python -m unittest discover -s tests/workers/python -p test_*.py -v
Ran 41 tests in 44.393s
OK
```

An independent reviewer reran the same frozen-source SDK gate: 41 tests passed in 28.080s, exit 0. The unchanged runtime facade's `python schemas/runtime/tests/test_contracts.py` also passed all 8 tests in 2.631s. `git diff --check` passed; generated runtime and generic Python contract paths had no diff.

### Subsequent root verification failure

Root's later independent full gate exited 1 after 144.959s. All four subcases of `test_raw_malformed_and_truncated_subprocess_frames` timed out in `Peer.read` after four seconds while waiting for stdout EOF; the inputs were `ffffffff`, `01`, `0c000000626164`, and `080000006e6f746672616d65`. Other test methods passed. Concurrent frontend/geometry gates were present, but that failed run had no phase or stderr capture, so its precise blocked phase cannot be asserted retrospectively. Earlier green runs above are historical evidence, not a substitute for clearing this failure.

The investigation measured fixture startup/imports, entry to `run`, rejection, process exit and stdout EOF separately using `tests/workers/python/probe_lifetime.py`. The first probe rejected all four inputs with the expected stable code and exit 2: spawn-to-run was 0.55–1.28s, run-to-return was 0–16ms, and exit/EOF followed within 47–109ms. A subsequent **natural, no-delay** run reproduced the original timeout boundary for `0c000000626164`:

| Phase | Seconds after process creation |
| --- | ---: |
| Parent closed stdin after sending malformed bytes | 0.078 |
| Fixture entry | 0.531 |
| Imports completed | 3.813 |
| SDK `run` entered | 4.110 |
| `WORKER_TRUNCATED_FRAME` and `run` return | 4.141 |
| Empty stdout reached EOF | 4.266 |
| Process exit, status 2 | 4.328 |

The old four-second `Peer.read` deadline expired at 4.078s, before `run` entered. The SDK spent 31ms rejecting the frame, followed by 125ms to stdout EOF. This establishes a real harness timing defect rather than an inferred SDK framing/exit hang. All four malformed paths were also observed to return their expected error and empty stdout. The historical root run lacks its own phase trace, so these measurements demonstrate the failure mechanism without inventing its missing timestamps.

Controlled regression fixtures independently reproduced two harness failures before repair: a 4.25s pre-import delay exceeded the old timeout, and a 140,000-byte bootstrap diagnostic burst blocked the undrained stderr pipe. The second case is an additional harness defect, not a claim that the historical failure produced that diagnostic burst.

The harness now concurrently drains stderr into a 64 KiB tail with an exact total byte count, retains phase timestamps, and includes process status/phase/EOF/stderr diagnostics on timeouts. Every pre-Ready rejection test waits for a test-only `runner_enter` marker with a bounded ten-second bootstrap allowance. Malformed/request bytes are still sent and stdin is closed before bootstrap in the original four cases. The four-second **post-start** rejection deadline remains unchanged; a gated-reader subprocess explicitly proves a stalled reader still times out at that boundary. A separate bootstrap allowance does not suppress SDK protocol deadlines or alter the wire. Only test helpers, fixed fixtures, the diagnostic utility and this report changed; SDK implementation files remain unchanged.

After repair, the full suite passed 44 tests in 33.748s, exit 0, including the three new bootstrap/backpressure/deadline regressions. Review additionally identified the same pre-bootstrap assumption in the misbound-Hello and Start-before-Hello tests; both now use the same barrier. Their targeted reruns after that final test-only adjustment passed in 0.367s and 0.696s respectively. The final `git diff --check` exited 0.

The coordinator then reran the complete final suite after both final test adjustments: **44 tests passed in 36.680s, exit 0**. The package now exposes `/workers/python` for discovering the SDK entrypoint; `/contracts/python` supplies its generated common-codec dependency. Both exported paths resolve to existing files.

The fixtures are original fixed Python callbacks in `tests/workers/python/fixture_worker.py`; the host helper independently constructs and decodes generated frames over real `subprocess.Popen` pipes. Coverage includes fragmented/consecutive/partial framing, oversized/truncated/malformed bodies, wire NaN and both infinities, descriptor/session/fence/correlation mismatches, replay and sequence gaps, negotiation, heartbeat/Ready/wall/cancel deadlines, ignored cancellation, blocked output writes, queue/request limits, progress coalescing and negotiated-size overflow, candidate output bytes/count/partial declarations, exact input hashes/grants, hard links, input-handle replacement, immutable context values, and callback failures. A deterministic continuously-ready receive queue additionally proves result fairness under valid control traffic.

Tests first failed for the absent SDK. Independent review then identified five defects; each received a reproducing regression before its fix: actual-read handle identity, builtin codec metadata validation, negotiated progress sizing, result fairness, and nonblocking failure sealing. The reviewer reread all five fixes and found no remaining concrete blocker in this SDK scope. Generated schemas/bindings were neither edited nor regenerated.

Completed frames and exit status zero mean a candidate was transmitted. Only the future host can verify process-tree termination, recompute artifact content, validate the domain result and commit authoritative success. This report does not close the full process-supervisor or durable-worker tasks.
