import * as flatbuffers from 'flatbuffers';
import { createCodec, normalizeLimits } from '@jethac/tools-frontend-stack/contracts';
import type { DecodeBudget, DecodeLimits } from '@jethac/tools-frontend-stack/contracts';
import { metadata } from './generated/metadata';
import { MeshArtifact } from './generated/app/geometry/v1/mesh-artifact';
import { TopologyArtifact } from './generated/app/geometry/v1/topology-artifact';
import { RigArtifact } from './generated/app/geometry/v1/rig-artifact';
import { SkinArtifact } from './generated/app/geometry/v1/skin-artifact';
import { PoseArtifact } from './generated/app/geometry/v1/pose-artifact';

const codec = createCodec(metadata);

// Copy caller input into owned bytes before verification: shared-memory views
// are rejected outright and over-cap inputs never allocate the copy.
const ownedBytes = (data: ArrayBufferView, limits: DecodeLimits): Uint8Array => {
  if (typeof SharedArrayBuffer !== 'undefined' && data.buffer instanceof SharedArrayBuffer) {
    throw new Error('Shared buffers are not admissible');
  }
  const view = data instanceof Uint8Array ? data
    : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  if (view.byteLength > normalizeLimits(limits).maxBytes) throw new Error('INVALID_GEOMETRY_INPUT');
  const owned = new Uint8Array(view.byteLength);
  owned.set(view);
  return owned;
};

const read = <T>(
  root: string,
  accessor: (bb: flatbuffers.ByteBuffer) => T,
  data: ArrayBufferView,
  limits: DecodeLimits,
  budget?: DecodeBudget,
): T => {
  const bytes = ownedBytes(data, limits);
  codec.verifyRootWithBudget(root, bytes, limits,
    budget ?? { tables: 0, apparentBytes: 0 }, 0);
  return accessor(new flatbuffers.ByteBuffer(bytes));
};

export const readMeshArtifact = (data: ArrayBufferView, limits: DecodeLimits = {}, budget?: DecodeBudget): MeshArtifact =>
  read('MeshArtifact', (bb) => MeshArtifact.getRootAsMeshArtifact(bb), data, limits, budget);
export const readTopologyArtifact = (data: ArrayBufferView, limits: DecodeLimits = {}, budget?: DecodeBudget): TopologyArtifact =>
  read('TopologyArtifact', (bb) => TopologyArtifact.getRootAsTopologyArtifact(bb), data, limits, budget);
export const readRigArtifact = (data: ArrayBufferView, limits: DecodeLimits = {}, budget?: DecodeBudget): RigArtifact =>
  read('RigArtifact', (bb) => RigArtifact.getRootAsRigArtifact(bb), data, limits, budget);
export const readSkinArtifact = (data: ArrayBufferView, limits: DecodeLimits = {}, budget?: DecodeBudget): SkinArtifact =>
  read('SkinArtifact', (bb) => SkinArtifact.getRootAsSkinArtifact(bb), data, limits, budget);
export const readPoseArtifact = (data: ArrayBufferView, limits: DecodeLimits = {}, budget?: DecodeBudget): PoseArtifact =>
  read('PoseArtifact', (bb) => PoseArtifact.getRootAsPoseArtifact(bb), data, limits, budget);
