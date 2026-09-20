"""Additive raw verifier + immutable payload dispatch against generated fixtures."""
import json
import struct
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
# The fixture namespace `App.Fixture` must resolve before contracts/python's `App`.
sys.path[:0] = [
    str(ROOT / 'packages/contracts/python/raw_fixture'),
    str(ROOT / 'packages/contracts/python'),
]
import flatbuffers
from tools_frontend_contracts import Codec, RawPayloadDispatch, RegisteredRawCodec
from tools_frontend_contracts.raw import table_field_present, verify
from App.Fixture.V1 import RawFixture, RawFixtureSibling

METADATA = json.loads(
    (ROOT / 'packages/contracts/python/raw_fixture/metadata.json').read_text())


def codec():
    return Codec(METADATA)


def fixture_bytes(samples=None):
    builder = flatbuffers.Builder(1024)
    required = RawFixture.RawFixtureCreateRequiredSamplesVector(builder, [1.0, -0.0, sys.float_info.max])
    name = builder.CreateString('fixture')
    samples_offset = None if samples is None else RawFixture.RawFixtureCreateSamplesVector(builder, samples)
    RawFixture.Start(builder)
    RawFixture.AddReading(builder, -0.0)
    if samples_offset is not None:
        RawFixture.AddSamples(builder, samples_offset)
    RawFixture.AddId(builder, 2**64 - 1)
    RawFixture.AddFlag(builder, True)
    RawFixture.AddState(builder, 1)
    RawFixture.AddRequiredSamples(builder, required)
    RawFixture.AddRequiredName(builder, name)
    builder.Finish(RawFixture.End(builder), file_identifier=b'TFX1')
    return bytes(builder.Output())


def sibling_bytes():
    builder = flatbuffers.Builder(1024)
    required = RawFixtureSibling.RawFixtureSiblingCreateRequiredSamplesVector(builder, [0.5])
    RawFixtureSibling.Start(builder)
    RawFixtureSibling.AddReading(builder, 1.0)
    RawFixtureSibling.AddRequiredSamples(builder, required)
    builder.Finish(RawFixtureSibling.End(builder))
    return bytes(builder.Output())


def binding(root):
    return {
        'catalog_revision': 'tools.fixtures/v1',
        'kind': 'fixture.raw/v1' if root == 'RawFixture' else 'fixture.sibling/v1',
        'descriptor_sha256': METADATA['descriptor_sha256'],
        'root': root,
    }


def entry(root, data, limits, budget, depth):
    codec().verify_root_with_budget(root, data, limits, budget, depth)


def table_offset(data):
    return struct.unpack_from('<I', data, 0)[0]


