//! Mesh/Topology artifact encode/decode and nested MeshData conversion.
//! Representation admission only: counts, unique IDs, index ranges, finiteness.
use crate::validation::*;
use crate::*;
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_mesh::Mesh;

fn admit(mesh: &Mesh, positions: bool, limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<(), String> {
    check_table(budget, limits)?;
    check_elements(mesh.vertex_ids.len(), "vertex_ids")?;
    check_elements(mesh.face_ids.len(), "face_ids")?;
    check_elements(mesh.triangles.len(), "triangles")?;
    if mesh.positions.len() != mesh.vertex_ids.len() {
        return Err(fail("positions must hold one 3d point per vertex id"));
    }
    if mesh.triangles.len() != mesh.face_ids.len() {
        return Err(fail("triangles must hold one face per face id"));
    }
    // One unique stable identity per vertex and per face.
    {
        let mut ids = std::collections::HashSet::with_capacity(mesh.vertex_ids.len());
        for id in &mesh.vertex_ids {
            if !ids.insert(*id) {
                return Err(fail("duplicate vertex id"));
            }
        }
        let mut ids = std::collections::HashSet::with_capacity(mesh.face_ids.len());
        for id in &mesh.face_ids {
            if !ids.insert(*id) {
                return Err(fail("duplicate face id"));
            }
        }
    }
    for (face, t) in mesh.triangles.iter().enumerate() {
        for index in t {
            if *index as usize >= mesh.vertex_ids.len() {
                return Err(fail(&format!("triangle {face} index {index} out of range")));
            }
        }
    }
    if positions {
        check_elements(mesh.positions.len(), "positions")?;
        for v in mesh.positions.iter().flatten() {
            check_finite(*v, "position")?;
        }
    }
    let bytes = mesh
        .positions
        .len()
        .checked_mul(8)
        .and_then(|n| n.checked_add(mesh.triangles.len().checked_mul(4)?))
        .and_then(|n| n.checked_add(mesh.vertex_ids.len().checked_mul(8)?))
        .and_then(|n| n.checked_add(mesh.face_ids.len().checked_mul(8)?))
        .ok_or_else(|| fail("apparent size overflowed"))?;
    check_apparent(budget, limits, bytes)?;
    if bytes > limits.max_bytes {
        return Err(fail("input scalar bytes exceed max_bytes"));
    }
    Ok(())
}

pub fn to_data(mesh: &Mesh, limits: &DecodeLimits) -> Result<MeshDataT, String> {
    let mut budget = DecodeBudget::default();
    admit(mesh, true, limits, &mut budget)?;
    Ok(MeshDataT {
        positions: mesh.positions.iter().flatten().copied().collect(),
        triangles: mesh.triangles.iter().flatten().copied().collect(),
        vertex_ids: mesh.vertex_ids.clone(),
        face_ids: mesh.face_ids.clone(),
    })
}

pub fn from_data(data: &MeshDataT, limits: &DecodeLimits) -> Result<Mesh, String> {
    let mut budget = DecodeBudget::default();
    check_elements(data.positions.len(), "positions")?;
    check_elements(data.triangles.len(), "triangles")?;
    check_elements(data.vertex_ids.len(), "vertex_ids")?;
    check_elements(data.face_ids.len(), "face_ids")?;
    // Counts are admitted before any engine vector is allocated.
    if data.positions.len() != data.vertex_ids.len().checked_mul(3).ok_or_else(|| fail("vertex count overflowed"))? {
        return Err(fail("positions must hold 3 values per vertex id"));
    }
    if data.triangles.len() != data.face_ids.len().checked_mul(3).ok_or_else(|| fail("face count overflowed"))? {
        return Err(fail("triangles must hold 3 indices per face id"));
    }
    let mesh = Mesh {
        positions: data
            .positions
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect(),
        triangles: data
            .triangles
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect(),
        vertex_ids: data.vertex_ids.clone(),
        face_ids: data.face_ids.clone(),
    };
    admit(&mesh, true, limits, &mut budget).map(|_| mesh)
}

/// The shared deterministic writer policy: forced defaults keep `-0` and the
/// explicit empty-versus-absent slot layout that the generated packers emit.
pub(crate) fn writer() -> flatbuffers::FlatBufferBuilder<'static> {
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    builder.force_defaults(true);
    builder
}

