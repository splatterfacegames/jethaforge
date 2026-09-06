"""A single-attempt worker endpoint for trusted, statically registered engines.

All stdout protocol bodies go through the frozen FlatBuffers runtime facade.
Completion is a candidate observation: only the host can verify outputs, process
termination and durable success. Python deadlines are cooperative observations;
native code holding the GIL and descendant processes require host containment.
"""
import contextlib
import copy
from collections import deque
from dataclasses import dataclass, field
import queue
import re
import sys
import threading
import time
from types import MappingProxyType

from .context import WorkerCancelled, WorkerContext, trusted_directory
from .framing import MAX_FRAME_BYTES, WorkerError, read_frame, write_frame
from .generated.codec import RuntimeCodec, identity, key

_BINDING_KEYS = ('catalog_revision', 'kind', 'descriptor_sha256', 'root')
_FENCE_KEYS = ('namespace', 'job_id', 'attempt_id', 'generation', 'controller_epoch', 'launch_id')


def _bounded_integer(value, minimum, maximum):
    if type(value) is not int or not minimum <= value <= maximum:
        raise WorkerError('WORKER_CONFIGURATION_INVALID')


@dataclass(frozen=True)
class WorkerProfile:
    """Trusted maximum policy. Lower limits are allowed; hard ceilings remain."""
    frame_bytes: int = MAX_FRAME_BYTES
    chunk_bytes: int = 4_194_304
    queue_frames: int = 8
    heartbeat_interval_ms: int = 2_000
    heartbeat_timeout_ms: int = 10_000
    handshake_timeout_ms: int = 10_000
    cancel_grace_ms: int = 2_000
    write_timeout_ms: int = 1_000
    wall_time_ms: int = 900_000
    process_memory_bytes: int = 2_147_483_648
    scratch_bytes: int = 1_073_741_824
    output_bytes: int = 536_870_912
    output_count: int = 256
    max_processes: int = 8
    input_bytes: int = 268_435_456
    max_requests: int = 16_384

    def __post_init__(self):
        maxima = dict(frame_bytes=MAX_FRAME_BYTES, chunk_bytes=4_194_304, queue_frames=8,
                      heartbeat_interval_ms=2_000, heartbeat_timeout_ms=10_000,
                      handshake_timeout_ms=10_000, cancel_grace_ms=2_000, write_timeout_ms=10_000,
                      wall_time_ms=900_000, process_memory_bytes=2_147_483_648,
                      scratch_bytes=1_073_741_824, output_bytes=536_870_912,
                      output_count=256, max_processes=8, input_bytes=268_435_456, max_requests=16_384)
        for name, maximum in maxima.items():
            _bounded_integer(getattr(self, name), 8 if name == 'frame_bytes' else 1, maximum)
        if self.heartbeat_interval_ms >= self.heartbeat_timeout_ms:
            raise WorkerError('WORKER_CONFIGURATION_INVALID')


@dataclass(frozen=True)
class RunnerConfig:
    input_directory: object
    output_directory: object
    profile: WorkerProfile = field(default_factory=WorkerProfile)

    def __post_init__(self):
        if not isinstance(self.profile, WorkerProfile):
            raise WorkerError('WORKER_CONFIGURATION_INVALID')
        inputs = trusted_directory(self.input_directory)
        outputs = trusted_directory(self.output_directory)
        if inputs == outputs or inputs in outputs.parents or outputs in inputs.parents:
            raise WorkerError('WORKER_DIRECTORY_INVALID')
        object.__setattr__(self, 'input_directory', inputs)
        object.__setattr__(self, 'output_directory', outputs)


