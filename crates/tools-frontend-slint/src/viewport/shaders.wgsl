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
    // xy: target physical pixel size (width, height); zw: (1/width, 1/height).
    viewport: vec4<f32>,
};

struct Draw3D {
    model: mat4x4<f32>,
    // Inverse transpose of the model matrix, for normals.
    normal_matrix: mat4x4<f32>,
    // Linear albedo; alpha is the opacity.
    color: vec4<f32>,
    // Linear emissive (selection highlight).
    emissive: vec4<f32>,
    // x: 1 lit (PBR), 0 unlit (lines, helpers).
    // y: 1 when normals are bound; else flat face shading.
    // z: alphaTest threshold (0 disables).
    // w: 1 when per-vertex UVs are bound; else planar/world fallback.
    flags: vec4<f32>,
    // External meshes: x first position (vec4 index), y first normal,
    // z 1 when normals are bound, w 1 for preview amber tint.
    extra: vec4<u32>,
    // External meshes (extended): x first color (vec4 index),
    // y 1 when per-vertex colors are bound, z 1 for barycentric wireframe
    // fallback, w first UV (vec2 index).
    extra2: vec4<u32>,
    // PBR material parameters: x roughness, y metallic, z anisotropy, w aniso rotation.
    pbr_params: vec4<f32>,
    // Charlie cloth sheen: xyz linear sheen_color * weight, w sheen_roughness.
    sheen: vec4<f32>,
    // Double-sided inner-face shading: xyz linear back_face_tint, w back_face_offset.
    back_face: vec4<f32>,
    // x weave_scale, y weave_strength, z has_weave_tex (0/1), w has_print_tex (0/1).
    weave_params: vec4<f32>,
    // xy print UV scale, zw print UV offset.
    print_xform: vec4<f32>,
    // x cos(rotation), y sin(rotation), z half_drop, w print_opacity.
    print_extra: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera3d: Camera3D;
@group(1) @binding(0) var<uniform> draw3d: Draw3D;
@group(2) @binding(0) var material_sampler: sampler;
@group(2) @binding(1) var weave_tex: texture_2d<f32>;
@group(2) @binding(2) var print_tex: texture_2d<f32>;

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) bary: vec3<f32>,
    @location(4) uv: vec2<f32>,
};

@vertex
fn mesh_vs(
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
) -> MeshOut {
    let world = draw3d.model * vec4<f32>(position.xyz, 1.0);
    var out: MeshOut;
    out.clip = camera3d.view_proj * world;
    out.world = world.xyz;
    out.normal = (draw3d.normal_matrix * vec4<f32>(normal.xyz, 0.0)).xyz;
    out.color = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    out.bary = vec3<f32>(1.0, 1.0, 1.0);
    out.uv = uv;
    return out;
}

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318530;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    let lo = clamped / 12.92;
    let hi = pow((clamped + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, clamped <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    let lo = clamped * 12.92;
    let hi = 1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, clamped <= vec3<f32>(0.0031308));
}

// Gentle studio highlight roll-off: preserves midtones accurately below the knee
// while compressing specular/rim peaks smoothly instead of hard clipping.
fn soft_studio_tonemap(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    let knee = vec3<f32>(0.68);
    let over = max(x - knee, vec3<f32>(0.0));
    let compressed = knee + (vec3<f32>(1.0) - knee) * (over / (over + (vec3<f32>(1.0) - knee)));
    return select(x, compressed, x > knee);
}

