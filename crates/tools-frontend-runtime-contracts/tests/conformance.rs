use serde_json::{Value, json};
use tools_frontend_runtime_contracts::runtime_codec;
fn fixtures() -> Value {
    serde_json::from_str(include_str!("../../../schemas/runtime/tests/fixtures.json")).unwrap()
}
fn field(bytes: &[u8], table: usize, id: usize) -> usize {
    let back = i32::from_le_bytes(bytes[table..table + 4].try_into().unwrap());
    let vtable = (table as isize - back as isize) as usize;
    let slot = vtable + 4 + id * 2;
    let offset = u16::from_le_bytes(bytes[slot..slot + 2].try_into().unwrap()) as usize;
    assert!(offset > 0);
    table + offset
}
#[test]
fn malformed_scalars_and_nested_alias_budgets_fail_before_expansion() {
    let directory =
        std::path::PathBuf::from(std::env::var("RUNTIME_INVALID_DIR").unwrap_or_else(|_| {
            format!(
                "{}/../../schemas/runtime/tests/generated/invalid",
                env!("CARGO_MANIFEST_DIR")
            )
        }));
    let cases: Value =
        serde_json::from_slice(&std::fs::read(directory.join("manifest.json")).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let mut codec = runtime_codec();
        if case["external_registration"].is_object() {
            static META: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
            let external = tools_frontend_contracts::Codec {
                metadata: META.get_or_init(|| {
                    serde_json::from_str(include_str!(
                        "../../../schemas/runtime/generated/projection.json"
                    ))
                    .unwrap()
                }),
                encode_raw: |root, value| runtime_codec().encode_json(root, value),
                decode_raw: |root, data| runtime_codec().decode_json(root, data),
            };
            codec
                .register_payload(case["external_registration"].clone(), external)
                .unwrap();
        }
        let bytes = std::fs::read(directory.join(case["file"].as_str().unwrap())).unwrap();
        let error = codec
            .decode_json(case["root"].as_str().unwrap(), &bytes)
            .expect_err("malformed input accepted");
        if case["name"].as_str().unwrap().contains("alias_budget") {
            assert!(error.contains("Apparent"), "unexpected error: {error}");
        }
    }
}
#[test]
fn wire_nonfinite_progress_is_rejected_before_optional_json_projection() {
    let codec = runtime_codec();
    let progress = json!({"stage_id":"fixture-stage","fraction":0.0});
    let mut job = fixtures()["JobView"].clone();
    job["progress"] = progress.clone();
    for (root, value, path) in [
        (
            "WorkerProgress",
            fixtures()["WorkerProgress"].clone(),
            vec![4],
        ),
        ("JobProgress", progress, vec![3]),
        ("JobView", job, vec![14, 3]),
    ] {
        for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut data = codec.encode_json(root, &value).unwrap();
            let mut table = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
            for id in &path[..path.len() - 1] {
                let slot = field(&data, table, *id);
                table =
                    slot + u32::from_le_bytes(data[slot..slot + 4].try_into().unwrap()) as usize;
            }
            let slot = field(&data, table, *path.last().unwrap());
            data[slot..slot + 8].copy_from_slice(&number.to_le_bytes());
            assert!(
                codec.decode_json(root, &data).is_err(),
                "{root} accepted {number}"
            );
        }
    }
}
#[test]
fn exact_u64_absence_and_invalid_envelopes() {
    let codec = runtime_codec();
    let mut fixture = fixtures()["WorkerStart"].clone();
    for generation in ["9007199254740993", "18446744073709551615"] {
        fixture["generation"] = json!(generation);
        let decoded = codec
            .decode_json(
                "WorkerStart",
                &codec.encode_json("WorkerStart", &fixture).unwrap(),
            )
            .unwrap();
        assert_eq!(decoded["generation"], generation);
        assert!(decoded.get("progress").is_none());
    }
    let frame = codec
        .frame(
            "WorkerStart",
            &fixture,
            "session-1",
            1,
            Some("start-1"),
            None,
        )
        .unwrap();
    for (field, value) in [
        ("reply_to", json!("other")),
        ("payload_descriptor", json!("0".repeat(64))),
        ("sequence", json!("0")),
    ] {
        let mut invalid = frame.clone();
        invalid[field] = value;
        assert!(codec.encode_json("WorkerFrame", &invalid).is_err());
    }
    assert!(codec.decode_json("WorkerFrame", &[0; 8]).is_err());
}
#[test]
fn progress_zero_and_capabilities_are_not_success_authority() {
    let codec = runtime_codec();
    let f = fixtures();
    let bytes = codec
        .encode_json("WorkerProgress", &f["WorkerProgress"])
        .unwrap();
    let decoded = codec.decode_json("WorkerProgress", &bytes).unwrap();
    assert_eq!(decoded["completed"], "0");
    assert_eq!(decoded["fraction"], 0.0);
    codec
        .validate_ready(&f["WorkerHello"], &f["WorkerReady"])
        .unwrap();
    let mut ready = f["WorkerReady"].clone();
    ready["capabilities"] = json!(["unregistered"]);
    assert!(codec.validate_ready(&f["WorkerHello"], &ready).is_err());
}
#[test]
fn freshly_encode_decode_every_fixture() {
    let codec = runtime_codec();
    assert_eq!(
        fixtures().as_object().unwrap().keys().collect::<Vec<_>>(),
        codec
            .catalog()
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>()
    );
    for (root, value) in fixtures().as_object().unwrap() {
        let encoded = codec.encode_json(root, value).unwrap();
        let decoded = codec.decode_json(root, &encoded).unwrap();
        assert_eq!(codec.encode_json(root, &decoded).unwrap(), encoded);
    }
}
#[allow(unused_imports, clippy::all)]
mod retained_v1 {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/generated/v1/retained_generated.rs"
    ));
    pub use runtime_fixture::v1::*;
    mod projection {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/generated/v1/projection_generated.rs"
        ));
    }
    pub fn codec() -> tools_frontend_contracts::Codec<'static> {
        static META: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        tools_frontend_contracts::Codec {
            metadata: META.get_or_init(|| {
                serde_json::from_str(include_str!(
                    "../../../schemas/runtime/tests/generated/v1/projection.json"
                ))
                .unwrap()
            }),
            encode_raw: projection::encode_raw,
            decode_raw: projection::decode_raw,
        }
    }
}
#[allow(unused_imports, clippy::all)]
mod retained_v2 {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/generated/v2/retained_generated.rs"
    ));
    pub use runtime_fixture::v1::*;
    mod projection {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/generated/v2/projection_generated.rs"
        ));
    }
    pub fn codec() -> tools_frontend_contracts::Codec<'static> {
        static META: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        tools_frontend_contracts::Codec {
            metadata: META.get_or_init(|| {
                serde_json::from_str(include_str!(
                    "../../../schemas/runtime/tests/generated/v2/projection.json"
                ))
                .unwrap()
            }),
            encode_raw: projection::encode_raw,
            decode_raw: projection::decode_raw,
        }
    }
}
#[test]
fn retained_nested_binding_survives_additive_registration() {
    let mut runtime = runtime_codec();
    let mut payloads = vec![];
    for (version, codec) in [("v1", retained_v1::codec()), ("v2", retained_v2::codec())] {
        let registration = json!({"catalog_revision":format!("fixture.runtime/{version}"),"kind":"fixture.payload/v1","root":"RetainedRuntimePayload","descriptor_sha256":codec.metadata["descriptor_sha256"]});
        let mut value = json!({"value":"18446744073709551615"});
        if version == "v2" {
            value["note"] = json!("x".repeat(2048));
        }
        let data = codec.encode_json("RetainedRuntimePayload", &value).unwrap();
        runtime
            .register_payload(registration.clone(), codec)
            .unwrap();
        let mut payload = registration;
        payload["bytes"] = json!(data);
        payloads.push(payload);
    }
    for payload in &payloads {
        assert_eq!(
            runtime
                .decode_json(
                    "BoundPayload",
                    &runtime.encode_json("BoundPayload", payload).unwrap()
                )
                .unwrap(),
            *payload
        );
    }
    payloads[0]["descriptor_sha256"] = json!("0".repeat(64));
    assert!(runtime.encode_json("BoundPayload", &payloads[0]).is_err());
}