@dataclass(frozen=True)
class PayloadBinding:
    """Complete immutable catalog tuple plus a trusted generated domain codec."""
    registration: object
    codec: object

    def __post_init__(self):
        if not isinstance(self.registration, dict) or set(self.registration) != set(_BINDING_KEYS):
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        registration = copy.deepcopy(self.registration)
        if not all(isinstance(v, str) and v for v in registration.values()):
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        if not callable(getattr(self.codec, 'encode_json', None)) or not callable(getattr(self.codec, 'decode_json', None)):
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        object.__setattr__(self, 'registration', MappingProxyType(registration))

    def encode(self, value):
        data = self.codec.encode_json(self.registration['root'], value)
        if len(data) > MAX_FRAME_BYTES:
            raise WorkerError('WORKER_RESULT_LIMIT')
        return dict(self.registration) | {'bytes': list(data)}

    def decode(self, payload):
        if key(payload) != key(self.registration):
            raise WorkerError('WORKER_PAYLOAD_MISMATCH')
        return self.codec.decode_json(self.registration['root'], bytes(payload['bytes']))


@dataclass(frozen=True)
class ExecutorRegistration:
    binding: object
    parameters: PayloadBinding
    result: PayloadBinding
    execute: object
    capabilities: frozenset = frozenset()
    stages: frozenset = frozenset()
    dependencies: tuple = ()

    def __post_init__(self):
        codec = RuntimeCodec()
        binding = codec.decode('ExecutorBinding', codec.encode('ExecutorBinding', dict(self.binding)))
        if not callable(self.execute) or not isinstance(self.parameters, PayloadBinding) or not isinstance(self.result, PayloadBinding):
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        parameters = self.parameters.registration
        if (binding['catalog_revision'], binding['kind'], binding['input_descriptor']) != (parameters['catalog_revision'], parameters['kind'], parameters['descriptor_sha256']) or binding['result_descriptor'] != self.result.registration['descriptor_sha256']:
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        capabilities = frozenset(self.capabilities); stages = frozenset(self.stages)
        if any(not isinstance(v, str) or not v or len(v.encode('utf-8')) > 1024 for v in (*capabilities, *stages)):
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        dependencies = tuple(MappingProxyType(codec.decode('WorkerDependency', codec.encode('WorkerDependency', dict(v)))) for v in self.dependencies)
        object.__setattr__(self, 'binding', MappingProxyType(binding))
        object.__setattr__(self, 'capabilities', capabilities)
        object.__setattr__(self, 'stages', stages)
        object.__setattr__(self, 'dependencies', dependencies)


class WorkerRegistry:
    """Trusted startup registry; no dynamic imports, commands, or wire paths."""
    def __init__(self, registrations, *, config):
        if not isinstance(config, RunnerConfig):
            raise WorkerError('WORKER_CONFIGURATION_INVALID')
        self.config = config
        self.codec = RuntimeCodec()
        self.registrations = tuple(registrations)
        if not self.registrations or len(self.registrations) > 256:
            raise WorkerError('WORKER_REGISTRATION_INVALID')
        self._executors = {}
        payloads = {}
        for registration in self.registrations:
            if not isinstance(registration, ExecutorRegistration):
                raise WorkerError('WORKER_REGISTRATION_INVALID')
            identity = tuple(sorted(registration.binding.items()))
            if identity in self._executors:
                raise WorkerError('WORKER_REGISTRATION_INVALID')
            self._executors[identity] = registration
            for payload in (registration.parameters, registration.result):
                identity = key(payload.registration)
                metadata = getattr(payload.codec, 'metadata', None)
                metadata_matches = isinstance(metadata, dict) and payload.registration['root'] in metadata.get('objects', {})
                if isinstance(payload.codec, RuntimeCodec):
                    metadata_matches = metadata_matches and key(payload.codec.registrations.get(payload.registration['root'], {})) == identity
                else:
                    metadata_matches = metadata_matches and metadata.get('descriptor_sha256') == payload.registration['descriptor_sha256']
                if not metadata_matches:
                    raise WorkerError('WORKER_REGISTRATION_INVALID')
                if identity in payloads and payloads[identity] is not payload.codec:
                    raise WorkerError('WORKER_REGISTRATION_INVALID')
                payloads[identity] = payload.codec
                builtin = self.codec.registrations.get(payload.registration['root'])
                if (builtin is None or key(builtin) != identity) and identity not in self.codec.external:
                    self.codec.register_payload(dict(payload.registration), payload.codec)
        # Routing comes only from the generated catalog, not a duplicate kind map.
        self._messages = {(r['catalog_revision'], r['kind'], r['descriptor_sha256']): r['root'] for r in self.codec.catalog() if r.get('correlation')}

    def executor(self, binding):
        result = self._executors.get(tuple(sorted(binding.items())))
        if result is None:
            raise WorkerError('WORKER_EXECUTOR_MISMATCH')
        return result


