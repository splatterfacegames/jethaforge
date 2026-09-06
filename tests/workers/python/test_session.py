"""Deterministic session scheduling test alongside the actual pipe suite."""
import io
import tempfile
import threading
import time
import unittest
from pathlib import Path

from support import BINDING, CODEC, EXECUTOR, FENCE, hello_value, start_value, wire
from tools_frontend_worker import ExecutorRegistration, PayloadBinding, RunnerConfig, WorkerError, WorkerProfile, WorkerRegistry
from tools_frontend_worker.runner import _Session


class SchedulingTests(unittest.TestCase):
    def test_completed_callback_is_not_starved_by_valid_control_traffic(self):
        class IdleReader:
            def __init__(self): self.release = threading.Event()
            def read(self, count): self.release.wait(); return b''
        class AlwaysReadyControls:
            """A receive queue that is never empty; no malformed frames or flood."""
            maxsize = 8
            def __init__(self): self.index = 0
            def get(self, timeout):
                self.index += 1
                time.sleep(.001)
                if self.index == 1: return wire('WorkerHello', hello_value(), 1, request_id='hello')[4:]
                if self.index == 2: return wire('WorkerStart', start_value(), 2, request_id='start')[4:]
                return wire('WorkerPing', {'nonce': str(self.index), 'fence': FENCE}, self.index, request_id=str(self.index))[4:]
            def put_nowait(self, body): pass
        with tempfile.TemporaryDirectory() as directory:
            inputs = Path(directory) / 'inputs'; outputs = Path(directory) / 'outputs'; inputs.mkdir(); outputs.mkdir()
            payload = PayloadBinding(BINDING, CODEC)
            registration = ExecutorRegistration(EXECUTOR, payload, payload, lambda context, value: value)
            registry = WorkerRegistry([registration], config=RunnerConfig(inputs, outputs, WorkerProfile(max_requests=64)))
            reader = IdleReader(); session = _Session(registry, reader, io.BytesIO())
            session.incoming = AlwaysReadyControls()
            try:
                try: result = session.loop()
                except WorkerError as error: result = error.code
                self.assertEqual(result, 0)
            finally:
                session.reader_stop.set(); session.negotiated.set(); reader.release.set(); session.outbound.close()


if __name__ == '__main__': unittest.main()