// Orthonormal tangent basis from UV derivatives, falling back smoothly when UVs are absent.
fn build_tangent_frame(
    n: vec3<f32>,
    dp1: vec3<f32>,
    dp2: vec3<f32>,
    duv1: vec2<f32>,
    duv2: vec2<f32>,
    aniso_rot: f32,
) -> mat2x3<f32> {
    let det = duv1.x * duv2.y - duv1.y * duv2.x;
    var t: vec3<f32>;
    if (abs(det) > 1e-8) {
        let raw_t = (dp1 * duv2.y - dp2 * duv1.y) / det;
        let ortho = raw_t - n * dot(n, raw_t);
        if (dot(ortho, ortho) > 1e-10) {
            t = normalize(ortho);
        } else {
            let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.95);
            t = normalize(cross(up, n));
        }
    } else {
        let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.95);
        t = normalize(cross(up, n));
    }
    var b = normalize(cross(n, t));
    if (abs(aniso_rot) > 1e-5) {
        let c = cos(aniso_rot);
        let s = sin(aniso_rot);
        let rt = normalize(t * c + b * s);
        let rb = normalize(cross(n, rt));
        t = rt;
        b = rb;
    }
    return mat2x3<f32>(t, b);
}

// Charlie cloth sheen NDF (Estevez & Kulla 2017 / glTF KHR_materials_sheen).
fn d_charlie(sheen_roughness: f32, nh: f32) -> f32 {
    let r = clamp(sheen_roughness, 0.07, 1.0);
    let inv_r = 1.0 / r;
    let cos2h = nh * nh;
    let sin2h = max(1.0 - cos2h, 0.0078125);
    return (2.0 + inv_r) * pow(sin2h, inv_r * 0.5) / (2.0 * PI);
}

// Ashikhmin-Premoze cloth visibility term.
fn v_ashikhmin(nv: f32, nl: f32) -> f32 {
    return 1.0 / max(4.0 * (nl + nv - nl * nv), 1e-4);
}

// Anisotropic GGX NDF & correlated Smith visibility.
fn d_ggx_aniso(nh: f32, th: f32, bh: f32, ax: f32, ay: f32) -> f32 {
    let a2 = ax * ay;
    let v = vec3<f32>(ay * th, ax * bh, a2 * nh);
    let v2 = dot(v, v);
    let w2 = a2 / max(v2, 1e-7);
    return a2 * w2 * w2 / PI;
}

fn v_smith_ggx_aniso(tv: f32, bv: f32, nv: f32, tl: f32, bl: f32, nl: f32, ax: f32, ay: f32) -> f32 {
    let lambda_v = nl * length(vec3<f32>(ax * tv, ay * bv, nv));
    let lambda_l = nv * length(vec3<f32>(ax * tl, ay * bl, nl));
    return 0.5 / max(lambda_v + lambda_l, 1e-5);
}

// Procedural studio softbox IBL environment irradiance & specular reflection.
fn studio_ibl_diffuse(n: vec3<f32>) -> vec3<f32> {
    let up = n.y * 0.5 + 0.5;
    let floor_col = vec3<f32>(0.16, 0.16, 0.17);
    let horizon_col = vec3<f32>(0.34, 0.36, 0.40);
    let sky_col = vec3<f32>(0.48, 0.52, 0.58);
    let lower = mix(floor_col, horizon_col, smoothstep(0.0, 0.5, up));
    return mix(lower, sky_col, smoothstep(0.5, 1.0, up));
}

fn studio_ibl_specular(r: vec3<f32>, roughness: f32) -> vec3<f32> {
    let base = studio_ibl_diffuse(r);
    // Soft diffused studio softboxes (calibrated to avoid harsh plastic/vinyl glare on cloth).
    let sharpness = mix(10.0, 1.8, roughness);
    let top_box = pow(max(r.y, 0.0), sharpness) * 0.36;
    let key_dir = normalize(vec3<f32>(0.55, 0.65, 0.52));
    let key_strip = pow(max(dot(r, key_dir), 0.0), sharpness * 1.2) * 0.30;
    let rim_dir = normalize(vec3<f32>(-0.6, 0.45, -0.65));
    let rim_strip = pow(max(dot(r, rim_dir), 0.0), sharpness) * 0.22;
    let spec_env = base + vec3<f32>(1.0, 0.98, 0.95) * (top_box + key_strip) + vec3<f32>(0.86, 0.92, 1.0) * rim_strip;
    return mix(spec_env, base, roughness * roughness);
}

