//! Behaviour tests against the library compiled into `ui/tests/test-window.slint`,
//! driven through Slint's testing backend and accessibility actions.

use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, Model};

use crate::generated::*;
use crate::{ShellWindow, ThemeName};

crate::shell_window!(TestWindow);

fn window() -> TestWindow {
    i_slint_backend_testing::init_no_event_loop();
    let window = TestWindow::new().unwrap();
    window.install_runtime();
    window
}

fn by_label(window: &TestWindow, label: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(window, label).next().unwrap_or_else(|| panic!("no element labelled {label:?}"))
}

#[test]
fn theme_switches_palette() {
    let window = window();
    assert_eq!(window.theme(), ThemeName::Light);
    window.set_theme(ThemeName::Dark);
    assert_eq!(window.theme(), ThemeName::Dark);
    assert_eq!(window.global::<Theme>().get_color().canvas, ThemeName::Dark.palette().canvas.to_slint());
    window.set_theme(ThemeName::Light);
    assert_eq!(window.global::<Theme>().get_color().accent, ThemeName::Light.palette().accent.to_slint());
}

#[test]
fn checkbox_and_switch_toggle_through_their_default_action() {
    let window = window();
    assert!(!window.get_grid());
    by_label(&window, "Show grid").invoke_accessible_default_action();
    assert!(window.get_grid());
    assert!(window.get_snap());
    by_label(&window, "Snap to grid").invoke_accessible_default_action();
    assert!(!window.get_snap());
}

#[test]
fn disabled_button_does_not_fire() {
    let window = window();
    by_label(&window, "Save").invoke_accessible_default_action();
    by_label(&window, "Disabled save").invoke_accessible_default_action();
    assert_eq!(window.get_saves(), 1);
}

#[test]
fn text_field_and_select_expose_their_values() {
    let window = window();
    window.set_name("Atelier".into());
    window.set_fabric("cotton".into());
    let combobox = ElementHandle::find_by_accessible_label(&window, "Fabric")
        .find(|element| element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Combobox))
        .expect("the select is a combobox labelled by its field label");
    assert_eq!(combobox.accessible_value().as_deref(), Some("cotton"));
}

#[test]
fn runtime_filter_is_installed() {
    let window = window();
    assert!(window.global::<ShellRuntime>().invoke_contains_text("Open Project".into(), "proj".into()));
}

#[test]
fn toggling_a_mixed_checkbox_clears_the_mixed_state() {
    let window = window();
    assert!(window.get_mixed());
    by_label(&window, "Mixed").invoke_accessible_default_action();
    assert!(!window.get_mixed());
}

#[test]
fn select_options_can_be_chosen_from_the_keyboard() {
    use slint::platform::Key;
    let window = window();
    window.show().unwrap();
    window.set_fabric("cotton".into());
    let combobox = ElementHandle::find_by_accessible_label(&window, "Fabric")
        .find(|element| element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Combobox))
        .unwrap();
    combobox.invoke_accessible_default_action();
    // The list opens on the selected Cotton; Down skips the disabled Silk.
    press(&window, Key::DownArrow);
    press(&window, Key::Return);
    assert_eq!(window.get_fabric(), "denim");
}
// Dialogs, menus, palette, toasts and settings on the shell test window.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::platform::{Key, WindowEvent};

use crate::settings::{SettingField, SettingKind as FieldKind, SettingScope, SettingsCategory, SettingsDraft, SettingsRegistration};
use crate::{Action, Commands, Menu, MenuItem};

crate::shell_window!(ShellTestWindow);

fn shell() -> ShellTestWindow {
    i_slint_backend_testing::init_no_event_loop();
    let window = ShellTestWindow::new().unwrap();
    window.install_runtime();
    window.show().unwrap();
    settle();
    window
}

/// Runs pending `changed` handlers and timers.
fn settle() {
    for _ in 0..3 {
        i_slint_backend_testing::mock_elapsed_time(1);
    }
}

