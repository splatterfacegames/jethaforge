//! Immutable raw payload registration: the complete (catalog_revision, kind,
//! descriptor_sha256, root) tuple selects one retained reader before bytes are
//! examined. Raw registrations are not operation capabilities and share no
//! dispatch path with `CatalogDispatch`.
use crate::{DecodeBudget, DecodeLimits};
use serde_json::Value;
use std::collections::BTreeMap;

/// Per-bundle strict verifier over generated BFBS metadata.
pub type VerifyRootFn =
    fn(&str, &[u8], &DecodeLimits, &mut DecodeBudget, usize) -> Result<(), String>;

/// One bundle's generated metadata plus its strict raw verifier entrypoint.
#[derive(Clone, Copy)]
pub struct RegisteredRawCodec<'a> {
    pub metadata: &'a Value,
    pub verify_root: VerifyRootFn,
}

/// Caller-supplied complete payload binding; all four fields must match exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadBinding {
    pub catalog_revision: String,
    pub kind: String,
    pub descriptor_sha256: String,
    pub root: String,
}

pub struct RawPayloadDispatch<'a> {
    entries: BTreeMap<[String; 4], (&'a Value, VerifyRootFn)>,
}
impl<'a> RawPayloadDispatch<'a> {
    pub fn new(codecs: &[RegisteredRawCodec<'a>]) -> Result<Self, String> {
        let mut entries = BTreeMap::new();
        let mut pairs = BTreeMap::new();
        for codec in codecs {
            let catalog = codec.metadata["payload_catalog"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let digest = codec.metadata["descriptor_sha256"]
                .as_str()
                .ok_or("Missing descriptor digest")?;
            for (key, record) in catalog {
                let (revision, kind) = key.split_once('|').ok_or("Invalid binding")?;
                if revision.is_empty() || kind.is_empty() {
                    return Err("Invalid binding".into());
                }
                for (name, value) in [
                    ("catalog_revision", record["catalog_revision"].as_str()),
                    ("kind", record["kind"].as_str()),
                    ("descriptor_sha256", record["descriptor_sha256"].as_str()),
                    ("root", record["root"].as_str()),
                ] {
                    match value {
                        Some(v) if !v.is_empty() && !v.contains('|') => {}
                        _ => return Err(format!("Malformed payload registration: {name}")),
                    }
                }
                if record["catalog_revision"].as_str() != Some(revision)
                    || record["kind"].as_str() != Some(kind)
                {
                    return Err("Payload registration does not match its catalog key".into());
                }
                if record["descriptor_sha256"].as_str() != Some(digest) {
                    return Err("Payload registration digest must be the bundle's own BFBS digest".into());
                }
                let root = record["root"].as_str().unwrap().to_owned();
                let input_type = record["input_type"].as_str().unwrap_or("");
                let object = &codec.metadata["objects"][root.as_str()];
                let namespace = object["namespace"].as_str().ok_or("Unknown root")?;
                if object.as_object().is_none() || input_type != format!("{namespace}.{root}") {
                    return Err("Payload registration must name a qualified bundle root".into());
                }
                let pair = (revision.to_owned(), kind.to_owned());
                let tuple = [
                    pair.0.clone(),
                    pair.1.clone(),
                    digest.to_owned(),
                    root.clone(),
                ];
                if entries.contains_key(&tuple) {
                    return Err("Duplicate payload registration".into());
                }
                let record_key = (digest.to_owned(), root.clone());
                if let Some(previous) = pairs.insert(pair, record_key.clone()) {
                    if previous != record_key {
                        return Err("Conflicting payload registration for catalog/kind".into());
                    }
                }
                entries.insert(tuple, (codec.metadata, codec.verify_root));
            }
        }
        Ok(Self { entries })
    }
    /// The full tuple selects the verifier; there is no latest-reader fallback.
    pub fn verify_with_budget(
        &self,
        binding: &PayloadBinding,
        bytes: &[u8],
        limits: &DecodeLimits,
        budget: &mut DecodeBudget,
        initial_depth: usize,
    ) -> Result<(), String> {
        let key = [
            binding.catalog_revision.clone(),
            binding.kind.clone(),
            binding.descriptor_sha256.clone(),
            binding.root.clone(),
        ];
        let (_, verify) = self
            .entries
            .get(&key)
            .ok_or("SCHEMA_INCOMPATIBLE: unknown payload registration")?;
        verify(
            &binding.root,
            bytes,
            limits,
            budget,
            initial_depth,
        )
    }
}
