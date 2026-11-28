//! Viewport2D and Viewport3D behaviour (the React components' gestures,
//! callbacks and controllers) on top of the renderers, and the per-window
//! [`ViewportHost`] that connects them to the Slint `Viewport2D` and
//! `Viewport3D` components through the `ShellViewports` global.
//!
//! Each viewport renders into its own texture on the shared device and Slint
//! shows it with `slint::Image::try_from(wgpu::Texture)`. Renders are
//! coalesced: changes mark a viewport dirty and it renders once on the next
//! event-loop turn.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use glam::Vec2;
use slint::{Timer, TimerMode};

use super::camera3d::{OrbitCamera, WheelDeltaMode};
use super::gizmo::{self, GizmoDrag, GizmoOptions, Transform3D, TransformPhase};
use super::math2d::{
    DEFAULT_FIT_PADDING, fit_bounds_2d, grid_2d, pan_2d, path_bounds, pick_tolerance,
    resize_keep_center, screen_to_world, validate_camera_2d, validate_paths, wheel_zoom_2d,
    world_to_screen,
};
use super::pick::{MeshScene, pick_path};
use super::render::{
    BACKGROUND, ExternalMesh, ExternalPath2D, Frame3D, Renderer2D, Renderer3D, Scene2D, Target,
};
use super::types::{
    ArrangementPoint3D, Bounds2D, Camera2D, CameraMode, LineSegment3D, MeshDescriptor,
    MeshTransform, PathDescriptor, Pick2D, Pick3D, Point2D, Ray, Size2D,
};
use crate::gpu::GpuContext;

/// Modifier keys held during a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub meta: bool,
}

impl Modifiers {
    /// Decodes the Slint component's bit set (1 shift, 2 alt, 4 ctrl, 8 meta).
    pub fn from_bits(bits: i32) -> Self {
        Self {
            shift: bits & 1 != 0,
            alt: bits & 2 != 0,
            ctrl: bits & 4 != 0,
            meta: bits & 8 != 0,
        }
    }
}

/// `Pointer2D`: where the pointer is in world and screen space, and what it hits.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointer2D {
    pub point: Point2D,
    pub screen: Point2D,
    pub hit: Option<Pick2D>,
    pub modifiers: Modifiers,
}

/// A pointer event in a 3D viewport, with its screen position and world-space ray.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointer3D {
    pub kind: PointerKind,
    pub button: PointerButton,
    /// Logical pixel coordinates relative to the viewport's top-left corner.
    pub screen: Vec2,
    /// World-space ray through `screen` from the current camera.
    pub ray: Ray,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    Start,
    Move,
    End,
    Cancel,
}

/// `Drag2D`: a select-tool drag, with the world point it started at.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag2D {
    pub pointer: Pointer2D,
    pub start: Point2D,
    pub phase: DragPhase,
}

/// The 2D tool (`tool` prop).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool2D {
    #[default]
    Select,
    Pan,
    Draw,
}

/// Pointer input from the Slint components, in logical pixels relative to
/// the viewport.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewportEvent {
    Resized {
        id: String,
        width: f64,
        height: f64,
    },
    Pointer {
        id: String,
        kind: PointerKind,
        button: PointerButton,
        x: f64,
        y: f64,
        modifiers: Modifiers,
    },
    /// Wheel deltas in pixels, DOM sign (positive scrolls down / zooms out).
    Wheel {
        id: String,
        delta_y: f64,
        x: f64,
        y: f64,
        modifiers: Modifiers,
    },
    Command {
        id: String,
        command: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Left,
    Middle,
    Right,
    Other,
}

impl ViewportEvent {
    /// Decodes `ShellViewports.pointer(id, kind, button, x, y, modifiers)`.
    pub fn pointer(id: &str, kind: i32, button: i32, x: f64, y: f64, modifiers: i32) -> Self {
        Self::Pointer {
            id: id.to_owned(),
            kind: match kind {
                0 => PointerKind::Down,
                2 => PointerKind::Up,
                3 => PointerKind::Cancel,
                _ => PointerKind::Move,
            },
            button: match button {
                0 => PointerButton::Left,
                1 => PointerButton::Middle,
                2 => PointerButton::Right,
                _ => PointerButton::Other,
            },
            x,
            y,
            modifiers: Modifiers::from_bits(modifiers),
        }
    }
}

/// What a viewport shows over its picture.
#[derive(Clone, Debug)]
pub struct FrameView {
    pub id: String,
    pub image: slint::Image,
    /// The error banner ("2D viewport: ...", "3D viewport unavailable: ...").
    pub error: String,
    /// The bottom-left help line.
    pub hint: String,
    pub can_fit_selection: bool,
    /// The app's status badge (top right), e.g. "PREVIEW · ASSEMBLY · it 12".
    pub badge: String,
}

/// Where a host publishes frames. [`crate::ShellWindow`] windows implement
/// it through `shell_window!`.
pub trait ViewportSink {
    fn publish(&self, frames: &[FrameView]);
    /// The window's scale factor (physical pixels per logical pixel).
    fn scale_factor(&self) -> f32;
    fn request_redraw(&self);
}

type Callback<T> = Rc<RefCell<Option<Box<dyn Fn(&T)>>>>;

fn callback<T>() -> Callback<T> {
    Rc::new(RefCell::new(None))
}

fn call<T>(slot: &Callback<T>, value: &T) {
    if let Some(callback) = slot.borrow().as_ref() {
        callback(value);
    }
}

struct Gesture2D {
    start_screen: Point2D,
    start_world: Point2D,
    camera: Camera2D,
    pan: bool,
    moved: bool,
    hit: Option<Pick2D>,
}

struct State2D {
    paths: Vec<PathDescriptor>,
    selected: Vec<String>,
    grid: bool,
    grid_spacing: Option<f64>,
    grid_color: Option<String>,
    show_control_points: bool,
    tool: Tool2D,
    units: Option<String>,
    /// World units per display unit (mm world shown in cm: 10).
    units_scale: f64,
    pick_on_press: bool,
    overlay: Vec<Point2D>,
    overlay_closing: bool,
    badge: String,
    external: Vec<ExternalPath2D>,
    camera: Camera2D,
    size: Size2D,
    sized: bool,
    gesture: Option<Gesture2D>,
    error: String,
    renderer: Renderer2D,
    paths_dirty: bool,
}

