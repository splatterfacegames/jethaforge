//! GPU tests: render to a texture and read the pixels back. Skipped where no
//! GPU adapter exists (CI runners); they run on the build box.

use glam::Vec3;

use super::*;
use crate::gpu::{GpuContext, GpuOptions};
use crate::viewport::camera3d::OrbitCamera;
use crate::viewport::types::{CameraMode, MeshIndices, Revision, WeaveKind};

fn gpu() -> Option<GpuContext> {
    match GpuContext::new(&GpuOptions::default()) {
        Ok(gpu) => Some(gpu),
        Err(error) => {
            eprintln!("skipping GPU test: {error}");
            None
        }
    }
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn close(actual: [u8; 4], expected: u32) -> bool {
    let e = [
        (expected >> 16) as u8,
        (expected >> 8) as u8,
        expected as u8,
    ];
    (0..3).all(|c| actual[c].abs_diff(e[c]) <= 2)
}

fn square(id: &str, x: f64, y: f64, size: f64) -> PathDescriptor {
    PathDescriptor {
        entity_id: id.into(),
        revision: Revision::Number(1.0),
        points: vec![
            Point2D::new(x, y),
            Point2D::new(x + size, y),
            Point2D::new(x + size, y + size),
            Point2D::new(x, y + size),
        ],
        closed: true,
        ..Default::default()
    }
}

#[test]
fn renders_2d_fills_strokes_and_the_background() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 128, 96);
    let mut renderer = Renderer2D::new(&gpu);
    let paths = vec![square("a", 20.0, 20.0, 40.0)];
    renderer.set_paths(&paths);
    let scene = Scene2D {
        paths,
        grid: false,
        ..Default::default()
    };
    renderer.render(&target, &scene, &Camera2D::default(), 1.0);
    let pixels = target.read_pixels(&gpu);
    assert!(
        close(pixel(&pixels, 128, 5, 5), 0x161c23),
        "background {:?}",
        pixel(&pixels, 128, 5, 5)
    );
    assert!(
        close(pixel(&pixels, 128, 40, 40), 0x263d4c),
        "fill {:?}",
        pixel(&pixels, 128, 40, 40)
    );
    // The 1.5px stroke centred on x = 20 covers three quarters of column 20
    // (antialiased, as Chromium draws it).
    let edge = pixel(&pixels, 128, 20, 40);
    assert!(edge[0] > 140 && edge[0] < 0xbd, "stroke {edge:?}");
    // Selected paths are stroked 2.5px wide in the accent: columns 19 and 20 are covered.
    let selected = Scene2D {
        selected: vec!["a".into()],
        ..scene.clone()
    };
    renderer.render(&target, &selected, &Camera2D::default(), 1.0);
    assert!(close(
        pixel(&target.read_pixels(&gpu), 128, 19, 40),
        0x6fc8ff
    ));
}

#[test]
fn camera_moves_do_not_need_new_geometry() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 128, 96);
    let mut renderer = Renderer2D::new(&gpu);
    let paths = vec![square("a", 0.0, 0.0, 10.0)];
    renderer.set_paths(&paths);
    let scene = Scene2D {
        paths,
        ..Default::default()
    };
    // zoom 4, offset (30, 20): the square covers screen (30..70, 20..60).
    renderer.render(
        &target,
        &scene,
        &Camera2D {
            x: 30.0,
            y: 20.0,
            zoom: 4.0,
        },
        1.0,
    );
    let pixels = target.read_pixels(&gpu);
    assert!(close(pixel(&pixels, 128, 50, 40), 0x263d4c));
    assert!(close(pixel(&pixels, 128, 80, 40), 0x161c23));
}

#[test]
fn draws_an_apps_own_2d_vertex_buffer() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 64, 64);
    let renderer = Renderer2D::new(&gpu);
    // A triangle the app built on the GPU: vec4 positions, 16-byte stride.
    let vertices: [[f32; 4]; 3] = [
        [4.0, 4.0, 0.0, 1.0],
        [60.0, 4.0, 0.0, 1.0],
        [4.0, 60.0, 0.0, 1.0],
    ];
    let buffer = vertex_buffer(&gpu, bytes(&vertices), "app triangle");
    let scene = Scene2D {
        external: vec![ExternalPath2D {
            vertices: buffer,
            vertex_count: 3,
            topology: wgpu::PrimitiveTopology::TriangleList,
            color: hex(0xff8800),
        }],
        ..Default::default()
    };
    renderer.render(&target, &scene, &Camera2D::default(), 1.0);
    let pixels = target.read_pixels(&gpu);
    assert!(close(pixel(&pixels, 64, 12, 12), 0xff8800));
    assert!(close(pixel(&pixels, 64, 58, 58), 0x161c23));
}

fn quad(id: &str) -> MeshDescriptor {
    MeshDescriptor {
        entity_id: id.into(),
        revision: Revision::Number(1.0),
        positions: vec![
            -1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0,
        ],
        indices: Some(MeshIndices::U16(vec![0, 1, 2, 0, 2, 3])),
        ..Default::default()
    }
}

