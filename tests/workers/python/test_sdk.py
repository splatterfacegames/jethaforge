import copy
import importlib.util
import io
import math
import queue
import struct
import tempfile
import time
import unittest

from support import CODEC, FENCE, Peer, hello_value, start_value, wire


class FramingTests(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(importlib.util.find_spec('tools_frontend_worker.framing'), 'bounded SDK framing is not implemented')
        from tools_frontend_worker import framing
        self.framing = framing

    def test_fragmented_and_consecutive_frames(self):
        class Fragmented(io.BytesIO):
            def read(self, count=-1):
                return super().read(min(1, count))
        data = wire('WorkerHello', hello_value(), 1, request_id='hello')
        stream = Fragmented(data + data)
        self.assertEqual(self.framing.read_frame(stream), data[4:])
        self.assertEqual(self.framing.read_frame(stream), data[4:])
        self.assertIsNone(self.framing.read_frame(stream))

    def test_size_rejected_before_body_read(self):
        class PrefixOnly:
            def __init__(self, size): self.size = size; self.reads = []
            def read(self, count):
                self.reads.append(count)
                if len(self.reads) != 1: raise AssertionError('read body before size validation')
                return struct.pack('<I', self.size)
        for size in (0, 1, 7, 1048577, 4294967295):
            with self.subTest(size=size):
                stream = PrefixOnly(size)
                with self.assertRaisesRegex(ValueError, 'WORKER_FRAME_SIZE'):
                    self.framing.read_frame(stream)
                self.assertEqual(stream.reads, [4])

    def test_truncated_prefix_and_body(self):
        for data in (b'\x01', b'\x08\x00\x00', struct.pack('<I', 8) + b'123'):
            with self.assertRaisesRegex(ValueError, 'WORKER_TRUNCATED_FRAME'):
                self.framing.read_frame(io.BytesIO(data))

    def test_partial_writes_and_invalid_maximum(self):
        class ShortWriter(io.BytesIO):
            def write(self, data): return super().write(data[:1])
        output = ShortWriter(); self.framing.write_frame(output, b'12345678')
        self.assertEqual(output.getvalue(), b'\x08\x00\x00\x0012345678')
        for maximum in (0, 7, 1048577, True):
            with self.assertRaises(ValueError): self.framing.read_frame(io.BytesIO(), maximum)


class SubprocessTests(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(importlib.util.find_spec('tools_frontend_worker.runner'), 'one-attempt SDK runner is not implemented')
        self.directory = tempfile.TemporaryDirectory()
        self.peers = []

    def tearDown(self):
        for peer in getattr(self, 'peers', []): peer.close()
        if hasattr(self, 'directory'): self.directory.cleanup()

    def peer(self, mode='echo'):
        result = Peer(self.directory.name, mode); self.peers.append(result); return result

    def test_fragmented_handshake_echo_candidate(self):
        peer = self.peer(); peer.hello(fragment=True); peer.start()
        terminal, _ = peer.terminal()
        self.assertEqual(terminal[0], 'WorkerCompleted')
        self.assertEqual(CODEC.decode('WorkerPing', bytes(terminal[1]['result']['bytes'])), {'nonce': 'echo'})
        self.assertEqual(peer.process.wait(timeout=4), 0)
        self.assertIsNone(peer.read())

    def test_misbound_hello_refuses_without_fabricated_fence(self):
        peer = self.peer(); hello = copy.deepcopy(hello_value()); hello['executor']['bundle_sha256'] = 'f' * 64
        peer.send('WorkerHello', hello, request_id='hello')
        peer.await_started()
        self.assertIsNone(peer.read()); self.assertNotEqual(peer.process.wait(timeout=4), 0)
        self.assertIn(b'WORKER_EXECUTOR_MISMATCH', peer.stderr_bytes())

    def test_unknown_capabilities_are_not_advertised(self):
        peer = self.peer(); hello = copy.deepcopy(hello_value()); hello['capabilities'].append('kill_process_tree')
        ready = peer.hello(hello)
        self.assertNotIn('kill_process_tree', ready[1]['capabilities'])
        peer.start(); peer.terminal()

    def test_start_budget_and_exact_parameter_binding(self):
        for field, value, code in [('wall_time_ms', '900001', 'WORKER_BUDGET_LIMIT')]:
            peer = self.peer(); peer.hello(); start = start_value(); start['budget'][field] = value
            peer.start(start); terminal, _ = peer.terminal()
            self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], code)

    def test_start_before_hello_has_no_terminal(self):
        peer = self.peer(); peer.start(); peer.await_started(); self.assertIsNone(peer.read())
        self.assertNotEqual(peer.process.wait(timeout=4), 0)

    def test_replay_out_of_order_and_session_change(self):
        for sequence, session in [(2, 'session'), (1, 'session'), (3, 'other')]:
            with self.subTest(sequence=sequence, session=session):
                peer = self.peer('wait_cancel'); peer.hello(); peer.start()
                peer.send('WorkerPing', {'nonce': 'p', 'fence': FENCE}, sequence=sequence, session=session, request_id='ping')
                terminal, _ = peer.terminal()
                self.assertEqual(terminal[0], 'WorkerFailed')
                self.assertIn(terminal[1]['code'], ('WORKER_SEQUENCE_INVALID', 'WORKER_SESSION_MISMATCH'))

    def test_fresh_ping_exact_fence_and_reused_nonce(self):
        peer = self.peer('wait_cancel'); peer.hello(); peer.start()
        ping = {'nonce': 'fresh', 'fence': FENCE}
        peer.send('WorkerPing', ping, request_id='ping1')
        pong = peer.read(); self.assertEqual(pong[0], 'WorkerPong'); self.assertEqual(pong[1], ping); self.assertEqual(pong[2]['reply_to'], 'ping1')
        peer.send('WorkerPing', ping, request_id='ping2')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_REPLAY')

    def test_stale_cancel_is_rejected(self):
        peer = self.peer('wait_cancel'); peer.hello(); peer.start()
        fence = FENCE | {'generation': '1'}
        peer.send('WorkerCancel', {'fence': fence, 'control_operation_id': 'cancel'}, request_id='cancel-request')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_ATTEMPT_MISMATCH')

    def test_cooperative_cancel_replies_once_to_start(self):
        peer = self.peer('wait_cancel'); peer.hello(); peer.start()
        peer.send('WorkerCancel', {'fence': FENCE, 'control_operation_id': 'cancel'}, request_id='cancel-request')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerCancelled')
        self.assertNotEqual(peer.process.wait(timeout=4), 0); self.assertIsNone(peer.read())

    def test_uncooperative_cancel_reports_limit_without_stopped_claim(self):
        peer = self.peer('uncooperative'); peer.hello(); peer.start(); beginning = time.monotonic()
        peer.send('WorkerCancel', {'fence': FENCE, 'control_operation_id': 'cancel'}, request_id='cancel-request')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_CANCEL_LIMIT')
        self.assertLess(time.monotonic() - beginning, 2)
        self.assertNotEqual(peer.process.wait(timeout=4), 0)

    def test_blocked_output_does_not_block_cancel_limit_observation(self):
        peer = self.peer('blocked_output'); peer.hello(); peer.start()
        self.assertEqual(peer.read()[0], 'WorkerProgress')
        peer.send('WorkerCancel', {'fence': FENCE, 'control_operation_id': 'cancel'}, request_id='cancel')
        terminal, _ = peer.terminal(timeout=2)
        self.assertEqual(terminal[1]['code'], 'WORKER_CANCEL_LIMIT')
        self.assertEqual(terminal[1].get('outputs', []), [])
        self.assertNotEqual(peer.process.wait(timeout=4), 0)

    def test_heartbeat_expiry(self):
        peer = self.peer('uncooperative'); peer.hello(); peer.start()
        terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_HEARTBEAT_TIMEOUT')

    def test_exception_is_bounded_and_stdout_logging_is_not_protocol(self):
        peer = self.peer('exception'); peer.hello(); peer.start()
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_ENGINE_FAILED')
        self.assertLessEqual(len(terminal[1].get('detail', '').encode()), 4096)
        self.assertNotEqual(peer.process.wait(timeout=4), 0)
        self.assertNotIn(b'Traceback', peer.stderr_bytes())

    def test_progress_flood_preserves_terminal(self):
        peer = self.peer('progress'); peer.hello(); peer.start()
        terminal, events = peer.terminal(heartbeat=True); self.assertEqual(terminal[0], 'WorkerCompleted')
        self.assertLessEqual(len(events), 15)
        for event in events:
            self.assertEqual(event[0], 'WorkerProgress'); self.assertEqual(event[1]['fence'], FENCE)

    def test_nonfinite_progress_fails_before_wire(self):
        peer = self.peer('nonfinite'); peer.hello(); peer.start()
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed')

    def test_raw_malformed_and_truncated_subprocess_frames(self):
        for data in (struct.pack('<I', 4294967295), b'\x01', struct.pack('<I', 12) + b'bad', struct.pack('<I', 8) + b'notframe'):
            with self.subTest(data=data):
                peer = self.peer(); peer.raw(data); peer.process.stdin.close()
                peer.await_started()
                self.assertIsNone(peer.read()); self.assertNotEqual(peer.process.wait(timeout=4), 0)
                expected = b'WORKER_FRAME_SIZE' if data == b'\xff' * 4 else b'WORKER_FRAME_INVALID' if data.endswith(b'notframe') else b'WORKER_TRUNCATED_FRAME'
                self.assertIn(expected, peer.stderr_bytes())

    def test_cold_malformed_frame_allows_bounded_bootstrap_before_rejection(self):
        peer = self.peer('delayed_bootstrap')
        peer.raw(struct.pack('<I', 4294967295)); peer.process.stdin.close()
        peer.await_started()
        self.assertIsNone(peer.read()); self.assertEqual(peer.process.wait(timeout=4), 2)
        self.assertIn(b'WORKER_FRAME_SIZE', peer.stderr_bytes())
        self.assertGreater(peer.phases['runner_enter'][0], 4)
        self.assertLess(peer.phases['runner_return'][0] - peer.phases['runner_enter'][0], 4)

    def test_bootstrap_stderr_cannot_block_malformed_rejection(self):
        peer = self.peer('stderr_bootstrap')
        peer.raw(struct.pack('<I', 4294967295)); peer.process.stdin.close()
        peer.await_started()
        self.assertIsNone(peer.read()); self.assertEqual(peer.process.wait(timeout=4), 2)
        self.assertIn(b'WORKER_FRAME_SIZE', peer.stderr_bytes())
        self.assertGreater(peer.stderr_total, 65536)
        self.assertLessEqual(len(peer.stderr_tail), 65536)

    def test_bootstrap_allowance_does_not_extend_post_start_rejection_deadline(self):
        peer = self.peer('gated_rejection')
        peer.raw(struct.pack('<I', 4294967295)); peer.process.stdin.close(); peer.await_started()
        try:
            with self.assertRaises(queue.Empty): peer.read()
            self.assertIsNone(peer.process.poll())
        finally:
            (peer.outputs / 'fixture-release-read').touch()
        self.assertIsNone(peer.read()); self.assertEqual(peer.process.wait(timeout=4), 2)
        self.assertIn(b'WORKER_FRAME_SIZE', peer.stderr_bytes())

    def test_duplicate_start_and_unexpected_reply_kind(self):
        for root in ('WorkerStart', 'WorkerPong'):
            with self.subTest(root=root):
                peer = self.peer('wait_cancel'); peer.hello(); peer.start()
                if root == 'WorkerStart':
                    value = start_value(); value['request_id'] = 'start-again'
                    peer.send(root, value, request_id='start-again')
                else:
                    peer.send(root, {'nonce': 'fabricated', 'fence': FENCE}, reply_to='never-sent')
                terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_MESSAGE_UNEXPECTED')

    def test_missing_active_ping_fence_does_not_refresh_liveness(self):
        peer = self.peer('wait_cancel'); peer.hello(); peer.start()
        peer.send('WorkerPing', {'nonce': 'missing-fence'}, request_id='ping')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_ATTEMPT_MISMATCH')

    def test_wire_nonfinite_and_mismatched_descriptor_fail_before_dispatch(self):
        for scalar in (float('nan'), float('inf'), float('-inf'), None):
            with self.subTest(scalar=scalar):
                peer = self.peer('wait_cancel'); peer.hello(); peer.start()
                frame = CODEC.frame('WorkerProgress', {'fence': FENCE, 'stage_id': 'echo', 'fraction': 0.0}, 'session', '3')
                if scalar is None:
                    frame['payload_descriptor'] = 'f' * 64
                else:
                    body = bytearray(frame['payload']); table = struct.unpack_from('<I', body, 0)[0]
                    vtable = table - struct.unpack_from('<i', body, table)[0]
                    offset = struct.unpack_from('<H', body, vtable + 4 + 2 * 4)[0]
                    self.assertNotEqual(offset, 0); struct.pack_into('<d', body, table + offset, scalar)
                    frame['payload'] = list(body)
                body = CODEC.raw.encode_json('WorkerFrame', frame)
                peer.raw(struct.pack('<I', len(body)) + body)
                terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_FRAME_INVALID')

    def test_wall_time_limit_is_distinct_from_heartbeat(self):
        peer = self.peer('uncooperative'); peer.hello(); start = start_value(); start['budget']['wall_time_ms'] = '150'
        peer.start(start); terminal, _ = peer.terminal(heartbeat=True)
        self.assertEqual(terminal[1]['code'], 'WORKER_WALL_TIME_LIMIT')

    def test_large_candidate_becomes_bounded_failure(self):
        peer = self.peer('large_result'); hello = copy.deepcopy(hello_value()); hello['limits']['frame_bytes'] = 1400
        peer.hello(hello); peer.start()
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_RESULT_LIMIT')

    def test_progress_must_fit_negotiated_frame_without_killing_writer(self):
        peer = self.peer('large_progress'); hello = copy.deepcopy(hello_value()); hello['limits']['frame_bytes'] = 1400
        peer.hello(hello); peer.start()
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_PROGRESS_LIMIT')

    def test_sequence_gaps_are_permitted_and_request_replay_is_rejected(self):
        peer = self.peer('wait_cancel'); peer.hello(); peer.start()
        peer.send('WorkerPing', {'nonce': 'first', 'fence': FENCE}, sequence=100, request_id='unique')
        self.assertEqual(peer.read()[0], 'WorkerPong')
        peer.send('WorkerPing', {'nonce': 'new-nonce', 'fence': FENCE}, sequence=101, request_id='unique')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_REPLAY')

    def test_handshake_deadline_and_request_budget(self):
        peer = self.peer('short_handshake'); self.assertIsNone(peer.read(15))
        self.assertNotEqual(peer.process.wait(timeout=4), 0)
        self.assertIn(b'WORKER_READY_TIMEOUT', peer.stderr_bytes())
        peer = self.peer('request_limit'); peer.hello(); peer.start()
        for index in range(2):
            peer.send('WorkerPing', {'nonce': str(index), 'fence': FENCE}, request_id='ping' + str(index))
            self.assertEqual(peer.read()[0], 'WorkerPong')
        peer.send('WorkerPing', {'nonce': 'exhausted', 'fence': FENCE}, request_id='ping-limit')
        terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_PROTOCOL_LIMIT')

    def test_reused_cancel_and_unnegotiated_capability(self):
        for capabilities in ([], ['progress', 'cooperative_cancel']):
            peer = self.peer('uncooperative'); hello = copy.deepcopy(hello_value()); hello['capabilities'] = capabilities
            peer.hello(hello); peer.start()
            cancel = {'fence': FENCE, 'control_operation_id': 'cancel'}
            peer.send('WorkerCancel', cancel, request_id='cancel-1')
            if capabilities: peer.send('WorkerCancel', cancel, request_id='cancel-2')
            terminal, _ = peer.terminal()
            self.assertEqual(terminal[1]['code'], 'WORKER_REPLAY' if capabilities else 'WORKER_CAPABILITY_UNAVAILABLE')

    def test_protocol_flood_is_bounded(self):
        peer = self.peer('wait_cancel'); peer.hello(); peer.start()
        peer.send('WorkerPing', {'nonce': 'started', 'fence': FENCE}, request_id='started')
        self.assertEqual(peer.read()[0], 'WorkerPong')
        data = b''.join(wire('WorkerPing', {'nonce': str(index), 'fence': FENCE}, index + 4, request_id='flood' + str(index)) for index in range(100))
        try: peer.raw(data)
        except BrokenPipeError: pass
        terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], 'WORKER_PROTOCOL_LIMIT')


if __name__ == '__main__': unittest.main()
