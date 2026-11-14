//! 2D viewport camera math (`packages/viewports/src/math2d.ts`) plus the
//! interaction constants and helpers inlined in `Viewport2D.tsx`.
//! +X right, +Y down; `screen = world * zoom + (camera.x, camera.y)`.

use super::types::{Bounds2D, Camera2D, PathDescriptor, Point2D, Result, Size2D, ViewportError};
use std::collections::HashSet;

/// Default padding of [`fit_bounds_2d`], in pixels.
pub const DEFAULT_FIT_PADDING: f64 = 24.0;
/// Pick radius around strokes, in screen pixels (`6 / zoom` in world units).
pub const PICK_RADIUS_PX: f64 = 6.0;
/// Pointer travel, in screen pixels, past which a press becomes a drag.
pub const DRAG_THRESHOLD_PX: f64 = 3.0;
/// Grid spacing used when none (or an invalid one) is given.
pub const DEFAULT_GRID_SPACING: f64 = 10.0;
/// Minimum on-screen grid cell size in pixels.
pub const MIN_GRID_STEP_PX: f64 = 16.0;

fn finite(values: &[f64]) -> Result<()> {
    if values.iter().any(|v| !v.is_finite()) {
        return Err(ViewportError::new("Viewport coordinates must be finite"));
    }
    Ok(())
}

pub fn validate_camera_2d(camera: &Camera2D) -> Result<()> {
    finite(&[camera.x, camera.y, camera.zoom])?;
    if camera.zoom <= 0.0 {
        return Err(ViewportError::new("Viewport zoom must be positive"));
    }
    Ok(())
}

pub fn world_to_screen(point: Point2D, camera: &Camera2D) -> Result<Point2D> {
    validate_camera_2d(camera)?;
    finite(&[point.x, point.y])?;
    Ok(Point2D::new(
        point.x * camera.zoom + camera.x,
        point.y * camera.zoom + camera.y,
    ))
}

pub fn screen_to_world(point: Point2D, camera: &Camera2D) -> Result<Point2D> {
    validate_camera_2d(camera)?;
    finite(&[point.x, point.y])?;
    Ok(Point2D::new(
        (point.x - camera.x) / camera.zoom,
        (point.y - camera.y) / camera.zoom,
    ))
}

/// Zooms to `zoom` (clamped to 1e-6..1e6) keeping the world point under
/// `cursor` fixed on screen.
pub fn zoom_at(camera: &Camera2D, cursor: Point2D, zoom: f64) -> Result<Camera2D> {
    finite(&[zoom])?;
    if zoom <= 0.0 {
        return Err(ViewportError::new("Viewport zoom must be positive"));
    }
    let world = screen_to_world(cursor, camera)?;
    let bounded = zoom.clamp(1e-6, 1e6);
    Ok(Camera2D {
        x: cursor.x - world.x * bounded,
        y: cursor.y - world.y * bounded,
        zoom: bounded,
    })
}

/// Camera that centres `bounds` in `size` with `padding` pixels of margin
/// ([`DEFAULT_FIT_PADDING`] in the React viewport).
pub fn fit_bounds_2d(bounds: &Bounds2D, size: Size2D, padding: f64) -> Result<Camera2D> {
    finite(&[
        bounds.min_x,
        bounds.min_y,
        bounds.max_x,
        bounds.max_y,
        size.width,
        size.height,
        padding,
    ])?;
    if bounds.max_x < bounds.min_x
        || bounds.max_y < bounds.min_y
        || size.width <= 0.0
        || size.height <= 0.0
        || padding < 0.0
    {
        return Err(ViewportError::new("Invalid viewport bounds or size"));
    }
    let zoom_x = (size.width - 2.0 * padding).max(1.0) / (bounds.max_x - bounds.min_x).max(1e-6);
    let zoom_y = (size.height - 2.0 * padding).max(1.0) / (bounds.max_y - bounds.min_y).max(1e-6);
    let zoom = zoom_x.min(zoom_y).clamp(1e-6, 1e6);
    Ok(Camera2D {
        x: size.width / 2.0 - (bounds.min_x + bounds.max_x) / 2.0 * zoom,
        y: size.height / 2.0 - (bounds.min_y + bounds.max_y) / 2.0 * zoom,
        zoom,
    })
}