// Evaluates one directional studio light with anisotropic GGX + Charlie cloth sheen.
fn eval_light(
    l: vec3<f32>,
    radiance: vec3<f32>,
    diffuse_color: vec3<f32>,
    f0: vec3<f32>,
    n: vec3<f32>,
    t: vec3<f32>,
    b: vec3<f32>,
    v: vec3<f32>,
    nv: f32,
    ax: f32,
    ay: f32,
    sheen_color: vec3<f32>,
    sheen_roughness: f32,
    sheen_energy_scale: f32,
) -> vec3<f32> {
    let nl = max(dot(n, l), 0.0);
    if (nl <= 0.0) {
        return vec3<f32>(0.0);
    }
    let h = normalize(l + v);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let th = dot(t, h);
    let bh = dot(b, h);
    let tv = dot(t, v);
    let bv = dot(b, v);
    let tl = dot(t, l);
    let bl = dot(b, l);

    let d = d_ggx_aniso(nh, th, bh, ax, ay);
    let g = v_smith_ggx_aniso(tv, bv, nv, tl, bl, nl, ax, ay);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
    let spec = fresnel * (g * d);
    let diff = diffuse_color / PI;

    var brdf = (diff + spec) * sheen_energy_scale;
    if (max(sheen_color.x, max(sheen_color.y, sheen_color.z)) > 1e-4) {
        let ds = d_charlie(sheen_roughness, nh);
        let vs = v_ashikhmin(nv, nl);
        brdf += sheen_color * (ds * vs);
    }
    return radiance * nl * brdf;
}

