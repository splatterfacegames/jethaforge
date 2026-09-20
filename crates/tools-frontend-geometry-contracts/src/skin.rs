//! Skin artifact encode/decode: complete per-vertex influence lists as CSR.
//! Order and zero weights are preserved verbatim; nothing is normalized.
use crate::validation::*;
use crate::*;
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_mesh::skin::{Influence, Skin};

fn admit(skin: &Skin, limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<(), String> {
    check_table(budget, limits)?;
    check_elements(skin.influences.len(), "vertices")?;
    let mut total = 0usize;
    for influences in &skin.influences {
        total = total
            .checked_add(influences.len())
            .ok_or_else(|| fail("influence count overflowed"))?;
        check_elements(total, "influences")?;
        let mut seen = std::collections::HashSet::with_capacity(influences.len());
        for influence in influences {
            if !seen.insert(influence.joint) {
                return Err(fail("duplicate joint within a vertex"));
            }
            check_finite(influence.weight, "weight")?;
        }
    }
    check_apparent(
        budget,
        limits,
        total
            .checked_mul(12)
            .and_then(|n| n.checked_add(skin.influences.len().checked_add(1)?.checked_mul(4)?))
            .ok_or_else(|| fail("skin size overflowed"))?,
    )?;
    Ok(())
}

pub fn to_data(skin: &Skin, limits: &DecodeLimits) -> Result<SkinDataT, String> {
    let mut budget = DecodeBudget::default();
    admit(skin, limits, &mut budget)?;
    let mut offsets = Vec::with_capacity(skin.influences.len() + 1);
    let mut joint_indices = Vec::new();
    let mut weights = Vec::new();
    offsets.push(0u32);
    for influences in &skin.influences {
        for influence in influences {
            joint_indices.push(influence.joint);
            weights.push(influence.weight);
        }
        offsets.push(
            u32::try_from(joint_indices.len()).map_err(|_| fail("influence count exceeds u32"))?,
        );
    }
    Ok(SkinDataT {
        vertex_offsets: offsets,
        joint_indices,
        weights,
    })
}

fn csrv(data: &SkinDataT) -> Result<Skin, String> {
    check_elements(data.vertex_offsets.len(), "vertex_offsets")?;
    check_elements(data.joint_indices.len(), "joint_indices")?;
    check_elements(data.weights.len(), "weights")?;
    if data.vertex_offsets.is_empty() {
        return Err(fail("vertex_offsets must hold at least one entry"));
    }
    if data.vertex_offsets[0] != 0 {
        return Err(fail("vertex_offsets must start at 0"));
    }
    if data.joint_indices.len() != data.weights.len() {
        return Err(fail("joint_indices and weights differ in length"));
    }
    for pair in data.vertex_offsets.windows(2) {
        if pair[1] < pair[0] {
            return Err(fail("vertex_offsets must be nondecreasing"));
        }
    }
    let last = *data.vertex_offsets.last().unwrap() as usize;
    if last != data.joint_indices.len() {
        return Err(fail("vertex_offsets must end at the influence count"));
    }
    let mut influences = Vec::with_capacity(data.vertex_offsets.len() - 1);
    for window in data.vertex_offsets.windows(2) {
        let start = window[0] as usize;
        let end = window[1] as usize;
        let mut seen = std::collections::HashSet::with_capacity(end - start);
        let mut vertex = Vec::with_capacity(end - start);
        for index in start..end {
            let joint = data.joint_indices[index];
            if !seen.insert(joint) {
                return Err(fail("duplicate joint within a vertex"));
            }
            check_finite(data.weights[index], "weight")?;
            vertex.push(Influence { joint, weight: data.weights[index] });
        }
        influences.push(vertex);
    }
    Ok(Skin { influences })
}

pub fn from_data(data: &SkinDataT, limits: &DecodeLimits) -> Result<Skin, String> {
    let _ = limits;
    csrv(data)
}

pub fn encode_skin(skin: &Skin, limits: &DecodeLimits) -> Result<Vec<u8>, String> {
    let artifact = SkinArtifactT { data: Box::new(to_data(skin, limits)?) };
    let mut builder = crate::mesh::writer();
    let offset = artifact.pack(&mut builder);
    crate::mesh::finish_artifact(builder, offset, None, limits)
}

pub fn decode_skin(bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<Skin, String> {
    crate::geometry_codec().verify_root_with_budget("SkinArtifact", bytes, limits, budget, 0)?;
    let artifact = flatbuffers::root::<crate::SkinArtifact>(bytes)
        .map_err(|e| fail(&format!("generated access failed: {e}")))?
        .unpack();
    csrv(&artifact.data)
}
