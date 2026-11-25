//! The tools-frontend-slint example: every shell component, a docking
//! workspace whose panels can be dragged out into new native windows, and
//! both viewports drawn with wgpu 30 on the device the host created and
//! shared with Slint (and with the app: the example uploads its own vertex
//! buffers and the viewports draw them without a CPU copy).
//!
//! `cargo run -p slint-shell-example` opens it. Options:
//! - `--dark`: start in the dark theme.
//! - `--screenshot <file.png>`: render the main window once, save it, quit.
//! - `--monitors`: print the displays `windows::monitors` reports, and where a
//!   panel sent to another monitor would go, then quit.
//! - `--bench <frames>`: orbit the 3D viewport for that many frames and print
//!   frame timings (the texture path; see the crate README).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec3;
use slint::ComponentHandle;
use tools_frontend_slint::docking::{
    DockPanelSpec, DockingRegistration, NamedSlotWidths, create_named_slot_layout,
};
use tools_frontend_slint::gpu::{GpuContext, GpuOptions, wgpu};
use tools_frontend_slint::preferences::JsonFilePreferenceStore;
use tools_frontend_slint::settings::{
    DraftValue, SettingField, SettingKind as FieldKind, SettingScope, SettingsCategory,
    SettingsDraft, SettingsRegistration, load_draft,
};
use tools_frontend_slint::toasts::{ToastAction, ToastKind as Kind, ToastOptions};
use tools_frontend_slint::viewport::controller::{ViewportEvent, ViewportHost};
use tools_frontend_slint::viewport::gizmo::{GizmoMode, GizmoOptions};
use tools_frontend_slint::viewport::render::{ExternalMesh, ExternalPath2D};
use tools_frontend_slint::viewport::types::{
    MeshColor, MeshDescriptor, MeshIndices, MeshTransform, PathDescriptor, Point2D, Revision,
};
use tools_frontend_slint::windows::{
    HostedWindow, ShellHostedWindow, WindowFactory, WindowHost, WindowIdentity,
};
use tools_frontend_slint::{Action, Commands, DockHooks, Menu, MenuItem, ShellWindow, ThemeName};

slint::include_modules!();
tools_frontend_slint::shell_window!(AppWindow);

const PANELS: [(&str, &str, bool); 6] = [
    ("library", "Library", false),
    ("view-3d", "3D view", true),
    ("view-2d", "2D plan", true),
    ("objects", "Objects", false),
    ("inspector", "Inspector", false),
    ("bottom", "Activity", false),
];

struct Options {
    dark: bool,
    screenshot: Option<String>,
    bench: Option<u32>,
    monitors: bool,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut options = Options {
        dark: false,
        screenshot: None,
        bench: None,
        monitors: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dark" => options.dark = true,
            "--screenshot" => options.screenshot = args.next(),
            "--monitors" => options.monitors = true,
            "--bench" => options.bench = args.next().and_then(|frames| frames.parse().ok()),
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }
    options
}

fn panels() -> Vec<DockPanelSpec> {
    PANELS
        .iter()
        .map(|(id, title, viewport)| {
            let panel = DockPanelSpec::new(*id, *title);
            if *viewport {
                panel.viewport().min_size(Some(240.0), Some(180.0))
            } else {
                panel
            }
        })
        .collect()
}

fn settings_registration(theme: Rc<dyn Fn(&str)>) -> SettingsRegistration {
    let mut registration = SettingsRegistration::new(
        "slint-shell-example",
        1,
        vec![
            SettingsCategory {
                id: "appearance".into(),
                label: "Appearance".into(),
                description: Some("Applies to every window.".into()),
                fields: vec![SettingField::new(
                    "theme",
                    "Theme",
                    SettingScope::Device,
                    FieldKind::Choice {
                        default: "light".into(),
                        choices: vec![
                            ("light".into(), "Light".into()),
                            ("dark".into(), "Dark".into()),
                        ],
                    },
                )],
            },
            SettingsCategory {
                id: "editor".into(),
                label: "Editor".into(),
                description: None,
                fields: vec![
                    SettingField::new(
                        "autosave",
                        "Autosave",
                        SettingScope::Operator,
                        FieldKind::Boolean { default: true },
                    )
                    .description("Save while you work."),
                    SettingField::new(
                        "grid",
                        "Grid size",
                        SettingScope::Device,
                        FieldKind::Number {
                            default: 10.0,
                            min: 1.0,
                            max: 100.0,
                            step: None,
                        },
                    )
                    .description("Millimetres between grid lines."),
                ],
            },
        ],
    );
    registration.store = Some(Arc::new(JsonFilePreferenceStore::new(
        std::env::temp_dir().join("slint-shell-example"),
    )));
    registration.appearance = Some(tools_frontend_slint::settings::AppearanceBinding {
        field_id: "theme".into(),
        on_value_change: theme,
    });
    registration
}