// Studio 3-point + hemisphere/procedural IBL tactile PBR garment & avatar shading.
fn shade_pbr(
    albedo: vec3<f32>,
    n: vec3<f32>,
    t: vec3<f32>,
    b: vec3<f32>,
    v: vec3<f32>,
    world_pos: vec3<f32>,
    roughness: f32,
    metalness: f32,
    anisotropy: f32,
    sheen_color: vec3<f32>,
    sheen_roughness: f32,
) -> vec3<f32> {
    let r = clamp(roughness, 0.04, 1.0);
    let m = clamp(metalness, 0.0, 1.0);
    let diffuse_color = albedo * (1.0 - m);
    // Fabrics with Charlie sheen have softer fibrous dielectric reflectance than glossy plastic.
    let max_sheen = max(sheen_color.x, max(sheen_color.y, sheen_color.z));
    let dielectric_f0 = mix(0.04, 0.022, clamp(max_sheen * 1.2, 0.0, 1.0));
    let f0 = mix(vec3<f32>(dielectric_f0), albedo, m);
    let nv = max(dot(n, v), 1e-4);

    let alpha = r * r;
    let aniso = clamp(anisotropy, -0.95, 0.95);
    let ax = max(alpha * (1.0 + aniso), 0.002);
    let ay = max(alpha * (1.0 - aniso), 0.002);

    // Energy conservation for Charlie sheen layer.
    let sheen_albedo_est = clamp(0.15 + 0.55 * (1.0 - nv) * (1.0 - 0.4 * sheen_roughness), 0.0, 0.85);
    let sheen_energy_scale = 1.0 - max_sheen * sheen_albedo_est;

    // Studio 3-point + soft hemisphere rim rig: sculptural warm key, cool fill,
    // crisp back-left silhouette rim, and subtle back-right kicker.
    let key_dir = normalize(vec3<f32>(3.6, 6.8, 5.2));
    let fill_dir = normalize(vec3<f32>(-5.2, 2.8, 4.2));
    let rim_dir = normalize(vec3<f32>(-2.4, 5.2, -6.0));
    let kicker_dir = normalize(vec3<f32>(3.8, 2.2, -4.8));

    var direct = eval_light(
        key_dir,
        vec3<f32>(2.12, 2.06, 1.98),
        diffuse_color,
        f0,
        n,
        t,
        b,
        v,
        nv,
        ax,
        ay,
        sheen_color,
        sheen_roughness,
        sheen_energy_scale,
    );
    direct += eval_light(
        fill_dir,
        vec3<f32>(0.68, 0.74, 0.84),
        diffuse_color,
        f0,
        n,
        t,
        b,
        v,
        nv,
        ax,
        ay,
        sheen_color,
        sheen_roughness,
        sheen_energy_scale,
    );
    direct += eval_light(
        rim_dir,
        vec3<f32>(1.15, 1.18, 1.28),
        diffuse_color,
        f0,
        n,
        t,
        b,
        v,
        nv,
        ax,
        ay,
        sheen_color,
        sheen_roughness,
        sheen_energy_scale,
    );
    direct += eval_light(
        kicker_dir,
        vec3<f32>(0.38, 0.36, 0.35),
        diffuse_color,
        f0,
        n,
        t,
        b,
        v,
        nv,
        ax,
        ay,
        sheen_color,
        sheen_roughness,
        sheen_energy_scale,
    );

    // Procedural hemisphere + specular IBL (muted specular on fibrous cloth to prevent vinyl look).
    let env_diffuse = studio_ibl_diffuse(n);
    let refl = reflect(-v, n);
    let env_spec = studio_ibl_specular(refl, r);
    let fresnel_ibl = f0 + (max(vec3<f32>(1.0 - r), f0) - f0) * pow(1.0 - nv, 5.0);
    let kd_ibl = (vec3<f32>(1.0) - fresnel_ibl) * (1.0 - m);
    let spec_ibl_scale = mix(0.45 + 0.55 * (1.0 - r), 0.25, clamp(max_sheen, 0.0, 1.0));
    var ibl = (kd_ibl * albedo * env_diffuse + fresnel_ibl * env_spec * spec_ibl_scale) * sheen_energy_scale;

    // Smooth Fresnel/Charlie grazing sheen from studio environment (minimal at
    // normal incidence so rich dark silk/velvet retains deep fold shadows).
    if (max_sheen > 1e-4) {
        let grazing = pow(1.0 - nv, mix(2.2, 3.8, clamp(sheen_roughness, 0.07, 1.0)));
        ibl += sheen_color * env_diffuse * (0.025 + 1.08 * grazing);
    }

    // Subtle ground/contact ambient occlusion near y = 0 to anchor hems and shoes.
    let height_above_floor = max(world_pos.y, 0.0);
    let near_floor = 1.0 - smoothstep(0.0, 0.28, height_above_floor);
    let downward = clamp(-n.y * 0.5 + 0.5, 0.0, 1.0);
    let ground_ao = 1.0 - 0.26 * near_floor * (0.45 + 0.55 * downward);

    return direct + ibl * ground_ao;
}

