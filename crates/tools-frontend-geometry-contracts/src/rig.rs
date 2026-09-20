//! Rig artifact encode/decode and nested RigData conversion.
//! Joint parents admit arbitrary input order; the graph must be acyclic.
use crate::validation::*;
use crate::*;
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_mesh::skin::Rig;

fn admit(rig: &Rig, limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<(), String> {
    check_table(budget, limits)?;
    check_elements(rig.joints.len(), "joints")?;
    check_elements(rig.inverse_bind.len(), "inverse_bind")?;
    if rig.joints.len() > limits.max_tables {
        return Err(fail("joint count exceeds max_tables"));
    }
    let mut ids = std::collections::HashSet::with_capacity(rig.joints.len());
    for joint in &rig.joints {
        check_table(budget, limits)?;
        if joint.id.is_empty() {
            return Err(fail("joint id is empty"));
        }
        if joint.id.len() > limits.max_string_bytes {
            return Err(fail("joint id exceeds max_string_bytes"));
        }
        if !ids.insert(joint.id.as_str()) {
            return Err(fail("duplicate joint id"));
        }
        if let Some(parent) = joint.parent {
            if usize::try_from(parent).map_err(|_| fail("parent index overflowed"))? >= rig.joints.len() {
                return Err(fail("parent index out of range"));
            }
        }
        for v in &joint.rest_local {
            check_finite(*v, "rest_local")?;
        }
    }
    // Parent graph must be acyclic regardless of joint array order; a joint may
    // be declared before or after its parent. Iterative DFS, 0=open 1=visiting
    // 2=done, so joint count is bounded by memory, not recursion.
    {
        let n = rig.joints.len();
        let mut state = vec![0u8; n];
        for start in 0..n {
            if state[start] == 2 {
                continue;
            }
            let mut stack = vec![start];
            while let Some(&at) = stack.last() {
                if state[at] == 0 {
                    state[at] = 1;
                    if let Some(parent) = rig.joints[at].parent {
                        let next = parent as usize;
                        if state[next] == 1 {
                            return Err(fail("joint parent cycle"));
                        }
                        if state[next] == 0 {
                            stack.push(next);
                        }
                    }
                } else {
                    state[at] = 2;
                    stack.pop();
                }
            }
        }
    }
    for m in &rig.inverse_bind {
        for v in m {
            check_finite(*v, "inverse_bind")?;
        }
    }
    if rig.inverse_bind.len() != rig.joints.len() {
        return Err(fail("inverse_bind must carry one 16-value matrix per joint"));
    }
    let bytes = rig
        .inverse_bind
        .len()
        .checked_add(rig.joints.len())
        .and_then(|m| m.checked_mul(16 * 8))
        .ok_or_else(|| fail("rig size overflowed"))?;
    check_apparent(budget, limits, bytes)?;
    Ok(())
}

pub fn to_data(rig: &Rig, limits: &DecodeLimits) -> Result<RigDataT, String> {
    let mut budget = DecodeBudget::default();
    admit(rig, limits, &mut budget)?;
    Ok(RigDataT {
        joints: rig
            .joints
            .iter()
            .map(|j| RigJointT {
                id: j.id.clone(),
                parent: j.parent.map(|p| Box::new(OptionalJointIndexT { value: p })),
                rest_local: Box::new(Matrix4dT { values: j.rest_local.to_vec() }),
            })
            .collect(),
        inverse_bind: rig.inverse_bind.iter().flatten().copied().collect(),
    })
}

pub fn from_data(data: &RigDataT, limits: &DecodeLimits) -> Result<Rig, String> {
    check_elements(data.joints.len(), "joints")?;
    check_elements(data.inverse_bind.len(), "inverse_bind")?;
    if data.inverse_bind.len() % 16 != 0 {
        return Err(fail("inverse_bind length is not a multiple of 16"));
    }
    if data.inverse_bind.len() != data.joints.len().checked_mul(16).ok_or_else(|| fail("rig size overflowed"))? {
        return Err(fail("inverse_bind must carry one matrix per joint"));
    }
    let mut joints = Vec::with_capacity(data.joints.len());
    for j in &data.joints {
        matrix_admit(&j.rest_local.values, "rest_local")?;
        let mut rest_local = [0.0f64; 16];
        rest_local.copy_from_slice(&j.rest_local.values);
        joints.push(tools_frontend_mesh::skin::Joint {
            id: j.id.clone(),
            parent: j.parent.as_ref().map(|p| p.value),
            rest_local,
        });
    }
    let rig = Rig {
        joints,
        inverse_bind: data
            .inverse_bind
            .chunks_exact(16)
            .map(|c| {
                let mut m = [0.0f64; 16];
                m.copy_from_slice(c);
                m
            })
            .collect(),
    };
    let mut budget = DecodeBudget::default();
    admit(&rig, limits, &mut budget).map(|_| rig)
}

pub fn encode_rig(rig: &Rig, limits: &DecodeLimits) -> Result<Vec<u8>, String> {
    let artifact = RigArtifactT { data: Box::new(to_data(rig, limits)?) };
    let mut builder = crate::mesh::writer();
    let offset = artifact.pack(&mut builder);
    crate::mesh::finish_artifact(builder, offset, None, limits)
}

pub fn decode_rig(bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<Rig, String> {
    crate::geometry_codec().verify_root_with_budget("RigArtifact", bytes, limits, budget, 0)?;
    let artifact = flatbuffers::root::<crate::RigArtifact>(bytes)
        .map_err(|e| fail(&format!("generated access failed: {e}")))?
        .unpack();
    from_data(&artifact.data, limits)
}
