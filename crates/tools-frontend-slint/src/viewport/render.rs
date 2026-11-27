//! wgpu renderers for the 2D and 3D viewports.
//!
//! Each viewport renders into its own `Rgba8Unorm` texture (4x MSAA,
//! resolved), which Slint shows through `slint::Image::try_from(wgpu::Texture)`.
//! Colours are written sRGB-encoded and blended in that space, as Chromium's
//! 2D painting and three.js's WebGL output do. Positions are `vec4<f32>` with
//! a 16-byte stride everywhere, so an app's own vertex buffers draw in the
//! same pipelines without a CPU copy ([`ExternalMesh`], [`ExternalPath2D`]).

use std::borrow::Cow;

use glam::{Mat4, Vec3};

use super::math2d::grid_2d;
use super::pick::MeshScene;
use super::triangulate::triangulate_path;
use super::types::{Camera2D, MeshColor, MeshDescriptor, MeshIndices, PathDescriptor, Point2D};
use crate::gpu::{GpuContext, wgpu};

/// The format Slint imports and the viewports render to.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// Per-draw uniforms are bound with dynamic offsets at this stride.
const DRAW_STRIDE: u64 = 256;

/// The viewport background (`#161c23`).
pub const BACKGROUND: [f32; 4] = [
    0x16 as f32 / 255.0,
    0x1c as f32 / 255.0,
    0x23 as f32 / 255.0,
    1.0,
];

/// Parses `#rgb`, `#rrggbb`, `#rrggbbaa` and `rgb()/rgba()` into sRGB-encoded RGBA.
pub fn css_color(text: &str) -> Option<[f32; 4]> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        let digit = |i: usize, len: usize| u8::from_str_radix(&hex[i..i + len], 16).ok();
        return match hex.len() {
            3 => Some([
                digit(0, 1)? as f32 * 17.0 / 255.0,
                digit(1, 1)? as f32 * 17.0 / 255.0,
                digit(2, 1)? as f32 * 17.0 / 255.0,
                1.0,
            ]),
            6 | 8 => {
                let alpha = if hex.len() == 8 {
                    digit(6, 2)? as f32 / 255.0
                } else {
                    1.0
                };
                Some([
                    digit(0, 2)? as f32 / 255.0,
                    digit(2, 2)? as f32 / 255.0,
                    digit(4, 2)? as f32 / 255.0,
                    alpha,
                ])
            }
            _ => None,
        };
    }
    let inner = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<f32> = inner
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| part.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .ok()?;
    match parts.as_slice() {
        [r, g, b] => Some([r / 255.0, g / 255.0, b / 255.0, 1.0]),
        [r, g, b, a] => Some([r / 255.0, g / 255.0, b / 255.0, *a]),
        _ => None,
    }
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// An sRGB colour as linear RGB (three.js `Color` from hex).
pub fn linear(color: [f32; 4]) -> [f32; 4] {
    [
        srgb_to_linear(color[0]),
        srgb_to_linear(color[1]),
        srgb_to_linear(color[2]),
        color[3],
    ]
}

fn hex(rgb: u32) -> [f32; 4] {
    [
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
        1.0,
    ]
}

/// The texture a viewport renders into, and its MSAA and depth attachments.
pub struct Target {
    pub texture: wgpu::Texture,
    view: wgpu::TextureView,
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

impl Target {
    pub fn new(gpu: &GpuContext, width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            // Slint requires TEXTURE_BINDING and RENDER_ATTACHMENT; COPY_SRC
            // allows read-back in tests and parity renders.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let attachment = |format, label| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count: SAMPLES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            msaa: attachment(TARGET_FORMAT, "viewport msaa"),
            depth: attachment(DEPTH_FORMAT, "viewport depth"),
            texture,
            width,
            height,
        }
    }

    fn pass<'a>(
        &'a self,
        encoder: &'a mut wgpu::CommandEncoder,
        depth: bool,
        background: [f32; 4],
    ) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("viewport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.msaa,
                depth_slice: None,
                resolve_target: Some(&self.view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(background[0].clamp(0.0, 1.0)),
                        g: f64::from(background[1].clamp(0.0, 1.0)),
                        b: f64::from(background[2].clamp(0.0, 1.0)),
                        a: f64::from(background[3].clamp(0.0, 1.0)),
                    }),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: depth.then_some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Reads the texture back as RGBA8 rows (tests and parity renders).
    pub fn read_pixels(&self, gpu: &GpuContext) -> Vec<u8> {
        let row = (self.width * 4).div_ceil(256) * 256;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport readback"),
            size: u64::from(row * self.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().expect("mapped readback");
        let mut pixels = Vec::with_capacity((self.width * self.height * 4) as usize);
        for y in 0..self.height {
            let start = (y * row) as usize;
            pixels.extend_from_slice(&data[start..start + (self.width * 4) as usize]);
        }
        drop(data);
        buffer.unmap();
        pixels
    }
}

fn uniform_layout(device: &wgpu::Device, dynamic: bool, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

fn uniform_buffer(device: &wgpu::Device, size: u64, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    size: Option<u64>,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: size.and_then(std::num::NonZeroU64::new),
            }),
        }],
    })
}

fn vertex_buffer(gpu: &GpuContext, data: &[u8], label: &str) -> wgpu::Buffer {
    let size = (data.len() as u64).max(16).next_multiple_of(4);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::VERTEX
            | wgpu::BufferUsages::INDEX
            | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut padded = data.to_vec();
    padded.resize(size as usize, 0);
    gpu.queue.write_buffer(&buffer, 0, &padded);
    buffer
}

fn bytes<T: bytemuck::Pod>(values: &[T]) -> &[u8] {
    bytemuck::cast_slice(values)
}

const POSITION_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 16,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &[wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x4,
        offset: 0,
        shader_location: 0,
    }],
};

fn blend_state() -> Option<wgpu::BlendState> {
    Some(wgpu::BlendState::ALPHA_BLENDING)
}

struct PipelineSpec<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    vertex: &'a str,
    fragment: &'a str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    topology: wgpu::PrimitiveTopology,
    polygon_mode: wgpu::PolygonMode,
    depth: Option<bool>,
    /// Draw over everything (gizmos): the depth test always passes.
    always: bool,
}

