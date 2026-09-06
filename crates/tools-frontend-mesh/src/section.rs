use crate::transform::from_corner_weights;
use crate::types::*;
use crate::validate::{check_mesh, degenerate};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Vertex(u64),
    Edge(u64, u64),
}
type Segment = (Node, Node);

fn key(a: Node, b: Node) -> Segment {
    if a < b { (a, b) } else { (b, a) }
}

struct SliceGraph {
    points: BTreeMap<Node, SurfacePoint>,
    segments: BTreeMap<Segment, BTreeSet<u64>>,
    diagnostics: Vec<MeshError>,
}
impl SliceGraph {
    fn point(&mut self, node: Node, point: SurfacePoint) {
        self.points
            .entry(node)
            .and_modify(|old| {
                if point.anchor.face_id < old.anchor.face_id {
                    *old = point.clone();
                }
            })
            .or_insert(point);
    }
    fn segment(&mut self, a: Node, b: Node, face: u64, tolerance: f64) {
        if a == b || norm(sub(self.points[&a].position, self.points[&b].position)) <= tolerance {
            self.diagnostics.push(error(
                "short_section_segment",
                Some(face),
                "segment at or below profile tolerance omitted",
            ));
        } else {
            self.segments.entry(key(a, b)).or_default().insert(face);
        }
    }
}

fn vertex_node(graph: &mut SliceGraph, mesh: &Mesh, face: usize, corner: usize) -> Node {
    let vertex = mesh.triangles[face][corner] as usize;
    let node = Node::Vertex(mesh.vertex_ids[vertex]);
    let mut weights = [0.0; 3];
    weights[corner] = 1.0;
    graph.point(
        node,
        SurfacePoint {
            position: mesh.positions[vertex],
            anchor: from_corner_weights(mesh, face, weights),
        },
    );
    node
}

fn edge_node(
    graph: &mut SliceGraph,
    mesh: &Mesh,
    face: usize,
    mut a: usize,
    mut b: usize,
    distances: &[f64],
) -> Node {
    let triangle = mesh.triangles[face];
    if mesh.vertex_ids[triangle[a] as usize] > mesh.vertex_ids[triangle[b] as usize] {
        std::mem::swap(&mut a, &mut b);
    }
    let (va, vb) = (triangle[a] as usize, triangle[b] as usize);
    let (da, db) = (distances[va], distances[vb]);
    // Opposite signs: ratio of magnitudes avoids overflow in da - db.
    let scale = da.abs().max(db.abs());
    let t = (da.abs() / scale) / (da.abs() / scale + db.abs() / scale);
    let mut weights = [0.0; 3];
    weights[a] = 1.0 - t;
    weights[b] = t;
    let position = add(mul(mesh.positions[va], 1.0 - t), mul(mesh.positions[vb], t));
    let node = Node::Edge(mesh.vertex_ids[va], mesh.vertex_ids[vb]);
    graph.point(
        node,
        SurfacePoint {
            position,
            anchor: from_corner_weights(mesh, face, weights),
        },
    );
    node
}

