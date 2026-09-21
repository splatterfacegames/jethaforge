//! End-to-end engine round trip and skinning parity against
//! `evaluate_skin_in_space_counted` on a two-joint analytic fixture.
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_geometry_contracts as geom;
use tools_frontend_mesh::skin::{evaluate_skin_in_space_counted, Influence, Joint, Pose, Rig, Skin, SkinSpace};
use tools_frontend_mesh::{Mat4, Mesh, MeshProfile};

fn limits() -> DecodeLimits {
    DecodeLimits::default()
}
const I: Mat4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
fn translate(x: f64, y: f64, z: f64) -> Mat4 {
    let mut m = I;
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}
fn profile() -> MeshProfile {
    MeshProfile {
        position_tolerance: 1e-10,
        relative_tolerance: 1e-12,
        max_vertices: 1000,
        max_triangles: 1000,
        max_work: 1_000_000,
    }
}

/// Joints are declared child-first (arbitrary order); rest_local[1] is a
/// mirrored affine (negative determinant) to prove reflection survives.
fn fixture() -> (Mesh, Vec<Vec<[f64; 3]>>, Rig, Skin, Pose, SkinSpace) {
    let mesh = Mesh {
        positions: vec![[1., 1., 0.], [2., 0., 0.]],
        triangles: vec![[0, 1, 0]],
        vertex_ids: vec![u64::MAX - 1, 0],
        face_ids: vec![7],
    };
    let mirrored: Mat4 = [
        -1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 1., 0., 1.,
    ];
    let rig = Rig {
        joints: vec![
            Joint { id: "child".into(), parent: Some(1), rest_local: translate(0., 1., 0.) },
            Joint { id: "root".into(), parent: None, rest_local: I },
        ],
        // inverse_bind[j] = inverse(bind_global[j]) * M with a common
        // mesh-to-rig transform M = translate(1,1,0); bind_global[child] is
        // translate(0,1,0), bind_global[root] is identity.
        inverse_bind: vec![translate(1., 0., 0.), translate(1., 1., 0.)],
    };
    let skin = Skin {
        influences: vec![
            vec![
                Influence { joint: 0, weight: 0.25 },
                Influence { joint: 1, weight: 0.75 },
            ],
            vec![Influence { joint: 0, weight: 1.0 }, Influence { joint: 1, weight: 0.0 }],
        ],
    };
    let pose = Pose {
        local: vec![mirrored, I],
        morph_weights: vec![1.0],
    };
    // Non-identity mesh bind placement and a rig-to-world transform.
    let space = SkinSpace { rig_to_world: translate(3., 0., 0.), mesh_to_world: translate(1., 1., 0.) };
    (mesh, vec![vec![[0., 1., 0.], [0., 0., 0.]]], rig, skin, pose, space)
}

