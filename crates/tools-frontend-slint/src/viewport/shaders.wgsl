// Viewport shaders. Every pipeline writes sRGB-encoded colour to an
// Rgba8Unorm target and blends there, as Chromium's 2D painting and
// three.js's WebGL output do. Positions are vec4<f32> with a 16-byte stride,
// the layout app-supplied vertex buffers use.

// ---- 2D --------------------------------------------------------------------

struct View2D {
    // screen = world * zoom + offset, in physical pixels.
    offset: vec2<f32>,
    zoom: f32,
    pixel_ratio: f32,
    size: vec2<f32>,
    _pad: vec2<f32>,
};

struct Draw2D {
    color: vec4<f32>,
    // 1: positions are world coordinates; 0: screen pixels.
    world: u32,
    // Scalars: a vec3 would align to 16 bytes and change the size.
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> view2d: View2D;
@group(1) @binding(0) var<uniform> draw2d: Draw2D;

fn screen_to_clip(screen: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(screen.x / view2d.size.x * 2.0 - 1.0, 1.0 - screen.y / view2d.size.y * 2.0, 0.0, 1.0);
}

fn to_screen(position: vec2<f32>, world: u32) -> vec2<f32> {
    if (world == 1u) {
        return position * view2d.zoom + view2d.offset;
    }
    return position * view2d.pixel_ratio;
}

@vertex
fn fill_vs(@location(0) position: vec4<f32>) -> @builtin(position) vec4<f32> {
    return screen_to_clip(to_screen(position.xy, draw2d.world));
}

@fragment
fn fill_fs() -> @location(0) vec4<f32> {
    return draw2d.color;
}

// A segment drawn as a quad, `width` CSS pixels wide whatever the zoom
// (vector-effect: non-scaling-stroke). Instances: p0, p1, colour, width.
struct SegmentOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn segment_vs(
    @builtin(vertex_index) corner: u32,
    @location(0) ends: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) style: vec4<f32>,
) -> SegmentOut {
    let a = to_screen(ends.xy, draw2d.world);
    let b = to_screen(ends.zw, draw2d.world);
    var along = b - a;
    let length = max(length(along), 1e-6);
    along = along / length;
    let across = vec2<f32>(-along.y, along.x);
    let half_width = style.x * view2d.pixel_ratio * 0.5;
    // style.y: extend the ends by half the width (covers polyline joins).
    let extend = style.y * half_width;
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let c = corners[corner];
    let start = a - along * extend;
    let span = length + 2.0 * extend;
    let screen = start + along * (c.x * span) + across * (c.y * half_width);
    var out: SegmentOut;
    out.clip = screen_to_clip(screen);
    out.color = color;
    return out;
}

@fragment
fn segment_fs(input: SegmentOut) -> @location(0) vec4<f32> {
    return input.color;
}

// A filled, outlined disc (control points). Instances: centre (world),
// radius and outline width (CSS px), fill and outline colours.
struct DiscOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) fill: vec4<f32>,
    @location(2) outline: vec4<f32>,
    @location(3) metrics: vec2<f32>,
};

@vertex
fn disc_vs(
    @builtin(vertex_index) corner: u32,
    @location(0) center: vec4<f32>,
    @location(1) fill: vec4<f32>,
    @location(2) outline: vec4<f32>,
) -> DiscOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let radius = center.z * view2d.pixel_ratio;
    let outline_width = center.w * view2d.pixel_ratio;
    let extent = radius + outline_width + 1.0;
    let screen = to_screen(center.xy, 1u) + corners[corner] * extent;
    var out: DiscOut;
    out.clip = screen_to_clip(screen);
    out.local = corners[corner] * extent;
    out.fill = fill;
    out.outline = outline;
    out.metrics = vec2<f32>(radius, outline_width);
    return out;
}

@fragment
fn disc_fs(input: DiscOut) -> @location(0) vec4<f32> {
    let distance = length(input.local);
    let radius = input.metrics.x;
    let half_outline = input.metrics.y * 0.5;
    // Coverage of the outer edge and of the fill/outline boundary, one pixel soft.
    let outer = clamp(radius + half_outline - distance + 0.5, 0.0, 1.0);
    let inner = clamp(radius - half_outline - distance + 0.5, 0.0, 1.0);
    let color = mix(input.outline, input.fill, inner);
    return vec4<f32>(color.rgb, color.a * outer);
}

// ---- 3D --------------------------------------------------------------------

struct Camera3D {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
};

struct Draw3D {
    model: mat4x4<f32>,
    // Inverse transpose of the model matrix, for normals.
    normal_matrix: mat4x4<f32>,
    // Linear albedo; alpha is the opacity.
    color: vec4<f32>,
    // Linear emissive (selection highlight).
    emissive: vec4<f32>,
    // x: 1 lit (MeshStandardMaterial), 0 unlit (lines, helpers).
    // y: 1 when the second vertex stream holds normals; else flat shading.
    flags: vec4<f32>,
    // External meshes: x first position (vec4 index into the storage
    // buffer), y first normal, z 1 when normals are bound, w 1 for preview.
    extra: vec4<u32>,
    // External meshes (extended): x first color (vec4 index into the storage
    // buffer), y 1 when per-vertex colors are bound, z 1 for barycentric
    // wireframe fallback, w reserved.
    extra2: vec4<u32>,
};