#[test]
fn renders_lit_meshes_helpers_and_external_buffers_in_3d() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 160, 120);
    let mut renderer = Renderer3D::new(&gpu);
    let meshes = vec![quad("quad")];
    renderer.set_meshes(&meshes);
    let mut scene = MeshScene::new();
    scene.update(&meshes).unwrap();
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 6.0),
        Vec3::ZERO,
    );
    camera.set_viewport(160.0, 120.0);
    // An engine-style buffer: STORAGE usage only (no VERTEX), with other
    // data before the range the viewport draws. vec4 positions, w = inverse mass.
    let engine: [[f32; 4]; 4] = [
        [9.0, 9.0, 9.0, 0.0],
        [1.6, -0.5, 0.0, 1.0],
        [2.6, -0.5, 0.0, 1.0],
        [2.1, 0.5, 0.0, 1.0],
    ];
    let storage = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("engine positions"),
        size: 64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&storage, 0, bytes(&engine));
    let mut external = ExternalMesh::new("app", storage, 16, 3, 1);
    external.color = hex(0xff0000);
    let frame = Frame3D {
        view_proj: camera.view_projection(),
        eye: camera.eye(),
        grid: true,
        axes: true,
        external: vec![external],
        ..Default::default()
    };
    renderer.render(&target, &scene, &frame);
    let pixels = target.read_pixels(&gpu);
    let center = pixel(&pixels, 160, 80, 60);
    assert!(
        !close(center, 0x161c23),
        "the quad covers the centre: {center:?}"
    );
    // Lit grey-blue: brighter than the background, roughly neutral.
    assert!(center[0] > 60 && center[2] > 60, "{center:?}");
    let screen = camera.world_to_screen(Vec3::new(2.1, -0.1, 0.0)).unwrap();
    let app = pixel(&pixels, 160, screen.x as u32, screen.y as u32);
    assert!(
        app[0] > 120 && app[1] < 80 && app[2] < 80,
        "the app's triangle is red: {app:?}"
    );
    // Selection adds the emissive highlight.
    scene.set_selection(&["quad"]);
    renderer.render(
        &target,
        &scene,
        &Frame3D {
            external: Vec::new(),
            ..frame
        },
    );
    let selected = pixel(&target.read_pixels(&gpu), 160, 80, 60);
    assert!(selected[2] > center[2], "{selected:?} vs {center:?}");
}

#[test]
fn rejects_malformed_colours_and_honours_fill_none() {
    assert_eq!(css_color("#é0"), None);
    assert_eq!(css_color("#ééé"), None);
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 96, 96);
    let mut renderer = Renderer2D::new(&gpu);
    let mut outline = square("a", 20.0, 20.0, 40.0);
    outline.fill = Some("none".into());
    renderer.set_paths(&[outline.clone()]);
    renderer.render(
        &target,
        &Scene2D {
            paths: vec![outline],
            ..Default::default()
        },
        &Camera2D::default(),
        1.0,
    );
    assert!(
        close(pixel(&target.read_pixels(&gpu), 96, 40, 40), 0x161c23),
        "unfilled interior shows the background"
    );
}

#[test]
fn an_upper_path_covers_a_lower_paths_stroke() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 96, 96);
    let mut renderer = Renderer2D::new(&gpu);
    let lower = square("lower", 10.0, 10.0, 40.0);
    let mut upper = square("upper", 30.0, 30.0, 40.0);
    upper.fill = Some("#ff0000".into());
    let paths = vec![lower, upper];
    renderer.set_paths(&paths);
    renderer.render(
        &target,
        &Scene2D {
            paths,
            ..Default::default()
        },
        &Camera2D::default(),
        1.0,
    );
    // The lower square's right edge (x = 50) runs inside the upper square.
    assert!(close(
        pixel(&target.read_pixels(&gpu), 96, 50, 40),
        0xff0000
    ));
}

#[test]
fn preview_meshes_are_desaturated() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 96, 96);
    let renderer = Renderer3D::new(&gpu);
    let scene = MeshScene::new();
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 4.0),
        Vec3::ZERO,
    );
    camera.set_viewport(96.0, 96.0);
    let quad: [[f32; 4]; 6] = [
        [-1.0, -1.0, 0.0, 1.0],
        [1.0, -1.0, 0.0, 1.0],
        [1.0, 1.0, 0.0, 1.0],
        [-1.0, -1.0, 0.0, 1.0],
        [1.0, 1.0, 0.0, 1.0],
        [-1.0, 1.0, 0.0, 1.0],
    ];
    let storage = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 96,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&storage, 0, bytes(&quad));
    let mut mesh = ExternalMesh::new("cloth", storage, 0, 6, 1);
    mesh.color = hex(0x0044ff);
    let frame = |mesh: &ExternalMesh| Frame3D {
        view_proj: camera.view_projection(),
        eye: camera.eye(),
        grid: false,
        axes: false,
        external: vec![mesh.clone()],
        ..Default::default()
    };
    renderer.render(&target, &scene, &frame(&mesh));
    let final_colour = pixel(&target.read_pixels(&gpu), 96, 48, 48);
    mesh.preview = true;
    mesh.generation = 2;
    renderer.render(&target, &scene, &frame(&mesh));
    let preview = pixel(&target.read_pixels(&gpu), 96, 48, 48);
    let spread = |c: [u8; 4]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
    assert!(
        spread(preview) < spread(final_colour) / 2,
        "{preview:?} vs {final_colour:?}"
    );
}

#[test]
fn closing_dashes_are_bounded_by_the_viewport() {
    use crate::viewport::render::closing_dashes;
    // A 1000-unit closing edge at zoom 1e6 in a 400x300 view near its start.
    let (zoom, camera) = (1e6, (-10.0 * 1e6, 150.0));
    let visible = (
        Point2D::new(-camera.0 / zoom, -camera.1 / zoom),
        Point2D::new((400.0 - camera.0) / zoom, (300.0 - camera.1) / zoom),
    );
    let dashes = closing_dashes(
        Point2D::new(1000.0, 0.0),
        Point2D::new(0.0, 0.0),
        zoom,
        visible,
    );
    assert!(
        !dashes.is_empty() && dashes.len() < 100,
        "{} dashes",
        dashes.len()
    );
    // Offscreen entirely: nothing.
    assert!(
        closing_dashes(
            Point2D::new(0.0, 50.0),
            Point2D::new(1000.0, 50.0),
            zoom,
            visible
        )
        .is_empty()
    );
    // Zoomed out, the whole edge is dashed from its start: 6 on, 4 off.
    let all = closing_dashes(
        Point2D::new(0.0, 0.0),
        Point2D::new(100.0, 0.0),
        1.0,
        (Point2D::new(0.0, -10.0), Point2D::new(200.0, 10.0)),
    );
    assert_eq!(all.len(), 10);
    assert_eq!(all[0], [0.0, 0.0, 6.0, 0.0]);
    assert_eq!(all[1], [10.0, 0.0, 16.0, 0.0]);
}

