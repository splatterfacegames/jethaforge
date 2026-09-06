use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn validate_mesh(mesh: &Mesh, profile: &MeshProfile) -> MeshResult<MeshValidation> {
    validate_mesh_counted(mesh, profile).map(|result| result.value)
}

/// Effective tolerance used by sectioning: absolute tolerance plus relative
/// tolerance times the source bounding-box diagonal, after checked admission.
pub fn mesh_tolerance(mesh: &Mesh, profile: &MeshProfile) -> MeshResult<f64> {
    mesh_tolerance_counted(mesh, profile).map(|result| result.value)
}

/// Effective extent-based tolerance and actual work consumed by its one checked
/// admission. Composite operations can debit this count without repeating the
/// mesh traversal or resetting a total budget. Values/errors match the wrapper.
pub fn mesh_tolerance_counted(mesh: &Mesh, profile: &MeshProfile) -> MeshResult<Counted<f64>> {
    let mut work = Work::new(profile.max_work);
    let value = check_mesh(mesh, profile, &mut work)?;
    Ok(work.counted(value))
}

pub(crate) fn check_profile(p: &MeshProfile) -> MeshResult<()> {
    if !p.position_tolerance.is_finite()
        || p.position_tolerance < 0.0
        || !p.relative_tolerance.is_finite()
        || p.relative_tolerance < 0.0
        || p.relative_tolerance >= 1.0
        || (p.position_tolerance == 0.0 && p.relative_tolerance == 0.0)
        || p.max_vertices == 0
        || p.max_triangles == 0
    {
        return Err(error(
            "invalid_profile",
            None,
            "finite nonnegative tolerances and positive size limits required",
        ));
    }
    Ok(())
}

pub(crate) fn check_mesh(mesh: &Mesh, p: &MeshProfile, work: &mut Work) -> MeshResult<f64> {
    check_profile(p)?;
    if mesh.positions.len() > p.max_vertices
        || mesh.triangles.len() > p.max_triangles
        || mesh.positions.len() > u32::MAX as usize
    {
        return Err(error(
            "size_limit",
            None,
            "mesh exceeds declared element limits",
        ));
    }
    if mesh.positions.len() != mesh.vertex_ids.len() || mesh.triangles.len() != mesh.face_ids.len()
    {
        return Err(error(
            "identity_count",
            None,
            "every vertex and face needs one stable ID",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for (&id, &position) in mesh.vertex_ids.iter().zip(&mesh.positions) {
        work.take(1)?;
        if !finite(position) {
            return Err(error(
                "nonfinite_position",
                Some(id),
                "coordinates must be finite",
            ));
        }
        if !ids.insert(id) {
            return Err(error(
                "duplicate_vertex_id",
                Some(id),
                "vertex ID is not unique",
            ));
        }
        for axis in 0..3 {
            low[axis] = low[axis].min(position[axis]);
            high[axis] = high[axis].max(position[axis]);
        }
    }
    ids.clear();
    for (&id, triangle) in mesh.face_ids.iter().zip(&mesh.triangles) {
        work.take(1)?;
        if !ids.insert(id) {
            return Err(error(
                "duplicate_face_id",
                Some(id),
                "face ID is not unique",
            ));
        }
        for &i in triangle {
            work.take(1)?;
            if i as usize >= mesh.positions.len() {
                return Err(error(
                    "invalid_index",
                    Some(id),
                    "face index is outside positions",
                ));
            }
        }
    }
    let scale = if mesh.positions.is_empty() {
        0.0
    } else {
        norm(sub(high, low))
    };
    let tolerance = p.position_tolerance + p.relative_tolerance * scale;
    if !tolerance.is_finite() || !scale.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "mesh extent exceeds finite arithmetic",
        ));
    }
    Ok(tolerance)
}

pub(crate) fn degenerate(points: [Vec3; 3], tolerance: f64) -> bool {
    let a = sub(points[1], points[0]);
    let b = sub(points[2], points[0]);
    let scale = norm(a).max(norm(b));
    scale <= tolerance
        || norm(cross(a.map(|v| v / scale), b.map(|v| v / scale))) * scale <= tolerance
}

