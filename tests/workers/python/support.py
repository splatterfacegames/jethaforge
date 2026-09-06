"""Independent host-side fixture helpers; all protocol bodies use frozen codecs."""
import hashlib
import os
import queue
import struct
import subprocess
import sys
import threading
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / 'packages/workers/python'), str(ROOT / 'packages/contracts/python')]
from tools_frontend_worker.generated.codec import RuntimeCodec

CODEC = RuntimeCodec()
ENTRY = next(r for r in CODEC.catalog() if r['root'] == 'WorkerPing')
BINDING = {k: ENTRY[k] for k in ('catalog_revision', 'kind', 'descriptor_sha256', 'root')}
EXECUTOR = dict(executor_id='fixture.echo', executor_version='1', bundle_sha256=hashlib.sha256(b'fixture bundle').hexdigest(),
                catalog_revision=ENTRY['catalog_revision'], kind=ENTRY['kind'], input_descriptor=ENTRY['descriptor_sha256'], result_descriptor=ENTRY['descriptor_sha256'])
LIMITS = dict(frame_bytes=1048576, chunk_bytes=4194304, queue_frames=8, heartbeat_interval_ms='100', heartbeat_timeout_ms='600')
FENCE = dict(namespace='sdk-test', job_id='job', attempt_id='attempt', generation='18446744073709551615', controller_epoch='18446744073709551615', launch_id='launch')


def start_value():
    return dict(request_id='start', **FENCE, executor=EXECUTOR, sources=[], artifacts=[], input_tokens=[],
                parameters=CODEC.payload('WorkerPing', {'nonce': 'echo'}),
                budget=dict(wall_time_ms='2000', process_memory_bytes='1048576', scratch_bytes='1048576', output_bytes='1024', output_count=2, max_processes=1))


def hello_value():
    return dict(versions=[1], host_nonce='nonce', executor=EXECUTOR, limits=LIMITS, capabilities=['progress', 'cooperative_cancel'])


def wire(root, value, sequence, session='session', **correlation):
    body = CODEC.encode('WorkerFrame', CODEC.frame(root, value, session, str(sequence), **correlation))
    return struct.pack('<I', len(body)) + body


