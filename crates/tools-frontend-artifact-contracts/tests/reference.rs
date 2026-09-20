use flatbuffers::FlatBufferBuilder;
use tools_frontend_artifact_contracts::{artifact_codec, ArtifactPayloadReferenceArgs};
use tools_frontend_contracts::{DecodeBudget, DecodeLimits, RawPayloadDispatch, RegisteredRawCodec, PayloadBinding};
use tools_frontend_runtime_contracts::*;

fn reference_bytes(byte_count: u64) -> Vec<u8> {
    let mut b = FlatBufferBuilder::new();
    let namespace = b.create_string("tools.fixtures");
    let artifact_id = b.create_string("fixture-mesh");
    let sha256 = b.create_string(&"ab".repeat(32));
    let original_name = b.create_string("provider.bin");
    let declared = b.create_string("application/octet-stream");
    let verified = b.create_string("application/vnd.flatbuffers");
    let attempt = b.create_string("attempt-1");
    let kind = b.create_string("geometry.mesh/v1");
    let opaque = b.create_string("opaque-provider-descriptor");
    let catalog = b.create_string("tools.geometry/v1");
    let digest = b.create_string(&"5f".repeat(32));
    let root = b.create_string("MeshArtifact");
    let key = ArtifactKey::create(&mut b, &ArtifactKeyArgs {
        namespace: Some(namespace),
        artifact_id: Some(artifact_id),
    });
    let blob = BlobRef::create(&mut b, &BlobRefArgs {
        sha256: Some(sha256),
        byte_count,
    });
    let pin_a = {
        let resource = b.create_string("geometry");
        let revision = b.create_string("2bc3e19c9a4fb13a64f3c35b63803dc1ef959b26");
        let snapshot = b.create_string(&"cd".repeat(32));
        RevisionPin::create(&mut b, &RevisionPinArgs {
            namespace: Some(namespace),
            resource: Some(resource),
            revision: Some(revision),
            snapshot_sha256: Some(snapshot),
        })
    };
    let pin_b = {
        let resource = b.create_string("profile");
        let revision = b.create_string("bb25ebc4bc1e9a659284cd8c3f4906df8120fea5");
        let snapshot = b.create_string(&"ef".repeat(32));
        RevisionPin::create(&mut b, &RevisionPinArgs {
            namespace: Some(namespace),
            resource: Some(resource),
            revision: Some(revision),
            snapshot_sha256: Some(snapshot),
        })
    };
    let sources = b.create_vector(&[pin_a, pin_b]);
    let descriptor = ArtifactDescriptor::create(&mut b, &ArtifactDescriptorArgs {
        key: Some(key),
        blob: Some(blob),
        original_name: Some(original_name),
        declared_media_type: Some(declared),
        verified_media_type: Some(verified),
        producer_attempt: Some(attempt),
        sources: Some(sources),
        kind: Some(kind),
        descriptor: Some(opaque),
        partial: true,
    });
    let reference = tools_frontend_artifact_contracts::ArtifactPayloadReference::create(&mut b, &ArtifactPayloadReferenceArgs {
        artifact: Some(descriptor),
        catalog_revision: Some(catalog),
        kind: Some(kind),
        descriptor_sha256: Some(digest),
        root: Some(root),
    });
    b.finish(reference, Some(tools_frontend_artifact_contracts::ARTIFACT_PAYLOAD_REFERENCE_IDENTIFIER));
    b.finished_data().to_vec()
}

fn binding() -> PayloadBinding {
    PayloadBinding {
        catalog_revision: "tools.artifact-payloads/v1".to_owned(),
        kind: "artifact.payload-reference/v1".to_owned(),
        descriptor_sha256: artifact_codec().metadata["descriptor_sha256"].as_str().unwrap().to_owned(),
        root: "ArtifactPayloadReference".to_owned(),
    }
}

