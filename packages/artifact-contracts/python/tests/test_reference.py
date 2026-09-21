"""Artifact payload-reference round-trip and tuple dispatch over the raw verifier."""
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [
    str(ROOT / 'packages/artifact-contracts/python'),
    str(ROOT / 'packages/contracts/python'),
    str(ROOT / 'packages/workers/python'),
    str(ROOT / 'packages/workers/python/tools_frontend_worker/generated'),
]
import flatbuffers
from tools_frontend_contracts import Codec, RawPayloadDispatch, RegisteredRawCodec
from tools_frontend_artifact_contracts import read_artifact_payload_reference
from tools_frontend_artifact_contracts.generated.ToolsFrontend.Artifacts.V1 import (
    ArtifactPayloadReference)
from ToolsFrontend.Runtime.V1 import ArtifactDescriptor, ArtifactKey, BlobRef, RevisionPin

METADATA = json.loads(
    (ROOT / 'packages/artifact-contracts/python/tools_frontend_artifact_contracts/'
     'generated/metadata.json').read_text())


def reference_bytes(byte_count, omit_sources=False):
    builder = flatbuffers.Builder(1024)
    namespace = builder.CreateString('tools.fixtures')
    artifact_id = builder.CreateString('fixture-mesh')
    sha256 = builder.CreateString('ab' * 32)
    original = builder.CreateString('provider.bin')
    declared = builder.CreateString('application/octet-stream')
    verified = builder.CreateString('application/vnd.flatbuffers')
    attempt = builder.CreateString('attempt-1')
    kind = builder.CreateString('geometry.mesh/v1')
    opaque = builder.CreateString('opaque-provider-descriptor')
    catalog = builder.CreateString('tools.geometry/v1')
    digest = builder.CreateString('5f' * 32)
    root = builder.CreateString('MeshArtifact')
    ArtifactKey.ArtifactKeyStart(builder)
    ArtifactKey.ArtifactKeyAddNamespace(builder, namespace)
    ArtifactKey.ArtifactKeyAddArtifactId(builder, artifact_id)
    key = ArtifactKey.ArtifactKeyEnd(builder)
    BlobRef.BlobRefStart(builder)
    BlobRef.BlobRefAddSha256(builder, sha256)
    BlobRef.BlobRefAddByteCount(builder, byte_count)
    blob = BlobRef.BlobRefEnd(builder)
    def pin(resource, revision, snapshot):
        resource = builder.CreateString(resource)
        revision = builder.CreateString(revision)
        snapshot = builder.CreateString(snapshot)
        RevisionPin.RevisionPinStart(builder)
        RevisionPin.RevisionPinAddNamespace(builder, namespace)
        RevisionPin.RevisionPinAddResource(builder, resource)
        RevisionPin.RevisionPinAddRevision(builder, revision)
        RevisionPin.RevisionPinAddSnapshotSha256(builder, snapshot)
        return RevisionPin.RevisionPinEnd(builder)
    pins = [
        pin('geometry', '2bc3e19c9a4fb13a64f3c35b63803dc1ef959b26', 'cd' * 32),
        pin('profile', 'bb25ebc4bc1e9a659284cd8c3f4906df8120fea5', 'ef' * 32),
    ]
    if omit_sources:
        sources = None
    else:
        ArtifactDescriptor.ArtifactDescriptorStartSourcesVector(builder, len(pins))
        for p in reversed(pins):
            builder.PrependUOffsetTRelative(p)
        sources = builder.EndVector()
    ArtifactDescriptor.ArtifactDescriptorStart(builder)
    ArtifactDescriptor.ArtifactDescriptorAddKey(builder, key)
    ArtifactDescriptor.ArtifactDescriptorAddBlob(builder, blob)
    ArtifactDescriptor.ArtifactDescriptorAddOriginalName(builder, original)
    ArtifactDescriptor.ArtifactDescriptorAddDeclaredMediaType(builder, declared)
    ArtifactDescriptor.ArtifactDescriptorAddVerifiedMediaType(builder, verified)
    ArtifactDescriptor.ArtifactDescriptorAddProducerAttempt(builder, attempt)
    if sources is not None:
        ArtifactDescriptor.ArtifactDescriptorAddSources(builder, sources)
    ArtifactDescriptor.ArtifactDescriptorAddKind(builder, kind)
    ArtifactDescriptor.ArtifactDescriptorAddDescriptor(builder, opaque)
    ArtifactDescriptor.ArtifactDescriptorAddPartial(builder, True)
    descriptor = ArtifactDescriptor.ArtifactDescriptorEnd(builder)
    ArtifactPayloadReference.ArtifactPayloadReferenceStart(builder)
    ArtifactPayloadReference.ArtifactPayloadReferenceAddArtifact(builder, descriptor)
    ArtifactPayloadReference.ArtifactPayloadReferenceAddCatalogRevision(builder, catalog)
    ArtifactPayloadReference.ArtifactPayloadReferenceAddKind(builder, kind)
    ArtifactPayloadReference.ArtifactPayloadReferenceAddDescriptorSha256(builder, digest)
    ArtifactPayloadReference.ArtifactPayloadReferenceAddRoot(builder, root)
    builder.Finish(ArtifactPayloadReference.ArtifactPayloadReferenceEnd(builder),
                   file_identifier=b'TFP1')
    return bytes(builder.Output())


