// Additive raw verifier + immutable payload dispatch against generated fixtures.
import * as flatbuffers from 'flatbuffers';
import { describe, expect, it } from 'vitest';
import { metadata } from './raw-fixtures/metadata';
import { FixtureCheck } from './raw-fixtures/app/fixture/v1/fixture-check';
import { RawFixture } from './raw-fixtures/app/fixture/v1/raw-fixture';
import { RawFixtureSibling } from './raw-fixtures/app/fixture/v1/raw-fixture-sibling';
import { createCodec, tableFieldPresent, RawPayloadDispatch } from './index';
import type { PayloadBinding, RegisteredRawCodec } from './payload';

const codec = createCodec(metadata);
// The generated object API always writes vector slots; explicit builder calls
// keep absent-versus-empty distinct, which is what these fixtures exercise.
const fixtureBytes = (samples?: number[]): Uint8Array => {
  const builder = new flatbuffers.Builder(1024);
  const requiredSamples = RawFixture.createRequiredSamplesVector(builder, [1.0, -0.0, Number.MAX_VALUE]);
  const requiredName = builder.createString('fixture');
  const samplesOffset = samples === undefined ? 0 : RawFixture.createSamplesVector(builder, samples);
  RawFixture.startRawFixture(builder);
  RawFixture.addReading(builder, -0.0);
  if (samples !== undefined) RawFixture.addSamples(builder, samplesOffset);
  RawFixture.addId(builder, BigInt('18446744073709551615'));
  RawFixture.addFlag(builder, true);
  RawFixture.addState(builder, FixtureCheck.Ready);
  RawFixture.addRequiredSamples(builder, requiredSamples);
  RawFixture.addRequiredName(builder, requiredName);
  builder.finish(RawFixture.endRawFixture(builder), 'TFX1');
  return builder.asUint8Array();
};
const siblingBytes = (): Uint8Array => {
  const builder = new flatbuffers.Builder(1024);
  const requiredSamples = RawFixtureSibling.createRequiredSamplesVector(builder, [0.5]);
  RawFixtureSibling.startRawFixtureSibling(builder);
  RawFixtureSibling.addReading(builder, 1.0);
  RawFixtureSibling.addRequiredSamples(builder, requiredSamples);
  builder.finish(RawFixtureSibling.endRawFixtureSibling(builder));
  return builder.asUint8Array();
};
const binding = (root: string): PayloadBinding => ({
  catalog_revision: 'tools.fixtures/v1',
  kind: root === 'RawFixture' ? 'fixture.raw/v1' : 'fixture.sibling/v1',
  descriptor_sha256: metadata.descriptor_sha256,
  root,
});
const registered: RegisteredRawCodec = {
  metadata,
  verifyRoot: (root, bytes, limits, budget, depth) => codec.verifyRootWithBudget(root, bytes, limits, budget, depth),
};
const tableOffset = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(0, true);

