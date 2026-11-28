//! wgpu renderers for the 2D and 3D viewports.
//!
//! Each viewport renders into its own `Rgba8Unorm` texture (4x MSAA,
//! resolved), which Slint shows through `slint::Image::try_from(wgpu::Texture)`.
//! Colours are written sRGB-encoded and blended in that space, as Chromium's
//! 2D painting and three.js's WebGL output do. Positions are `vec4<f32>` with
//! a 16-byte stride everywhere, so an app's own vertex buffers draw in the
//! same pipelines without a CPU copy ([`ExternalMesh`], [`ExternalPath2D`]).

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::camera3d::OrbitCamera;
use super::math2d::grid_2d;
use super::pick::MeshScene;
use super::triangulate::triangulate_path;
use super::types::{
    ArrangementPoint3D, Camera2D, LineSegment3D, MeshColor, MeshDescriptor, MeshIndices,
    PathDescriptor, PbrMaterial, Point2D, PrintPlacement, TextureImage, ViewportError,
};
use crate::gpu::{GpuContext, wgpu};

/// The format Slint imports and the viewports render to.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// Per-draw uniforms are bound with dynamic offsets at this stride (multiple of 256).
const DRAW_STRIDE: u64 = 512;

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

/// An offscreen-rendered sRGB RGBA8 image read back from the GPU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// Tightly packed row-major RGBA8 pixels (`width * height * 4` bytes).
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    /// Encodes the RGBA8 image as a valid lossless PNG (RFC 2083, stored zlib blocks)
    /// with zero external crate dependencies.
    pub fn encode_png(&self) -> Vec<u8> {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xffff_ffffu32;
            for &byte in data {
                crc ^= u32::from(byte);
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0xedb8_8320 & mask);
                }
            }
            !crc
        }
        fn adler32(data: &[u8]) -> u32 {
            let (mut s1, mut s2) = (1u32, 0u32);
            for &byte in data {
                s1 = (s1 + u32::from(byte)) % 65521;
                s2 = (s2 + s1) % 65521;
            }
            (s2 << 16) | s1
        }
        fn push_chunk(out: &mut Vec<u8>, kind: [u8; 4], payload: &[u8]) {
            out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend_from_slice(&kind);
            out.extend_from_slice(payload);
            let crc = crc32(&out[start..]);
            out.extend_from_slice(&crc.to_be_bytes());
        }

        let row_bytes = (self.width as usize) * 4;
        let mut raw = Vec::with_capacity((row_bytes + 1) * (self.height as usize));
        for y in 0..self.height as usize {
            raw.push(0); // Filter type 0 (None)
            let start = y * row_bytes;
            raw.extend_from_slice(&self.pixels[start..start + row_bytes]);
        }

        // Zlib wrapper (CM=8, CINFO=7, FCHECK=0x01) + RFC 1951 stored blocks.
        let mut zlib = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 16);
        zlib.push(0x78);
        zlib.push(0x01);
        let mut offset = 0;
        while offset < raw.len() || offset == 0 {
            let len = (raw.len() - offset).min(65535);
            let is_final = offset + len >= raw.len();
            zlib.push(u8::from(is_final));
            let len16 = len as u16;
            zlib.extend_from_slice(&len16.to_le_bytes());
            zlib.extend_from_slice(&(!len16).to_le_bytes());
            zlib.extend_from_slice(&raw[offset..offset + len]);
            offset += len;
            if is_final {
                break;
            }
        }
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

        let mut png = Vec::with_capacity(zlib.len() + 64);
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&self.width.to_be_bytes());
        ihdr.extend_from_slice(&self.height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
        push_chunk(&mut png, *b"IHDR", &ihdr);
        push_chunk(&mut png, *b"IDAT", &zlib);
        push_chunk(&mut png, *b"IEND", &[]);
        png
    }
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

    /// Headless offscreen capture: renders `scene` at `camera` into a fresh
    /// `width × height` RGBA8 target and reads the pixels back.
    ///
    /// If `scene.paths` is non-empty, uploads them first; otherwise reuses the
    /// paths previously uploaded via [`Self::set_paths`].
    pub fn render_to_rgba(
        &mut self,
        width: u32,
        height: u32,
        scene: &Scene2D,
        camera: &Camera2D,
        pixel_ratio: f32,
    ) -> RgbaImage {
        if !scene.paths.is_empty() {
            self.set_paths(&scene.paths);
        }
        let target = Target::new(&self.gpu, width, height);
        self.render(&target, scene, camera, pixel_ratio.max(0.1));
        RgbaImage {
            width: target.width,
            height: target.height,
            pixels: target.read_pixels(&self.gpu),
        }
    }
}

