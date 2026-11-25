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
