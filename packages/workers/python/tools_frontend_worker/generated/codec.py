"""Bounded runtime facade over generated BFBS metadata and the shared verifier."""
import copy
import json
import re
import sys
from pathlib import Path

# flatc's absolute package imports are rooted at the generated bundle directory.
DIRECTORY = Path(__file__).resolve().parent
if str(DIRECTORY) not in sys.path:
    sys.path.insert(0, str(DIRECTORY))
from tools_frontend_contracts import Codec

METADATA = json.loads((DIRECTORY / 'metadata.json').read_text())
MAX_BYTES = 1048576


def fail(code):
    raise ValueError(code)


def positive(value):
    return isinstance(value, str) and re.fullmatch(r'[1-9][0-9]*', value) and int(value) <= 18446744073709551615


def flat(value):
    return isinstance(value, str) and re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]{0,254}', value)


def identity(value):
    return isinstance(value, str) and 0 < len(value.encode('utf-8')) <= 255 and not re.search(r'[\x00-\x1f\x7f-\x9f]', value)


def key(value):
    return tuple(value.get(k) for k in ('catalog_revision', 'kind', 'descriptor_sha256', 'root'))


def fresh_budget():
    return {'tables': 0, 'apparent_bytes': 0, 'semantic_tables': 0}


class RuntimeCodec:
    def __init__(self):
        self.limits = dict(max_bytes=MAX_BYTES, max_depth=32, max_string_bytes=1024, string_limits={'message': 4096, 'detail': 4096})
        self.raw = Codec(METADATA, **self.limits)
        self.metadata = self.raw.metadata
        self.registrations = copy.deepcopy(METADATA['runtime_catalog'])
        self.external = {}

    def encode(self, root, value):
        data = self.raw.encode_json(root, value)
        self.decode(root, data)
        return data

    def decode(self, root, data):
        budget = fresh_budget()
        value = self.raw.decode_json(root, data, budget=budget)
        self.validate(root, value, budget=budget)
        return value

    encode_json = encode
    decode_json = decode

    def catalog(self):
        return copy.deepcopy(list(self.registrations.values()))

    def register_payload(self, registration, codec, descriptor_metadata=None):
        if not re.fullmatch(r'[0-9a-f]{64}', registration.get('descriptor_sha256', '')) or not all(key(registration)) or key(registration) in self.external or key(self.registrations.get(registration['root'], {})) == key(registration):
            fail('PAYLOAD_REGISTRATION_INVALID')
        descriptor_metadata = descriptor_metadata if descriptor_metadata is not None else getattr(codec, 'metadata', None)
        if descriptor_metadata is None or descriptor_metadata.get('descriptor_sha256') != registration['descriptor_sha256'] or registration['root'] not in descriptor_metadata['objects']:
            fail('PAYLOAD_METADATA_REQUIRED')
        self.external[key(registration)] = (codec, Codec(descriptor_metadata, **(self.limits | {'max_string_bytes': MAX_BYTES, 'string_limits': {}})))

    def payload(self, root, value):
        r = self.registrations.get(root)
        if r is None:
            fail('SCHEMA_INCOMPATIBLE')
        return {k: r[k] for k in ('catalog_revision', 'kind', 'descriptor_sha256', 'root')} | {'bytes': list(self.encode(root, value))}

    def frame(self, root, value, session_id, sequence, **correlation):
        r = self.registrations.get(root)
        if r is None:
            fail('SCHEMA_INCOMPATIBLE')
        result = dict(protocol_version=1, session_id=session_id, sequence=sequence, kind=r['kind'], payload_catalog_revision=r['catalog_revision'], payload_descriptor=r['descriptor_sha256'], payload=list(self.encode(root, value)), **correlation)
        self.validate('WorkerFrame', result)
        return result

    def validate(self, root, value, depth=0, budget=None):
        if budget is None:
            budget = fresh_budget()
        budget['semantic_tables'] += 1
        if depth >= 32 or budget['semantic_tables'] > 100000:
            fail('WORKER_PROTOCOL_LIMIT')
        definition = METADATA['objects'].get(root)
        if definition is None:
            fail('SCHEMA_INCOMPATIBLE')
        for field in definition['fields']:
            name = field['name']; v = value.get(name)
            if v is None:
                continue
            if field['type']['base_type'] == 'String':
                if len(v.encode('utf-8')) > (4096 if name in ('message', 'detail') else 1024):
                    fail('WORKER_PROTOCOL_LIMIT')
                if (name.endswith('sha256') or name in ('input_descriptor', 'result_descriptor', 'payload_descriptor')) and not re.fullmatch(r'[0-9a-f]{64}', v):
                    fail('INVALID_DIGEST')
            if field['type']['base_type'] == 'Obj':
                self.validate(field['type']['object'], v, depth + 1, budget)
            if field['type']['base_type'] == 'Vector' and field['type']['element'] == 'Obj':
                for item in v:
                    self.validate(field['type']['object'], item, depth + 1, budget)
        if root == 'BoundPayload':
            if len(value['bytes']) > MAX_BYTES:
                fail('WORKER_PROTOCOL_LIMIT')
            builtin = self.registrations.get(value['root'])
            if builtin and key(builtin) == key(value):
                self.validate(value['root'], self.raw.decode_json(value['root'], bytes(value['bytes']), budget=budget, initial_depth=depth + 1), depth + 1, budget)
            elif key(value) in self.external:
                handler, verifier = self.external[key(value)]
                verifier.decode_json(value['root'], bytes(value['bytes']), budget=budget, initial_depth=depth + 1)
                handler.decode_json(value['root'], bytes(value['bytes']))
            else:
                fail('SCHEMA_INCOMPATIBLE')
        if root == 'WorkerFrame':
            if value['protocol_version'] != 1 or not identity(value['session_id']) or not positive(value['sequence']):
                fail('WORKER_FRAME_INVALID')
            r = next((r for r in self.registrations.values() if r['catalog_revision'] == value['payload_catalog_revision'] and r['kind'] == value['kind'] and r['descriptor_sha256'] == value['payload_descriptor'] and r.get('correlation')), None)
            if r is None:
                fail('SCHEMA_INCOMPATIBLE')
            request = value.get('request_id') is not None; reply = value.get('reply_to') is not None
            if (r['correlation'] == 'request' and (not request or reply)) or (r['correlation'] == 'reply' and (not reply or request)) or (r['correlation'] == 'event' and (request or reply)):
                fail('WORKER_CORRELATION_INVALID')
            if (request and not identity(value['request_id'])) or (reply and not identity(value['reply_to'])):
                fail('WORKER_CORRELATION_INVALID')
            nested = self.raw.decode_json(r['root'], bytes(value['payload']), budget=budget, initial_depth=depth + 1)
            self.validate(r['root'], nested, depth + 1, budget)
            if r['root'] == 'WorkerStart' and nested['request_id'] != value['request_id']:
                fail('WORKER_CORRELATION_INVALID')
        if root in ('AttemptFence', 'WorkerStart'):
            if not positive(value['generation']) or not all(identity(value[k]) for k in ('namespace', 'launch_id', 'attempt_id', 'job_id')):
                fail('ATTEMPT_BINDING_INVALID')
        if root.startswith('Worker') and ((root == 'WorkerStart' and not positive(value['controller_epoch'])) or (value.get('fence') and not positive(value['fence']['controller_epoch']))):
            fail('ATTEMPT_BINDING_INVALID')
        if root == 'WorkerStart':
            p = value['parameters']; e = value['executor']
            if p['descriptor_sha256'] != e['input_descriptor'] or p['catalog_revision'] != e['catalog_revision'] or p['kind'] != e['kind']:
                fail('EXECUTOR_BINDING_INVALID')
            if len({v['artifact_id'] for v in value['input_tokens']}) != len(value['input_tokens']):
                fail('INPUT_TOKEN_INVALID')
        if root in ('WorkerInputToken', 'WorkerOutputToken') and not flat(value['token']):
            fail('WORKER_TOKEN_INVALID')
        if root in ('WorkerProgress', 'JobProgress'):
            if value.get('fraction') is not None and not 0 <= value['fraction'] <= 1:
                fail('PROGRESS_INVALID')
            if value.get('completed') is not None and value.get('total') is not None and int(value['completed']) > int(value['total']):
                fail('PROGRESS_INVALID')
        if root == 'JobBudget' and (not all(positive(value[k]) for k in ('wall_time_ms', 'process_memory_bytes', 'scratch_bytes', 'output_bytes')) or not value['output_count'] or not value['max_processes']):
            fail('JOB_BUDGET_INVALID')
        if root == 'WorkerNegotiatedLimits' and (not 8 <= value['frame_bytes'] <= MAX_BYTES or not 0 < value['chunk_bytes'] <= 4194304 or not 0 < value['queue_frames'] <= 8 or not positive(value['heartbeat_interval_ms']) or not positive(value['heartbeat_timeout_ms'])):
            fail('WORKER_LIMITS_INVALID')
        if root == 'WorkerReady' and value['selected_version'] != 1:
            fail('PROTOCOL_INCOMPATIBLE')
        if root == 'WorkerHello' and (1 not in value['versions'] or len(set(value['versions'])) != len(value['versions'])):
            fail('PROTOCOL_INCOMPATIBLE')
        if root == 'RuntimeEvent' and value['stream'] != 'tools.runtime/v1':
            fail('RUNTIME_CURSOR_STREAM_INVALID')
        if root in ('JobView', 'AttemptView') and ((value['observation'] == 5) != (value.get('outcome') is not None)):
            fail('JOB_OUTCOME_INVALID')

    def validate_ready(self, hello, ready):
        hello = self.decode('WorkerHello', self.encode('WorkerHello', hello))
        ready = self.decode('WorkerReady', self.encode('WorkerReady', ready))
        if hello['host_nonce'] != ready['host_nonce'] or ready['selected_version'] not in hello['versions'] or hello['executor'] != ready['executor'] or not set(ready['capabilities']).issubset(hello['capabilities']):
            fail('WORKER_CAPABILITY_MISMATCH')
        if any(ready['limits'][k] > hello['limits'][k] for k in ('frame_bytes', 'chunk_bytes', 'queue_frames')):
            fail('WORKER_CAPABILITY_MISMATCH')
        if any(ready['limits'][k] != hello['limits'][k] for k in ('heartbeat_interval_ms', 'heartbeat_timeout_ms')):
            fail('WORKER_CAPABILITY_MISMATCH')


runtime_codec = RuntimeCodec()
encode = runtime_codec.encode
decode = runtime_codec.decode
