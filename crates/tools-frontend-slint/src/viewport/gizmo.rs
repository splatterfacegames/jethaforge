//! The Viewport3D transform gizmo (`Gizmo3DOptions` / `Transform3D` in
//! `packages/viewports/src/types.ts`): translate arrows and rotate rings
//! along the world axes, a constant size on screen, drawn over the scene.
//! Dragging a handle moves the target mesh live and reports start, move and
//! end with its local TRS; the app decides whether `End` commits.

use glam::{EulerRot, Quat, Vec2, Vec3};

use super::camera3d::OrbitCamera;
use super::types::MeshTransform;

/// Handles are about this many pixels long (or across, for rings).
pub const HANDLE_PX: f32 = 80.0;
/// Pointer distance that grabs a handle.
pub const GRAB_PX: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoMode {
    Translate,
    Rotate,
}

/// `Gizmo3DOptions`: the published mesh the gizmo manipulates, the mode and
/// optional snapping (world units / degrees).
#[derive(Clone, Debug, PartialEq)]
pub struct GizmoOptions {
    pub target: String,
    pub mode: GizmoMode,
    pub snap_translation: Option<f32>,
    pub snap_rotation_degrees: Option<f32>,
}

impl GizmoOptions {
    pub fn new(target: impl Into<String>, mode: GizmoMode) -> Self {
        Self {
            target: target.into(),
            mode,
            snap_translation: None,
            snap_rotation_degrees: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformPhase {
    Start,
    Move,
    End,
}

/// `Transform3D`: the gizmo drag stream with the entity's local TRS
/// (rotation as XYZ Euler radians, like `MeshDescriptor.transform`).
#[derive(Clone, Debug, PartialEq)]
pub struct Transform3D {
    pub entity_id: String,
    pub phase: TransformPhase,
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}

pub(crate) const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// Axis colours (three.js TransformControls) and the active highlight.
pub(crate) const AXIS_COLORS: [u32; 3] = [0xff3653, 0x8adb00, 0x2c8fff];
pub(crate) const ACTIVE_COLOR: u32 = 0xffff00;

/// World length of a handle at `origin` (constant size on screen).
pub(crate) fn handle_length(camera: &OrbitCamera, origin: Vec3) -> f32 {
    let (Some(a), Some(b)) = (
        camera.world_to_screen(origin),
        camera.world_to_screen(origin + camera.right()),
    ) else {
        return 1.0;
    };
    let per_unit = a.distance(b);
    if per_unit > 1e-6 {
        HANDLE_PX / per_unit
    } else {
        1.0
    }
}

/// World-space line segments of the handle for `axis`.
pub(crate) fn handle_segments(
    mode: GizmoMode,
    axis: usize,
    origin: Vec3,
    length: f32,
) -> Vec<[Vec3; 2]> {
    let direction = AXES[axis];
    match mode {
        GizmoMode::Translate => {
            let tip = origin + direction * length;
            // Shaft plus a small arrowhead in the plane with the next axis.
            let side = AXES[(axis + 1) % 3] * length * 0.08;
            let back = tip - direction * length * 0.18;
            vec![[origin, tip], [tip, back + side], [tip, back - side]]
        }
        GizmoMode::Rotate => {
            let (u, v) = (AXES[(axis + 1) % 3], AXES[(axis + 2) % 3]);
            let radius = length * 0.75;
            let point = |i: usize| {
                let angle = std::f32::consts::TAU * i as f32 / 48.0;
                origin + (u * angle.cos() + v * angle.sin()) * radius
            };
            (0..48).map(|i| [point(i), point(i + 1)]).collect()
        }
    }
}

fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 {
        ((point - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + ab * t)
}

/// The handle under `pointer`, if any.
pub(crate) fn hit(
    camera: &OrbitCamera,
    mode: GizmoMode,
    origin: Vec3,
    pointer: Vec2,
) -> Option<usize> {
    let length = handle_length(camera, origin);
    (0..3)
        .filter_map(|axis| {
            let distance = handle_segments(mode, axis, origin, length)
                .iter()
                .filter_map(|[a, b]| {
                    Some(distance_to_segment(
                        pointer,
                        camera.world_to_screen(*a)?,
                        camera.world_to_screen(*b)?,
                    ))
                })
                .fold(f32::INFINITY, f32::min);
            (distance <= GRAB_PX).then_some((axis, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(axis, _)| axis)
}

/// A drag in progress.
#[derive(Clone, Debug)]
pub(crate) struct GizmoDrag {
    pub axis: usize,
    pub start_pointer: Vec2,
    pub start: MeshTransform,
    /// Rotate: the last pointer position used and the screen angle turned
    /// since the start, unwrapped (so crossing the ring's left side doesn't
    /// jump by a full turn, and drags past half a turn keep going).
    last_pointer: Vec2,
    turned: f32,
}

impl GizmoDrag {
    pub fn new(axis: usize, pointer: Vec2, start: MeshTransform) -> Self {
        Self {
            axis,
            start_pointer: pointer,
            start,
            last_pointer: pointer,
            turned: 0.0,
        }
    }
}

/// `angle` wrapped into (-pi, pi].
fn wrap_angle(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI {
        wrapped + TAU
    } else {
        wrapped
    }
}

fn snap(value: f32, step: Option<f32>) -> f32 {
    match step {
        Some(step) if step > 0.0 => (value / step).round() * step,
        _ => value,
    }
}

/// The transform for the pointer at `pointer` during `drag`.
pub(crate) fn dragged(
    camera: &OrbitCamera,
    options: &GizmoOptions,
    drag: &mut GizmoDrag,
    pointer: Vec2,
) -> MeshTransform {
    let position = drag.start.position.unwrap_or(Vec3::ZERO);
    let rotation = drag.start.rotation.unwrap_or(Vec3::ZERO);
    let axis = AXES[drag.axis];
    let mut result = MeshTransform {
        position: Some(position),
        rotation: Some(rotation),
        scale: Some(drag.start.scale.unwrap_or(Vec3::ONE)),
    };
    let length = handle_length(camera, position);
    let (Some(center), Some(tip)) = (
        camera.world_to_screen(position),
        camera.world_to_screen(position + axis * length),
    ) else {
        return result;
    };
    match options.mode {
        GizmoMode::Translate => {
            let screen_axis = tip - center;
            if screen_axis.length_squared() < 1e-6 {
                return result;
            }
            let along = (pointer - drag.start_pointer).dot(screen_axis)
                / screen_axis.length_squared()
                * length;
            let mut moved = position + axis * along;
            moved[drag.axis] = snap(moved[drag.axis], options.snap_translation);
            result.position = Some(moved);
        }
        GizmoMode::Rotate => {
            let (from, to) = (drag.last_pointer - center, pointer - center);
            if from.length_squared() >= 1.0 && to.length_squared() >= 1.0 {
                drag.turned += wrap_angle(to.y.atan2(to.x) - from.y.atan2(from.x));
                drag.last_pointer = pointer;
            }
            // Screen y points down: a visually counter-clockwise turn is a
            // negative screen angle, and positive about an axis that faces us.
            let mut angle = -drag.turned;
            if axis.dot(camera.eye() - position) < 0.0 {
                angle = -angle;
            }
            let angle = snap(angle.to_degrees(), options.snap_rotation_degrees).to_radians();
            let start = super::types::quat_from_euler_xyz(rotation);
            let turned = Quat::from_axis_angle(axis, angle) * start;
            let (x, y, z) = turned.to_euler(EulerRot::XYZ);
            result.rotation = Some(Vec3::new(x, y, z));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::types::{CameraMode, quat_from_euler_xyz};

    fn camera() -> OrbitCamera {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::ZERO,
        );
        camera.set_viewport(400.0, 300.0);
        camera
    }

    #[test]
    fn euler_order_round_trips_with_the_mesh_convention() {
        let rotation = Vec3::new(0.3, -0.7, 1.1);
        let (x, y, z) = quat_from_euler_xyz(rotation).to_euler(EulerRot::XYZ);
        assert!(
            (Vec3::new(x, y, z) - rotation).length() < 1e-5,
            "{x} {y} {z}"
        );
    }

    #[test]
    fn handles_are_constant_size_and_hit_on_screen() {
        let camera = camera();
        let length = handle_length(&camera, Vec3::ZERO);
        let tip = camera.world_to_screen(Vec3::X * length).unwrap();
        let center = camera.world_to_screen(Vec3::ZERO).unwrap();
        assert!((tip.distance(center) - HANDLE_PX).abs() < 0.5);
        // Halfway along the X arrow grabs X; empty space grabs nothing.
        assert_eq!(
            hit(
                &camera,
                GizmoMode::Translate,
                Vec3::ZERO,
                center.lerp(tip, 0.5)
            ),
            Some(0)
        );
        assert_eq!(
            hit(
                &camera,
                GizmoMode::Translate,
                Vec3::ZERO,
                center + Vec2::new(-60.0, 60.0)
            ),
            None
        );
    }

    #[test]
    fn dragging_an_arrow_moves_along_its_axis_with_snapping() {
        let camera = camera();
        let center = camera.world_to_screen(Vec3::ZERO).unwrap();
        let mut drag = GizmoDrag::new(0, center, MeshTransform::default());
        let mut options = GizmoOptions::new("box", GizmoMode::Translate);
        // Moving the pointer a full handle length moves one handle length in X.
        let length = handle_length(&camera, Vec3::ZERO);
        let moved = dragged(
            &camera,
            &options,
            &mut drag,
            center + Vec2::new(HANDLE_PX, 7.0),
        )
        .position
        .unwrap();
        assert!(
            (moved.x - length).abs() < 1e-3 && moved.y.abs() < 1e-6 && moved.z.abs() < 1e-6,
            "{moved}"
        );
        options.snap_translation = Some(0.5);
        let snapped = dragged(
            &camera,
            &options,
            &mut drag,
            center + Vec2::new(HANDLE_PX, 0.0),
        )
        .position
        .unwrap();
        assert!((snapped.x / 0.5).fract().abs() < 1e-6);
    }

    #[test]
    fn dragging_a_ring_rotates_about_its_axis() {
        let camera = camera();
        let center = camera.world_to_screen(Vec3::ZERO).unwrap();
        let mut drag = GizmoDrag::new(2, center + Vec2::new(60.0, 0.0), MeshTransform::default());
        let mut options = GizmoOptions::new("box", GizmoMode::Rotate);
        options.snap_rotation_degrees = Some(15.0);
        // A quarter turn counter-clockwise on screen, about +Z (which faces the camera).
        let rotation = dragged(&camera, &options, &mut drag, center + Vec2::new(0.0, -60.0))
            .rotation
            .unwrap();
        assert!(
            (rotation.z - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
            "{rotation}"
        );
        assert!(rotation.x.abs() < 1e-5 && rotation.y.abs() < 1e-5);
    }

    #[test]
    fn crossing_the_rings_left_side_does_not_jump() {
        let camera = camera();
        let center = camera.world_to_screen(Vec3::ZERO).unwrap();
        let mut options = GizmoOptions::new("box", GizmoMode::Rotate);
        options.snap_rotation_degrees = Some(25.0);
        // About 2 degrees across the -x ray: snaps to no rotation, not 10 degrees.
        let mut drag = GizmoDrag::new(2, center + Vec2::new(-60.0, -1.0), MeshTransform::default());
        let rotation = dragged(&camera, &options, &mut drag, center + Vec2::new(-60.0, 1.0))
            .rotation
            .unwrap();
        assert!(rotation.length() < 1e-5, "{rotation}");
        // Past half a turn keeps turning: three quarters counter-clockwise
        // is 270 degrees about +Z.
        options.snap_rotation_degrees = None;
        let mut drag = GizmoDrag::new(2, center + Vec2::new(60.0, 0.0), MeshTransform::default());
        for step in [
            Vec2::new(0.0, -60.0),
            Vec2::new(-60.0, 0.0),
            Vec2::new(0.0, 60.0),
        ] {
            dragged(&camera, &options, &mut drag, center + step);
        }
        assert!(
            (drag.turned + 1.5 * std::f32::consts::PI).abs() < 1e-4,
            "{}",
            drag.turned
        );
    }
}