fn press(window: &impl ComponentHandle, text: impl Into<slint::SharedString>) {
    let text = text.into();
    window.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.window().dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

fn type_text(window: &impl ComponentHandle, text: &str) {
    for ch in text.chars() {
        press(window, ch.to_string());
    }
}

fn ctrl(window: &impl ComponentHandle, text: &str) {
    window.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    press(window, text.to_string());
    window.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
    settle();
}

fn commands(log: Rc<RefCell<Vec<String>>>) -> Rc<Commands> {
    let action = |id: &str, label: &str| {
        let log = log.clone();
        let recorded = id.to_owned();
        Action::new(id, label).on_invoke(move || log.borrow_mut().push(recorded.clone()))
    };
    Rc::new(Commands::new(
        vec![
            action("view.grid", "Show grid").pressed(true),
            action("view.snap", "Snap").pressed(false),
            action("file.new", "New project").shortcut("Ctrl N"),
            action("file.export", "Export SVG").aliases(["vector"]),
            action("file.print", "Print").disabled(Some("No printer")),
        ],
        vec![Menu::new("file", "File", vec![MenuItem::of("file.new"), MenuItem::separator("sep"), MenuItem::of("file.export"), MenuItem::of("file.print")])],
    ))
}

#[test]
fn modal_closes_on_escape_and_reports_footer_actions() {
    let window = shell();
    window.set_modal_open(true);
    settle();
    assert_eq!(window.modal_depth(), 1);
    by_label_in(&window, "Export").invoke_accessible_default_action();
    assert_eq!(window.get_last_footer(), "export");
    press(&window, Key::Escape);
    assert!(!window.get_modal_open());
    settle();
    assert_eq!(window.modal_depth(), 0);
}

#[test]
fn confirm_modal_confirms() {
    let window = shell();
    window.set_confirm_open(true);
    settle();
    by_label_in(&window, "Delete").invoke_accessible_default_action();
    assert_eq!(window.get_confirms(), 1);
    assert!(!window.get_confirm_open());
}

#[test]
fn ctrl_k_opens_the_palette_which_filters_and_runs_actions() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    ctrl(&window, "k");
    assert!(window.global::<ShellCommands>().get_palette_open());
    assert_eq!(window.modal_depth(), 1);
    type_text(&window, "vect");
    press(&window, Key::DownArrow);
    press(&window, Key::Return);
    assert_eq!(*log.borrow(), ["file.export"]);
    assert!(!window.global::<ShellCommands>().get_palette_open());
}

#[test]
fn palette_arrow_keys_skip_disabled_actions() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    window.global::<ShellCommands>().set_palette_open(true);
    settle();
    // Up from nothing selects the last enabled action; Print is disabled.
    press(&window, Key::UpArrow);
    press(&window, Key::Return);
    assert_eq!(*log.borrow(), ["file.export"]);
}

#[test]
fn menu_bar_opens_and_runs_items_from_the_keyboard() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    settle();
    by_label_in(&window, "File").invoke_accessible_default_action();
    settle();
    // New project is active; Down skips the separator.
    press(&window, Key::DownArrow);
    press(&window, Key::Return);
    assert_eq!(*log.borrow(), ["file.export"]);
}

#[test]
fn toasts_publish_to_the_layer() {
    let window = shell();
    let toasts = crate::install_toasts(&window);
    toasts.show("Saved", crate::toasts::ToastOptions::kind(crate::toasts::ToastKind::Success).title("Project"));
    settle();
    assert_eq!(window.global::<ShellToasts>().get_toasts().row_count(), 1);
    assert!(ElementHandle::find_by_accessible_label(&window, "Project: Saved").next().is_some());
    by_label_in(&window, "Dismiss").invoke_accessible_default_action();
    i_slint_backend_testing::mock_elapsed_time(250);
    assert_eq!(window.global::<ShellToasts>().get_toasts().row_count(), 0);
}

#[test]
fn settings_button_opens_the_screen_and_cancel_closes_it() {
    let window = shell();
    let registration = SettingsRegistration::new(
        "test",
        1,
        vec![SettingsCategory {
            id: "general".into(),
            label: "General".into(),
            description: None,
            fields: vec![SettingField::new("autosave", "Autosave", SettingScope::Operator, FieldKind::Boolean { default: true })],
        }],
    );
    let opened = Rc::new(Cell::new(false));
    let controller = crate::install_settings(&window, registration, SettingsDraft::new());
    settle();
    by_label_in(&window, "Workspace settings").invoke_accessible_default_action();
    settle();
    opened.set(controller.is_open());
    assert!(opened.get());
    assert!(window.global::<ShellSettings>().get_open());
    by_label_in(&window, "Autosave").invoke_accessible_default_action();
    assert_eq!(controller.draft()["autosave"], crate::settings::DraftValue::Bool(false));
    press(&window, Key::Escape);
    assert!(!controller.is_open());
    assert!(!window.global::<ShellSettings>().get_open());
}

/// The first element with `label` whose role is a control (not its text).
fn by_label_in(window: &ShellTestWindow, label: &str) -> ElementHandle {
    use i_slint_backend_testing::AccessibleRole;
    i_slint_backend_testing::ElementQuery::from_root(window)
        .match_descendants()
        .match_accessible_label(label)
        .find_all()
        .into_iter()
        .find(|element| matches!(element.accessible_role(), Some(AccessibleRole::Button | AccessibleRole::Checkbox | AccessibleRole::ListItem)))
        .unwrap_or_else(|| panic!("no control labelled {label:?}"))
}


