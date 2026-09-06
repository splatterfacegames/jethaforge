import copy
import hashlib
import importlib.util
import os
import tempfile
import unittest
from pathlib import Path

from support import CODEC, Peer, start_value


class ContextTests(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(importlib.util.find_spec('tools_frontend_worker.context'), 'bounded engine context is not implemented')
        self.directory = tempfile.TemporaryDirectory(); self.peers = []

    def tearDown(self):
        for peer in getattr(self, 'peers', []): peer.close()
        if hasattr(self, 'directory'): self.directory.cleanup()

    def peer(self, mode='input'):
        peer = Peer(self.directory.name, mode); self.peers.append(peer); return peer

    def input_start(self, peer):
        data = b'original immutable fixture input\x00\xff'
        (peer.inputs / 'grant-1').write_bytes(data)
        start = start_value()
        start['artifacts'] = [{'key': {'namespace': 'sdk-test', 'artifact_id': 'artifact'}, 'blob': {'sha256': hashlib.sha256(data).hexdigest(), 'byte_count': str(len(data))}}]
        start['input_tokens'] = [{'artifact_id': 'artifact', 'token': 'grant-1'}]
        return start, data

    def test_exact_input_and_private_candidate_output(self):
        peer = self.peer(); start, data = self.input_start(peer); peer.hello(); peer.start(start)
        terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerCompleted')
        self.assertEqual(len(terminal[1]['outputs']), 1)
        declaration = terminal[1]['outputs'][0]
        self.assertRegex(declaration['token'], r'^output-[0-9a-f]{32}$')
        self.assertEqual((peer.outputs / declaration['token']).read_bytes(), data)
        self.assertEqual((peer.inputs / 'grant-1').read_bytes(), data)
        self.assertFalse(declaration['partial'])
        self.assertNotIn('claimed_sha256', declaration)

    def test_input_grant_mismatch_and_hash_mismatch(self):
        for mutate in (
            lambda value: value['input_tokens'].clear(),
            lambda value: value['artifacts'][0]['key'].update(namespace='other'),
            lambda value: value['artifacts'][0]['blob'].update(sha256='0' * 64),
            lambda value: value['artifacts'].append(copy.deepcopy(value['artifacts'][0])),
        ):
            with self.subTest(mutate=mutate):
                peer = self.peer(); start, _ = self.input_start(peer); mutate(start); peer.hello(); peer.start(start)
                terminal, _ = peer.terminal(); self.assertEqual(terminal[0], 'WorkerFailed'); self.assertTrue(terminal[1]['code'].startswith('WORKER_INPUT_'))

    def test_hardlinked_input_is_rejected(self):
        peer = self.peer(); start, _ = self.input_start(peer)
        os.link(peer.inputs / 'grant-1', Path(self.directory.name) / 'alias')
        peer.hello(); peer.start(start); terminal, _ = peer.terminal()
        self.assertEqual(terminal[1]['code'], 'WORKER_INPUT_FILE_INVALID')

    def test_output_bytes_are_charged_before_write(self):
        peer = self.peer('huge_output'); peer.hello(); peer.start(); terminal, _ = peer.terminal()
        self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_OUTPUT_LIMIT')
        self.assertEqual(sum(p.stat().st_size for p in peer.outputs.iterdir()), 0)
        self.assertTrue(all(output['partial'] for output in terminal[1].get('outputs', [])))

    def test_output_count_aggregate_and_closed_handle(self):
        for mode, count, maximum in [('output_count', 1, 1024), ('aggregate_output', 2, 1024)]:
            peer = self.peer(mode); peer.hello(); start = start_value(); start['budget']['output_count'] = count
            peer.start(start); terminal, _ = peer.terminal()
            self.assertEqual(terminal[1]['code'], 'WORKER_OUTPUT_LIMIT')
            self.assertLessEqual(sum(p.stat().st_size for p in peer.outputs.iterdir()), maximum)
        peer = self.peer('closed_output'); peer.hello(); peer.start(); terminal, _ = peer.terminal()
        self.assertEqual(terminal[0], 'WorkerFailed')

    def test_readonly_context_grants_and_read_limit(self):
        for mode, code in [('unknown_input', 'WORKER_INPUT_UNDECLARED'), ('limited_input', 'WORKER_INPUT_LIMIT'), ('readonly_context', 'WORKER_ENGINE_FAILED')]:
            peer = self.peer(mode); start, _ = self.input_start(peer); peer.hello(); peer.start(start)
            terminal, _ = peer.terminal(); self.assertEqual(terminal[1]['code'], code)

    def test_profile_hard_caps_and_private_roots(self):
        from tools_frontend_worker import WorkerProfile, RunnerConfig
        for kwargs in ({'frame_bytes': 1048577}, {'wall_time_ms': 900001}, {'queue_frames': 9}, {'max_requests': 0}, {'heartbeat_interval_ms': True}):
            with self.assertRaisesRegex(ValueError, 'WORKER_CONFIGURATION_INVALID'): WorkerProfile(**kwargs)
        peer = self.peer()
        with self.assertRaisesRegex(ValueError, 'WORKER_DIRECTORY_INVALID'): RunnerConfig(peer.inputs, peer.inputs)

    def test_invalid_engine_error_code_is_bounded_failure(self):
        peer = self.peer('bad_error'); peer.hello(); peer.start(); terminal, _ = peer.terminal()
        self.assertEqual(terminal[0], 'WorkerFailed'); self.assertEqual(terminal[1]['code'], 'WORKER_ENGINE_FAILED')

    def test_actual_read_handle_rechecks_verified_input_identity(self):
        from tools_frontend_worker import RunnerConfig, WorkerContext
        peer = self.peer(); start, data = self.input_start(peer)
        context = WorkerContext(start, RunnerConfig(peer.inputs, peer.outputs), CODEC, frozenset(), lambda _: None)
        original = context._open_input
        reads = 0
        def replace_before_second_open(path):
            nonlocal reads
            reads += 1
            if reads == 2:
                replacement = peer.inputs / 'replacement'; replacement.write_bytes(b'Z' * len(data)); replacement.replace(path)
            return original(path)
        context._open_input = replace_before_second_open
        with self.assertRaisesRegex(ValueError, 'WORKER_INPUT_CHANGED'):
            context.input_bytes('artifact', 1024)

    def test_builtin_binding_must_still_have_exact_codec_metadata(self):
        from tools_frontend_worker import ExecutorRegistration, PayloadBinding, RunnerConfig, WorkerRegistry
        from support import BINDING, EXECUTOR
        class WrongCodec:
            metadata = {'descriptor_sha256': 'f' * 64, 'objects': {}}
            def encode_json(self, root, value): return CODEC.encode_json(root, value)
            def decode_json(self, root, value): return CODEC.decode_json(root, value)
        peer = self.peer()
        payload = PayloadBinding(BINDING, WrongCodec())
        registration = ExecutorRegistration(EXECUTOR, payload, payload, lambda context, parameters: parameters)
        with self.assertRaisesRegex(ValueError, 'WORKER_REGISTRATION_INVALID'):
            WorkerRegistry([registration], config=RunnerConfig(peer.inputs, peer.outputs))


if __name__ == '__main__': unittest.main()
