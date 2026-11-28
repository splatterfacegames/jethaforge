//! Viewport behaviour, after `viewports.test.tsx`. Rendering needs a GPU;
//! the tests skip without one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;
use crate::gpu::GpuOptions;
use crate::viewport::types::{MeshIndices, Revision};

#[derive(Clone, Default)]
struct Sink {
    frames: Rc<RefCell<Vec<FrameView>>>,
    redraws: Rc<Cell<u32>>,
}

impl ViewportSink for Sink {
    fn publish(&self, frames: &[FrameView]) {
        *self.frames.borrow_mut() = frames.to_vec();
    }
    fn scale_factor(&self) -> f32 {
        1.0
    }
    fn request_redraw(&self) {
        self.redraws.set(self.redraws.get() + 1);
    }
}

fn host() -> Option<(ViewportHost, Sink)> {
    thread_local!(static PLATFORM: () = i_slint_backend_testing::init_no_event_loop());
    PLATFORM.with(|_| ());
    let gpu = match GpuContext::new(&GpuOptions::default()) {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("skipping viewport test: {error}");
            return None;
        }
    };
    let sink = Sink::default();
    Some((ViewportHost::new(gpu, sink.clone()), sink))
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

fn pointer(id: &str, kind: i32, button: i32, x: f64, y: f64) -> ViewportEvent {
    ViewportEvent::pointer(id, kind, button, x, y, 0)
}

#[test]
fn the_2d_viewport_fits_on_first_layout_and_publishes_its_frame() {
    let Some((host, sink)) = host() else { return };
    let view = host.add_2d("plan");
    view.set_paths(vec![square("a", 0.0, 0.0, 100.0)]);
    host.handle(ViewportEvent::Resized {
        id: "plan".into(),
        width: 400.0,
        height: 300.0,
    });
    host.flush();
    let camera = view.camera();
    // fitBounds2D centres the square with padding.
    let center = view.world_to_screen(Point2D::new(50.0, 50.0)).unwrap();
    assert!(
        (center.x - 200.0).abs() < 1e-6 && (center.y - 150.0).abs() < 1e-6,
        "{camera:?}"
    );
    let frame = sink.frames.borrow()[0].clone();
    assert_eq!(frame.id, "plan");
    assert!(frame.image.size().width == 400);
    assert!(frame.hint.starts_with("+X right / +Y down · Grid "));
    assert!(sink.redraws.get() > 0);
    assert!(host.last_render_time("plan").is_some());
}

#[test]
fn wheel_zooms_about_the_cursor_and_right_drag_pans() {
    let Some((host, _)) = host() else { return };
    let view = host.add_2d("plan");
    view.set_paths(vec![square("a", 0.0, 0.0, 100.0)]);
    host.handle(ViewportEvent::Resized {
        id: "plan".into(),
        width: 400.0,
        height: 300.0,
    });
    let cursor = Point2D::new(120.0, 80.0);
    let under = view.screen_to_world(cursor).unwrap();
    host.handle(ViewportEvent::Wheel {
        id: "plan".into(),
        delta_y: -200.0,
        x: cursor.x,
        y: cursor.y,
        modifiers: Modifiers::default(),
    });
    let after = view.world_to_screen(under).unwrap();
    assert!((after.x - cursor.x).abs() < 1e-6 && (after.y - cursor.y).abs() < 1e-6);
    assert!(view.camera().zoom > 1.0);
    let before = view.camera();
    host.handle(pointer("plan", 0, 2, 10.0, 10.0));
    host.handle(pointer("plan", 1, 2, 40.0, 25.0));
    host.handle(pointer("plan", 2, 2, 40.0, 25.0));
    let panned = view.camera();
    assert!((panned.x - before.x - 30.0).abs() < 1e-9 && (panned.y - before.y - 15.0).abs() < 1e-9);
}