struct State3D {
    scene: MeshScene,
    meshes: Vec<MeshDescriptor>,
    camera: OrbitCamera,
    grid: bool,
    axes: bool,
    units: Option<String>,
    badge: String,
    labels: (String, String, String),
    external: Vec<ExternalMesh>,
    lines: Vec<LineSegment3D>,
    markers: Vec<ArrangementPoint3D>,
    marker_hover: Option<String>,
    ground_shadow: bool,
    size: Size2D,
    sized: bool,
    gesture: Option<(Vec2, Vec2, PointerButton, bool)>,
    error: String,
    renderer: Renderer3D,
    meshes_dirty: bool,
    settle: Timer,
    gizmo: Option<GizmoOptions>,
    gizmo_drag: Option<GizmoDrag>,
    gizmo_hover: Option<usize>,
}

enum Kind {
    Two(Box<State2D>),
    Three(Box<State3D>),
}

struct Slot {
    kind: Kind,
    target: Option<Target>,
    image: slint::Image,
}

impl Drop for HostState {
    fn drop(&mut self) {
        let address = self as *const HostState as usize;
        let _ = CALLBACKS.try_with(|registry| {
            registry
                .borrow_mut()
                .retain(|(host, _), _| *host != address)
        });
    }
}

struct HostState {
    gpu: GpuContext,
    slots: BTreeMap<String, Slot>,
    sink: Box<dyn ViewportSink>,
    dirty: Vec<String>,
    flush: Timer,
    /// Time of the last render, per viewport (benchmarks and diagnostics).
    last_render: BTreeMap<String, Duration>,
}

/// The viewports of one window. Cloning shares it.
#[derive(Clone)]
pub struct ViewportHost {
    state: Rc<RefCell<HostState>>,
}

impl ViewportHost {
    pub fn new(gpu: GpuContext, sink: impl ViewportSink + 'static) -> Self {
        Self {
            state: Rc::new(RefCell::new(HostState {
                gpu,
                slots: BTreeMap::new(),
                sink: Box::new(sink),
                dirty: Vec::new(),
                flush: Timer::default(),
                last_render: BTreeMap::new(),
            })),
        }
    }

    pub fn gpu(&self) -> GpuContext {
        self.state.borrow().gpu.clone()
    }

    /// Registers the 2D viewport `id` (the Slint `Viewport2D { viewport-id }`).
    pub fn add_2d(&self, id: &str) -> Viewport2D {
        let renderer = Renderer2D::new(&self.state.borrow().gpu);
        let state = State2D {
            paths: Vec::new(),
            selected: Vec::new(),
            grid: true,
            grid_spacing: None,
            grid_color: None,
            show_control_points: false,
            tool: Tool2D::Select,
            units: None,
            units_scale: 1.0,
            pick_on_press: false,
            overlay: Vec::new(),
            overlay_closing: false,
            badge: String::new(),
            external: Vec::new(),
            camera: Camera2D::default(),
            size: Size2D::new(640.0, 360.0),
            sized: false,
            gesture: None,
            error: String::new(),
            renderer,
            paths_dirty: true,
        };
        self.state.borrow_mut().slots.insert(
            id.to_owned(),
            Slot {
                kind: Kind::Two(Box::new(state)),
                target: None,
                image: slint::Image::default(),
            },
        );
        self.mark(id);
        Viewport2D {
            host: Rc::downgrade(&self.state),
            id: id.to_owned(),
            callbacks: Callbacks2D::default(),
        }
        .registered()
    }

    /// Registers the 3D viewport `id` (the Slint `Viewport3D { viewport-id }`).
    pub fn add_3d(&self, id: &str) -> Viewport3D {
        let renderer = Renderer3D::new(&self.state.borrow().gpu);
        let mut camera = OrbitCamera::new(CameraMode::Perspective);
        camera.set_viewport(640.0, 360.0);
        let state = State3D {
            scene: MeshScene::new(),
            meshes: Vec::new(),
            camera,
            grid: true,
            axes: true,
            units: None,
            badge: String::new(),
            labels: ("X".into(), "Y".into(), "Z".into()),
            external: Vec::new(),
            lines: Vec::new(),
            markers: Vec::new(),
            marker_hover: None,
            ground_shadow: true,
            size: Size2D::new(640.0, 360.0),
            sized: false,
            gesture: None,
            error: String::new(),
            renderer,
            meshes_dirty: true,
            settle: Timer::default(),
            gizmo: None,
            gizmo_drag: None,
            gizmo_hover: None,
        };
        self.state.borrow_mut().slots.insert(
            id.to_owned(),
            Slot {
                kind: Kind::Three(Box::new(state)),
                target: None,
                image: slint::Image::default(),
            },
        );
        self.mark(id);
        Viewport3D {
            host: Rc::downgrade(&self.state),
            id: id.to_owned(),
            callbacks: Rc::default(),
        }
    }

    /// How long the last render of `id` took on the CPU side (recording and
    /// submitting; the GPU works asynchronously).
    pub fn last_render_time(&self, id: &str) -> Option<Duration> {
        self.state.borrow().last_render.get(id).copied()
    }

    /// Renders every dirty viewport now (normally on the next event-loop turn).
    pub fn flush(&self) {
        flush(&self.state);
    }

    fn mark(&self, id: &str) {
        mark(&self.state, id);
    }

    /// Handles input from the Slint components.
    pub fn handle(&self, event: ViewportEvent) {
        let id = match &event {
            ViewportEvent::Resized { id, .. }
            | ViewportEvent::Pointer { id, .. }
            | ViewportEvent::Wheel { id, .. }
            | ViewportEvent::Command { id, .. } => id.clone(),
        };
        let callbacks = CALLBACKS.with(|registry| {
            registry
                .borrow()
                .get(&callback_key(&Rc::downgrade(&self.state), &id))
                .cloned()
        });
        let is_3d = matches!(
            self.state.borrow().slots.get(&id).map(|slot| &slot.kind),
            Some(Kind::Three(_))
        );
        if is_3d {
            Viewport3D {
                host: Rc::downgrade(&self.state),
                id: id.clone(),
                callbacks: callbacks
                    .and_then(|callbacks| callbacks.three)
                    .unwrap_or_default(),
            }
            .handle(event);
        } else {
            Viewport2D {
                host: Rc::downgrade(&self.state),
                id: id.clone(),
                callbacks: callbacks
                    .and_then(|callbacks| callbacks.two)
                    .unwrap_or_default(),
            }
            .handle(event);
        }
    }
}

