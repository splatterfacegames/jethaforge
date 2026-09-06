"""Read-only input conveniences and private, bounded candidate output streams.

This is an API boundary for trusted engines, not a filesystem sandbox. The host
stages private inputs and verifies all output handles after process termination.
"""
import copy
import hashlib
import os
import stat
import threading
import uuid
from pathlib import Path
from types import MappingProxyType

from .framing import WorkerError


class WorkerCancelled(WorkerError):
    def __init__(self):
        super().__init__('WORKER_CANCELLED')


def _readonly(value):
    if isinstance(value, dict):
        return MappingProxyType({k: _readonly(v) for k, v in value.items()})
    if isinstance(value, list):
        return tuple(_readonly(v) for v in value)
    return value


def _regular(info):
    return stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and not getattr(info, 'st_file_attributes', 0) & 0x400


def trusted_directory(value):
    """Resolve an existing host-supplied directory, rejecting link components."""
    path = Path(value).absolute()
    for part in (path, *path.parents):
        info = part.lstat()
        if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
            raise WorkerError('WORKER_DIRECTORY_INVALID')
    if not path.is_dir():
        raise WorkerError('WORKER_DIRECTORY_INVALID')
    return path.resolve(strict=True)


class _Output:
    """Sequential binary writer; accounting is reserved before every write."""
    def __init__(self, context, file):
        self._context = context
        self._file = file

    @property
    def closed(self):
        return self._file.closed

    def write(self, data):
        view = memoryview(data).cast('B')
        context = self._context
        with context._lock:
            context._check_active()
            if self.closed:
                raise ValueError('write to closed output')
            if len(view) > context._output_limit - context._written:
                raise WorkerError('WORKER_OUTPUT_LIMIT')
            context._written += len(view)
            # Reservations stay charged on partial/failed writes.
            total = 0
            while total < len(view):
                count = self._file.write(view[total:total + 1_048_576])
                if not count:
                    raise WorkerError('WORKER_OUTPUT_IO')
                total += count
            return total

    def flush(self):
        with self._context._lock:
            self._file.flush()

    def close(self):
        with self._context._lock:
            self._file.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