// App-owned buffers bound as read-only storage (engines create them with
// STORAGE usage): positions, normals, optional per-vertex fit-map colors,
// and optional UVs are pulled by vertex index from an aligned offset.
@group(3) @binding(0) var<storage, read> external_positions: array<vec4<f32>>;
@group(3) @binding(1) var<storage, read> external_normals: array<vec4<f32>>;
@group(3) @binding(2) var<storage, read> external_colors: array<vec4<f32>>;
@group(3) @binding(3) var<storage, read> external_uvs: array<vec2<f32>>;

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
    out.uv = vec2<f32>(0.0, 0.0);
    if (draw3d.flags.w > 0.5) {
        out.uv = external_uvs[draw3d.extra2.w + index];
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
fn mesh_fs(input: MeshOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    // Compute derivatives and texture samples in uniform control flow before any discard.
    let dp1 = dpdx(input.world);
    let dp2 = dpdy(input.world);
    let face = cross(dp1, dp2);
    let bary_width = fwidth(input.bary);

    // Fallback planar UVs from world coordinates when mesh has no explicit UV buffer.
    let fallback_uv = vec2<f32>(input.world.x + input.world.z * 0.5, input.world.y);
    let mesh_uv = select(fallback_uv, input.uv, draw3d.flags.w > 0.5);
    let duv1 = dpdx(mesh_uv);
    let duv2 = dpdy(mesh_uv);

    // Tileable weave micro-normal + roughness texture sample + screen-space
    // footprint for distance-attenuated anti-aliasing (zero Moiré / zero stucco).
    let weave_uv = mesh_uv * max(draw3d.weave_params.x, 0.01);
    let weave_fw = max(length(dpdx(weave_uv)), length(dpdy(weave_uv)));
    let weave_aa = 1.0 - smoothstep(0.18, 0.72, weave_fw);
    let weave_sample = textureSample(weave_tex, material_sampler, weave_uv);

    // PrintPlacement UV transform (rotate around 0.5, scale, offset, half-drop stagger).
    let centered = mesh_uv - vec2<f32>(0.5, 0.5);
    let cos_r = draw3d.print_extra.x;
    let sin_r = draw3d.print_extra.y;
    let rotated = vec2<f32>(
        centered.x * cos_r - centered.y * sin_r,
        centered.x * sin_r + centered.y * cos_r,
    ) + vec2<f32>(0.5, 0.5);
    var print_uv = rotated * draw3d.print_xform.xy + draw3d.print_xform.zw;
    let tile_col = floor(print_uv.x);
    let odd_col = abs(tile_col - 2.0 * floor(tile_col * 0.5));
    print_uv.y += odd_col * draw3d.print_extra.z;
    let print_sample = textureSample(print_tex, material_sampler, print_uv);

    if (draw3d.extra2.z == 1u) {
        let a3 = smoothstep(vec3<f32>(0.0), max(bary_width * 1.5, vec3<f32>(1e-5)), input.bary);
        let edge = min(min(a3.x, a3.y), a3.z);
        if (edge > 0.5) {
            discard;
        }
    }

    var base_color = draw3d.color;
    // Per-vertex colors (fit maps) override base albedo and print texture.
    if (draw3d.extra2.y == 1u) {
        base_color = vec4<f32>(srgb_to_linear(input.color.rgb), draw3d.color.a * input.color.a);
    } else if (draw3d.weave_params.w > 0.5) {
        let print_lin = srgb_to_linear(print_sample.rgb);
        let blend = clamp(print_sample.a * draw3d.print_extra.w, 0.0, 1.0);
        base_color = vec4<f32>(mix(base_color.rgb, print_lin, blend), base_color.a);
    }

    // alphaTest: fragments below the threshold are cut out.
    if (draw3d.flags.z > 0.0 && base_color.a < draw3d.flags.z) {
        discard;
    }

    var color = base_color.rgb;
    if (draw3d.flags.x > 0.5) {
        let v = normalize(camera3d.eye.xyz - input.world);
        var n = select(v, normalize(face), dot(face, face) > 1e-12);
        if (draw3d.flags.y > 0.5 && dot(input.normal, input.normal) > 1e-12) {
            n = normalize(input.normal);
        }
        let flipped_for_view = dot(n, v) < 0.0;
        if (flipped_for_view) {
            n = -n;
        }
        // Double-sided inner-face tint & subtle thickness cavity shading.
        let is_inner = !is_front;
        var albedo = base_color.rgb;
        var sheen_col = draw3d.sheen.xyz;
        var roughness = draw3d.pbr_params.x;
        if (is_inner) {
            let offset_atten = 1.0 - clamp(draw3d.back_face.w * 24.0, 0.0, 0.25);
            albedo = albedo * draw3d.back_face.xyz * offset_atten;
            sheen_col = sheen_col * 0.65;
            roughness = clamp(roughness + clamp(draw3d.back_face.w * 8.0, 0.0, 0.12), 0.04, 1.0);
        }

        let tb = build_tangent_frame(n, dp1, dp2, duv1, duv2, draw3d.pbr_params.w);
        let t = tb[0];
        let b = tb[1];

        let weave_strength = clamp(draw3d.weave_params.y, 0.0, 1.0) * weave_aa;
        if (weave_strength > 1e-4) {
            if (draw3d.weave_params.z > 0.5) {
                let mn = vec3<f32>(
                    (weave_sample.x * 2.0 - 1.0) * weave_strength,
                    (weave_sample.y * 2.0 - 1.0) * weave_strength,
                    max(weave_sample.z * 2.0 - 1.0, 0.25),
                );
                n = normalize(t * mn.x + b * mn.y + n * mn.z);
                roughness = clamp(roughness + (weave_sample.w - 0.5) * 0.16 * weave_strength, 0.04, 1.0);
            } else {
                // Ultra-subtle analytic micro-weave relief when no texture is bound.
                let wx = sin(weave_uv.x * TAU * 4.0);
                let wy = sin(weave_uv.y * TAU * 4.0);
                let checker = sin((weave_uv.x + weave_uv.y) * TAU * 2.0);
                let nx = wx * 0.045 * weave_strength;
                let ny = wy * 0.045 * weave_strength;
                n = normalize(n + t * nx + b * ny);
                roughness = clamp(roughness + checker * 0.03 * weave_strength, 0.04, 1.0);
            }
        }

        color = shade_pbr(
            albedo,
            n,
            t,
            b,
            v,
            input.world,
            roughness,
            draw3d.pbr_params.y,
            draw3d.pbr_params.z,
            sheen_col,
            draw3d.sheen.w,
        ) + draw3d.emissive.rgb;
    }

    if (draw3d.extra.w == 1u) {
        // Preview (unconverged): desaturated and washed toward amber, so it
        // never reads as a final result.
        let grey = vec3<f32>(dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)));
        color = mix(mix(color, grey, 0.75), vec3<f32>(0.9, 0.55, 0.12), 0.18);
    }
    let mapped = select(color, soft_studio_tonemap(color), draw3d.flags.x > 0.5);
    return vec4<f32>(linear_to_srgb(mapped), base_color.a);
}