fn pipeline(device: &wgpu::Device, spec: PipelineSpec<'_>) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(spec.label),
        layout: Some(spec.layout),
        vertex: wgpu::VertexState {
            module: spec.module,
            entry_point: Some(spec.vertex),
            compilation_options: Default::default(),
            buffers: spec.buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: spec.topology,
            polygon_mode: spec.polygon_mode,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: spec.depth.map(|write| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(if spec.always {
                wgpu::CompareFunction::Always
            } else {
                wgpu::CompareFunction::LessEqual
            }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(wgpu::FragmentState {
            module: spec.module,
            entry_point: Some(spec.fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: TARGET_FORMAT,
                blend: blend_state(),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn shader(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("viewport shaders"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("shaders.wgsl"))),
    })
}

// ---- 2D -------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct View2DUniform {
    offset: [f32; 2],
    zoom: f32,
    pixel_ratio: f32,
    size: [f32; 2],
    pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Draw2DUniform {
    color: [f32; 4],
    world: u32,
    pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Segment {
    ends: [f32; 4],
    color: [f32; 4],
    style: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Disc {
    center: [f32; 4],
    fill: [f32; 4],
    outline: [f32; 4],
}

/// Primitives the app drew into its own GPU buffer, in world coordinates
/// (x, y in a `vec4<f32>`, 16-byte stride). Drawn after the paths.
#[derive(Clone, Debug)]
pub struct ExternalPath2D {
    pub vertices: wgpu::Buffer,
    pub vertex_count: u32,
    /// `TriangleList` or `LineList` (hairlines).
    pub topology: wgpu::PrimitiveTopology,
    /// sRGB-encoded RGBA.
    pub color: [f32; 4],
}

/// What the 2D renderer draws (Viewport2D's props).
#[derive(Clone, Debug, Default)]
pub struct Scene2D {
    pub paths: Vec<PathDescriptor>,
    pub selected: Vec<String>,
    pub grid: bool,
    pub grid_spacing: Option<f64>,
    pub grid_color: Option<String>,
    pub show_control_points: bool,
    pub external: Vec<ExternalPath2D>,
    /// The app's in-progress outline (draw tool), in world coordinates.
    pub overlay: Vec<Point2D>,
    /// Draw the segment from the last overlay point back to the first, dashed.
    pub overlay_closing: bool,
}

struct PathGeometry {
    /// `None` also for `fill: "none"`.
    fills: Option<(wgpu::Buffer, u32)>,
    /// `stroke: "none"` draws no outline.
    stroked: bool,
    fill_color: [f32; 4],
    outline: Vec<[f32; 4]>,
    stroke: [f32; 4],
    entity_id: String,
    points: Vec<Point2D>,
}

/// Draws Viewport2D: grid, filled and stroked paths, control points.
pub struct Renderer2D {
    gpu: GpuContext,
    fill: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    segments: wgpu::RenderPipeline,
    discs: wgpu::RenderPipeline,
    view_buffer: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    draw_layout: wgpu::BindGroupLayout,
    paths: Vec<PathGeometry>,
    background: [f32; 4],
}

impl Renderer2D {
    pub fn new(gpu: &GpuContext) -> Self {
        let device = &gpu.device;
        let module = shader(device);
        let view_layout = uniform_layout(device, false, "view2d");
        let draw_layout = uniform_layout(device, true, "draw2d");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("2d"),
            bind_group_layouts: &[Some(&view_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let instance_layout = |stride: u64| wgpu::VertexBufferLayout {
            array_stride: stride,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 16,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 32,
                    shader_location: 2,
                },
            ],
        };
        let positions = [Some(POSITION_LAYOUT)];
        let instances = [Some(instance_layout(48))];
        let spec = |label, vertex, fragment, buffers, topology| PipelineSpec {
            label,
            layout: &layout,
            module: &module,
            vertex,
            fragment,
            buffers,
            topology,
            polygon_mode: wgpu::PolygonMode::Fill,
            depth: None,
            always: false,
        };
        let fill = pipeline(
            device,
            spec(
                "2d fill",
                "fill_vs",
                "fill_fs",
                &positions,
                wgpu::PrimitiveTopology::TriangleList,
            ),
        );
        let lines = pipeline(
            device,
            spec(
                "2d lines",
                "fill_vs",
                "fill_fs",
                &positions,
                wgpu::PrimitiveTopology::LineList,
            ),
        );
        let segments = pipeline(
            device,
            spec(
                "2d segments",
                "segment_vs",
                "segment_fs",
                &instances,
                wgpu::PrimitiveTopology::TriangleList,
            ),
        );
        let discs = pipeline(
            device,
            spec(
                "2d discs",
                "disc_vs",
                "disc_fs",
                &instances,
                wgpu::PrimitiveTopology::TriangleList,
            ),
        );
        let view_buffer = uniform_buffer(
            device,
            std::mem::size_of::<View2DUniform>() as u64,
            "view2d",
        );
        let view_group = bind(device, &view_layout, &view_buffer, None);
        Self {
            gpu: gpu.clone(),
            fill,
            lines,
            segments,
            discs,
            view_buffer,
            view_group,
            draw_layout,
            paths: Vec::new(),
            background: BACKGROUND,
        }
    }

    /// Sets the clear color (sRGB-encoded RGBA) used for the viewport background.
    pub fn set_background(&mut self, rgba: [f32; 4]) {
        if rgba.iter().all(|c| c.is_finite()) {
            self.background = rgba;
        }
    }

    /// Returns the current clear color (sRGB-encoded RGBA).
    pub fn background(&self) -> [f32; 4] {
        self.background
    }

    /// Rebuilds the GPU geometry of the paths. Call when they change; camera
    /// moves only update a uniform.
    pub fn set_paths(&mut self, paths: &[PathDescriptor]) {
        self.paths = paths
            .iter()
            .filter(|path| path.visible)
            .map(|path| {
                let filled = path.closed
                    && !path
                        .fill
                        .as_deref()
                        .is_some_and(|fill| fill.trim() == "none");
                let fills = filled
                    .then(|| triangulate_path(path).ok())
                    .flatten()
                    .and_then(|mesh| {
                        let indices: Vec<u32> = mesh
                            .indices
                            .as_ref()
                            .map(|indices| indices.iter().collect())
                            .unwrap_or_else(|| (0..(mesh.positions.len() / 3) as u32).collect());
                        let vertices: Vec<[f32; 4]> = indices
                            .iter()
                            .map(|index| {
                                let i = *index as usize * 3;
                                [mesh.positions[i], mesh.positions[i + 1], 0.0, 1.0]
                            })
                            .collect();
                        (!vertices.is_empty()).then(|| {
                            (
                                vertex_buffer(&self.gpu, bytes(&vertices), "path fill"),
                                vertices.len() as u32,
                            )
                        })
                    });
                let mut outline = Vec::new();
                for ring in std::iter::once(&path.points).chain(path.holes.iter()) {
                    for pair in ring.windows(2) {
                        outline.push([
                            pair[0].x as f32,
                            pair[0].y as f32,
                            pair[1].x as f32,
                            pair[1].y as f32,
                        ]);
                    }
                    if path.closed && ring.len() > 2 {
                        let (last, first) = (ring[ring.len() - 1], ring[0]);
                        outline.push([
                            last.x as f32,
                            last.y as f32,
                            first.x as f32,
                            first.y as f32,
                        ]);
                    }
                }
                PathGeometry {
                    fills,
                    stroked: !path
                        .stroke
                        .as_deref()
                        .is_some_and(|stroke| stroke.trim() == "none"),
                    fill_color: path
                        .fill
                        .as_deref()
                        .and_then(css_color)
                        .unwrap_or(hex(0x263d4c)),
                    outline,
                    stroke: path
                        .stroke
                        .as_deref()
                        .and_then(css_color)
                        .unwrap_or(hex(0xbdcbd8)),
                    entity_id: path.entity_id.clone(),
                    points: path
                        .control_points
                        .clone()
                        .unwrap_or_else(|| path.points.clone()),
                }
            })
            .collect();
    }

    /// Renders the scene at `camera` into `target`. `pixel_ratio` maps CSS
    /// pixels (the camera's units) to the target's physical pixels.
    pub fn render(&self, target: &Target, scene: &Scene2D, camera: &Camera2D, pixel_ratio: f32) {
        let device = &self.gpu.device;
        let gpu_ref = &self.gpu;
        let view = View2DUniform {
            offset: [camera.x as f32 * pixel_ratio, camera.y as f32 * pixel_ratio],
            zoom: camera.zoom as f32 * pixel_ratio,
            pixel_ratio,
            size: [target.width as f32, target.height as f32],
            pad: [0.0; 2],
        };
        self.gpu
            .queue
            .write_buffer(&self.view_buffer, 0, bytes(&[view]));

        // Instances: grid lines (screen space), then each path's outline.
        let mut screen_segments = Vec::new();
        if scene.grid {
            let grid = grid_2d(camera, scene.grid_spacing);
            let color = scene
                .grid_color
                .as_deref()
                .and_then(css_color)
                .unwrap_or(hex(0x303943));
            let (width, height) = (
                target.width as f64 / f64::from(pixel_ratio),
                target.height as f64 / f64::from(pixel_ratio),
            );
            if grid.step.is_finite() && grid.step > 0.5 {
                // The SVG pattern tile draws its top and left edges.
                let mut x = grid.offset.x.rem_euclid(grid.step);
                while x <= width + grid.step {
                    screen_segments.push(Segment {
                        ends: [x as f32, 0.0, x as f32, height as f32],
                        color,
                        style: [1.0, 0.0, 0.0, 0.0],
                    });
                    x += grid.step;
                }
                let mut y = grid.offset.y.rem_euclid(grid.step);
                while y <= height + grid.step {
                    screen_segments.push(Segment {
                        ends: [0.0, y as f32, width as f32, y as f32],
                        color,
                        style: [1.0, 0.0, 0.0, 0.0],
                    });
                    y += grid.step;
                }
            }
        }
        // Each path paints fill, outline, then control points before the next
        // path (SVG document order): instance ranges per path.
        let mut world_segments = Vec::new();
        let mut discs = Vec::new();
        let mut ranges: Vec<(std::ops::Range<u32>, std::ops::Range<u32>)> = Vec::new();
        for path in &self.paths {
            let selected = scene.selected.contains(&path.entity_id);
            let (color, width) = if selected {
                (hex(0x6fc8ff), 2.5)
            } else {
                (path.stroke, 1.5)
            };
            let segment_start = world_segments.len() as u32;
            if path.stroked || selected {
                world_segments.extend(path.outline.iter().map(|ends| Segment {
                    ends: *ends,
                    color,
                    style: [width, 1.0, 0.0, 0.0],
                }));
            }
            let disc_start = discs.len() as u32;
            if scene.show_control_points {
                discs.extend(path.points.iter().map(|point| Disc {
                    center: [point.x as f32, point.y as f32, 3.0, 1.0],
                    fill: hex(0xd9e7f1),
                    outline: hex(0x16232d),
                }));
            }
            ranges.push((
                segment_start..world_segments.len() as u32,
                disc_start..discs.len() as u32,
            ));
        }
        let path_segments = world_segments.len() as u32;
        let path_discs = discs.len() as u32;
        // The overlay: an accent polyline, its points, and a dashed closing
        // segment (6px dashes, 4px gaps on screen).
        let accent = hex(0x6fc8ff);
        for pair in scene.overlay.windows(2) {
            world_segments.push(Segment {
                ends: [
                    pair[0].x as f32,
                    pair[0].y as f32,
                    pair[1].x as f32,
                    pair[1].y as f32,
                ],
                color: accent,
                style: [1.5, 1.0, 0.0, 0.0],
            });
        }
        discs.extend(scene.overlay.iter().map(|point| Disc {
            center: [point.x as f32, point.y as f32, 3.0, 1.0],
            fill: accent,
            outline: hex(0x16232d),
        }));
        if scene.overlay_closing && scene.overlay.len() > 2 && camera.zoom > 0.0 {
            let (last, first) = (scene.overlay[scene.overlay.len() - 1], scene.overlay[0]);
            let (width, height) = (
                target.width as f64 / f64::from(pixel_ratio),
                target.height as f64 / f64::from(pixel_ratio),
            );
            let visible = (
                Point2D::new(-camera.x / camera.zoom, -camera.y / camera.zoom),
                Point2D::new(
                    (width - camera.x) / camera.zoom,
                    (height - camera.y) / camera.zoom,
                ),
            );
            world_segments.extend(
                closing_dashes(last, first, camera.zoom, visible)
                    .into_iter()
                    .map(|ends| Segment {
                        ends,
                        color: accent,
                        style: [1.5, 0.0, 0.0, 0.0],
                    }),
            );
        }

        // Per-draw uniforms: 0 screen space, 1 world space, then one per fill
        // colour and one per external primitive.
        let mut draws = vec![
            Draw2DUniform {
                color: [0.0; 4],
                world: 0,
                pad: [0; 3],
            },
            Draw2DUniform {
                color: [0.0; 4],
                world: 1,
                pad: [0; 3],
            },
        ];
        let fill_base = draws.len();
        draws.extend(self.paths.iter().map(|path| Draw2DUniform {
            color: path.fill_color,
            world: 1,
            pad: [0; 3],
        }));
        let external_base = draws.len();
        draws.extend(scene.external.iter().map(|external| Draw2DUniform {
            color: external.color,
            world: 1,
            pad: [0; 3],
        }));
        let draw_buffer = uniform_buffer(device, DRAW_STRIDE * draws.len() as u64, "draw2d");
        for (index, draw) in draws.iter().enumerate() {
            self.gpu
                .queue
                .write_buffer(&draw_buffer, DRAW_STRIDE * index as u64, bytes(&[*draw]));
        }
        let draw_group = bind(
            device,
            &self.draw_layout,
            &draw_buffer,
            Some(std::mem::size_of::<Draw2DUniform>() as u64),
        );
        let offset = |index: usize| (DRAW_STRIDE * index as u64) as u32;
        let screen_buffer = (!screen_segments.is_empty())
            .then(|| vertex_buffer(gpu_ref, bytes(&screen_segments), "grid"));
        let world_buffer = (!world_segments.is_empty())
            .then(|| vertex_buffer(gpu_ref, bytes(&world_segments), "strokes"));
        let disc_buffer =
            (!discs.is_empty()).then(|| vertex_buffer(gpu_ref, bytes(&discs), "control points"));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("viewport 2d"),
        });
        {
            let mut pass = target.pass(&mut encoder, false, self.background);
            pass.set_bind_group(0, &self.view_group, &[]);
            if let Some(buffer) = &screen_buffer {
                pass.set_pipeline(&self.segments);
                pass.set_bind_group(1, &draw_group, &[offset(0)]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..screen_segments.len() as u32);
            }
            for (index, path) in self.paths.iter().enumerate() {
                if let Some((buffer, count)) = &path.fills {
                    pass.set_pipeline(&self.fill);
                    pass.set_bind_group(1, &draw_group, &[offset(fill_base + index)]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..*count, 0..1);
                }
                let (segments, points) = ranges[index].clone();
                if let Some(buffer) = world_buffer.as_ref().filter(|_| !segments.is_empty()) {
                    pass.set_pipeline(&self.segments);
                    pass.set_bind_group(1, &draw_group, &[offset(1)]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..6, segments);
                }
                if let Some(buffer) = disc_buffer.as_ref().filter(|_| !points.is_empty()) {
                    pass.set_pipeline(&self.discs);
                    pass.set_bind_group(1, &draw_group, &[offset(1)]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..6, points);
                }
            }
            for (index, external) in scene.external.iter().enumerate() {
                pass.set_pipeline(if external.topology == wgpu::PrimitiveTopology::LineList {
                    &self.lines
                } else {
                    &self.fill
                });
                pass.set_bind_group(1, &draw_group, &[offset(external_base + index)]);
                pass.set_vertex_buffer(0, external.vertices.slice(..));
                pass.draw(0..external.vertex_count, 0..1);
            }
            // Anything after the paths (the overlay): its segments, then its points.
            if let Some(buffer) = world_buffer
                .as_ref()
                .filter(|_| world_segments.len() as u32 > path_segments)
            {
                pass.set_pipeline(&self.segments);
                pass.set_bind_group(1, &draw_group, &[offset(1)]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, path_segments..world_segments.len() as u32);
            }
            if let Some(buffer) = disc_buffer
                .as_ref()
                .filter(|_| discs.len() as u32 > path_discs)
            {
                pass.set_pipeline(&self.discs);
                pass.set_bind_group(1, &draw_group, &[offset(1)]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, path_discs..discs.len() as u32);
            }
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}

// ---- 3D -------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Camera3DUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Draw3DUniform {
    model: [[f32; 4]; 4],
    normal_matrix: [[f32; 4]; 4],
    color: [f32; 4],
    emissive: [f32; 4],
    flags: [f32; 4],
    extra: [u32; 4],
    extra2: [u32; 4],
}

/// A mesh drawn straight from the app's GPU buffers, never copied to the CPU.
///
/// Dashes (6px on, 4px off on screen at `zoom`) along `from`..`to`, only
/// where the segment crosses the `visible` world rectangle (plus a dash of
/// margin), keeping the pattern's phase from `from`. The count is bounded by
/// the viewport, not by the segment's length on screen.
pub(crate) fn closing_dashes(
    from: Point2D,
    to: Point2D,
    zoom: f64,
    visible: (Point2D, Point2D),
) -> Vec<[f32; 4]> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    if !(length > 0.0 && length.is_finite() && zoom > 0.0) {
        return Vec::new();
    }
    let (dash, period) = (6.0 / zoom, 10.0 / zoom);
    // The distance range along the segment inside the rectangle (Liang-Barsky).
    let (mut low, mut high) = (0.0f64, length);
    for (start, delta, min, max) in [
        (
            from.x,
            dx / length,
            visible.0.x - period,
            visible.1.x + period,
        ),
        (
            from.y,
            dy / length,
            visible.0.y - period,
            visible.1.y + period,
        ),
    ] {
        if delta.abs() < 1e-12 {
            if start < min || start > max {
                return Vec::new();
            }
        } else {
            let (a, b) = ((min - start) / delta, (max - start) / delta);
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        }
    }
    let mut dashes = Vec::new();
    if low >= high {
        return dashes;
    }
    let at = |d: f64| {
        [
            (from.x + dx * d / length) as f32,
            (from.y + dy * d / length) as f32,
        ]
    };
    let mut t = (low / period).floor() * period;
    while t < high {
        let (a, b) = (at(t), at((t + dash).min(length)));
        dashes.push([a[0], a[1], b[0], b[1]]);
        t += period;
    }
    dashes
}

/// Positions are `vec4<f32>` (16-byte stride, `w` ignored) read through a
/// read-only **storage** binding, so the buffer needs `STORAGE` usage (an
/// engine's simulation buffer as published); `VERTEX` isn't required.
/// `offset` (bytes, a multiple of 16) and `vertex_count` select the range;
/// only that range is bound, so the allocation may be larger than the
/// device's `max_storage_buffer_binding_size` (the range may not).
/// Bind groups are cached per `id` and `generation`: publish a new
/// generation whenever the buffer or offset changes, and swapping costs no
/// uploads. Optional normals work the same way; without them the shader
/// derives flat normals from screen-space derivatives. `indices` is the
/// app's own index buffer (`INDEX` usage) giving the topology.
#[derive(Clone, Debug)]
pub struct ExternalMesh {
    pub id: String,
    pub positions: wgpu::Buffer,
    pub offset: u64,
    pub vertex_count: u32,
    pub generation: u64,
    pub normals: Option<(wgpu::Buffer, u64)>,
    /// Optional per-vertex sRGB-encoded RGBA colors (`vec4<f32>`, 16-byte
    /// stride) from a read-only storage buffer. When bound, replaces
    /// `color.rgb` as the surface albedo (while multiplying alpha by
    /// `color[3]`), and still receives lighting and `preview` tinting.
    pub colors: Option<(wgpu::Buffer, u64)>,
    pub indices: Option<(wgpu::Buffer, wgpu::IndexFormat, u32)>,
    /// `TriangleList` (lit) or `LineList` (unlit).
    pub topology: wgpu::PrimitiveTopology,
    /// sRGB-encoded RGBA; alpha is the opacity.
    pub color: [f32; 4],
    pub transform: Mat4,
    /// Unconverged ("preview") results are desaturated and tinted so they
    /// look visibly different from final ones.
    pub preview: bool,
    /// Renders `TriangleList` meshes in wireframe mode (using hardware
    /// `PolygonMode::Line` when supported by the device, with graceful
    /// fallback otherwise).
    pub wireframe: bool,
}

impl ExternalMesh {
    /// A lit triangle mesh over `vertex_count` positions at byte `offset`.
    pub fn new(
        id: impl Into<String>,
        positions: wgpu::Buffer,
        offset: u64,
        vertex_count: u32,
        generation: u64,
    ) -> Self {
        Self {
            id: id.into(),
            positions,
            offset,
            vertex_count,
            generation,
            normals: None,
            colors: None,
            indices: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            color: hex(0x9daec1),
            transform: Mat4::IDENTITY,
            preview: false,
            wireframe: false,
        }
    }

    /// Attaches per-vertex sRGB-encoded RGBA colors (`vec4<f32>`, 16-byte
    /// stride) from a read-only storage buffer at byte `offset`.
    pub fn with_colors(mut self, buffer: wgpu::Buffer, offset: u64) -> Self {
        self.colors = Some((buffer, offset));
        self
    }

    /// Enables or disables wireframe rendering for triangle meshes.
    pub fn with_wireframe(mut self, wireframe: bool) -> Self {
        self.wireframe = wireframe;
        self
    }
}

/// The bound part of an external vertex buffer: `size` bytes from `base`
/// (aligned to `min_storage_buffer_offset_alignment`), with the first vertex
/// `first` vec4s in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StorageRange {
    base: u64,
    size: u64,
    first: u32,
}

/// A cached external bind group is reused while these match:
/// `(generation, positions, normals, colors)`.
type StorageKey = (
    u64,
    StorageRange,
    Option<StorageRange>,
    Option<StorageRange>,
);

impl StorageRange {
    fn new(
        buffer: &wgpu::Buffer,
        offset: u64,
        vertex_count: u32,
        limits: &wgpu::Limits,
    ) -> Option<Self> {
        let align = u64::from(limits.min_storage_buffer_offset_alignment.max(1));
        let base = offset / align * align;
        let end = offset
            .checked_add(u64::from(vertex_count) * 16)?
            .min(buffer.size());
        let size = end
            .checked_sub(base)
            .filter(|size| *size > 0 && size % 4 == 0)?;
        let fits = vertex_count > 0
            && offset < buffer.size()
            && size <= limits.max_storage_buffer_binding_size;
        fits.then_some(Self {
            base,
            size,
            first: ((offset - base) / 16) as u32,
        })
    }

    fn binding<'a>(&self, buffer: &'a wgpu::Buffer) -> wgpu::BindingResource<'a> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: self.base,
            size: std::num::NonZeroU64::new(self.size),
        })
    }
}

