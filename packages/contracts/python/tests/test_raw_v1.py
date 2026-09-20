"""The captured raw-codec/v1 module verifies and dispatches without imports."""
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'packages' / 'contracts' / 'python'))
sys.path.insert(0, str(ROOT / 'packages' / 'contracts' / 'python' / 'raw_fixture'))

from tools_frontend_contracts.releases import raw_v1  # noqa: E402
from flatbuffers import Builder  # noqa: E402
from App.Fixture.V1 import RawFixture, FixtureCheck  # noqa: E402

METADATA = json.loads(
    (ROOT / 'schemas' / 'common' / 'tests' / 'generated' / 'projection.json').read_text())


def fixture_bytes(samples=None):
    builder = Builder(1024)
    required_samples = RawFixture.RawFixtureCreateRequiredSamplesVector(builder, [1.0, -0.0, 1.7976931348623157e308])
    name = builder.CreateString('fixture')
    samples = None if samples is None else RawFixture.RawFixtureCreateSamplesVector(builder, samples)
    RawFixture.Start(builder)
    RawFixture.AddReading(builder, -0.0)
    if samples is not None:
        RawFixture.AddSamples(builder, samples)
    RawFixture.AddId(builder, (1 << 64) - 1)
    RawFixture.AddFlag(builder, True)
    RawFixture.AddState(builder, FixtureCheck.FixtureCheck.Ready)
    RawFixture.AddRequiredSamples(builder, required_samples)
    RawFixture.AddRequiredName(builder, name)
    builder.Finish(RawFixture.End(builder), file_identifier=b'TFX1')
    return bytes(builder.Output())


def verify_entry(root, data, limits, budget, depth):
    return raw_v1.verify(METADATA, root, data, limits, budget, depth)


class RawV1Tests(unittest.TestCase):
    def test_captured_verify_and_dispatch(self):
        data = fixture_bytes([2.0])
        budget = {'tables': 0, 'apparent_bytes': 0}
        raw_v1.verify(METADATA, 'RawFixture', data, budget=budget)
        self.assertGreater(budget['tables'], 0)
        dispatch = raw_v1.RawPayloadDispatch(
            [raw_v1.RegisteredRawCodec(METADATA, verify_entry)])
        dispatch.verify_with_budget(
            {'catalog_revision': 'tools.fixtures/v1', 'kind': 'fixture.raw/v1',
             'descriptor_sha256': METADATA['descriptor_sha256'], 'root': 'RawFixture'},
            data)
        with self.assertRaises(ValueError):
            dispatch.verify_with_budget(
                {'catalog_revision': 'tools.fixtures/v1', 'kind': 'fixture.raw/v2',
                 'descriptor_sha256': METADATA['descriptor_sha256'], 'root': 'RawFixture'},
                data)

    def test_captured_presence_probe(self):
        with_vec = fixture_bytes([])
        without = fixture_bytes()
        import struct
        table = struct.unpack_from('<I', with_vec, 0)[0]
        self.assertTrue(raw_v1.table_field_present(with_vec, table, 1))
        self.assertFalse(raw_v1.table_field_present(without, struct.unpack_from('<I', without, 0)[0], 1))
        corrupt = bytearray(fixture_bytes([1]))
        corrupt[4] = 0x58
        with self.assertRaises(ValueError):
            raw_v1.verify(METADATA, 'RawFixture', corrupt)


if __name__ == '__main__':
    unittest.main()
