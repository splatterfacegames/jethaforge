//! The frozen raw-codec/v1 closure verifies generated fixture bytes through the
//! captured types: public limit/budget arguments convert in, charge back out.
#[path = "generated/raw-fixture_generated.rs"]
#[allow(dead_code, unused_imports, clippy::all)]
mod raw_fixture_generated;
use raw_fixture_generated::app::fixture::v1::*;
use serde_json::Value;
use tools_frontend_contracts::releases::raw_v1::{
    self, PayloadBinding, RawPayloadDispatch, RegisteredRawCodec,
};
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};

fn metadata() -> &'static Value {
    static M: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        serde_json::from_str(include_str!("../../../schemas/common/tests/generated/projection.json"))
            .expect("generated fixture descriptor")
    })
}
fn fixture_bytes(samples: Option<Vec<f64>>) -> Vec<u8> {
    let mut b = flatbuffers::FlatBufferBuilder::new();
    let required_samples = b.create_vector(&[1.0f64, -0.0, f64::MAX]);
    let name = b.create_string("fixture");
    let samples = samples.map(|v| b.create_vector(&v));
    let root = RawFixture::create(
        &mut b,
        &RawFixtureArgs {
            reading: -0.0,
            samples,
            required_samples: Some(required_samples),
            required_name: Some(name),
            ..Default::default()
        },
    );
    b.finish(root, Some(RAW_FIXTURE_IDENTIFIER));
    b.finished_data().to_vec()
}
fn captured_verify(
    root: &str,
    bytes: &[u8],
    limits: &DecodeLimits,
    budget: &mut DecodeBudget,
    depth: usize,
) -> Result<(), String> {
    raw_v1::verify_root_with_budget(metadata(), root, bytes, limits, budget, depth)
}

#[test]
fn captured_policy_verifies_and_dispatches() {
    let bytes = fixture_bytes(Some(vec![2.0]));
    raw_v1::verify_root(metadata(), "RawFixture", &bytes).unwrap();
    // Identifier enforcement comes from the captured metadata.
    let mut wrong = bytes.clone();
    wrong[4] = b'X';
    assert!(raw_v1::verify_root(metadata(), "RawFixture", &wrong).is_err());
    // Caller budget is charged through the captured conversion.
    let mut budget = DecodeBudget::default();
    raw_v1::verify_root_with_budget(
        metadata(),
        "RawFixture",
        &bytes,
        &DecodeLimits::default(),
        &mut budget,
        0,
    )
    .unwrap();
    assert!(budget.tables >= 1 && budget.apparent_bytes > 0);
    // Full-tuple dispatch selects the registered verifier.
    let dispatch = RawPayloadDispatch::new(&[RegisteredRawCodec {
        metadata: metadata(),
        verify_root: captured_verify,
    }])
    .unwrap();
    let binding = PayloadBinding {
        catalog_revision: "tools.fixtures/v1".into(),
        kind: "fixture.raw/v1".into(),
        descriptor_sha256: metadata()["descriptor_sha256"].as_str().unwrap().into(),
        root: "RawFixture".into(),
    };
    dispatch
        .verify_with_budget(&binding, &bytes, &DecodeLimits::default(), &mut DecodeBudget::default(), 0)
        .unwrap();
    // One mutated tuple field selects nothing.
    let mut other = binding.clone();
    other.kind = "fixture.raw/v2".into();
    assert!(dispatch
        .verify_with_budget(&other, &bytes, &DecodeLimits::default(), &mut DecodeBudget::default(), 0)
        .is_err());
}

#[test]
fn captured_presence_probe_matches_live() {
    let with = fixture_bytes(Some(vec![]));
    let without = fixture_bytes(None);
    let table_of = |b: &[u8]| u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize;
    for (bytes, field, expected) in [
        (&with[..], 1u16, true),
        (&without[..], 1u16, false),
        (&with[..], 10u16, true),
    ] {
        assert_eq!(
            raw_v1::table_field_present(bytes, table_of(bytes), field).unwrap(),
            expected
        );
    }
    assert!(raw_v1::table_field_present(&with[..8], table_of(&with), 1).is_err());
}
