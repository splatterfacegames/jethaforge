import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  readMeshArtifact,
  readTopologyArtifact,
  readRigArtifact,
  readSkinArtifact,
  readPoseArtifact,
} from './index';

const HERE = dirname(fileURLToPath(import.meta.url));
const fixture = (name: string): Uint8Array =>
  readFileSync(join(HERE, '../../../schemas/geometry/tests/fixtures', name));

const LIMITS = { maxBytes: 16 * 1024 * 1024, maxDepth: 64, maxTables: 100_000, maxApparentBytes: 64 * 1024 * 1024 };

describe('geometry fixture readers', () => {
  it('reads the committed mesh fixture with bit-exact scalars', () => {
    const artifact = readMeshArtifact(fixture('mesh.bin'), LIMITS);
    const data = artifact.data()!;
    expect(data.vertexIdsLength()).toBe(3);
    expect(data.vertexIds(0)!).toBe(0n);
    expect(data.vertexIds(1)!).toBe((1n << 53n) + 1n);
    expect(data.vertexIds(2)!).toBe(0xffffffffffffffffn);
    // -0 survives the wire: the writer forces defaults.
    expect(Object.is(data.positions(0), -0)).toBe(true);
    expect(data.positions(1)).toBe(1.0);
    expect(data.faceIds(0)).toBe(42n);
  });

  it('reads topology, rig, skin, and pose fixtures', () => {
    const topo = readTopologyArtifact(fixture('topology.bin'), LIMITS);
    expect(topo.data()!.faceIds(0)).toBe(42n);
    expect(topo.data()!.trianglesLength()).toBe(3);
    const rig = readRigArtifact(fixture('rig.bin'), LIMITS);
    expect(rig.data()!.jointsLength()).toBe(2);
    expect(rig.data()!.joints(0)!.id()).toBe('child');
    expect(rig.data()!.joints(0)!.parent()!.value()).toBe(1);
    expect(rig.data()!.inverseBindLength()).toBe(32);
    const skin = readSkinArtifact(fixture('skin.bin'), LIMITS);
    const d = skin.data()!;
    // CSR: vertex 0 has two influences including an explicit -0 weight.
    expect([...Array<number>(4).keys()].map((i) => Number(d.vertexOffsets(i)))).toEqual([0, 2, 2, 3]);
    expect(d.jointIndices(0)).toBe(5);
    expect(Object.is(d.weights(0), -0)).toBe(true);
    const pose = readPoseArtifact(fixture('pose.bin'), LIMITS);
    expect(pose.data()!.localLength()).toBe(32);
    expect(pose.data()!.local(14)).toBe(-2.5);
    expect(Object.is(pose.data()!.morphWeights(1), -0)).toBe(true);
  });

  it('rejects shared-memory views, over-cap inputs, and corrupt bytes', () => {
    if (typeof SharedArrayBuffer !== 'undefined') {
      const shared = new Uint8Array(new SharedArrayBuffer(4));
      expect(() => readMeshArtifact(shared, LIMITS)).toThrow(/Shared buffers/);
    }
    const tooSmall = { ...LIMITS, maxBytes: 8 };
    expect(() => readMeshArtifact(fixture('mesh.bin'), tooSmall)).toThrow();
    const corrupt = fixture('mesh.bin');
    corrupt[4] = 0x58; // break the TGM1 identifier
    expect(() => readMeshArtifact(corrupt, LIMITS)).toThrow();
    // Caller-provided budget is honored.
    expect(() =>
      readMeshArtifact(fixture('mesh.bin'), LIMITS, { tables: Number.MAX_SAFE_INTEGER, apparentBytes: 0 }),
    ).toThrow();
  });
});
