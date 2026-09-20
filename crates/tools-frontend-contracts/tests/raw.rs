//! Additive raw verifier + immutable payload dispatch against generated fixtures.
#[path = "generated/raw-fixture_generated.rs"]
#[allow(dead_code, unused_imports, clippy::all)]
mod raw_fixture_generated;
use raw_fixture_generated::app::fixture::v1::*;
use serde_json::{json, Value};
use tools_frontend_contracts::{
    table_field_present, Codec, DecodeBudget, DecodeLimits, PayloadBinding, RawPayloadDispatch,
    RegisteredRawCodec,
};

fn metadata() -> &'static Value {
    static METADATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    METADATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../../schemas/common/tests/generated/projection.json"))
            .expect("generated fixture descriptor")
    })
}
fn unused_encode(_: &str, _: &Value) -> Result<Vec<u8>, String> {
    unreachable!()
}
fn unused_decode(_: &str, _: &[u8]) -> Result<Value, String> {
    panic!("raw verification must not run generated serde accessors")
}
fn codec() -> Codec<'static> {
    Codec {
        metadata: metadata(),
        encode_raw: unused_encode,
        decode_raw: unused_decode,
    }
}
fn verify_entry(root: &str, bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget, depth: usize) -> Result<(), String> {
    codec().verify_root_with_budget(root, bytes, limits, budget, depth)
}
fn dispatch() -> RawPayloadDispatch<'static> {
    RawPayloadDispatch::new(&[RegisteredRawCodec {
        metadata: metadata(),
        verify_root: verify_entry,
    }])
    .unwrap()
}
fn binding(root: &str) -> PayloadBinding {
    let kind = if root == "RawFixture" { "fixture.raw/v1" } else { "fixture.sibling/v1" };
    PayloadBinding {
        catalog_revision: "tools.fixtures/v1".into(),
        kind: kind.into(),
        descriptor_sha256: metadata()["descriptor_sha256"].as_str().unwrap().into(),
        root: root.into(),
    }
}
fn fixture_bytes(samples: Option<Vec<f64>>) -> Vec<u8> {
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let required_samples = builder.create_vector(&[1.0f64, -0.0, f64::MAX]);
    let required_name = builder.create_string("fixture");
    let samples = samples.map(|v| builder.create_vector(&v));
    let root = RawFixture::create(
        &mut builder,
        &RawFixtureArgs {
            reading: -0.0,
            samples,
            id: u64::MAX,
            flag: true,
            state: FixtureCheck::Ready,
            required_samples: Some(required_samples),
            required_name: Some(required_name),
            ..Default::default()
        },
    );
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    builder.finished_data().to_vec()
}
fn sibling_bytes() -> Vec<u8> {
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let required_samples = builder.create_vector(&[0.5f64]);
    let root = RawFixtureSibling::create(
        &mut builder,
        &RawFixtureSiblingArgs { reading: 1.0, required_samples: Some(required_samples) },
    );
    builder.finish(root, None);
    builder.finished_data().to_vec()
}

#[test]
fn strict_verifier_accepts_generated_fixture_bytes() {
    let codec = codec();
    codec.verify_root("RawFixture", &fixture_bytes(None)).unwrap();
    codec.verify_root("RawFixtureSibling", &sibling_bytes()).unwrap();
}

#[test]
fn strict_verifier_checks_root_identifier() {
    let codec = codec();
    let mut bytes = fixture_bytes(None);
    bytes[4] = b'X';
    assert!(codec.verify_root("RawFixture", &bytes).is_err());
    // Roots without a declared identifier never infer one from four bytes.
    codec.verify_root("RawFixtureSibling", &sibling_bytes()).unwrap();
    // An unidentified root's bytes are not silently accepted as the identified root.
    assert!(codec.verify_root("RawFixture", &sibling_bytes()).is_err());
}

