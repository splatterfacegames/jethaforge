//! Renders each parity scenario in both themes with the real Slint renderer
//! (winit + Skia) and writes `<out>/<id>-<theme>.png`.
//!
//! Run under a display server; headless boxes use Xvfb:
//! `xvfb-run -s "-screen 0 1920x1080x24" cargo run -p tools-frontend-slint-parity -- --out renders/slint`

use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc, time::Duration};

use serde::Deserialize;
use slint::ComponentHandle;
use tools_frontend_slint::docking::{DockPanelSpec, NamedSlotWidths, create_named_slot_layout};
use tools_frontend_slint::settings::{
    SettingField, SettingKind as FieldKind, SettingScope, SettingsCategory, SettingsDraft,
    SettingsRegistration,
};
use tools_frontend_slint::toasts::{ToastAction, ToastKind as Kind, ToastOptions};
use tools_frontend_slint::{Action, Commands, Menu, MenuItem, ShellWindow, ThemeName};

slint::include_modules!();
tools_frontend_slint::shell_window!(Harness);

#[derive(Deserialize)]
struct Catalog {
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize, Clone)]
struct Scenario {
    id: String,
    width: u32,
    height: u32,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut out = PathBuf::from("renders/slint");
    let mut only: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().expect("--out DIR").into(),
            "--only" => only = args.next(),
            other => panic!("unknown argument {other}"),
        }
    }
    std::fs::create_dir_all(&out).unwrap();
    let catalog: Catalog = serde_json::from_str(include_str!("../../scenarios.json")).unwrap();
    let jobs: VecDeque<(Scenario, ThemeName)> = catalog
        .scenarios
        .into_iter()
        .filter(|s| only.as_ref().is_none_or(|id| &s.id == id))
        .flat_map(|s| ThemeName::ALL.map(|theme| (s.clone(), theme)))
        .collect();

    let window = Harness::new().unwrap();
    window.install_runtime();
    let commands = sample_commands();
    window.set_commands(commands.clone());
    window.show_context_menu(
        &commands,
        &[
            MenuItem::of("file.new"),
            MenuItem::of("file.open"),
            MenuItem::separator("sep"),
            MenuItem::of("file.export"),
            MenuItem::of("file.print"),
        ],
        24.0,
        20.0,
    );
    let toasts = tools_frontend_slint::install_toasts(&window);
    toasts.show(
        "Project saved to disk.",
        ToastOptions::kind(Kind::Success)
            .title("Saved")
            .duration(None),
    );
    toasts.show(
        "The export could not be written.",
        ToastOptions::kind(Kind::Error)
            .duration(None)
            .action(ToastAction::new("Retry", || {})),
    );
    toasts.show(
        "Autosave is on.",
        ToastOptions::kind(Kind::Info)
            .duration(None)
            .dismissible(false),
    );
    let settings =
        tools_frontend_slint::install_settings(&window, sample_settings(), SettingsDraft::new());
    settings.open();
    // WorkspaceShell's six named slots and their minimum sizes.
    let _dock = tools_frontend_slint::install_dock(
        &window,
        vec![
            DockPanelSpec::new("library", "Library").min_size(Some(176.0), None),
            DockPanelSpec::new("view-3d", "Primary view")
                .viewport()
                .min_size(Some(240.0), Some(180.0)),
            DockPanelSpec::new("view-2d", "Secondary view")
                .viewport()
                .min_size(Some(240.0), Some(180.0)),
            DockPanelSpec::new("objects", "Objects").min_size(Some(220.0), None),
            DockPanelSpec::new("inspector", "Inspector").min_size(Some(220.0), None),
            DockPanelSpec::new("bottom", "Activity").min_size(None, Some(92.0)),
        ],
        create_named_slot_layout(NamedSlotWidths::default()),
        None,
        tools_frontend_slint::DockHooks::default(),
    );
    let jobs = Rc::new(RefCell::new(jobs));
    let weak = window.as_weak();
    // One job per tick: apply, let the window resize and paint, then snapshot.
    let step = Rc::new(RefCell::new(None::<Box<dyn Fn()>>));
    let step_inner = step.clone();
    *step.borrow_mut() = Some(Box::new(move || {
        let window = weak.unwrap();
        let Some((scenario, theme)) = jobs.borrow_mut().pop_front() else {
            slint::quit_event_loop().unwrap();
            return;
        };
        window.set_theme(theme);
        // Scenarios are torn down without closing their modals; start each from zero.
        window.global::<ShellRuntime>().set_modal_depth(0);
        window.set_scenario(scenario.id.as_str().into());
        window.window().set_size(slint::LogicalSize::new(
            scenario.width as f32,
            scenario.height as f32,
        ));
        let weak = window.as_weak();
        let out = out.clone();
        let step = step_inner.clone();
        slint::Timer::single_shot(Duration::from_millis(250), move || {
            let window = weak.unwrap();
            let snapshot = window.window().take_snapshot().expect("take_snapshot");
            let path = out.join(format!("{}-{}.png", scenario.id, theme.as_str()));
            if (snapshot.width(), snapshot.height()) != (scenario.width, scenario.height) {
                // The content's minimum size wins over the requested size; the report flags it.
                eprintln!(
                    "{}: rendered {}x{}, requested {}x{}",
                    scenario.id,
                    snapshot.width(),
                    snapshot.height(),
                    scenario.width,
                    scenario.height
                );
            }
            write_png(
                &path,
                snapshot.width(),
                snapshot.height(),
                snapshot.as_bytes(),
            );
            println!("{}", path.display());
            (step.borrow().as_ref().unwrap())();
        });
    }));
    let start = step.clone();
    slint::Timer::single_shot(Duration::from_millis(100), move || {
        (start.borrow().as_ref().unwrap())()
    });
    window.run().unwrap();
}