class RawVerifier(unittest.TestCase):
    def test_accepts_generated_fixture_bytes(self):
        codec().verify_root('RawFixture', fixture_bytes())
        codec().verify_root('RawFixtureSibling', sibling_bytes())

    def test_checks_root_identifier(self):
        data = bytearray(fixture_bytes())
        data[4] = ord('X')
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', bytes(data))
        codec().verify_root('RawFixtureSibling', sibling_bytes())
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', sibling_bytes())

    def test_enum_membership_on_scalar_and_vector_elements(self):
        builder = flatbuffers.Builder(1024)
        required = RawFixture.RawFixtureCreateRequiredSamplesVector(builder, [1.0])
        name = builder.CreateString('x')
        states = RawFixture.RawFixtureCreateStatesVector(builder, [1, 7])
        RawFixture.Start(builder)
        RawFixture.AddState(builder, 9)
        RawFixture.AddStates(builder, states)
        RawFixture.AddRequiredSamples(builder, required)
        RawFixture.AddRequiredName(builder, name)
        builder.Finish(RawFixture.End(builder), file_identifier=b'TFX1')
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', bytes(builder.Output()))

    def test_absent_required_malformed_and_nonfinite(self):
        builder = flatbuffers.Builder(1024)
        name = builder.CreateString('x')
        RawFixture.Start(builder)
        RawFixture.AddRequiredName(builder, name)
        builder.Finish(RawFixture.End(builder), file_identifier=b'TFX1')
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', bytes(builder.Output()))
        data = bytearray(fixture_bytes())
        table = table_offset(data)
        vtable = table - struct.unpack_from('<i', data, table)[0]
        flag_at = table + struct.unpack_from('<H', data, vtable + 4 + 4 * 2)[0]
        data[flag_at] = 2
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', bytes(data))
        for value in (float('nan'), float('inf')):
            builder = flatbuffers.Builder(1024)
            required = RawFixture.RawFixtureCreateRequiredSamplesVector(builder, [1.0, value])
            name = builder.CreateString('x')
            RawFixture.Start(builder)
            RawFixture.AddReading(builder, value)
            RawFixture.AddRequiredSamples(builder, required)
            RawFixture.AddRequiredName(builder, name)
            builder.Finish(RawFixture.End(builder), file_identifier=b'TFX1')
            with self.assertRaises(ValueError):
                codec().verify_root('RawFixture', bytes(builder.Output()))

    def test_truncated_and_corrupt_structure(self):
        data = fixture_bytes([2.0])
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', data[:-4])
        corrupt = bytearray(data)
        corrupt[0] = 0xFF
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', bytes(corrupt))
        bad = bytearray(data)
        table = table_offset(bad)
        vtable = table - struct.unpack_from('<i', bad, table)[0]
        at = table + struct.unpack_from('<H', bad, vtable + 4 + 11 * 2)[0]
        start = at + struct.unpack_from('<I', bad, at)[0]
        bad[start + 4] = 0xFF
        with self.assertRaises(ValueError):
            codec().verify_root('RawFixture', bytes(bad))

    def test_limits_budget_and_depth_validated_before_traversal(self):
        data = sibling_bytes()
        budget = {'tables': 0, 'apparent_bytes': 0}
        limits = {'max_tables': 2}
        codec().verify_root_with_budget('RawFixtureSibling', data, limits, budget)
        codec().verify_root_with_budget('RawFixtureSibling', data, limits, budget)
        with self.assertRaises(ValueError):
            codec().verify_root_with_budget('RawFixtureSibling', data, limits, budget)
        for bad in ({'tables': 100001, 'apparent_bytes': 0}, {'tables': -1, 'apparent_bytes': 0},
                    {'tables': True, 'apparent_bytes': 0}, {'tables': 2, 'apparent_bytes': 0}):
            with self.assertRaises(ValueError):
                codec().verify_root_with_budget('RawFixtureSibling', data, limits, bad)
        with self.assertRaises(ValueError):
            codec().verify_root_with_budget('RawFixtureSibling', data, {}, {'tables': 0, 'apparent_bytes': 0}, 64)
        with self.assertRaises(ValueError):
            codec().verify_root_with_budget('RawFixtureSibling', data, {'max_tables': False})
        with self.assertRaises(ValueError):
            codec().verify_root_with_budget('RawFixtureSibling', data, {'max_bytes': 4.5})
        # Mutable caller buffers are copied before verification.
        codec().verify_root('RawFixtureSibling', bytearray(data))
        codec().verify_root('RawFixtureSibling', memoryview(data))

    def test_presence_helper_distinguishes_absent_from_empty(self):
        with_empty = fixture_bytes([])
        without = fixture_bytes()
        self.assertTrue(table_field_present(with_empty, table_offset(with_empty), 1))
        self.assertFalse(table_field_present(without, table_offset(without), 1))
        self.assertTrue(table_field_present(without, table_offset(without), 10))
        self.assertFalse(table_field_present(without, table_offset(without), 60))
        with self.assertRaises(ValueError):
            table_field_present(without, len(without) - 2, 1)


class RawDispatch(unittest.TestCase):
    def test_complete_exact_tuple(self):
        dispatch = RawPayloadDispatch([RegisteredRawCodec(METADATA, entry)])
        data = fixture_bytes()
        budget = {'tables': 0, 'apparent_bytes': 0}
        dispatch.verify_with_budget(binding('RawFixture'), data, budget=budget)
        for field, value in [('catalog_revision', 'tools.fixtures/v2'), ('kind', 'fixture.sibling/v1'),
                             ('descriptor_sha256', '0' * 64), ('root', 'RawFixtureSibling')]:
            changed = dict(binding('RawFixture'))
            changed[field] = value
            with self.assertRaises(ValueError):
                dispatch.verify_with_budget(changed, data)
        with self.assertRaises(ValueError):
            dispatch.verify_with_budget(binding('RawFixture'), sibling_bytes())
        dispatch.verify_with_budget(binding('RawFixtureSibling'), sibling_bytes())

    def test_duplicate_and_conflicting_registrations(self):
        entry_ = RegisteredRawCodec(METADATA, entry)
        with self.assertRaises(ValueError):
            RawPayloadDispatch([entry_, entry_])
        conflicting = json.loads(json.dumps(METADATA))
        conflicting['descriptor_sha256'] = 'f' * 64
        conflicting['payload_catalog']['tools.fixtures/v1|fixture.raw/v1']['descriptor_sha256'] = 'f' * 64
        with self.assertRaises(ValueError):
            RawPayloadDispatch([entry_, RegisteredRawCodec(conflicting, entry)])


if __name__ == '__main__':
    unittest.main()
