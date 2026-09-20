"""Fixed subprocess fixtures for the Rust transport tests.

The SDK and its generated/common codecs come only from argv[2]'s installed
package. Deliberately malformed wire variants are test fixtures, never alternate
production encoders. The Windows descendant fixture has explicit handle-based
cleanup and a finite lifetime even if its controlling test is interrupted.
"""

import os
import time

SCRIPT_ENTERED_NS = time.monotonic_ns()

from pathlib import Path
import struct
import subprocess
import sys

sys.dont_write_bytecode = True

MODE = sys.argv[1]
PACKAGE = Path(sys.argv[2]).resolve(strict=True)
INPUTS = Path(sys.argv[3]).resolve(strict=True)
OUTPUTS = Path(sys.argv[4]).resolve(strict=True)
CONTROL = Path(sys.argv[5]).resolve(strict=True)


def trace(phase, timestamp=None):
    if os.environ.get('TOOLS_FRONTEND_FIXTURE_TRACE') == '1':
        with (CONTROL / 'startup.trace').open('a', encoding='ascii') as output:
            output.write(f'{time.monotonic_ns() if timestamp is None else timestamp} {phase} pid={os.getpid()}\n')


trace('scriptentered', SCRIPT_ENTERED_NS)


class WindowsProcesses:
    """Only the identified fixture process may be signalled or terminated."""

    def __init__(self):
        if os.name != 'nt':
            raise RuntimeError('the descendant fixture is Windows-only')
        import ctypes
        from ctypes import wintypes

        self.ctypes = ctypes
        self.wintypes = wintypes
        self.kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        self.kernel.GetCurrentProcess.argtypes = []
        self.kernel.GetCurrentProcess.restype = wintypes.HANDLE
        self.kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
        self.kernel.GetProcessTimes.restype = wintypes.BOOL
        self.kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        self.kernel.OpenProcess.restype = wintypes.HANDLE
        self.kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
        self.kernel.WaitForSingleObject.restype = wintypes.DWORD
        self.kernel.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
        self.kernel.TerminateProcess.restype = wintypes.BOOL
        self.kernel.CloseHandle.argtypes = [wintypes.HANDLE]
        self.kernel.CloseHandle.restype = wintypes.BOOL

    def creation_time(self, handle):
        values = [self.wintypes.FILETIME() for _ in range(4)]
        if not self.kernel.GetProcessTimes(handle, *(self.ctypes.byref(value) for value in values)):
            raise self.ctypes.WinError(self.ctypes.get_last_error())
        return (values[0].dwHighDateTime << 32) | values[0].dwLowDateTime

    def identified_handle(self, pid, creation):
        # SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE.
        handle = self.kernel.OpenProcess(0x00101001, False, pid)
        if not handle:
            error = self.ctypes.get_last_error()
            if error == 87:  # ERROR_INVALID_PARAMETER: the process has exited.
                return None
            raise self.ctypes.WinError(error)
        try:
            if self.creation_time(handle) != creation:
                raise RuntimeError('fixture descendant PID no longer has the recorded creation time')
        except BaseException:
            self.kernel.CloseHandle(handle)
            raise
        return handle

    def wait(self, handle, milliseconds):
        result = self.kernel.WaitForSingleObject(handle, milliseconds)
        if result == 0:
            return True
        if result == 258:
            return False
        raise self.ctypes.WinError(self.ctypes.get_last_error())

    def stop(self, handle):
        if not self.kernel.TerminateProcess(handle, 9):
            error = self.ctypes.get_last_error()
            if not self.wait(handle, 0):
                raise self.ctypes.WinError(error)
        if not self.wait(handle, 3_000):
            raise RuntimeError('identified fixture descendant did not terminate')


def read_descendant_identity():
    with (CONTROL / 'descendant.pid').open('rb') as record:
        raw = record.read(129)
    if len(raw) > 128:
        raise RuntimeError('oversized fixture descendant identity')
    fields = raw.decode('ascii').split()
    if len(fields) != 2 or not all(field.isdecimal() for field in fields):
        raise RuntimeError('invalid fixture descendant identity')
    pid, creation = map(int, fields)
    if not 0 < pid <= 0xffffffff or not 0 < creation <= 0xffffffffffffffff:
        raise RuntimeError('fixture descendant identity outside Windows ranges')
    return pid, creation