crate::shell_window!(DockTestWindow);

fn dock_window() -> (DockTestWindow, crate::docking::DockController) {
    use crate::docking::{create_named_slot_layout, DockPanelSpec, NamedSlotWidths};
    i_slint_backend_testing::init_no_event_loop();
    let window = DockTestWindow::new().unwrap();
    window.install_runtime();
    window.show().unwrap();
    let dock = crate::install_dock(
        &window,
        vec![
            DockPanelSpec::new("library", "Library"),
            DockPanelSpec::new("view-3d", "3D view").viewport(),
            DockPanelSpec::new("objects", "Objects"),
            DockPanelSpec::new("inspector", "Inspector"),
        ],
        create_named_slot_layout(NamedSlotWidths::default()),
        None,
        crate::DockHooks::default(),
    );
    settle();
    (window, dock)
}

fn control(window: &DockTestWindow, label: &str) -> ElementHandle {
    use i_slint_backend_testing::AccessibleRole;
    i_slint_backend_testing::ElementQuery::from_root(window)
        .match_descendants()
        .match_accessible_label(label)
        .find_all()
        .into_iter()
        .find(|element| matches!(element.accessible_role(), Some(AccessibleRole::Button | AccessibleRole::Tab)))
        .unwrap_or_else(|| panic!("no control labelled {label:?}"))
}

#[test]
fn dock_slots_follow_the_controller_layout() {
    let (window, _dock) = dock_window();
    let library = ElementHandle::find_by_accessible_label(&window, "Library content").next().unwrap();
    let objects = ElementHandle::find_by_accessible_label(&window, "Objects content").next().unwrap();
    // Library is the left column; objects sits in the right dock.
    assert!(library.absolute_position().x < 100.0);
    assert!(objects.absolute_position().x > 600.0);
    assert!(library.size().width > 0.0);
}

#[test]
fn the_move_dialog_floats_a_panel_from_the_window() {
    let (window, dock) = dock_window();
    control(&window, "Move Objects").invoke_accessible_default_action();
    settle();
    assert_eq!(window.global::<ShellDock>().get_moving_title(), "Objects");
    control(&window, "Float in workspace").invoke_accessible_default_action();
    settle();
    assert!(dock.layout().floating.iter().any(|window| window.group.panels.contains(&"objects".to_owned())));
    let objects = window.global::<ShellDock>().invoke_panel(window.global::<ShellDock>().get_panels(), "objects".into());
    assert!(objects.floating);
    assert_eq!((objects.x, objects.y), (60.0, 60.0));
}

#[test]
fn the_maximise_button_fills_the_surface_with_a_viewport() {
    let (window, dock) = dock_window();
    control(&window, "Maximize 3D view").invoke_accessible_default_action();
    settle();
    assert_eq!(dock.maximized().as_deref(), Some("view-3d"));
    assert!(window.global::<ShellDock>().get_maximized());
    control(&window, "Restore 3D view").invoke_accessible_default_action();
    assert!(dock.maximized().is_none());
}

