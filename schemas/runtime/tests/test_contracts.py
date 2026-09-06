import json
import sys
import unittest
import os
from copy import deepcopy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / 'packages/workers/python'), str(ROOT / 'packages/contracts/python')]
from tools_frontend_worker.generated.codec import runtime_codec, RuntimeCodec, METADATA
from tools_frontend_contracts import Codec
from fixtures import fixtures


class RuntimeContracts(unittest.TestCase):
    def test_malformed_wire_and_shared_alias_budget(self):
        directory = Path(os.environ.get('RUNTIME_INVALID_DIR', Path(__file__).parent / 'generated/invalid'))
        for case in json.loads((directory / 'manifest.json').read_text()):
            codec = RuntimeCodec()
            if 'external_registration' in case: codec.register_payload(case['external_registration'], Codec(METADATA))
            with self.subTest(case=case['name']), self.assertRaises(ValueError) as caught:
                codec.decode(case['root'], (directory / case['file']).read_bytes())
            if 'alias_budget' in case['name']: self.assertIn('Apparent', str(caught.exception))
    def test_u64_and_absent_progress(self):
        fixture = fixtures()['WorkerStart']
        for generation in ('9007199254740993', '18446744073709551615'):
            fixture['generation'] = generation
            decoded = runtime_codec.decode('WorkerStart', runtime_codec.encode('WorkerStart', fixture))
            self.assertEqual(decoded['generation'], generation)
            self.assertNotIn('progress', decoded)

    def test_frames_reject_unknown_binding_and_bad_correlation(self):
        samples = fixtures()
        frame = runtime_codec.frame('WorkerStart', samples['WorkerStart'], 'session-1', '1', request_id='start-1')
        self.assertEqual(runtime_codec.decode('WorkerFrame', runtime_codec.encode('WorkerFrame', frame))['request_id'], 'start-1')
        for change in ({'reply_to': 'other'}, {'payload_descriptor': '0' * 64}, {'sequence': '0'}):
            with self.assertRaises(ValueError):
                runtime_codec.encode('WorkerFrame', {**frame, **change})

    def test_truncated_and_identifier(self):
        with self.assertRaises(ValueError):
            runtime_codec.decode('WorkerFrame', bytes(8))

    def test_all_roots_and_progress_presence(self):
        self.assertEqual(set(fixtures()), {item['root'] for item in runtime_codec.catalog()})
        for root, value in fixtures().items():
            data = runtime_codec.encode(root, value)
            self.assertEqual(runtime_codec.encode(root, runtime_codec.decode(root, data)), data)
        progress = fixtures()['WorkerProgress']
        self.assertEqual(runtime_codec.decode('WorkerProgress', runtime_codec.encode('WorkerProgress', progress))['completed'], '0')
        del progress['completed']
        self.assertNotIn('completed', runtime_codec.decode('WorkerProgress', runtime_codec.encode('WorkerProgress', progress)))

    def test_untrusted_capabilities_and_nested_descriptor(self):
        samples = fixtures()
        runtime_codec.validate_ready(samples['WorkerHello'], samples['WorkerReady'])
        ready = deepcopy(samples['WorkerReady']); ready['capabilities'] = ['unregistered']
        with self.assertRaises(ValueError): runtime_codec.validate_ready(samples['WorkerHello'], ready)
        start = deepcopy(samples['WorkerStart']); start['parameters']['descriptor_sha256'] = 'f' * 64
        with self.assertRaises(ValueError): runtime_codec.encode('WorkerStart', start)

    def test_limits_and_noncanonical_u64(self):
        for generation in ('01', '-1', '18446744073709551616', 9007199254740993):
            start = fixtures()['WorkerStart']; start['generation'] = generation
            with self.assertRaises(ValueError): runtime_codec.encode('WorkerStart', start)
        with self.assertRaises(ValueError): runtime_codec.decode('WorkerFrame', bytes(1048577))
        nested = runtime_codec.payload('WorkerPing', {'nonce': 'depth-fixture'})
        for _ in range(20):
            body = fixtures()['WorkerCompleted'] | {'result': nested}
            registration = runtime_codec.registrations['WorkerCompleted']
            nested = {k: registration[k] for k in ('catalog_revision', 'kind', 'descriptor_sha256', 'root')} | {'bytes': list(runtime_codec.raw.encode_json('WorkerCompleted', body))}
        with self.assertRaises(ValueError): runtime_codec.encode('BoundPayload', nested)

    def test_retained_binding_survives_additive_current_schema(self):
        sys.path.insert(0, str(Path(__file__).parent / 'generated/python'))
        codec = RuntimeCodec()
        retained = []
        for version in ('v1', 'v2'):
            metadata = json.loads((Path(__file__).parent / 'generated' / version / 'projection.json').read_text())
            raw = Codec(metadata)
            binding = dict(catalog_revision='fixture.runtime/' + version, kind='fixture.payload/v1', descriptor_sha256=metadata['descriptor_sha256'], root='RetainedRuntimePayload')
            codec.register_payload(binding, raw)
            value = {'value': '18446744073709551615'} | ({'note': 'x' * 2048} if version == 'v2' else {})
            retained.append(binding | {'bytes': list(raw.encode_json('RetainedRuntimePayload', value))})
        for binding in retained:
            decoded = codec.decode('BoundPayload', codec.encode('BoundPayload', binding))
            self.assertEqual(decoded, binding)
        with self.assertRaises(ValueError): codec.encode('BoundPayload', retained[0] | {'descriptor_sha256': '0' * 64})


if __name__ == '__main__':
    unittest.main()