class Peer:
    def __init__(self, directory, mode='echo'):
        self.root = Path(directory) / uuid.uuid4().hex
        self.root.mkdir()
        self.inputs = self.root / 'inputs'; self.outputs = self.root / 'outputs'
        self.inputs.mkdir(exist_ok=True); self.outputs.mkdir(exist_ok=True)
        env = os.environ | {'WORKER_FIXTURE_TRACE': '1', 'PYTHONPATH': os.pathsep.join([str(ROOT / 'packages/workers/python'), str(ROOT / 'packages/contracts/python')])}
        self.spawned_at = time.monotonic()
        self.process = subprocess.Popen([sys.executable, '-u', str(Path(__file__).with_name('fixture_worker.py')), mode, str(self.inputs), str(self.outputs)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
        self.messages = queue.Queue(); self.sequence = 0; self.received_sequence = 0
        self.bootstrap = threading.Event(); self.stderr_done = threading.Event()
        self.phases = {}; self.stdout_eof = None
        self.stderr_total = 0; self.stderr_tail = bytearray(); self.diagnostic_lock = threading.Lock()
        self.stdout_thread = threading.Thread(target=self._read, daemon=True)
        self.stderr_thread = threading.Thread(target=self._read_stderr, daemon=True)
        self.stdout_thread.start(); self.stderr_thread.start()

    def _read_stderr(self):
        pending = bytearray()
        try:
            while True:
                chunk = self.process.stderr.read1(4096)
                if not chunk: return
                with self.diagnostic_lock:
                    self.stderr_total += len(chunk)
                    self.stderr_tail.extend(chunk)
                    del self.stderr_tail[:-65536]
                pending.extend(chunk)
                while b'\n' in pending:
                    line, _, pending = pending.partition(b'\n')
                    words = line.split()
                    if len(words) == 3 and words[0] == b'FIXTURE_STAGE':
                        stage = words[1].decode('ascii')
                        if stage in ('entry', 'imports_complete', 'runner_enter', 'runner_return'):
                            with self.diagnostic_lock:
                                self.phases[stage] = (float(words[2]) - self.spawned_at, time.monotonic() - self.spawned_at)
                            if stage == 'runner_enter': self.bootstrap.set()
                del pending[:-4096]
        finally:
            self.stderr_done.set(); self.bootstrap.set()

    def diagnostics(self):
        with self.diagnostic_lock:
            return f'pid={self.process.pid} status={self.process.poll()} elapsed={time.monotonic() - self.spawned_at:.3f}s phases={dict(self.phases)} stdout_eof={self.stdout_eof} stderr_bytes={self.stderr_total} stderr_tail={bytes(self.stderr_tail[-4096:])!r}'

    def await_started(self):
        """Separate the bounded 10s fixture bootstrap from protocol deadlines."""
        remaining = max(0, self.spawned_at + 10 - time.monotonic())
        if not self.bootstrap.wait(remaining) or 'runner_enter' not in self.phases:
            raise AssertionError('worker fixture did not enter run within 10s; ' + self.diagnostics())

    def stderr_bytes(self):
        if not self.stderr_done.wait(4):
            raise AssertionError('worker stderr did not reach EOF; ' + self.diagnostics())
        with self.diagnostic_lock:
            return bytes(self.stderr_tail)

    def _read(self):
        try:
            while True:
                prefix = self.process.stdout.read(4)
                if not prefix:
                    self.stdout_eof = time.monotonic() - self.spawned_at
                    self.messages.put(None); return
                if len(prefix) != 4:
                    raise AssertionError('truncated worker output prefix')
                size = struct.unpack('<I', prefix)[0]
                if not 8 <= size <= 1048576:
                    raise AssertionError('invalid worker output length')
                body = self.process.stdout.read(size)
                frame = CODEC.decode('WorkerFrame', body)
                entry = next(r for r in CODEC.catalog() if r['kind'] == frame['kind'] and r['catalog_revision'] == frame['payload_catalog_revision'])
                self.messages.put((entry['root'], CODEC.decode(entry['root'], bytes(frame['payload'])), frame))
        except BaseException as error:
            self.messages.put(error)

    def send(self, root, value, *, sequence=None, session='session', fragment=False, **correlation):
        if sequence is None:
            self.sequence += 1; sequence = self.sequence
        data = wire(root, value, sequence, session, **correlation)
        self.raw(data, fragment)

    def raw(self, data, fragment=False):
        if fragment:
            for byte in data:
                self.process.stdin.write(bytes([byte])); self.process.stdin.flush()
        else:
            self.process.stdin.write(data); self.process.stdin.flush()

    def read(self, timeout=4):
        try:
            item = self.messages.get(timeout=timeout)
        except queue.Empty as error:
            error.add_note(self.diagnostics())
            raise
        if isinstance(item, BaseException):
            raise item
        if item is not None:
            assert item[2]['session_id'] == 'session'
            assert int(item[2]['sequence']) > self.received_sequence
            self.received_sequence = int(item[2]['sequence'])
        return item

    def hello(self, value=None, fragment=False):
        self.send('WorkerHello', value or hello_value(), request_id='hello', fragment=fragment)
        ready = self.read(15)
        assert ready is not None and ready[0] == 'WorkerReady', ready
        assert ready[2]['reply_to'] == 'hello'
        CODEC.validate_ready(value or hello_value(), ready[1])
        return ready

    def start(self, value=None):
        self.send('WorkerStart', value or start_value(), request_id='start')

    def terminal(self, timeout=4, heartbeat=False):
        deadline = time.monotonic() + timeout; progress = []
        while time.monotonic() < deadline:
            try:
                item = self.read(min(.1, max(.01, deadline - time.monotonic())) if heartbeat else max(.01, deadline - time.monotonic()))
            except queue.Empty:
                if not heartbeat: raise
                self.send('WorkerPing', {'nonce': 'heartbeat-' + str(self.sequence), 'fence': FENCE}, request_id='heartbeat-' + str(self.sequence))
                continue
            if item is None:
                raise AssertionError('worker exited without terminal')
            if item[0] in ('WorkerCompleted', 'WorkerFailed', 'WorkerCancelled'):
                assert item[2]['reply_to'] == 'start'
                assert item[1]['fence'] == FENCE
                return item, progress
            if item[0] == 'WorkerProgress': progress.append(item)
        raise AssertionError('terminal deadline exceeded')

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(timeout=4)
        self.stdout_thread.join(timeout=4); self.stderr_thread.join(timeout=4)
        for stream in (self.process.stdin, self.process.stdout, self.process.stderr):
            stream.close()