struct MeshGeometry {
    entity_id: String,
    positions: wgpu::Buffer,
    normals: wgpu::Buffer,
    vertex_count: u32,
    indices: Option<(wgpu::Buffer, u32)>,
    edges: Option<(wgpu::Buffer, u32)>,
    color: [f32; 4],
    wireframe: bool,
    alpha_test: f32,
}

fn to_vec4(values: &[f32]) -> Vec<[f32; 4]> {
    values
        .as_chunks::<3>()
        .0
        .iter()
        .map(|v| [v[0], v[1], v[2], 1.0])
        .collect()
}

/// Area-weighted vertex normals (three.js `computeVertexNormals`).
fn vertex_normals(positions: &[f32], indices: Option<&MeshIndices>) -> Vec<f32> {
    let count = positions.len() / 3;
    let mut normals = vec![0.0f32; positions.len()];
    let vertex = |i: usize| Vec3::new(positions[i * 3], positions[i * 3 + 1], positions[i * 3 + 2]);
    let triangles: Vec<[usize; 3]> = match indices {
        Some(indices) => indices
            .iter()
            .collect::<Vec<_>>()
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
            .collect(),
        None => (0..count / 3)
            .map(|t| [t * 3, t * 3 + 1, t * 3 + 2])
            .collect(),
    };
    for [a, b, c] in triangles {
        if a >= count || b >= count || c >= count {
            continue;
        }
        let face = (vertex(c) - vertex(b)).cross(vertex(a) - vertex(b));
        for i in [a, b, c] {
            normals[i * 3] += face.x;
            normals[i * 3 + 1] += face.y;
            normals[i * 3 + 2] += face.z;
        }
    }
    for normal in normals.as_chunks_mut::<3>().0 {
        let n = Vec3::new(normal[0], normal[1], normal[2]).normalize_or_zero();
        normal.copy_from_slice(&n.to_array());
    }
    normals
}