def cleanup_descendant():
    api = WindowsProcesses()
    pid, creation = read_descendant_identity()
    handle = api.identified_handle(pid, creation)
    if handle is None:
        return 0
    try:
        (CONTROL / 'descendant.release').write_bytes(b'release\n')
        if not api.wait(handle, 2_000):
            api.stop(handle)
    finally:
        api.kernel.CloseHandle(handle)
    return 0


def hold_descendant_pipes():
    api = WindowsProcesses()
    creation = api.creation_time(api.kernel.GetCurrentProcess())
    temporary = CONTROL / 'descendant.pid.tmp'
    with temporary.open('xb') as record:
        record.write(f'{os.getpid()} {creation}\n'.encode('ascii'))
        record.flush()
        os.fsync(record.fileno())
    temporary.replace(CONTROL / 'descendant.pid')
    # Retain inherited stdout/stderr until released. This deadline also prevents
    # a permanent orphan if the entire test harness is abruptly interrupted.
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        if (CONTROL / 'descendant.release').exists():
            return 0
        time.sleep(.01)
    return 0


if MODE == 'cleanup_descendant':
    raise SystemExit(cleanup_descendant())
if MODE == '_hold_descendant_pipes':
    raise SystemExit(hold_descendant_pipes())
if MODE == 'sdk_delayed_ready':
    time.sleep(2)


# Remove the fixture checkout and any preexisting SDK import directory. Keep
# the interpreter's stdlib and third-party flatbuffers dependency available.
CHECKOUT = Path(__file__).resolve().parents[4]
WORKER_ROOT = PACKAGE / 'packages/workers/python'
CONTRACT_ROOT = PACKAGE / 'packages/contracts/python'
for entrypoint in (WORKER_ROOT / 'tools_frontend_worker/__init__.py',
                   CONTRACT_ROOT / 'tools_frontend_contracts/__init__.py'):
    if not entrypoint.is_file():
        raise RuntimeError('installed package is missing a required Python entrypoint')
retained_paths = []
for entry in sys.path:
    if not entry:
        continue
    path = Path(entry).resolve()
    if path == CHECKOUT or CHECKOUT in path.parents:
        continue
    if (path / 'tools_frontend_worker').exists() or (path / 'tools_frontend_contracts').exists():
        continue
    retained_paths.append(entry)
sys.path[:] = [str(WORKER_ROOT), str(CONTRACT_ROOT), *retained_paths]

trace('preimports')
import tools_frontend_worker
import tools_frontend_contracts
from tools_frontend_worker import (
    ExecutorRegistration, PayloadBinding, RunnerConfig, WorkerProfile,
    WorkerRegistry, read_frame, run, write_frame,
)
from tools_frontend_worker.generated.codec import RuntimeCodec
trace('postimports')


def assert_packaged_imports():
    for name, module in tuple(sys.modules.items()):
        if not (name == 'tools_frontend_worker' or name.startswith('tools_frontend_worker.')
                or name == 'tools_frontend_contracts' or name.startswith('tools_frontend_contracts.')
                or name == 'ToolsFrontend' or name.startswith('ToolsFrontend.')):
            continue
        paths = [module.__file__] if getattr(module, '__file__', None) else list(getattr(module, '__path__', ()))
        if not paths or any(not Path(path).resolve().is_relative_to(PACKAGE) for path in paths):
            raise RuntimeError(f'{name} did not come from the installed package')


assert_packaged_imports()
CODEC = RuntimeCodec()
ENTRY = next(entry for entry in CODEC.catalog() if entry['root'] == 'WorkerPing')
BINDING = {key: ENTRY[key] for key in ('catalog_revision', 'kind', 'descriptor_sha256', 'root')}
EXECUTOR = dict(executor_id='fixture.rust.transport', executor_version='1', bundle_sha256='0' * 64,
                catalog_revision=BINDING['catalog_revision'], kind=BINDING['kind'],
                input_descriptor=BINDING['descriptor_sha256'], result_descriptor=BINDING['descriptor_sha256'])