class WorkerContext:
    """One attempt's context; create through runner, not from untrusted paths."""
    def __init__(self, start, config, codec, stages, emit_progress, *, cancel_event=None):
        self._codec = codec
        self._stages = stages
        self._emit_progress = emit_progress
        self._lock = threading.RLock()
        self._cancel = cancel_event if cancel_event is not None else threading.Event()
        self._active = True
        self._inputs = {}
        self._outputs = []
        self._written = 0
        self._output_limit = min(int(start['budget']['output_bytes']), int(start['budget']['scratch_bytes']))
        self._output_count = start['budget']['output_count']
        self._maximum_input = config.profile.input_bytes
        self._output_directory = config.output_directory
        self._fence = {k: start[k] for k in ('namespace', 'job_id', 'attempt_id', 'generation', 'controller_epoch', 'launch_id')}
        self.fence = _readonly(self._fence)
        self.sources = _readonly(copy.deepcopy(start['sources']))
        artifacts = start['artifacts']; tokens = start['input_tokens']
        ids = [artifact['key']['artifact_id'] for artifact in artifacts]
        if (len(set(ids)) != len(ids) or set(ids) != {token['artifact_id'] for token in tokens}
                or len(tokens) != len(ids) or len({token['token'] for token in tokens}) != len(tokens)
                or any(artifact['key']['namespace'] != start['namespace'] for artifact in artifacts)):
            raise WorkerError('WORKER_INPUT_BINDING_INVALID')
        token_map = {token['artifact_id']: token['token'] for token in tokens}
        for artifact in artifacts:
            self.raise_if_cancelled()
            artifact_id = artifact['key']['artifact_id']
            token = token_map[artifact_id]
            # Already schema-validated; defense for direct context callers.
            from .generated.codec import flat
            if not flat(token):
                raise WorkerError('WORKER_INPUT_BINDING_INVALID')
            path = config.input_directory / token
            expected = int(artifact['blob']['byte_count'])
            if expected > self._maximum_input:
                raise WorkerError('WORKER_INPUT_LIMIT')
            with self._open_input(path) as file:
                info = os.fstat(file.fileno())
                if info.st_size != expected:
                    raise WorkerError('WORKER_INPUT_SIZE_MISMATCH')
                digest = hashlib.sha256()
                remaining = expected
                while remaining:
                    self.raise_if_cancelled()
                    data = file.read(min(remaining, 1_048_576))
                    if not data:
                        raise WorkerError('WORKER_INPUT_SIZE_MISMATCH')
                    digest.update(data); remaining -= len(data)
                if file.read(1) or digest.hexdigest() != artifact['blob']['sha256']:
                    raise WorkerError('WORKER_INPUT_HASH_MISMATCH')
            self._inputs[artifact_id] = (path, expected, info.st_dev, info.st_ino, info.st_mtime_ns)

    @staticmethod
    def _open_input(path):
        try:
            before = path.lstat()
            if not _regular(before):
                raise WorkerError('WORKER_INPUT_FILE_INVALID')
            file = path.open('rb', buffering=0)
            after = os.fstat(file.fileno())
            if not _regular(after) or (before.st_dev, before.st_ino) != (after.st_dev, after.st_ino):
                file.close()
                raise WorkerError('WORKER_INPUT_FILE_INVALID')
            return file
        except OSError as error:
            raise WorkerError('WORKER_INPUT_FILE_INVALID') from error

    def _input(self, artifact_id):
        self._check_active()
        if artifact_id not in self._inputs:
            raise WorkerError('WORKER_INPUT_UNDECLARED')
        path, size, device, inode, modified = self._inputs[artifact_id]
        with self._open_input(path) as file:
            info = os.fstat(file.fileno())
            if (info.st_size, info.st_dev, info.st_ino, info.st_mtime_ns) != (size, device, inode, modified):
                raise WorkerError('WORKER_INPUT_CHANGED')
        return path, size

    def input_path(self, artifact_id):
        """Return an exact private staged path for libraries requiring filenames."""
        return self._input(artifact_id)[0]

    def input_bytes(self, artifact_id, maximum_bytes):
        if type(maximum_bytes) is not int or not 0 <= maximum_bytes <= self._maximum_input:
            raise WorkerError('WORKER_INPUT_LIMIT')
        path, size = self._input(artifact_id)
        if size > maximum_bytes:
            raise WorkerError('WORKER_INPUT_LIMIT')
        with self._open_input(path) as file:
            info = os.fstat(file.fileno())
            pinned = self._inputs[artifact_id]
            if (info.st_size, info.st_dev, info.st_ino, info.st_mtime_ns) != pinned[1:]:
                raise WorkerError('WORKER_INPUT_CHANGED')
            data = file.read(size + 1)
        if len(data) != size:
            raise WorkerError('WORKER_INPUT_CHANGED')
        return data

    def new_output(self, kind, media_type):
        with self._lock:
            self._check_active()
            if len(self._outputs) >= self._output_count:
                raise WorkerError('WORKER_OUTPUT_LIMIT')
            token = 'output-' + uuid.uuid4().hex
            declaration = dict(token=token, kind=kind, media_type=media_type, partial=False)
            self._codec.encode('WorkerOutputToken', declaration)
            file = (self._output_directory / token).open('xb', buffering=0)
            output = _Output(self, file)
            self._outputs.append((declaration, output))
            return token, output

    def progress(self, stage_id, completed=None, total=None, *, fraction=None, message=None):
        self._check_active()
        if stage_id not in self._stages:
            raise WorkerError('WORKER_STAGE_INVALID')
        value = dict(fence=self._fence, stage_id=stage_id)
        for key, scalar in (('completed', completed), ('total', total)):
            if scalar is not None:
                if type(scalar) is not int or not 0 <= scalar <= 18446744073709551615:
                    raise WorkerError('WORKER_PROGRESS_INVALID')
                value[key] = str(scalar)
        if fraction is not None: value['fraction'] = fraction
        if message is not None: value['message'] = message
        self._codec.encode('WorkerProgress', value)
        self._emit_progress(value)

    def cancelled(self):
        return self._cancel.is_set()

    def raise_if_cancelled(self):
        if self.cancelled():
            raise WorkerCancelled()

    def _check_active(self):
        if not self._active:
            raise WorkerError('WORKER_CONTEXT_CLOSED')
        self.raise_if_cancelled()

    def _request_cancel(self):
        self._cancel.set()

    def _close_outputs(self):
        """Engine-thread cleanup; disk I/O must never block the session loop."""
        with self._lock:
            for _, output in self._outputs:
                output.close()

    def _finish(self, *, partial):
        # Invalidate future conveniences even when an existing file write is
        # stuck. The host owns closing process handles after forced termination.
        self._active = False
        if not self._lock.acquire(blocking=False):
            if partial:
                return []
            raise WorkerError('WORKER_OUTPUT_BUSY')
        try:
            return [declaration | {'partial': partial} for declaration, _ in self._outputs]
        finally:
            self._lock.release()
