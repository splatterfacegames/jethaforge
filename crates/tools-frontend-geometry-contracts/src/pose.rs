//! Pose artifact encode/decode and nested PoseData conversion.
//! `local` is an absolute per-joint replacement, not a delta from bind pose.
use crate::validation::*;
use crate::*;
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_mesh::skin::Pose;

fn admit(pose: &Pose, limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<(), String> {
    check_table(budget, limits)?;
    check_elements(pose.local.len(), "locals")?;
    check_elements(pose.morph_weights.len(), "morph_weights")?;
    for m in &pose.local {
        for v in m {
            check_finite(*v, "local")?;
        }
    }
    for v in &pose.morph_weights {
        check_finite(*v, "morph weight")?;
    }
    check_apparent(
        budget,
        limits,
        pose.local
            .len()
            .checked_mul(16)
            .and_then(|n| n.checked_add(pose.morph_weights.len()))
            .and_then(|n| n.checked_mul(8))
            .ok_or_else(|| fail("pose size overflowed"))?,
    )?;
    Ok(())
}

pub fn to_data(pose: &Pose, limits: &DecodeLimits) -> Result<PoseDataT, String> {
    let mut budget = DecodeBudget::default();
    admit(pose, limits, &mut budget)?;
    Ok(PoseDataT {
        local: pose.local.iter().flatten().copied().collect(),
        morph_weights: pose.morph_weights.clone(),
    })
}

fn posv(data: &PoseDataT) -> Result<Pose, String> {
    check_elements(data.local.len(), "locals")?;
    check_elements(data.morph_weights.len(), "morph_weights")?;
    if data.local.len() % 16 != 0 {
        return Err(fail("local length is not a multiple of 16"));
    }
    for v in &data.local {
        check_finite(*v, "local")?;
    }
    for v in &data.morph_weights {
        check_finite(*v, "morph weight")?;
    }
    Ok(Pose {
        local: data
            .local
            .chunks_exact(16)
            .map(|c| {
                let mut m = [0.0f64; 16];
                m.copy_from_slice(c);
                m
            })
            .collect(),
        morph_weights: data.morph_weights.clone(),
    })
}

pub fn from_data(data: &PoseDataT, limits: &DecodeLimits) -> Result<Pose, String> {
    let _ = limits;
    posv(data)
}

pub fn encode_pose(pose: &Pose, limits: &DecodeLimits) -> Result<Vec<u8>, String> {
    let artifact = PoseArtifactT { data: Box::new(to_data(pose, limits)?) };
    let mut builder = crate::mesh::writer();
    let offset = artifact.pack(&mut builder);
    crate::mesh::finish_artifact(builder, offset, None, limits)
}

pub fn decode_pose(bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<Pose, String> {
    crate::geometry_codec().verify_root_with_budget("PoseArtifact", bytes, limits, budget, 0)?;
    let artifact = flatbuffers::root::<crate::PoseArtifact>(bytes)
        .map_err(|e| fail(&format!("generated access failed: {e}")))?
        .unpack();
    posv(&artifact.data)
}
