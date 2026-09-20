//! Emits the committed cross-language fixtures under schemas/geometry/tests/fixtures/:
//! one binary per payload root plus a manifest.json with hex digests and the
//! salient values readers in TS and Python must reproduce.
//! Run: cargo run -p tools-frontend-geometry-contracts --example write_fixtures
use std::path::PathBuf;
use tools_frontend_contracts::DecodeLimits;
use tools_frontend_geometry_contracts as geom;
use tools_frontend_mesh::skin::{Influence, Joint, Pose, Rig, Skin};
use tools_frontend_mesh::{Mat4, Mesh};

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
fn sha256_hex(bytes: &[u8]) -> String {
    // FNV-1a 64 — stable across languages, avoids a hashing dependency.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("fnv1a64:{h:016x}")
}

fn main() {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../schemas/geometry/tests/fixtures");
    std::fs::create_dir_all(&out).unwrap();
    let limits = DecodeLimits::default();
    let mut entries = Vec::new();

    let mesh = Mesh {
        positions: vec![[-0.0, 1.0, f64::from_bits(0x3ff0000000000001)], [2., 3., 4.], [5., 6., 7.]],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![0, (1 << 53) + 1, u64::MAX],
        face_ids: vec![42],
    };
    entries.push(("mesh", "MeshArtifact", geom::mesh::encode_mesh(&mesh, &limits).unwrap()));
    entries.push(("topology", "TopologyArtifact", geom::mesh::encode_topology(&mesh, &limits).unwrap()));

    let rig = Rig {
        joints: vec![
            Joint { id: "child".into(), parent: Some(1), rest_local: translate(0., 1., 0.) },
            Joint { id: "root".into(), parent: None, rest_local: I },
        ],
        inverse_bind: vec![translate(1., 0., 0.), translate(1., 1., 0.)],
    };
    entries.push(("rig", "RigArtifact", geom::rig::encode_rig(&rig, &limits).unwrap()));

    let skin = Skin {
        influences: vec![
            vec![Influence { joint: 5, weight: -0.0 }, Influence { joint: 0, weight: 0.25 }],
            vec![],
            vec![Influence { joint: 1, weight: 1. }],
        ],
    };
    entries.push(("skin", "SkinArtifact", geom::skin::encode_skin(&skin, &limits).unwrap()));

    let pose = Pose {
        local: vec![translate(0., 0., -2.5), I],
        morph_weights: vec![0.5, -0.0],
    };
    entries.push(("pose", "PoseArtifact", geom::pose::encode_pose(&pose, &limits).unwrap()));

    let mut lines = Vec::new();
    for (name, root, bytes) in entries {
        let file = format!("{name}.bin");
        std::fs::write(out.join(&file), &bytes).unwrap();
        lines.push(format!(
            "  \"{name}\": {{ \"file\": \"{file}\", \"root\": \"{root}\", \"bytes\": {}, \"digest\": \"{}\" }}",
            bytes.len(),
            sha256_hex(&bytes)
        ));
    }
    let manifest = format!("{{\n{}\n}}\n", lines.join(",\n"));
    std::fs::write(out.join("manifest.json"), manifest).unwrap();
    println!("wrote fixtures to {}", out.display());
}