#[test]
fn binds_only_the_meshs_range_of_a_large_engine_buffer() {
    // Standard limits: 256 MiB buffers, 128 MiB storage bindings.
    let options = GpuOptions {
        required_limits: Some(wgpu::Limits::default()),
        ..GpuOptions::default()
    };
    let gpu = match GpuContext::new(&options) {
        Ok(gpu) => gpu,
        Err(error) => return eprintln!("skipping GPU test: {error}"),
    };
    let size = 192 << 20;
    assert!(size > gpu.device.limits().max_storage_buffer_binding_size);
    let target = Target::new(&gpu, 64, 64);
    let renderer = Renderer3D::new(&gpu);
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 4.0),
        Vec3::ZERO,
    );
    camera.set_viewport(64.0, 64.0);
    let storage = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    // A triangle 160 MiB in (past the binding limit from the start).
    let offset = 160u64 << 20;
    let triangle: [[f32; 4]; 3] = [
        [-1.0, -1.0, 0.0, 1.0],
        [1.0, -1.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
    ];
    gpu.queue
        .write_buffer(&storage, offset + 16, bytes(&triangle));
    let mut mesh = ExternalMesh::new("engine", storage, offset + 16, 3, 1);
    mesh.color = hex(0xff0000);
    renderer.render(
        &target,
        &MeshScene::new(),
        &Frame3D {
            view_proj: camera.view_projection(),
            eye: camera.eye(),
            grid: false,
            axes: false,
            external: vec![mesh],
            ..Default::default()
        },
    );
    let centre = pixel(&target.read_pixels(&gpu), 64, 32, 34);
    assert!(centre[0] > 120 && centre[1] < 80, "{centre:?}");
}

fn storage_buf<T: bytemuck::Pod>(gpu: &GpuContext, data: &[T], label: &str) -> wgpu::Buffer {
    let raw = bytes(data);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (raw.len() as u64).max(16),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&buffer, 0, raw);
    buffer
}

#[test]
fn external_mesh_builder_defaults_and_storage_cache_key() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 64, 64);
    let renderer = Renderer3D::new(&gpu);
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 4.0),
        Vec3::ZERO,
    );
    camera.set_viewport(64.0, 64.0);
    let tri: [[f32; 4]; 3] = [
        [-1.0, -1.0, 0.0, 1.0],
        [1.0, -1.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
    ];
    let pos_buf = storage_buf(&gpu, &tri, "pos");
    let colors: [[f32; 4]; 4] = [
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
    ];
    let col_buf = storage_buf(&gpu, &colors, "col");

    let base = ExternalMesh::new("cloth", pos_buf.clone(), 0, 3, 1);
    assert!(base.colors.is_none());
    assert!(!base.wireframe);

    let render_mesh = |mesh: &ExternalMesh| {
        renderer.render(
            &target,
            &MeshScene::new(),
            &Frame3D {
                view_proj: camera.view_projection(),
                eye: camera.eye(),
                grid: false,
                axes: false,
                external: vec![mesh.clone()],
                ..Default::default()
            },
        );
    };

    render_mesh(&base);
    let key_without_colors = renderer.storage_groups.borrow().get("cloth").unwrap().0;
    assert_eq!(key_without_colors.3, None);

    // Adding colors with the same generation invalidates and updates the cache key.
    let with_colors = base
        .clone()
        .with_colors(col_buf.clone(), 16)
        .with_wireframe(true);
    assert!(with_colors.colors.is_some());
    assert!(with_colors.wireframe);
    render_mesh(&with_colors);
    let key_with_colors = renderer.storage_groups.borrow().get("cloth").unwrap().0;
    assert_ne!(key_with_colors, key_without_colors);
    assert_eq!(key_with_colors.3.map(|r| r.first), Some(1));

    // Changing the color offset updates the cache key as well.
    let with_colors_offset_0 = base.with_colors(col_buf, 0);
    render_mesh(&with_colors_offset_0);
    let key_offset_0 = renderer.storage_groups.borrow().get("cloth").unwrap().0;
    assert_ne!(key_offset_0, key_with_colors);
    assert_eq!(key_offset_0.3.map(|r| r.first), Some(0));
}

