import * as flatbuffers from 'flatbuffers';
import { createCodec, normalizeLimits } from '@jethac/tools-frontend-stack/contracts';
import type { DecodeBudget, DecodeLimits } from '@jethac/tools-frontend-stack/contracts';
import { metadata } from './generated/metadata';
import { ArtifactPayloadReference } from './generated/tools-frontend/artifacts/v1/artifact-payload-reference';

const codec = createCodec(metadata);

// Metadata-only reference reads still copy caller bytes before verification.
const ownedBytes = (data: ArrayBufferView, limits: DecodeLimits): Uint8Array => {
  if (typeof SharedArrayBuffer !== 'undefined' && data.buffer instanceof SharedArrayBuffer) {
    throw new Error('Shared buffers are not admissible');
  }
  const view = data instanceof Uint8Array ? data
    : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  if (view.byteLength > normalizeLimits(limits).maxBytes) throw new Error('INVALID_ARTIFACT_REFERENCE');
  const owned = new Uint8Array(view.byteLength);
  owned.set(view);
  return owned;
};

export const readArtifactPayloadReference = (
  data: ArrayBufferView,
  limits: DecodeLimits = {},
  budget?: DecodeBudget,
): ArtifactPayloadReference => {
  const bytes = ownedBytes(data, limits);
  codec.verifyRootWithBudget('ArtifactPayloadReference', bytes, limits,
    budget ?? { tables: 0, apparentBytes: 0 }, 0);
  return ArtifactPayloadReference.getRootAsArtifactPayloadReference(new flatbuffers.ByteBuffer(bytes));
};