/// Real windows: the dock's drag-out opens a second window through the host,
/// and closing that window gives the panel back.
#[test]
fn dragging_a_panel_out_opens_a_window_and_closing_it_returns_the_panel() {
    use crate::docking::{create_named_slot_layout, DockEvent, DockPanelSpec, NamedSlotWidths};
    use crate::windows::{HostedWindow, ShellHostedWindow, WindowFactory, WindowHost, WindowIdentity};
    i_slint_backend_testing::init_no_event_loop();
    let windows: Rc<RefCell<Vec<Rc<ShellHostedWindow<DockTestWindow>>>>> = Rc::default();
    let created = windows.clone();
    let factory: WindowFactory = Rc::new(move |host: &WindowHost, identity: &WindowIdentity, _panels: &[String]| {
        let window = DockTestWindow::new().map_err(|error| error.to_string())?;
        window.install_runtime();
        let detach_host = host.clone();
        let window_id = identity.window_id.clone();
        let hooks = crate::DockHooks {
            detach: Some(Rc::new(move |panel_id: &str, at: (f64, f64)| detach_host.detach(&window_id, panel_id, Some(at)).map(|_| ()).map_err(|error| error.to_string()))),
            ..Default::default()
        };
        let dock = crate::install_dock(
            &window,
            vec![DockPanelSpec::new("library", "Library"), DockPanelSpec::new("view-3d", "3D view").viewport(), DockPanelSpec::new("objects", "Objects"), DockPanelSpec::new("inspector", "Inspector")],
            create_named_slot_layout(NamedSlotWidths::default()),
            None,
            hooks,
        );
        let hosted = ShellHostedWindow::new(host, identity, window, dock);
        created.borrow_mut().push(hosted.clone());
        Ok(hosted as Rc<dyn HostedWindow>)
    });
    let host = WindowHost::new("test", "project", vec!["library".into(), "view-3d".into(), "objects".into(), "inspector".into()], factory);
    host.open_main().unwrap();
    settle();
    let main = windows.borrow()[0].clone();
    // "Move to new window" is offered once the host can detach.
    main.dock.handle(DockEvent::OpenMove("objects".into()));
    assert!(main.window.global::<ShellDock>().get_can_detach());
    // Drag the Objects header out past the right edge of the window.
    let objects = main.dock.view().panels.into_iter().find(|panel| panel.id == "objects").unwrap();
    let (x, y) = (objects.rect.x + 20.0, objects.rect.y + 10.0);
    main.dock.handle(DockEvent::CancelMove);
    main.dock.handle(DockEvent::HeaderPressed { panel_id: "objects".into(), x, y });
    main.dock.handle(DockEvent::PointerMoved { x: 1200.0, y });
    main.dock.handle(DockEvent::PointerReleased { x: 1200.0, y });
    settle();
    assert_eq!(windows.borrow().len(), 2);
    let child_id = host.owner_of("objects").unwrap();
    assert_ne!(child_id, "main");
    let child = windows.borrow()[1].clone();
    let visible = |window: &ShellHostedWindow<DockTestWindow>, id: &str| window.dock.view().panels.into_iter().find(|panel| panel.id == id).unwrap().visible;
    assert!(visible(&child, "objects") && !visible(&child, "library"));
    assert!(!visible(&main, "objects") && visible(&main, "library"));
    // The window's own close button returns the panel.
    child.window.window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
    settle();
    assert_eq!(host.owner_of("objects").as_deref(), Some("main"));
    assert!(visible(&main, "objects"));
    assert_eq!(host.window_ids(), ["main"]);
}

fn find(window: &ShellTestWindow, label: &str, role: i_slint_backend_testing::AccessibleRole) -> ElementHandle {
    i_slint_backend_testing::ElementQuery::from_root(window)
        .match_descendants()
        .match_accessible_label(label)
        .find_all()
        .into_iter()
        .find(|element| element.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

#[test]
fn dialogs_follow_the_accessibility_conventions() {
    use i_slint_backend_testing::AccessibleRole;
    let window = shell();
    window.set_modal_open(true);
    settle();
    let dialog = find(&window, "Export", AccessibleRole::Groupbox);
    assert_eq!(dialog.accessible_description().as_deref(), Some("dialog"));
    // Close buttons are labelled "Close".
    find(&window, "Close", AccessibleRole::Button).invoke_accessible_default_action();
    assert!(!window.get_modal_open());
    window.global::<ShellCommands>().set_palette_open(true);
    settle();
    assert_eq!(find(&window, "Command palette", AccessibleRole::Groupbox).accessible_description().as_deref(), Some("dialog"));
}

#[test]
fn toolbar_actions_show_disabled_reasons_and_pressed_state() {
    use i_slint_backend_testing::AccessibleRole;
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    settle();
    let print = find(&window, "Print", AccessibleRole::Button);
    assert_eq!(print.accessible_enabled(), Some(false));
    assert_eq!(print.accessible_description().as_deref(), Some("No printer"));
    print.invoke_accessible_default_action();
    let grid = find(&window, "Show grid", AccessibleRole::Button);
    assert_eq!(grid.accessible_checked(), Some(true));
    grid.invoke_accessible_default_action();
    assert_eq!(*log.borrow(), ["view.grid"]);
    // An unchecked toggle is still a toggle; an ordinary command is not.
    let snap = find(&window, "Snap", AccessibleRole::Button);
    assert_eq!((snap.accessible_checkable(), snap.accessible_checked()), (Some(true), Some(false)));
    assert_eq!(find(&window, "New project", AccessibleRole::Button).accessible_checkable(), Some(false));
    // The palette row reports the toggle too.
    window.global::<ShellCommands>().set_palette_open(true);
    settle();
    assert_eq!(find(&window, "Show grid", AccessibleRole::ListItem).accessible_checked(), Some(true));
    assert_eq!(find(&window, "Snap", AccessibleRole::ListItem).accessible_checkable(), Some(true));
}