/// Checks finite input, face geometry, source edge incidences, vertex links and
/// consistent adjacent winding. It does not test triangle self-intersection.
/// Includes exact successful work consumption so subsequent stages can use
/// the remaining allowance instead of restarting the caller's total budget.
pub fn validate_mesh_counted(
    mesh: &Mesh,
    profile: &MeshProfile,
) -> MeshResult<Counted<MeshValidation>> {
    let mut work = Work::new(profile.max_work);
    let tolerance = check_mesh(mesh, profile, &mut work)?;
    let empty = mesh.triangles.is_empty();
    let mut report = MeshValidation {
        finite: Check::Pass,
        nondegenerate: if empty {
            Check::NotChecked
        } else {
            Check::Pass
        },
        edge_manifold: Check::Pass,
        vertex_manifold: Check::Pass,
        oriented: Check::Pass,
        self_intersection_free: Check::NotChecked,
        components: 0,
        boundary_edges: Vec::new(),
        diagnostics: Vec::new(),
    };
    let mut edges: BTreeMap<[u64; 2], Vec<(u64, bool)>> = BTreeMap::new();
    let mut links: Vec<Vec<(u32, u32)>> = vec![Vec::new(); mesh.positions.len()];
    let mut incident: Vec<Vec<usize>> = vec![Vec::new(); mesh.positions.len()];
    for (face, t) in mesh.triangles.iter().enumerate() {
        work.take(1)?;
        let id = mesh.face_ids[face];
        if degenerate(t.map(|i| mesh.positions[i as usize]), tolerance) {
            report.nondegenerate = Check::Fail;
            report.diagnostics.push(error(
                "degenerate_face",
                Some(id),
                "triangle altitude is at or below profile tolerance",
            ));
        }
        for corner in 0..3 {
            work.take(1)?;
            let (a, b, c) = (t[corner], t[(corner + 1) % 3], t[(corner + 2) % 3]);
            incident[a as usize].push(face);
            links[a as usize].push((b, c));
            let (ai, bi) = (mesh.vertex_ids[a as usize], mesh.vertex_ids[b as usize]);
            edges
                .entry([ai.min(bi), ai.max(bi)])
                .or_default()
                .push((id, ai < bi));
        }
    }
    for (edge, faces) in &edges {
        work.take(1)?;
        if faces.len() == 1 {
            report.boundary_edges.push(*edge);
        }
        if faces.len() > 2 || edge[0] == edge[1] {
            report.edge_manifold = Check::Fail;
            report.diagnostics.push(error(
                "nonmanifold_edge",
                Some(edge[0]),
                format!("edge {edge:?} has {} incident faces", faces.len()),
            ));
        }
        if faces.len() == 2 && faces[0].1 == faces[1].1 {
            report.oriented = Check::Fail;
            report.diagnostics.push(error(
                "inconsistent_winding",
                Some(faces[0].0.min(faces[1].0)),
                format!("shared edge {edge:?} has matching directions"),
            ));
        }
    }
    for (vertex, link) in links.iter().enumerate() {
        work.take(1)?;
        let id = mesh.vertex_ids[vertex];
        if link.is_empty() {
            report.diagnostics.push(error(
                "unused_vertex",
                Some(id),
                "vertex has no incident face",
            ));
            continue;
        }
        let mut graph: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(a, b) in link {
            work.take(1)?;
            graph.entry(a).or_default().push(b);
            graph.entry(b).or_default().push(a);
        }
        let mut seen = BTreeSet::new();
        let mut pending = vec![*graph.keys().next().expect("nonempty link")];
        while let Some(v) = pending.pop() {
            work.take(1)?;
            if seen.insert(v) {
                pending.extend(graph[&v].iter().copied().filter(|n| !seen.contains(n)));
            }
        }
        let degree_one = graph.values().filter(|n| n.len() == 1).count();
        let manifold = seen.len() == graph.len()
            && (degree_one == 0 || degree_one == 2)
            && graph.values().all(|n| n.len() == 1 || n.len() == 2)
            && !graph.contains_key(&(vertex as u32));
        if !manifold {
            report.vertex_manifold = Check::Fail;
            report.diagnostics.push(error(
                "nonmanifold_vertex",
                Some(id),
                "vertex link is not one cycle or one boundary path",
            ));
        }
    }
    let mut seen = vec![false; mesh.triangles.len()];
    let mut expanded = vec![false; mesh.positions.len()];
    for start in 0..mesh.triangles.len() {
        work.take(1)?;
        if seen[start] {
            continue;
        }
        report.components += 1;
        let mut pending = vec![start];
        seen[start] = true;
        while let Some(face) = pending.pop() {
            work.take(1)?;
            for &vertex in &mesh.triangles[face] {
                if expanded[vertex as usize] {
                    continue;
                }
                expanded[vertex as usize] = true;
                for &other in &incident[vertex as usize] {
                    work.take(1)?;
                    if !seen[other] {
                        seen[other] = true;
                        pending.push(other);
                    }
                }
            }
        }
    }
    if report.edge_manifold == Check::Fail && report.oriented == Check::Pass {
        report.oriented = Check::NotChecked;
    }
    report
        .diagnostics
        .sort_by(|a, b| (a.code, a.target).cmp(&(b.code, b.target)));
    Ok(work.counted(report))
}