// ---- 3D Batched Colored Lines (sewing threads, topstitching, pin tethers) ---
// Rendered as crisp screen-space-expanded anti-aliased quads (~2px wide) so
// 3D sewing threads read cleanly on every GPU without hardware wide-line limits.

struct Line3DOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) across: f32,
};

@vertex
fn line3d_vs(
    @builtin(vertex_index) corner: u32,
    @location(0) point_a: vec4<f32>,
    @location(1) point_b: vec4<f32>,
    @location(2) color: vec4<f32>,
) -> Line3DOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let c = corners[corner];
    var ca = camera3d.view_proj * vec4<f32>(point_a.xyz, 1.0);
    var cb = camera3d.view_proj * vec4<f32>(point_b.xyz, 1.0);
    // Guard against endpoints behind the near plane (clip against w >= 1e-4).
    let w_min = 1e-4;
    if (ca.w < w_min && cb.w < w_min) {
        var degenerate: Line3DOut;
        degenerate.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        degenerate.color = vec4<f32>(0.0);
        degenerate.across = 0.0;
        return degenerate;
    }
    if (ca.w < w_min) {
        let t = (w_min - ca.w) / (cb.w - ca.w);
        ca = mix(ca, cb, t);
    } else if (cb.w < w_min) {
        let t = (w_min - cb.w) / (ca.w - cb.w);
        cb = mix(cb, ca, t);
    }
    let ndc_a = ca.xy / ca.w;
    let ndc_b = cb.xy / cb.w;
    let px_a = ndc_a * camera3d.viewport.xy * 0.5;
    let px_b = ndc_b * camera3d.viewport.xy * 0.5;
    let dir_px = px_b - px_a;
    let len_px = max(length(dir_px), 1e-4);
    let perp_px = vec2<f32>(-dir_px.y, dir_px.x) / len_px;
    let half_width_px = 1.25;
    let base_clip = mix(ca, cb, c.x);
    let offset_ndc = perp_px * (c.y * half_width_px * 2.0) * camera3d.viewport.zw;
    var out: Line3DOut;
    out.clip = vec4<f32>(
        base_clip.xy + offset_ndc * base_clip.w,
        base_clip.z - 0.00015 * base_clip.w,
        base_clip.w,
    );
    out.color = color;
    out.across = c.y;
    return out;
}