#[derive(Clone, Default)]
struct RegisteredCallbacks {
    two: Option<Callbacks2D>,
    three: Option<Rc<Callbacks3D>>,
}

thread_local! {
    /// Callbacks by host and viewport id, so input routed through a window's
    /// host reaches the handlers installed on that window's viewport (two
    /// windows may use the same viewport ids).
    static CALLBACKS: RefCell<BTreeMap<(usize, String), RegisteredCallbacks>> = const { RefCell::new(BTreeMap::new()) };
}

fn callback_key(host: &Weak<RefCell<HostState>>, id: &str) -> (usize, String) {
    (host.as_ptr() as usize, id.to_owned())
}

fn mark(state: &Rc<RefCell<HostState>>, id: &str) {
    let mut host = state.borrow_mut();
    if !host.dirty.iter().any(|dirty| dirty == id) {
        host.dirty.push(id.to_owned());
    }
    if !host.flush.running() {
        let weak = Rc::downgrade(state);
        host.flush
            .start(TimerMode::SingleShot, Duration::ZERO, move || {
                if let Some(state) = weak.upgrade() {
                    flush(&state);
                }
            });
    }
}

fn flush(state: &Rc<RefCell<HostState>>) {
    let dirty = std::mem::take(&mut state.borrow_mut().dirty);
    if dirty.is_empty() {
        return;
    }
    let mut host = state.borrow_mut();
    let scale = host.sink.scale_factor().max(0.1);
    let gpu = host.gpu.clone();
    for id in dirty {
        let started = std::time::Instant::now();
        let Some(slot) = host.slots.get_mut(&id) else {
            continue;
        };
        let size = match &slot.kind {
            Kind::Two(view) => view.size,
            Kind::Three(view) => view.size,
        };
        let (width, height) = (
            ((size.width * f64::from(scale)).round() as u32).max(1),
            ((size.height * f64::from(scale)).round() as u32).max(1),
        );
        if slot
            .target
            .as_ref()
            .is_none_or(|target| target.width != width || target.height != height)
        {
            let target = Target::new(&gpu, width, height);
            slot.image = slint::Image::try_from(target.texture.clone()).unwrap_or_default();
            slot.target = Some(target);
        }
        let target = slot.target.as_ref().expect("target");
        match &mut slot.kind {
            Kind::Two(view) => {
                if view.paths_dirty {
                    view.renderer.set_paths(&view.paths);
                    view.paths_dirty = false;
                }
                let scene = Scene2D {
                    paths: Vec::new(),
                    selected: view.selected.clone(),
                    grid: view.grid,
                    grid_spacing: view.grid_spacing,
                    grid_color: view.grid_color.clone(),
                    show_control_points: view.show_control_points,
                    external: view.external.clone(),
                    overlay: view.overlay.clone(),
                    overlay_closing: view.overlay_closing,
                };
                view.renderer.render(target, &scene, &view.camera, scale);
            }
            Kind::Three(view) => {
                if view.meshes_dirty {
                    view.renderer.set_meshes(&view.meshes);
                    view.meshes_dirty = false;
                }
                view.camera
                    .set_viewport(view.size.width as f32, view.size.height as f32);
                let overlay = gizmo_overlay(view);
                let frame = Frame3D {
                    view_proj: view.camera.view_projection(),
                    eye: view.camera.eye(),
                    grid: view.grid,
                    axes: view.axes,
                    external: view.external.clone(),
                    overlay,
                    lines: view.lines.clone(),
                    markers: view.markers.clone(),
                    hovered_marker: view.marker_hover.clone(),
                    ground_shadow: view.ground_shadow && view.grid,
                };
                view.renderer.render(target, &view.scene, &frame);
            }
        }
        host.last_render.insert(id, started.elapsed());
    }
    let frames = frames(&host);
    host.sink.publish(&frames);
    host.sink.request_redraw();
}

/// The target mesh's local transform, if the gizmo has a published target.
fn gizmo_target(view: &State3D) -> Option<(&GizmoOptions, MeshTransform)> {
    let options = view.gizmo.as_ref()?;
    let mesh = view
        .meshes
        .iter()
        .find(|mesh| mesh.entity_id == options.target)?;
    Some((options, mesh.transform.unwrap_or_default()))
}

fn gizmo_overlay(view: &State3D) -> Vec<([f32; 4], Vec<[f32; 4]>)> {
    let Some((options, transform)) = gizmo_target(view) else {
        return Vec::new();
    };
    let origin = transform.position.unwrap_or(glam::Vec3::ZERO);
    let length = gizmo::handle_length(&view.camera, origin);
    let active = view
        .gizmo_drag
        .as_ref()
        .map(|drag| drag.axis)
        .or(view.gizmo_hover);
    (0..3)
        .map(|axis| {
            let rgb = if active == Some(axis) {
                gizmo::ACTIVE_COLOR
            } else {
                gizmo::AXIS_COLORS[axis]
            };
            let color = [
                ((rgb >> 16) & 0xff) as f32 / 255.0,
                ((rgb >> 8) & 0xff) as f32 / 255.0,
                (rgb & 0xff) as f32 / 255.0,
                1.0,
            ];
            let vertices = gizmo::handle_segments(options.mode, axis, origin, length)
                .iter()
                .flat_map(|[a, b]| [a.extend(1.0).to_array(), b.extend(1.0).to_array()])
                .collect();
            (color, vertices)
        })
        .collect()
}

