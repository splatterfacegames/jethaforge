//! Representation admission: bad geometry, malformed CSR, cycles, corrupt wire
//! bytes and limit violations all fail before engine vectors are built.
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

fn mesh() -> Mesh {
    Mesh {
        positions: vec![[0., 0., 0.]; 3],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![10, 11, 12],
        face_ids: vec![1],
    }
}
fn rig() -> Rig {
    Rig {
        joints: vec![
            Joint { id: "root".into(), parent: None, rest_local: I },
            Joint { id: "child".into(), parent: Some(0), rest_local: I },
        ],
        inverse_bind: vec![I, I],
    }
}
fn skin() -> Skin {
    Skin {
        influences: vec![
            vec![Influence { joint: 0, weight: 1. }],
            vec![Influence { joint: 1, weight: 1. }],
            vec![Influence { joint: 0, weight: 0.25 }, Influence { joint: 1, weight: 0.75 }],
        ],
    }
}
fn pose() -> Pose {
    Pose { local: vec![I, I], morph_weights: vec![1.] }
}

#[test]
fn encode_mesh_rejects_bad_representations() {
    for mutate in [
        |m: &mut Mesh| { m.positions.pop(); },
        |m: &mut Mesh| { m.vertex_ids.push(10); },
        |m: &mut Mesh| m.triangles[0][2] = 3,
        |m: &mut Mesh| { let f = m.face_ids[0]; m.face_ids.push(f); },
        |m: &mut Mesh| m.vertex_ids[1] = m.vertex_ids[0],
        |m: &mut Mesh| m.positions[0][0] = f64::NAN,
        |m: &mut Mesh| m.positions[1][1] = f64::INFINITY,
    ] as [fn(&mut Mesh); 7] {
        let mut m = mesh();
        mutate(&mut m);
        assert!(geom::mesh::encode_mesh(&m, &limits()).is_err(), "{m:?}");
    }
}

#[test]
fn rig_rejects_bad_parent_graphs() {
    for mutate in [
        |r: &mut Rig| r.joints[0].parent = Some(0),          // self-parent
        |r: &mut Rig| { r.joints[0].parent = Some(1); r.joints[1].parent = Some(0); }, // cycle
        |r: &mut Rig| r.joints[1].parent = Some(7),          // out of range
        |r: &mut Rig| { r.inverse_bind.pop(); },                 // missing matrix
        |r: &mut Rig| r.inverse_bind[0][4] = f64::NAN,
        |r: &mut Rig| { r.joints[1].id = "root".into(); },        // duplicate id
    ] as [fn(&mut Rig); 6] {
        let mut r = rig();
        mutate(&mut r);
        assert!(geom::rig::encode_rig(&r, &limits()).is_err(), "{r:?}");
    }
    // Arbitrary joint array order is legal: parent may be declared after child.
    let mut r = rig();
    r.joints.swap(0, 1);
    r.joints[0].id = "child".into();
    r.joints[0].parent = Some(1);
    r.joints[1].id = "root".into();
    r.joints[1].parent = None;
    assert!(geom::rig::encode_rig(&r, &limits()).is_ok());
}

#[test]
fn skin_preserves_unsorted_zero_weight_influences() {
    // Sixteen influences on one vertex, unsorted, with explicit zeros.
    let mut influences = Vec::new();
    for i in (0..16).rev() {
        influences.push(Influence { joint: i, weight: if i % 3 == 0 { 0.0 } else { 1.0 / i as f64 } });
    }
    let skin = Skin { influences: vec![influences] };
    let bytes = geom::skin::encode_skin(&skin, &limits()).unwrap();
    let back = geom::skin::decode_skin(&bytes, &limits(), &mut DecodeBudget::default()).unwrap();
    assert_eq!(back.influences[0].len(), 16);
    for (a, b) in back.influences[0].iter().zip(&skin.influences[0]) {
        assert_eq!(a.joint, b.joint);
        assert_eq!(a.weight.to_bits(), b.weight.to_bits());
    }
}

#[test]
fn skin_csr_malformed_is_rejected() {
    let mut data = geom::skin::to_data(&skin(), &limits()).unwrap();
    for mutate in [
        |d: &mut geom::SkinDataT| d.vertex_offsets[0] = 1,
        |d: &mut geom::SkinDataT| d.vertex_offsets[1] = 99,
        |d: &mut geom::SkinDataT| { d.vertex_offsets.pop(); },
        |d: &mut geom::SkinDataT| { d.weights.pop(); },
        |d: &mut geom::SkinDataT| { d.vertex_offsets[2] = 1; }, // decreasing
        |d: &mut geom::SkinDataT| d.joint_indices[3] = d.joint_indices[2], // dup within vertex 2
    ] as [fn(&mut geom::SkinDataT); 6] {
        let mut d = data.clone();
        mutate(&mut d);
        assert!(geom::skin::from_data(&d, &limits()).is_err(), "{d:?}");
    }
    let _ = &mut data;
}

#[test]
fn pose_rejects_partial_matrices_and_nonfinite() {
    let mut p = pose();
    p.local[0][3] = 0.5; // still length 16 — fine
    p.local[0][4] = f64::INFINITY;
    assert!(geom::pose::encode_pose(&p, &limits()).is_err());
    let good = geom::pose::encode_pose(&pose(), &limits()).unwrap();
    let back = geom::pose::decode_pose(&good, &limits(), &mut DecodeBudget::default()).unwrap();
    assert_eq!(back.local[0], I);
}

#[test]
fn decode_rejects_corrupt_and_oversized_wire() {
    let good = geom::mesh::encode_mesh(&mesh(), &limits()).unwrap();
    assert!(geom::mesh::decode_mesh(&good[..good.len() - 8], &limits(), &mut DecodeBudget::default()).is_err());
    let mut corrupt = good.clone();
    corrupt[0] = 0xff; // root offset escapes the buffer
    assert!(geom::mesh::decode_mesh(&corrupt, &limits(), &mut DecodeBudget::default()).is_err());
    // Wrong identifier.
    let mut wrong = good.clone();
    wrong[4..8].copy_from_slice(b"NOPE");
    assert!(geom::mesh::decode_mesh(&wrong, &limits(), &mut DecodeBudget::default()).is_err());
    // Actual bytes beyond max_bytes fail before parsing.
    let tiny = DecodeLimits { max_bytes: 8, ..limits() };
    assert!(geom::mesh::decode_mesh(&good, &tiny, &mut DecodeBudget::default()).is_err());
    // A budget caller provides must be honoured mid-chain.
    let mut spent = DecodeBudget { tables: usize::MAX, apparent_bytes: usize::MAX };
    assert!(geom::mesh::decode_mesh(&good, &limits(), &mut spent).is_err());
}

#[test]
fn element_ceiling_applies_to_writer_and_reader() {
    let mut m = mesh();
    m.vertex_ids = (0..1_000_001u64).collect();
    m.positions = vec![[0.; 3]; 1_000_001];
    m.triangles = vec![];
    m.face_ids = vec![];
    assert!(geom::mesh::encode_mesh(&m, &limits()).is_err());
}