#[test]
fn strict_verifier_enforces_enum_membership() {
    let codec = codec();
    // Present invalid enum scalar.
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let required_samples = builder.create_vector(&[1.0f64]);
    let required_name = builder.create_string("x");
    let root = RawFixture::create(
        &mut builder,
        &RawFixtureArgs {
            state: FixtureCheck(9),
            required_samples: Some(required_samples),
            required_name: Some(required_name),
            ..Default::default()
        },
    );
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    assert!(codec.verify_root("RawFixture", builder.finished_data()).is_err());
    // Invalid enum inside a vector element.
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let required_samples = builder.create_vector(&[1.0f64]);
    let required_name = builder.create_string("x");
    let states = builder.create_vector(&[FixtureCheck::Ready, FixtureCheck(7)]);
    let root = RawFixture::create(
        &mut builder,
        &RawFixtureArgs {
            states: Some(states),
            required_samples: Some(required_samples),
            required_name: Some(required_name),
            ..Default::default()
        },
    );
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    assert!(codec.verify_root("RawFixture", builder.finished_data()).is_err());
}

#[test]
fn strict_verifier_rejects_absent_required_and_malformed_scalars() {
    let codec = codec();
    // Missing the required vector entirely: built below the generated API, which
    // would assert required fields itself before the wire check could run.
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let required_name = builder.create_string("x");
    let start = builder.start_table();
    builder.push_slot_always::<flatbuffers::WIPOffset<_>>(RawFixture::VT_REQUIRED_NAME, required_name);
    let root = builder.end_table(start);
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    assert!(codec.verify_root("RawFixture", builder.finished_data()).is_err());
    // Noncanonical bool.
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let required_samples = builder.create_vector(&[1.0f64]);
    let required_name = builder.create_string("x");
    let root = RawFixture::create(
        &mut builder,
        &RawFixtureArgs {
            flag: true,
            required_samples: Some(required_samples),
            required_name: Some(required_name),
            ..Default::default()
        },
    );
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    let mut bytes = builder.finished_data().to_vec();
    // Overwrite the flag slot: find the byte holding `true` after the table.
    let table = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    let vtable = table - i32::from_le_bytes(bytes[table..table + 4].try_into().unwrap()) as usize;
    let slot = vtable + 4 + 4 * 2;
    let flag_at = table + u16::from_le_bytes(bytes[slot..slot + 2].try_into().unwrap()) as usize;
    bytes[flag_at] = 2;
    assert!(codec.verify_root("RawFixture", &bytes).is_err());
    // NaN and infinity in scalar and vector positions.
    for value in [f64::NAN, f64::INFINITY] {
        let mut builder = flatbuffers::FlatBufferBuilder::new();
        let required_samples = builder.create_vector(&[1.0f64]);
        let required_name = builder.create_string("x");
        let root = RawFixture::create(
            &mut builder,
            &RawFixtureArgs {
                reading: value,
                required_samples: Some(required_samples),
                required_name: Some(required_name),
                ..Default::default()
            },
        );
        builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
        assert!(codec.verify_root("RawFixture", builder.finished_data()).is_err());
        let mut builder = flatbuffers::FlatBufferBuilder::new();
        let required_samples = builder.create_vector(&[1.0f64, value]);
        let required_name = builder.create_string("x");
        let root = RawFixture::create(
            &mut builder,
            &RawFixtureArgs {
                required_samples: Some(required_samples),
                required_name: Some(required_name),
                ..Default::default()
            },
        );
        builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
        assert!(codec.verify_root("RawFixture", builder.finished_data()).is_err());
    }
}