#[test]
fn external_mesh_per_vertex_colors_and_preview_tinting() {
    let Some(gpu) = gpu() else { return };
    let target = Target::new(&gpu, 128, 96);
    let renderer = Renderer3D::new(&gpu);
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 4.0),
        Vec3::ZERO,
    );
    camera.set_viewport(128.0, 96.0);
    // Two triangles side by side: left triangle red, right triangle green.
    let verts: [[f32; 4]; 6] = [
        [-1.5, -1.0, 0.0, 1.0],
        [0.0, -1.0, 0.0, 1.0],
        [-0.75, 1.0, 0.0, 1.0],
        [0.0, -1.0, 0.0, 1.0],
        [1.5, -1.0, 0.0, 1.0],
        [0.75, 1.0, 0.0, 1.0],
    ];
    // Leading sentinel element at index 0 to test non-zero byte offset (16).
    let colors: [[f32; 4]; 7] = [
        [0.0, 0.0, 1.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
    ];
    let pos_buf = storage_buf(&gpu, &verts, "fitmap pos");
    let col_buf = storage_buf(&gpu, &colors, "fitmap col");
    let mut mesh = ExternalMesh::new("fitmap", pos_buf, 0, 6, 1).with_colors(col_buf, 16);
    let frame = |mesh: &ExternalMesh| Frame3D {
        view_proj: camera.view_projection(),
        eye: camera.eye(),
        grid: false,
        axes: false,
        external: vec![mesh.clone()],
        ..Default::default()
    };
    renderer.render(&target, &MeshScene::new(), &frame(&mesh));
    let pixels = target.read_pixels(&gpu);
    let left_pt = camera.world_to_screen(Vec3::new(-0.75, -0.2, 0.0)).unwrap();
    let right_pt = camera.world_to_screen(Vec3::new(0.75, -0.2, 0.0)).unwrap();
    let left_px = pixel(&pixels, 128, left_pt.x as u32, left_pt.y as u32);
    let right_px = pixel(&pixels, 128, right_pt.x as u32, right_pt.y as u32);
    assert!(
        left_px[0] > 140 && left_px[1] < 70 && left_px[2] < 70,
        "left should be red fit-map: {left_px:?}"
    );
    assert!(
        right_px[1] > 140 && right_px[0] < 70 && right_px[2] < 70,
        "right should be green fit-map: {right_px:?}"
    );

    // Preview tinting still desaturates per-vertex fit-map colors.
    mesh.preview = true;
    mesh.generation = 2;
    renderer.render(&target, &MeshScene::new(), &frame(&mesh));
    let preview_pixels = target.read_pixels(&gpu);
    let left_preview = pixel(&preview_pixels, 128, left_pt.x as u32, left_pt.y as u32);
    let spread = |c: [u8; 4]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
    assert!(
        spread(left_preview) < spread(left_px) / 2,
        "preview should desaturate fit-map color: {left_preview:?} vs {left_px:?}"
    );
}

#[test]
fn external_mesh_wireframe_renders_edges_with_and_without_polygon_mode_line() {
    let Some(gpu) = gpu() else { return };
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 4.0),
        Vec3::ZERO,
    );
    camera.set_viewport(128.0, 128.0);
    // A single large triangle covering most of the viewport:
    // bottom edge along y = -1.0, interior centre around (0.0, -0.2).
    let tri: [[f32; 4]; 3] = [
        [-1.2, -1.0, 0.0, 1.0],
        [1.2, -1.0, 0.0, 1.0],
        [0.0, 1.2, 0.0, 1.0],
    ];
    let interior_pt = camera.world_to_screen(Vec3::new(0.0, -0.2, 0.0)).unwrap();
    let edge_pt = camera.world_to_screen(Vec3::new(0.0, -1.0, 0.0)).unwrap();

    // Helper: checks an edge band around edge_pt has at least one red pixel,
    // and interior_pt shows the background.
    let assert_wireframe = |pixels: &[u8], label: &str| {
        let interior = pixel(pixels, 128, interior_pt.x as u32, interior_pt.y as u32);
        assert!(
            close(interior, 0x161c23),
            "{label}: interior should be background, got {interior:?}"
        );
        let has_red_edge = (-2i32..=2).any(|dy| {
            let y = (edge_pt.y as i32 + dy).clamp(0, 127) as u32;
            let px = pixel(pixels, 128, edge_pt.x as u32, y);
            px[0] > 150 && px[1] < 80 && px[2] < 80
        });
        assert!(
            has_red_edge,
            "{label}: expected red wireframe edge near {edge_pt}"
        );
    };

    // Path A: default GpuContext (uses POLYGON_MODE_LINE when supported,
    // works for indexed meshes too).
    {
        let target = Target::new(&gpu, 128, 128);
        let renderer = Renderer3D::new(&gpu);
        let pos_buf = storage_buf(&gpu, &tri, "wire pos");
        let idx_buf = vertex_buffer(&gpu, bytes(&[0u32, 1, 2]), "wire idx");
        let mut mesh = ExternalMesh::new("wire", pos_buf, 0, 3, 1).with_wireframe(true);
        mesh.color = hex(0xff0000);
        mesh.indices = Some((idx_buf, wgpu::IndexFormat::Uint32, 3));
        renderer.render(
            &target,
            &MeshScene::new(),
            &Frame3D {
                view_proj: camera.view_projection(),
                eye: camera.eye(),
                grid: false,
                axes: false,
                external: vec![mesh],
                ..Default::default()
            },
        );
        let pixels = target.read_pixels(&gpu);
        if gpu
            .device
            .features()
            .contains(wgpu::Features::POLYGON_MODE_LINE)
        {
            assert_wireframe(&pixels, "polygon_mode_line indexed");
        }
    }

    // Path B: device explicitly WITHOUT POLYGON_MODE_LINE (graceful fallback).
    {
        let Ok((device, queue)) =
            pollster::block_on(gpu.adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("no polygon line"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            }))
        else {
            return;
        };
        let fallback_gpu =
            GpuContext::from_parts(gpu.instance.clone(), gpu.adapter.clone(), device, queue);
        assert!(
            !fallback_gpu
                .device
                .features()
                .contains(wgpu::Features::POLYGON_MODE_LINE)
        );
        let target = Target::new(&fallback_gpu, 128, 128);
        let renderer = Renderer3D::new(&fallback_gpu);
        assert!(renderer.external_wireframe.is_none());

        // Non-indexed mesh uses barycentric wireframe fallback (edges drawn, interior discarded).
        let pos_buf = storage_buf(&fallback_gpu, &tri, "bary pos");
        let mut mesh =
            ExternalMesh::new("wire_bary", pos_buf.clone(), 0, 3, 1).with_wireframe(true);
        mesh.color = hex(0xff0000);
        renderer.render(
            &target,
            &MeshScene::new(),
            &Frame3D {
                view_proj: camera.view_projection(),
                eye: camera.eye(),
                grid: false,
                axes: false,
                external: vec![mesh],
                ..Default::default()
            },
        );
        assert_wireframe(&target.read_pixels(&fallback_gpu), "barycentric fallback");

        // Indexed mesh without POLYGON_MODE_LINE gracefully falls back without panicking.
        let idx_buf = vertex_buffer(&fallback_gpu, bytes(&[0u32, 1, 2]), "fallback idx");
        let mut indexed = ExternalMesh::new("wire_idx_fb", pos_buf, 0, 3, 2).with_wireframe(true);
        indexed.color = hex(0xff0000);
        indexed.indices = Some((idx_buf, wgpu::IndexFormat::Uint32, 3));
        renderer.render(
            &target,
            &MeshScene::new(),
            &Frame3D {
                view_proj: camera.view_projection(),
                eye: camera.eye(),
                grid: false,
                axes: false,
                external: vec![indexed],
                ..Default::default()
            },
        );
        let px = pixel(
            &target.read_pixels(&fallback_gpu),
            128,
            interior_pt.x as u32,
            interior_pt.y as u32,
        );
        assert!(
            px[0] > 120,
            "indexed fallback should still render mesh: {px:?}"
        );
    }
}