/// A cube with one normal per face (24 vertices) and a UV sphere.
fn meshes() -> Vec<MeshDescriptor> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices: Vec<u16> = Vec::new();
    for (axis, sign) in [
        (0, 1.0f32),
        (0, -1.0),
        (1, 1.0),
        (1, -1.0),
        (2, 1.0),
        (2, -1.0),
    ] {
        let normal = Vec3::from_array(std::array::from_fn(|i| if i == axis { sign } else { 0.0 }));
        let (u, v) = (
            normal.any_orthonormal_vector(),
            normal.cross(normal.any_orthonormal_vector()),
        );
        let base = (positions.len() / 3) as u16;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = normal * 0.5 + u * (0.5 * a) + v * (0.5 * b);
            positions.extend_from_slice(&p.to_array());
            normals.extend_from_slice(&normal.to_array());
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let cube = MeshDescriptor {
        entity_id: "cube".into(),
        revision: Revision::Number(1.0),
        positions,
        normals: Some(normals),
        indices: Some(MeshIndices::U16(indices)),
        color: Some(MeshColor::Rgb(0x9daec1)),
        transform: Some(MeshTransform {
            position: Some(Vec3::new(-1.0, 0.5, 0.0)),
            ..Default::default()
        }),
        ..Default::default()
    };
    let (rings, segments) = (16u32, 32u32);
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for ring in 0..=rings {
        let theta = std::f32::consts::PI * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            positions.extend_from_slice(&[
                0.6 * theta.sin() * phi.cos(),
                0.6 * theta.cos(),
                0.6 * theta.sin() * phi.sin(),
            ]);
        }
    }
    for ring in 0..rings {
        for segment in 0..segments {
            let a = ring * (segments + 1) + segment;
            let b = a + segments + 1;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    let sphere = MeshDescriptor {
        entity_id: "sphere".into(),
        revision: Revision::Number(1.0),
        positions,
        indices: Some(MeshIndices::U32(indices)),
        color: Some(MeshColor::Css("#d9a066".into())),
        transform: Some(MeshTransform {
            position: Some(Vec3::new(1.0, 0.6, 0.0)),
            ..Default::default()
        }),
        ..Default::default()
    };
    vec![cube, sphere]
}

fn paths() -> Vec<PathDescriptor> {
    let point = Point2D::new;
    vec![
        PathDescriptor {
            entity_id: "front".into(),
            revision: Revision::Number(1.0),
            points: vec![
                point(0.0, 0.0),
                point(220.0, 0.0),
                point(240.0, 160.0),
                point(-20.0, 160.0),
            ],
            holes: vec![vec![
                point(80.0, 50.0),
                point(140.0, 50.0),
                point(140.0, 100.0),
                point(80.0, 100.0),
            ]],
            closed: true,
            ..Default::default()
        },
        PathDescriptor {
            entity_id: "sleeve".into(),
            revision: Revision::Number(1.0),
            points: vec![
                point(280.0, 20.0),
                point(380.0, 40.0),
                point(360.0, 150.0),
                point(270.0, 130.0),
            ],
            closed: true,
            fill: Some("#3b2f4f".into()),
            ..Default::default()
        },
        PathDescriptor {
            entity_id: "guide".into(),
            revision: Revision::Number(1.0),
            points: vec![
                point(-20.0, 200.0),
                point(120.0, 230.0),
                point(260.0, 200.0),
                point(380.0, 230.0),
            ],
            closed: false,
            stroke: Some("#e0b85c".into()),
            ..Default::default()
        },
    ]
}

/// An engine-style buffer (STORAGE usage) of vec4<f32> positions.
fn storage_buffer(gpu: &GpuContext, vertices: &[[f32; 4]], label: &str) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (vertices.len() * 16) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bytes: Vec<u8> = vertices
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    gpu.queue.write_buffer(&buffer, 0, &bytes);
    buffer
}