fn frames(host: &HostState) -> Vec<FrameView> {
    host.slots
        .iter()
        .map(|(id, slot)| match &slot.kind {
            Kind::Two(view) => {
                let grid = grid_2d(&view.camera, view.grid_spacing);
                let spacing = format!("{}", (grid.spacing / view.units_scale * 1e4).round() / 1e4);
                let units = view.units.as_ref().map(|units| format!(" · {units}")).unwrap_or_default();
                FrameView {
                    id: id.clone(),
                    image: slot.image.clone(),
                    error: if view.error.is_empty() { String::new() } else { format!("2D viewport: {}", view.error) },
                    hint: format!("+X right / +Y down{units} · Grid {spacing} · Right drag: pan · Wheel: zoom · F: fit"),
                    can_fit_selection: false,
                    badge: view.badge.clone(),
                }
            }
            Kind::Three(view) => {
                let units = view.units.as_ref().map(|units| format!(" · {units}")).unwrap_or_default();
                let (x, y, z) = &view.labels;
                FrameView {
                    id: id.clone(),
                    image: slot.image.clone(),
                    error: if view.error.is_empty() { String::new() } else { format!("3D viewport unavailable: {}", view.error) },
                    hint: format!("{x} / +{y} up / −{z} forward{units} · Drag: orbit · Right drag: pan · Wheel: zoom"),
                    can_fit_selection: view.scene.bounds(true).bounding_sphere().is_some(),
                    badge: view.badge.clone(),
                }
            }
        })
        .collect()
}

// ---- 2D ---------------------------------------------------------------------

#[derive(Clone, Default)]
struct Callbacks2D {
    pick: Callback<Option<Pick2D>>,
    point: Callback<Pointer2D>,
    pointer_move: Callback<Pointer2D>,
    drag: Callback<Drag2D>,
    camera: Callback<Camera2D>,
    error: Callback<String>,
}

impl Callbacks2D {
    fn new_slots() -> Self {
        Self {
            pick: callback(),
            point: callback(),
            pointer_move: callback(),
            drag: callback(),
            camera: callback(),
            error: callback(),
        }
    }
}

/// A 2D viewport (`Viewport2D` props and `Viewport2DController`).
#[derive(Clone)]
pub struct Viewport2D {
    host: Weak<RefCell<HostState>>,
    id: String,
    callbacks: Callbacks2D,
}

impl Viewport2D {
    fn registered(mut self) -> Self {
        self.callbacks = Callbacks2D::new_slots();
        let callbacks = self.callbacks.clone();
        CALLBACKS.with(|registry| {
            registry
                .borrow_mut()
                .entry(callback_key(&self.host, &self.id))
                .or_default()
                .two = Some(callbacks)
        });
        self
    }

    fn with<R>(&self, f: impl FnOnce(&mut State2D) -> R) -> Option<R> {
        let host = self.host.upgrade()?;
        let mut host = host.borrow_mut();
        match &mut host.slots.get_mut(&self.id)?.kind {
            Kind::Two(state) => Some(f(state)),
            Kind::Three(_) => None,
        }
    }

    fn redraw(&self) {
        if let Some(host) = self.host.upgrade() {
            mark(&host, &self.id);
        }
    }

    /// Replaces the paths. Invalid paths show the error banner and draw nothing.
    pub fn set_paths(&self, paths: Vec<PathDescriptor>) {
        let error = self.with(|state| match validate_paths(&paths) {
            Ok(()) => {
                state.paths = paths;
                state.error.clear();
                state.paths_dirty = true;
                None
            }
            Err(error) => {
                state.paths.clear();
                state.error = error.message().to_owned();
                state.paths_dirty = true;
                Some(error.message().to_owned())
            }
        });
        if let Some(Some(error)) = error {
            call(&self.callbacks.error, &error);
        }
        self.redraw();
    }

    pub fn set_selection<S: AsRef<str>>(&self, ids: &[S]) {
        self.with(|state| state.selected = ids.iter().map(|id| id.as_ref().to_owned()).collect());
        self.redraw();
    }

    /// `grid`: hidden, or shown with an optional spacing (in display units,
    /// see [`Self::set_display_units`]) and colour.
    pub fn set_grid(&self, shown: bool, spacing: Option<f64>, color: Option<String>) {
        self.with(|state| {
            state.grid = shown;
            state.grid_spacing = spacing.map(|spacing| spacing * state.units_scale);
            state.grid_color = color;
        });
        self.redraw();
    }

    pub fn set_tool(&self, tool: Tool2D) {
        self.with(|state| state.tool = tool);
    }

    pub fn set_show_control_points(&self, shown: bool) {
        self.with(|state| state.show_control_points = shown);
        self.redraw();
    }

    pub fn set_units(&self, units: Option<String>) {
        self.with(|state| state.units = units);
        self.redraw();
    }

    /// Display units: `label` (e.g. "cm") and how many world units make one
    /// (world in mm shown in cm: 10). The grid spacing given to `set_grid`
    /// and the help line are then in display units.
    pub fn set_display_units(&self, label: &str, world_per_unit: f64) {
        let scale = if world_per_unit.is_finite() && world_per_unit > 0.0 {
            world_per_unit
        } else {
            1.0
        };
        self.with(|state| {
            if let Some(spacing) = state.grid_spacing {
                state.grid_spacing = Some(spacing / state.units_scale * scale);
            }
            state.units = Some(label.to_owned());
            state.units_scale = scale;
        });
        self.redraw();
    }

    /// Grid spacing in display units (see [`Self::set_display_units`]).
    pub fn set_grid_spacing(&self, spacing: f64) {
        self.with(|state| state.grid_spacing = Some(spacing * state.units_scale));
        self.redraw();
    }

    /// Report picks when the button goes down instead of on a click.
    pub fn set_pick_on_press(&self, on_press: bool) {
        self.with(|state| state.pick_on_press = on_press);
    }

    /// The app's in-progress outline (world coordinates), drawn in the accent
    /// with its points; `closing` adds a dashed segment back to the first point.
    pub fn set_overlay(&self, points: Vec<Point2D>, closing: bool) {
        self.with(|state| {
            state.overlay = points;
            state.overlay_closing = closing;
        });
        self.redraw();
    }

    /// The status badge shown at the top right (empty hides it).
    pub fn set_badge(&self, badge: &str) {
        self.with(|state| state.badge = badge.to_owned());
        self.redraw();
    }

    /// The app's own GPU geometry, drawn over the paths every frame.
    pub fn set_external(&self, external: Vec<ExternalPath2D>) {
        self.with(|state| state.external = external);
        self.redraw();
    }