#[test]
fn custom_background_color_clears_2d_and_3d_targets() {
    let Some(gpu) = gpu() else { return };
    let light = hex(0xf0f4f8);
    let target2d = Target::new(&gpu, 32, 32);
    let mut r2d = Renderer2D::new(&gpu);
    assert_eq!(r2d.background(), BACKGROUND);
    r2d.set_background(light);
    assert_eq!(r2d.background(), light);
    r2d.render(&target2d, &Scene2D::default(), &Camera2D::default(), 1.0);
    assert!(
        close(pixel(&target2d.read_pixels(&gpu), 32, 16, 16), 0xf0f4f8),
        "2D custom background"
    );

    let target3d = Target::new(&gpu, 32, 32);
    let mut r3d = Renderer3D::new(&gpu);
    assert_eq!(r3d.background(), BACKGROUND);
    r3d.set_background(light);
    assert_eq!(r3d.background(), light);
    let camera = OrbitCamera::default();
    r3d.render(
        &target3d,
        &MeshScene::new(),
        &Frame3D {
            view_proj: camera.view_projection(),
            eye: camera.eye(),
            grid: false,
            axes: false,
            external: Vec::new(),
            ..Default::default()
        },
    );
    assert!(
        close(pixel(&target3d.read_pixels(&gpu), 32, 16, 16), 0xf0f4f8),
        "3D custom background"
    );
}

fn stripe_print_texture(size: u32) -> TextureImage {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            // Distinct gold/cream plaid motif on crimson ground for clear UV + half-drop testing.
            let stripe_x = x < size / 4;
            let stripe_y = y < size / 4;
            let dot = ((x as i32 - (size * 3 / 4) as i32).pow(2)
                + (y as i32 - (size * 3 / 4) as i32).pow(2))
                < ((size / 7) as i32).pow(2);
            let col: [u8; 4] = if dot {
                [245, 224, 150, 255]
            } else if stripe_x ^ stripe_y {
                [230, 190, 95, 255]
            } else if stripe_x && stripe_y {
                [252, 245, 228, 255]
            } else {
                [142, 28, 46, 255]
            };
            rgba.extend_from_slice(&col);
        }
    }
    TextureImage::new(size, size, rgba).expect("valid print texture")
}

