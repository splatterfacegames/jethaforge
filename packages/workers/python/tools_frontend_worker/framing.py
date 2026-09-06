"""Bounded u32 little-endian framing. Bodies are generated WorkerFrame buffers."""
import struct

MAX_FRAME_BYTES = 1_048_576
MIN_FRAME_BYTES = 8


class WorkerError(ValueError):
    """Stable SDK failure code, safe to put in a generated failure observation."""
    def __init__(self, code):
        self.code = code
        super().__init__(code)


def _maximum(maximum):
    if type(maximum) is not int or not MIN_FRAME_BYTES <= maximum <= MAX_FRAME_BYTES:
        raise WorkerError('WORKER_FRAME_SIZE')


def _exact(reader, size, *, clean_eof=False):
    chunks = bytearray()
    while len(chunks) < size:
        chunk = reader.read(size - len(chunks))
        if chunk is None:
            raise WorkerError('WORKER_STREAM_INVALID')
        if not chunk:
            if clean_eof and not chunks:
                return None
            raise WorkerError('WORKER_TRUNCATED_FRAME')
        if len(chunk) > size - len(chunks):
            raise WorkerError('WORKER_STREAM_INVALID')
        chunks.extend(chunk)
    return bytes(chunks)


def read_frame(reader, maximum=MAX_FRAME_BYTES):
    """Return a bounded body, or None only for clean EOF between frames."""
    _maximum(maximum)
    prefix = _exact(reader, 4, clean_eof=True)
    if prefix is None:
        return None
    size = struct.unpack('<I', prefix)[0]
    if not MIN_FRAME_BYTES <= size <= maximum:
        raise WorkerError('WORKER_FRAME_SIZE')
    return _exact(reader, size)


def write_frame(writer, body, maximum=MAX_FRAME_BYTES):
    """Write and flush a complete prefix/body, including to short-write streams."""
    _maximum(maximum)
    if not MIN_FRAME_BYTES <= len(body) <= maximum:
        raise WorkerError('WORKER_FRAME_SIZE')
    for data in (struct.pack('<I', len(body)), body):
        remaining = memoryview(data)
        while remaining:
            count = writer.write(remaining)
            if type(count) is not int or count <= 0 or count > len(remaining):
                raise WorkerError('WORKER_STREAM_INVALID')
            remaining = remaining[count:]
    writer.flush()