@group(0) @binding(0) var<uniform> camera3d: Camera3D;
@group(1) @binding(0) var<uniform> draw3d: Draw3D;

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) bary: vec3<f32>,
};

@vertex
fn mesh_vs(@location(0) position: vec4<f32>, @location(1) normal: vec4<f32>) -> MeshOut {
    let world = draw3d.model * vec4<f32>(position.xyz, 1.0);
    var out: MeshOut;
    out.clip = camera3d.view_proj * world;
    out.world = world.xyz;
    out.normal = (draw3d.normal_matrix * vec4<f32>(normal.xyz, 0.0)).xyz;
    out.color = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    out.bary = vec3<f32>(1.0, 1.0, 1.0);
    return out;
}

const PI: f32 = 3.14159265;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    let lo = clamped / 12.92;
    let hi = pow((clamped + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, clamped <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

// three.js MeshStandardMaterial (roughness 0.75, metalness 0.05) under an
// AmbientLight of 1.8 and a DirectionalLight of 3 from (4, 8, 6).
fn standard(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let roughness = 0.75;
    let metalness = 0.05;
    let diffuse_color = albedo * (1.0 - metalness);
    let f0 = mix(vec3<f32>(0.04), albedo, metalness);
    let l = normalize(vec3<f32>(4.0, 8.0, 6.0));
    let h = normalize(l + v);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-4);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let alpha = roughness * roughness;
    let a2 = alpha * alpha;
    let d = a2 / (PI * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let gv = nl * sqrt(nv * nv * (1.0 - a2) + a2);
    let gl = nv * sqrt(nl * nl * (1.0 - a2) + a2);
    let g = 0.5 / max(gv + gl, 1e-5);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
    let direct = 3.0 * nl * (diffuse_color / PI + fresnel * g * d);
    let ambient = 1.8 * diffuse_color / PI;
    return direct + ambient;
}

// App-owned buffers bound as read-only storage (engines create them with
// STORAGE usage): positions, normals and optional per-vertex fit-map colors
// are pulled by vertex index from a byte offset.
@group(2) @binding(0) var<storage, read> external_positions: array<vec4<f32>>;
@group(2) @binding(1) var<storage, read> external_normals: array<vec4<f32>>;
@group(2) @binding(2) var<storage, read> external_colors: array<vec4<f32>>;

@vertex
fn external_vs(@builtin(vertex_index) index: u32) -> MeshOut {
    let position = external_positions[draw3d.extra.x + index];
    let world = draw3d.model * vec4<f32>(position.xyz, 1.0);
    var out: MeshOut;
    out.clip = camera3d.view_proj * world;
    out.world = world.xyz;
    out.normal = vec3<f32>(0.0);
    if (draw3d.extra.z == 1u) {
        out.normal = (draw3d.normal_matrix * vec4<f32>(external_normals[draw3d.extra.y + index].xyz, 0.0)).xyz;
    }
    out.color = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    if (draw3d.extra2.y == 1u) {
        out.color = external_colors[draw3d.extra2.x + index];
    }
    let corner = index % 3u;
    out.bary = select(
        select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), corner == 1u),
        vec3<f32>(1.0, 0.0, 0.0),
        corner == 0u,
    );
    return out;
}

@fragment
fn mesh_fs(input: MeshOut) -> @location(0) vec4<f32> {
    // Compute derivatives in uniform control flow before any discard.
    let face = cross(dpdx(input.world), dpdy(input.world));
    let bary_width = fwidth(input.bary);
    if (draw3d.extra2.z == 1u) {
        let a3 = smoothstep(vec3<f32>(0.0), max(bary_width * 1.5, vec3<f32>(1e-5)), input.bary);
        let edge = min(min(a3.x, a3.y), a3.z);
        if (edge > 0.5) {
            discard;
        }
    }
    var base_color = draw3d.color;
    if (draw3d.extra2.y == 1u) {
        base_color = vec4<f32>(srgb_to_linear(input.color.rgb), draw3d.color.a * input.color.a);
    }
    var color = base_color.rgb;
    if (draw3d.flags.x > 0.5) {
        // Vertex normals when the mesh has them, else the triangle's own
        // (DoubleSide: face the viewer).
        let v = normalize(camera3d.eye.xyz - input.world);
        var n = select(v, normalize(face), dot(face, face) > 1e-12);
        if (draw3d.flags.y > 0.5 && dot(input.normal, input.normal) > 1e-12) {
            n = normalize(input.normal);
        }
        if (dot(n, v) < 0.0) {
            n = -n;
        }
        color = standard(base_color.rgb, n, v) + draw3d.emissive.rgb;
    }
    // alphaTest: fragments below the threshold are cut out.
    if (draw3d.flags.z > 0.0 && base_color.a < draw3d.flags.z) {
        discard;
    }
    if (draw3d.extra.w == 1u) {
        // Preview (unconverged): desaturated and washed toward amber, so it
        // never reads as a final result.
        let grey = vec3<f32>(dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)));
        color = mix(mix(color, grey, 0.75), vec3<f32>(0.9, 0.55, 0.12), 0.18);
    }
    return vec4<f32>(linear_to_srgb(max(color, vec3<f32>(0.0))), base_color.a);
}
