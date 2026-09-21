//! A provider-shaped payload stays inside the declared limits and round-trips.
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_geometry_contracts as geom;
use tools_frontend_mesh::skin::{Influence, Joint, Pose, Rig, Skin};
use tools_frontend_mesh::{Mat4, Mesh};

fn limits() -> DecodeLimits {
    DecodeLimits::default()
}
const I: Mat4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];

/// 13,380 vertices / 26,756 triangles / 163 joints / 40,156 influences — the
/// scale the provider fixture declares.
fn provider_fixture() -> (Mesh, Rig, Skin) {
    let vertices = 13_380usize;
    let faces = 26_756usize;
    let joints = 163usize;
    let mut positions = Vec::with_capacity(vertices);
    for i in 0..vertices {
        positions.push([i as f64 * 0.001, (i % 97) as f64 * 0.01, -(i as f64) * 0.0005]);
    }
    let mesh = Mesh {
        positions,
        triangles: (0..faces)
            .map(|f| [f as u32 % vertices as u32, (f as u32 + 1) % vertices as u32, (f as u32 + 2) % vertices as u32])
            .collect(),
        vertex_ids: (0..vertices as u64).collect(),
        face_ids: (0..faces as u64).collect(),
    };
    let rig = Rig {
        joints: (0..joints)
            .map(|j| Joint {
                id: format!("j{j}"),
                parent: if j == 0 { None } else { Some((j - 1) as u32) },
                rest_local: I,
            })
            .collect(),
        inverse_bind: vec![I; joints],
    };
    let mut influences = Vec::with_capacity(vertices);
    let mut emitted = 0usize;
    for v in 0..vertices {
        let mut list = Vec::new();
        while emitted < 40_156 && list.len() < 4 {
            list.push(Influence {
                joint: ((v + emitted) % joints) as u32,
                weight: 1.0 / (list.len() + 1) as f64,
            });
            emitted += 1;
        }
        influences.push(list);
    }
    // Pad any remainder on the last vertex with distinct joints.
    let last = influences.last_mut().unwrap();
    while emitted < 40_156 {
        let joint = last.iter().map(|i| i.joint).max().unwrap() + 1;
        last.push(Influence { joint, weight: 0.0 });
        emitted += 1;
    }
    (mesh, rig, Skin { influences })
}

#[test]
fn provider_scale_round_trips_within_limits() {
    let (mesh, rig, skin) = provider_fixture();
    let mut budget = DecodeBudget::default();
    for bytes in [
        geom::mesh::encode_mesh(&mesh, &limits()).unwrap(),
        geom::rig::encode_rig(&rig, &limits()).unwrap(),
        geom::skin::encode_skin(&skin, &limits()).unwrap(),
        geom::pose::encode_pose(
            &Pose { local: vec![I; 163], morph_weights: vec![0.5, 0.25] },
            &limits(),
        )
        .unwrap(),
    ] {
        assert!(bytes.len() <= limits().max_bytes, "{} bytes", bytes.len());
    }
    let mesh_bytes = geom::mesh::encode_mesh(&mesh, &limits()).unwrap();
    let back = geom::mesh::decode_mesh(&mesh_bytes, &limits(), &mut budget).unwrap();
    assert_eq!(back.positions.len(), 13_380);
    assert_eq!(back.triangles.len(), 26_756);
    let skin_bytes = geom::skin::encode_skin(&skin, &limits()).unwrap();
    let back = geom::skin::decode_skin(&skin_bytes, &limits(), &mut budget).unwrap();
    assert_eq!(back.influences.iter().map(Vec::len).sum::<usize>(), 40_156);
}
