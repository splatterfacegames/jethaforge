use serde_json::{Value, json};
use tools_frontend_contracts::{Codec, DecodeBudget, DecodeLimits};
pub const MAX_FRAME_BYTES: usize = 1_048_576;
const LIMITS: DecodeLimits = DecodeLimits {
    max_bytes: MAX_FRAME_BYTES,
    max_depth: 32,
    max_tables: 100000,
    max_apparent_bytes: 64 * 1024 * 1024,
    max_string_bytes: 1024,
    max_detail_bytes: 4096,
};
#[derive(Default)]
struct ValidationBudget {
    wire: DecodeBudget,
    semantic_tables: usize,
}
type Result<T> = std::result::Result<T, String>;
pub struct RuntimeCodec {
    raw: Codec<'static>,
    external: Vec<(Value, Codec<'static>)>,
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn positive(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.parse::<u64>().is_ok_and(|n| n > 0 && n.to_string() == s))
}
fn flat(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 255
            && s.as_bytes()[0].is_ascii_alphanumeric()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}
fn identity(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| !s.is_empty() && s.len() <= 255 && s.chars().all(|c| !c.is_control()))
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn same(a: &Value, b: &Value) -> bool {
    ["catalog_revision", "kind", "descriptor_sha256", "root"]
        .iter()
        .all(|k| a[*k] == b[*k])
}
fn bytes(v: &Value) -> Result<Vec<u8>> {
    serde_json::from_value(v.clone()).map_err(|_| "WORKER_PAYLOAD_INVALID".into())
}
fn ensure(condition: bool, code: &str) -> Result<()> {
    if condition { Ok(()) } else { Err(code.into()) }
}
impl Default for RuntimeCodec {
    fn default() -> Self {
        Self::new()
    }
}
impl RuntimeCodec {
    pub fn new() -> Self {
        static META: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        Self {
            raw: Codec {
                metadata: META.get_or_init(|| {
                    serde_json::from_str(include_str!(
                        "../../../schemas/runtime/generated/projection.json"
                    ))
                    .expect("generated runtime metadata")
                }),
                encode_raw: crate::projection_generated::encode_raw,
                decode_raw: crate::projection_generated::decode_raw,
            },
            external: vec![],
        }
    }
    pub fn catalog(&self) -> &Value {
        &self.raw.metadata["runtime_catalog"]
    }
    pub fn encode_json(&self, root: &str, value: &Value) -> Result<Vec<u8>> {
        let data = self.raw.encode_json(root, value)?;
        ensure(data.len() <= MAX_FRAME_BYTES, "WORKER_PROTOCOL_LIMIT")?;
        self.decode_json(root, &data)?;
        Ok(data)
    }
    pub fn decode_json(&self, root: &str, data: &[u8]) -> Result<Value> {
        ensure(data.len() <= MAX_FRAME_BYTES, "WORKER_PROTOCOL_LIMIT")?;
        let mut budget = ValidationBudget::default();
        let value = self
            .raw
            .decode_json_with_budget(root, data, &LIMITS, &mut budget.wire, 0)?;
        self.validate_inner(root, &value, 0, &mut budget)?;
        Ok(value)
    }
    pub fn register_payload(&mut self, registration: Value, codec: Codec<'static>) -> Result<()> {
        ensure(
            digest(s(&registration, "descriptor_sha256"))
                && ["catalog_revision", "kind", "root"]
                    .iter()
                    .all(|k| !s(&registration, k).is_empty())
                && !self.external.iter().any(|(r, _)| same(r, &registration))
                && !same(&self.catalog()[s(&registration, "root")], &registration),
            "PAYLOAD_REGISTRATION_INVALID",
        )?;
        ensure(
            codec.metadata["descriptor_sha256"] == registration["descriptor_sha256"]
                && codec.metadata["objects"][s(&registration, "root")].is_object(),
            "PAYLOAD_METADATA_REQUIRED",
        )?;
        self.external.push((registration, codec));
        Ok(())
    }
    pub fn payload(&self, root: &str, value: &Value) -> Result<Value> {
        let r = &self.catalog()[root];
        ensure(r.is_object(), "SCHEMA_INCOMPATIBLE")?;
        Ok(
            json!({"catalog_revision":r["catalog_revision"],"kind":r["kind"],"descriptor_sha256":r["descriptor_sha256"],"root":root,"bytes":self.encode_json(root,value)?}),
        )
    }
    pub fn frame(
        &self,
        root: &str,
        value: &Value,
        session_id: &str,
        sequence: u64,
        request_id: Option<&str>,
        reply_to: Option<&str>,
    ) -> Result<Value> {
        let r = &self.catalog()[root];
        ensure(r.is_object(), "SCHEMA_INCOMPATIBLE")?;
        let mut frame = json!({"protocol_version":1,"session_id":session_id,"sequence":sequence.to_string(),"kind":r["kind"],"payload_catalog_revision":r["catalog_revision"],"payload_descriptor":r["descriptor_sha256"],"payload":self.encode_json(root,value)?});
        if let Some(id) = request_id {
            frame["request_id"] = json!(id);
        }
        if let Some(id) = reply_to {
            frame["reply_to"] = json!(id);
        }
        self.validate("WorkerFrame", &frame, 0)?;
        Ok(frame)
    }
    fn validate(&self, root: &str, v: &Value, depth: usize) -> Result<()> {
        self.validate_inner(root, v, depth, &mut ValidationBudget::default())
    }
    fn validate_inner(
        &self,
        root: &str,
        v: &Value,
        depth: usize,
        visited: &mut ValidationBudget,
    ) -> Result<()> {
        visited.semantic_tables += 1;
        ensure(
            depth < 32 && visited.semantic_tables <= 100000,
            "WORKER_PROTOCOL_LIMIT",
        )?;
        let fields = self.raw.metadata["objects"][root]["fields"]
            .as_array()
            .ok_or("SCHEMA_INCOMPATIBLE")?;
        for f in fields {
            let name = s(f, "name");
            let value = &v[name];
            if value.is_null() {
                continue;
            }
            let t = &f["type"];
            if s(t, "base_type") == "String" {
                let text = value.as_str().ok_or("WORKER_PAYLOAD_INVALID")?;
                ensure(
                    text.len()
                        <= if ["message", "detail"].contains(&name) {
                            4096
                        } else {
                            1024
                        },
                    "WORKER_PROTOCOL_LIMIT",
                )?;
                if name.ends_with("sha256")
                    || [
                        "input_descriptor",
                        "result_descriptor",
                        "payload_descriptor",
                    ]
                    .contains(&name)
                {
                    ensure(digest(text), "INVALID_DIGEST")?;
                }
            }
            if s(t, "base_type") == "Obj" {
                self.validate_inner(s(t, "object"), value, depth + 1, visited)?;
            }
            if s(t, "base_type") == "Vector" && s(t, "element") == "Obj" {
                for item in value.as_array().ok_or("WORKER_PAYLOAD_INVALID")? {
                    self.validate_inner(s(t, "object"), item, depth + 1, visited)?;
                }
            }
        }
        match root {
            "BoundPayload" => {
                let data = bytes(&v["bytes"])?;
                ensure(data.len() <= MAX_FRAME_BYTES, "WORKER_PROTOCOL_LIMIT")?;
                if self.catalog()[s(v, "root")].is_object()
                    && same(&self.catalog()[s(v, "root")], v)
                {
                    let nested = self.raw.decode_json_with_budget(
                        s(v, "root"),
                        &data,
                        &LIMITS,
                        &mut visited.wire,
                        depth + 1,
                    )?;
                    self.validate_inner(s(v, "root"), &nested, depth + 1, visited)?;
                } else if let Some((_, codec)) = self.external.iter().find(|(r, _)| same(r, v)) {
                    let external_limits = DecodeLimits { max_string_bytes: MAX_FRAME_BYTES, max_detail_bytes: MAX_FRAME_BYTES, ..LIMITS };
                    codec.decode_json_with_budget(
                        s(v, "root"),
                        &data,
                        &external_limits,
                        &mut visited.wire,
                        depth + 1,
                    )?;
                } else {
                    return Err("SCHEMA_INCOMPATIBLE".into());
                }
            }
            "WorkerFrame" => {
                ensure(
                    v["protocol_version"] == 1
                        && identity(&v["session_id"])
                        && positive(&v["sequence"]),
                    "WORKER_FRAME_INVALID",
                )?;
                let r = self
                    .catalog()
                    .as_object()
                    .unwrap()
                    .values()
                    .find(|r| {
                        r["catalog_revision"] == v["payload_catalog_revision"]
                            && r["kind"] == v["kind"]
                            && r["descriptor_sha256"] == v["payload_descriptor"]
                            && r["correlation"].is_string()
                    })
                    .ok_or("SCHEMA_INCOMPATIBLE")?;
                let request = !v["request_id"].is_null();
                let reply = !v["reply_to"].is_null();
                ensure(
                    match s(r, "correlation") {
                        "request" => request && !reply,
                        "reply" => reply && !request,
                        "event" => !request && !reply,
                        _ => false,
                    },
                    "WORKER_CORRELATION_INVALID",
                )?;
                ensure(
                    (!request || identity(&v["request_id"]))
                        && (!reply || identity(&v["reply_to"])),
                    "WORKER_CORRELATION_INVALID",
                )?;
                let nested = self.raw.decode_json_with_budget(
                    s(r, "root"),
                    &bytes(&v["payload"])?,
                    &LIMITS,
                    &mut visited.wire,
                    depth + 1,
                )?;
                self.validate_inner(s(r, "root"), &nested, depth + 1, visited)?;
                ensure(
                    s(r, "root") != "WorkerStart" || nested["request_id"] == v["request_id"],
                    "WORKER_CORRELATION_INVALID",
                )?;
            }
            "WorkerStart" | "AttemptFence" => {
                ensure(
                    positive(&v["generation"])
                        && ["namespace", "launch_id", "attempt_id", "job_id"]
                            .iter()
                            .all(|k| identity(&v[*k])),
                    "ATTEMPT_BINDING_INVALID",
                )?;
                if root == "WorkerStart" {
                    let p = &v["parameters"];
                    let e = &v["executor"];
                    ensure(
                        p["descriptor_sha256"] == e["input_descriptor"]
                            && p["catalog_revision"] == e["catalog_revision"]
                            && p["kind"] == e["kind"],
                        "EXECUTOR_BINDING_INVALID",
                    )?;
                    let tokens = v["input_tokens"].as_array().ok_or("INPUT_TOKEN_INVALID")?;
                    let set: std::collections::BTreeSet<_> =
                        tokens.iter().map(|t| s(t, "artifact_id")).collect();
                    ensure(set.len() == tokens.len(), "INPUT_TOKEN_INVALID")?;
                }
            }
            "WorkerInputToken" | "WorkerOutputToken" => {
                ensure(flat(&v["token"]), "WORKER_TOKEN_INVALID")?
            }
            "WorkerProgress" | "JobProgress" => {
                if let Some(f) = v["fraction"].as_f64() {
                    ensure(
                        f.is_finite() && (0.0..=1.0).contains(&f),
                        "PROGRESS_INVALID",
                    )?;
                }
                if let (Some(c), Some(t)) = (v["completed"].as_str(), v["total"].as_str()) {
                    ensure(
                        c.parse::<u64>().map_err(|_| "PROGRESS_INVALID")?
                            <= t.parse::<u64>().map_err(|_| "PROGRESS_INVALID")?,
                        "PROGRESS_INVALID",
                    )?;
                }
            }
            "JobBudget" => ensure(
                [
                    "wall_time_ms",
                    "process_memory_bytes",
                    "scratch_bytes",
                    "output_bytes",
                ]
                .iter()
                .all(|k| positive(&v[*k]))
                    && v["output_count"].as_u64().unwrap_or(0) > 0
                    && v["max_processes"].as_u64().unwrap_or(0) > 0,
                "JOB_BUDGET_INVALID",
            )?,
            "WorkerNegotiatedLimits" => ensure(
                (8..=MAX_FRAME_BYTES as u64).contains(&v["frame_bytes"].as_u64().unwrap_or(0))
                    && (1..=4194304).contains(&v["chunk_bytes"].as_u64().unwrap_or(0))
                    && (1..=8).contains(&v["queue_frames"].as_u64().unwrap_or(0))
                    && positive(&v["heartbeat_interval_ms"])
                    && positive(&v["heartbeat_timeout_ms"]),
                "WORKER_LIMITS_INVALID",
            )?,
            "WorkerReady" => ensure(v["selected_version"] == 1, "PROTOCOL_INCOMPATIBLE")?,
            "WorkerHello" => {
                let versions = v["versions"].as_array().ok_or("PROTOCOL_INCOMPATIBLE")?;
                let set: std::collections::BTreeSet<_> =
                    versions.iter().map(Value::to_string).collect();
                ensure(
                    versions.contains(&json!(1)) && set.len() == versions.len(),
                    "PROTOCOL_INCOMPATIBLE",
                )?;
            }
            "RuntimeEvent" => ensure(
                s(v, "stream") == "tools.runtime/v1",
                "RUNTIME_CURSOR_STREAM_INVALID",
            )?,
            "JobView" | "AttemptView" => ensure(
                (v["observation"] == 5) == (!v["outcome"].is_null()),
                "JOB_OUTCOME_INVALID",
            )?,
            _ => {}
        }
        if root.starts_with("Worker")
            && ((root == "WorkerStart" && !positive(&v["controller_epoch"]))
                || (!v["fence"].is_null() && !positive(&v["fence"]["controller_epoch"])))
        {
            return Err("ATTEMPT_BINDING_INVALID".into());
        }
        Ok(())
    }
    pub fn validate_ready(&self, hello: &Value, ready: &Value) -> Result<()> {
        let hello = self.decode_json("WorkerHello", &self.encode_json("WorkerHello", hello)?)?;
        let ready = self.decode_json("WorkerReady", &self.encode_json("WorkerReady", ready)?)?;
        ensure(
            hello["host_nonce"] == ready["host_nonce"]
                && hello["executor"] == ready["executor"]
                && hello["versions"]
                    .as_array()
                    .unwrap()
                    .contains(&ready["selected_version"])
                && ready["capabilities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|c| hello["capabilities"].as_array().unwrap().contains(c)),
            "WORKER_CAPABILITY_MISMATCH",
        )?;
        for k in ["frame_bytes", "chunk_bytes", "queue_frames"] {
            ensure(
                ready["limits"][k].as_u64() <= hello["limits"][k].as_u64(),
                "WORKER_CAPABILITY_MISMATCH",
            )?;
        }
        for k in ["heartbeat_interval_ms", "heartbeat_timeout_ms"] {
            ensure(
                ready["limits"][k] == hello["limits"][k],
                "WORKER_CAPABILITY_MISMATCH",
            )?;
        }
        Ok(())
    }
}