fn mesh_color(color: Option<&MeshColor>) -> [f32; 4] {
    match color {
        Some(MeshColor::Rgb(rgb)) => hex(*rgb),
        Some(MeshColor::Css(text)) => css_color(text).unwrap_or(hex(0x9daec1)),
        None => hex(0x9daec1),
    }
}

/// Draws Viewport3D: meshes with three.js's standard material and lights,
/// the selection highlight, the grid and axes helpers and external meshes.
pub struct Renderer3D {
    gpu: GpuContext,
    lit: wgpu::RenderPipeline,
    translucent: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    draw_layout: wgpu::BindGroupLayout,
    meshes: Vec<MeshGeometry>,
    helpers: (wgpu::Buffer, u32, wgpu::Buffer),
    overlay: wgpu::RenderPipeline,
    external_lit: wgpu::RenderPipeline,
    external_translucent: wgpu::RenderPipeline,
    external_lines: wgpu::RenderPipeline,
    external_wireframe: Option<wgpu::RenderPipeline>,
    external_wireframe_translucent: Option<wgpu::RenderPipeline>,
    storage_layout: wgpu::BindGroupLayout,
    /// Storage bind groups by external mesh id, with their generation.
    storage_groups:
        std::cell::RefCell<std::collections::HashMap<String, (StorageKey, wgpu::BindGroup)>>,
    background: [f32; 4],
}

