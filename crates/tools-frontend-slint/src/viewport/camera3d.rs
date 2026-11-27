//! Orbit camera ported from `controller3d.ts`, which drives a three.js
//! `PerspectiveCamera`/`OrthographicCamera` pair with `OrbitControls`
//! (damping 0.12, screen-space panning, other options at their defaults).
//!
//! Right-handed, +Y up, the camera looks down -Z. Projections map depth to
//! wgpu's 0..1. Screen coordinates are logical pixels from the viewport's
//! top-left corner.
//!
//! Like `OrbitControls`, input accumulates into pending deltas that
//! [`OrbitCamera::update`] applies with damping; call it once per frame.

use super::pick::{Aabb, MeshScene, Sphere};
use super::types::{CameraMode, Pick3D, Ray};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4Swizzles};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Pointer travel in pixels under which a press-release is a pick.
pub const CLICK_SLOP_PX: f32 = 4.0;
pub const DEFAULT_FOV_Y_DEGREES: f32 = 45.0;
pub const DEFAULT_NEAR: f32 = 0.01;
pub const DEFAULT_FAR: f32 = 10000.0;
pub const DEFAULT_ORTHO_HEIGHT: f32 = 10.0;
/// `controls.dampingFactor` in `controller3d.ts`.
pub const DEFAULT_DAMPING_FACTOR: f32 = 0.12;
/// Initial camera position looking at the origin.
pub const DEFAULT_EYE: Vec3 = Vec3::new(6.0, 5.0, 8.0);
/// three.js `_EPS`: the polar-angle margin and the update threshold.
const EPS: f32 = 0.000001;
const MAX_PITCH: f32 = FRAC_PI_2 - EPS;

/// `WheelEvent.deltaMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WheelDeltaMode {
    #[default]
    Pixel,
    Line,
    Page,
}

/// Whether a press at `start` released at `end` counts as a click.
pub fn is_click(start: Vec2, end: Vec2) -> bool {
    start.distance(end) <= CLICK_SLOP_PX
}

/// `OrbitControls._getZoomScale` with `zoomSpeed = 1`.
pub fn zoom_scale(delta: f32) -> f32 {
    0.95f32.powf((delta * 0.01).abs())
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Pending {
    yaw: f32,
    pitch: f32,
    pan: Vec3,
    scale: f32,
}

const NO_PENDING: Pending = Pending {
    yaw: 0.0,
    pitch: 0.0,
    pan: Vec3::ZERO,
    scale: 1.0,
};

/// Orbit camera around `target`.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitCamera {
    pub mode: CameraMode,
    pub target: Vec3,
    /// Eye distance from `target` (`spherical.radius`).
    pub distance: f32,
    /// Azimuth about +Y; 0 puts the eye on the target's +Z side
    /// (`spherical.theta`).
    pub yaw: f32,
    /// Elevation above the XZ plane, kept inside ±(π/2 − 1e-6)
    /// (`π/2 − spherical.phi`).
    pub pitch: f32,
    pub fov_y_degrees: f32,
    pub near: f32,
    pub far: f32,
    /// Visible world height of the orthographic view at zoom 1.
    pub ortho_height: f32,
    /// Orthographic zoom; dolly changes it instead of `distance`.
    pub ortho_zoom: f32,
    /// Viewport size in logical pixels (each at least 1).
    pub viewport: Vec2,
    /// 0 disables damping.
    pub damping_factor: f32,
    pending: Pending,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self::new(CameraMode::Perspective)
    }
}

impl OrbitCamera {
    /// The `controller3d.ts` start state: eye (6, 5, 8) looking at the
    /// origin, 45° fov, near 0.01, far 10000, 1×1 viewport.
    pub fn new(mode: CameraMode) -> Self {
        Self::looking_at(mode, DEFAULT_EYE, Vec3::ZERO)
    }