    /// Sets the clear color (sRGB-encoded RGBA) for the 2D viewport background.
    pub fn set_background(&self, rgba: [f32; 4]) {
        self.with(|state| state.renderer.set_background(rgba));
        self.redraw();
    }

    /// Returns the current clear color (sRGB-encoded RGBA) of the 2D viewport.
    pub fn background(&self) -> [f32; 4] {
        self.with(|state| state.renderer.background())
            .unwrap_or(BACKGROUND)
    }

    fn apply_camera(&self, camera: Camera2D) {
        if validate_camera_2d(&camera).is_err() {
            return;
        }
        self.with(|state| state.camera = camera);
        call(&self.callbacks.camera, &camera);
        self.redraw();
    }

    pub fn fit_all(&self) {
        let fit = self
            .with(|state| {
                path_bounds(&state.paths)
                    .and_then(|bounds| fit_bounds_2d(&bounds, state.size, DEFAULT_FIT_PADDING).ok())
            })
            .flatten();
        if let Some(camera) = fit {
            self.apply_camera(camera);
        }
    }

    pub fn fit_bounds(&self, bounds: Bounds2D) {
        if let Some(Ok(camera)) =
            self.with(|state| fit_bounds_2d(&bounds, state.size, DEFAULT_FIT_PADDING))
        {
            self.apply_camera(camera);
        }
    }

    pub fn set_camera(&self, camera: Camera2D) {
        self.apply_camera(camera);
    }

    pub fn camera(&self) -> Camera2D {
        self.with(|state| state.camera).unwrap_or_default()
    }

    pub fn screen_to_world(&self, point: Point2D) -> Option<Point2D> {
        screen_to_world(point, &self.camera()).ok()
    }

    pub fn world_to_screen(&self, point: Point2D) -> Option<Point2D> {
        world_to_screen(point, &self.camera()).ok()
    }

    pub fn on_pick(&self, f: impl Fn(&Option<Pick2D>) + 'static) {
        *self.callbacks.pick.borrow_mut() = Some(Box::new(f));
    }
    pub fn on_point(&self, f: impl Fn(&Pointer2D) + 'static) {
        *self.callbacks.point.borrow_mut() = Some(Box::new(f));
    }
    pub fn on_pointer_move(&self, f: impl Fn(&Pointer2D) + 'static) {
        *self.callbacks.pointer_move.borrow_mut() = Some(Box::new(f));
    }
    pub fn on_drag(&self, f: impl Fn(&Drag2D) + 'static) {
        *self.callbacks.drag.borrow_mut() = Some(Box::new(f));
    }
    pub fn on_camera_change(&self, f: impl Fn(&Camera2D) + 'static) {
        *self.callbacks.camera.borrow_mut() = Some(Box::new(f));
    }
    pub fn on_error(&self, f: impl Fn(&String) + 'static) {
        *self.callbacks.error.borrow_mut() = Some(Box::new(f));
    }

    fn pointer(&self, x: f64, y: f64, modifiers: Modifiers) -> Option<Pointer2D> {
        self.with(|state| {
            let screen = Point2D::new(x, y);
            let point = screen_to_world(screen, &state.camera).unwrap_or(screen);
            let hit = pick_path(&state.paths, point, pick_tolerance(state.camera.zoom));
            Pointer2D {
                point,
                screen,
                hit,
                modifiers,
            }
        })
    }