/// A colour and the vertex range drawn with it.
type LineRun = ([f32; 4], std::ops::Range<u32>);

/// GridHelper(20, 20, 0x53616f, 0x303943) and AxesHelper(2): line vertices
/// with a colour per segment (drawn per colour).
fn helper_lines() -> (Vec<[f32; 4]>, Vec<LineRun>) {
    let mut vertices = Vec::new();
    let mut runs = Vec::new();
    let mut push = |lines: &[[f32; 6]], color: [f32; 4], vertices: &mut Vec<[f32; 4]>| {
        let start = vertices.len() as u32;
        for line in lines {
            vertices.push([line[0], line[1], line[2], 1.0]);
            vertices.push([line[3], line[4], line[5], 1.0]);
        }
        runs.push((color, start..vertices.len() as u32));
    };
    let mut grid = Vec::new();
    let mut center = Vec::new();
    for i in 0..=20 {
        let k = -10.0 + i as f32;
        let target = if i == 10 { &mut center } else { &mut grid };
        target.push([-10.0, 0.0, k, 10.0, 0.0, k]);
        target.push([k, 0.0, -10.0, k, 0.0, 10.0]);
    }
    push(&grid, hex(0x303943), &mut vertices);
    push(&center, hex(0x53616f), &mut vertices);
    push(
        &[[0.0, 0.0, 0.0, 2.0, 0.0, 0.0]],
        hex(0xff0000),
        &mut vertices,
    );
    push(
        &[[0.0, 0.0, 0.0, 0.0, 2.0, 0.0]],
        hex(0x00ff00),
        &mut vertices,
    );
    push(
        &[[0.0, 0.0, 0.0, 0.0, 0.0, 2.0]],
        hex(0x0000ff),
        &mut vertices,
    );
    (vertices, runs)
}