/// App-owned GPU geometry: vec4<f32> positions, 16-byte stride, uploaded
/// once and drawn by the viewports straight from the buffer.
fn gpu_buffer(gpu: &GpuContext, vertices: &[[f32; 4]], label: &str) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (vertices.len() * 16) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bytes: Vec<u8> = vertices
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    gpu.queue.write_buffer(&buffer, 0, &bytes);
    buffer
}

fn setup_viewports(gpu: &GpuContext, viewports: &ViewportHost, window: &slint::Weak<AppWindow>) {
    let plan = viewports.add_2d("plan");
    plan.set_paths(paths());
    plan.set_show_control_points(true);
    plan.set_units(Some("mm".into()));
    // A dimension line the app keeps on the GPU.
    let line = gpu_buffer(
        gpu,
        &[
            [0.0, -30.0, 0.0, 1.0],
            [220.0, -30.0, 0.0, 1.0],
            [0.0, -36.0, 0.0, 1.0],
            [0.0, -24.0, 0.0, 1.0],
            [220.0, -36.0, 0.0, 1.0],
            [220.0, -24.0, 0.0, 1.0],
        ],
        "dimension line",
    );
    plan.set_external(vec![ExternalPath2D {
        vertices: line,
        vertex_count: 6,
        topology: wgpu::PrimitiveTopology::LineList,
        color: [0.44, 0.78, 1.0, 1.0],
    }]);
    let weak = window.clone();
    let selection_plan = plan.clone();
    plan.on_pick(move |hit| {
        let id = hit
            .as_ref()
            .map(|hit| hit.entity_id.clone())
            .unwrap_or_default();
        selection_plan.set_selection(&[id.as_str()]);
        if let Some(window) = weak.upgrade() {
            window.set_selection(id.into());
        }
    });

    let model = viewports.add_3d("model");
    model.set_meshes(meshes());
    model.set_units(Some("m".into()));
    // A ring of triangles the app keeps on the GPU, drawn lit.
    let mut ring = Vec::new();
    for i in 0..48 {
        let (a, b) = (
            std::f32::consts::TAU * i as f32 / 48.0,
            std::f32::consts::TAU * (i + 1) as f32 / 48.0,
        );
        for (angle, radius, height) in [(a, 2.0, 0.0), (b, 2.0, 0.0), (a, 2.0, 0.15)] {
            ring.push([radius * angle.cos(), height, radius * angle.sin(), 1.0]);
        }
    }
    let count = ring.len() as u32;
    let mut ring_mesh = ExternalMesh::new("ring", storage_buffer(gpu, &ring, "ring"), 0, count, 1);
    ring_mesh.color = [0.43, 0.78, 1.0, 1.0];
    model.set_external(vec![ring_mesh]);
    // The transform gizmo follows the picked mesh; drags move it live.
    model.set_gizmo(Some(GizmoOptions::new("cube", GizmoMode::Translate)));
    let weak = window.clone();
    let selection_model = model.clone();
    model.on_pick(move |hit| {
        let id = hit
            .as_ref()
            .map(|hit| hit.entity_id.clone())
            .unwrap_or_default();
        selection_model.set_selection(&[id.as_str()]);
        selection_model.set_gizmo(
            (!id.is_empty()).then(|| GizmoOptions::new(id.clone(), GizmoMode::Translate)),
        );
        if let Some(window) = weak.upgrade() {
            window.set_selection(id.into());
        }
    });
}

/// One open window and its viewports (which own GPU textures and buffers).
struct OpenWindow {
    id: String,
    hosted: Rc<ShellHostedWindow<AppWindow>>,
    viewports: ViewportHost,
}

struct App {
    gpu: GpuContext,
    dark: Rc<Cell<bool>>,
    windows: RefCell<Vec<OpenWindow>>,
}

impl App {
    fn set_theme(&self, dark: bool) {
        self.dark.set(dark);
        let theme = if dark {
            ThemeName::Dark
        } else {
            ThemeName::Light
        };
        for open in self.windows.borrow().iter() {
            open.hosted.window.set_theme(theme);
        }
    }

    /// Drops windows the host no longer has, with their viewport resources.
    fn prune(&self, open: &[String]) {
        self.windows
            .borrow_mut()
            .retain(|window| open.contains(&window.id));
    }
}