describe('strict raw verifier', () => {
  it('accepts generated fixture bytes, including -0.0 and u64 max', () => {
    codec.verifyRoot('RawFixture', fixtureBytes());
    codec.verifyRoot('RawFixtureSibling', siblingBytes());
  });
  it('checks the reflected root identifier only when declared', () => {
    const bytes = fixtureBytes();
    bytes[4] = 0x58;
    expect(() => codec.verifyRoot('RawFixture', bytes)).toThrow();
    codec.verifyRoot('RawFixtureSibling', siblingBytes());
    expect(() => codec.verifyRoot('RawFixture', siblingBytes())).toThrow();
  });
  it('enforces reflected enum membership on scalars and vector elements', () => {
    const builder = new flatbuffers.Builder(1024);
    const requiredSamples = RawFixture.createRequiredSamplesVector(builder, [1]);
    const requiredName = builder.createString('x');
    RawFixture.startRawFixture(builder);
    RawFixture.addState(builder, 9 as FixtureCheck);
    RawFixture.addRequiredSamples(builder, requiredSamples);
    RawFixture.addRequiredName(builder, requiredName);
    builder.finish(RawFixture.endRawFixture(builder), 'TFX1');
    expect(() => codec.verifyRoot('RawFixture', builder.asUint8Array())).toThrow();
    const second = new flatbuffers.Builder(1024);
    const states = RawFixture.createStatesVector(second, [FixtureCheck.Ready, 7 as FixtureCheck]);
    const rs = RawFixture.createRequiredSamplesVector(second, [1]);
    const rn = second.createString('x');
    RawFixture.startRawFixture(second);
    RawFixture.addStates(second, states);
    RawFixture.addRequiredSamples(second, rs);
    RawFixture.addRequiredName(second, rn);
    second.finish(RawFixture.endRawFixture(second), 'TFX1');
    expect(() => codec.verifyRoot('RawFixture', second.asUint8Array())).toThrow();
  });
  it('rejects absent required fields, noncanonical bools and nonfinite doubles', () => {
    const builder = new flatbuffers.Builder(1024);
    const requiredName = builder.createString('x');
    RawFixture.startRawFixture(builder);
    RawFixture.addRequiredName(builder, requiredName);
    // The generated endRawFixture enforces required fields; finish the object
    // directly so the absent-required corpus can reach the verifier.
    builder.finish(builder.endObject(), 'TFX1');
    expect(() => codec.verifyRoot('RawFixture', builder.asUint8Array())).toThrow();
    // Noncanonical bool byte written below the generated API.
    const bad = fixtureBytes();
    const table = tableOffset(bad);
    const view = new DataView(bad.buffer, bad.byteOffset, bad.byteLength);
    const vtable = table - view.getInt32(table, true);
    const flagAt = table + view.getUint16(vtable + 4 + 4 * 2, true);
    bad[flagAt] = 2;
    expect(() => codec.verifyRoot('RawFixture', bad)).toThrow();
    for (const value of [Number.NaN, Number.POSITIVE_INFINITY]) {
      const b = new flatbuffers.Builder(1024);
      const rs = RawFixture.createRequiredSamplesVector(b, [1, value]);
      const rn = b.createString('x');
      RawFixture.startRawFixture(b);
      RawFixture.addReading(b, value);
      RawFixture.addRequiredSamples(b, rs);
      RawFixture.addRequiredName(b, rn);
      b.finish(RawFixture.endRawFixture(b), 'TFX1');
      expect(() => codec.verifyRoot('RawFixture', b.asUint8Array())).toThrow();
    }
  });
  it('rejects truncated buffers and corrupt offsets', () => {
    const bytes = fixtureBytes([2.0]);
    expect(() => codec.verifyRoot('RawFixture', bytes.subarray(0, bytes.length - 4))).toThrow();
    const corrupt = bytes.slice();
    corrupt[0] = 0xff;
    expect(() => codec.verifyRoot('RawFixture', corrupt)).toThrow();
  });
  it('validates limits, budgets and depth before traversal', () => {
    const bytes = siblingBytes();
    const limits = { maxTables: 2 };
    const budget = { tables: 0, apparentBytes: 0 };
    codec.verifyRootWithBudget('RawFixtureSibling', bytes, limits, budget, 0);
    codec.verifyRootWithBudget('RawFixtureSibling', bytes, limits, budget, 0);
    expect(() => codec.verifyRootWithBudget('RawFixtureSibling', bytes, limits, budget, 0)).toThrow();
    for (const badBudget of [
      { tables: 3, apparentBytes: 0 },
      { tables: -1, apparentBytes: 0 },
      { tables: 0.5, apparentBytes: 0 },
    ]) {
      expect(() => codec.verifyRootWithBudget('RawFixtureSibling', bytes, limits, badBudget, 0)).toThrow();
    }
    expect(() => codec.verifyRootWithBudget('RawFixtureSibling', bytes, {}, { tables: 0, apparentBytes: 0 }, 64)).toThrow();
    expect(() => codec.verifyRootWithBudget('RawFixtureSibling', bytes, {}, { tables: 0, apparentBytes: 0 }, -1)).toThrow();
    for (const bad of [{ maxTables: 0 }, { maxApparentBytes: -4 }, { maxBytes: 1.5 }]) {
      expect(() => codec.verifyRootWithBudget('RawFixtureSibling', bytes, bad, { tables: 0, apparentBytes: 0 }, 0)).toThrow();
    }
  });
});

describe('tableFieldPresent', () => {
  it('distinguishes absent from an explicitly empty vector', () => {
    const withEmpty = fixtureBytes([]);
    const without = fixtureBytes();
    expect(tableFieldPresent(withEmpty, tableOffset(withEmpty), 1)).toBe(true);
    expect(tableFieldPresent(without, tableOffset(without), 1)).toBe(false);
    expect(tableFieldPresent(without, tableOffset(without), 10)).toBe(true);
    expect(tableFieldPresent(without, tableOffset(without), 60)).toBe(false);
    expect(() => tableFieldPresent(without, without.length - 2, 1)).toThrow();
  });
});

describe('RawPayloadDispatch', () => {
  it('requires the complete exact tuple', () => {
    const dispatch = new RawPayloadDispatch([registered]);
    const bytes = fixtureBytes();
    const budget = { tables: 0, apparentBytes: 0 };
    dispatch.verifyWithBudget(binding('RawFixture'), bytes, {}, budget, 0);
    for (const changed of [
      { ...binding('RawFixture'), catalog_revision: 'tools.fixtures/v2' },
      { ...binding('RawFixture'), kind: 'fixture.sibling/v1' },
      { ...binding('RawFixture'), descriptor_sha256: '0'.repeat(64) },
      { ...binding('RawFixture'), root: 'RawFixtureSibling' },
    ]) {
      expect(() => dispatch.verifyWithBudget(changed, bytes, {}, { tables: 0, apparentBytes: 0 }, 0)).toThrow();
    }
    expect(() => dispatch.verifyWithBudget(binding('RawFixture'), siblingBytes(), {}, { tables: 0, apparentBytes: 0 }, 0)).toThrow();
    dispatch.verifyWithBudget(binding('RawFixtureSibling'), siblingBytes(), {}, { tables: 0, apparentBytes: 0 }, 0);
  });
  it('rejects duplicate and conflicting registrations', () => {
    expect(() => new RawPayloadDispatch([registered, registered])).toThrow();
    const conflicting = JSON.parse(JSON.stringify(metadata));
    conflicting.descriptor_sha256 = 'f'.repeat(64);
    conflicting.payload_catalog['tools.fixtures/v1|fixture.raw/v1'].descriptor_sha256 = 'f'.repeat(64);
    expect(() => new RawPayloadDispatch([registered, { metadata: conflicting, verifyRoot: registered.verifyRoot }])).toThrow();
  });
});