/// Builds a draped pleated cloth swatch (curved sinusoidal folds) with positions, normals, UVs, and indices.
fn draped_cloth_mesh(
    id: &str,
    grid: (usize, usize),
    dims: (f32, f32),
    center: Vec3,
    material: PbrMaterial,
    color: u32,
) -> MeshDescriptor {
    let (nx, ny) = grid;
    let (width, height) = dims;
    let mut positions = Vec::with_capacity((nx + 1) * (ny + 1) * 3);
    let mut uvs = Vec::with_capacity((nx + 1) * (ny + 1) * 2);
    for iy in 0..=ny {
        let v = iy as f32 / ny as f32;
        for ix in 0..=nx {
            let u = ix as f32 / nx as f32;
            let x = center.x + (u - 0.5) * width;
            let y = center.y + (1.0 - v) * height;
            // Realistic hanging vertical folds that deepen toward the hem (larger v).
            let fold = (u * std::f32::consts::TAU * 3.0).sin() * 0.085 * (0.25 + 0.75 * v)
                + (u * std::f32::consts::TAU * 6.0 + 0.7).cos() * 0.025 * v;
            let billow = (v * std::f32::consts::PI).sin() * 0.06;
            let z = center.z + fold + billow;
            positions.extend_from_slice(&[x, y, z]);
            uvs.extend_from_slice(&[u, v]);
        }
    }
    let mut indices = Vec::with_capacity(nx * ny * 6);
    for iy in 0..ny {
        for ix in 0..nx {
            let a = (iy * (nx + 1) + ix) as u32;
            let b = a + 1;
            let c = a + (nx + 1) as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    MeshDescriptor {
        entity_id: id.into(),
        revision: Revision::Number(1.0),
        positions,
        indices: Some(MeshIndices::U32(indices)),
        uvs: Some(uvs),
        color: Some(MeshColor::Rgb(color)),
        material: Some(material),
        ..Default::default()
    }
}

fn uv_sphere_mesh(
    id: &str,
    center: Vec3,
    radii: Vec3,
    stacks: usize,
    slices: usize,
    color: u32,
    material: PbrMaterial,
) -> MeshDescriptor {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let phi = v * std::f32::consts::PI;
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let theta = u * std::f32::consts::TAU;
            let x = center.x + radii.x * phi.sin() * theta.cos();
            let y = center.y + radii.y * phi.cos();
            let z = center.z + radii.z * phi.sin() * theta.sin();
            positions.extend_from_slice(&[x, y, z]);
            uvs.extend_from_slice(&[u, v]);
        }
    }
    let mut indices = Vec::new();
    let stride = (slices + 1) as u32;
    for i in 0..stacks as u32 {
        for j in 0..slices as u32 {
            let a = i * stride + j;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    MeshDescriptor {
        entity_id: id.into(),
        revision: Revision::Number(1.0),
        positions,
        indices: Some(MeshIndices::U32(indices)),
        uvs: Some(uvs),
        color: Some(MeshColor::Rgb(color)),
        material: Some(material),
        ..Default::default()
    }
}

#[test]
fn pbr_cloth_sheen_weave_print_and_back_face_shading() {
    let Some(gpu) = gpu() else { return };
    let renderer = Renderer3D::new(&gpu);
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.5, 2.8),
        Vec3::new(0.0, 0.5, 0.0),
    );
    camera.set_viewport(192.0, 192.0);

    // Build an angled ExternalMesh quad so grazing Charlie sheen, weave relief,
    // UV PrintPlacement, and front-vs-back face shading are all measurable.
    let verts: [[f32; 4]; 6] = [
        [-0.7, 0.0, -0.35, 1.0],
        [0.7, 0.0, 0.35, 1.0],
        [0.7, 1.0, 0.35, 1.0],
        [-0.7, 0.0, -0.35, 1.0],
        [0.7, 1.0, 0.35, 1.0],
        [-0.7, 1.0, -0.35, 1.0],
    ];
    let n = Vec3::new(-0.35, 0.0, 0.7).normalize();
    let norms: [[f32; 4]; 6] = [[n.x, n.y, n.z, 0.0]; 6];
    let uvs: [[f32; 2]; 6] = [
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [0.0, 1.0],
        [1.0, 0.0],
        [0.0, 0.0],
    ];
    let pos_buf = storage_buf(&gpu, &verts, "cloth pos");
    let norm_buf = storage_buf(&gpu, &norms, "cloth norm");
    let uv_buf = storage_buf(&gpu, &uvs, "cloth uv");

    let base_mesh = |mat: PbrMaterial, generation: u64| {
        let mut m = ExternalMesh::new("garment", pos_buf.clone(), 0, 6, generation)
            .with_uvs(uv_buf.clone(), 0)
            .with_material(mat);
        m.normals = Some((norm_buf.clone(), 0));
        m.color = hex(0x283655);
        m
    };

    // 1. Charlie cloth sheen brightens angled velvet compared to matte non-sheen cloth.
    let matte = base_mesh(
        PbrMaterial::default()
            .with_roughness(0.9)
            .with_metallic(0.0),
        1,
    );
    let velvet = base_mesh(PbrMaterial::velvet().with_weave(1.0, 0.0), 2);
    let img_matte = renderer.render_to_rgba(
        192,
        192,
        &camera,
        &MeshScene::new(),
        &Frame3D {
            external: vec![matte],
            ..Default::default()
        },
    );
    let img_velvet = renderer.render_to_rgba(
        192,
        192,
        &camera,
        &MeshScene::new(),
        &Frame3D {
            external: vec![velvet],
            ..Default::default()
        },
    );
    let p_matte = pixel(&img_matte.pixels, 192, 96, 96);
    let p_velvet = pixel(&img_velvet.pixels, 192, 96, 96);
    let lum = |c: [u8; 4]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
    assert!(
        lum(p_velvet) > lum(p_matte) + 25,
        "Charlie sheen should brighten angled velvet: velvet={p_velvet:?} vs matte={p_matte:?}"
    );

    // 2. Tileable weave micro-normal + PrintPlacement base-color texture.
    let weave_tex =
        MaterialTexture::from_image(TextureImage::procedural_weave(WeaveKind::Twill, 64));
    let print_tex = MaterialTexture::from_image(stripe_print_texture(64));
    let printed = base_mesh(PbrMaterial::cloth().with_weave(8.0, 0.7), 3)
        .with_weave_texture(weave_tex)
        .with_print(
            print_tex,
            PrintPlacement::default()
                .with_scale(2.0, 2.0)
                .with_rotation(0.25)
                .with_half_drop(0.5),
        );
    let img_print = renderer.render_to_rgba(
        192,
        192,
        &camera,
        &MeshScene::new(),
        &Frame3D {
            external: vec![printed.clone()],
            ..Default::default()
        },
    );
    // Print texture replaces the navy base with crimson/gold variation across the swatch.
    let mut red_dominant = 0usize;
    let mut distinct_lums = std::collections::HashSet::new();
    for y in 64..128 {
        for x in 64..128 {
            let px = pixel(&img_print.pixels, 192, x, y);
            if u16::from(px[0]) > u16::from(px[2]) + 25 {
                red_dominant += 1;
            }
            distinct_lums.insert(lum(px) / 8);
        }
    }
    assert!(
        red_dominant > 500,
        "PrintPlacement texture should paint crimson/gold pixels over navy base: {red_dominant}"
    );
    assert!(
        distinct_lums.len() >= 4,
        "Print + weave texture should produce spatial tonal variation: {} bins",
        distinct_lums.len()
    );

    // 3. Per-vertex fit-map colors still override PrintPlacement base-color cleanly.
    let fit_colors: [[f32; 4]; 6] = [[0.1, 0.95, 0.2, 1.0]; 6];
    let col_buf = storage_buf(&gpu, &fit_colors, "fit override");
    let mut fit_override = printed.with_colors(col_buf, 0);
    fit_override.generation = 4;
    let img_fit = renderer.render_to_rgba(
        192,
        192,
        &camera,
        &MeshScene::new(),
        &Frame3D {
            external: vec![fit_override],
            ..Default::default()
        },
    );
    let p_fit = pixel(&img_fit.pixels, 192, 96, 96);
    assert!(
        u16::from(p_fit[1]) > u16::from(p_fit[0]) + 60
            && u16::from(p_fit[1]) > u16::from(p_fit[2]) + 60,
        "per-vertex fit-map colors must override print texture: {p_fit:?}"
    );

    // 4. Double-sided inner-face tint darkens the back side relative to the front side.
    let back_cam = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.5, -2.8),
        Vec3::new(0.0, 0.5, 0.0),
    );
    let tinted = base_mesh(
        PbrMaterial::cloth()
            .with_back_face([0.35, 0.35, 0.40], 0.008)
            .with_weave(1.0, 0.0),
        5,
    );
    let front_img = renderer.render_to_rgba(
        128,
        128,
        &camera,
        &MeshScene::new(),
        &Frame3D {
            external: vec![tinted.clone()],
            ..Default::default()
        },
    );
    let back_img = renderer.render_to_rgba(
        128,
        128,
        &back_cam,
        &MeshScene::new(),
        &Frame3D {
            external: vec![tinted],
            ..Default::default()
        },
    );
    let p_front = pixel(&front_img.pixels, 128, 64, 64);
    let p_back = pixel(&back_img.pixels, 128, 64, 64);
    assert!(
        lum(p_back) < lum(p_front),
        "back-face tint/offset should darken inner face: back={p_back:?} vs front={p_front:?}"
    );
}

