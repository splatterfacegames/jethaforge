import * as flatbuffers from 'flatbuffers';
import { describe, expect, it } from 'vitest';
import {
  ArtifactDescriptor, ArtifactKey, ArtifactPayloadReference, BlobRef, RevisionPin,
  metadata, payloads, readArtifactPayloadReference,
} from './index';
import { createCodec, RawPayloadDispatch } from '@jethac/tools-frontend-stack/contracts';
import type { PayloadBinding, RegisteredRawCodec } from '@jethac/tools-frontend-stack/contracts';

const codec = createCodec(metadata);
const referenceBytes = (byteCount: bigint, omitSources = false): Uint8Array => {
  const builder = new flatbuffers.Builder(1024);
  const namespace = builder.createString('tools.fixtures');
  const artifactId = builder.createString('fixture-mesh');
  const sha256 = builder.createString('ab'.repeat(32));
  const originalName = builder.createString('provider.bin');
  const declared = builder.createString('application/octet-stream');
  const verified = builder.createString('application/vnd.flatbuffers');
  const attempt = builder.createString('attempt-1');
  const kind = builder.createString('geometry.mesh/v1');
  const opaque = builder.createString('opaque-provider-descriptor');
  const catalog = builder.createString('tools.geometry/v1');
  const digest = builder.createString('5f'.repeat(32));
  const root = builder.createString('MeshArtifact');
  const key = ArtifactKey.createArtifactKey(builder, namespace, artifactId);
  const blob = BlobRef.createBlobRef(builder, sha256, byteCount);
  const pinA = RevisionPin.createRevisionPin(builder, namespace,
    builder.createString('geometry'),
    builder.createString('2bc3e19c9a4fb13a64f3c35b63803dc1ef959b26'),
    builder.createString('cd'.repeat(32)));
  const pinB = RevisionPin.createRevisionPin(builder, namespace,
    builder.createString('profile'),
    builder.createString('bb25ebc4bc1e9a659284cd8c3f4906df8120fea5'),
    builder.createString('ef'.repeat(32)));
  const sources = omitSources ? 0
    : ArtifactDescriptor.createSourcesVector(builder, [pinA, pinB]);
  ArtifactDescriptor.startArtifactDescriptor(builder);
  ArtifactDescriptor.addKey(builder, key);
  ArtifactDescriptor.addBlob(builder, blob);
  ArtifactDescriptor.addOriginalName(builder, originalName);
  ArtifactDescriptor.addDeclaredMediaType(builder, declared);
  ArtifactDescriptor.addVerifiedMediaType(builder, verified);
  ArtifactDescriptor.addProducerAttempt(builder, attempt);
  if (sources) ArtifactDescriptor.addSources(builder, sources);
  ArtifactDescriptor.addKind(builder, kind);
  ArtifactDescriptor.addDescriptor(builder, opaque);
  ArtifactDescriptor.addPartial(builder, true);
  const descriptor = ArtifactDescriptor.endArtifactDescriptor(builder);
  builder.finish(ArtifactPayloadReference.createArtifactPayloadReference(builder,
    descriptor, catalog, kind, digest, root), 'TFP1');
  return builder.asUint8Array();
};
const binding = (): PayloadBinding => ({
  catalog_revision: 'tools.artifact-payloads/v1',
  kind: 'artifact.payload-reference/v1',
  descriptor_sha256: metadata.descriptor_sha256,
  root: 'ArtifactPayloadReference',
});

describe('artifact payload reference', () => {
  it('verifies and reads complete descriptor fields', () => {
    const bytes = referenceBytes(9007199254740993n);
    codec.verifyRoot('ArtifactPayloadReference', bytes);
    const reference = readArtifactPayloadReference(bytes);
    const artifact = reference.artifact()!;
    expect(artifact.blob()!.byteCount()).toBe(9007199254740993n);
    expect(artifact.key()!.artifactId()).toBe('fixture-mesh');
    expect(artifact.originalName()).toBe('provider.bin');
    expect(artifact.verifiedMediaType()).toBe('application/vnd.flatbuffers');
    expect(artifact.producerAttempt()).toBe('attempt-1');
    expect(artifact.partial()).toBe(true);
    expect(artifact.sourcesLength()).toBe(2);
    expect(artifact.sources(0)!.resource()).toBe('geometry');
    expect(artifact.sources(1)!.resource()).toBe('profile');
    expect(reference.catalogRevision()).toBe('tools.geometry/v1');
    expect(reference.root()).toBe('MeshArtifact');
  });
  it('preserves absent optional vectors and rejects payload byte fields', () => {
    const reference = readArtifactPayloadReference(referenceBytes(1n, true));
    expect(reference.artifact()!.sourcesLength()).toBe(0);
    const names = ([...metadata.objects.ArtifactPayloadReference.fields] as { name: string }[]).map((f) => f.name);
    expect(names).not.toContain('bytes');
    expect(names).not.toContain('payload');
    expect(payloads).toHaveLength(1);
    expect(payloads[0].root).toBe('ArtifactPayloadReference');
  });
  it('dispatches on the complete exact tuple', () => {
    const bytes = referenceBytes(1n);
    const entry: RegisteredRawCodec = {
      metadata,
      verifyRoot: (root, data, limits, budget, depth) =>
        codec.verifyRootWithBudget(root, data, limits, budget, depth),
    };
    const dispatch = new RawPayloadDispatch([entry]);
    dispatch.verifyWithBudget(binding(), bytes, {},
      { tables: 0, apparentBytes: 0 }, 0);
    for (const [revision, kind, digest, root] of [
      ['tools.artifact-payloads/v2', 'artifact.payload-reference/v1', metadata.descriptor_sha256, 'ArtifactPayloadReference'],
      ['tools.artifact-payloads/v1', 'artifact.payload-reference/v2', metadata.descriptor_sha256, 'ArtifactPayloadReference'],
      ['tools.artifact-payloads/v1', 'artifact.payload-reference/v1', 'f'.repeat(64), 'ArtifactPayloadReference'],
      ['tools.artifact-payloads/v1', 'artifact.payload-reference/v1', metadata.descriptor_sha256, 'MeshArtifact'],
    ]) {
      expect(() => dispatch.verifyWithBudget(
        { catalog_revision: revision, kind, descriptor_sha256: digest, root }, bytes, {},
        { tables: 0, apparentBytes: 0 }, 0)).toThrow();
    }
    const corrupt = bytes.slice();
    corrupt[corrupt.length - 20] = 0xff;
    expect(() => codec.verifyRoot('ArtifactPayloadReference', corrupt)).toThrow();
  });
});