#[test]
fn strict_verifier_rejects_truncated_and_corrupt_structure() {
    let codec = codec();
    let bytes = fixture_bytes(Some(vec![2.0]));
    assert!(codec.verify_root("RawFixture", &bytes[..bytes.len() - 4]).is_err());
    let mut corrupt = bytes.clone();
    corrupt[0] = 0xff; // root offset runs outside the buffer
    assert!(codec.verify_root("RawFixture", &corrupt).is_err());
    // Invalid UTF-8 inside a required string.
    let mut bad = bytes.clone();
    let table = u32::from_le_bytes(bad[0..4].try_into().unwrap()) as usize;
    let vtable = table - i32::from_le_bytes(bad[table..table + 4].try_into().unwrap()) as usize;
    let slot = vtable + 4 + 11 * 2;
    let at = table + u16::from_le_bytes(bad[slot..slot + 2].try_into().unwrap()) as usize;
    let string = at + u32::from_le_bytes(bad[at..at + 4].try_into().unwrap()) as usize;
    bad[string + 4] = 0xff;
    assert!(codec.verify_root("RawFixture", &bad).is_err());
}

#[test]
fn table_field_present_distinguishes_absent_from_empty() {
    let with = fixture_bytes(Some(vec![]));
    let without = fixture_bytes(None);
    for (bytes, expected) in [(&with, true), (&without, false)] {
        let table = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        // field id 1 = optional `samples`; field id 10 = required `required_samples`.
        assert_eq!(table_field_present(bytes, table, 1).unwrap(), expected);
        assert!(table_field_present(bytes, table, 10).unwrap());
    }
    // Out-of-vtable field and corrupt inputs are errors, never guessed presence.
    let table = u32::from_le_bytes(with[0..4].try_into().unwrap()) as usize;
    assert!(!table_field_present(&with, table, 60).unwrap());
    assert!(table_field_present(&with[..8], table, 1).is_err());
    assert!(table_field_present(&with, usize::MAX - 3, 1).is_err());
}

#[test]
fn cumulative_budget_spans_independent_roots() {
    let codec = codec();
    let limits = DecodeLimits {
        max_tables: 2,
        ..DecodeLimits::default()
    };
    let mut budget = DecodeBudget::default();
    // Two sibling roots, each one table: exactly-at passes, then one more fails.
    codec
        .verify_root_with_budget("RawFixtureSibling", &sibling_bytes(), &limits, &mut budget, 0)
        .unwrap();
    codec
        .verify_root_with_budget("RawFixtureSibling", &sibling_bytes(), &limits, &mut budget, 0)
        .unwrap();
    assert!(codec
        .verify_root_with_budget("RawFixtureSibling", &sibling_bytes(), &limits, &mut budget, 0)
        .is_err());
    // An already-exhausted supplied budget is rejected before traversal.
    let mut exhausted = DecodeBudget {
        tables: limits.max_tables + 1,
        apparent_bytes: 0,
    };
    assert!(codec
        .verify_root_with_budget("RawFixtureSibling", &sibling_bytes(), &limits, &mut exhausted, 0)
        .is_err());
    // Initial depth outside range is rejected before traversal.
    let mut fresh = DecodeBudget::default();
    assert!(codec
        .verify_root_with_budget("RawFixtureSibling", &sibling_bytes(), &limits, &mut fresh, limits.max_depth)
        .is_err());
    // Aliased vectors charge apparent bytes per traversal, not per physical span.
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let shared = builder.create_vector(&[1.0f64; 64]);
    let required_name = builder.create_string("x");
    let root = RawFixture::create(
        &mut builder,
        &RawFixtureArgs {
            samples: Some(shared),
            required_samples: Some(shared),
            required_name: Some(required_name),
            ..Default::default()
        },
    );
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    let aliased = builder.finished_data().to_vec();
    let tight = DecodeLimits {
        max_apparent_bytes: 700,
        ..DecodeLimits::default()
    };
    // One traversal of the shared vector fits; the alias charge pushes it over.
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let single = builder.create_vector(&[1.0f64; 64]);
    let required_name = builder.create_string("x");
    let root = RawFixture::create(
        &mut builder,
        &RawFixtureArgs {
            required_samples: Some(single),
            required_name: Some(required_name),
            ..Default::default()
        },
    );
    builder.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    let mut budget = DecodeBudget::default();
    codec
        .verify_root_with_budget("RawFixture", builder.finished_data(), &tight, &mut budget, 0)
        .unwrap();
    assert!(codec
        .verify_root_with_budget("RawFixture", &aliased, &tight, &mut DecodeBudget::default(), 0)
        .is_err());
}