#[test]
fn renders_3d_sewing_lines_and_arrangement_markers_with_hover() {
    let Some(gpu) = gpu() else { return };
    let renderer = Renderer3D::new(&gpu);
    let mut camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.0, 0.0, 4.0),
        Vec3::ZERO,
    );
    camera.set_viewport(192.0, 192.0);

    let lines = vec![LineSegment3D::new(
        Vec3::new(-1.0, 0.5, 0.0),
        Vec3::new(1.0, 0.5, 0.0),
        [1.0, 0.58, 0.14, 1.0],
    )];
    let markers = vec![
        ArrangementPoint3D::new("chest-l", Vec3::new(-0.5, -0.3, 0.0), Vec3::Z, 0.14),
        ArrangementPoint3D::new("chest-r", Vec3::new(0.5, -0.3, 0.0), Vec3::Z, 0.14),
    ];

    let img = renderer.render_to_rgba(
        192,
        192,
        &camera,
        &MeshScene::new(),
        &Frame3D {
            lines,
            markers,
            hovered_marker: Some("chest-r".into()),
            ..Default::default()
        },
    );

    // Check orange sewing line at (0.0, 0.5, 0.0).
    let line_pt = camera.world_to_screen(Vec3::new(0.0, 0.5, 0.0)).unwrap();
    let has_orange_line = (-2i32..=2).any(|dy| {
        let y = (line_pt.y as i32 + dy).clamp(0, 191) as u32;
        let px = pixel(&img.pixels, 192, line_pt.x as u32, y);
        px[0] > 180 && px[1] > 90 && px[2] < 80
    });
    assert!(
        has_orange_line,
        "expected orange 3D sewing line near {line_pt}"
    );

    // Check blue unhovered marker and brighter/larger hovered marker.
    let left_pt = camera.world_to_screen(Vec3::new(-0.5, -0.3, 0.0)).unwrap();
    let right_pt = camera.world_to_screen(Vec3::new(0.5, -0.3, 0.0)).unwrap();
    let p_left = pixel(&img.pixels, 192, left_pt.x as u32, left_pt.y as u32);
    let p_right = pixel(&img.pixels, 192, right_pt.x as u32, right_pt.y as u32);
    assert!(
        p_left[2] > 150 && p_left[2] > p_left[0],
        "expected blue arrangement dot: {p_left:?}"
    );
    assert!(
        u32::from(p_right[0]) + u32::from(p_right[1]) + u32::from(p_right[2])
            > u32::from(p_left[0]) + u32::from(p_left[1]) + u32::from(p_left[2]),
        "hovered marker should highlight brighter than unhovered: {p_right:?} vs {p_left:?}"
    );
}