def binding(**changes):
    value = {
        'catalog_revision': 'tools.artifact-payloads/v1',
        'kind': 'artifact.payload-reference/v1',
        'descriptor_sha256': METADATA['descriptor_sha256'],
        'root': 'ArtifactPayloadReference',
    }
    value.update(changes)
    return value


def entry(root, data, limits, budget, depth):
    Codec(METADATA).verify_root_with_budget(root, data, limits, budget, depth)


class ArtifactReference(unittest.TestCase):
    def test_verifies_and_reads_complete_descriptor_fields(self):
        data = reference_bytes(2**53 + 1)
        Codec(METADATA).verify_root('ArtifactPayloadReference', data)
        reference = read_artifact_payload_reference(data)
        artifact = reference.Artifact()
        self.assertEqual(artifact.Blob().ByteCount(), 2**53 + 1)
        self.assertEqual(artifact.Key().ArtifactId(), b'fixture-mesh')
        self.assertEqual(artifact.OriginalName(), b'provider.bin')
        self.assertEqual(artifact.VerifiedMediaType(), b'application/vnd.flatbuffers')
        self.assertEqual(artifact.ProducerAttempt(), b'attempt-1')
        self.assertTrue(artifact.Partial())
        self.assertEqual(artifact.SourcesLength(), 2)
        self.assertEqual(artifact.Sources(0).Resource(), b'geometry')
        self.assertEqual(artifact.Sources(1).Resource(), b'profile')
        self.assertEqual(reference.CatalogRevision(), b'tools.geometry/v1')
        self.assertEqual(reference.Root(), b'MeshArtifact')

    def test_absent_optional_vectors_and_no_payload_fields(self):
        reference = read_artifact_payload_reference(reference_bytes(1, omit_sources=True))
        self.assertEqual(reference.Artifact().SourcesLength(), 0)
        names = [f['name'] for f in METADATA['objects']['ArtifactPayloadReference']['fields']]
        self.assertNotIn('bytes', names)
        self.assertNotIn('payload', names)

    def test_exact_tuple_dispatch(self):
        data = reference_bytes(1)
        dispatch = RawPayloadDispatch([RegisteredRawCodec(METADATA, entry)])
        budget = {'tables': 0, 'apparent_bytes': 0}
        dispatch.verify_with_budget(binding(), data, budget=budget)
        for changes in [{'catalog_revision': 'tools.artifact-payloads/v2'},
                        {'kind': 'artifact.payload-reference/v2'},
                        {'descriptor_sha256': 'f' * 64},
                        {'root': 'MeshArtifact'}]:
            with self.assertRaises(ValueError):
                dispatch.verify_with_budget(binding(**changes), data)
        corrupt = bytearray(data)
        corrupt[-20] = 0xFF
        with self.assertRaises(ValueError):
            Codec(METADATA).verify_root('ArtifactPayloadReference', bytes(corrupt))


if __name__ == '__main__':
    unittest.main()
