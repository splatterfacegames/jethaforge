"""Generate malformed scalar and aliased-storage regression buffers using generated bindings."""
import json
import struct
import sys
from pathlib import Path
from fixtures import fixtures, runtime_codec
from tools_frontend_contracts import Codec
from tools_frontend_worker.generated.codec import METADATA
import flatbuffers
from ToolsFrontend.Runtime.V1 import WorkerHello as Hello


def field(data, table, index):
    vtable = table - struct.unpack_from('<i', data, table)[0]
    offset = struct.unpack_from('<H', data, vtable + 4 + 2 * index)[0]
    assert offset
    return table + offset


def mutate(data, path, fmt, value):
    result = bytearray(data)
    table = struct.unpack_from('<I', result, 0)[0]
    for index in path[:-1]:
        slot = field(result, table, index)
        table = slot + struct.unpack_from('<I', result, slot)[0]
    struct.pack_into(fmt, result, field(result, table, path[-1]), value)
    return bytes(result)


def alias_hello():
    builder = flatbuffers.Builder(1024)
    obj = Codec(METADATA).object('WorkerHello', fixtures()['WorkerHello'])
    executor = obj.executor.Pack(builder); limits = obj.limits.Pack(builder)
    nonce = builder.CreateString(obj.hostNonce)
    Hello.WorkerHelloStartVersionsVector(builder, 1); builder.PrependUint32(1); versions = builder.EndVector()
    text = builder.CreateString('x' * 1000)
    Hello.WorkerHelloStartCapabilitiesVector(builder, 40000)
    for _ in range(40000): builder.PrependUOffsetTRelative(text)
    capabilities = builder.EndVector()
    Hello.WorkerHelloStart(builder)
    Hello.WorkerHelloAddVersions(builder, versions); Hello.WorkerHelloAddHostNonce(builder, nonce)
    Hello.WorkerHelloAddExecutor(builder, executor); Hello.WorkerHelloAddLimits(builder, limits)
    Hello.WorkerHelloAddCapabilities(builder, capabilities)
    builder.Finish(Hello.WorkerHelloEnd(builder))
    return bytes(builder.Output())


def generate(directory):
    directory = Path(directory); directory.mkdir(parents=True, exist_ok=True)
    samples = fixtures(); cases = []
    def save(name, root, data, external=None):
        assert len(data) <= 1048576
        filename = name + '.bin'; (directory / filename).write_bytes(data)
        case = dict(name=name, root=root, file=filename)
        if external: case['external_registration'] = external
        cases.append(case)
    progress = dict(stage_id='fixture-stage', fraction=0.0)
    for root, value, path in [('WorkerProgress', samples['WorkerProgress'], [4]), ('JobProgress', progress, [3]), ('JobView', samples['JobView'] | {'progress': progress}, [14, 3])]:
        wire = runtime_codec.encode(root, value)
        for label, number in [('nan', float('nan')), ('positive_infinity', float('inf')), ('negative_infinity', float('-inf'))]:
            save(root + '_' + label, root, mutate(wire, path, '<d', number))
    wire = runtime_codec.encode('ArtifactDescriptor', samples['ArtifactDescriptor'] | {'partial': True})
    save('noncanonical_bool', 'ArtifactDescriptor', mutate(wire, [9], '<B', 2))
    raw = Codec(METADATA)
    save('vector_string_limit', 'WorkerHello', raw.encode_json('WorkerHello', samples['WorkerHello'] | {'capabilities': ['x' * 65536]}))
    registration = runtime_codec.registrations['WorkerHello']
    binding = {k: registration[k] for k in ('catalog_revision', 'kind', 'descriptor_sha256', 'root')}
    payload = binding | {'bytes': list(alias_hello())}
    completed = samples['WorkerCompleted'] | {'result': payload, 'diagnostic': payload}
    save('aggregate_alias_budget', 'WorkerCompleted', raw.encode_json('WorkerCompleted', completed))
    external = binding | {'catalog_revision': 'fixture.external/v1', 'kind': 'fixture.external.hello/v1'}
    completed['diagnostic'] = external | {'bytes': payload['bytes']}
    save('aggregate_external_alias_budget', 'WorkerCompleted', raw.encode_json('WorkerCompleted', completed), external)
    (directory / 'manifest.json').write_text(json.dumps(cases, indent=2) + '\n')
    return cases


if __name__ == '__main__':
    generate(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent / 'generated/invalid')