CAPABILITIES = frozenset({'progress', 'cooperative_cancel'})
FENCE_KEYS = ('namespace', 'job_id', 'attempt_id', 'generation', 'controller_epoch', 'launch_id')


def spawn_supervised_descendant():
    # Stays inside containment: no setsid/setpgid escape and no breakaway
    # creation flags. Identified by (pid, creation/start time) so the test can
    # check teardown without ever matching a recycled pid. The finite lifetime
    # bounds any leak if a host-side regression leaves it behind.
    child = subprocess.Popen(
        [sys.executable, '-c', 'import time; time.sleep(300)'],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        close_fds=True, env=os.environ | {'PYTHONDONTWRITEBYTECODE': '1'},
    )
    if os.name == 'nt':
        token = WindowsProcesses().creation_time(int(child._handle))
    else:
        stat = Path(f'/proc/{child.pid}/stat').read_text().rsplit(') ', 1)[1].split()
        token = int(stat[19])
    temporary = CONTROL / 'supervised.pid.tmp'
    with temporary.open('xb') as record:
        record.write(f'{child.pid} {token}\n'.encode('ascii'))
        record.flush()
        os.fsync(record.fileno())
    temporary.replace(CONTROL / 'supervised.pid')
    return child


def engine(context, parameters):
    if MODE == 'sdk_cancel':
        while not context.cancelled():
            time.sleep(.005)
        context.raise_if_cancelled()
    elif MODE == 'sdk_ignore_cancel':
        time.sleep(60)
    elif MODE == 'sdk_descendant':
        spawn_supervised_descendant()
        time.sleep(300)  # Never polls `context.cancelled()`.
    elif MODE == 'sdk_nonpolling':
        deadline = time.monotonic() + 1.5
        completed = 0
        while time.monotonic() < deadline:
            context.progress('fixture', completed=completed)
            completed += 1
            time.sleep(.1)
    elif MODE == 'sdk_progress':
        context.progress('fixture', completed=0, total=1)
        time.sleep(.3)
        context.progress('fixture', completed=1, total=1)
    elif MODE == 'sdk_input_output':
        data = context.input_bytes('input', 1_048_576)
        _, output = context.new_output('fixture.output', 'application/octet-stream')
        with output:
            output.write(data)
    elif MODE == 'sdk_stderr':
        remaining = 6 * 1024 * 1024 + 17
        chunk = b'x' * 65536
        while remaining:
            count = os.write(2, chunk[:min(remaining, len(chunk))])
            if count <= 0:
                raise RuntimeError('fixture stderr write did not progress')
            remaining -= count
    assert_packaged_imports()
    return parameters


def run_sdk():
    payload = PayloadBinding(BINDING, CODEC)
    registration = ExecutorRegistration(EXECUTOR, payload, payload, engine,
                                        capabilities=CAPABILITIES, stages=frozenset({'fixture'}))
    registry = WorkerRegistry([registration], config=RunnerConfig(INPUTS, OUTPUTS, WorkerProfile()))
    assert_packaged_imports()
    trace('registryready')
    return run(registry)


INPUT = sys.stdin.buffer
OUTPUT = sys.stdout.buffer
SEQUENCE = 0
SESSION = None
MAXIMUM = 1_048_576


def send_bytes(data, *, fragmented=False):
    view = memoryview(data)
    while view:
        count = OUTPUT.write(view[:1] if fragmented else view)
        if not count:
            raise RuntimeError('fixture stdout write did not progress')
        view = view[count:]
        if fragmented:
            OUTPUT.flush()
    OUTPUT.flush()