// ---- 3D -------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Camera3DUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    viewport: [f32; 4],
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
    pbr_params: [f32; 4],
    sheen: [f32; 4],
    back_face: [f32; 4],
    weave_params: [f32; 4],
    print_xform: [f32; 4],
    print_extra: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<Draw3DUniform>() <= DRAW_STRIDE as usize);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Line3DInstance {
    a: [f32; 4],
    b: [f32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Marker3DInstance {
    pos_radius: [f32; 4],
    normal_hover: [f32; 4],
    color: [f32; 4],
}

fn linear3(rgb: [f32; 3]) -> [f32; 3] {
    [
        srgb_to_linear(rgb[0]),
        srgb_to_linear(rgb[1]),
        srgb_to_linear(rgb[2]),
    ]
}

fn fill_material_uniforms(
    uniform: &mut Draw3DUniform,
    material: &PbrMaterial,
    print: &PrintPlacement,
    has_weave_tex: bool,
    has_print_tex: bool,
) {
    let sheen_lin = linear3(material.sheen_color);
    let weight = material.sheen_weight.clamp(0.0, 1.0);
    let back_lin = linear3(material.back_face_tint);
    let (sin_r, cos_r) = print.rotation.sin_cos();
    uniform.pbr_params = [
        material.roughness.clamp(0.04, 1.0),
        material.metallic.clamp(0.0, 1.0),
        material.anisotropy.clamp(-0.95, 0.95),
        material.anisotropy_rotation,
    ];
    uniform.sheen = [
        sheen_lin[0] * weight,
        sheen_lin[1] * weight,
        sheen_lin[2] * weight,
        material.sheen_roughness.clamp(0.07, 1.0),
    ];
    uniform.back_face = [
        back_lin[0],
        back_lin[1],
        back_lin[2],
        material.back_face_offset.clamp(0.0, 0.05),
    ];
    uniform.weave_params = [
        material.weave_scale.max(0.01),
        material.weave_strength.clamp(0.0, 1.0),
        if has_weave_tex { 1.0 } else { 0.0 },
        if has_print_tex { 1.0 } else { 0.0 },
    ];
    uniform.print_xform = [
        print.scale[0],
        print.scale[1],
        print.offset[0],
        print.offset[1],
    ];
    uniform.print_extra = [cos_r, sin_r, print.half_drop, print.opacity.clamp(0.0, 1.0)];
}

/// Source pixels or GPU texture handle for a material texture map.
#[derive(Clone, Debug)]
pub enum TextureSource {
    /// CPU RGBA8 pixels uploaded and cached on first use.
    Image(Arc<TextureImage>),
    /// App-owned `Rgba8Unorm` GPU texture bound without CPU copies.
    Gpu(wgpu::Texture),
}

/// A material texture (weave micro-normal/roughness or print base-color)
/// attached to an [`ExternalMesh`].
#[derive(Clone, Debug)]
pub struct MaterialTexture {
    /// Cache key identifying this texture's contents.
    pub id: u64,
    pub source: TextureSource,
}

fn hash_image(image: &TextureImage) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mix = |h: &mut u64, byte: u8| {
        *h ^= u64::from(byte);
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for b in image.width.to_le_bytes() {
        mix(&mut hash, b);
    }
    for b in image.height.to_le_bytes() {
        mix(&mut hash, b);
    }
    for &b in &image.rgba {
        mix(&mut hash, b);
    }
    // Reserve 0 for the renderer's built-in default 1x1 texture.
    hash.max(1)
}

impl MaterialTexture {
    /// Wraps a CPU [`TextureImage`] with an automatic content-hashed cache key.
    pub fn from_image(image: TextureImage) -> Self {
        let id = hash_image(&image);
        Self {
            id,
            source: TextureSource::Image(Arc::new(image)),
        }
    }

    /// Wraps an app-owned `wgpu::Texture` (`Rgba8Unorm` with `TEXTURE_BINDING`)
    /// under a caller-chosen non-zero cache `id`.
    pub fn from_wgpu(id: u64, texture: wgpu::Texture) -> Self {
        Self {
            id: id.max(1),
            source: TextureSource::Gpu(texture),
        }
    }
}

fn downsample_rgba8(
    src: &[u8],
    width: u32,
    height: u32,
    is_normal_map: bool,
) -> (u32, u32, Vec<u8>) {
    let next_w = (width / 2).max(1);
    let next_h = (height / 2).max(1);
    let mut dst = Vec::with_capacity((next_w * next_h * 4) as usize);
    for y in 0..next_h {
        let sy0 = (y * 2).min(height - 1);
        let sy1 = (sy0 + 1).min(height - 1);
        for x in 0..next_w {
            let sx0 = (x * 2).min(width - 1);
            let sx1 = (sx0 + 1).min(width - 1);
            let samples = [(sx0, sy0), (sx1, sy0), (sx0, sy1), (sx1, sy1)];
            if is_normal_map {
                let mut sum_n = Vec3::ZERO;
                let mut sum_a = 0.0f32;
                for (sx, sy) in samples {
                    let i = ((sy * width + sx) * 4) as usize;
                    let nx = f32::from(src[i]) / 255.0 * 2.0 - 1.0;
                    let ny = f32::from(src[i + 1]) / 255.0 * 2.0 - 1.0;
                    let nz = f32::from(src[i + 2]) / 255.0 * 2.0 - 1.0;
                    sum_n += Vec3::new(nx, ny, nz);
                    sum_a += f32::from(src[i + 3]);
                }
                // Average without re-amplifying sub-pixel slope so far mips converge smoothly to flat (0,0,1).
                let avg = sum_n * 0.25;
                let n = if avg.length_squared() > 1e-6 {
                    avg.normalize()
                } else {
                    Vec3::Z
                };
                // Toksvig-like softening: attenuate xy proportionally to vector shortening.
                let retain = avg.length().clamp(0.0, 1.0);
                let soft = Vec3::new(n.x * retain, n.y * retain, n.z).normalize();
                let to_u8 = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                dst.push(to_u8(soft.x));
                dst.push(to_u8(soft.y));
                dst.push(to_u8(soft.z));
                dst.push((sum_a * 0.25).round().clamp(0.0, 255.0) as u8);
            } else {
                let mut sum = [0u32; 4];
                for (sx, sy) in samples {
                    let i = ((sy * width + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u32::from(src[i + c]);
                    }
                }
                for s in sum {
                    dst.push(((s + 2) / 4) as u8);
                }
            }
        }
    }
    (next_w, next_h, dst)
}

fn upload_rgba8_texture(
    gpu: &GpuContext,
    image: &TextureImage,
    is_normal_map: bool,
    label: &str,
) -> wgpu::TextureView {
    let width = image.width.max(1);
    let height = image.height.max(1);
    let mip_level_count = (width.max(height) as f32).log2().floor() as u32 + 1;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut cur_w = width;
    let mut cur_h = height;
    let mut cur_data = image.rgba.clone();
    for level in 0..mip_level_count {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &cur_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(cur_w * 4),
                rows_per_image: Some(cur_h),
            },
            wgpu::Extent3d {
                width: cur_w,
                height: cur_h,
                depth_or_array_layers: 1,
            },
        );
        if level + 1 < mip_level_count {
            let (nw, nh, next) = downsample_rgba8(&cur_data, cur_w, cur_h, is_normal_map);
            cur_w = nw;
            cur_h = nh;
            cur_data = next;
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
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
    /// Optional per-vertex UV coordinates (`vec2<f32>`, 8-byte stride) from a
    /// read-only storage buffer at a byte offset (multiple of 8).
    pub uvs: Option<(wgpu::Buffer, u64)>,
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
    /// Tactile PBR fabric/surface shading parameters.
    pub material: PbrMaterial,
    /// Optional tileable weave micro-normal (`RGB`) + roughness (`A`) map.
    pub weave_texture: Option<MaterialTexture>,
    /// Optional sRGB RGBA8 base-color print artwork texture.
    pub print_texture: Option<MaterialTexture>,
    /// UV tiling, rotation, half-drop stagger, and opacity for `print_texture`.
    pub print_placement: PrintPlacement,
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
            uvs: None,
            indices: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            color: hex(0x9daec1),
            transform: Mat4::IDENTITY,
            preview: false,
            wireframe: false,
            material: PbrMaterial::default(),
            weave_texture: None,
            print_texture: None,
            print_placement: PrintPlacement::default(),
        }
    }

    /// Attaches per-vertex sRGB-encoded RGBA colors (`vec4<f32>`, 16-byte
    /// stride) from a read-only storage buffer at byte `offset`.
    pub fn with_colors(mut self, buffer: wgpu::Buffer, offset: u64) -> Self {
        self.colors = Some((buffer, offset));
        self
    }

    /// Attaches per-vertex UV coordinates (`vec2<f32>`, 8-byte stride) from a
    /// read-only storage buffer at byte `offset`.
    pub fn with_uvs(mut self, buffer: wgpu::Buffer, offset: u64) -> Self {
        self.uvs = Some((buffer, offset));
        self
    }

    /// Sets tactile PBR shading parameters (sheen, anisotropy, roughness/metallic,
    /// inner-face tint/offset, weave parameters).
    pub fn with_material(mut self, material: PbrMaterial) -> Self {
        self.material = material;
        self
    }

    /// Attaches a tileable weave micro-normal (`RGB`) + roughness (`A`) texture.
    pub fn with_weave_texture(mut self, texture: MaterialTexture) -> Self {
        self.weave_texture = Some(texture);
        self
    }

    /// Attaches a base-color print texture with its [`PrintPlacement`] transform.
    pub fn with_print(mut self, texture: MaterialTexture, placement: PrintPlacement) -> Self {
        self.print_texture = Some(texture);
        self.print_placement = placement;
        self
    }

    /// Enables or disables wireframe rendering for triangle meshes.
    pub fn with_wireframe(mut self, wireframe: bool) -> Self {
        self.wireframe = wireframe;
        self
    }

    /// Creates a `Uint32` index buffer with `INDEX | STORAGE | COPY_DST` usage so
    /// [`Renderer3D`] can compute smooth interpolated vertex normals on the GPU
    /// automatically whenever `normals` is `None`.
    pub fn create_index_buffer_u32(gpu: &GpuContext, indices: &[u32]) -> wgpu::Buffer {
        let raw = bytes(indices);
        let size = (raw.len() as u64).max(16).next_multiple_of(4);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("external indices u32"),
            size,
            usage: wgpu::BufferUsages::INDEX
                | wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut padded = raw.to_vec();
        padded.resize(size as usize, 0);
        gpu.queue.write_buffer(&buffer, 0, &padded);
        buffer
    }

    /// Creates a `Uint16` index buffer with `INDEX | STORAGE | COPY_DST` usage so
    /// [`Renderer3D`] can compute smooth interpolated vertex normals on the GPU
    /// automatically whenever `normals` is `None`.
    pub fn create_index_buffer_u16(gpu: &GpuContext, indices: &[u16]) -> wgpu::Buffer {
        let raw = bytes(indices);
        let size = (raw.len() as u64).max(16).next_multiple_of(4);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("external indices u16"),
            size,
            usage: wgpu::BufferUsages::INDEX
                | wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut padded = raw.to_vec();
        padded.resize(size as usize, 0);
        gpu.queue.write_buffer(&buffer, 0, &padded);
        buffer
    }

    /// Uploads `indices` with `INDEX | STORAGE | COPY_DST` usage and attaches
    /// them to this mesh for smooth GPU vertex-normal computation.
    pub fn with_indices_u32(mut self, gpu: &GpuContext, indices: &[u32]) -> Self {
        let buffer = Self::create_index_buffer_u32(gpu, indices);
        self.indices = Some((buffer, wgpu::IndexFormat::Uint32, indices.len() as u32));
        self
    }

    /// Uploads `Uint16` `indices` with `INDEX | STORAGE | COPY_DST` usage and
    /// attaches them to this mesh for smooth GPU vertex-normal computation.
    pub fn with_indices_u16(mut self, gpu: &GpuContext, indices: &[u16]) -> Self {
        let buffer = Self::create_index_buffer_u16(gpu, indices);
        self.indices = Some((buffer, wgpu::IndexFormat::Uint16, indices.len() as u32));
        self
    }
}

/// The bound part of an external vertex buffer: `size` bytes from `base`
/// (aligned to `min_storage_buffer_offset_alignment`), with the first element
/// `first` elements in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StorageRange {
    base: u64,
    size: u64,
    first: u32,
}