fn commands(host: &WindowHost, identity: &WindowIdentity, app: &Rc<App>) -> Rc<Commands> {
    let theme_app = Rc::downgrade(app);
    let mut actions = vec![
        Action::new("file.new", "New project").shortcut("Ctrl N"),
        Action::new("file.open", "Open…").shortcut("Ctrl O"),
        Action::new("file.export", "Export SVG").aliases(["vector"]),
        Action::new("file.print", "Print").disabled(Some("No printer connected")),
        Action::new("edit.undo", "Undo").shortcut("Ctrl Z"),
        Action::new("view.theme", "Toggle theme")
            .shortcut("Ctrl Shift L")
            .on_invoke(move || {
                if let Some(app) = theme_app.upgrade() {
                    app.set_theme(!app.dark.get());
                }
            }),
    ];
    let window_actions = host.window_commands(
        &identity.window_id,
        &PANELS
            .iter()
            .map(|(id, title, _)| (*id, *title))
            .collect::<Vec<_>>(),
    );
    let window_items: Vec<MenuItem> = window_actions
        .iter()
        .map(|action| MenuItem::of(action.id.clone()))
        .collect();
    actions.extend(window_actions);
    Rc::new(
        Commands::new(
            actions,
            vec![
                Menu::new(
                    "file",
                    "File",
                    vec![
                        MenuItem::of("file.new"),
                        MenuItem::of("file.open"),
                        MenuItem::separator("sep"),
                        MenuItem::of("file.export"),
                        MenuItem::of("file.print"),
                    ],
                ),
                Menu::new("edit", "Edit", vec![MenuItem::of("edit.undo")]),
                Menu::new(
                    "view",
                    "View",
                    vec![
                        MenuItem::of("view.theme"),
                        MenuItem::of(tools_frontend_slint::commands::SETTINGS_ACTION_ID),
                    ],
                ),
                Menu::new(
                    "window",
                    "Window",
                    vec![
                        MenuItem::submenu(
                            "move",
                            "Move to new window",
                            window_items.clone()[..PANELS.len()].to_vec(),
                        ),
                        MenuItem::separator("sep"),
                        window_items[PANELS.len()].clone(),
                    ],
                ),
            ],
        )
        .with_settings_action("Settings…", Some("Ctrl ,")),
    )
}