    fn handle(&self, event: ViewportEvent) {
        match event {
            ViewportEvent::Resized { width, height, .. } => {
                let first = self.with(|state| {
                    let next = Size2D::new(width.max(1.0), height.max(1.0));
                    let first = !state.sized;
                    if state.sized {
                        // Keep the world point at the centre where it was.
                        state.camera = resize_keep_center(&state.camera, state.size, next);
                    }
                    state.size = next;
                    state.sized = true;
                    first
                });
                if first == Some(true) {
                    self.fit_all();
                }
                self.redraw();
            }
            ViewportEvent::Wheel { delta_y, x, y, .. } => {
                if let Some(Ok(camera)) = self.with(|state| {
                    wheel_zoom_2d(
                        &state.camera,
                        Point2D::new(x, y),
                        delta_y,
                        WheelDeltaMode::Pixel,
                        state.size.height,
                    )
                }) {
                    self.apply_camera(camera);
                }
            }
            ViewportEvent::Command { command, .. } => {
                if command == "fit-all" || command == "key-f" {
                    self.fit_all();
                }
            }
            ViewportEvent::Pointer {
                kind,
                button,
                x,
                y,
                modifiers,
                ..
            } => {
                let Some(data) = self.pointer(x, y, modifiers) else {
                    return;
                };
                match kind {
                    PointerKind::Down => {
                        let started = self.with(|state| {
                            if state.gesture.is_some() {
                                return None;
                            }
                            let pan = state.tool == Tool2D::Pan || button != PointerButton::Left;
                            state.gesture = Some(Gesture2D {
                                start_screen: data.screen,
                                start_world: data.point,
                                camera: state.camera,
                                pan,
                                moved: false,
                                hit: data.hit.clone(),
                            });
                            Some((pan, state.pick_on_press && state.tool == Tool2D::Select))
                        });
                        if let Some(Some((false, pick_now))) = started {
                            if pick_now {
                                call(&self.callbacks.pick, &data.hit);
                            }
                            call(
                                &self.callbacks.drag,
                                &Drag2D {
                                    pointer: data.clone(),
                                    start: data.point,
                                    phase: DragPhase::Start,
                                },
                            );
                        }
                    }
                    PointerKind::Move => {
                        call(&self.callbacks.pointer_move, &data);
                        let update = self.with(|state| {
                            let gesture = state.gesture.as_mut()?;
                            let (dx, dy) = (
                                data.screen.x - gesture.start_screen.x,
                                data.screen.y - gesture.start_screen.y,
                            );
                            gesture.moved |= dx.hypot(dy) > 3.0;
                            Some(if gesture.pan {
                                Err(pan_2d(&gesture.camera, dx, dy))
                            } else {
                                Ok((gesture.start_world, gesture.hit.clone()))
                            })
                        });
                        match update.flatten() {
                            Some(Err(camera)) => self.apply_camera(camera),
                            Some(Ok((start, hit))) => call(
                                &self.callbacks.drag,
                                &Drag2D {
                                    pointer: Pointer2D { hit, ..data },
                                    start,
                                    phase: DragPhase::Move,
                                },
                            ),
                            None => {}
                        }
                    }
                    PointerKind::Up | PointerKind::Cancel => {
                        let Some(Some((gesture, tool, picked))) = self.with(|state| {
                            state
                                .gesture
                                .take()
                                .map(|gesture| (gesture, state.tool, state.pick_on_press))
                        }) else {
                            return;
                        };
                        if gesture.pan {
                            return;
                        }
                        let cancelled = kind == PointerKind::Cancel;
                        call(
                            &self.callbacks.drag,
                            &Drag2D {
                                pointer: Pointer2D {
                                    hit: gesture.hit.clone(),
                                    ..data.clone()
                                },
                                start: gesture.start_world,
                                phase: if cancelled {
                                    DragPhase::Cancel
                                } else {
                                    DragPhase::End
                                },
                            },
                        );
                        let moved = gesture.moved
                            || (data.screen.x - gesture.start_screen.x)
                                .hypot(data.screen.y - gesture.start_screen.y)
                                > 3.0;
                        if !cancelled && !moved {
                            if tool == Tool2D::Draw {
                                call(&self.callbacks.point, &data);
                            } else if !picked {
                                call(&self.callbacks.pick, &gesture.hit);
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---- 3D ---------------------------------------------------------------------

type Handler<T> = RefCell<Option<Box<dyn Fn(&T)>>>;
type PointerIntercept3D = RefCell<Option<Rc<dyn Fn(&Pointer3D) -> bool>>>;

#[derive(Default)]
struct Callbacks3D {
    pick: Handler<Option<Pick3D>>,
    marker_pick: Handler<ArrangementPoint3D>,
    error: Handler<String>,
    transform: Handler<Transform3D>,
    pointer: PointerIntercept3D,
}

/// Minimum screen-space hit radius (logical px) when picking small 3D markers.
const MARKER_MIN_HIT_PX: f32 = 10.0;

/// Picks the nearest arrangement marker under `screen` (logical px), testing
/// both world-space sphere intersection and a comfortable screen-space radius.
pub fn pick_marker(
    camera: &OrbitCamera,
    markers: &[ArrangementPoint3D],
    screen: Vec2,
) -> Option<usize> {
    let ray = camera.screen_ray(screen);
    let mut best: Option<(f32, usize)> = None;
    for (idx, marker) in markers.iter().enumerate() {
        if !(marker.position.is_finite() && marker.radius.is_finite() && marker.radius > 0.0) {
            continue;
        }
        let center = marker.position + marker.normal.normalize_or_zero() * 0.002;
        let to_center = center - ray.origin;
        let along = to_center.dot(ray.direction);
        if along <= 0.0 {
            continue;
        }
        let perp_sq = (to_center - ray.direction * along).length_squared();
        let hit_world = perp_sq <= (marker.radius * 1.35).powi(2);
        let hit_screen = camera
            .world_to_screen(center)
            .is_some_and(|projected| projected.distance(screen) <= MARKER_MIN_HIT_PX);
        if (hit_world || hit_screen) && best.as_ref().is_none_or(|(d, _)| along < *d) {
            best = Some((along, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

/// A 3D viewport (`Viewport3D` props and `Viewport3DController`).
#[derive(Clone)]
pub struct Viewport3D {
    host: Weak<RefCell<HostState>>,
    id: String,
    callbacks: Rc<Callbacks3D>,
}

impl Viewport3D {
    fn with<R>(&self, f: impl FnOnce(&mut State3D) -> R) -> Option<R> {
        let host = self.host.upgrade()?;
        let mut host = host.borrow_mut();
        match &mut host.slots.get_mut(&self.id)?.kind {
            Kind::Three(state) => Some(f(state)),
            Kind::Two(_) => None,
        }
    }

    fn redraw(&self) {
        if let Some(host) = self.host.upgrade() {
            mark(&host, &self.id);
        }
    }

    fn register(&self) {
        let callbacks = self.callbacks.clone();
        CALLBACKS.with(|registry| {
            registry
                .borrow_mut()
                .entry(callback_key(&self.host, &self.id))
                .or_default()
                .three = Some(callbacks)
        });
    }

    /// Replaces the meshes. Invalid meshes show the error banner.
    pub fn set_meshes(&self, meshes: Vec<MeshDescriptor>) {
        let error = self.with(|state| match state.scene.update(&meshes) {
            Ok(()) => {
                state.meshes = meshes;
                state.meshes_dirty = true;
                state.error.clear();
                None
            }
            Err(error) => {
                state.error = error.message().to_owned();
                Some(error.message().to_owned())
            }
        });
        if let Some(Some(error)) = error
            && let Some(callback) = self.callbacks.error.borrow().as_ref()
        {
            callback(&error);
        }
        self.redraw();
    }

    pub fn set_selection<S: AsRef<str>>(&self, ids: &[S]) {
        self.with(|state| state.scene.set_selection(ids));
        self.redraw();
    }

    pub fn set_camera_mode(&self, mode: CameraMode) {
        self.with(|state| state.camera.set_mode(mode));
        self.redraw();
    }

    pub fn set_helpers(&self, grid: bool, axes: bool) {
        self.with(|state| {
            state.grid = grid;
            state.axes = axes;
        });
        self.redraw();
    }

    pub fn set_units(&self, units: Option<String>) {
        self.with(|state| state.units = units);
        self.redraw();
    }

    /// The status badge shown at the top right (empty hides it), e.g.
    /// "PREVIEW · ASSEMBLY · t 0.4 s · it 12 · residual 3e-4".
    pub fn set_badge(&self, badge: &str) {
        self.with(|state| state.badge = badge.to_owned());
        self.redraw();
    }

    pub fn set_axis_labels(&self, x: &str, y: &str, z: &str) {
        self.with(|state| state.labels = (x.to_owned(), y.to_owned(), z.to_owned()));
        self.redraw();
    }

    /// The app's own GPU meshes (`vec4<f32>` positions, 16-byte stride),
    /// drawn with the scene's lighting every frame without a CPU copy.
    pub fn set_external(&self, external: Vec<ExternalMesh>) {
        self.with(|state| state.external = external);
        self.redraw();
    }

    /// Replaces the 3D world-space line segments (sewing threads, topstitching,
    /// pin tethers) rendered in a single batched draw call.
    pub fn set_lines_3d(&self, lines: Vec<LineSegment3D>) {
        self.with(|state| state.lines = lines);
        self.redraw();
    }

    /// Replaces the interactive 3D arrangement marker dots (e.g. MD-style blue
    /// bounding-volume dots around the avatar).
    pub fn set_markers_3d(&self, markers: Vec<ArrangementPoint3D>) {
        self.with(|state| {
            if let Some(hovered) = &state.marker_hover
                && !markers.iter().any(|m| &m.id == hovered)
            {
                state.marker_hover = None;
            }
            state.markers = markers;
        });
        self.redraw();
    }

    /// Returns the ID of the currently hovered 3D arrangement marker, if any.
    pub fn hovered_marker(&self) -> Option<String> {
        self.with(|state| state.marker_hover.clone()).flatten()
    }

    /// Enables or disables the subtle studio ground contact-shadow disc.
    pub fn set_ground_shadow(&self, enabled: bool) {
        self.with(|state| state.ground_shadow = enabled);
        self.redraw();
    }

    /// Invoked when the user clicks an interactive 3D arrangement marker dot.
    pub fn on_marker_pick(&self, f: impl Fn(&ArrangementPoint3D) + 'static) {
        *self.callbacks.marker_pick.borrow_mut() = Some(Box::new(f));
        self.register();
    }

    /// Sets the clear color (sRGB-encoded RGBA) for the 3D viewport background.
    pub fn set_background(&self, rgba: [f32; 4]) {
        self.with(|state| state.renderer.set_background(rgba));
        self.redraw();
    }

    /// Returns the current clear color (sRGB-encoded RGBA) of the 3D viewport.
    pub fn background(&self) -> [f32; 4] {
        self.with(|state| state.renderer.background())
            .unwrap_or(BACKGROUND)
    }

    /// Moves the camera immediately to `position` looking at `target`
    /// (for instant Front/Back/Left/Right/Top camera presets).
    pub fn set_camera_view(&self, position: [f32; 3], target: [f32; 3]) {
        self.with(|state| {
            state.camera.set_view(
                glam::Vec3::from_array(position),
                glam::Vec3::from_array(target),
            );
            state.settle.stop();
        });
        self.redraw();
    }

    /// Sets the orbit camera's spherical parameters directly, cancelling any
    /// in-progress damped motion.
    pub fn set_orbit(&self, yaw: f32, pitch: f32, distance: f32, target: [f32; 3]) {
        self.with(|state| {
            state
                .camera
                .set_orbit(yaw, pitch, distance, glam::Vec3::from_array(target));
            state.settle.stop();
        });
        self.redraw();
    }

    pub fn fit_all(&self) {
        self.with(|state| state.camera.fit_all(&state.scene));
        self.redraw();
    }

    pub fn fit_selection(&self) {
        self.with(|state| state.camera.fit_selection(&state.scene));
        self.redraw();
    }

    pub fn camera(&self) -> Option<OrbitCamera> {
        self.with(|state| state.camera.clone())
    }

    /// Intercepts pointer events before the orbit camera consumes them.
    /// Return `true` to consume the event (e.g. grabbing or pinning live
    /// cloth), or `false` to fall through to normal orbit/pan/dolly/pick.
    pub fn on_pointer(&self, f: impl Fn(&Pointer3D) -> bool + 'static) {
        *self.callbacks.pointer.borrow_mut() = Some(Rc::new(f));
        self.register();
    }

    pub fn on_pick(&self, f: impl Fn(&Option<Pick3D>) + 'static) {
        *self.callbacks.pick.borrow_mut() = Some(Box::new(f));
        self.register();
    }

    pub fn on_error(&self, f: impl Fn(&String) + 'static) {
        *self.callbacks.error.borrow_mut() = Some(Box::new(f));
        self.register();
    }

    /// Shows the transform gizmo on a published mesh (`None` detaches it).
    pub fn set_gizmo(&self, gizmo: Option<GizmoOptions>) {
        self.with(|state| {
            state.gizmo = gizmo;
            state.gizmo_drag = None;
            state.gizmo_hover = None;
        });
        self.redraw();
    }

    /// Gizmo drags: start, move and end with the target's local TRS. The mesh
    /// moves live; commit it to the document on `End` (or revert with
    /// `set_meshes`).
    pub fn on_transform(&self, f: impl Fn(&Transform3D) + 'static) {
        *self.callbacks.transform.borrow_mut() = Some(Box::new(f));
        self.register();
    }

    fn emit_transform(&self, entity_id: &str, phase: TransformPhase, transform: &MeshTransform) {
        if let Some(callback) = self.callbacks.transform.borrow().as_ref() {
            callback(&Transform3D {
                entity_id: entity_id.to_owned(),
                phase,
                position: transform.position.unwrap_or(glam::Vec3::ZERO),
                rotation: transform.rotation.unwrap_or(glam::Vec3::ZERO),
                scale: transform.scale.unwrap_or(glam::Vec3::ONE),
            });
        }
    }

    /// Gizmo handling for a pointer event; returns whether it took the event.
    fn gizmo_pointer(&self, kind: PointerKind, button: PointerButton, point: Vec2) -> bool {
        enum Outcome {
            Ignored,
            Taken,
            Event(String, TransformPhase, MeshTransform),
        }
        let outcome = self.with(|state| {
            let Some((options, transform)) =
                gizmo_target(state).map(|(options, transform)| (options.clone(), transform))
            else {
                return Outcome::Ignored;
            };
            let origin = transform.position.unwrap_or(glam::Vec3::ZERO);
            match kind {
                PointerKind::Down
                    if button == PointerButton::Left && state.gizmo_drag.is_none() =>
                {
                    match gizmo::hit(&state.camera, options.mode, origin, point) {
                        Some(axis) => {
                            state.gizmo_drag = Some(GizmoDrag::new(axis, point, transform));
                            Outcome::Event(options.target.clone(), TransformPhase::Start, transform)
                        }
                        None => Outcome::Ignored,
                    }
                }
                PointerKind::Move => match &mut state.gizmo_drag {
                    Some(drag) => {
                        let next = gizmo::dragged(&state.camera, &options, drag, point);
                        if let Some(mesh) = state
                            .meshes
                            .iter_mut()
                            .find(|mesh| mesh.entity_id == options.target)
                        {
                            mesh.transform = Some(next);
                        }
                        state.scene.set_transform(&options.target, &next);
                        Outcome::Event(options.target.clone(), TransformPhase::Move, next)
                    }
                    None => {
                        let hover = gizmo::hit(&state.camera, options.mode, origin, point);
                        if hover != state.gizmo_hover {
                            state.gizmo_hover = hover;
                            Outcome::Taken
                        } else {
                            Outcome::Ignored
                        }
                    }
                },
                PointerKind::Up | PointerKind::Cancel => match state.gizmo_drag.take() {
                    Some(_) => {
                        Outcome::Event(options.target.clone(), TransformPhase::End, transform)
                    }
                    None => Outcome::Ignored,
                },
                _ => Outcome::Ignored,
            }
        });
        match outcome {
            Some(Outcome::Event(id, phase, transform)) => {
                self.emit_transform(&id, phase, &transform);
                self.redraw();
                true
            }
            Some(Outcome::Taken) => {
                self.redraw();
                false
            }
            _ => false,
        }
    }

    /// Runs damped camera motion until it settles (OrbitControls damping).
    fn animate(&self) {
        let host = self.host.clone();
        let id = self.id.clone();
        let callbacks = self.callbacks.clone();
        self.with(|state| {
            if state.settle.running() {
                return;
            }
            state
                .settle
                .start(TimerMode::Repeated, Duration::from_millis(16), move || {
                    let view = Viewport3D {
                        host: host.clone(),
                        id: id.clone(),
                        callbacks: callbacks.clone(),
                    };
                    let settling = view.with(|state| {
                        state.camera.update();
                        let settling = state.camera.is_settling();
                        if !settling {
                            state.settle.stop();
                        }
                        settling
                    });
                    view.redraw();
                    if settling != Some(true) {
                        view.with(|state| state.settle.stop());
                    }
                });
        });
    }

    fn handle(&self, event: ViewportEvent) {
        match event {
            ViewportEvent::Resized { width, height, .. } => {
                let first = self.with(|state| {
                    state.size = Size2D::new(width.max(1.0), height.max(1.0));
                    state
                        .camera
                        .set_viewport(state.size.width as f32, state.size.height as f32);
                    let first = !state.sized;
                    state.sized = true;
                    first
                });
                if first == Some(true) {
                    self.fit_all();
                }
                self.redraw();
            }
            ViewportEvent::Wheel {
                delta_y, modifiers, ..
            } => {
                self.with(|state| {
                    state
                        .camera
                        .wheel(delta_y as f32, WheelDeltaMode::Pixel, modifiers.ctrl)
                });
                self.animate();
                self.redraw();
            }
            ViewportEvent::Command { command, .. } => match command.as_str() {
                "fit-all" => self.fit_all(),
                "fit-selection" => self.fit_selection(),
                _ => {}
            },
            ViewportEvent::Pointer {
                kind,
                button,
                x,
                y,
                modifiers,
                ..
            } => {
                let point = Vec2::new(x as f32, y as f32);
                if self.gizmo_pointer(kind, button, point) {
                    return;
                }
                let intercept = self.callbacks.pointer.borrow().clone();
                if let Some(callback) = intercept {
                    let pointer = self
                        .with(|state| {
                            state.gesture.is_none().then(|| Pointer3D {
                                kind,
                                button,
                                screen: point,
                                ray: state.camera.screen_ray(point),
                                modifiers,
                            })
                        })
                        .flatten();
                    if let Some(pointer) = pointer
                        && callback(&pointer)
                    {
                        return;
                    }
                }
                match kind {
                    PointerKind::Down => {
                        self.with(|state| {
                            if state.gesture.is_none() {
                                state.gesture = Some((point, point, button, false));
                            }
                        });
                    }
                    PointerKind::Move => {
                        let moved = self.with(|state| {
                            if let Some((start, last, button, _)) = state.gesture {
                                let delta = point - last;
                                let changed = match button {
                                    PointerButton::Left => state.camera.orbit(delta.x, delta.y),
                                    PointerButton::Right => state.camera.pan(delta.x, delta.y),
                                    PointerButton::Middle => state.camera.dolly_drag(delta.y),
                                    PointerButton::Other => false,
                                };
                                state.gesture = Some((
                                    start,
                                    point,
                                    button,
                                    !super::camera3d::is_click(start, point),
                                ));
                                return Some((changed, false));
                            }
                            if !state.markers.is_empty() {
                                let next = pick_marker(&state.camera, &state.markers, point)
                                    .map(|idx| state.markers[idx].id.clone());
                                if next != state.marker_hover {
                                    state.marker_hover = next;
                                    return Some((false, true));
                                }
                            }
                            None
                        });
                        if let Some(Some((camera_changed, hover_changed))) = moved {
                            if camera_changed {
                                self.animate();
                            }
                            if camera_changed || hover_changed {
                                self.redraw();
                            }
                        }
                    }
                    PointerKind::Up | PointerKind::Cancel => {
                        enum ClickResult {
                            Marker(ArrangementPoint3D),
                            Mesh(Option<Pick3D>),
                        }
                        let click = self.with(|state| {
                            let (start, _, button, moved) = state.gesture.take()?;
                            (kind == PointerKind::Up
                                && button == PointerButton::Left
                                && !moved
                                && super::camera3d::is_click(start, point))
                            .then(|| {
                                if let Some(idx) = pick_marker(&state.camera, &state.markers, point)
                                {
                                    ClickResult::Marker(state.markers[idx].clone())
                                } else {
                                    ClickResult::Mesh(state.camera.pick(&state.scene, point))
                                }
                            })
                        });
                        match click.flatten() {
                            Some(ClickResult::Marker(marker)) => {
                                if let Some(callback) = self.callbacks.marker_pick.borrow().as_ref()
                                {
                                    callback(&marker);
                                }
                            }
                            Some(ClickResult::Mesh(hit)) => {
                                if let Some(callback) = self.callbacks.pick.borrow().as_ref() {
                                    callback(&hit);
                                }
                            }
                            None => {}
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