class _Outbound:
    """One bounded control queue and one coalescing progress slot."""
    def __init__(self, writer, codec, profile):
        self.writer = writer; self.codec = codec; self.profile = profile
        self.maximum = profile.frame_bytes; self.capacity = profile.queue_frames
        self.session = None; self.sequence = 0
        self.controls = deque(); self.progress = None; self.terminal = None
        self.condition = threading.Condition(); self.closed = False
        self.done = threading.Event(); self.error = None
        self.thread = threading.Thread(target=self._loop, name='worker-writer', daemon=True)
        self.thread.start()

    def send(self, root, value, **correlation):
        frame = self.codec.frame(root, value, self.session, '18446744073709551615', **correlation)
        if len(self.codec.encode('WorkerFrame', frame)) > self.maximum:
            raise WorkerError('WORKER_FRAME_SIZE')
        sent = threading.Event()
        with self.condition:
            if self.closed or len(self.controls) >= self.capacity:
                raise WorkerError('WORKER_PROTOCOL_LIMIT')
            self.controls.append((root, value, correlation, sent))
            self.condition.notify()
        return sent

    def emit_progress(self, value):
        frame = self.codec.frame('WorkerProgress', value, self.session, '18446744073709551615')
        if len(self.codec.encode('WorkerFrame', frame)) > self.maximum:
            raise WorkerError('WORKER_PROGRESS_LIMIT')
        with self.condition:
            if not self.closed and self.terminal is None:
                self.progress = value
                self.condition.notify()

    def finish(self, root, value, reply_to):
        with self.condition:
            # Ready is flushed before Start dispatch. Pending Pongs are superseded
            # by session termination; terminal occupies their control queue slot.
            self.controls.clear(); self.progress = None
            self.terminal = (root, value, {'reply_to': reply_to}, self.done)
            self.closed = True
            self.condition.notify()
        return self.done.wait(self.profile.write_timeout_ms / 1000) and self.error is None

    def close(self):
        with self.condition:
            self.closed = True; self.progress = None; self.controls.clear()
            self.condition.notify()

    def _loop(self):
        next_progress = 0
        try:
            while True:
                with self.condition:
                    while True:
                        now = time.monotonic()
                        if self.terminal is not None:
                            item = self.terminal; terminal = True; break
                        if self.controls:
                            item = self.controls.popleft(); terminal = False; break
                        if self.closed:
                            return
                        if self.progress is not None and now >= next_progress:
                            item = ('WorkerProgress', self.progress, {}, threading.Event())
                            self.progress = None; terminal = False; break
                        self.condition.wait(max(.001, next_progress - now) if self.progress is not None else None)
                root, value, correlation, sent = item
                self.sequence += 1
                frame = self.codec.frame(root, value, self.session, str(self.sequence), **correlation)
                write_frame(self.writer, self.codec.encode('WorkerFrame', frame), self.maximum)
                if root == 'WorkerProgress':
                    next_progress = time.monotonic() + .2
                sent.set()
                if terminal:
                    return
        except BaseException:
            self.error = WorkerError('WORKER_OUTPUT_TRANSPORT_FAILED')
            self.done.set()


