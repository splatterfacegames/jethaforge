import { describe, expect, it } from 'vitest';
import * as flatbuffers from 'flatbuffers';
import { metadata } from '../raw-fixtures/metadata';
import { RawFixture } from '../raw-fixtures/app/fixture/v1/raw-fixture';
import { FixtureCheck } from '../raw-fixtures/app/fixture/v1/fixture-check';
import {
  RawPayloadDispatch,
  tableFieldPresent,
  verifyBuffer,
  type VerifyRootFn,
} from './raw_v1';

// The captured module declares its own stable public types — the entrypoints
// accept the same argument shape as the live codec without importing it.
const verifyEntry: VerifyRootFn = (root, bytes, limits, budget, depth) =>
  verifyBuffer(metadata, root, bytes, limits, budget, depth);

const fixture = (samples?: number[]): Uint8Array => {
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

describe('captured raw-codec/v1 (TS)', () => {
  it('verifies fixture bytes, charges the caller budget, dispatches by tuple', () => {
    const bytes = fixture([2.0]);
    const budget = { tables: 0, apparentBytes: 0 };
    verifyBuffer(metadata, 'RawFixture', bytes, {}, budget, 0);
    expect(budget.tables).toBeGreaterThan(0);
    const dispatch = new RawPayloadDispatch([{ metadata, verifyRoot: verifyEntry }]);
    dispatch.verifyWithBudget(
      {
        catalog_revision: 'tools.fixtures/v1',
        kind: 'fixture.raw/v1',
        descriptor_sha256: metadata.descriptor_sha256,
        root: 'RawFixture',
      },
      bytes,
      {},
      { tables: 0, apparentBytes: 0 },
      0,
    );
    expect(() =>
      dispatch.verifyWithBudget(
        {
          catalog_revision: 'tools.fixtures/v1',
          kind: 'fixture.raw/v2',
          descriptor_sha256: metadata.descriptor_sha256,
          root: 'RawFixture',
        },
        bytes,
        {},
        { tables: 0, apparentBytes: 0 },
        0,
      ),
    ).toThrow(/SCHEMA_INCOMPATIBLE/);
  });

  it('presence probe distinguishes absent from explicit empty', () => {
    const withVec = fixture([]);
    const without = fixture();
    const tableOf = (b: Uint8Array) => new DataView(b.buffer, b.byteOffset).getUint32(0, true);
    expect(tableFieldPresent(withVec, tableOf(withVec), 1)).toBe(true);
    expect(tableFieldPresent(without, tableOf(without), 1)).toBe(false);
    const corrupt = fixture([1]);
    corrupt[4] = 0x58;
    expect(() => verifyBuffer(metadata, 'RawFixture', corrupt, {}, { tables: 0, apparentBytes: 0 }, 0)).toThrow();
  });
});