fn factory(app: Rc<App>) -> WindowFactory {
    Rc::new(
        move |host: &WindowHost, identity: &WindowIdentity, _panels: &[String]| {
            let window = AppWindow::new().map_err(|error| error.to_string())?;
            window.install_runtime();
            window.set_theme(if app.dark.get() {
                ThemeName::Dark
            } else {
                ThemeName::Light
            });
            window.set_window_label(if identity.secondary {
                format!("Window {}", identity.window_id).into()
            } else {
                "Main window".into()
            });
            let catalogue = commands(host, identity, &app);

            let toasts = tools_frontend_slint::install_toasts(&window);
            let toast_source = toasts.clone();
            window.on_show_toast(move |kind| {
                let _ = match kind.as_str() {
                    "success" => toast_source.show(
                        "Project saved to disk.",
                        ToastOptions::kind(Kind::Success).title("Saved"),
                    ),
                    "warning" => toast_source.show(
                        "The layer was deleted.",
                        ToastOptions::kind(Kind::Warning).action(ToastAction::new("Undo", || {})),
                    ),
                    "error" => toast_source.show(
                        "The export could not be written.",
                        ToastOptions::kind(Kind::Error).action(ToastAction::new("Retry", || {})),
                    ),
                    _ => toast_source.info("Autosave is on."),
                };
            });
            let theme_app = Rc::downgrade(&app);
            window.on_toggle_theme(move || {
                if let Some(app) = theme_app.upgrade() {
                    app.set_theme(!app.dark.get());
                }
            });
            let weak = window.as_weak();
            let context_catalogue = catalogue.clone();
            window.on_context_menu(move |x, y| {
                if let Some(window) = weak.upgrade() {
                    window.show_context_menu(
                        &context_catalogue,
                        &[
                            MenuItem::of("file.new"),
                            MenuItem::of("file.open"),
                            MenuItem::separator("sep"),
                            MenuItem::of("file.export"),
                            MenuItem::of("file.print"),
                        ],
                        x,
                        y,
                    );
                }
            });
            let preview_app = Rc::downgrade(&app);
            let theme_preview: Rc<dyn Fn(&str)> = Rc::new(move |value: &str| {
                if let Some(app) = preview_app.upgrade() {
                    app.set_theme(value == "dark");
                }
            });
            let _settings = tools_frontend_slint::install_settings(
                &window,
                settings_registration(theme_preview),
                SettingsDraft::new(),
            );

            let (detach_host, window_id) = (host.clone(), identity.window_id.clone());
            let hooks = DockHooks {
                detach: Some(Rc::new(move |panel: &str, at: (f64, f64)| {
                    detach_host
                        .detach(&window_id, panel, Some(at))
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })),
                ..Default::default()
            };
            let mut registration = DockingRegistration::new("slint-shell-example");
            registration.preference_store = Some(Arc::new(JsonFilePreferenceStore::new(
                std::env::temp_dir().join("slint-shell-example"),
            )));
            registration.host_scope = Some(identity.persistence_scope());
            let dock = tools_frontend_slint::install_dock(
                &window,
                panels(),
                create_named_slot_layout(NamedSlotWidths::default()),
                Some(registration),
                hooks,
            );

            let viewports = tools_frontend_slint::install_viewports(&window, app.gpu.clone());
            setup_viewports(&app.gpu, &viewports, &window.as_weak());
            let hosted = ShellHostedWindow::new(host, identity, window, dock);
            // Set through the hosted window so the Window menu stays current as panels move.
            hosted.set_commands(catalogue);
            app.windows.borrow_mut().push(OpenWindow {
                id: identity.window_id.clone(),
                hosted: hosted.clone(),
                viewports,
            });
            Ok(hosted as Rc<dyn HostedWindow>)
        },
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = options();
    // The host owns the device and gives Slint the same one.
    let gpu = GpuContext::new(&GpuOptions::default())?;
    eprintln!("GPU: {}", gpu.describe());
    gpu.select_slint_backend()?;

    // `--dark` wins; otherwise start in the theme saved in Settings.
    let (saved, _) = load_draft(&settings_registration(Rc::new(|_: &str| {})));
    let dark = options.dark
        || matches!(saved.get("theme"), Some(DraftValue::Text(theme)) if theme == "dark");
    let app = Rc::new(App {
        gpu,
        dark: Rc::new(Cell::new(dark)),
        windows: RefCell::default(),
    });
    let host = WindowHost::new(
        "slint-shell-example",
        "example-project",
        PANELS.iter().map(|(id, _, _)| (*id).to_owned()).collect(),
        factory(app.clone()),
    );
    // A closed window leaves the host; release it after its close handler returns.
    let (prune_app, prune_host) = (Rc::downgrade(&app), host.clone());
    host.subscribe(move |_, _| {
        let (app, host) = (prune_app.clone(), prune_host.clone());
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(app) = app.upgrade() {
                app.prune(&host.window_ids());
            }
        });
    });
    host.open_main()?;

    if let Some(path) = options.screenshot.clone() {
        let app = app.clone();
        slint::Timer::single_shot(Duration::from_millis(1500), move || {
            let window = app.windows.borrow()[0].hosted.clone();
            match window.window.window().take_snapshot() {
                Ok(snapshot) => match write_png(
                    &path,
                    snapshot.width(),
                    snapshot.height(),
                    snapshot.as_bytes(),
                ) {
                    Ok(()) => eprintln!("wrote {path}"),
                    Err(error) => eprintln!("could not write {path}: {error}"),
                },
                Err(error) => eprintln!("snapshot failed: {error}"),
            }
            let _ = slint::quit_event_loop();
        });
    }
    if options.monitors {
        let (app, host) = (app.clone(), host.clone());
        slint::Timer::single_shot(Duration::from_millis(500), move || {
            let window = app.windows.borrow()[0].hosted.clone();
            let monitors = tools_frontend_slint::windows::monitors(window.window.window());
            for monitor in &monitors {
                println!(
                    "monitor {:?} at {},{} size {}x{} scale {} primary {}",
                    monitor.name,
                    monitor.x,
                    monitor.y,
                    monitor.width,
                    monitor.height,
                    monitor.scale_factor,
                    monitor.primary
                );
            }
            let at = tools_frontend_slint::windows::HostedWindow::position(&*window);
            let other = tools_frontend_slint::windows::point_on_other_monitor(&monitors, at, 40.0);
            println!(
                "main window at {},{}; another monitor: {:?}",
                at.0, at.1, other
            );
            let Some(point) = other else {
                let _ = slint::quit_event_loop();
                return;
            };
            // Send the first panel there, as "Map on the other monitor" would.
            let panel = PANELS[0].0;
            match host.detach_to("main", panel, point) {
                Ok(id) => {
                    let (app, monitors, host) = (app.clone(), monitors.clone(), host.clone());
                    slint::Timer::single_shot(Duration::from_millis(800), move || {
                        let opened =
                            app.windows
                                .borrow()
                                .iter()
                                .find(|open| open.id == id)
                                .map(|open| {
                                    tools_frontend_slint::windows::HostedWindow::position(
                                        &*open.hosted,
                                    )
                                });
                        match opened {
                            Some(at) => {
                                let on = monitors
                                    .iter()
                                    .find(|monitor| monitor.contains(at.0, at.1))
                                    .and_then(|monitor| monitor.name.clone());
                                println!(
                                    "detached '{panel}' to window {id} at {},{} on {:?}",
                                    at.0, at.1, on
                                );
                            }
                            None => println!(
                                "detached '{panel}' to window {id}, but it is not among the open windows"
                            ),
                        }
                        // Leave the example's saved layout as it was.
                        if let Err(error) = host.return_to_main(&id) {
                            println!("could not return the panel: {error}");
                        }
                        let _ = slint::quit_event_loop();
                    });
                }
                Err(error) => {
                    println!("detach failed: {error}");
                    let _ = slint::quit_event_loop();
                }
            }
        });
    }
    if let Some(frames) = options.bench {
        bench(app.clone(), frames);
    }
    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn write_png(
    path: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(path)?),
        width,
        height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// Orbits the 3D viewport every frame and reports frame-to-frame times (from