pub fn validate_paths(paths: &[PathDescriptor]) -> Result<()> {
    let mut ids = HashSet::new();
    for path in paths {
        if path.entity_id.is_empty() || !ids.insert(path.entity_id.as_str()) {
            return Err(ViewportError::new(
                "Path entity IDs must be nonempty and unique",
            ));
        }
        if !path.revision.is_valid() {
            return Err(ViewportError::new(
                "Path revision must be a string or finite number",
            ));
        }
        let control = path.control_points.as_deref().unwrap_or(&[]);
        for ring in std::iter::once(path.points.as_slice())
            .chain(path.holes.iter().map(Vec::as_slice))
            .chain(std::iter::once(control))
        {
            for point in ring {
                finite(&[point.x, point.y])?;
            }
        }
        if !path.holes.is_empty() && !path.closed {
            return Err(ViewportError::new("Holes require a closed path"));
        }
    }
    Ok(())
}

/// Bounds of the visible paths' outer points, `None` when there are none.
pub fn path_bounds(paths: &[PathDescriptor]) -> Option<Bounds2D> {
    let mut b = Bounds2D {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    for path in paths.iter().filter(|p| p.visible) {
        for p in &path.points {
            b.min_x = b.min_x.min(p.x);
            b.min_y = b.min_y.min(p.y);
            b.max_x = b.max_x.max(p.x);
            b.max_y = b.max_y.max(p.y);
        }
    }
    (b.min_x != f64::INFINITY).then_some(b)
}

/// Even-odd ray-crossing test shared by picking and triangulation.
pub(crate) fn inside(point: Point2D, ring: &[Point2D]) -> bool {
    let mut result = false;
    let n = ring.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            result = !result;
        }
        j = i;
    }
    result
}

/// World-space pick tolerance at `zoom` ([`PICK_RADIUS_PX`] on screen).
pub fn pick_tolerance(zoom: f64) -> f64 {
    PICK_RADIUS_PX / zoom
}

/// `WheelEvent.deltaMode`.
pub use super::camera3d::WheelDeltaMode;

/// Wheel zoom about `cursor` as in `Viewport2D`: line deltas are 16 px and
/// page deltas one viewport height; each pixel scales zoom by `e^-0.001`.
pub fn wheel_zoom_2d(
    camera: &Camera2D,
    cursor: Point2D,
    delta_y: f64,
    mode: WheelDeltaMode,
    viewport_height: f64,
) -> Result<Camera2D> {
    let delta = delta_y
        * match mode {
            WheelDeltaMode::Pixel => 1.0,
            WheelDeltaMode::Line => 16.0,
            WheelDeltaMode::Page => viewport_height,
        };
    zoom_at(
        camera,
        cursor,
        camera.zoom * (-delta * 0.001).clamp(-20.0, 20.0).exp(),
    )
}

/// Pans `start` (the camera when the drag began) by a screen delta.
pub fn pan_2d(start: &Camera2D, dx: f64, dy: f64) -> Camera2D {
    Camera2D {
        x: start.x + dx,
        y: start.y + dy,
        zoom: start.zoom,
    }
}

/// Keeps the world point at the viewport centre fixed across a resize.
pub fn resize_keep_center(camera: &Camera2D, previous: Size2D, next: Size2D) -> Camera2D {
    Camera2D {
        x: camera.x + (next.width - previous.width) / 2.0,
        y: camera.y + (next.height - previous.height) / 2.0,
        zoom: camera.zoom,
    }
}

/// Grid layout for the 2D background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid2D {
    /// World units between lines: the base spacing times the power of two
    /// that keeps cells at least [`MIN_GRID_STEP_PX`] on screen.
    pub spacing: f64,
    /// Screen pixels between lines.
    pub step: f64,
    /// Screen offset of the first line (`camera.{x,y} % step`, sign of the
    /// camera offset as in JS `%`).
    pub offset: Point2D,
}

