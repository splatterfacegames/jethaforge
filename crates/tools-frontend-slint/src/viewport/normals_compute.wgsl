// GPU compute shader for smooth angle-weighted vertex normals on ExternalMesh
// when the caller did not supply an explicit normals storage buffer.
//
// Uses deterministic scale-invariant fixed-point i32 atomic accumulation
// (65536 units per radian): never overflows (< 1e6 << i32::MAX) and never
// underflows across millimetre, centimetre, or metre garment meshes.

struct NormalParams {
    // First vertex index in `positions` (from aligned storage offset).
    pos_first: u32,
    vertex_count: u32,
    tri_count: u32,
    // 0: Uint32 index buffer, 1: Uint16 packed into u32 words, 2: non-indexed.
    index_mode: u32,
};

@group(0) @binding(0) var<uniform> params: NormalParams;
@group(0) @binding(1) var<storage, read> positions: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> indices: array<u32>;
@group(0) @binding(3) var<storage, read_write> accum: array<atomic<i32>>;
@group(0) @binding(4) var<storage, read_write> out_normals: array<vec4<f32>>;

fn read_index(elem: u32) -> u32 {
    if (params.index_mode == 1u) {
        let word = indices[elem >> 1u];
        let shift = (elem & 1u) * 16u;
        return (word >> shift) & 0xffffu;
    }
    if (params.index_mode == 2u) {
        return elem;
    }
    return indices[elem];
}

fn add_weighted(vertex: u32, n: vec3<f32>, angle: f32) {
    let scaled = round(n * (angle * 65536.0));
    let base = vertex * 3u;
    atomicAdd(&accum[base], i32(scaled.x));
    atomicAdd(&accum[base + 1u], i32(scaled.y));
    atomicAdd(&accum[base + 2u], i32(scaled.z));
}

@compute @workgroup_size(64)
fn zero_accum(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= params.vertex_count) {
        return;
    }
    let base = idx * 3u;
    atomicStore(&accum[base], 0);
    atomicStore(&accum[base + 1u], 0);
    atomicStore(&accum[base + 2u], 0);
}

@compute @workgroup_size(64)
fn accumulate_faces(@builtin(global_invocation_id) gid: vec3<u32>) {
    let tri = gid.x;
    if (tri >= params.tri_count) {
        return;
    }
    let i0 = read_index(tri * 3u);
    let i1 = read_index(tri * 3u + 1u);
    let i2 = read_index(tri * 3u + 2u);
    if (i0 >= params.vertex_count || i1 >= params.vertex_count || i2 >= params.vertex_count) {
        return;
    }
    let p0 = positions[params.pos_first + i0].xyz;
    let p1 = positions[params.pos_first + i1].xyz;
    let p2 = positions[params.pos_first + i2].xyz;
    let e01 = p1 - p0;
    let e02 = p2 - p0;
    let e12 = p2 - p1;
    let face = cross(e01, e02);
    let face_len = length(face);
    if (face_len <= 1e-12) {
        return;
    }
    let n = face / face_len;
    let l01 = max(length(e01), 1e-12);
    let l02 = max(length(e02), 1e-12);
    let l12 = max(length(e12), 1e-12);
    let d01 = e01 / l01;
    let d02 = e02 / l02;
    let d12 = e12 / l12;
    let a0 = acos(clamp(dot(d01, d02), -1.0, 1.0));
    let a1 = acos(clamp(dot(-d01, d12), -1.0, 1.0));
    let a2 = max(3.14159265 - a0 - a1, 0.0);
    add_weighted(i0, n, a0);
    add_weighted(i1, n, a1);
    add_weighted(i2, n, a2);
}

@compute @workgroup_size(64)
fn finalize_normals(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= params.vertex_count) {
        return;
    }
    let base = idx * 3u;
    let sum = vec3<f32>(
        f32(atomicLoad(&accum[base])),
        f32(atomicLoad(&accum[base + 1u])),
        f32(atomicLoad(&accum[base + 2u])),
    );
    let len = length(sum);
    let n = select(vec3<f32>(0.0, 1.0, 0.0), sum / len, len > 1e-4);
    out_normals[idx] = vec4<f32>(n, 0.0);
}