fn write_png(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(rgba)
        .unwrap();
}

/// The sample actions and menus of ../react/scenarios.tsx.
fn sample_commands() -> std::rc::Rc<Commands> {
    std::rc::Rc::new(Commands::new(
        vec![
            Action::new("file.new", "New project").shortcut("Ctrl N"),
            Action::new("file.open", "Open…").shortcut("Ctrl O"),
            Action::new("file.export", "Export SVG").aliases(["vector"]),
            Action::new("file.print", "Print").disabled(Some("No printer connected")),
            Action::new("edit.undo", "Undo").shortcut("Ctrl Z"),
            Action::new("view.grid", "Toggle grid").shortcut("G"),
        ],
        vec![
            Menu::new(
                "file",
                "File",
                vec![
                    MenuItem::of("file.new"),
                    MenuItem::of("file.open"),
                    MenuItem::submenu("recent", "Open recent", vec![MenuItem::of("file.open")]),
                    MenuItem::separator("sep"),
                    MenuItem::of("file.export"),
                    MenuItem::of("file.print"),
                ],
            ),
            Menu::new("edit", "Edit", vec![MenuItem::of("edit.undo")]),
            Menu::new("view", "View", vec![MenuItem::of("view.grid")]),
        ],
    ))
}

/// The sample settings of ../react/scenarios.tsx.
fn sample_settings() -> SettingsRegistration {
    let mut registration = SettingsRegistration::new(
        "parity",
        1,
        vec![
            SettingsCategory {
                id: "general".into(),
                label: "General".into(),
                description: None,
                fields: vec![
                    SettingField::new(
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
                    ),
                    SettingField::new(
                        "autosave",
                        "Autosave",
                        SettingScope::Operator,
                        FieldKind::Boolean { default: true },
                    )
                    .description("Save while you work."),
                ],
            },
            SettingsCategory {
                id: "editor".into(),
                label: "Editor".into(),
                description: Some("Applies to every project.".into()),
                fields: vec![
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
                    SettingField::new(
                        "units",
                        "Units label",
                        SettingScope::Device,
                        FieldKind::Text {
                            default: String::new(),
                            placeholder: Some("mm".into()),
                        },
                    ),
                ],
            },
        ],
    );
    registration.store = Some(std::sync::Arc::new(
        tools_frontend_slint::preferences::MemoryPreferenceStore::new(),
    ));
    registration
}