/// Returns all source-connected section polylines. No proximity welding,
/// anatomical selection, or perturbation of a coplanar query is performed.
/// Coplanar patches yield their source boundary plus explicit diagnostics.
pub fn section_mesh(mesh: &Mesh, plane: &Plane, profile: &MeshProfile) -> MeshResult<Section> {
    let mut work = Work::new(profile.max_work);
    let tolerance = check_mesh(mesh, profile, &mut work)?;
    let normal = plane_normal(plane)?;
    let mut distances = Vec::with_capacity(mesh.positions.len());
    for &position in &mesh.positions {
        work.take(1)?;
        let distance = dot(sub(position, plane.origin), normal);
        if !distance.is_finite() {
            return Err(error(
                "numeric_range",
                None,
                "plane distance exceeds finite arithmetic",
            ));
        }
        distances.push(distance);
    }
    let mut graph = SliceGraph {
        points: BTreeMap::new(),
        segments: BTreeMap::new(),
        diagnostics: Vec::new(),
    };
    let mut coplanar: BTreeMap<Segment, Vec<u64>> = BTreeMap::new();
    for (face, triangle) in mesh.triangles.iter().enumerate() {
        work.take(1)?;
        let face_id = mesh.face_ids[face];
        if degenerate(triangle.map(|v| mesh.positions[v as usize]), tolerance) {
            graph.diagnostics.push(error(
                "degenerate_section_face",
                Some(face_id),
                "degenerate triangle omitted from section",
            ));
            continue;
        }
        let signs = triangle.map(|v| {
            let d = distances[v as usize];
            if d.abs() <= tolerance {
                0
            } else if d < 0.0 {
                -1
            } else {
                1
            }
        });
        if signs == [0; 3] {
            graph.diagnostics.push(error(
                "coplanar_face",
                Some(face_id),
                "triangle lies within the plane tolerance; only patch boundary is emitted",
            ));
            for a in 0..3 {
                work.take(1)?;
                let left = vertex_node(&mut graph, mesh, face, a);
                let right = vertex_node(&mut graph, mesh, face, (a + 1) % 3);
                coplanar.entry(key(left, right)).or_default().push(face_id);
            }
            continue;
        }
        let mut hits = BTreeSet::new();
        for a in 0..3 {
            work.take(1)?;
            let b = (a + 1) % 3;
            if signs[a] == 0 {
                hits.insert(vertex_node(&mut graph, mesh, face, a));
            }
            if signs[a] * signs[b] == -1 {
                hits.insert(edge_node(&mut graph, mesh, face, a, b, &distances));
            }
        }
        match hits.len() {
            0 => {}
            1 => graph.diagnostics.push(error(
                "tangent_vertex",
                Some(face_id),
                "plane only touches one source vertex",
            )),
            2 => {
                let mut nodes = hits.into_iter();
                graph.segment(
                    nodes.next().unwrap(),
                    nodes.next().unwrap(),
                    face_id,
                    tolerance,
                );
            }
            _ => {
                return Err(error(
                    "ambiguous_triangle_section",
                    Some(face_id),
                    "triangle produced more than two noncoplanar intersections",
                ));
            }
        }
    }
    for ((a, b), faces) in coplanar {
        work.take(1)?;
        if faces.len() != 2 {
            for &face in &faces {
                work.take(1)?;
                graph.segment(a, b, face, tolerance);
            }
        }
        if faces.len() > 2 {
            graph.diagnostics.push(error(
                "nonmanifold_coplanar_edge",
                None,
                "more than two coplanar triangles share a source edge",
            ));
        }
    }
    let mut adjacency: BTreeMap<Node, Vec<Segment>> = BTreeMap::new();
    for &segment in graph.segments.keys() {
        work.take(1)?;
        adjacency.entry(segment.0).or_default().push(segment);
        adjacency.entry(segment.1).or_default().push(segment);
    }
    for (&node, edges) in &adjacency {
        work.take(1)?;
        if edges.len() > 2 {
            graph.diagnostics.push(error(
                "branched_section",
                match node {
                    Node::Vertex(id) => Some(id),
                    Node::Edge(_, _) => None,
                },
                "source intersection degree exceeds two; separate trails stop at this branch",
            ));
        }
    }
    let mut visited = BTreeSet::new();
    let mut contours = Vec::new();
    // Branches and endpoints first; only degree-two continuations are joined.
    for (&node, edges) in &adjacency {
        work.take(1)?;
        if edges.len() != 2 {
            for &edge in edges {
                if !visited.contains(&edge) {
                    contours.push(walk(
                        node,
                        edge,
                        &graph,
                        &adjacency,
                        &mut visited,
                        &mut work,
                    )?);
                }
            }
        }
    }
    // Every remaining component is a cycle, started at its least source key.
    for &edge in graph.segments.keys() {
        work.take(1)?;
        if !visited.contains(&edge) {
            contours.push(walk(
                edge.0,
                edge,
                &graph,
                &adjacency,
                &mut visited,
                &mut work,
            )?);
        }
    }
    for (i, contour) in contours.iter_mut().enumerate() {
        contour.id = i as u64;
        if !contour.closed {
            graph.diagnostics.push(error(
                "open_contour",
                Some(contour.id),
                "section trail ends at a source boundary or branch",
            ));
        }
    }
    graph
        .diagnostics
        .sort_by(|a, b| (a.code, a.target, &a.detail).cmp(&(b.code, b.target, &b.detail)));
    Ok(Section {
        contours,
        diagnostics: graph.diagnostics,
    })
}

fn walk(
    start: Node,
    first: Segment,
    graph: &SliceGraph,
    adjacency: &BTreeMap<Node, Vec<Segment>>,
    visited: &mut BTreeSet<Segment>,
    work: &mut Work,
) -> MeshResult<Contour> {
    let mut nodes = vec![start];
    let mut edge = first;
    let mut current = start;
    let mut closed = false;
    let mut support = BTreeSet::new();
    let mut length = 0.0;
    loop {
        work.take(1)?;
        visited.insert(edge);
        support.extend(graph.segments[&edge].iter().copied());
        let next = if edge.0 == current { edge.1 } else { edge.0 };
        length += norm(sub(
            graph.points[&current].position,
            graph.points[&next].position,
        ));
        if !length.is_finite() {
            return Err(error("numeric_range", None, "section length overflowed"));
        }
        if next == start {
            closed = true;
            break;
        }
        nodes.push(next);
        let edges = &adjacency[&next];
        if edges.len() != 2 {
            break;
        }
        let Some(&next_edge) = edges.iter().find(|e| !visited.contains(e)) else {
            break;
        };
        current = next;
        edge = next_edge;
    }
    Ok(Contour {
        id: 0,
        points: nodes
            .into_iter()
            .map(|n| graph.points[&n].clone())
            .collect(),
        closed,
        length,
        support_faces: support.into_iter().collect(),
    })
}