#[test]
fn all_artifacts_round_trip() {
    let (mesh, _morphs, rig, skin, pose, space) = fixture();
    let mut budget = DecodeBudget::default();
    let mesh_back = geom::mesh::decode_mesh(
        &geom::mesh::encode_mesh(&mesh, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    assert_eq!(mesh_back.vertex_ids, mesh.vertex_ids);
    assert_eq!(mesh_back.positions, mesh.positions);
    let topo_back = geom::mesh::decode_topology(
        &geom::mesh::encode_topology(&mesh, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    assert_eq!(topo_back.triangles, mesh.triangles);
    let rig_back = geom::rig::decode_rig(
        &geom::rig::encode_rig(&rig, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    assert_eq!(rig_back.joints.len(), 2);
    assert_eq!(rig_back.joints[0].parent, Some(1));
    assert_eq!(rig_back.inverse_bind, rig.inverse_bind);
    let skin_back = geom::skin::decode_skin(
        &geom::skin::encode_skin(&skin, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    assert_eq!(skin_back.influences[0][0].joint, 0);
    assert_eq!(skin_back.influences[1].len(), 2);
    let pose_back = geom::pose::decode_pose(
        &geom::pose::encode_pose(&pose, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    assert_eq!(pose_back.local, pose.local);
    assert_eq!(pose_back.morph_weights, vec![1.0]);
    // SkinSpace is metadata beside the payload; matrix helpers preserve bits.
    assert_eq!(
        geom::validation::matrix_from_data(&geom::validation::matrix_to_data(&space.rig_to_world, &limits()).unwrap(), &limits()).unwrap(),
        space.rig_to_world
    );
}

#[test]
fn decoded_artifacts_evaluate_identically() {
    let (mesh, morphs, rig, skin, pose, space) = fixture();
    let oracle = evaluate_skin_in_space_counted(&mesh, &morphs, &rig, &skin, &pose, &space, &profile())
        .unwrap()
        .value;
    let mut budget = DecodeBudget::default();
    let mesh_back = geom::mesh::decode_mesh(
        &geom::mesh::encode_mesh(&mesh, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    let rig_back = geom::rig::decode_rig(
        &geom::rig::encode_rig(&rig, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    let skin_back = geom::skin::decode_skin(
        &geom::skin::encode_skin(&skin, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    let pose_back = geom::pose::decode_pose(
        &geom::pose::encode_pose(&pose, &limits()).unwrap(),
        &limits(),
        &mut budget,
    )
    .unwrap();
    let evaluated = evaluate_skin_in_space_counted(&mesh_back, &morphs, &rig_back, &skin_back, &pose_back, &space, &profile())
        .unwrap()
        .value;
    for (a, e) in evaluated.positions.iter().zip(&oracle.positions) {
        for j in 0..3 {
            assert_eq!(a[j].to_bits(), e[j].to_bits(), "skinned position diverged");
        }
    }
    assert_eq!(evaluated.triangles, oracle.triangles);
}

#[test]
fn validation_record_maps_checks_by_name() {
    use tools_frontend_mesh::{Check, MeshError, MeshValidation};
    let report = MeshValidation {
        finite: Check::Pass,
        nondegenerate: Check::NotChecked,
        edge_manifold: Check::Fail,
        vertex_manifold: Check::Pass,
        oriented: Check::NotChecked,
        self_intersection_free: Check::Fail,
        components: 3,
        boundary_edges: vec![[5, 6], [u64::MAX, 0]],
        diagnostics: vec![MeshError {
            code: "edge_manifold",
            target: Some(u64::MAX - 1),
            detail: "two faces share one directed edge".into(),
        }],
    };
    let data = geom::validation::report_to_data(&report, &limits()).unwrap();
    // Discriminants differ between crates: Pass=1/Fail=2/NotChecked=0 on the
    // wire regardless of engine order. Mapping by name keeps them distinct.
    assert_eq!(data.finite, geom::Check::Pass);
    assert_eq!(data.nondegenerate, geom::Check::NotChecked);
    assert_eq!(data.edge_manifold, geom::Check::Fail);
    assert_eq!(data.components, 3);
    assert_eq!(data.boundary_edges, vec![5, 6, u64::MAX, 0]);
    assert_eq!(data.diagnostics[0].code, "edge_manifold");
    assert_eq!(data.diagnostics[0].target.as_ref().unwrap().value, u64::MAX - 1);
}

#[test]
fn profile_round_trip_preserves_scalars() {
    use tools_frontend_mesh::MeshProfile;
    let p = MeshProfile {
        position_tolerance: -0.0,
        relative_tolerance: 1e-300,
        max_vertices: 1_000_000,
        max_triangles: 1,
        max_work: u64::MAX,
    };
    let data = geom::validation::profile_to_data(&p, &limits()).unwrap();
    assert_eq!(data.position_tolerance.to_bits(), (-0.0f64).to_bits());
    let back = geom::validation::profile_from_data(&data, &limits()).unwrap();
    assert_eq!(back.position_tolerance.to_bits(), (-0.0f64).to_bits());
    assert_eq!(back.max_vertices, 1_000_000);
    assert_eq!(back.max_work, u64::MAX);
    // Non-finite wire scalars are rejected, never carried through.
    let mut bad = geom::MeshProfileRecordT::default();
    bad.position_tolerance = f64::NAN;
    assert!(geom::validation::profile_from_data(&bad, &limits()).is_err());
}