pub(crate) fn finish_artifact<T>(
    mut builder: flatbuffers::FlatBufferBuilder<'static>,
    offset: flatbuffers::WIPOffset<T>,
    identifier: Option<&'static str>,
    limits: &DecodeLimits,
) -> Result<Vec<u8>, String> {
    builder.finish(offset, identifier);
    let bytes = builder.finished_data().to_vec();
    if bytes.len() > limits.max_bytes {
        return Err(fail("finished artifact exceeds max_bytes"));
    }
    Ok(bytes)
}

pub fn encode_mesh(mesh: &Mesh, limits: &DecodeLimits) -> Result<Vec<u8>, String> {
    let artifact = MeshArtifactT { data: Box::new(to_data(mesh, limits)?) };
    let mut builder = writer();
    let offset = artifact.pack(&mut builder);
    finish_artifact(builder, offset, Some(crate::MESH_ARTIFACT_IDENTIFIER), limits)
}

pub fn encode_topology(mesh: &Mesh, limits: &DecodeLimits) -> Result<Vec<u8>, String> {
    let mut budget = DecodeBudget::default();
    // Topology admission is identical to mesh admission minus positions.
    admit(&Mesh {
        positions: vec![[0.0; 3]; mesh.vertex_ids.len()],
        triangles: mesh.triangles.clone(),
        vertex_ids: mesh.vertex_ids.clone(),
        face_ids: mesh.face_ids.clone(),
    }, false, limits, &mut budget)?;
    let artifact = TopologyArtifactT {
        data: Box::new(MeshTopologyT {
            vertex_ids: mesh.vertex_ids.clone(),
            triangles: mesh.triangles.iter().flatten().copied().collect(),
            face_ids: mesh.face_ids.clone(),
        }),
    };
    let mut builder = writer();
    let offset = artifact.pack(&mut builder);
    finish_artifact(builder, offset, None, limits)
}

fn decode_root<T>(
    name: &str,
    bytes: &[u8],
    limits: &DecodeLimits,
    budget: &mut DecodeBudget,
    root: impl FnOnce(&[u8]) -> Result<T, String>,
) -> Result<T, String> {
    crate::geometry_codec().verify_root_with_budget(name, bytes, limits, budget, 0)?;
    root(bytes)
}

pub fn decode_mesh(bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<Mesh, String> {
    let artifact = decode_root("MeshArtifact", bytes, limits, budget, |b| {
        crate::root_as_mesh_artifact(b)
            .map(|a| a.unpack())
            .map_err(|e| fail(&format!("generated access failed: {e}")))
    })?;
    from_data(&artifact.data, limits)
}

pub fn decode_topology(bytes: &[u8], limits: &DecodeLimits, budget: &mut DecodeBudget) -> Result<Mesh, String> {
    let artifact = decode_root("TopologyArtifact", bytes, limits, budget, |b| {
        flatbuffers::root::<crate::TopologyArtifact>(b)
            .map(|a| a.unpack())
            .map_err(|e| fail(&format!("generated access failed: {e}")))
    })?;
    let data = artifact.data;
    check_elements(data.triangles.len(), "triangles")?;
    check_elements(data.vertex_ids.len(), "vertex_ids")?;
    check_elements(data.face_ids.len(), "face_ids")?;
    if data.triangles.len() % 3 != 0
        || data.triangles.len() != data.face_ids.len().checked_mul(3).ok_or_else(|| fail("face count overflowed"))?
    {
        return Err(fail("topology vectors do not form complete triples"));
    }
    let mesh = Mesh {
        positions: vec![[0.0; 3]; data.vertex_ids.len()],
        triangles: data
            .triangles
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect(),
        vertex_ids: data.vertex_ids.clone(),
        face_ids: data.face_ids.clone(),
    };
    let mut budget = DecodeBudget::default();
    admit(&mesh, false, limits, &mut budget)?;
    Ok(mesh)
}