/// A cached external bind group is reused while these match:
/// `(generation, positions, normals, colors, uvs, auto_normal_gen)`.
type StorageKey = (
    u64,
    StorageRange,
    Option<StorageRange>,
    Option<StorageRange>,
    Option<StorageRange>,
    u64,
);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SmoothNormalParams {
    pos_first: u32,
    vertex_count: u32,
    tri_count: u32,
    index_mode: u32,
}

struct SmoothNormalScratch {
    vertex_count: u32,
    generation: u64,
    accum_buf: wgpu::Buffer,
    normal_buf: wgpu::Buffer,
    params_buf: wgpu::Buffer,
    index_copy: Option<(u64, wgpu::Buffer)>,
}

struct SmoothNormalPass {
    layout: wgpu::BindGroupLayout,
    zero_pipe: wgpu::ComputePipeline,
    accum_pipe: wgpu::ComputePipeline,
    finalize_pipe: wgpu::ComputePipeline,
    next_gen: std::cell::Cell<u64>,
    scratch: std::cell::RefCell<HashMap<String, SmoothNormalScratch>>,
}

impl SmoothNormalPass {
    fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("smooth normals compute"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("normals_compute.wgsl"))),
        });
        let storage_entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("smooth normals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage_entry(1, true),
                storage_entry(2, true),
                storage_entry(3, false),
                storage_entry(4, false),
            ],
        });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("smooth normals"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |label, entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pipe_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            layout,
            zero_pipe: make("zero normal accum", "zero_accum"),
            accum_pipe: make("accumulate face normals", "accumulate_faces"),
            finalize_pipe: make("finalize smooth normals", "finalize_normals"),
            next_gen: std::cell::Cell::new(1),
            scratch: Default::default(),
        }
    }

    fn ensure_scratch<'a>(
        &self,
        device: &wgpu::Device,
        cache: &'a mut HashMap<String, SmoothNormalScratch>,
        id: &str,
        vertex_count: u32,
    ) -> &'a mut SmoothNormalScratch {
        let needs_alloc = cache.get(id).is_none_or(|s| s.vertex_count < vertex_count);
        if needs_alloc {
            let vcount = vertex_count.max(1);
            let generation = self.next_gen.get();
            self.next_gen.set(generation.wrapping_add(1).max(1));
            let accum_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("smooth normal accum"),
                size: u64::from(vcount) * 12,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            let normal_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("smooth normal output"),
                size: u64::from(vcount) * 16,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            let params_buf = uniform_buffer(
                device,
                std::mem::size_of::<SmoothNormalParams>() as u64,
                "smooth normal params",
            );
            cache.insert(
                id.to_owned(),
                SmoothNormalScratch {
                    vertex_count: vcount,
                    generation,
                    accum_buf,
                    normal_buf,
                    params_buf,
                    index_copy: None,
                },
            );
        }
        cache.get_mut(id).expect("scratch allocated")
    }
}