/// Options for one 3D frame.
#[derive(Clone, Debug, Default)]
pub struct Frame3D {
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub grid: bool,
    pub axes: bool,
    pub external: Vec<ExternalMesh>,
    /// Lines drawn over the scene (the gizmo): a colour and line-list vertices.
    pub overlay: Vec<([f32; 4], Vec<[f32; 4]>)>,
}

impl Renderer3D {
    pub fn new(gpu: &GpuContext) -> Self {
        let device = &gpu.device;
        let gpu_ref = gpu;
        let module = shader(device);
        let camera_layout = uniform_layout(device, false, "camera3d");
        let draw_layout = uniform_layout(device, true, "draw3d");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d"),
            bind_group_layouts: &[Some(&camera_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let normal_layout = wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 0,
                shader_location: 1,
            }],
        };
        let buffers = [Some(POSITION_LAYOUT), Some(normal_layout)];
        let spec = |label, topology, depth| PipelineSpec {
            label,
            layout: &layout,
            module: &module,
            vertex: "mesh_vs",
            fragment: "mesh_fs",
            buffers: &buffers,
            topology,
            polygon_mode: wgpu::PolygonMode::Fill,
            depth: Some(depth),
            always: false,
        };
        let lit = pipeline(
            device,
            spec("3d meshes", wgpu::PrimitiveTopology::TriangleList, true),
        );
        let translucent = pipeline(
            device,
            spec(
                "3d translucent",
                wgpu::PrimitiveTopology::TriangleList,
                false,
            ),
        );
        let lines = pipeline(
            device,
            spec("3d lines", wgpu::PrimitiveTopology::LineList, true),
        );
        let overlay = pipeline(
            device,
            PipelineSpec {
                always: true,
                ..spec("3d overlay", wgpu::PrimitiveTopology::LineList, false)
            },
        );
        let storage_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("external storage"),
            entries: &[storage_entry(0), storage_entry(1), storage_entry(2)],
        });
        let external_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d external"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&draw_layout),
                Some(&storage_layout),
            ],
            immediate_size: 0,
        });
        let external_spec = |label, topology, depth| PipelineSpec {
            label,
            layout: &external_layout,
            module: &module,
            vertex: "external_vs",
            fragment: "mesh_fs",
            buffers: &[],
            topology,
            polygon_mode: wgpu::PolygonMode::Fill,
            depth: Some(depth),
            always: false,
        };
        let external_lit = pipeline(
            device,
            external_spec("3d external", wgpu::PrimitiveTopology::TriangleList, true),
        );
        let external_translucent = pipeline(
            device,
            external_spec(
                "3d external translucent",
                wgpu::PrimitiveTopology::TriangleList,
                false,
            ),
        );
        let external_lines = pipeline(
            device,
            external_spec("3d external lines", wgpu::PrimitiveTopology::LineList, true),
        );
        let supports_polygon_line = device
            .features()
            .contains(wgpu::Features::POLYGON_MODE_LINE);
        let external_wireframe = supports_polygon_line.then(|| {
            pipeline(
                device,
                PipelineSpec {
                    polygon_mode: wgpu::PolygonMode::Line,
                    ..external_spec(
                        "3d external wireframe",
                        wgpu::PrimitiveTopology::TriangleList,
                        true,
                    )
                },
            )
        });
        let external_wireframe_translucent = supports_polygon_line.then(|| {
            pipeline(
                device,
                PipelineSpec {
                    polygon_mode: wgpu::PolygonMode::Line,
                    ..external_spec(
                        "3d external wireframe translucent",
                        wgpu::PrimitiveTopology::TriangleList,
                        false,
                    )
                },
            )
        });
        let camera_buffer = uniform_buffer(
            device,
            std::mem::size_of::<Camera3DUniform>() as u64,
            "camera3d",
        );
        let camera_group = bind(device, &camera_layout, &camera_buffer, None);
        let (vertices, _) = helper_lines();
        let helper_buffer = vertex_buffer(gpu_ref, bytes(&vertices), "helpers");
        let zero_normals = vertex_buffer(
            gpu_ref,
            bytes(&vec![[0.0f32; 4]; vertices.len()]),
            "helper normals",
        );
        Self {
            gpu: gpu.clone(),
            lit,
            translucent,
            lines,
            camera_buffer,
            camera_group,
            draw_layout,
            meshes: Vec::new(),
            helpers: (helper_buffer, vertices.len() as u32, zero_normals),
            overlay,
            external_lit,
            external_translucent,
            external_lines,
            external_wireframe,
            external_wireframe_translucent,
            storage_layout,
            storage_groups: Default::default(),
            background: BACKGROUND,
        }
    }

    /// Sets the clear color (sRGB-encoded RGBA) used for the viewport background.
    pub fn set_background(&mut self, rgba: [f32; 4]) {
        if rgba.iter().all(|c| c.is_finite()) {
            self.background = rgba;
        }
    }

    /// Returns the current clear color (sRGB-encoded RGBA).
    pub fn background(&self) -> [f32; 4] {
        self.background
    }

    /// Uploads the scene's meshes (positions widened to `vec4`, normals
    /// computed when missing). Call when the meshes change.
    pub fn set_meshes(&mut self, meshes: &[MeshDescriptor]) {
        let gpu_ref = &self.gpu;
        self.meshes = meshes
            .iter()
            .filter(|mesh| mesh.visible && mesh.positions.len() >= 9)
            .map(|mesh| {
                let normals = mesh
                    .normals
                    .clone()
                    .unwrap_or_else(|| vertex_normals(&mesh.positions, mesh.indices.as_ref()));
                let indices = mesh.indices.as_ref().map(|indices| {
                    let values: Vec<u32> = indices.iter().collect();
                    (
                        vertex_buffer(gpu_ref, bytes(&values), "mesh indices"),
                        values.len() as u32,
                    )
                });
                let edges = mesh.wireframe.then(|| {
                    let triangles: Vec<u32> = mesh
                        .indices
                        .as_ref()
                        .map(|indices| indices.iter().collect())
                        .unwrap_or_else(|| (0..(mesh.positions.len() / 3) as u32).collect());
                    let lines: Vec<u32> = triangles
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .flat_map(|t| [t[0], t[1], t[1], t[2], t[2], t[0]])
                        .collect();
                    (
                        vertex_buffer(gpu_ref, bytes(&lines), "mesh edges"),
                        lines.len() as u32,
                    )
                });
                let mut color = mesh_color(mesh.color.as_ref());
                color[3] = mesh.opacity.unwrap_or(1.0);
                MeshGeometry {
                    entity_id: mesh.entity_id.clone(),
                    positions: vertex_buffer(
                        gpu_ref,
                        bytes(&to_vec4(&mesh.positions)),
                        "mesh positions",
                    ),
                    normals: vertex_buffer(gpu_ref, bytes(&to_vec4(&normals)), "mesh normals"),
                    vertex_count: (mesh.positions.len() / 3) as u32,
                    indices,
                    edges,
                    color,
                    wireframe: mesh.wireframe,
                    alpha_test: mesh.alpha_test.unwrap_or(0.0),
                }
            })
            .collect();
    }

    pub fn render(&self, target: &Target, scene: &MeshScene, frame: &Frame3D) {
        let device = &self.gpu.device;
        let camera = Camera3DUniform {
            view_proj: frame.view_proj.to_cols_array_2d(),
            eye: frame.eye.extend(1.0).to_array(),
        };
        self.gpu
            .queue
            .write_buffer(&self.camera_buffer, 0, bytes(&[camera]));

        struct Draw<'a> {
            uniform: Draw3DUniform,
            positions: &'a wgpu::Buffer,
            normals: &'a wgpu::Buffer,
            range: std::ops::Range<u32>,
            indices: Option<(&'a wgpu::Buffer, wgpu::IndexFormat)>,
            kind: u8,
            /// Set for external meshes, which pull positions from storage.
            storage: Option<wgpu::BindGroup>,
        }
        let unlit = |color: [f32; 4]| Draw3DUniform {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            color: linear(color),
            emissive: [0.0; 4],
            flags: [0.0; 4],
            extra: [0; 4],
            extra2: [0; 4],
        };
        let mut draws: Vec<Draw<'_>> = Vec::new();
        let (_, runs) = helper_lines();
        for (index, (color, range)) in runs.into_iter().enumerate() {
            if (index < 2 && frame.grid) || (index >= 2 && frame.axes) {
                draws.push(Draw {
                    uniform: unlit(color),
                    positions: &self.helpers.0,
                    normals: &self.helpers.2,
                    range,
                    indices: None,
                    kind: 2,
                    storage: None,
                });
            }
        }
        let emissive = linear(hex(0x225588)).map(|c| c * 0.7);
        for mesh in &self.meshes {
            let selected = scene.is_selected(&mesh.entity_id);
            for model in scene
                .world_matrices(&mesh.entity_id)
                .unwrap_or_else(|| vec![Mat4::IDENTITY])
            {
                let uniform = Draw3DUniform {
                    model: model.to_cols_array_2d(),
                    normal_matrix: model.inverse().transpose().to_cols_array_2d(),
                    color: linear(mesh.color),
                    emissive: if selected { emissive } else { [0.0; 4] },
                    // z: alphaTest (cutout, still opaque-sorted).
                    flags: [1.0, 1.0, mesh.alpha_test, 0.0],
                    extra: [0; 4],
                    extra2: [0; 4],
                };
                if mesh.wireframe {
                    if let Some((edges, count)) = &mesh.edges {
                        draws.push(Draw {
                            uniform,
                            positions: &mesh.positions,
                            normals: &mesh.normals,
                            range: 0..*count,
                            indices: Some((edges, wgpu::IndexFormat::Uint32)),
                            kind: 2,
                            storage: None,
                        });
                    }
                    continue;
                }
                let kind = if mesh.color[3] < 1.0 { 1 } else { 0 };
                match &mesh.indices {
                    Some((buffer, count)) => draws.push(Draw {
                        uniform,
                        positions: &mesh.positions,
                        normals: &mesh.normals,
                        range: 0..*count,
                        indices: Some((buffer, wgpu::IndexFormat::Uint32)),
                        kind,
                        storage: None,
                    }),
                    None => draws.push(Draw {
                        uniform,
                        positions: &mesh.positions,
                        normals: &mesh.normals,
                        range: 0..mesh.vertex_count,
                        indices: None,
                        kind,
                        storage: None,
                    }),
                }
            }
        }
        {
            let mut cache = self.storage_groups.borrow_mut();
            cache.retain(|id, _| frame.external.iter().any(|external| external.id == *id));
            let limits = device.limits();
            for external in &frame.external {
                // Bind just the selected ranges, from an aligned base.
                let positions = StorageRange::new(
                    &external.positions,
                    external.offset,
                    external.vertex_count,
                    &limits,
                );
                let normals = match &external.normals {
                    Some((buffer, offset)) => {
                        StorageRange::new(buffer, *offset, external.vertex_count, &limits).map(Some)
                    }
                    None => Some(None),
                };
                let colors = match &external.colors {
                    Some((buffer, offset)) => {
                        StorageRange::new(buffer, *offset, external.vertex_count, &limits).map(Some)
                    }
                    None => Some(None),
                };
                let (Some(positions), Some(normals), Some(colors)) = (positions, normals, colors)
                else {
                    eprintln!(
                        "external mesh {}: its range is empty, outside its buffer or larger than max_storage_buffer_binding_size",
                        external.id
                    );
                    continue;
                };
                let key = (external.generation, positions, normals, colors);
                let group = match cache.get(&external.id) {
                    Some((cached, group)) if *cached == key => group.clone(),
                    _ => {
                        let (normal_buffer, normal_range) = match (&external.normals, normals) {
                            (Some((buffer, _)), Some(range)) => (buffer, range),
                            _ => (&external.positions, positions),
                        };
                        let (color_buffer, color_range) = match (&external.colors, colors) {
                            (Some((buffer, _)), Some(range)) => (buffer, range),
                            _ => (&external.positions, positions),
                        };
                        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("external mesh"),
                            layout: &self.storage_layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: positions.binding(&external.positions),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: normal_range.binding(normal_buffer),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 2,
                                    resource: color_range.binding(color_buffer),
                                },
                            ],
                        });
                        cache.insert(external.id.clone(), (key, group.clone()));
                        group
                    }
                };
                let is_triangles = external.topology != wgpu::PrimitiveTopology::LineList;
                let wireframe_polygon =
                    external.wireframe && is_triangles && self.external_wireframe.is_some();
                let wireframe_barycentric = external.wireframe
                    && is_triangles
                    && self.external_wireframe.is_none()
                    && external.indices.is_none();
                let lit = is_triangles && !wireframe_polygon && !wireframe_barycentric;
                let uniform = Draw3DUniform {
                    model: external.transform.to_cols_array_2d(),
                    normal_matrix: external.transform.inverse().transpose().to_cols_array_2d(),
                    color: linear(external.color),
                    emissive: [0.0; 4],
                    flags: [
                        if lit { 1.0 } else { 0.0 },
                        if normals.is_some() { 1.0 } else { 0.0 },
                        0.0,
                        0.0,
                    ],
                    extra: [
                        positions.first,
                        normals.map_or(0, |r| r.first),
                        u32::from(normals.is_some()),
                        u32::from(external.preview),
                    ],
                    extra2: [
                        colors.map_or(0, |r| r.first),
                        u32::from(colors.is_some()),
                        u32::from(wireframe_barycentric),
                        0,
                    ],
                };
                let translucent = external.color[3] < 1.0;
                let kind = if !is_triangles {
                    2
                } else if wireframe_polygon {
                    if translucent { 5 } else { 4 }
                } else if translucent {
                    1
                } else {
                    0
                };
                let (range, indices) = match &external.indices {
                    Some((buffer, format, count)) => (0..*count, Some((buffer, *format))),
                    None => (0..external.vertex_count, None),
                };
                draws.push(Draw {
                    uniform,
                    positions: &external.positions,
                    normals: &external.positions,
                    range,
                    indices,
                    kind,
                    storage: Some(group),
                });
            }
        }
        // Overlay lines (the gizmo) go last, over everything.
        let overlay_vertices: Vec<[f32; 4]> = frame
            .overlay
            .iter()
            .flat_map(|(_, vertices)| vertices.iter().copied())
            .collect();
        let overlay_buffer = (!overlay_vertices.is_empty())
            .then(|| vertex_buffer(&self.gpu, bytes(&overlay_vertices), "overlay"));
        let overlay_normals = (!overlay_vertices.is_empty()).then(|| {
            vertex_buffer(
                &self.gpu,
                bytes(&vec![[0.0f32; 4]; overlay_vertices.len()]),
                "overlay normals",
            )
        });
        if let (Some(buffer), Some(normals)) = (&overlay_buffer, &overlay_normals) {
            let mut start = 0u32;
            for (color, vertices) in &frame.overlay {
                let end = start + vertices.len() as u32;
                draws.push(Draw {
                    uniform: unlit(*color),
                    positions: buffer,
                    normals,
                    range: start..end,
                    indices: None,
                    kind: 3,
                    storage: None,
                });
                start = end;
            }
        }
        // Opaque, then lines, then translucent surfaces (three.js renders
        // transparent objects last), then the overlay.
        // Translucent surfaces back to front (by distance of their origin).
        let distance = |draw: &Draw<'_>| {
            let origin = Vec3::new(
                draw.uniform.model[3][0],
                draw.uniform.model[3][1],
                draw.uniform.model[3][2],
            );
            -origin.distance(frame.eye)
        };
        draws.sort_by(|a, b| {
            let rank = |kind: u8| match kind {
                0 => 0,
                2 | 4 => 1,
                1 | 5 => 2,
                _ => 3,
            };
            let is_translucent = |kind: u8| kind == 1 || kind == 5;
            rank(a.kind).cmp(&rank(b.kind)).then_with(|| {
                if is_translucent(a.kind) && is_translucent(b.kind) {
                    distance(a).total_cmp(&distance(b))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
        });
        let draw_buffer = uniform_buffer(device, DRAW_STRIDE * draws.len().max(1) as u64, "draw3d");
        for (index, draw) in draws.iter().enumerate() {
            self.gpu.queue.write_buffer(
                &draw_buffer,
                DRAW_STRIDE * index as u64,
                bytes(&[draw.uniform]),
            );
        }
        let draw_group = bind(
            device,
            &self.draw_layout,
            &draw_buffer,
            Some(std::mem::size_of::<Draw3DUniform>() as u64),
        );

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("viewport 3d"),
        });
        {
            let mut pass = target.pass(&mut encoder, true, self.background);
            pass.set_bind_group(0, &self.camera_group, &[]);
            for (index, draw) in draws.iter().enumerate() {
                pass.set_bind_group(1, &draw_group, &[(DRAW_STRIDE * index as u64) as u32]);
                if let Some(storage) = &draw.storage {
                    pass.set_pipeline(match draw.kind {
                        0 => &self.external_lit,
                        1 => &self.external_translucent,
                        4 => self
                            .external_wireframe
                            .as_ref()
                            .unwrap_or(&self.external_lit),
                        5 => self
                            .external_wireframe_translucent
                            .as_ref()
                            .unwrap_or(&self.external_translucent),
                        _ => &self.external_lines,
                    });
                    pass.set_bind_group(2, storage, &[]);
                } else {
                    pass.set_pipeline(match draw.kind {
                        0 => &self.lit,
                        1 => &self.translucent,
                        3 => &self.overlay,
                        _ => &self.lines,
                    });
                    pass.set_vertex_buffer(0, draw.positions.slice(..));
                    pass.set_vertex_buffer(1, draw.normals.slice(..));
                }
                match draw.indices {
                    Some((buffer, format)) => {
                        pass.set_index_buffer(buffer.slice(..), format);
                        pass.draw_indexed(draw.range.clone(), 0, 0..1);
                    }
                    None => pass.draw(draw.range.clone(), 0..1),
                }
            }
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod gpu_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_colours() {
        assert_eq!(css_color("#fff"), Some([1.0, 1.0, 1.0, 1.0]));
        assert_eq!(
            css_color("#263d4c"),
            Some([
                0x26 as f32 / 255.0,
                0x3d as f32 / 255.0,
                0x4c as f32 / 255.0,
                1.0
            ])
        );
        assert_eq!(
            css_color("rgba(255, 0, 0, 0.5)"),
            Some([1.0, 0.0, 0.0, 0.5])
        );
        assert_eq!(css_color("tomato"), None);
    }

    #[test]
    fn vertex_normals_are_area_weighted_and_normalised() {
        // A unit quad in the XY plane, indexed: every normal is +Z.
        let positions = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let normals = vertex_normals(&positions, Some(&MeshIndices::U16(vec![0, 1, 2, 0, 2, 3])));
        for normal in normals.as_chunks::<3>().0 {
            assert!((normal[2] - 1.0).abs() < 1e-6, "{normal:?}");
        }
    }
}
