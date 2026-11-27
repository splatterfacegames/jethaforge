//! GPU tests: render to a texture and read the pixels back. Skipped where no
//! GPU adapter exists (CI runners); they run on the build box.

use glam::Vec3;

use super::*;
use crate::gpu::{GpuContext, GpuOptions};
use crate::viewport::camera3d::OrbitCamera;
use crate::viewport::types::{CameraMode, MeshIndices, Revision};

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
        overlay: Vec::new(),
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
        overlay: Vec::new(),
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
            overlay: Vec::new(),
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
                overlay: Vec::new(),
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
        overlay: Vec::new(),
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
                overlay: Vec::new(),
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
                overlay: Vec::new(),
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
                overlay: Vec::new(),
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
            overlay: Vec::new(),
        },
    );
    assert!(
        close(pixel(&target3d.read_pixels(&gpu), 32, 16, 16), 0xf0f4f8),
        "3D custom background"
    );
}