def encoded_frame(root, value, *, sequence=None, session=None, **correlation):
    global SEQUENCE
    if sequence is None:
        SEQUENCE += 1
        sequence = SEQUENCE
    frame = CODEC.frame(root, value, SESSION if session is None else session, str(sequence), **correlation)
    body = CODEC.encode('WorkerFrame', frame)
    assert_packaged_imports()
    return struct.pack('<I', len(body)) + body


def receive():
    body = read_frame(INPUT, MAXIMUM)
    if body is None:
        raise RuntimeError('host exited before its expected fixture request')
    frame = CODEC.decode('WorkerFrame', body)
    entry = next(entry for entry in CODEC.catalog()
                 if entry['catalog_revision'] == frame['payload_catalog_revision']
                 and entry['kind'] == frame['kind']
                 and entry['descriptor_sha256'] == frame['payload_descriptor'])
    return entry['root'], CODEC.decode(entry['root'], bytes(frame['payload'])), frame


def receive_start():
    while True:
        root, value, frame = receive()
        if root == 'WorkerPing':
            send_bytes(encoded_frame('WorkerPong', value, reply_to=frame['request_id']))
            continue
        if root != 'WorkerStart':
            raise RuntimeError('expected the fixed worker Start request')
        return value, frame


def spawn_descendant():
    api = WindowsProcesses()
    child = subprocess.Popen(
        [sys.executable, '-u', '-B', str(Path(__file__).resolve()), '_hold_descendant_pipes',
         str(PACKAGE), str(INPUTS), str(OUTPUTS), str(CONTROL)],
        stdin=subprocess.DEVNULL, stdout=OUTPUT, stderr=sys.stderr.buffer,
        close_fds=True, creationflags=0x08000000,
        env=os.environ | {'PYTHONDONTWRITEBYTECODE': '1'},
    )
    try:
        # Popen retains the actual process handle returned by CreateProcess.
        # Compare its creation time with the child's own durable identity record.
        expected_creation = api.creation_time(int(child._handle))
        deadline = time.monotonic() + 5
        while not (CONTROL / 'descendant.pid').exists():
            if child.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError('fixture descendant did not publish its identity')
            time.sleep(.005)
        if read_descendant_identity() != (child.pid, expected_creation):
            raise RuntimeError('fixture descendant identity does not match its creation handle')
        return child
    except BaseException:
        if child.poll() is None:
            child.terminate()  # Popen targets its owned process handle on Windows.
        child.wait(timeout=4)
        raise