class _Session:
    def __init__(self, registry, reader, writer):
        self.registry = registry; self.config = registry.config
        self.profile = self.config.profile; self.codec = registry.codec
        self.reader = reader; self.incoming = queue.Queue(self.profile.queue_frames)
        self.reader_error = None; self.reader_stop = threading.Event()
        self.negotiated = threading.Event(); self.maximum = self.profile.frame_bytes
        self.outbound = _Outbound(writer, self.codec, self.profile)
        self.session_id = None; self.sequence = 0; self.requests = set(); self.nonces = set()
        self.start = None; self.fence = None; self.registration = None; self.context = None
        self.terminal_attempted = False; self.capabilities = frozenset()
        self.result = queue.Queue(1); self.cancel_event = threading.Event(); self.cancel_time = None
        self.started_at = None; self.last_heartbeat = time.monotonic()
        self.heartbeat_timeout = self.profile.heartbeat_timeout_ms / 1000
        threading.Thread(target=self._read, name='worker-reader', daemon=True).start()

    def _read(self):
        first = True
        try:
            while not self.reader_stop.is_set():
                body = read_frame(self.reader, self.maximum)
                self.incoming.put_nowait(body)
                if body is None:
                    return
                if first:
                    first = False
                    self.negotiated.wait()
        except queue.Full:
            self.reader_error = WorkerError('WORKER_PROTOCOL_LIMIT')
        except WorkerError as error:
            self.reader_error = error
        except BaseException:
            self.reader_error = WorkerError('WORKER_TRANSPORT_CLOSED')

    def _decode(self, body):
        if body is None:
            raise WorkerError('WORKER_TRANSPORT_CLOSED')
        if len(body) > self.maximum:
            raise WorkerError('WORKER_FRAME_SIZE')
        try:
            frame = self.codec.decode('WorkerFrame', body)
            root = self.registry._messages[(frame['payload_catalog_revision'], frame['kind'], frame['payload_descriptor'])]
            value = self.codec.decode(root, bytes(frame['payload']))
        except (ValueError, KeyError, TypeError) as error:
            raise WorkerError('WORKER_FRAME_INVALID') from error
        if self.session_id is not None and frame['session_id'] != self.session_id:
            raise WorkerError('WORKER_SESSION_MISMATCH')
        if int(frame['sequence']) <= self.sequence:
            raise WorkerError('WORKER_SEQUENCE_INVALID')
        self.sequence = int(frame['sequence'])
        request = frame.get('request_id')
        if request is None:
            raise WorkerError('WORKER_MESSAGE_UNEXPECTED')
        if request in self.requests:
            raise WorkerError('WORKER_REPLAY')
        if len(self.requests) >= self.profile.max_requests:
            raise WorkerError('WORKER_PROTOCOL_LIMIT')
        self.requests.add(request)
        return root, value, frame

    def _hello(self, value, frame):
        self.registration = self.registry.executor(value['executor'])
        if not identity(value['host_nonce']):
            raise WorkerError('WORKER_NONCE_INVALID')
        limits = dict(value['limits'])
        for name in ('heartbeat_interval_ms', 'heartbeat_timeout_ms'):
            if int(limits[name]) > getattr(self.profile, name):
                raise WorkerError('WORKER_LIMITS_MISMATCH')
        if int(limits['heartbeat_interval_ms']) >= int(limits['heartbeat_timeout_ms']):
            raise WorkerError('WORKER_LIMITS_MISMATCH')
        for name in ('frame_bytes', 'chunk_bytes', 'queue_frames'):
            limits[name] = min(limits[name], getattr(self.profile, name))
        self.maximum = limits['frame_bytes']; self.incoming.maxsize = limits['queue_frames']
        self.outbound.maximum = self.maximum; self.outbound.capacity = limits['queue_frames']
        self.session_id = frame['session_id']; self.outbound.session = self.session_id
        self.heartbeat_timeout = int(limits['heartbeat_timeout_ms']) / 1000
        self.last_heartbeat = time.monotonic()
        self.capabilities = self.registration.capabilities.intersection(value['capabilities'])
        ready = dict(selected_version=1, host_nonce=value['host_nonce'], executor=dict(self.registration.binding), limits=limits,
                     capabilities=sorted(self.capabilities))
        self.codec.validate_ready(value, ready)
        if not self.outbound.send('WorkerReady', ready, reply_to=frame['request_id']).wait(self.profile.handshake_timeout_ms / 1000):
            raise WorkerError('WORKER_READY_TIMEOUT')
        if self.outbound.error:
            raise self.outbound.error
        self.negotiated.set()

    def _start(self, value):
        if self.start is not None:
            raise WorkerError('WORKER_MESSAGE_UNEXPECTED')
        self.start = value; self.fence = {k: value[k] for k in _FENCE_KEYS}
        if value['executor'] != dict(self.registration.binding):
            raise WorkerError('WORKER_EXECUTOR_MISMATCH')
        if key(value['parameters']) != key(self.registration.parameters.registration):
            raise WorkerError('WORKER_PAYLOAD_MISMATCH')
        for name, amount in value['budget'].items():
            if int(amount) > getattr(self.profile, name):
                raise WorkerError('WORKER_BUDGET_LIMIT')
        self.started_at = time.monotonic()
        self.last_heartbeat = self.started_at
        threading.Thread(target=self._execute, name='worker-engine', daemon=True).start()

    def _execute(self):
        try:
            emit = self.outbound.emit_progress if 'progress' in self.capabilities else lambda _: None
            self.context = WorkerContext(self.start, self.config, self.codec, self.registration.stages, emit, cancel_event=self.cancel_event)
            parameters = self.registration.parameters.decode(self.start['parameters'])
            self.context.raise_if_cancelled()
            value = self.registration.execute(self.context, parameters)
            self.context.raise_if_cancelled()
            result = self.registration.result.encode(value)
            self.codec.encode('BoundPayload', result)
            outcome = ('completed', result)
        except WorkerCancelled:
            outcome = ('cancelled', None)
        except WorkerError as error:
            code = error.code if isinstance(error.code, str) and re.fullmatch(r'[A-Z][A-Z0-9_]{0,127}', error.code) else 'WORKER_ENGINE_FAILED'
            outcome = ('failed', code)
        except BaseException:
            # Exception messages can contain secrets or unbounded repr/tracebacks.
            outcome = ('failed', 'WORKER_ENGINE_FAILED')
        try:
            if self.context is not None:
                self.context._close_outputs()
        except BaseException:
            outcome = ('failed', 'WORKER_OUTPUT_IO')
        self.result.put_nowait(outcome)

    def _message(self, root, value, frame):
        if self.session_id is None:
            if root != 'WorkerHello':
                raise WorkerError('WORKER_MESSAGE_UNEXPECTED')
            self._hello(value, frame)
            return
        if root == 'WorkerStart':
            self._start(value)
            return
        if root == 'WorkerPing':
            if value.get('fence') != self.fence:
                raise WorkerError('WORKER_ATTEMPT_MISMATCH')
            if not identity(value['nonce']):
                raise WorkerError('WORKER_NONCE_INVALID')
            if value['nonce'] in self.nonces:
                raise WorkerError('WORKER_REPLAY')
            self.nonces.add(value['nonce'])
            self.last_heartbeat = time.monotonic()
            self.outbound.send('WorkerPong', value, reply_to=frame['request_id'])
            return
        if root == 'WorkerCancel' and self.start is not None:
            if value['fence'] != self.fence:
                raise WorkerError('WORKER_ATTEMPT_MISMATCH')
            if self.cancel_time is not None:
                raise WorkerError('WORKER_REPLAY')
            if 'cooperative_cancel' not in self.capabilities:
                raise WorkerError('WORKER_CAPABILITY_UNAVAILABLE')
            if not identity(value['control_operation_id']):
                raise WorkerError('WORKER_CONTROL_INVALID')
            self.cancel_time = time.monotonic(); self.cancel_event.set()
            return
        raise WorkerError('WORKER_MESSAGE_UNEXPECTED')

    def _terminal(self, root, *, result=None, code=None):
        partial = root != 'WorkerCompleted'
        outputs = self.context._finish(partial=partial) if self.context is not None else []
        value = dict(fence=self.fence, outputs=outputs)
        if result is not None:
            value.update(result=result, dependencies=[dict(v) for v in self.registration.dependencies])
        else:
            value.update(code=code)
        # Bound the entire envelope before the writer can emit any prefix bytes.
        # A large candidate becomes a small failure, never a truncated completion.
        def fits(candidate_root, candidate):
            try:
                frame = self.codec.frame(candidate_root, candidate, self.session_id, '18446744073709551615', reply_to=self.start['request_id'])
                return len(self.codec.encode('WorkerFrame', frame)) <= self.maximum
            except (ValueError, TypeError):
                return False
        if not fits(root, value):
            if root == 'WorkerCompleted':
                root = 'WorkerFailed'
                value = dict(fence=self.fence, code='WORKER_RESULT_LIMIT', outputs=[v | {'partial': True} for v in outputs])
            if not fits(root, value):
                value = dict(fence=self.fence, code=value['code'])
            if not fits(root, value):
                raise WorkerError('WORKER_FRAME_SIZE')
        self.terminal_attempted = True
        if not self.outbound.finish(root, value, self.start['request_id']):
            raise WorkerError('WORKER_OUTPUT_TRANSPORT_FAILED')
        return 0 if root == 'WorkerCompleted' else 1

    def loop(self):
        beginning = time.monotonic()
        while True:
            now = time.monotonic()
            if self.reader_error:
                raise self.reader_error
            if self.outbound.error:
                raise self.outbound.error
            if self.session_id is None and now - beginning >= self.profile.handshake_timeout_ms / 1000:
                raise WorkerError('WORKER_READY_TIMEOUT')
            if self.session_id is not None and now - self.last_heartbeat >= self.heartbeat_timeout:
                raise WorkerError('WORKER_HEARTBEAT_TIMEOUT')
            if self.cancel_time is not None and now - self.cancel_time >= self.profile.cancel_grace_ms / 1000:
                raise WorkerError('WORKER_CANCEL_LIMIT')
            if self.started_at is not None and now - self.started_at >= int(self.start['budget']['wall_time_ms']) / 1000:
                raise WorkerError('WORKER_WALL_TIME_LIMIT')
            try:
                body = self.incoming.get(timeout=.005)
            except queue.Empty:
                body = ...
            if body is not ...:
                self._message(*self._decode(body))
            try:
                outcome, value = self.result.get_nowait()
            except queue.Empty:
                continue
            if self.cancel_event.is_set() or outcome == 'cancelled':
                return self._terminal('WorkerCancelled', code='WORKER_CANCELLED')
            if outcome == 'failed':
                return self._terminal('WorkerFailed', code=value)
            return self._terminal('WorkerCompleted', result=value)