impl StorageRange {
    fn new(
        buffer: &wgpu::Buffer,
        offset: u64,
        vertex_count: u32,
        stride: u64,
        limits: &wgpu::Limits,
    ) -> Option<Self> {
        let align = u64::from(limits.min_storage_buffer_offset_alignment.max(1));
        let base = offset / align * align;
        let end = offset
            .checked_add(u64::from(vertex_count) * stride)?
            .min(buffer.size());
        let size = end
            .checked_sub(base)
            .filter(|size| *size > 0 && size % 4 == 0)?;
        let fits = vertex_count > 0
            && offset < buffer.size()
            && (offset - base).is_multiple_of(stride)
            && size <= limits.max_storage_buffer_binding_size;
        fits.then_some(Self {
            base,
            size,
            first: ((offset - base) / stride) as u32,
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
    uvs: wgpu::Buffer,
    has_uvs: bool,
    vertex_count: u32,
    indices: Option<(wgpu::Buffer, u32)>,
    edges: Option<(wgpu::Buffer, u32)>,
    color: [f32; 4],
    wireframe: bool,
    alpha_test: f32,
    material: PbrMaterial,
    print: PrintPlacement,
    has_weave_tex: bool,
    has_print_tex: bool,
    material_group: Option<wgpu::BindGroup>,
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

/// Draws Viewport3D: tactile PBR garment and avatar meshes, studio lighting,
/// soft ground contact shadows, selection highlights, helpers, external GPU
/// meshes, 3D sewing lines, and interactive arrangement markers.
pub struct Renderer3D {
    gpu: GpuContext,
    lit: wgpu::RenderPipeline,
    translucent: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    line3d: wgpu::RenderPipeline,
    marker3d: wgpu::RenderPipeline,
    shadow3d: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    draw_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    material_sampler: wgpu::Sampler,
    default_weave_view: wgpu::TextureView,
    default_print_view: wgpu::TextureView,
    default_material_group: wgpu::BindGroup,
    texture_cache: std::cell::RefCell<HashMap<u64, wgpu::TextureView>>,
    material_groups: std::cell::RefCell<HashMap<(u64, u64), wgpu::BindGroup>>,
    meshes: Vec<MeshGeometry>,
    helpers: (wgpu::Buffer, u32, wgpu::Buffer, wgpu::Buffer),
    overlay: wgpu::RenderPipeline,
    external_lit: wgpu::RenderPipeline,
    external_translucent: wgpu::RenderPipeline,
    external_lines: wgpu::RenderPipeline,
    external_wireframe: Option<wgpu::RenderPipeline>,
    external_wireframe_translucent: Option<wgpu::RenderPipeline>,
    storage_layout: wgpu::BindGroupLayout,
    /// Storage bind groups by external mesh id, with their generation.
    storage_groups: std::cell::RefCell<HashMap<String, (StorageKey, wgpu::BindGroup)>>,
    smooth_normals: SmoothNormalPass,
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
    /// Batched depth-tested 3D line segments (sewing threads, topstitching, pin tethers).
    pub lines: Vec<LineSegment3D>,
    /// Interactive 3D arrangement marker dots rendered as glossy camera-facing discs.
    pub markers: Vec<ArrangementPoint3D>,
    /// ID of the currently hovered arrangement marker (receives highlight ring).
    pub hovered_marker: Option<String>,
    /// Renders a soft contact-shadow grounding disc on the studio floor (`y = 0`).
    pub ground_shadow: bool,
}

fn create_material_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    weave: &wgpu::TextureView,
    print: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("3d material"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(weave),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(print),
            },
        ],
    })
}