#[test]
fn clicks_pick_drags_report_phases_and_the_draw_tool_reports_points() {
    let Some((host, _)) = host() else { return };
    let view = host.add_2d("plan");
    view.set_paths(vec![square("a", 0.0, 0.0, 100.0)]);
    host.handle(ViewportEvent::Resized {
        id: "plan".into(),
        width: 400.0,
        height: 300.0,
    });
    let picks = Rc::new(RefCell::new(Vec::new()));
    let log = picks.clone();
    view.on_pick(move |hit| {
        log.borrow_mut()
            .push(hit.as_ref().map(|hit| hit.entity_id.clone()))
    });
    let phases = Rc::new(RefCell::new(Vec::new()));
    let log = phases.clone();
    view.on_drag(move |drag| log.borrow_mut().push(drag.phase));
    let inside = view.world_to_screen(Point2D::new(50.0, 50.0)).unwrap();
    host.handle(pointer("plan", 0, 0, inside.x, inside.y));
    host.handle(pointer("plan", 2, 0, inside.x + 1.0, inside.y));
    assert_eq!(*picks.borrow(), [Some("a".to_owned())]);
    host.handle(pointer("plan", 0, 0, 5.0, 5.0));
    host.handle(pointer("plan", 2, 0, 5.0, 5.0));
    assert_eq!(picks.borrow().last().cloned(), Some(None));
    // A drag reports start, move, end and does not pick.
    phases.borrow_mut().clear();
    host.handle(pointer("plan", 0, 0, inside.x, inside.y));
    host.handle(pointer("plan", 1, 0, inside.x + 20.0, inside.y));
    host.handle(pointer("plan", 2, 0, inside.x + 20.0, inside.y));
    assert_eq!(
        *phases.borrow(),
        [DragPhase::Start, DragPhase::Move, DragPhase::End]
    );
    assert_eq!(picks.borrow().len(), 2);
    // Draw tool: clicks are points.
    let points = Rc::new(Cell::new(0));
    let count = points.clone();
    view.on_point(move |_| count.set(count.get() + 1));
    view.set_tool(Tool2D::Draw);
    host.handle(pointer("plan", 0, 0, 30.0, 30.0));
    host.handle(pointer("plan", 2, 0, 30.0, 30.0));
    assert_eq!(points.get(), 1);
}

#[test]
fn invalid_paths_show_the_error_banner() {
    let Some((host, sink)) = host() else { return };
    let view = host.add_2d("plan");
    let errors = Rc::new(RefCell::new(Vec::new()));
    let log = errors.clone();
    view.on_error(move |error| log.borrow_mut().push(error.clone()));
    view.set_paths(vec![PathDescriptor {
        entity_id: String::new(),
        ..Default::default()
    }]);
    host.flush();
    assert_eq!(errors.borrow().len(), 1);
    assert!(sink.frames.borrow()[0].error.starts_with("2D viewport: "));
}

fn cube(id: &str) -> MeshDescriptor {
    // Two triangles facing +Z at z = 0.5 are enough to pick.
    MeshDescriptor {
        entity_id: id.into(),
        revision: Revision::Number(1.0),
        positions: vec![
            -1.0, -1.0, 0.5, 1.0, -1.0, 0.5, 1.0, 1.0, 0.5, -1.0, 1.0, 0.5,
        ],
        indices: Some(MeshIndices::U16(vec![0, 1, 2, 0, 2, 3])),
        ..Default::default()
    }
}