#[test]
fn dispatch_requires_the_complete_exact_tuple() {
    let dispatch = dispatch();
    let bytes = fixture_bytes(None);
    let limits = DecodeLimits::default();
    let mut budget = DecodeBudget::default();
    dispatch
        .verify_with_budget(&binding("RawFixture"), &bytes, &limits, &mut budget, 0)
        .unwrap();
    // Mutating each tuple field independently must reject before any verifier runs.
    for mutate in [
        |b: &mut PayloadBinding| b.catalog_revision = "tools.fixtures/v2".into(),
        |b: &mut PayloadBinding| b.kind = "fixture.sibling/v1".into(),
        |b: &mut PayloadBinding| b.descriptor_sha256 = "0".repeat(64),
        |b: &mut PayloadBinding| b.root = "RawFixtureSibling".into(),
    ] {
        let mut changed = binding("RawFixture");
        mutate(&mut changed);
        assert!(dispatch
            .verify_with_budget(&changed, &bytes, &limits, &mut budget, 0)
            .is_err());
    }
    // A same-shape sibling buffer is not selected under the fixture tuple.
    assert!(dispatch
        .verify_with_budget(&binding("RawFixture"), &sibling_bytes(), &limits, &mut budget, 0)
        .is_err());
    dispatch
        .verify_with_budget(&binding("RawFixtureSibling"), &sibling_bytes(), &limits, &mut budget, 0)
        .unwrap();
}

#[test]
fn dispatch_rejects_duplicate_and_conflicting_registrations() {
    let entry = RegisteredRawCodec {
        metadata: metadata(),
        verify_root: verify_entry,
    };
    // The exact same registration twice is a duplicate, not an upgrade path.
    assert!(RawPayloadDispatch::new(&[entry, entry]).is_err());
    // Same catalog/kind under a different digest is conflicting reuse.
    let conflicting = json!({
        "descriptor_sha256": "f".repeat(64),
        "objects": metadata()["objects"].clone(),
        "enums": {},
        "identifiers": {},
        "catalog": {},
        "payload_catalog": {
            "tools.fixtures/v1|fixture.raw/v1": {
                "catalog_revision": "tools.fixtures/v1",
                "kind": "fixture.raw/v1",
                "descriptor_sha256": "f".repeat(64),
                "root": "RawFixture",
                "input_type": "App.Fixture.V1.RawFixture"
            }
        }
    });
    assert!(RawPayloadDispatch::new(&[
        entry,
        RegisteredRawCodec {
            metadata: &conflicting,
            verify_root: verify_entry,
        },
    ])
    .is_err());
    // Malformed tuples are rejected at registration time.
    for bad in [
        json!({"catalog_revision":"","kind":"k","descriptor_sha256":"d","root":"RawFixture","input_type":"App.Fixture.V1.RawFixture"}),
        json!({"catalog_revision":"c","kind":"","descriptor_sha256":"d","root":"RawFixture","input_type":"App.Fixture.V1.RawFixture"}),
        json!({"catalog_revision":"c","kind":"k","descriptor_sha256":"d","root":"Missing","input_type":"App.Fixture.V1.Missing"}),
        json!({"catalog_revision":"c","kind":"k","descriptor_sha256":"d","root":"RawFixture","input_type":"Wrong.Ns.RawFixture"}),
    ] {
        let meta = json!({
            "descriptor_sha256": "d",
            "objects": metadata()["objects"].clone(),
            "payload_catalog": {"c|k": bad}
        });
        assert!(RawPayloadDispatch::new(&[RegisteredRawCodec {
            metadata: &meta,
            verify_root: verify_entry,
        }])
        .is_err());
    }
}