#[test]
fn headless_rgba_render_helpers_and_pbr_studio_showcase() {
    let Some(gpu) = gpu() else { return };

    // 1. Headless 2D RGBA capture.
    let mut r2d = Renderer2D::new(&gpu);
    let scene2d = Scene2D {
        paths: vec![square("pattern-front", 16.0, 16.0, 64.0)],
        grid: true,
        show_control_points: true,
        ..Default::default()
    };
    let img2d = r2d.render_to_rgba(128, 128, &scene2d, &Camera2D::default(), 1.0);
    assert_eq!(img2d.width, 128);
    assert_eq!(img2d.height, 128);
    assert_eq!(img2d.pixels.len(), 128 * 128 * 4);
    assert!(close(pixel(&img2d.pixels, 128, 48, 48), 0x263d4c));
    let png2d = img2d.encode_png();
    assert_eq!(&png2d[..8], b"\x89PNG\r\n\x1a\n");

    // 2. Headless 3D PBR studio garment showcase (avatar mannequin + velvet drape + printed twill cloth
    //    + 3D sewing lines + MD blue arrangement points + ground contact shadow).
    let mut r3d = Renderer3D::new(&gpu);
    r3d.set_background(hex(0x1b222c));

    let weave_twill = TextureImage::procedural_weave(WeaveKind::Twill, 64);
    let weave_plain = TextureImage::procedural_weave(WeaveKind::Plain, 64);
    let print_img = stripe_print_texture(64);

    let avatar_torso = uv_sphere_mesh(
        "avatar-torso",
        Vec3::new(0.0, 0.98, -0.05),
        Vec3::new(0.24, 0.42, 0.16),
        24,
        36,
        0xd9c7bc,
        PbrMaterial::avatar(),
    );
    let avatar_head = uv_sphere_mesh(
        "avatar-head",
        Vec3::new(0.0, 1.54, -0.04),
        Vec3::new(0.115, 0.145, 0.12),
        18,
        24,
        0xd9c7bc,
        PbrMaterial::avatar(),
    );
    let avatar_stand = uv_sphere_mesh(
        "avatar-hips",
        Vec3::new(0.0, 0.56, -0.05),
        Vec3::new(0.22, 0.24, 0.15),
        18,
        28,
        0xcab8ad,
        PbrMaterial::avatar(),
    );

    let mut velvet_drape = draped_cloth_mesh(
        "velvet-drape",
        (36, 32),
        (0.72, 1.05),
        Vec3::new(-0.58, 0.12, 0.12),
        PbrMaterial::velvet().with_weave(18.0, 0.45),
        0x1d4b6e,
    );
    velvet_drape.weave_texture = Some(weave_plain);

    let mut printed_drape = draped_cloth_mesh(
        "printed-twill",
        (36, 32),
        (0.72, 1.05),
        Vec3::new(0.58, 0.12, 0.12),
        PbrMaterial::cloth().with_weave(20.0, 0.65),
        0x8e1c2e,
    );
    printed_drape.weave_texture = Some(weave_twill);
    printed_drape.print = Some(
        PrintPlacement::default()
            .with_image(print_img)
            .with_scale(4.0, 6.0)
            .with_rotation(0.22)
            .with_half_drop(0.5),
    );

    let meshes = vec![
        avatar_torso,
        avatar_head,
        avatar_stand,
        velvet_drape,
        printed_drape,
    ];

    // 3D sewing thread lines connecting the side drapes to the avatar shoulders/waist.
    let mut lines = Vec::new();
    for i in 0..8 {
        let t = i as f32 / 7.0;
        let y = 0.48 + t * 0.68;
        lines.push(LineSegment3D::new(
            Vec3::new(-0.23, y, 0.04),
            Vec3::new(-0.26, y + 0.02, 0.15),
            [1.0, 0.65, 0.22, 0.92],
        ));
        lines.push(LineSegment3D::new(
            Vec3::new(0.23, y, 0.04),
            Vec3::new(0.26, y + 0.02, 0.15),
            [1.0, 0.65, 0.22, 0.92],
        ));
    }

    // MD-style blue arrangement bounding-volume dots around the avatar torso.
    let markers = vec![
        ArrangementPoint3D::new("front-chest", Vec3::new(0.0, 1.15, 0.12), Vec3::Z, 0.026),
        ArrangementPoint3D::new("front-waist", Vec3::new(0.0, 0.85, 0.13), Vec3::Z, 0.026),
        ArrangementPoint3D::new("front-hip", Vec3::new(0.0, 0.58, 0.12), Vec3::Z, 0.026),
        ArrangementPoint3D::new(
            "left-shoulder",
            Vec3::new(-0.22, 1.24, 0.06),
            Vec3::new(-0.7, 0.3, 0.65),
            0.026,
        ),
        ArrangementPoint3D::new(
            "right-shoulder",
            Vec3::new(0.22, 1.24, 0.06),
            Vec3::new(0.7, 0.3, 0.65),
            0.026,
        ),
        ArrangementPoint3D::new(
            "left-waist",
            Vec3::new(-0.21, 0.86, 0.05),
            Vec3::new(-0.8, 0.0, 0.6),
            0.026,
        ),
        ArrangementPoint3D::new(
            "right-waist",
            Vec3::new(0.21, 0.86, 0.05),
            Vec3::new(0.8, 0.0, 0.6),
            0.026,
        ),
    ];

    let camera = OrbitCamera::looking_at(
        CameraMode::Perspective,
        Vec3::new(0.25, 1.18, 2.35),
        Vec3::new(0.0, 0.82, 0.02),
    );
    let frame = Frame3D {
        grid: true,
        axes: false,
        lines,
        markers,
        hovered_marker: Some("front-chest".into()),
        ground_shadow: true,
        ..Default::default()
    };

    let (w, h) = if std::env::var_os("PBR_VIEWPORT_SCREENSHOT_OUT").is_some() {
        (960, 640)
    } else {
        (320, 240)
    };
    let img3d = r3d
        .render_meshes_to_rgba(w, h, &camera, &meshes, &frame)
        .expect("headless PBR showcase render");
    assert_eq!(img3d.width, w);
    assert_eq!(img3d.height, h);
    assert_eq!(img3d.pixels.len(), (w * h * 4) as usize);

    // Verify all three major subjects rendered with non-background pixels.
    let non_bg = img3d
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| !close(**px, 0x1b222c))
        .count();
    assert!(
        non_bg > (w * h) as usize / 6,
        "studio showcase should cover substantial viewport area: {non_bg}"
    );

    if let Ok(path) = std::env::var("PBR_VIEWPORT_SCREENSHOT_OUT") {
        let png = img3d.encode_png();
        std::fs::write(&path, &png).expect("write PBR showcase PNG");
    }
}