@fragment
fn line3d_fs(input: Line3DOut) -> @location(0) vec4<f32> {
    let edge = 1.0 - smoothstep(0.6, 1.0, abs(input.across));
    return vec4<f32>(input.color.rgb, input.color.a * edge);
}

// ---- 3D Arrangement Marker Dots (camera-facing glossy spheres + hover ring) -

struct Marker3DOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) hover: f32,
};

@vertex
fn marker3d_vs(
    @builtin(vertex_index) corner: u32,
    @location(0) pos_radius: vec4<f32>,
    @location(1) normal_hover: vec4<f32>,
    @location(2) color: vec4<f32>,
) -> Marker3DOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let hover = normal_hover.w;
    let c = corners[corner];
    let center = pos_radius.xyz + normal_hover.xyz * 0.002;
    let to_eye = normalize(camera3d.eye.xyz - center);
    let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(to_eye.y) > 0.98);
    let right = normalize(cross(up_ref, to_eye));
    let up = cross(to_eye, right);
    // Slightly larger radius on hover to accommodate the outer highlight halo.
    let scale = select(1.0, 1.38, hover > 0.5);
    let radius = max(pos_radius.w, 1e-4) * scale;
    let world = center + (right * c.x + up * c.y) * radius;
    var out: Marker3DOut;
    out.clip = camera3d.view_proj * vec4<f32>(world, 1.0);
    out.local = c;
    out.color = color;
    out.hover = hover;
    return out;
}

@fragment
fn marker3d_fs(input: Marker3DOut) -> @location(0) vec4<f32> {
    let r = length(input.local);
    let aa = max(fwidth(r), 0.02);
    if (r > 1.0) {
        discard;
    }
    let hovered = input.hover > 0.5;
    let core_limit = select(0.84, 0.72, hovered);
    let ring_limit = select(0.96, 0.98, hovered);

    // Pseudo-sphere glossy shading inside the core dot.
    let norm_r = min(r / core_limit, 1.0);
    let z = sqrt(max(1.0 - norm_r * norm_r, 0.0));
    let n = normalize(vec3<f32>(input.local.x / core_limit, input.local.y / core_limit, z));
    let light = normalize(vec3<f32>(0.45, 0.72, 0.53));
    let diff = 0.42 + 0.58 * max(dot(n, light), 0.0);
    let spec = pow(max(dot(n, normalize(light + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 24.0) * 0.45;
    let base_srgb = select(input.color.rgb, mix(input.color.rgb, vec3<f32>(0.65, 0.92, 1.0), 0.45), hovered);
    let shaded = clamp(base_srgb * diff + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0));

    let border_col = select(vec3<f32>(0.08, 0.14, 0.22), vec3<f32>(1.0, 1.0, 1.0), hovered);
    let core_mask = 1.0 - smoothstep(core_limit - aa, core_limit + aa, r);
    let outer_alpha = 1.0 - smoothstep(ring_limit - aa, ring_limit + aa, r);
    let rgb = mix(border_col, shaded, core_mask);
    return vec4<f32>(rgb, input.color.a * outer_alpha);
}

// ---- 3D Subtle Ground Contact Shadow Disc ----------------------------------

struct ShadowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
};

@vertex
fn shadow3d_vs(@builtin(vertex_index) corner: u32) -> ShadowOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[corner];
    let world = draw3d.model * vec4<f32>(c.x, 0.0, c.y, 1.0);
    var out: ShadowOut;
    out.clip = camera3d.view_proj * world;
    out.local = c;
    return out;
}

@fragment
fn shadow3d_fs(input: ShadowOut) -> @location(0) vec4<f32> {
    let r2 = dot(input.local, input.local);
    let r = sqrt(r2);
    if (r >= 1.0) {
        discard;
    }
    let falloff = exp(-3.4 * r2) * (1.0 - smoothstep(0.65, 1.0, r));
    let alpha = clamp(falloff * draw3d.color.a, 0.0, 1.0);
    return vec4<f32>(draw3d.color.rgb, alpha);
}