#[test]
fn the_3d_viewport_fits_orbits_and_picks() {
    let Some((host, sink)) = host() else { return };
    let view = host.add_3d("model");
    view.set_meshes(vec![cube("box")]);
    host.handle(ViewportEvent::Resized {
        id: "model".into(),
        width: 320.0,
        height: 240.0,
    });
    host.flush();
    let frame = sink.frames.borrow()[0].clone();
    assert_eq!(
        frame.hint,
        "X / +Y up / −Z forward · Drag: orbit · Right drag: pan · Wheel: zoom"
    );
    assert!(!frame.can_fit_selection);
    let picks = Rc::new(RefCell::new(Vec::new()));
    let log = picks.clone();
    view.on_pick(move |hit| {
        log.borrow_mut()
            .push(hit.as_ref().map(|hit| hit.entity_id.clone()))
    });
    // The fitted camera looks at the box: the centre picks it, a corner doesn't.
    host.handle(pointer("model", 0, 0, 160.0, 120.0));
    host.handle(pointer("model", 2, 0, 160.0, 120.0));
    host.handle(pointer("model", 0, 0, 2.0, 2.0));
    host.handle(pointer("model", 2, 0, 2.0, 2.0));
    assert_eq!(*picks.borrow(), [Some("box".to_owned()), None]);
    // Orbiting moves the eye.
    let eye = view.camera().unwrap().eye();
    host.handle(pointer("model", 0, 0, 100.0, 100.0));
    host.handle(pointer("model", 1, 0, 160.0, 100.0));
    host.handle(pointer("model", 2, 0, 160.0, 100.0));
    assert!(view.camera().unwrap().eye().distance(eye) > 0.1);
    view.set_selection(&["box"]);
    host.flush();
    assert!(sink.frames.borrow()[0].can_fit_selection);
}

#[test]
fn display_units_overlay_badge_and_pick_on_press() {
    let Some((host, sink)) = host() else { return };
    let view = host.add_2d("plan");
    view.set_paths(vec![square("a", 0.0, 0.0, 100.0)]);
    host.handle(ViewportEvent::Resized {
        id: "plan".into(),
        width: 400.0,
        height: 300.0,
    });
    // World in mm, shown in cm, a 1 cm grid.
    view.set_display_units("cm", 10.0);
    view.set_grid_spacing(1.0);
    view.set_badge("PREVIEW · ASSEMBLY");
    view.set_overlay(
        vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(50.0, 0.0),
            Point2D::new(50.0, 50.0),
        ],
        true,
    );
    host.flush();
    let frame = sink.frames.borrow()[0].clone();
    assert!(frame.hint.contains(" · cm · Grid "), "{}", frame.hint);
    assert_eq!(frame.badge, "PREVIEW · ASSEMBLY");
    // `set_grid` takes display units too: the same 1 cm grid.
    view.set_grid(true, Some(1.0), None);
    host.flush();
    assert_eq!(sink.frames.borrow().last().unwrap().hint, frame.hint);
    let picks = Rc::new(RefCell::new(Vec::new()));
    let log = picks.clone();
    view.on_pick(move |hit| {
        log.borrow_mut()
            .push(hit.as_ref().map(|hit| hit.entity_id.clone()))
    });
    view.set_pick_on_press(true);
    let inside = view.world_to_screen(Point2D::new(50.0, 50.0)).unwrap();
    host.handle(pointer("plan", 0, 0, inside.x, inside.y));
    assert_eq!(*picks.borrow(), [Some("a".to_owned())]);
    host.handle(pointer("plan", 2, 0, inside.x, inside.y));
    assert_eq!(picks.borrow().len(), 1, "no second pick on release");
}