impl Renderer3D {
    pub fn new(gpu: &GpuContext) -> Self {
        let device = &gpu.device;
        let gpu_ref = gpu;
        let module = shader(device);
        let camera_layout = uniform_layout(device, false, "camera3d");
        let draw_layout = uniform_layout(device, true, "draw3d");
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d material"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let material_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("3d material sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let default_weave_view = upload_rgba8_texture(
            gpu_ref,
            &TextureImage {
                width: 1,
                height: 1,
                rgba: vec![128, 128, 255, 128],
            },
            true,
            "default weave",
        );
        let default_print_view = upload_rgba8_texture(
            gpu_ref,
            &TextureImage {
                width: 1,
                height: 1,
                rgba: vec![255, 255, 255, 255],
            },
            false,
            "default print",
        );
        let default_material_group = create_material_bind_group(
            device,
            &material_layout,
            &material_sampler,
            &default_weave_view,
            &default_print_view,
        );

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&draw_layout),
                Some(&material_layout),
            ],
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
        let uv_layout = wgpu::VertexBufferLayout {
            array_stride: 8,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 0,
                shader_location: 2,
            }],
        };
        let buffers = [Some(POSITION_LAYOUT), Some(normal_layout), Some(uv_layout)];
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

        let camera_only_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d camera only"),
            bind_group_layouts: &[Some(&camera_layout)],
            immediate_size: 0,
        });
        let line3d_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Line3DInstance>() as u64,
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
        })];
        let line3d = pipeline(
            device,
            PipelineSpec {
                label: "3d batched lines",
                layout: &camera_only_layout,
                module: &module,
                vertex: "line3d_vs",
                fragment: "line3d_fs",
                buffers: &line3d_buffers,
                topology: wgpu::PrimitiveTopology::TriangleList,
                polygon_mode: wgpu::PolygonMode::Fill,
                depth: Some(false),
                always: false,
            },
        );
        let marker3d_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Marker3DInstance>() as u64,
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
        })];
        let marker3d = pipeline(
            device,
            PipelineSpec {
                label: "3d arrangement markers",
                layout: &camera_only_layout,
                module: &module,
                vertex: "marker3d_vs",
                fragment: "marker3d_fs",
                buffers: &marker3d_buffers,
                topology: wgpu::PrimitiveTopology::TriangleList,
                polygon_mode: wgpu::PolygonMode::Fill,
                depth: Some(false),
                always: false,
            },
        );
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d shadow"),
            bind_group_layouts: &[Some(&camera_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let shadow3d = pipeline(
            device,
            PipelineSpec {
                label: "3d contact shadow",
                layout: &shadow_layout,
                module: &module,
                vertex: "shadow3d_vs",
                fragment: "shadow3d_fs",
                buffers: &[],
                topology: wgpu::PrimitiveTopology::TriangleList,
                polygon_mode: wgpu::PolygonMode::Fill,
                depth: Some(false),
                always: false,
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
            entries: &[
                storage_entry(0),
                storage_entry(1),
                storage_entry(2),
                storage_entry(3),
            ],
        });
        let external_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d external"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&draw_layout),
                Some(&material_layout),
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
        let zero_uvs = vertex_buffer(
            gpu_ref,
            bytes(&vec![[0.0f32; 2]; vertices.len()]),
            "helper uvs",
        );
        Self {
            gpu: gpu.clone(),
            lit,
            translucent,
            lines,
            line3d,
            marker3d,
            shadow3d,
            camera_buffer,
            camera_group,
            draw_layout,
            material_layout,
            material_sampler,
            default_weave_view,
            default_print_view,
            default_material_group,
            texture_cache: Default::default(),
            material_groups: Default::default(),
            meshes: Vec::new(),
            helpers: (helper_buffer, vertices.len() as u32, zero_normals, zero_uvs),
            overlay,
            external_lit,
            external_translucent,
            external_lines,
            external_wireframe,
            external_wireframe_translucent,
            storage_layout,
            storage_groups: Default::default(),
            smooth_normals: SmoothNormalPass::new(device),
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

    fn resolve_external_material_group(
        &self,
        weave: Option<&MaterialTexture>,
        print: Option<&MaterialTexture>,
    ) -> wgpu::BindGroup {
        let weave_id = weave.map_or(0, |t| t.id);
        let print_id = print.map_or(0, |t| t.id);
        if weave_id == 0 && print_id == 0 {
            return self.default_material_group.clone();
        }
        let mut groups = self.material_groups.borrow_mut();
        if let Some(group) = groups.get(&(weave_id, print_id)) {
            return group.clone();
        }
        let mut textures = self.texture_cache.borrow_mut();
        let ensure = |tex: Option<&MaterialTexture>,
                      default: &wgpu::TextureView,
                      is_normal_map: bool,
                      label: &str,
                      cache: &mut HashMap<u64, wgpu::TextureView>|
         -> wgpu::TextureView {
            let Some(tex) = tex else {
                return default.clone();
            };
            cache
                .entry(tex.id)
                .or_insert_with(|| match &tex.source {
                    TextureSource::Image(img) => {
                        upload_rgba8_texture(&self.gpu, img, is_normal_map, label)
                    }
                    TextureSource::Gpu(gpu_tex) => {
                        gpu_tex.create_view(&wgpu::TextureViewDescriptor::default())
                    }
                })
                .clone()
        };
        let weave_view = ensure(
            weave,
            &self.default_weave_view,
            true,
            "external weave",
            &mut textures,
        );
        let print_view = ensure(
            print,
            &self.default_print_view,
            false,
            "external print",
            &mut textures,
        );
        let group = create_material_bind_group(
            &self.gpu.device,
            &self.material_layout,
            &self.material_sampler,
            &weave_view,
            &print_view,
        );
        groups.insert((weave_id, print_id), group.clone());
        group
    }

    /// Uploads the scene's meshes (positions widened to `vec4`, normals
    /// computed when missing, optional UVs and weave/print textures). Call when the meshes change.
    pub fn set_meshes(&mut self, meshes: &[MeshDescriptor]) {
        let gpu_ref = &self.gpu;
        self.meshes = meshes
            .iter()
            .filter(|mesh| mesh.visible && mesh.positions.len() >= 9)
            .map(|mesh| {
                let vertex_count = (mesh.positions.len() / 3) as u32;
                let normals = mesh
                    .normals
                    .clone()
                    .unwrap_or_else(|| vertex_normals(&mesh.positions, mesh.indices.as_ref()));
                let (uv_data, has_uvs) = match &mesh.uvs {
                    Some(uvs) if uvs.len() == vertex_count as usize * 2 => {
                        (uvs.as_chunks::<2>().0.to_vec(), true)
                    }
                    _ => (vec![[0.0f32; 2]; vertex_count as usize], false),
                };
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
                        .unwrap_or_else(|| (0..vertex_count).collect());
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
                let weave_img = mesh
                    .weave_texture
                    .as_ref()
                    .filter(|img| !img.rgba.is_empty() && img.width > 0 && img.height > 0);
                let print_img = mesh
                    .print
                    .as_ref()
                    .and_then(|p| p.image.as_ref())
                    .filter(|img| !img.rgba.is_empty() && img.width > 0 && img.height > 0);
                let has_weave_tex = weave_img.is_some();
                let has_print_tex = print_img.is_some();
                let material_group = if has_weave_tex || has_print_tex {
                    let weave_view = weave_img
                        .map(|img| upload_rgba8_texture(gpu_ref, img, true, "mesh weave"))
                        .unwrap_or_else(|| self.default_weave_view.clone());
                    let print_view = print_img
                        .map(|img| upload_rgba8_texture(gpu_ref, img, false, "mesh print"))
                        .unwrap_or_else(|| self.default_print_view.clone());
                    Some(create_material_bind_group(
                        &gpu_ref.device,
                        &self.material_layout,
                        &self.material_sampler,
                        &weave_view,
                        &print_view,
                    ))
                } else {
                    None
                };
                MeshGeometry {
                    entity_id: mesh.entity_id.clone(),
                    positions: vertex_buffer(
                        gpu_ref,
                        bytes(&to_vec4(&mesh.positions)),
                        "mesh positions",
                    ),
                    normals: vertex_buffer(gpu_ref, bytes(&to_vec4(&normals)), "mesh normals"),
                    uvs: vertex_buffer(gpu_ref, bytes(&uv_data), "mesh uvs"),
                    has_uvs,
                    vertex_count,
                    indices,
                    edges,
                    color,
                    wireframe: mesh.wireframe,
                    alpha_test: mesh.alpha_test.unwrap_or(0.0),
                    material: mesh.material.unwrap_or_default(),
                    print: mesh.print.clone().unwrap_or_default(),
                    has_weave_tex,
                    has_print_tex,
                    material_group,
                }
            })
            .collect();
    }

    pub fn render(&self, target: &Target, scene: &MeshScene, frame: &Frame3D) {
        let device = &self.gpu.device;
        let w = (target.width as f32).max(1.0);
        let h = (target.height as f32).max(1.0);
        let camera = Camera3DUniform {
            view_proj: frame.view_proj.to_cols_array_2d(),
            eye: frame.eye.extend(1.0).to_array(),
            viewport: [w, h, 1.0 / w, 1.0 / h],
        };
        self.gpu
            .queue
            .write_buffer(&self.camera_buffer, 0, bytes(&[camera]));

        struct Draw<'a> {
            uniform: Draw3DUniform,
            positions: &'a wgpu::Buffer,
            normals: &'a wgpu::Buffer,
            uvs: &'a wgpu::Buffer,
            range: std::ops::Range<u32>,
            indices: Option<(&'a wgpu::Buffer, wgpu::IndexFormat)>,
            kind: u8,
            /// Material bind group (`@group(2)`).
            material: wgpu::BindGroup,
            /// Set for external meshes (`@group(3)`), which pull vertex streams from storage.
            storage: Option<wgpu::BindGroup>,
        }
        let unlit = |color: [f32; 4]| {
            let mut u = Draw3DUniform {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                normal_matrix: Mat4::IDENTITY.to_cols_array_2d(),
                color: linear(color),
                emissive: [0.0; 4],
                flags: [0.0; 4],
                extra: [0; 4],
                extra2: [0; 4],
                pbr_params: [0.0; 4],
                sheen: [0.0; 4],
                back_face: [1.0, 1.0, 1.0, 0.0],
                weave_params: [1.0, 0.0, 0.0, 0.0],
                print_xform: [1.0, 1.0, 0.0, 0.0],
                print_extra: [1.0, 0.0, 0.0, 0.0],
            };
            fill_material_uniforms(
                &mut u,
                &PbrMaterial::default(),
                &PrintPlacement::default(),
                false,
                false,
            );
            u
        };
        let mut draws: Vec<Draw<'_>> = Vec::new();
        let (_, runs) = helper_lines();
        for (index, (color, range)) in runs.into_iter().enumerate() {
            if (index < 2 && frame.grid) || (index >= 2 && frame.axes) {
                draws.push(Draw {
                    uniform: unlit(color),
                    positions: &self.helpers.0,
                    normals: &self.helpers.2,
                    uvs: &self.helpers.3,
                    range,
                    indices: None,
                    kind: 2,
                    material: self.default_material_group.clone(),
                    storage: None,
                });
            }
        }
        let emissive = linear(hex(0x225588)).map(|c| c * 0.7);
        for mesh in &self.meshes {
            let selected = scene.is_selected(&mesh.entity_id);
            let material_group = mesh
                .material_group
                .clone()
                .unwrap_or_else(|| self.default_material_group.clone());
            for model in scene
                .world_matrices(&mesh.entity_id)
                .unwrap_or_else(|| vec![Mat4::IDENTITY])
            {
                let mut uniform = Draw3DUniform {
                    model: model.to_cols_array_2d(),
                    normal_matrix: model.inverse().transpose().to_cols_array_2d(),
                    color: linear(mesh.color),
                    emissive: if selected { emissive } else { [0.0; 4] },
                    // z: alphaTest (cutout, still opaque-sorted), w: has_uvs.
                    flags: [
                        1.0,
                        1.0,
                        mesh.alpha_test,
                        if mesh.has_uvs { 1.0 } else { 0.0 },
                    ],
                    extra: [0; 4],
                    extra2: [0; 4],
                    pbr_params: [0.0; 4],
                    sheen: [0.0; 4],
                    back_face: [1.0, 1.0, 1.0, 0.0],
                    weave_params: [1.0, 0.0, 0.0, 0.0],
                    print_xform: [1.0, 1.0, 0.0, 0.0],
                    print_extra: [1.0, 0.0, 0.0, 1.0],
                };
                fill_material_uniforms(
                    &mut uniform,
                    &mesh.material,
                    &mesh.print,
                    mesh.has_weave_tex,
                    mesh.has_print_tex,
                );
                if mesh.wireframe {
                    if let Some((edges, count)) = &mesh.edges {
                        draws.push(Draw {
                            uniform,
                            positions: &mesh.positions,
                            normals: &mesh.normals,
                            uvs: &mesh.uvs,
                            range: 0..*count,
                            indices: Some((edges, wgpu::IndexFormat::Uint32)),
                            kind: 2,
                            material: material_group.clone(),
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
                        uvs: &mesh.uvs,
                        range: 0..*count,
                        indices: Some((buffer, wgpu::IndexFormat::Uint32)),
                        kind,
                        material: material_group.clone(),
                        storage: None,
                    }),
                    None => draws.push(Draw {
                        uniform,
                        positions: &mesh.positions,
                        normals: &mesh.normals,
                        uvs: &mesh.uvs,
                        range: 0..mesh.vertex_count,
                        indices: None,
                        kind,
                        material: material_group.clone(),
                        storage: None,
                    }),
                }
            }
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("viewport 3d"),
        });
        {
            let mut cache = self.storage_groups.borrow_mut();
            let mut smooth_cache = self.smooth_normals.scratch.borrow_mut();
            cache.retain(|id, _| frame.external.iter().any(|external| external.id == *id));
            smooth_cache.retain(|id, _| frame.external.iter().any(|external| external.id == *id));
            let limits = device.limits();
            for external in &frame.external {
                // Bind just the selected ranges, from an aligned base.
                let positions = StorageRange::new(
                    &external.positions,
                    external.offset,
                    external.vertex_count,
                    16,
                    &limits,
                );
                let explicit_normals = match &external.normals {
                    Some((buffer, offset)) => {
                        StorageRange::new(buffer, *offset, external.vertex_count, 16, &limits)
                            .map(Some)
                    }
                    None => Some(None),
                };
                let colors = match &external.colors {
                    Some((buffer, offset)) => {
                        StorageRange::new(buffer, *offset, external.vertex_count, 16, &limits)
                            .map(Some)
                    }
                    None => Some(None),
                };
                let uvs = match &external.uvs {
                    Some((buffer, offset)) => {
                        StorageRange::new(buffer, *offset, external.vertex_count, 8, &limits)
                            .map(Some)
                    }
                    None => Some(None),
                };
                let (Some(positions), Some(explicit_normals), Some(colors), Some(uvs)) =
                    (positions, explicit_normals, colors, uvs)
                else {
                    eprintln!(
                        "external mesh {}: its range is empty, outside its buffer or larger than max_storage_buffer_binding_size",
                        external.id
                    );
                    continue;
                };

                // When an indexed TriangleList ExternalMesh supplies no explicit
                // normals, compute smooth angle-weighted vertex normals on the
                // GPU right before the render pass (eliminating flat-faceted dpdx/dpdy).
                let is_triangles = external.topology != wgpu::PrimitiveTopology::LineList;
                let mut auto_normal: Option<(u64, wgpu::Buffer, StorageRange)> = None;
                if explicit_normals.is_none()
                    && is_triangles
                    && !external.wireframe
                    && let Some((idx_buf, idx_fmt, idx_count)) = &external.indices
                    && *idx_count >= 3
                {
                    let tri_count = *idx_count / 3;
                    let elem_bytes = match idx_fmt {
                        wgpu::IndexFormat::Uint16 => 2u64,
                        wgpu::IndexFormat::Uint32 => 4u64,
                    };
                    let idx_bytes = (u64::from(*idx_count) * elem_bytes)
                        .next_multiple_of(4)
                        .min(idx_buf.size());
                    let usage = idx_buf.usage();
                    let can_read = usage.contains(wgpu::BufferUsages::STORAGE)
                        || usage.contains(wgpu::BufferUsages::COPY_SRC);
                    if can_read
                        && idx_bytes >= 4
                        && idx_bytes <= limits.max_storage_buffer_binding_size
                    {
                        let scratch = self.smooth_normals.ensure_scratch(
                            device,
                            &mut smooth_cache,
                            &external.id,
                            external.vertex_count,
                        );
                        let storage_idx_buf = if usage.contains(wgpu::BufferUsages::STORAGE) {
                            idx_buf.clone()
                        } else {
                            let need_copy_buf = scratch
                                .index_copy
                                .as_ref()
                                .is_none_or(|(sz, _)| *sz < idx_bytes);
                            if need_copy_buf {
                                let copy_buf = device.create_buffer(&wgpu::BufferDescriptor {
                                    label: Some("smooth normal index mirror"),
                                    size: idx_bytes.max(16),
                                    usage: wgpu::BufferUsages::STORAGE
                                        | wgpu::BufferUsages::COPY_DST,
                                    mapped_at_creation: false,
                                });
                                scratch.index_copy = Some((idx_bytes.max(16), copy_buf));
                            }
                            let copy_buf =
                                scratch.index_copy.as_ref().expect("index mirror").1.clone();
                            encoder.copy_buffer_to_buffer(idx_buf, 0, &copy_buf, 0, idx_bytes);
                            copy_buf
                        };
                        let params = SmoothNormalParams {
                            pos_first: positions.first,
                            vertex_count: external.vertex_count,
                            tri_count,
                            index_mode: match idx_fmt {
                                wgpu::IndexFormat::Uint32 => 0,
                                wgpu::IndexFormat::Uint16 => 1,
                            },
                        };
                        self.gpu
                            .queue
                            .write_buffer(&scratch.params_buf, 0, bytes(&[params]));
                        let compute_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("smooth normal compute"),
                            layout: &self.smooth_normals.layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: scratch.params_buf.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: positions.binding(&external.positions),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 2,
                                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                        buffer: &storage_idx_buf,
                                        offset: 0,
                                        size: std::num::NonZeroU64::new(idx_bytes),
                                    }),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 3,
                                    resource: scratch.accum_buf.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 4,
                                    resource: scratch.normal_buf.as_entire_binding(),
                                },
                            ],
                        });
                        {
                            let mut cpass =
                                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                                    label: Some("smooth external normals"),
                                    timestamp_writes: None,
                                });
                            cpass.set_bind_group(0, &compute_group, &[]);
                            let v_groups = external.vertex_count.div_ceil(64);
                            let t_groups = tri_count.div_ceil(64);
                            cpass.set_pipeline(&self.smooth_normals.zero_pipe);
                            cpass.dispatch_workgroups(v_groups, 1, 1);
                            cpass.set_pipeline(&self.smooth_normals.accum_pipe);
                            cpass.dispatch_workgroups(t_groups, 1, 1);
                            cpass.set_pipeline(&self.smooth_normals.finalize_pipe);
                            cpass.dispatch_workgroups(v_groups, 1, 1);
                        }
                        if let Some(range) = StorageRange::new(
                            &scratch.normal_buf,
                            0,
                            external.vertex_count,
                            16,
                            &limits,
                        ) {
                            auto_normal =
                                Some((scratch.generation, scratch.normal_buf.clone(), range));
                        }
                    }
                }

                let auto_normal_gen = auto_normal.as_ref().map_or(0, |(g, _, _)| *g);
                let has_normals = explicit_normals.is_some() || auto_normal.is_some();
                let normal_first = explicit_normals.map_or(0, |r| r.first);
                let key = (
                    external.generation,
                    positions,
                    explicit_normals,
                    colors,
                    uvs,
                    auto_normal_gen,
                );
                let group = match cache.get(&external.id) {
                    Some((cached, group)) if *cached == key => group.clone(),
                    _ => {
                        let (normal_buffer, normal_range) =
                            match (&external.normals, explicit_normals, &auto_normal) {
                                (Some((buffer, _)), Some(range), _) => (buffer, range),
                                (_, _, Some((_, buffer, range))) => (buffer, *range),
                                _ => (&external.positions, positions),
                            };
                        let (color_buffer, color_range) = match (&external.colors, colors) {
                            (Some((buffer, _)), Some(range)) => (buffer, range),
                            _ => (&external.positions, positions),
                        };
                        let (uv_buffer, uv_range) = match (&external.uvs, uvs) {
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
                                wgpu::BindGroupEntry {
                                    binding: 3,
                                    resource: uv_range.binding(uv_buffer),
                                },
                            ],
                        });
                        cache.insert(external.id.clone(), (key, group.clone()));
                        group
                    }
                };
                let wireframe_polygon =
                    external.wireframe && is_triangles && self.external_wireframe.is_some();
                let wireframe_barycentric = external.wireframe
                    && is_triangles
                    && self.external_wireframe.is_none()
                    && external.indices.is_none();
                let lit = is_triangles && !wireframe_polygon && !wireframe_barycentric;
                let material_group = self.resolve_external_material_group(
                    external.weave_texture.as_ref(),
                    external.print_texture.as_ref(),
                );
                let mut uniform = Draw3DUniform {
                    model: external.transform.to_cols_array_2d(),
                    normal_matrix: external.transform.inverse().transpose().to_cols_array_2d(),
                    color: linear(external.color),
                    emissive: [0.0; 4],
                    flags: [
                        if lit { 1.0 } else { 0.0 },
                        if has_normals { 1.0 } else { 0.0 },
                        0.0,
                        if uvs.is_some() { 1.0 } else { 0.0 },
                    ],
                    extra: [
                        positions.first,
                        normal_first,
                        u32::from(has_normals),
                        u32::from(external.preview),
                    ],
                    extra2: [
                        colors.map_or(0, |r| r.first),
                        u32::from(colors.is_some()),
                        u32::from(wireframe_barycentric),
                        uvs.map_or(0, |r| r.first),
                    ],
                    pbr_params: [0.0; 4],
                    sheen: [0.0; 4],
                    back_face: [1.0, 1.0, 1.0, 0.0],
                    weave_params: [1.0, 0.0, 0.0, 0.0],
                    print_xform: [1.0, 1.0, 0.0, 0.0],
                    print_extra: [1.0, 0.0, 0.0, 1.0],
                };
                fill_material_uniforms(
                    &mut uniform,
                    &external.material,
                    &external.print_placement,
                    external.weave_texture.is_some(),
                    external.print_texture.is_some(),
                );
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
                    uvs: &external.positions,
                    range,
                    indices,
                    kind,
                    material: material_group,
                    storage: Some(group),
                });
            }
        }
        // Subtle studio contact-shadow disc on the ground plane (`y = 0.0005`).
        if frame.ground_shadow && (!self.meshes.is_empty() || !frame.external.is_empty()) {
            let bounds = scene.bounds(false);
            let (cx, cz, radius) = if !bounds.is_empty() {
                let c = bounds.center();
                let s = bounds.size();
                (c.x, c.z, (s.x.max(s.z) * 0.9).clamp(0.45, 3.2))
            } else {
                (0.0, 0.0, 0.9)
            };
            let mut shadow_u = unlit([0.02, 0.03, 0.05, 0.34]);
            shadow_u.color = [0.02, 0.03, 0.05, 0.34];
            shadow_u.model = Mat4::from_scale_rotation_translation(
                Vec3::new(radius, 1.0, radius),
                glam::Quat::IDENTITY,
                Vec3::new(cx, 0.0005, cz),
            )
            .to_cols_array_2d();
            draws.push(Draw {
                uniform: shadow_u,
                positions: &self.helpers.0,
                normals: &self.helpers.2,
                uvs: &self.helpers.3,
                range: 0..6,
                indices: None,
                kind: 6,
                material: self.default_material_group.clone(),
                storage: None,
            });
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
        let overlay_uvs = (!overlay_vertices.is_empty()).then(|| {
            vertex_buffer(
                &self.gpu,
                bytes(&vec![[0.0f32; 2]; overlay_vertices.len()]),
                "overlay uvs",
            )
        });
        if let (Some(buffer), Some(normals), Some(uvs)) =
            (&overlay_buffer, &overlay_normals, &overlay_uvs)
        {
            let mut start = 0u32;
            for (color, vertices) in &frame.overlay {
                let end = start + vertices.len() as u32;
                draws.push(Draw {
                    uniform: unlit(*color),
                    positions: buffer,
                    normals,
                    uvs,
                    range: start..end,
                    indices: None,
                    kind: 3,
                    material: self.default_material_group.clone(),
                    storage: None,
                });
                start = end;
            }
        }
        // Opaque (0), then helpers/wireframes/ground shadow (2, 4, 6), then translucent
        // surfaces back-to-front (1, 5), then always-on-top gizmo overlay (3).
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
                6 => 2,
                1 | 5 => 3,
                _ => 4,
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

        // Batched 3D sewing / topstitching / tether lines (instanced AA quads).
        let line3d_instances: Vec<Line3DInstance> = frame
            .lines
            .iter()
            .filter(|seg| seg.a.is_finite() && seg.b.is_finite())
            .map(|seg| Line3DInstance {
                a: seg.a.extend(1.0).to_array(),
                b: seg.b.extend(1.0).to_array(),
                color: seg.color,
            })
            .collect();
        let line3d_buffer = (!line3d_instances.is_empty())
            .then(|| vertex_buffer(&self.gpu, bytes(&line3d_instances), "3d lines"));

        // Interactive 3D arrangement marker dots (sorted back-to-front, hovered last).
        let mut marker_instances: Vec<(bool, f32, Marker3DInstance)> = frame
            .markers
            .iter()
            .filter(|m| m.position.is_finite() && m.radius.is_finite() && m.radius > 0.0)
            .map(|m| {
                let hovered = frame.hovered_marker.as_deref() == Some(m.id.as_str());
                let dist = m.position.distance_squared(frame.eye);
                let normal = m.normal.normalize_or_zero();
                (
                    hovered,
                    dist,
                    Marker3DInstance {
                        pos_radius: [m.position.x, m.position.y, m.position.z, m.radius],
                        normal_hover: [
                            normal.x,
                            normal.y,
                            normal.z,
                            if hovered { 1.0 } else { 0.0 },
                        ],
                        color: m.color,
                    },
                )
            })
            .collect();
        marker_instances.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)));
        let marker_data: Vec<Marker3DInstance> = marker_instances
            .into_iter()
            .map(|(_, _, inst)| inst)
            .collect();
        let marker_buffer = (!marker_data.is_empty())
            .then(|| vertex_buffer(&self.gpu, bytes(&marker_data), "3d markers"));

        {
            let mut pass = target.pass(&mut encoder, true, self.background);
            pass.set_bind_group(0, &self.camera_group, &[]);
            let mut drew_extras = false;
            let draw_scene_extras = |pass: &mut wgpu::RenderPass<'_>| {
                if let Some(buf) = &line3d_buffer {
                    pass.set_pipeline(&self.line3d);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..6, 0..line3d_instances.len() as u32);
                }
                if let Some(buf) = &marker_buffer {
                    pass.set_pipeline(&self.marker3d);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..6, 0..marker_data.len() as u32);
                }
            };
            for (index, draw) in draws.iter().enumerate() {
                // Draw 3D sewing lines and arrangement markers before always-on-top gizmo overlays.
                if draw.kind == 3 && !drew_extras {
                    draw_scene_extras(&mut pass);
                    drew_extras = true;
                }
                pass.set_bind_group(1, &draw_group, &[(DRAW_STRIDE * index as u64) as u32]);
                if draw.kind == 6 {
                    pass.set_pipeline(&self.shadow3d);
                    pass.draw(0..6, 0..1);
                    continue;
                }
                pass.set_bind_group(2, &draw.material, &[]);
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
                    pass.set_bind_group(3, storage, &[]);
                } else {
                    pass.set_pipeline(match draw.kind {
                        0 => &self.lit,
                        1 => &self.translucent,
                        3 => &self.overlay,
                        _ => &self.lines,
                    });
                    pass.set_vertex_buffer(0, draw.positions.slice(..));
                    pass.set_vertex_buffer(1, draw.normals.slice(..));
                    pass.set_vertex_buffer(2, draw.uvs.slice(..));
                }
                match draw.indices {
                    Some((buffer, format)) => {
                        pass.set_index_buffer(buffer.slice(..), format);
                        pass.draw_indexed(draw.range.clone(), 0, 0..1);
                    }
                    None => pass.draw(draw.range.clone(), 0..1),
                }
            }
            if !drew_extras {
                draw_scene_extras(&mut pass);
            }
        }
        self.gpu.queue.submit([encoder.finish()]);
    }

    /// Headless offscreen capture: renders `scene` and `frame` from `camera`
    /// into a fresh `width × height` RGBA8 target using the exact same PBR
    /// shaders as the live viewport.
    pub fn render_to_rgba(
        &self,
        width: u32,
        height: u32,
        camera: &OrbitCamera,
        scene: &MeshScene,
        frame: &Frame3D,
    ) -> RgbaImage {
        let target = Target::new(&self.gpu, width, height);
        let mut cam = camera.clone();
        cam.set_viewport(target.width as f32, target.height as f32);
        let mut effective = frame.clone();
        effective.view_proj = cam.view_projection();
        effective.eye = cam.eye();
        self.render(&target, scene, &effective);
        RgbaImage {
            width: target.width,
            height: target.height,
            pixels: target.read_pixels(&self.gpu),
        }
    }

    /// One-shot headless capture: validates and uploads `meshes`, renders from
    /// `camera` with `frame`, and returns tightly packed sRGB RGBA8 pixels.
    pub fn render_meshes_to_rgba(
        &mut self,
        width: u32,
        height: u32,
        camera: &OrbitCamera,
        meshes: &[MeshDescriptor],
        frame: &Frame3D,
    ) -> Result<RgbaImage, ViewportError> {
        let mut scene = MeshScene::new();
        scene.update(meshes)?;
        self.set_meshes(meshes);
        Ok(self.render_to_rgba(width, height, camera, &scene, frame))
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