def _binary(stream, name):
    # FileIO avoids a daemon thread holding BufferedReader/Writer's interpreter
    # shutdown lock while the host pipe is idle. No stream is closed by run().
    stream = getattr(stream, 'buffer', stream)
    stream = getattr(stream, 'raw', stream)
    if stream is None:
        raise WorkerError('WORKER_STREAM_INVALID')
    return stream


def run(registry, *, stdin=None, stdout=None, stderr=None):
    """Serve one attempt; entrypoints must exit with this returned status.

The engine runs on a daemon thread so this loop can report missed cancellation
or wall-time limits. The host must terminate and verify the complete process
tree; returning from this function proves no containment or durable success.
"""
    if not isinstance(registry, WorkerRegistry):
        raise WorkerError('WORKER_REGISTRATION_INVALID')
    reader = _binary(sys.stdin if stdin is None else stdin, 'stdin')
    writer = _binary(sys.stdout if stdout is None else stdout, 'stdout')
    diagnostic = sys.stderr if stderr is None else stderr
    session = _Session(registry, reader, writer)
    with contextlib.redirect_stdout(diagnostic):
        try:
            return session.loop()
        except WorkerError as error:
            session.cancel_event.set()
            if session.start is not None and not session.terminal_attempted:
                try:
                    return session._terminal('WorkerFailed', code=error.code)
                except BaseException:
                    pass
            diagnostic.write(error.code + '\n'); diagnostic.flush()
            return 2
        except BaseException:
            session.cancel_event.set()
            diagnostic.write('WORKER_INTERNAL_ERROR\n'); diagnostic.flush()
            return 2
        finally:
            session.reader_stop.set(); session.negotiated.set(); session.outbound.close()