#[test]
fn verifies_and_reads_complete_descriptor_fields() {
    let bytes = reference_bytes(9_007_199_254_740_993);
    let codec = artifact_codec();
    codec.verify_root("ArtifactPayloadReference", &bytes).unwrap();
    let budget = &mut DecodeBudget::default();
    codec.verify_root_with_budget("ArtifactPayloadReference", &bytes, &DecodeLimits::default(), budget, 0).unwrap();
    let reference = tools_frontend_artifact_contracts::root_as_artifact_payload_reference(&bytes).unwrap();
    let artifact = reference.artifact();
    assert_eq!(artifact.blob().byte_count(), 9_007_199_254_740_993);
    assert_eq!(artifact.key().artifact_id(), "fixture-mesh");
    assert_eq!(artifact.original_name(), Some("provider.bin"));
    assert_eq!(artifact.verified_media_type(), Some("application/vnd.flatbuffers"));
    assert_eq!(artifact.producer_attempt(), Some("attempt-1"));
    assert!(artifact.partial());
    assert_eq!(artifact.sources().unwrap().len(), 2);
    assert_eq!(artifact.sources().unwrap().get(0).resource(), "geometry");
    assert_eq!(artifact.sources().unwrap().get(1).resource(), "profile");
    assert_eq!(reference.catalog_revision(), "tools.geometry/v1");
    assert_eq!(reference.kind(), "geometry.mesh/v1");
    assert_eq!(reference.root(), "MeshArtifact");
}

#[test]
fn dispatch_requires_the_exact_tuple_and_nested_traversal_runs() {
    let bytes = reference_bytes(1);
    let codec = artifact_codec();
    fn entry(root: &str, bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget, depth: usize) -> Result<(), String> {
        artifact_codec().verify_root_with_budget(root, bytes, limits, budget, depth)
    }
    let dispatch = RawPayloadDispatch::new(&[RegisteredRawCodec {
        metadata: codec.metadata,
        verify_root: entry,
    }]).unwrap();
    dispatch.verify_with_budget(&binding(), &bytes, &DecodeLimits::default(), &mut DecodeBudget::default(), 0).unwrap();
    let base = binding();
    for (revision, kind, digest, root) in [
        ("tools.artifact-payloads/v2".to_owned(), "artifact.payload-reference/v1".to_owned(), base.descriptor_sha256.clone(), "ArtifactPayloadReference".to_owned()),
        ("tools.artifact-payloads/v1".to_owned(), "artifact.payload-reference/v2".to_owned(), base.descriptor_sha256.clone(), "ArtifactPayloadReference".to_owned()),
        ("tools.artifact-payloads/v1".to_owned(), "artifact.payload-reference/v1".to_owned(), "f".repeat(64), "ArtifactPayloadReference".to_owned()),
        ("tools.artifact-payloads/v1".to_owned(), "artifact.payload-reference/v1".to_owned(), base.descriptor_sha256.clone(), "MeshArtifact".to_owned()),
    ] {
        let changed = PayloadBinding { catalog_revision: revision.clone(), kind: kind.clone(), descriptor_sha256: digest, root };
        assert!(dispatch.verify_with_budget(&changed, &bytes, &DecodeLimits::default(), &mut DecodeBudget::default(), 0).is_err(), "{revision}|{kind}");
    }
    // Corrupt a required nested foreign string: traversal must descend into
    // the runtime descriptor, not just the reference's own fields.
    let mut corrupt = bytes.clone();
    let len = corrupt.len();
    corrupt[len - 20] = 0xff;
    assert!(codec.verify_root("ArtifactPayloadReference", &corrupt).is_err());
}

#[test]
fn metadata_carries_no_payload_bytes_field() {
    let codec = artifact_codec();
    let object = &codec.metadata["objects"]["ArtifactPayloadReference"];
    for field in object["fields"].as_array().unwrap() {
        let name = field["name"].as_str().unwrap();
        assert_ne!(name, "bytes");
        assert_ne!(name, "payload");
    }
}