/// Grid for `camera`; `base_spacing` falls back to [`DEFAULT_GRID_SPACING`]
/// when missing, non-finite or non-positive.
pub fn grid_2d(camera: &Camera2D, base_spacing: Option<f64>) -> Grid2D {
    let base = base_spacing
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(DEFAULT_GRID_SPACING);
    let spacing = base * 2f64.powf((MIN_GRID_STEP_PX / (base * camera.zoom)).log2().ceil());
    let step = spacing * camera.zoom;
    Grid2D {
        spacing,
        step,
        offset: Point2D::new(camera.x % step, camera.y % step),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point2D {
        Point2D::new(x, y)
    }

    #[test]
    fn round_trips_points_with_translated_and_scaled_cameras() {
        let camera = Camera2D {
            x: 120.0,
            y: -30.0,
            zoom: 2.5,
        };
        assert_eq!(
            world_to_screen(p(4.0, 8.0), &camera).unwrap(),
            p(130.0, -10.0)
        );
        assert_eq!(
            screen_to_world(p(130.0, -10.0), &camera).unwrap(),
            p(4.0, 8.0)
        );
    }

    #[test]
    fn keeps_the_world_point_beneath_the_cursor_while_zooming() {
        let next = zoom_at(
            &Camera2D {
                x: 100.0,
                y: 40.0,
                zoom: 2.0,
            },
            p(120.0, 80.0),
            4.0,
        )
        .unwrap();
        assert_eq!(
            next,
            Camera2D {
                x: 80.0,
                y: 0.0,
                zoom: 4.0
            }
        );
        assert_eq!(
            screen_to_world(p(120.0, 80.0), &next).unwrap(),
            p(10.0, 20.0)
        );
    }

    #[test]
    fn fits_wide_bounds_without_clipping_in_a_tall_viewport() {
        let bounds = Bounds2D {
            min_x: -10.0,
            min_y: 0.0,
            max_x: 30.0,
            max_y: 10.0,
        };
        assert_eq!(
            fit_bounds_2d(&bounds, Size2D::new(200.0, 400.0), 20.0).unwrap(),
            Camera2D {
                x: 60.0,
                y: 180.0,
                zoom: 4.0
            }
        );
    }

    #[test]
    fn rejects_invalid_transforms_instead_of_publishing_nan() {
        assert!(zoom_at(&Camera2D::default(), p(0.0, 0.0), f64::NAN).is_err());
        let inverted = Bounds2D {
            min_x: 2.0,
            min_y: 0.0,
            max_x: 1.0,
            max_y: 1.0,
        };
        assert!(fit_bounds_2d(&inverted, Size2D::new(100.0, 100.0), DEFAULT_FIT_PADDING).is_err());
        assert!(zoom_at(&Camera2D::default(), p(0.0, 0.0), 0.0).is_err());
        assert!(
            world_to_screen(
                p(0.0, 0.0),
                &Camera2D {
                    x: 0.0,
                    y: 0.0,
                    zoom: -1.0
                }
            )
            .is_err()
        );
        assert!(screen_to_world(p(f64::INFINITY, 0.0), &Camera2D::default()).is_err());
    }

    #[test]
    fn clamps_zoom_range() {
        assert_eq!(
            zoom_at(&Camera2D::default(), p(0.0, 0.0), 1e9)
                .unwrap()
                .zoom,
            1e6
        );
        assert_eq!(
            zoom_at(&Camera2D::default(), p(0.0, 0.0), 1e-9)
                .unwrap()
                .zoom,
            1e-6
        );
    }

    #[test]
    fn validates_paths() {
        let path = |id: &str| PathDescriptor {
            entity_id: id.into(),
            points: vec![p(0.0, 0.0)],
            ..Default::default()
        };
        assert!(validate_paths(&[path("a"), path("b")]).is_ok());
        assert!(validate_paths(&[path("a"), path("a")]).is_err());
        assert!(validate_paths(&[path("")]).is_err());
        assert!(
            validate_paths(&[PathDescriptor {
                revision: f64::NAN.into(),
                ..path("a")
            }])
            .is_err()
        );
        assert!(
            validate_paths(&[PathDescriptor {
                control_points: Some(vec![p(f64::NAN, 0.0)]),
                ..path("a")
            }])
            .is_err()
        );
        assert!(
            validate_paths(&[PathDescriptor {
                holes: vec![vec![p(0.0, 0.0)]],
                ..path("a")
            }])
            .is_err()
        );
        assert!(
            validate_paths(&[PathDescriptor {
                holes: vec![vec![p(0.0, 0.0)]],
                closed: true,
                ..path("a")
            }])
            .is_ok()
        );
    }

    #[test]
    fn bounds_cover_visible_outer_points_only() {
        let paths = [
            PathDescriptor {
                entity_id: "a".into(),
                points: vec![p(-1.0, 2.0), p(3.0, -4.0)],
                holes: vec![vec![p(100.0, 100.0)]],
                ..Default::default()
            },
            PathDescriptor {
                entity_id: "b".into(),
                points: vec![p(50.0, 50.0)],
                visible: false,
                ..Default::default()
            },
        ];
        assert_eq!(
            path_bounds(&paths),
            Some(Bounds2D {
                min_x: -1.0,
                min_y: -4.0,
                max_x: 3.0,
                max_y: 2.0
            })
        );
        assert_eq!(path_bounds(&paths[1..]), None);
        assert_eq!(path_bounds(&[]), None);
    }

    #[test]
    fn wheel_pan_and_resize_follow_the_react_viewport() {
        let camera = Camera2D {
            x: 10.0,
            y: 20.0,
            zoom: 2.0,
        };
        let zoomed =
            wheel_zoom_2d(&camera, p(50.0, 50.0), -100.0, WheelDeltaMode::Pixel, 300.0).unwrap();
        assert!((zoomed.zoom - 2.0 * 0.1f64.exp()).abs() < 1e-12);
        let world = screen_to_world(p(50.0, 50.0), &camera).unwrap();
        let after = screen_to_world(p(50.0, 50.0), &zoomed).unwrap();
        assert!((world.x - after.x).abs() < 1e-9 && (world.y - after.y).abs() < 1e-9);
        let line = wheel_zoom_2d(&camera, p(0.0, 0.0), 1.0, WheelDeltaMode::Line, 300.0).unwrap();
        assert!((line.zoom - 2.0 * (-0.016f64).exp()).abs() < 1e-12);
        let page = wheel_zoom_2d(&camera, p(0.0, 0.0), 1.0, WheelDeltaMode::Page, 300.0).unwrap();
        assert!((page.zoom - 2.0 * (-0.3f64).exp()).abs() < 1e-12);
        assert_eq!(
            pan_2d(&camera, 5.0, -5.0),
            Camera2D {
                x: 15.0,
                y: 15.0,
                zoom: 2.0
            }
        );
        assert_eq!(
            resize_keep_center(&camera, Size2D::new(100.0, 100.0), Size2D::new(120.0, 80.0)),
            Camera2D {
                x: 20.0,
                y: 10.0,
                zoom: 2.0
            }
        );
        assert_eq!(pick_tolerance(2.0), 3.0);
    }

    #[test]
    fn grid_doubles_spacing_to_keep_cells_readable() {
        let grid = grid_2d(
            &Camera2D {
                x: 0.0,
                y: 0.0,
                zoom: 1.0,
            },
            None,
        );
        assert_eq!((grid.spacing, grid.step), (20.0, 20.0));
        let grid = grid_2d(
            &Camera2D {
                x: 0.0,
                y: 0.0,
                zoom: 4.0,
            },
            None,
        );
        assert_eq!((grid.spacing, grid.step), (5.0, 20.0));
        let grid = grid_2d(
            &Camera2D {
                x: 0.0,
                y: 0.0,
                zoom: 2.0,
            },
            Some(10.0),
        );
        assert_eq!((grid.spacing, grid.step), (10.0, 20.0));
        let grid = grid_2d(
            &Camera2D {
                x: 0.0,
                y: 0.0,
                zoom: 1.0,
            },
            Some(-3.0),
        );
        assert_eq!(grid.spacing, 20.0);
        let grid = grid_2d(
            &Camera2D {
                x: -25.0,
                y: 45.0,
                zoom: 1.0,
            },
            Some(16.0),
        );
        assert_eq!(grid.offset, p(-9.0, 13.0));
    }
}