def run_manual():
    global SESSION, MAXIMUM
    root, hello, hello_frame = receive()
    if root != 'WorkerHello' or hello['executor'] != EXECUTOR:
        raise RuntimeError('expected the fixed executor Hello request')
    SESSION = hello_frame['session_id']
    MAXIMUM = hello['limits']['frame_bytes']
    if MODE == 'oversized':
        send_bytes(struct.pack('<I', 0xffffffff))
        return 0
    if MODE == 'truncated':
        send_bytes(struct.pack('<I', 12) + b'bad')
        return 0
    if MODE == 'garbage':
        send_bytes(struct.pack('<I', 8) + b'notframe')
        return 0
    ready = dict(selected_version=1, host_nonce=hello['host_nonce'], executor=EXECUTOR,
                 limits=hello['limits'], capabilities=sorted(CAPABILITIES.intersection(hello['capabilities'])))
    if MODE == 'no_cancel':
        ready['capabilities'].remove('cooperative_cancel')
    if MODE == 'wrong_nonce':
        ready['host_nonce'] = 'incorrect-host-nonce'
    ready_frame = encoded_frame('WorkerReady', ready, reply_to=hello_frame['request_id'],
                                session='incorrect-session' if MODE == 'wrong_session' else SESSION)
    trace('manualReady')
    send_bytes(ready_frame, fragmented=MODE == 'fragmented')
    if MODE in ('wrong_nonce', 'wrong_session'):
        return 0
    if MODE == 'blocked_stdin':
        time.sleep(60)
        return 0
    start, start_frame = receive_start()
    fence = {key: start[key] for key in FENCE_KEYS}
    completed = dict(fence=fence, result=start['parameters'], outputs=[], dependencies=[])
    reply_to = start_frame['request_id']
    if MODE == 'no_cancel':
        time.sleep(.3)
    if MODE == 'exit_without_terminal':
        return 0
    if MODE == 'bogus_pong':
        root, ping, ping_frame = receive()
        if root != 'WorkerPing':
            raise RuntimeError('expected the fixed worker heartbeat request')
        send_bytes(encoded_frame('WorkerPong', ping | {'nonce': 'incorrect-pong-nonce'},
                                 reply_to=ping_frame['request_id']))
        return 0
    if MODE == 'wrong_fence':
        completed['fence'] = fence | {'generation': '1'}
    if MODE == 'nonfinite':
        progress = dict(fence=fence, stage_id='fixture', fraction=.5)
        frame = CODEC.frame('WorkerProgress', progress, SESSION, str(SEQUENCE + 1))
        body = bytearray(frame['payload'])
        table = struct.unpack_from('<I', body, 0)[0]
        vtable = table - struct.unpack_from('<i', body, table)[0]
        field = next(field for field in CODEC.metadata['objects']['WorkerProgress']['fields'] if field['name'] == 'fraction')
        offset = struct.unpack_from('<H', body, vtable + 4 + 2 * field['id'])[0]
        if offset == 0:
            raise RuntimeError('fixture fraction is not physically present')
        struct.pack_into('<d', body, table + offset, float('nan'))
        frame['payload'] = list(body)
        encoded = CODEC.raw.encode_json('WorkerFrame', frame)
        assert_packaged_imports()
        send_bytes(struct.pack('<I', len(encoded)) + encoded)
        return 0
    if MODE == 'flood':
        frames = [encoded_frame('WorkerProgress', dict(fence=fence, stage_id='fixture', completed=str(index)))
                  for index in range(128)]
        send_bytes(b''.join(frames))
        return 0
    child = spawn_descendant() if MODE == 'descendant_pipe' else None
    handed_off = False
    try:
        send_bytes(encoded_frame('WorkerCompleted', completed,
                                 sequence=1 if MODE == 'replayed_sequence' else None,
                                 reply_to='unrelated-request' if MODE == 'wrong_reply' else reply_to),
                   fragmented=MODE == 'fragmented')
        if MODE == 'duplicate_terminal':
            send_bytes(encoded_frame('WorkerCompleted', completed, reply_to=reply_to))
        elif MODE == 'truncated_after_completed':
            send_bytes(b'\x08\x00')
        elif MODE == 'completed_stays_alive':
            time.sleep(60)
        if child is not None:
            handed_off = True  # Rust Harness::drop now owns identified cleanup.
        if MODE in ('fast_exit', 'nonzero_after_completed'):
            os._exit(7 if MODE == 'nonzero_after_completed' else 0)
        return 0
    finally:
        if child is not None and not handed_off:
            if child.poll() is None:
                child.terminate()
            child.wait(timeout=4)


SDK_MODES = frozenset({'sdk_progress', 'sdk_nonpolling', 'sdk_cancel', 'sdk_ignore_cancel',
                       'sdk_stderr', 'sdk_delayed_ready', 'sdk_input_output', 'sdk_descendant'})
MANUAL_MODES = frozenset({'fragmented', 'fast_exit', 'nonzero_after_completed', 'duplicate_terminal',
                          'truncated_after_completed', 'oversized', 'truncated', 'garbage', 'wrong_nonce',
                          'wrong_session', 'wrong_fence', 'replayed_sequence', 'wrong_reply', 'nonfinite',
                          'flood', 'exit_without_terminal', 'descendant_pipe',
                          'completed_stays_alive', 'bogus_pong', 'no_cancel', 'blocked_stdin'})

try:
    if MODE in SDK_MODES:
        status = run_sdk()
    elif MODE in MANUAL_MODES:
        status = run_manual()
    else:
        raise RuntimeError('unknown fixed fixture mode')
except BrokenPipeError:
    status = 2  # A rejecting host may already have closed its pipe.
raise SystemExit(status)