/// Slint's rendering notifier) and the viewport's render submission time.
fn bench(app: Rc<App>, frames: u32) {
    let window = app.windows.borrow()[0].hosted.window.as_weak();
    let stamps: Rc<RefCell<Vec<Instant>>> = Rc::default();
    let record = stamps.clone();
    if let Some(window) = window.upgrade() {
        let _ = window.window().set_rendering_notifier(move |state, _| {
            if matches!(state, slint::RenderingState::AfterRendering) {
                record.borrow_mut().push(Instant::now());
            }
        });
    }
    let viewports = app.windows.borrow()[0].viewports.clone();
    let renders: Rc<RefCell<Vec<Duration>>> = Rc::default();
    let tick = Rc::new(Cell::new(0u32));
    let timer = Rc::new(slint::Timer::default());
    let keep = timer.clone();
    let renders_in = renders.clone();
    let started = Rc::new(Cell::new(false));
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(1),
        move || {
            let _ = &keep;
            if !started.get() {
                // Let the first layout and fit happen; an idle window only
                // renders when asked.
                if stamps.borrow().len() < 5 {
                    if let Some(window) = window.upgrade() {
                        window.window().request_redraw();
                    }
                    return;
                }
                started.set(true);
                stamps.borrow_mut().clear();
                viewports.handle(ViewportEvent::pointer("model", 0, 0, 300.0, 200.0, 0));
            }
            let n = tick.get();
            if n >= frames {
                viewports.handle(ViewportEvent::pointer("model", 2, 0, 300.0, 200.0, 0));
                report(&stamps.borrow(), &renders_in.borrow());
                let _ = slint::quit_event_loop();
                return;
            }
            // Only advance when the previous frame was presented.
            if stamps.borrow().len() as u32 >= n {
                tick.set(n + 1);
                viewports.handle(ViewportEvent::pointer(
                    "model",
                    1,
                    0,
                    300.0 + (n % 200) as f64,
                    200.0,
                    0,
                ));
                viewports.flush();
                if let Some(time) = viewports.last_render_time("model") {
                    renders_in.borrow_mut().push(time);
                }
                if let Some(window) = window.upgrade() {
                    window.window().request_redraw();
                }
            }
        },
    );
}

fn report(stamps: &[Instant], renders: &[Duration]) {
    let mut intervals: Vec<f64> = stamps
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
        .collect();
    intervals.sort_by(f64::total_cmp);
    let mut submits: Vec<f64> = renders
        .iter()
        .map(|time| time.as_secs_f64() * 1000.0)
        .collect();
    submits.sort_by(f64::total_cmp);
    let percentile = |values: &[f64], p: f64| {
        values
            .get(((values.len() as f64 - 1.0) * p).round() as usize)
            .copied()
            .unwrap_or(f64::NAN)
    };
    println!(
        "frames {} | frame interval ms: median {:.2}, p95 {:.2}, max {:.2} | viewport render submit ms: median {:.3}, p95 {:.3}",
        intervals.len(),
        percentile(&intervals, 0.5),
        percentile(&intervals, 0.95),
        intervals.last().copied().unwrap_or(f64::NAN),
        percentile(&submits, 0.5),
        percentile(&submits, 0.95),
    );
}
