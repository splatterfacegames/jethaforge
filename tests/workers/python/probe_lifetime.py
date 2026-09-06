"""Measure malformed-frame startup, rejection, exit and EOF independently.

Diagnostic utility only. Fixed fixture launch, no SDK timeout overrides.
"""
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[3]


def probe(data, mode='echo'):
    with tempfile.TemporaryDirectory() as name:
        inputs = Path(name) / 'inputs'; outputs = Path(name) / 'outputs'; inputs.mkdir(); outputs.mkdir()
        env = os.environ | {'WORKER_FIXTURE_TRACE': '1', 'PYTHONPATH': os.pathsep.join([str(ROOT / 'packages/workers/python'), str(ROOT / 'packages/contracts/python')])}
        beginning = time.monotonic(); events = []
        def record(label): events.append((round(time.monotonic() - beginning, 6), label))
        process = subprocess.Popen([sys.executable, '-u', str(Path(__file__).with_name('fixture_worker.py')), mode, str(inputs), str(outputs)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
        record('spawn_return')
        def stdout():
            value = process.stdout.read()
            record('stdout_eof bytes=' + str(len(value)))
        def stderr():
            diagnostic_bytes = 0
            for line in iter(process.stderr.readline, b''):
                if line.startswith(b'FIXTURE_BOOTSTRAP_DIAGNOSTIC'):
                    diagnostic_bytes += len(line)
                else:
                    record('stderr ' + line.decode('utf-8', 'replace').strip())
            if diagnostic_bytes: record('bootstrap_diagnostic_bytes=' + str(diagnostic_bytes))
            record('stderr_eof')
        threads = [threading.Thread(target=stdout), threading.Thread(target=stderr)]
        for thread in threads: thread.start()
        process.stdin.write(data); process.stdin.close(); record('stdin_closed')
        try:
            process.wait(timeout=15); record('process_exit status=' + str(process.returncode))
        except subprocess.TimeoutExpired:
            record('process_exit_timeout'); process.kill(); process.wait(timeout=4)
        for thread in threads: thread.join(timeout=1)
        for stream in (process.stdout, process.stderr): stream.close()
        print('INPUT', data.hex(), 'EVENTS', sorted(events), flush=True)


if __name__ == '__main__':
    for payload in (struct.pack('<I', 4294967295), b'\x01', struct.pack('<I', 12) + b'bad', struct.pack('<I', 8) + b'notframe'):
        probe(payload, sys.argv[1] if len(sys.argv) > 1 else 'echo')