    /// Camera at `eye` orbiting `target` (`Spherical.setFromVector3`).
    pub fn looking_at(mode: CameraMode, eye: Vec3, target: Vec3) -> Self {
        let offset = eye - target;
        let distance = offset.length();
        let (yaw, pitch) = if distance == 0.0 {
            (0.0, FRAC_PI_2)
        } else {
            (
                offset.x.atan2(offset.z),
                (offset.y / distance).clamp(-1.0, 1.0).asin(),
            )
        };
        Self {
            mode,
            target,
            distance,
            yaw,
            pitch: pitch.clamp(-MAX_PITCH, MAX_PITCH),
            fov_y_degrees: DEFAULT_FOV_Y_DEGREES,
            near: DEFAULT_NEAR,
            far: DEFAULT_FAR,
            ortho_height: DEFAULT_ORTHO_HEIGHT,
            ortho_zoom: 1.0,
            viewport: Vec2::ONE,
            damping_factor: DEFAULT_DAMPING_FACTOR,
            pending: NO_PENDING,
        }
    }

    pub fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport = Vec2::new(width.max(1.0), height.max(1.0));
    }
    pub fn aspect(&self) -> f32 {
        self.viewport.x / self.viewport.y
    }
    fn tan_half_fov(&self) -> f32 {
        (self.fov_y_degrees * PI / 360.0).tan()
    }
    /// Half extents of the orthographic view volume.
    pub fn ortho_half_extents(&self) -> Vec2 {
        let half_height = self.ortho_height / 2.0 / self.ortho_zoom;
        Vec2::new(half_height * self.aspect(), half_height)
    }

    /// Camera-to-world rotation: `-Z` forward, `+Y` up.
    pub fn orientation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }
    pub fn forward(&self) -> Vec3 {
        self.orientation() * Vec3::NEG_Z
    }
    pub fn right(&self) -> Vec3 {
        self.orientation() * Vec3::X
    }
    pub fn up(&self) -> Vec3 {
        self.orientation() * Vec3::Y
    }
    pub fn eye(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        self.target + self.distance * Vec3::new(cos_pitch * sin_yaw, sin_pitch, cos_pitch * cos_yaw)
    }

    /// World-to-view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_to_rh(self.eye(), self.forward(), self.up())
    }
    /// View-to-clip matrix with 0..1 depth.
    pub fn projection_matrix(&self) -> Mat4 {
        match self.mode {
            CameraMode::Perspective => Mat4::perspective_rh(
                self.fov_y_degrees.to_radians(),
                self.aspect(),
                self.near,
                self.far,
            ),
            CameraMode::Orthographic => {
                let half = self.ortho_half_extents();
                Mat4::orthographic_rh(-half.x, half.x, -half.y, half.y, self.near, self.far)
            }
        }
    }
    pub fn view_projection(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }

    /// Normalised device coordinates for a screen point (+Y up).
    pub fn screen_to_ndc(&self, screen: Vec2) -> Vec2 {
        Vec2::new(
            screen.x / self.viewport.x * 2.0 - 1.0,
            1.0 - screen.y / self.viewport.y * 2.0,
        )
    }
    pub fn ndc_to_screen(&self, ndc: Vec2) -> Vec2 {
        Vec2::new(
            (ndc.x + 1.0) / 2.0 * self.viewport.x,
            (1.0 - ndc.y) / 2.0 * self.viewport.y,
        )
    }

    /// `Raycaster.setFromCamera`: from the eye for perspective, from the
    /// camera plane along the view direction for orthographic.
    pub fn ray_from_ndc(&self, ndc: Vec2) -> Ray {
        let (forward, right, up) = (self.forward(), self.right(), self.up());
        match self.mode {
            CameraMode::Perspective => {
                let t = self.tan_half_fov();
                Ray::new(
                    self.eye(),
                    forward + right * (ndc.x * t * self.aspect()) + up * (ndc.y * t),
                )
            }
            CameraMode::Orthographic => {
                let half = self.ortho_half_extents();
                Ray::new(
                    self.eye() + right * (ndc.x * half.x) + up * (ndc.y * half.y),
                    forward,
                )
            }
        }
    }
    pub fn screen_ray(&self, screen: Vec2) -> Ray {
        self.ray_from_ndc(self.screen_to_ndc(screen))
    }
    /// Nearest mesh under a screen point.
    pub fn pick(&self, scene: &MeshScene, screen: Vec2) -> Option<Pick3D> {
        scene.pick(&self.screen_ray(screen))
    }

    /// Clip-space projection divided by w: NDC x/y and 0..1 depth.
    pub fn project(&self, world: Vec3) -> Vec3 {
        let clip = self.view_projection() * world.extend(1.0);
        clip.xyz() / clip.w
    }
    /// Screen position of a world point, `None` behind the camera.
    pub fn world_to_screen(&self, world: Vec3) -> Option<Vec2> {
        let clip = self.view_projection() * world.extend(1.0);
        (clip.w > 0.0).then(|| self.ndc_to_screen(clip.xy() / clip.w))
    }

    // ------------------------------------------------------------ input

    /// Left-drag rotation by a pointer delta (`rotateSpeed = 1`, both axes
    /// scaled by the viewport height). Applies one update, like
    /// `OrbitControls`.
    pub fn orbit(&mut self, dx: f32, dy: f32) -> bool {
        self.pending.yaw -= TAU * dx / self.viewport.y;
        self.pending.pitch += TAU * dy / self.viewport.y;
        self.update()
    }

    /// Right-drag screen-space pan by a pointer delta; the point on the
    /// target plane under the pointer follows it.
    pub fn pan(&mut self, dx: f32, dy: f32) -> bool {
        let (left, up) = match self.mode {
            CameraMode::Perspective => {
                let target_distance = self.distance * self.tan_half_fov();
                (
                    2.0 * dx * target_distance / self.viewport.y,
                    2.0 * dy * target_distance / self.viewport.y,
                )
            }
            CameraMode::Orthographic => {
                let width = self.ortho_height * self.aspect();
                (
                    dx * width / self.ortho_zoom / self.viewport.x,
                    dy * self.ortho_height / self.ortho_zoom / self.viewport.y,
                )
            }
        };
        self.pending.pan += self.right() * -left + self.up() * up;
        self.update()
    }

    /// Scales distance (perspective) or divides zoom (orthographic) by
    /// `scale` < 1 on the next update.
    pub fn dolly_in(&mut self, scale: f32) {
        self.pending.scale *= scale;
    }
    pub fn dolly_out(&mut self, scale: f32) {
        self.pending.scale /= scale;
    }
    /// Middle-drag dolly: dragging down moves away.
    pub fn dolly_drag(&mut self, dy: f32) -> bool {
        if dy > 0.0 {
            self.dolly_out(zoom_scale(dy));
        } else if dy < 0.0 {
            self.dolly_in(zoom_scale(dy));
        }
        self.update()
    }
    /// Mouse wheel: line deltas are 16 px, page deltas 100 px, a trackpad
    /// pinch (ctrl without the key held) ×10. Wheel up zooms in.
    pub fn wheel(&mut self, delta_y: f32, mode: WheelDeltaMode, pinch: bool) -> bool {
        let mut delta = delta_y
            * match mode {
                WheelDeltaMode::Pixel => 1.0,
                WheelDeltaMode::Line => 16.0,
                WheelDeltaMode::Page => 100.0,
            };
        if pinch {
            delta *= 10.0;
        }
        if delta < 0.0 {
            self.dolly_in(zoom_scale(delta));
        } else if delta > 0.0 {
            self.dolly_out(zoom_scale(delta));
        }
        self.update()
    }

    /// Whether damped motion is still pending.
    pub fn is_settling(&self) -> bool {
        self.pending.yaw.abs() > EPS
            || self.pending.pitch.abs() > EPS
            || self.pending.pan.length_squared() > EPS * EPS
    }

    /// `OrbitControls.update`: applies a damped step of pending rotation
    /// and pan and all pending dolly. Returns whether the view changed.
    pub fn update(&mut self) -> bool {
        let (last_eye, last_target, last_orientation) =
            (self.eye(), self.target, self.orientation());
        let damped = self.damping_factor > 0.0;
        let step = if damped { self.damping_factor } else { 1.0 };
        self.yaw += self.pending.yaw * step;
        self.pitch = (self.pitch + self.pending.pitch * step).clamp(-MAX_PITCH, MAX_PITCH);
        self.target += self.pending.pan * step;
        let mut zoom_changed = false;
        if self.mode == CameraMode::Perspective {
            let previous = self.distance;
            self.distance = (self.distance * self.pending.scale).max(0.0);
            zoom_changed = previous != self.distance;
        }
        if damped {
            self.pending.yaw *= 1.0 - step;
            self.pending.pitch *= 1.0 - step;
            self.pending.pan *= 1.0 - step;
        } else {
            self.pending = Pending {
                scale: self.pending.scale,
                ..NO_PENDING
            };
        }
        if self.mode == CameraMode::Orthographic {
            let previous = self.ortho_zoom;
            self.ortho_zoom = (self.ortho_zoom / self.pending.scale).max(0.0);
            zoom_changed = previous != self.ortho_zoom;
        }
        self.pending.scale = 1.0;
        zoom_changed
            || last_eye.distance_squared(self.eye()) > EPS
            || 8.0 * (1.0 - last_orientation.dot(self.orientation())) > EPS
            || last_target.distance_squared(self.target) > EPS
    }

    // ------------------------------------------------------------ framing

    /// Frames a bounding sphere from the current direction (`fit` in
    /// `controller3d.ts`): fits the narrower fov with 15% margin, resets
    /// near/far and orthographic height and zoom.
    pub fn fit_sphere(&mut self, sphere: Sphere) {
        let radius = sphere.radius.max(0.001);
        let vertical = self.fov_y_degrees * PI / 360.0;
        let horizontal = (vertical.tan() * self.aspect()).atan();
        let distance = radius / vertical.min(horizontal).sin() * 1.15;
        self.target = sphere.center;
        self.distance = distance;
        self.near = (distance / 1000.0).max(0.0001);
        self.far = (distance + radius * 100.0).max(100.0);
        self.ortho_zoom = 1.0;
        self.ortho_height = radius * 2.3 / self.aspect().min(1.0);
        self.update();
    }
    /// Frames `bounds`' bounding sphere; `false` (no change) when empty.
    pub fn fit_bounds(&mut self, bounds: &Aabb) -> bool {
        bounds
            .bounding_sphere()
            .map(|sphere| self.fit_sphere(sphere))
            .is_some()
    }
    pub fn fit_all(&mut self, scene: &MeshScene) -> bool {
        self.fit_bounds(&scene.bounds(false))
    }
    pub fn fit_selection(&mut self, scene: &MeshScene) -> bool {
        self.fit_bounds(&scene.bounds(true))
    }

    /// Moves the camera immediately to `eye` looking at `target`, cancelling
    /// any pending damped motion.
    pub fn set_view(&mut self, eye: Vec3, target: Vec3) {
        if !(eye.is_finite() && target.is_finite()) {
            return;
        }
        let offset = eye - target;
        let distance = offset.length();
        let (yaw, pitch) = if distance == 0.0 {
            (0.0, MAX_PITCH)
        } else {
            (
                offset.x.atan2(offset.z),
                (offset.y / distance).clamp(-1.0, 1.0).asin(),
            )
        };
        self.set_orbit(yaw, pitch, distance, target);
    }

    /// Sets orbit parameters directly, cancelling any pending damped motion.
    pub fn set_orbit(&mut self, yaw: f32, pitch: f32, distance: f32, target: Vec3) {
        if !(yaw.is_finite() && pitch.is_finite() && distance.is_finite() && target.is_finite()) {
            return;
        }
        self.target = target;
        self.distance = distance.max(0.0);
        self.yaw = yaw;
        self.pitch = pitch.clamp(-MAX_PITCH, MAX_PITCH);
        if self.mode == CameraMode::Orthographic && self.distance > 0.0 {
            self.ortho_height = 2.0 * self.distance * self.tan_half_fov();
            self.ortho_zoom = 1.0;
        }
        self.pending = NO_PENDING;
    }

    /// Switches projection keeping the apparent size at the target
    /// (`setCamera`). Pending motion is dropped, as the controls are
    /// recreated there.
    pub fn set_mode(&mut self, mode: CameraMode) {
        if self.mode == mode {
            return;
        }
        let tan = self.tan_half_fov();
        match mode {
            CameraMode::Orthographic => self.ortho_height = 2.0 * self.distance * tan,
            CameraMode::Perspective => {
                self.distance = self.ortho_height / self.ortho_zoom / (2.0 * tan)
            }
        }
        self.ortho_zoom = 1.0;
        self.mode = mode;
        self.pending = NO_PENDING;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::types::MeshDescriptor;

    fn close(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    fn settle(camera: &mut OrbitCamera) {
        for _ in 0..400 {
            camera.update();
        }
    }

    #[test]
    fn starts_where_the_react_viewport_does() {
        let camera = OrbitCamera::default();
        assert!(camera.eye().abs_diff_eq(DEFAULT_EYE, 1e-5));
        assert_eq!(camera.target, Vec3::ZERO);
        assert!(camera.forward().abs_diff_eq(-DEFAULT_EYE.normalize(), 1e-6));
        assert_eq!(
            (camera.near, camera.far, camera.fov_y_degrees),
            (0.01, 10000.0, 45.0)
        );
        let mut idle = camera.clone();
        assert!(!idle.update());
    }

    #[test]
    fn view_matrix_is_right_handed_y_up_looking_down_negative_z() {
        let camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(3.0, 4.0, 5.0),
            Vec3::new(1.0, 1.0, 1.0),
        );
        let view = camera.view_matrix();
        assert!(
            view.transform_point3(camera.eye())
                .abs_diff_eq(Vec3::ZERO, 1e-5)
        );
        assert!(
            view.transform_point3(camera.target)
                .abs_diff_eq(Vec3::new(0.0, 0.0, -camera.distance), 1e-5)
        );
        assert!(
            view.transform_vector3(camera.right())
                .abs_diff_eq(Vec3::X, 1e-6)
        );
        assert!(
            view.transform_vector3(camera.up())
                .abs_diff_eq(Vec3::Y, 1e-6)
        );
        // Up has no sideways tilt and right stays horizontal.
        assert!(close(camera.right().y, 0.0, 1e-6));
        assert!(camera.up().y > 0.0);
        assert!(close(
            camera.right().cross(camera.up()).dot(-camera.forward()),
            1.0,
            1e-6
        ));
        // Agrees with glam's look_at.
        assert!(view.abs_diff_eq(Mat4::look_at_rh(camera.eye(), camera.target, Vec3::Y), 1e-5));
    }

    #[test]
    fn perspective_projection_uses_zero_to_one_depth() {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::ZERO,
        );
        camera.set_viewport(200.0, 100.0);
        camera.near = 1.0;
        camera.far = 100.0;
        assert!(close(camera.project(Vec3::new(0.0, 0.0, 9.0)).z, 0.0, 1e-6));
        assert!(close(
            camera.project(Vec3::new(0.0, 0.0, -90.0)).z,
            1.0,
            1e-5
        ));
        // A point at the top edge of the fov at the target plane.
        let top = 10.0 * (22.5f32).to_radians().tan();
        assert!(
            camera
                .project(Vec3::new(0.0, top, 0.0))
                .abs_diff_eq(Vec3::new(0.0, 1.0, camera.project(Vec3::ZERO).z), 1e-5)
        );
        let right = top * 2.0;
        assert!(close(
            camera.project(Vec3::new(right, 0.0, 0.0)).x,
            1.0,
            1e-5
        ));
        assert_eq!(
            camera.world_to_screen(Vec3::new(0.0, 0.0, 20.0)),
            None,
            "behind the eye"
        );
        assert!(
            camera
                .world_to_screen(Vec3::new(0.0, top, 0.0))
                .unwrap()
                .abs_diff_eq(Vec2::new(100.0, 0.0), 1e-3)
        );
    }

    #[test]
    fn orthographic_projection_uses_ortho_height_and_zoom() {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Orthographic,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::ZERO,
        );
        camera.set_viewport(300.0, 100.0);
        camera.ortho_height = 4.0;
        camera.near = 1.0;
        camera.far = 11.0;
        assert!(
            camera
                .project(Vec3::new(6.0, 2.0, 9.0))
                .abs_diff_eq(Vec3::new(1.0, 1.0, 0.0), 1e-6)
        );
        assert!(
            camera
                .project(Vec3::new(-6.0, -2.0, -1.0))
                .abs_diff_eq(Vec3::new(-1.0, -1.0, 1.0), 1e-6)
        );
        camera.ortho_zoom = 2.0;
        assert!(
            camera
                .project(Vec3::new(3.0, 1.0, 0.0))
                .truncate()
                .abs_diff_eq(Vec2::ONE, 1e-6)
        );
    }

    #[test]
    fn screen_rays_pass_through_projected_points() {
        for mode in [CameraMode::Perspective, CameraMode::Orthographic] {
            let mut camera = OrbitCamera::new(mode);
            camera.set_viewport(640.0, 360.0);
            camera.near = 0.1;
            camera.far = 100.0;
            let center = camera.screen_ray(Vec2::new(320.0, 180.0));
            assert!(
                center.direction.abs_diff_eq(camera.forward(), 1e-6),
                "{mode:?}"
            );
            for world in [
                Vec3::new(1.0, 2.0, -0.5),
                Vec3::new(-2.0, 0.3, 1.5),
                Vec3::ZERO,
            ] {
                let screen = camera.world_to_screen(world).unwrap();
                let ray = camera.screen_ray(screen);
                let to_point = world - ray.origin;
                let off_ray = to_point - ray.direction * to_point.dot(ray.direction);
                assert!(
                    off_ray.length() < 1e-4,
                    "{mode:?} {world} misses by {}",
                    off_ray.length()
                );
                assert!(to_point.dot(ray.direction) > 0.0);
            }
            if mode == CameraMode::Orthographic {
                assert!(
                    center.origin.abs_diff_eq(camera.eye(), 1e-5),
                    "ortho rays start on the camera plane"
                );
            }
        }
        assert!(is_click(Vec2::ZERO, Vec2::new(3.0, 2.0)));
        assert!(!is_click(Vec2::ZERO, Vec2::new(3.0, 3.0)));
    }

    #[test]
    fn picks_the_mesh_under_the_cursor() {
        // scene3d.test.ts: PerspectiveCamera(45, 1, 0.1, 100) at z = 5.
        let mut scene = MeshScene::new();
        let triangle = MeshDescriptor {
            entity_id: "panel".into(),
            revision: 7.into(),
            positions: vec![-1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 0.0, 1.0, 0.0],
            ..Default::default()
        };
        scene.update(&[triangle]).unwrap();
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
        );
        camera.set_viewport(100.0, 100.0);
        let hit = camera.pick(&scene, Vec2::new(50.0, 50.0)).unwrap();
        assert_eq!((hit.entity_id.as_str(), hit.face_index), ("panel", Some(0)));
        assert!(hit.point.abs_diff_eq(Vec3::ZERO, 1e-6));
        assert_eq!(camera.pick(&scene, Vec2::new(2.0, 2.0)), None);
        camera.set_mode(CameraMode::Orthographic);
        assert!(camera.pick(&scene, Vec2::new(50.0, 50.0)).is_some());
    }

    #[test]
    fn orbit_drag_turns_by_a_full_circle_per_viewport_height_with_damping() {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
        );
        camera.set_viewport(400.0, 200.0);
        assert!(camera.orbit(50.0, 0.0));
        // First update applies dampingFactor of the delta.
        assert!(close(camera.yaw, -TAU * 0.25 * 0.12, 1e-6));
        assert!(camera.is_settling());
        settle(&mut camera);
        assert!(!camera.is_settling());
        assert!(close(camera.yaw, -TAU * 0.25, 1e-4), "{}", camera.yaw);
        // Dragging right swings the eye towards -X, around the target.
        assert!(
            camera.eye().abs_diff_eq(Vec3::new(-5.0, 0.0, 0.0), 1e-3),
            "{}",
            camera.eye()
        );
        assert!(close(camera.eye().distance(camera.target), 5.0, 1e-5));
        // Dragging down raises the eye; pitch stops short of the pole.
        camera.orbit(0.0, 1000.0);
        settle(&mut camera);
        assert!(close(camera.pitch, MAX_PITCH, 1e-6));
        assert!(camera.eye().y > 4.99);
        camera.orbit(0.0, -5000.0);
        settle(&mut camera);
        assert!(close(camera.pitch, -MAX_PITCH, 1e-6));
    }

    #[test]
    fn without_damping_motion_applies_at_once() {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
        );
        camera.damping_factor = 0.0;
        camera.set_viewport(100.0, 100.0);
        camera.orbit(25.0, 0.0);
        assert!(close(camera.yaw, -FRAC_PI_2, 1e-6));
        assert!(!camera.is_settling());
        assert!(!camera.update());
    }

    #[test]
    fn panning_keeps_the_target_plane_under_the_pointer() {
        for mode in [CameraMode::Perspective, CameraMode::Orthographic] {
            let mut camera = OrbitCamera::new(mode);
            camera.set_viewport(800.0, 600.0);
            let anchor = camera.target + camera.right() * 0.7 - camera.up() * 0.4;
            let before = camera.world_to_screen(anchor).unwrap();
            camera.pan(40.0, -25.0);
            settle(&mut camera);
            let after = camera.world_to_screen(anchor).unwrap();
            assert!(
                (after - before).abs_diff_eq(Vec2::new(40.0, -25.0), 0.05),
                "{mode:?}: {}",
                after - before
            );
        }
    }

    #[test]
    fn wheel_dolly_is_immediate_and_matches_orbit_controls() {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::ZERO,
        );
        assert!(camera.wheel(-100.0, WheelDeltaMode::Pixel, false));
        assert!(close(camera.distance, 9.5, 1e-5));
        camera.wheel(3.0, WheelDeltaMode::Line, false);
        assert!(close(camera.distance, 9.5 / 0.95f32.powf(0.48), 1e-4));
        camera.wheel(1.0, WheelDeltaMode::Page, false);
        assert!(close(
            camera.distance,
            9.5 / 0.95f32.powf(0.48) / 0.95,
            1e-4
        ));
        let before = camera.distance;
        camera.wheel(-10.0, WheelDeltaMode::Pixel, true);
        assert!(close(camera.distance, before * 0.95, 1e-4));
        assert!(!camera.wheel(0.0, WheelDeltaMode::Pixel, false));
        let before = camera.distance;
        camera.dolly_drag(100.0);
        assert!(close(camera.distance, before / 0.95, 1e-4));

        camera.set_mode(CameraMode::Orthographic);
        let distance = camera.distance;
        camera.wheel(-100.0, WheelDeltaMode::Pixel, false);
        assert!(close(camera.ortho_zoom, 1.0 / 0.95, 1e-6));
        assert_eq!(
            camera.distance, distance,
            "orthographic dolly zooms instead of moving"
        );
    }

    #[test]
    fn fit_frames_the_bounding_sphere_from_the_current_direction() {
        let mut scene = MeshScene::new();
        let cube_corner = MeshDescriptor {
            entity_id: "a".into(),
            positions: vec![1.0, 2.0, 3.0, 5.0, 2.0, 3.0, 5.0, 6.0, 7.0],
            ..Default::default()
        };
        let mut camera = OrbitCamera::default();
        assert!(
            !camera.fit_all(&scene),
            "empty scenes leave the camera alone"
        );
        assert_eq!(camera.target, Vec3::ZERO);
        scene.update(&[cube_corner]).unwrap();
        assert!(!camera.fit_selection(&scene));
        camera.set_viewport(400.0, 200.0);
        let direction = -camera.forward();
        assert!(camera.fit_all(&scene));
        let radius = Vec3::splat(4.0).length() / 2.0;
        let vertical = 22.5f32.to_radians();
        let expected = radius / vertical.sin() * 1.15;
        assert!(camera.target.abs_diff_eq(Vec3::new(3.0, 4.0, 5.0), 1e-5));
        assert!(close(camera.distance, expected, 1e-4));
        assert!((-camera.forward()).abs_diff_eq(direction, 1e-5));
        assert!(close(camera.near, expected / 1000.0, 1e-7));
        assert!(close(
            camera.far,
            100.0f32.max(expected + radius * 100.0),
            1e-3
        ));
        assert!(close(camera.ortho_height, radius * 2.3, 1e-5));
        // Tall viewports fit the horizontal fov and grow the ortho height.
        camera.set_viewport(100.0, 400.0);
        camera.fit_all(&scene);
        let horizontal = (vertical.tan() * 0.25).atan();
        assert!(close(
            camera.distance,
            radius / horizontal.sin() * 1.15,
            1e-3
        ));
        assert!(close(camera.ortho_height, radius * 2.3 / 0.25, 1e-4));
        // The whole sphere is on screen in both modes.
        for mode in [CameraMode::Perspective, CameraMode::Orthographic] {
            camera.set_mode(mode);
            camera.fit_all(&scene);
            for axis in [
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::NEG_X,
                Vec3::NEG_Y,
                Vec3::NEG_Z,
            ] {
                let p = camera.project(camera.target + axis * radius);
                assert!(
                    p.x.abs() <= 1.0 && p.y.abs() <= 1.0 && (0.0..=1.0).contains(&p.z),
                    "{mode:?} {axis}: {p}"
                );
            }
        }
        // Selection fits only the selected entity.
        scene.set_selection(&["a"]);
        assert!(camera.fit_selection(&scene));
        // Degenerate bounds use a minimum radius.
        let mut camera = OrbitCamera::default();
        camera.fit_sphere(Sphere {
            center: Vec3::ONE,
            radius: 0.0,
        });
        assert!(close(camera.distance, 0.001 / vertical.sin() * 1.15, 1e-6));
    }

    #[test]
    fn switching_projection_keeps_the_apparent_size() {
        let mut camera = OrbitCamera::looking_at(
            CameraMode::Perspective,
            Vec3::new(0.0, 0.0, 8.0),
            Vec3::ZERO,
        );
        camera.set_viewport(300.0, 200.0);
        let tan = 22.5f32.to_radians().tan();
        camera.set_mode(CameraMode::Orthographic);
        assert!(close(camera.ortho_height, 2.0 * 8.0 * tan, 1e-5));
        let edge = Vec3::new(0.0, 8.0 * tan, 0.0);
        assert!(close(camera.project(edge).y, 1.0, 1e-5));
        camera.wheel(-100.0, WheelDeltaMode::Pixel, false);
        camera.orbit(10.0, 0.0);
        camera.set_mode(CameraMode::Perspective);
        assert!(!camera.is_settling(), "switching drops pending motion");
        assert!(close(camera.distance, 8.0 * 0.95, 1e-4));
        assert_eq!(camera.ortho_zoom, 1.0);
        camera.set_mode(CameraMode::Perspective);
        assert!(close(camera.distance, 8.0 * 0.95, 1e-4));
    }

    #[test]
    fn set_view_and_set_orbit_cover_cardinal_presets_and_cancel_damping() {
        let mut camera = OrbitCamera::new(CameraMode::Perspective);
        camera.set_viewport(400.0, 200.0);
        camera.orbit(40.0, 20.0);
        assert!(camera.is_settling());

        let target = Vec3::new(0.0, 1.0, 0.0);
        // Front (+Z looking -Z)
        camera.set_view(target + Vec3::new(0.0, 0.0, 3.0), target);
        assert!(!camera.is_settling());
        assert!(camera.eye().abs_diff_eq(Vec3::new(0.0, 1.0, 3.0), 1e-5));
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_Z, 1e-5));
        assert_eq!(camera.viewport, Vec2::new(400.0, 200.0));

        // Back (-Z looking +Z)
        camera.set_view(target + Vec3::new(0.0, 0.0, -3.0), target);
        assert!(camera.eye().abs_diff_eq(Vec3::new(0.0, 1.0, -3.0), 1e-5));
        assert!(camera.forward().abs_diff_eq(Vec3::Z, 1e-5));

        // Right (+X looking -X) and Left (-X looking +X)
        camera.set_view(target + Vec3::new(3.0, 0.0, 0.0), target);
        assert!(camera.eye().abs_diff_eq(Vec3::new(3.0, 1.0, 0.0), 1e-5));
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_X, 1e-5));
        camera.set_view(target + Vec3::new(-3.0, 0.0, 0.0), target);
        assert!(camera.eye().abs_diff_eq(Vec3::new(-3.0, 1.0, 0.0), 1e-5));
        assert!(camera.forward().abs_diff_eq(Vec3::X, 1e-5));

        // Top (+Y looking -Y): stays finite and well-conditioned near the pole.
        camera.set_view(target + Vec3::new(0.0, 3.0, 0.0), target);
        assert!(camera.eye().abs_diff_eq(Vec3::new(0.0, 4.0, 0.0), 1e-4));
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_Y, 1e-4));
        assert!(camera.view_projection().is_finite());

        // Direct set_orbit + orthographic height update + non-finite guard.
        camera.set_mode(CameraMode::Orthographic);
        camera.set_orbit(FRAC_PI_2, 0.0, 5.0, Vec3::ZERO);
        assert!(camera.eye().abs_diff_eq(Vec3::new(5.0, 0.0, 0.0), 1e-5));
        assert!(close(
            camera.ortho_height,
            2.0 * 5.0 * 22.5f32.to_radians().tan(),
            1e-5
        ));
        let before = camera.clone();
        camera.set_view(Vec3::NAN, Vec3::ZERO);
        camera.set_orbit(f32::INFINITY, 0.0, 5.0, Vec3::ZERO);
        assert_eq!(camera, before);
    }
}
