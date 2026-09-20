//! Wire-level checks: f64 bit patterns, u64 id space, presence vs defaults,
//! file identifier, and fixture regeneration determinism.
use tools_frontend_contracts::{table_field_present, DecodeBudget, DecodeLimits};
use tools_frontend_geometry_contracts as geom;
use tools_frontend_mesh::Mesh;

fn limits() -> DecodeLimits { DecodeLimits::default() }

/// IEEE-754 u64 bit patterns that must survive the wire exactly.
const BIT_PATTERNS: [u64; 9] = [
    0x0000000000000000, // +0
    0x8000000000000000, // -0
    0x0000000000000001, // smallest subnormal
    0x8000000000000001, // negative smallest subnormal
    0x0010000000000000, // smallest normal
    0x3ff0000000000000, // 1.0
    0x3ff0000000000001, // 1.0 + ulp
    0xbff0000000000001, // -1.0 - ulp
    0x7fefffffffffffff, // largest finite
];

fn patterned_mesh() -> Mesh {
    let mut positions = Vec::new();
    for bits in BIT_PATTERNS {
        positions.push(f64::from_bits(bits));
        positions.push(-0.0);
        positions.push(1.0);
    }
    Mesh {
        positions: positions.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
        triangles: vec![[0, 1, 2]],
        vertex_ids: (0..BIT_PATTERNS.len() as u64).collect(),
        face_ids: vec![u64::MAX],
    }
}

#[test]
fn f64_bit_patterns_round_trip_exactly() {
    let mesh = patterned_mesh();
    let bytes = geom::mesh::encode_mesh(&mesh, &limits()).unwrap();
    let back = geom::mesh::decode_mesh(&bytes, &limits(), &mut DecodeBudget::default()).unwrap();
    for (i, (p, e)) in back.positions.iter().zip(&mesh.positions).enumerate() {
        for (axis, (a, b)) in p.iter().zip(e.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "vertex {i} axis {axis}");
        }
    }
    assert_eq!(back.vertex_ids, mesh.vertex_ids);
    assert_eq!(back.face_ids, mesh.face_ids);
}

#[test]
fn u64_id_edges_round_trip() {
    let mesh = Mesh {
        positions: vec![[0., 0., 0.]; 3],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![0, (1 << 53) + 1, u64::MAX],
        face_ids: vec![u64::MAX],
    };
    let bytes = geom::mesh::encode_mesh(&mesh, &limits()).unwrap();
    let back = geom::mesh::decode_mesh(&bytes, &limits(), &mut DecodeBudget::default()).unwrap();
    assert_eq!(back.vertex_ids, vec![0, (1 << 53) + 1, u64::MAX]);
    assert_eq!(back.face_ids, vec![u64::MAX]);
    assert_eq!(back.triangles, vec![[0, 1, 2]]);
}

#[test]
fn writers_are_deterministic() {
    let mesh = patterned_mesh();
    let a = geom::mesh::encode_mesh(&mesh, &limits()).unwrap();
    let b = geom::mesh::encode_mesh(&mesh, &limits()).unwrap();
    assert_eq!(a, b);
    assert!(flatbuffers::buffer_has_identifier(&a, geom::MESH_ARTIFACT_IDENTIFIER, false));
}

#[test]
fn mesh_identifier_rejects_topology_bytes() {
    let mesh = patterned_mesh();
    let topology = geom::mesh::encode_topology(&mesh, &limits()).unwrap();
    // TopologyArtifact is a sibling root without the TGM1 identifier; decoding it
    // as a mesh must fail even though the inner tables share shapes.
    assert!(geom::mesh::decode_mesh(&topology, &limits(), &mut DecodeBudget::default()).is_err());
    let back = geom::mesh::decode_topology(&topology, &limits(), &mut DecodeBudget::default()).unwrap();
    assert_eq!(back.triangles, mesh.triangles);
    assert_eq!(back.vertex_ids, mesh.vertex_ids);
    assert_eq!(back.positions, vec![[0.; 3]; mesh.vertex_ids.len()]);
}

/// `-0` as a scalar field is only on the wire when force_defaults is set; this
/// documents the writer policy the artifact encoders apply.
#[test]
fn negative_zero_scalar_omitted_without_force_defaults() {
    use geom::{MeshProfileRecordT, OptionalU64T};
    // Without forced defaults the scalar slot is not written.
    let mut plain = flatbuffers::FlatBufferBuilder::new();
    let mut profile = MeshProfileRecordT::default();
    profile.position_tolerance = -0.0;
    profile.relative_tolerance = 1e-12;
    profile.max_vertices = 10;
    profile.max_triangles = 10;
    profile.max_work = 10;
    let offset = profile.pack(&mut plain);
    plain.finish(offset, None);
    let bytes = plain.finished_data().to_vec();
    let table = flatbuffers::root::<geom::MeshProfileRecord>(&bytes).unwrap();
    assert!(!table_field_present(&bytes, table._tab.loc(), 0).unwrap());
    assert_eq!(table.position_tolerance().to_bits(), 0f64.to_bits());
    // With forced defaults -0 survives.
    let mut forced = flatbuffers::FlatBufferBuilder::new();
    forced.force_defaults(true);
    let offset = profile.pack(&mut forced);
    forced.finish(offset, None);
    let bytes = forced.finished_data().to_vec();
    let table = flatbuffers::root::<geom::MeshProfileRecord>(&bytes).unwrap();
    assert!(table_field_present(&bytes, table._tab.loc(), 0).unwrap());
    assert_eq!(table.position_tolerance().to_bits(), (-0.0f64).to_bits());
    // u64 default-vs-present reads: a present zero is distinguishable from absent.
    let mut b = flatbuffers::FlatBufferBuilder::new();
    b.force_defaults(true);
    let mut u64v = OptionalU64T::default();
    u64v.value = 0;
    let offset = u64v.pack(&mut b);
    b.finish(offset, None);
    let bytes = b.finished_data().to_vec();
    let table = flatbuffers::root::<geom::OptionalU64>(&bytes).unwrap();
    assert!(table_field_present(&bytes, table._tab.loc(), 0).unwrap());
    assert_eq!(table.value(), 0);
}

/// Required fields are enforced by the generated readers: a buffer whose
/// required vector slot is absent fails rooted access with
/// MissingRequiredField rather than guessing an empty default.
#[test]
fn absent_required_vector_is_rejected() {
    let mut b = flatbuffers::FlatBufferBuilder::new();
    let empty: Vec<u64> = Vec::new();
    let ids = b.create_vector(&empty);
    let table = b.start_table();
    b.push_slot_always::<flatbuffers::WIPOffset<flatbuffers::Vector<u64>>>(
        geom::MeshData::VT_VERTEX_IDS,
        ids,
    );
    let data = flatbuffers::WIPOffset::<geom::MeshData>::new(b.end_table(table).value());
    b.finish_minimal(data);
    let bytes = b.finished_data().to_vec();
    // table_field_present sees vertex_ids but not positions.
    let table = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    assert!(table_field_present(&bytes, table, 2).unwrap()); // vertex_ids field id
    assert!(!table_field_present(&bytes, table, 0).unwrap()); // positions field id
    assert!(flatbuffers::root::<geom::MeshData>(&bytes).is_err());
}