#[test]
fn the_gizmo_moves_its_target_and_reports_the_drag() {
    use crate::viewport::gizmo::{GizmoMode, GizmoOptions, HANDLE_PX, TransformPhase};
    let Some((host, _)) = host() else { return };
    let view = host.add_3d("model");
    view.set_meshes(vec![cube("box")]);
    host.handle(ViewportEvent::Resized {
        id: "model".into(),
        width: 320.0,
        height: 240.0,
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    view.on_transform(move |event| log.borrow_mut().push((event.phase, event.position)));
    view.set_gizmo(Some(GizmoOptions::new("box", GizmoMode::Translate)));
    let camera = view.camera().unwrap();
    let center = camera.world_to_screen(glam::Vec3::ZERO).unwrap();
    let tip = camera
        .world_to_screen(
            glam::Vec3::X * crate::viewport::gizmo::handle_length(&camera, glam::Vec3::ZERO),
        )
        .unwrap();
    let grab = center.lerp(tip, 0.6);
    host.handle(pointer("model", 0, 0, f64::from(grab.x), f64::from(grab.y)));
    let along = (tip - center).normalize() * HANDLE_PX * 0.5;
    host.handle(pointer(
        "model",
        1,
        0,
        f64::from(grab.x + along.x),
        f64::from(grab.y + along.y),
    ));
    host.handle(pointer(
        "model",
        2,
        0,
        f64::from(grab.x + along.x),
        f64::from(grab.y + along.y),
    ));
    let events = events.borrow();
    assert_eq!(
        events.iter().map(|(phase, _)| *phase).collect::<Vec<_>>(),
        [
            TransformPhase::Start,
            TransformPhase::Move,
            TransformPhase::End
        ]
    );
    let moved = events[2].1;
    assert!(
        moved.x > 0.1 && moved.y.abs() < 1e-5 && moved.z.abs() < 1e-5,
        "{moved}"
    );
    // The drag did not orbit the camera.
    assert_eq!(view.camera().unwrap().eye(), camera.eye());
    host.flush();
}

#[test]
fn pointer_intercept_consumes_or_falls_through_before_orbit_and_pick() {
    let Some((host, _)) = host() else { return };
    let view = host.add_3d("model");
    view.set_meshes(vec![cube("box")]);
    host.handle(ViewportEvent::Resized {
        id: "model".into(),
        width: 320.0,
        height: 240.0,
    });

    let picks = Rc::new(RefCell::new(Vec::new()));
    let pick_log = picks.clone();
    view.on_pick(move |hit| {
        pick_log
            .borrow_mut()
            .push(hit.as_ref().map(|hit| hit.entity_id.clone()));
    });

    // Intercept left-button interactions that start in the left half (x < 160),
    // simulating a live cloth grab while letting right-drag pan and misses fall through.
    let grabbing = Rc::new(Cell::new(false));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let grabbing_cb = grabbing.clone();
    let seen_cb = seen.clone();
    view.on_pointer(move |ev| {
        seen_cb.borrow_mut().push(ev.clone());
        match ev.kind {
            PointerKind::Down if ev.button == PointerButton::Left && ev.screen.x < 160.0 => {
                grabbing_cb.set(true);
                true
            }
            PointerKind::Move if grabbing_cb.get() => true,
            PointerKind::Up | PointerKind::Cancel if grabbing_cb.get() => {
                grabbing_cb.set(false);
                true
            }
            _ => false,
        }
    });

    // 1. Consumed left-drag on the left half: camera does NOT orbit and on_pick does NOT fire.
    let eye_before = view.camera().unwrap().eye();
    let expected_ray = view.camera().unwrap().screen_ray(Vec2::new(100.0, 120.0));
    host.handle(ViewportEvent::pointer("model", 0, 0, 100.0, 120.0, 1));
    host.handle(ViewportEvent::pointer("model", 1, 0, 145.0, 120.0, 1));
    host.handle(ViewportEvent::pointer("model", 2, 0, 145.0, 120.0, 1));
    assert_eq!(view.camera().unwrap().eye(), eye_before);
    assert!(picks.borrow().is_empty());
    {
        let log = seen.borrow();
        assert_eq!(log.len(), 3);
        assert_eq!(log[0].kind, PointerKind::Down);
        assert_eq!(log[0].button, PointerButton::Left);
        assert!(log[0].modifiers.shift);
        assert!(log[0].ray.origin.abs_diff_eq(expected_ray.origin, 1e-5));
        assert!(
            log[0]
                .ray
                .direction
                .abs_diff_eq(expected_ray.direction, 1e-5)
        );
        assert_eq!(log[1].kind, PointerKind::Move);
        assert_eq!(log[2].kind, PointerKind::Up);
    }

    // 2. Consumed click on left half does NOT trigger on_pick.
    host.handle(pointer("model", 0, 0, 150.0, 120.0));
    host.handle(pointer("model", 2, 0, 150.0, 120.0));
    assert!(picks.borrow().is_empty());

    // 3. Unconsumed click on right half (x >= 160) falls through to on_pick.
    host.handle(pointer("model", 0, 0, 160.0, 120.0));
    host.handle(pointer("model", 2, 0, 160.0, 120.0));
    assert_eq!(*picks.borrow(), [Some("box".to_owned())]);

    // 4. Unconsumed left-drag on right half falls through to OrbitCamera.
    host.handle(pointer("model", 0, 0, 200.0, 120.0));
    host.handle(pointer("model", 1, 0, 260.0, 120.0));
    host.handle(pointer("model", 2, 0, 260.0, 120.0));
    assert!(view.camera().unwrap().eye().distance(eye_before) > 0.1);

    // 5. Right-drag pan starting in the left half falls through (even though
    // Slint reports button=Left on Move events).
    let target_before = view.camera().unwrap().target;
    host.handle(pointer("model", 0, 2, 80.0, 120.0));
    host.handle(pointer("model", 1, 0, 120.0, 140.0));
    host.handle(pointer("model", 2, 2, 120.0, 140.0));
    assert!(view.camera().unwrap().target.distance(target_before) > 1e-3);
}

#[test]
fn camera_view_presets_and_orbit_setter_snap_immediately() {
    let Some((host, _)) = host() else { return };
    let view = host.add_3d("model");
    host.handle(ViewportEvent::Resized {
        id: "model".into(),
        width: 320.0,
        height: 240.0,
    });
    // Start a damped orbit, then snap to Front preset.
    host.handle(pointer("model", 0, 0, 100.0, 100.0));
    host.handle(pointer("model", 1, 0, 180.0, 100.0));
    host.handle(pointer("model", 2, 0, 180.0, 100.0));
    assert!(view.camera().unwrap().is_settling());

    view.set_camera_view([0.0, 1.0, 4.0], [0.0, 1.0, 0.0]);
    let cam = view.camera().unwrap();
    assert!(!cam.is_settling());
    assert!(cam.eye().abs_diff_eq(glam::Vec3::new(0.0, 1.0, 4.0), 1e-5));
    assert_eq!(cam.target, glam::Vec3::new(0.0, 1.0, 0.0));

    // Top preset
    view.set_camera_view([0.0, 5.0, 0.0], [0.0, 1.0, 0.0]);
    let top = view.camera().unwrap();
    assert!(top.eye().abs_diff_eq(glam::Vec3::new(0.0, 5.0, 0.0), 1e-4));
    assert!(top.forward().abs_diff_eq(glam::Vec3::NEG_Y, 1e-4));

    // Direct set_orbit preset
    view.set_orbit(std::f32::consts::FRAC_PI_2, 0.0, 3.0, [0.0, 0.5, 0.0]);
    let right = view.camera().unwrap();
    assert!(
        right
            .eye()
            .abs_diff_eq(glam::Vec3::new(3.0, 0.5, 0.0), 1e-5)
    );
}

#[test]
fn background_color_updates_both_2d_and_3d_viewports() {
    let Some((host, _)) = host() else { return };
    let v2 = host.add_2d("plan");
    let v3 = host.add_3d("model");
    v2.set_grid(false, None, None);
    v3.set_helpers(false, false);
    host.handle(ViewportEvent::Resized {
        id: "plan".into(),
        width: 64.0,
        height: 64.0,
    });
    host.handle(ViewportEvent::Resized {
        id: "model".into(),
        width: 64.0,
        height: 64.0,
    });

    let light = [0.94, 0.96, 0.98, 1.0];
    assert_eq!(v2.background(), crate::viewport::BACKGROUND);
    assert_eq!(v3.background(), crate::viewport::BACKGROUND);
    v2.set_background(light);
    v3.set_background(light);
    assert_eq!(v2.background(), light);
    assert_eq!(v3.background(), light);
    host.flush();

    let gpu = host.gpu();
    let expected = [
        (light[0] * 255.0).round() as u8,
        (light[1] * 255.0).round() as u8,
        (light[2] * 255.0).round() as u8,
    ];
    for id in ["plan", "model"] {
        let pixels = host
            .state
            .borrow()
            .slots
            .get(id)
            .unwrap()
            .target
            .as_ref()
            .unwrap()
            .read_pixels(&gpu);
        let px = [pixels[0], pixels[1], pixels[2]];
        assert!(
            (0..3).all(|c| px[c].abs_diff(expected[c]) <= 2),
            "{id}: expected {expected:?}, got {px:?}"
        );
    }
}

#[test]
fn lines_3d_and_interactive_arrangement_markers_hover_and_pick() {
    let Some((host, _)) = host() else { return };
    let view = host.add_3d("model");
    view.set_meshes(vec![cube("box")]);
    host.handle(ViewportEvent::Resized {
        id: "model".into(),
        width: 320.0,
        height: 240.0,
    });
    view.set_camera_view([0.0, 0.0, 4.0], [0.0, 0.0, 0.0]);

    view.set_lines_3d(vec![LineSegment3D::new(
        glam::Vec3::new(-0.8, 0.5, 0.6),
        glam::Vec3::new(0.8, 0.5, 0.6),
        [1.0, 0.6, 0.15, 1.0],
    )]);
    let markers = vec![
        ArrangementPoint3D::new(
            "chest-center",
            glam::Vec3::new(0.0, 0.0, 0.6),
            glam::Vec3::Z,
            0.08,
        ),
        ArrangementPoint3D::new(
            "left-shoulder",
            glam::Vec3::new(-0.6, 0.4, 0.6),
            glam::Vec3::Z,
            0.08,
        ),
    ];
    view.set_markers_3d(markers);

    let marker_picks = Rc::new(RefCell::new(Vec::new()));
    let mp = marker_picks.clone();
    view.on_marker_pick(move |marker| mp.borrow_mut().push(marker.id.clone()));

    let mesh_picks = Rc::new(RefCell::new(Vec::new()));
    let hp = mesh_picks.clone();
    view.on_pick(move |hit| {
        hp.borrow_mut()
            .push(hit.as_ref().map(|hit| hit.entity_id.clone()));
    });

    let cam = view.camera().unwrap();
    let center_px = cam.world_to_screen(glam::Vec3::new(0.0, 0.0, 0.6)).unwrap();

    // Hovering over a marker updates hovered_marker; moving away clears it.
    host.handle(pointer(
        "model",
        1,
        0,
        f64::from(center_px.x),
        f64::from(center_px.y),
    ));
    assert_eq!(view.hovered_marker().as_deref(), Some("chest-center"));
    host.flush();

    // Clicking the marker fires on_marker_pick and does NOT fire on_pick for the cube behind it.
    host.handle(pointer(
        "model",
        0,
        0,
        f64::from(center_px.x),
        f64::from(center_px.y),
    ));
    host.handle(pointer(
        "model",
        2,
        0,
        f64::from(center_px.x),
        f64::from(center_px.y),
    ));
    assert_eq!(*marker_picks.borrow(), ["chest-center"]);
    assert!(mesh_picks.borrow().is_empty());

    // Moving away clears hover, and clicking on the cube away from markers triggers on_pick.
    let cube_off = cam
        .world_to_screen(glam::Vec3::new(0.6, -0.6, 0.5))
        .unwrap();
    host.handle(pointer(
        "model",
        1,
        0,
        f64::from(cube_off.x),
        f64::from(cube_off.y),
    ));
    assert_eq!(view.hovered_marker(), None);
    host.handle(pointer(
        "model",
        0,
        0,
        f64::from(cube_off.x),
        f64::from(cube_off.y),
    ));
    host.handle(pointer(
        "model",
        2,
        0,
        f64::from(cube_off.x),
        f64::from(cube_off.y),
    ));
    assert_eq!(*mesh_picks.borrow(), [Some("box".to_owned())]);

    // Dragging starting on a marker orbits the camera instead of triggering on_marker_pick.
    let eye_before = view.camera().unwrap().eye();
    host.handle(pointer(
        "model",
        0,
        0,
        f64::from(center_px.x),
        f64::from(center_px.y),
    ));
    host.handle(pointer(
        "model",
        1,
        0,
        f64::from(center_px.x + 50.0),
        f64::from(center_px.y),
    ));
    host.handle(pointer(
        "model",
        2,
        0,
        f64::from(center_px.x + 50.0),
        f64::from(center_px.y),
    ));
    assert_eq!(marker_picks.borrow().len(), 1);
    assert!(view.camera().unwrap().eye().distance(eye_before) > 0.1);
}
