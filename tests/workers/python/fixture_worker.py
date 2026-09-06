"""Original, fixed subprocess engines. Arguments are test-only trusted startup config."""
import sys
import time
import os
from pathlib import Path


def trace_stage(stage):
    if os.environ.get('WORKER_FIXTURE_TRACE') == '1':
        print(f'FIXTURE_STAGE {stage} {time.monotonic():.6f}', file=sys.stderr, flush=True)


trace_stage('entry')
if sys.argv[1] == 'delayed_bootstrap':
    time.sleep(4.25)
if sys.argv[1] == 'stderr_bootstrap':
    sys.stderr.write('FIXTURE_BOOTSTRAP_DIAGNOSTIC\n' * 5000)
    sys.stderr.flush()
from support import BINDING, CODEC, EXECUTOR
from tools_frontend_worker import ExecutorRegistration, PayloadBinding, RunnerConfig, WorkerError, WorkerProfile, WorkerRegistry, run
trace_stage('imports_complete')


def engine(context, parameters):
    if MODE in ('wait_cancel', 'request_limit'):
        while not context.cancelled(): time.sleep(.005)
        context.raise_if_cancelled()
    if MODE == 'uncooperative':
        time.sleep(60)
    if MODE == 'exception':
        print('engine log belongs on stderr')
        raise RuntimeError('sensitive huge failure' * 10000)
    if MODE == 'progress':
        for completed in range(500): context.progress('echo', completed=completed, total=500)
    if MODE == 'large_result': return {'nonce': 'x' * 1000}
    if MODE == 'large_progress':
        context.progress('echo', message='x' * 2000)
        time.sleep(.1)
    if MODE == 'blocked_output':
        _, output = context.new_output('fixture.output', 'application/octet-stream')
        class BlockedFile:
            def __init__(self, file): self.file = file
            @property
            def closed(self): return self.file.closed
            def write(self, data): time.sleep(60); return self.file.write(data)
            def close(self): self.file.close()
        output._file = BlockedFile(output._file)
        context.progress('echo', completed=0)
        output.write(b'x')
    if MODE == 'bad_error': raise WorkerError('bad' * 10000)
    if MODE == 'nonfinite': context.progress('echo', fraction=float('nan'))
    if MODE == 'input':
        value = context.input_bytes('artifact', 1024)
        token, output = context.new_output('fixture.output', 'application/octet-stream')
        with output: output.write(value)
    if MODE == 'huge_output':
        token, output = context.new_output('fixture.output', 'application/octet-stream')
        with output: output.write(b'x' * 1025)
    if MODE in ('output_count', 'aggregate_output'):
        for _ in range(2):
            _, output = context.new_output('fixture.output', 'application/octet-stream')
            with output: output.write(b'x' * 600)
    if MODE == 'closed_output':
        _, output = context.new_output('fixture.output', 'application/octet-stream'); output.close(); output.write(b'x')
    if MODE == 'unknown_input': context.input_path('unknown')
    if MODE == 'limited_input': context.input_bytes('artifact', 1)
    if MODE == 'readonly_context': context.fence['job_id'] = 'changed'
    return parameters


MODE = sys.argv[1]
registration = ExecutorRegistration(EXECUTOR, PayloadBinding(BINDING, CODEC), PayloadBinding(BINDING, CODEC), engine,
                                    capabilities=frozenset({'progress', 'cooperative_cancel'}), stages=frozenset({'echo'}))
options = {'handshake_timeout_ms': 100} if MODE == 'short_handshake' else {'max_requests': 4} if MODE == 'request_limit' else {}
config = RunnerConfig(Path(sys.argv[2]), Path(sys.argv[3]), profile=WorkerProfile(heartbeat_interval_ms=100, heartbeat_timeout_ms=600, cancel_grace_ms=150, **options))
registry = WorkerRegistry([registration], config=config)
if MODE == 'gated_rejection':
    import tools_frontend_worker.runner as runner_module
    original_read = runner_module.read_frame
    def gated_read(reader, maximum):
        while not (config.output_directory / 'fixture-release-read').exists():
            time.sleep(.005)
        return original_read(reader, maximum)
    runner_module.read_frame = gated_read
trace_stage('runner_enter')
status = run(registry)
trace_stage('runner_return')
raise SystemExit(status)
