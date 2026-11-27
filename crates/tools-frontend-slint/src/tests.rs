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
    ElementHandle::find_by_accessible_label(window, label)
        .next()
        .unwrap_or_else(|| panic!("no element labelled {label:?}"))
}

#[test]
fn theme_switches_palette() {
    let window = window();
    assert_eq!(window.theme(), ThemeName::Light);
    window.set_theme(ThemeName::Dark);
    assert_eq!(window.theme(), ThemeName::Dark);
    assert_eq!(
        window.global::<Theme>().get_color().canvas,
        ThemeName::Dark.palette().canvas.to_slint()
    );
    window.set_theme(ThemeName::Light);
    assert_eq!(
        window.global::<Theme>().get_color().accent,
        ThemeName::Light.palette().accent.to_slint()
    );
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
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Combobox)
        })
        .expect("the select is a combobox labelled by its field label");
    assert_eq!(combobox.accessible_value().as_deref(), Some("cotton"));
}

#[test]
fn runtime_filter_is_installed() {
    let window = window();
    assert!(
        window
            .global::<ShellRuntime>()
            .invoke_contains_text("Open Project".into(), "proj".into())
    );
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
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Combobox)
        })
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

use crate::settings::{
    SettingField, SettingKind as FieldKind, SettingScope, SettingsCategory, SettingsDraft,
    SettingsRegistration,
};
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
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

fn type_text(window: &impl ComponentHandle, text: &str) {
    for ch in text.chars() {
        press(window, ch.to_string());
    }
}

fn ctrl(window: &impl ComponentHandle, text: &str) {
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    press(window, text.to_string());
    window.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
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
        vec![Menu::new(
            "file",
            "File",
            vec![
                MenuItem::of("file.new"),
                MenuItem::separator("sep"),
                MenuItem::of("file.export"),
                MenuItem::of("file.print"),
            ],
        )],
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
    toasts.show(
        "Saved",
        crate::toasts::ToastOptions::kind(crate::toasts::ToastKind::Success).title("Project"),
    );
    settle();
    assert_eq!(window.global::<ShellToasts>().get_toasts().row_count(), 1);
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Project: Saved")
            .next()
            .is_some()
    );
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
            fields: vec![SettingField::new(
                "autosave",
                "Autosave",
                SettingScope::Operator,
                FieldKind::Boolean { default: true },
            )],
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
    assert_eq!(
        controller.draft()["autosave"],
        crate::settings::DraftValue::Bool(false)
    );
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
        .find(|element| {
            matches!(
                element.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Checkbox | AccessibleRole::ListItem)
            )
        })
        .unwrap_or_else(|| panic!("no control labelled {label:?}"))
}

crate::shell_window!(DockTestWindow);

fn dock_window() -> (DockTestWindow, crate::docking::DockController) {
    use crate::docking::{DockPanelSpec, NamedSlotWidths, create_named_slot_layout};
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
        .find(|element| {
            matches!(
                element.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Tab)
            )
        })
        .unwrap_or_else(|| panic!("no control labelled {label:?}"))
}

#[test]
fn dock_slots_follow_the_controller_layout() {
    let (window, _dock) = dock_window();
    let library = ElementHandle::find_by_accessible_label(&window, "Library content")
        .next()
        .unwrap();
    let objects = ElementHandle::find_by_accessible_label(&window, "Objects content")
        .next()
        .unwrap();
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
    assert!(
        dock.layout()
            .floating
            .iter()
            .any(|window| window.group.panels.contains(&"objects".to_owned()))
    );
    let objects = window
        .global::<ShellDock>()
        .invoke_panel(window.global::<ShellDock>().get_panels(), "objects".into());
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
    use crate::docking::{DockEvent, DockPanelSpec, NamedSlotWidths, create_named_slot_layout};
    use crate::windows::{
        HostedWindow, ShellHostedWindow, WindowFactory, WindowHost, WindowIdentity,
    };
    i_slint_backend_testing::init_no_event_loop();
    let windows: Rc<RefCell<Vec<Rc<ShellHostedWindow<DockTestWindow>>>>> = Rc::default();
    let created = windows.clone();
    let factory: WindowFactory = Rc::new(
        move |host: &WindowHost, identity: &WindowIdentity, _panels: &[String]| {
            let window = DockTestWindow::new().map_err(|error| error.to_string())?;
            window.install_runtime();
            let detach_host = host.clone();
            let window_id = identity.window_id.clone();
            let hooks = crate::DockHooks {
                detach: Some(Rc::new(move |panel_id: &str, at: (f64, f64)| {
                    detach_host
                        .detach(&window_id, panel_id, Some(at))
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })),
                ..Default::default()
            };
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
                hooks,
            );
            let hosted = ShellHostedWindow::new(host, identity, window, dock);
            created.borrow_mut().push(hosted.clone());
            Ok(hosted as Rc<dyn HostedWindow>)
        },
    );
    let host = WindowHost::new(
        "test",
        "project",
        vec![
            "library".into(),
            "view-3d".into(),
            "objects".into(),
            "inspector".into(),
        ],
        factory,
    );
    host.open_main().unwrap();
    settle();
    let main = windows.borrow()[0].clone();
    // "Move to new window" is offered once the host can detach.
    main.dock.handle(DockEvent::OpenMove("objects".into()));
    assert!(main.window.global::<ShellDock>().get_can_detach());
    // Drag the Objects header out past the right edge of the window.
    let objects = main
        .dock
        .view()
        .panels
        .into_iter()
        .find(|panel| panel.id == "objects")
        .unwrap();
    let (x, y) = (objects.rect.x + 20.0, objects.rect.y + 10.0);
    main.dock.handle(DockEvent::CancelMove);
    main.dock.handle(DockEvent::HeaderPressed {
        panel_id: "objects".into(),
        x,
        y,
    });
    main.dock.handle(DockEvent::PointerMoved { x: 1200.0, y });
    main.dock
        .handle(DockEvent::PointerReleased { x: 1200.0, y });
    settle();
    assert_eq!(windows.borrow().len(), 2);
    let child_id = host.owner_of("objects").unwrap();
    assert_ne!(child_id, "main");
    let child = windows.borrow()[1].clone();
    let visible = |window: &ShellHostedWindow<DockTestWindow>, id: &str| {
        window
            .dock
            .view()
            .panels
            .into_iter()
            .find(|panel| panel.id == id)
            .unwrap()
            .visible
    };
    assert!(visible(&child, "objects") && !visible(&child, "library"));
    assert!(!visible(&main, "objects") && visible(&main, "library"));
    // The window's own close button returns the panel.
    child
        .window
        .window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    settle();
    assert_eq!(host.owner_of("objects").as_deref(), Some("main"));
    assert!(visible(&main, "objects"));
    assert_eq!(host.window_ids(), ["main"]);
}

fn find(
    window: &ShellTestWindow,
    label: &str,
    role: i_slint_backend_testing::AccessibleRole,
) -> ElementHandle {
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
    assert_eq!(
        find(&window, "Command palette", AccessibleRole::Groupbox)
            .accessible_description()
            .as_deref(),
        Some("dialog")
    );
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
    assert_eq!(
        print.accessible_description().as_deref(),
        Some("No printer")
    );
    print.invoke_accessible_default_action();
    let grid = find(&window, "Show grid", AccessibleRole::Button);
    assert_eq!(grid.accessible_checked(), Some(true));
    grid.invoke_accessible_default_action();
    assert_eq!(*log.borrow(), ["view.grid"]);
    // An unchecked toggle is still a toggle; an ordinary command is not.
    let snap = find(&window, "Snap", AccessibleRole::Button);
    assert_eq!(
        (snap.accessible_checkable(), snap.accessible_checked()),
        (Some(true), Some(false))
    );
    assert_eq!(
        find(&window, "New project", AccessibleRole::Button).accessible_checkable(),
        Some(false)
    );
    // The palette row reports the toggle too.
    window.global::<ShellCommands>().set_palette_open(true);
    settle();
    assert_eq!(
        find(&window, "Show grid", AccessibleRole::ListItem).accessible_checked(),
        Some(true)
    );
    assert_eq!(
        find(&window, "Snap", AccessibleRole::ListItem).accessible_checkable(),
        Some(true)
    );
}

// The text-tool components: the prose editor, action shortcuts and marks.

crate::shell_window!(TextToolsTestWindow);

fn text_tools() -> TextToolsTestWindow {
    i_slint_backend_testing::init_no_event_loop();
    let window = TextToolsTestWindow::new().unwrap();
    window.install_runtime();
    window.show().unwrap();
    settle();
    window
}

fn chord(window: &impl ComponentHandle, modifiers: &[Key], text: impl Into<slint::SharedString>) {
    for modifier in modifiers {
        window.window().dispatch_event(WindowEvent::KeyPressed {
            text: (*modifier).into(),
        });
    }
    press(window, text);
    for modifier in modifiers.iter().rev() {
        window.window().dispatch_event(WindowEvent::KeyReleased {
            text: (*modifier).into(),
        });
    }
    settle();
}

#[test]
fn prose_editor_types_undoes_and_redoes() {
    let window = text_tools();
    window.invoke_focus_editor();
    settle();
    assert!(window.get_editor_focused());
    type_text(&window, "Hello");
    press(&window, " ");
    type_text(&window, "world");
    assert_eq!(window.get_prose(), "Hello world");
    assert_eq!(window.get_edits(), 11);
    assert_eq!(window.get_cursor_offset(), 11);
    ctrl(&window, "z");
    // One run of typing is one undo step (docs/slint-text-tools.md, undo granularity).
    assert_eq!(window.get_prose(), "");
    chord(&window, &[Key::Control, Key::Shift], "Z");
    assert_eq!(window.get_prose(), "Hello world", "Ctrl+Shift+Z redoes");
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "");
    ctrl(&window, "y");
    assert_eq!(window.get_prose(), "Hello world", "Ctrl+Y redoes");
    // A line break starts a new undo step.
    press(&window, Key::Return);
    type_text(&window, "Next");
    ctrl(&window, "z");
    assert_eq!(
        window.get_prose(),
        "Hello world
"
    );
}

#[test]
fn prose_editor_takes_mixed_scripts_and_reports_byte_offsets() {
    let window = text_tools();
    window.invoke_focus_editor();
    type_text(&window, "猫はcatです。");
    assert_eq!(window.get_prose(), "猫はcatです。");
    // 3 bytes per kana or kanji, 1 per Latin letter.
    assert_eq!(window.get_cursor_offset(), 3 + 3 + 3 + 3 + 3 + 3);
    press(&window, Key::LeftArrow);
    assert_eq!(
        window.get_cursor_offset(),
        15,
        "the caret steps over one character, not one byte"
    );
    press(&window, Key::Backspace);
    assert_eq!(window.get_prose(), "猫はcatで。");
    window.invoke_select(0, 6);
    settle();
    assert_eq!(
        (window.get_anchor_offset(), window.get_cursor_offset()),
        (0, 6)
    );
    type_text(&window, "犬が");
    assert_eq!(
        window.get_prose(),
        "犬がcatで。",
        "typing replaces the selection"
    );
}

#[test]
fn prose_editor_scrolls_to_keep_the_caret_in_view() {
    let window = text_tools();
    let scene: String = (0..400)
        .map(|index| {
            format!("Paragraph {index} of the scene, long enough to wrap in a narrow column.\n")
        })
        .collect();
    window.set_prose(scene.into());
    window.invoke_focus_editor();
    settle();
    assert_eq!(window.get_scroll_y(), 0.0);
    chord(&window, &[Key::Control], Key::End);
    assert!(
        window.get_scroll_y() > 1000.0,
        "Ctrl+End scrolled to the end: {}",
        window.get_scroll_y()
    );
    chord(&window, &[Key::Control], Key::Home);
    assert_eq!(window.get_scroll_y(), 0.0, "Ctrl+Home scrolled back");
}

#[test]
fn edits_made_from_code_are_undoable_steps() {
    let window = text_tools();
    window.invoke_focus_editor();
    type_text(&window, "The cat sat");
    // Insert at the caret: its own step, apart from the typing before it.
    window.invoke_replace_selection(" down".into());
    assert_eq!(window.get_prose(), "The cat sat down");
    assert_eq!(window.get_cursor_offset(), 16);
    assert_eq!(window.get_edits(), 12, "edited is reported once");
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "The cat sat");
    ctrl(&window, "y");
    assert_eq!(window.get_prose(), "The cat sat down");
    assert_eq!(
        window.get_cursor_offset(),
        16,
        "redo leaves the caret after the text"
    );
    // Replace a range (a glossary term, a QA fix): one step, however it is undone.
    window.invoke_replace_range(4, 7, "猫".into());
    assert_eq!(window.get_prose(), "The 猫 sat down");
    assert_eq!(
        (window.get_anchor_offset(), window.get_cursor_offset()),
        (7, 7)
    );
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "The cat sat down");
    // Typing over a selection is one step as well.
    window.invoke_select(0, 3);
    type_text(&window, "A");
    assert_eq!(window.get_prose(), "A cat sat down");
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "The cat sat down");
    // Back through the whole history.
    ctrl(&window, "z");
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "");
}

#[test]
fn setting_the_text_from_outside_clears_the_undo_history() {
    // Assigning `text` starts a new document; use replace-selection or replace-range to edit.
    let window = text_tools();
    window.invoke_focus_editor();
    type_text(&window, "abc");
    window.set_prose("replaced".into());
    settle();
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "replaced");
}

#[test]
fn prose_editor_is_a_labelled_text_input_with_its_text_as_value() {
    let window = text_tools();
    window.set_prose("First line\nSecond line".into());
    settle();
    let editor = ElementHandle::find_by_accessible_label(&window, "Scene text")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the editor is a text input named by its label");
    assert_eq!(
        editor.accessible_value().as_deref(),
        Some("First line\nSecond line")
    );
    assert_eq!(
        editor.accessible_placeholder_text().as_deref(),
        Some("Start writing")
    );
    // The row parts name themselves.
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Reviewed")
            .next()
            .is_some()
    );
    assert!(
        ElementHandle::find_by_accessible_label(&window, "tag </b>, problem")
            .next()
            .is_some()
    );
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Source segment")
            .next()
            .is_some()
    );
}

#[test]
fn marks_do_not_change_what_is_edited() {
    use crate::marks::{Mark, MarkColors, MarkKind, styled};
    let window = text_tools();
    let text = "The cat sat.";
    let colors = MarkColors::from(ThemeName::Light.palette());
    window.set_prose(text.into());
    window.set_prose_marks(styled(
        text,
        &[Mark::new(4..7, MarkKind::Glossary, "cat")],
        &colors,
    ));
    window.set_show_marks(true);
    assert!(
        !window.get_marks_visible(),
        "marks without the text they were built from are not drawn"
    );
    window.set_prose_marks_text(text.into());
    assert!(window.get_marks_visible());
    window.set_source(styled(
        text,
        &[Mark::new(8..11, MarkKind::Link, "marker-1")],
        &colors,
    ));
    window.invoke_focus_editor();
    settle();
    chord(&window, &[Key::Control], Key::End);
    type_text(&window, "!");
    assert_eq!(window.get_prose(), "The cat sat.!");
    assert!(
        !window.get_marks_visible(),
        "stale marks are hidden, so the typed text is never covered"
    );
    let text = window.get_prose();
    window.set_prose_marks(styled(
        &text,
        &[Mark::new(4..7, MarkKind::Glossary, "cat")],
        &colors,
    ));
    window.set_prose_marks_text(text);
    assert!(window.get_marks_visible());
    // An IME composition hides them until it ends.
    compose(&window, "に");
    assert!(!window.get_marks_visible());
    compose(&window, "");
    assert!(window.get_marks_visible());
}

#[test]
fn action_shortcuts_run_from_inside_the_editor_and_typing_is_left_alone() {
    let window = text_tools();
    let log = Rc::new(RefCell::new(Vec::new()));
    let record = |id: &'static str| {
        let log = log.clone();
        move || log.borrow_mut().push(id)
    };
    window.set_commands(Rc::new(Commands::new(
        vec![
            Action::new("file.save", "Save")
                .shortcut("Ctrl S")
                .on_invoke(record("save")),
            Action::new("segment.confirm", "Confirm segment")
                .shortcut("Ctrl Enter")
                .on_invoke(record("confirm")),
            Action::new("qa.next", "Next finding")
                .shortcut("F8")
                .on_invoke(record("next")),
            Action::new("file.print", "Print")
                .shortcut("Ctrl P")
                .disabled(Some("No printer"))
                .on_invoke(record("print")),
            Action::new("bare", "Bare key")
                .shortcut("S")
                .on_invoke(record("bare")),
        ],
        Vec::new(),
    )));
    window.invoke_focus_editor();
    settle();
    type_text(&window, "sSs");
    assert_eq!(window.get_prose(), "sSs", "bare keys type");
    ctrl(&window, "s");
    chord(&window, &[Key::Control], Key::Return);
    press(&window, Key::F8);
    ctrl(&window, "p");
    assert_eq!(*log.borrow(), ["save", "confirm", "next"]);
    assert_eq!(
        window.get_prose(),
        "sSs",
        "shortcut keys did not reach the editor"
    );
    // Not while a dialog is open: the palette takes the keyboard.
    ctrl(&window, "k");
    assert_eq!(window.modal_depth(), 1);
    ctrl(&window, "s");
    assert_eq!(log.borrow().len(), 3);
}

#[test]
fn action_shortcuts_run_from_a_whole_chord_whatever_the_window_activation() {
    // A self-test that dispatches a chord in one call (Ctrl down, key, Ctrl up)
    // while the window is inactive, or just after it came back, must still get
    // the shortcut and not the bare key: Housecat's injected Ctrl+S / Ctrl+Enter.
    let window = text_tools();
    let log = Rc::new(RefCell::new(Vec::new()));
    let record = |id: &'static str| {
        let log = log.clone();
        move || log.borrow_mut().push(id)
    };
    window.set_commands(Rc::new(Commands::new(
        vec![
            Action::new("file.save", "Save")
                .shortcut("Ctrl S")
                .on_invoke(record("save")),
            Action::new("segment.confirm", "Confirm segment")
                .shortcut("Ctrl Enter")
                .on_invoke(record("confirm")),
        ],
        Vec::new(),
    )));
    window.invoke_focus_editor();
    settle();
    let activate = |active: bool| {
        window
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(active));
        settle();
    };
    activate(false);
    ctrl(&window, "s");
    chord(&window, &[Key::Control], Key::Return);
    activate(true);
    ctrl(&window, "s");
    chord(&window, &[Key::Control], Key::Return);
    // Ctrl held across a deactivation and back: the platform clears and then re-sends it.
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    activate(false);
    activate(true);
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    press(&window, "s");
    window.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    settle();
    assert_eq!(
        *log.borrow(),
        ["save", "confirm", "save", "confirm", "save"]
    );
    assert_eq!(
        window.get_prose(),
        "",
        "no chord reached the editor as text"
    );
}

/// What the winit backend sends for `Ime::Preedit` and `Ime::Commit`.
fn compose(window: &impl ComponentHandle, preedit: &str) {
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    let event = InternalKeyEvent {
        event_type: KeyEventType::UpdateComposition,
        preedit_text: preedit.into(),
        preedit_selection: Some(preedit.len() as i32..preedit.len() as i32),
        ..Default::default()
    };
    window.window().dispatch_event(WindowEvent::internal(event));
    settle();
}

fn commit(window: &impl ComponentHandle, text: &str) {
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    let mut key_event = i_slint_core::input::KeyEvent::default();
    key_event.text = text.into();
    let event = InternalKeyEvent {
        event_type: KeyEventType::CommitComposition,
        key_event,
        ..Default::default()
    };
    window.window().dispatch_event(WindowEvent::internal(event));
    settle();
}

#[test]
fn ime_composition_stays_out_of_the_text_until_it_is_committed() {
    // The events are synthesised: this covers Slint's composition handling and
    // the editor's, not the Windows IME itself.
    let window = text_tools();
    window.invoke_focus_editor();
    type_text(&window, "猫は");
    compose(&window, "に");
    compose(&window, "にほ");
    compose(&window, "にほんご");
    assert!(window.get_composing());
    assert_eq!(window.get_preedit(), "にほんご");
    assert_eq!(
        window.get_prose(),
        "猫は",
        "composing text is not in the document"
    );
    assert_eq!(window.get_edits(), 2, "and does not report an edit");
    // The candidate window picks 日本語.
    compose(&window, "日本語");
    assert_eq!(window.get_prose(), "猫は");
    commit(&window, "日本語");
    assert!(!window.get_composing());
    assert_eq!(window.get_preedit(), "");
    assert_eq!(window.get_prose(), "猫は日本語");
    assert_eq!(
        window.get_cursor_offset(),
        15,
        "the caret is after the committed text"
    );
    assert_eq!(window.get_edits(), 3);
    // Composing in the middle of text, then cancelling (an empty preedit).
    press(&window, Key::LeftArrow);
    compose(&window, "ご");
    assert_eq!(window.get_prose(), "猫は日本語");
    compose(&window, "");
    assert!(!window.get_composing());
    assert_eq!(
        window.get_prose(),
        "猫は日本語",
        "a cancelled composition leaves the text alone"
    );
    // Undo takes the committed word out, and with it the typing it continued:
    // adjacent insertions are one undo step (docs/slint-text-tools.md).
    ctrl(&window, "z");
    assert_eq!(window.get_prose(), "");
}

#[test]
fn tab_leaves_the_editor_and_shift_tab_comes_back() {
    let window = text_tools();
    window.invoke_focus_editor();
    settle();
    type_text(&window, "a");
    press(&window, Key::Tab);
    assert!(
        !window.get_editor_focused(),
        "Tab moves focus on; it is not typed"
    );
    assert_eq!(window.get_prose(), "a");
    press(&window, Key::Backtab);
    assert!(
        window.get_editor_focused(),
        "Shift+Tab returns to the editor"
    );
}

#[test]
fn tabbing_into_the_editor_keeps_the_caret_instead_of_selecting_everything() {
    let window = text_tools();
    window.set_prose("First line\nSecond line".into());
    window.invoke_focus_editor();
    settle();
    window.invoke_select(6, 6);
    settle();
    press(&window, Key::Tab);
    assert!(!window.get_editor_focused());
    press(&window, Key::Backtab);
    settle();
    assert!(window.get_editor_focused());
    assert_eq!(
        (window.get_anchor_offset(), window.get_cursor_offset()),
        (6, 6),
        "the caret is where it was left"
    );
    type_text(&window, "x");
    assert_eq!(
        window.get_prose(),
        "First xline\nSecond line",
        "typing after Tab does not replace the text"
    );
    // Slint drops a selection when the focus leaves; the caret stays at its end.
    window.invoke_select(0, 5);
    settle();
    press(&window, Key::Tab);
    press(&window, Key::Backtab);
    settle();
    assert_eq!(
        (window.get_anchor_offset(), window.get_cursor_offset()),
        (5, 5)
    );
}

#[test]
fn announcements_are_live_regions_named_by_their_text() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log));
    ctrl(&window, "k");
    type_text(&window, "vect");
    press(&window, Key::DownArrow);
    // The highlighted command is exposed as a polite live region.
    let announced = ElementHandle::find_by_accessible_label(&window, "Export SVG")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text)
        })
        .expect("the palette announces the highlighted command");
    assert_eq!(
        announced.accessible_live_region(),
        Some(i_slint_backend_testing::AccessibleLiveness::Polite)
    );
}

// Find and replace, and the editor's context menu.

fn selection(window: &TextToolsTestWindow) -> (i32, i32) {
    (window.get_anchor_offset(), window.get_cursor_offset())
}

#[test]
fn ctrl_f_finds_as_you_type_and_enter_steps_through_the_matches() {
    let window = text_tools();
    window.set_prose("The cat sat on the Cat mat. cat".into());
    window.invoke_focus_editor();
    window.invoke_select(0, 0);
    settle();
    ctrl(&window, "f");
    assert!(window.get_find_open());
    assert!(!window.get_editor_focused(), "the find field has the focus");
    type_text(&window, "cat");
    assert_eq!(
        window.get_prose(),
        "The cat sat on the Cat mat. cat",
        "typing goes to the find field"
    );
    assert_eq!(window.get_find_query(), "cat");
    assert_eq!((window.get_find_count(), window.get_find_index()), (3, 0));
    assert_eq!(selection(&window), (4, 7));
    assert_eq!(window.get_find_status(), "1 of 3");
    press(&window, Key::Return);
    assert_eq!(selection(&window), (19, 22), "case is ignored by default");
    press(&window, Key::Return);
    assert_eq!(selection(&window), (28, 31));
    press(&window, Key::Return);
    assert_eq!(selection(&window), (4, 7), "the search wraps");
    chord(&window, &[Key::Shift], Key::Return);
    assert_eq!(
        selection(&window),
        (28, 31),
        "Shift+Enter goes back, wrapping too"
    );
    press(&window, Key::F3);
    assert_eq!(selection(&window), (4, 7));

    window.set_find_match_case(true);
    window.invoke_select(0, 0);
    window.invoke_find_next();
    assert_eq!(window.get_find_status(), "1 of 2");
    window.invoke_find_next();
    assert_eq!(
        selection(&window),
        (28, 31),
        "with match case, Cat is skipped"
    );

    type_text(&window, "x");
    assert_eq!(window.get_find_status(), "No results");
    press(&window, Key::Escape);
    assert!(!window.get_find_open());
    assert!(
        window.get_editor_focused(),
        "Esc gives the focus back to the text"
    );

    // Opening the bar again with a query already there selects the first match from the caret.
    window.set_find_match_case(false);
    window.set_find_query("cat".into());
    window.invoke_select(0, 0);
    settle();
    ctrl(&window, "f");
    settle();
    assert_eq!(
        selection(&window),
        (4, 7),
        "the match stays selected while the find field has the focus"
    );
    press(&window, Key::Return);
    assert_eq!(selection(&window), (19, 22));
}

#[test]
fn replace_one_and_replace_all_are_undoable_steps() {
    let window = text_tools();
    let text = "2026-11-23 and 2025-01-02 and 2024-05-06";
    window.set_prose(text.into());
    window.invoke_focus_editor();
    window.invoke_select(0, 0);
    settle();
    ctrl(&window, "h");
    assert!(window.get_find_open());
    window.set_find_regex(true);
    window.set_find_query(r"(\d+)-(\d+)-(\d+)".into());
    window.set_find_replacement("$3/$2/$1".into());
    window.invoke_find_next();
    assert_eq!((window.get_find_count(), selection(&window)), (3, (0, 10)));
    // Replace the selected match: groups are expanded, and the next match is selected.
    window.invoke_replace_current();
    assert_eq!(
        window.get_prose(),
        "23/11/2026 and 2025-01-02 and 2024-05-06"
    );
    assert_eq!(selection(&window), (15, 25));
    assert_eq!(window.get_find_status(), "1 of 2");
    // Replace all: every remaining match, as one undo step.
    window.invoke_replace_all();
    assert_eq!(
        window.get_prose(),
        "23/11/2026 and 02/01/2025 and 06/05/2024"
    );
    assert_eq!(window.get_find_status(), "Replaced 2");
    window.invoke_focus_editor();
    settle();
    ctrl(&window, "z");
    assert_eq!(
        window.get_prose(),
        "23/11/2026 and 2025-01-02 and 2024-05-06",
        "one undo takes Replace all back"
    );
    ctrl(&window, "z");
    assert_eq!(
        window.get_prose(),
        text,
        "and one more the single replacement"
    );

    // An invalid regular expression is reported, not searched.
    window.set_find_query("(unclosed".into());
    window.invoke_find_next();
    assert_eq!(window.get_find_count(), 0);
    assert!(
        window.get_find_status().contains("unclosed group"),
        "{}",
        window.get_find_status()
    );
    // A literal query takes the replacement as it is.
    window.set_find_regex(false);
    window.set_find_query("and".into());
    window.set_find_replacement("$1 &".into());
    window.invoke_select(0, 0);
    window.invoke_replace_all();
    assert_eq!(
        window.get_prose(),
        "2026-11-23 $1 & 2025-01-02 $1 & 2024-05-06"
    );
}

#[test]
fn the_editor_context_menu_has_app_items_above_its_own() {
    let window = text_tools();
    window.set_prose("The cat sat".into());
    window.invoke_focus_editor();
    settle();
    let item = |id: &str, label: &str| MenuEntry {
        kind: MenuItemKind::Action,
        key: id.into(),
        action_id: id.into(),
        label: label.into(),
        enabled: true,
        ..Default::default()
    };
    window.set_context_items(slint::ModelRc::new(slint::VecModel::from(vec![item(
        "app.lookup",
        "Look up in glossary",
    )])));

    // The Menu key opens it at the caret.
    press(&window, Key::Menu);
    assert_eq!(window.modal_depth(), 0, "a context menu is not a dialog");
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Editor menu")
            .next()
            .is_some()
    );
    for label in [
        "Look up in glossary",
        "Undo",
        "Redo",
        "Cut",
        "Copy",
        "Paste",
        "Select all",
        "Find",
    ] {
        assert!(
            ElementHandle::find_by_accessible_label(&window, label)
                .next()
                .is_some(),
            "{label} is in the menu"
        );
    }
    // Nothing is selected, so Cut and Copy are disabled.
    let enabled = |label: &str| {
        ElementHandle::find_by_accessible_label(&window, label)
            .next()
            .unwrap()
            .accessible_enabled()
    };
    assert_eq!(
        (enabled("Cut"), enabled("Copy"), enabled("Paste")),
        (Some(false), Some(false), Some(true))
    );
    // The first item is the app's; Enter runs it.
    press(&window, Key::Return);
    assert_eq!(window.get_last_context(), "app.lookup");
    assert!(window.get_editor_focused(), "the focus is back in the text");

    // The editor's own items act on the text.
    window.invoke_show_editor_menu(100.0, 100.0);
    settle();
    press(&window, Key::End);
    press(&window, Key::UpArrow);
    press(&window, Key::Return);
    assert_eq!(selection(&window), (0, 11), "Select all");
    window.invoke_show_editor_menu(100.0, 100.0);
    settle();
    press(&window, Key::End);
    press(&window, Key::Return);
    assert!(window.get_find_open(), "Find opens the find bar");
}

#[test]
fn decorations_say_what_the_caret_is_in_and_can_be_activated() {
    use crate::marks::{Mark, MarkKind};
    let window = text_tools();
    let text = "The cat sat on teh mat [[note-1]]";
    window.set_prose(text.into());
    let marks = vec![
        Mark::new(4..7, MarkKind::Glossary, "cat").labelled("Glossary: cat, 猫"),
        Mark::new(15..18, MarkKind::Squiggle, "teh"),
        Mark::new(23..33, MarkKind::Link, "note-1"),
        Mark::new(0..3, MarkKind::Highlight, "changed"),
    ];
    window.set_decorations(crate::editor_marks!(&marks));
    window.invoke_focus_editor();
    window.invoke_select(10, 10);
    settle();
    assert_eq!(window.get_caret_mark(), "", "the caret is in no decoration");
    // The caret enters the glossary term: its label is what a screen reader is told.
    window.invoke_select(5, 5);
    settle();
    assert_eq!(window.get_caret_mark(), "Glossary: cat, 猫");
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Glossary: cat, 猫")
            .any(|element| element.accessible_live_region()
                == Some(i_slint_backend_testing::AccessibleLiveness::Polite))
    );
    // Leaving it clears the label; entering another replaces it. The default label is the kind and target.
    window.invoke_select(16, 16);
    settle();
    assert_eq!(window.get_caret_mark(), "Problem: teh");
    window.invoke_select(20, 20);
    settle();
    assert_eq!(window.get_caret_mark(), "");
    // A selection is not "in" a mark.
    window.invoke_select(4, 7);
    settle();
    assert_eq!(window.get_caret_mark(), "");
    // Activating from the keyboard reports the target of the mark under the caret.
    window.invoke_activate_mark();
    assert_eq!(window.get_activated_mark(), "");
    window.invoke_select(25, 25);
    settle();
    window.invoke_activate_mark();
    assert_eq!(window.get_activated_mark(), "note-1");
    // Typing still edits the text under the decorations.
    window.invoke_select(33, 33);
    type_text(&window, "!");
    assert_eq!(window.get_prose(), "The cat sat on teh mat [[note-1]]!");
}

#[test]
fn spelling_suggestions_come_up_in_the_context_menu_and_fix_the_word() {
    use crate::spell::{DictionaryChecker, SpellAction, SpellSession};
    use std::rc::Rc;
    let aff = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\n";
    let dic = "5\nthe\ncat\nsat\non\nmat\n";
    let session = Rc::new(SpellSession::new(Box::new(
        DictionaryChecker::new("en-US", aff, dic).unwrap(),
    )));
    let window = text_tools();
    let text = "The cat sat on teh mat 猫";
    window.set_prose(text.into());
    let marks = session.marks(text);
    assert_eq!(
        marks
            .iter()
            .map(|mark| (mark.range.start, mark.range.end))
            .collect::<Vec<_>>(),
        [(15, 18)]
    );
    window.set_decorations(crate::editor_marks!(&marks));
    // The app fills the menu for the word the menu opens on.
    let weak = window.as_weak();
    let opening = session.clone();
    window.on_context_opening(move |offset| {
        let window = weak.unwrap();
        let text = window.get_prose();
        let items = opening
            .misspelling_at(&text, offset as usize)
            .map(|range| opening.menu(&text[range]))
            .unwrap_or_default();
        window.set_context_items(crate::spell_menu!(&items));
    });
    window.invoke_focus_editor();
    // On a correct word: only the editor's own items.
    window.invoke_select(5, 5);
    press(&window, Key::Menu);
    settle();
    assert_eq!(window.get_menu_offset(), 5);
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Undo")
            .next()
            .is_some()
    );
    assert!(
        ElementHandle::find_by_accessible_label(&window, "the")
            .next()
            .is_none()
    );
    press(&window, Key::Escape);
    settle();
    // On the misspelled one: its suggestions first.
    window.invoke_select(16, 16);
    press(&window, Key::Menu);
    settle();
    assert_eq!(window.get_menu_offset(), 16);
    assert!(
        ElementHandle::find_by_accessible_label(&window, "the")
            .next()
            .is_some(),
        "the suggestion is offered"
    );
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Ignore \u{201c}teh\u{201d}")
            .next()
            .is_some()
    );
    // The first item is the first suggestion: choose it.
    press(&window, Key::Return);
    settle();
    let chosen = window.get_last_context().to_string();
    assert_eq!(
        session.resolve(&chosen, 15..18),
        Some(SpellAction::Replace {
            range: 15..18,
            with: "the".into()
        })
    );
    window.invoke_replace_range(15, 18, "the".into());
    assert_eq!(window.get_prose(), "The cat sat on the mat 猫");
    assert!(session.marks(&window.get_prose()).is_empty());
    // One undo step puts the misspelling back.
    window.invoke_undo();
    assert_eq!(window.get_prose(), text);
}

#[test]
fn an_atomic_mark_is_one_unit_for_the_caret_selection_and_deletion() {
    use crate::marks::{Mark, MarkKind};
    let window = text_tools();
    let text = "ab{1}cd <b>x</b>";
    window.set_prose(text.into());
    let marks = vec![
        Mark::new(2..5, MarkKind::Tag, "{1}").atomic(),
        Mark::new(8..11, MarkKind::Tag, "<b>").atomic(),
        Mark::new(12..16, MarkKind::Tag, "</b>").atomic(),
        Mark::new(5..7, MarkKind::Glossary, "cd"),
    ];
    window.set_decorations(crate::editor_marks!(&marks));
    window.invoke_focus_editor();
    let at = |anchor: i32, cursor: i32| {
        window.invoke_select(anchor, cursor);
        settle();
        selection(&window)
    };
    // The arrow keys step over it.
    assert_eq!(at(2, 2), (2, 2));
    press(&window, Key::RightArrow);
    assert_eq!(
        selection(&window),
        (5, 5),
        "Right crosses the tag in one step"
    );
    press(&window, Key::LeftArrow);
    assert_eq!(selection(&window), (2, 2), "and Left crosses back");
    // A caret put inside from elsewhere goes to the nearer edge.
    assert_eq!(at(0, 0), (0, 0));
    assert_eq!(at(3, 3), (2, 2));
    assert_eq!(at(0, 0), (0, 0));
    assert_eq!(at(4, 4), (5, 5));
    // A mark that is not atomic can be entered.
    assert_eq!(at(6, 6), (6, 6));
    // A selection covers all of it or none.
    assert_eq!(at(0, 0), (0, 0));
    assert_eq!(
        at(0, 3),
        (0, 5),
        "a selection ending inside is extended over the tag"
    );
    assert_eq!(at(7, 7), (7, 7));
    assert_eq!(at(7, 4), (7, 2), "also backwards");
    assert_eq!(at(1, 1), (1, 1));
    assert_eq!(at(3, 10), (2, 11), "and both ends are kept out");
    assert_eq!(at(2, 2), (2, 2));
    chord(&window, &[Key::Shift], Key::RightArrow);
    assert_eq!(selection(&window), (2, 5), "Shift+Right selects the tag");
    chord(&window, &[Key::Shift], Key::LeftArrow);
    assert_eq!(selection(&window), (2, 2), "Shift+Left lets go of it");
    // Backspace after it and Delete before it remove all of it, as one undo step.
    assert_eq!(at(5, 5), (5, 5));
    press(&window, Key::Backspace);
    assert_eq!(window.get_prose(), "abcd <b>x</b>");
    window.invoke_undo();
    assert_eq!(window.get_prose(), text);
    assert_eq!(at(8, 8), (8, 8));
    press(&window, Key::Delete);
    assert_eq!(window.get_prose(), "ab{1}cd x</b>");
    window.invoke_undo();
    assert_eq!(window.get_prose(), text);
    // Beside ordinary text they delete one character.
    assert_eq!(at(7, 7), (7, 7));
    press(&window, Key::Backspace);
    assert_eq!(window.get_prose(), "ab{1}c <b>x</b>");
    window.invoke_undo();
    // A jump to just inside a tag from beside it lands back on the near side: only an
    // arrow key crosses.
    assert_eq!(at(2, 2), (2, 2));
    assert_eq!(
        at(3, 3),
        (2, 2),
        "a click just inside the near edge stays on that side"
    );
    assert_eq!(at(5, 5), (5, 5));
    assert_eq!(at(4, 4), (5, 5));
    // Word deletion stops at a tag instead of taking part of it.
    window.set_prose("ab {1}cd ef".into());
    let tagged = vec![Mark::new(3..6, MarkKind::Tag, "{1}").atomic()];
    window.set_decorations(crate::editor_marks!(&tagged));
    assert_eq!(at(2, 2), (2, 2));
    chord(&window, &[Key::Control], Key::Delete);
    assert_eq!(
        window.get_prose(),
        "ab{1}cd ef",
        "Ctrl+Delete takes the space and stops at the tag"
    );
    window.invoke_undo();
    assert_eq!(at(8, 8), (8, 8));
    chord(&window, &[Key::Control], Key::Backspace);
    assert_eq!(
        window.get_prose(),
        "ab {1} ef",
        "Ctrl+Backspace takes the word and stops at the tag"
    );
    window.invoke_undo();
    assert_eq!(window.get_prose(), "ab {1}cd ef");
    // Every Backspace and Delete chord takes the tag whole.
    assert_eq!(at(6, 6), (6, 6));
    chord(&window, &[Key::Alt], Key::Backspace);
    assert_eq!(
        window.get_prose(),
        "ab cd ef",
        "Option+Backspace after a tag"
    );
    window.invoke_undo();
    assert_eq!(at(3, 3), (3, 3));
    chord(&window, &[Key::Control, Key::Shift], Key::Delete);
    assert_eq!(
        window.get_prose(),
        "ab cd ef",
        "Ctrl+Shift+Delete before a tag"
    );
    window.invoke_undo();
    // New marks around the caret (the next segment was loaded) move it out.
    window.set_prose("abcdef".into());
    window.set_decorations(Default::default());
    assert_eq!(at(3, 3), (3, 3));
    window.set_prose("ab{1}cd".into());
    window.invoke_select(3, 3);
    let loaded = vec![Mark::new(2..5, MarkKind::Tag, "{1}").atomic()];
    window.set_decorations(crate::editor_marks!(&loaded));
    settle();
    assert!(
        matches!(selection(&window), (2, 2) | (5, 5)),
        "the caret is beside the tag, not in it: {:?}",
        selection(&window)
    );
    // Typing beside a tag leaves it whole.
    window.set_prose(text.into());
    window.set_decorations(crate::editor_marks!(&marks));
    assert_eq!(at(2, 2), (2, 2));
    type_text(&window, "!");
    assert_eq!(window.get_prose(), "ab!{1}cd <b>x</b>");
}

#[test]
fn word_deletion_stops_at_atoms() {
    use crate::marks::word_delete_stop;
    let text = "ab {1}cd ef {2}";
    let atoms = [(3, 6), (12, 15)];
    assert_eq!(word_delete_stop(text, 2, true, atoms), Some(3));
    assert_eq!(
        word_delete_stop(text, 0, true, atoms),
        Some(3),
        "within reach of the word after next"
    );
    assert_eq!(
        word_delete_stop(text, 6, true, atoms),
        None,
        "the next atom is two words away"
    );
    assert_eq!(word_delete_stop(text, 9, true, atoms), Some(12));
    assert_eq!(word_delete_stop(text, 8, false, atoms), Some(6));
    assert_eq!(
        word_delete_stop(text, 11, false, atoms),
        None,
        "a whole word lies between"
    );
    assert_eq!(word_delete_stop(text, 2, false, atoms), None);
    assert_eq!(word_delete_stop("plain words here", 5, true, []), None);
    // A paragraph break is not taken along.
    let text = "word\n\n{1}";
    assert_eq!(
        word_delete_stop(text, 0, true, [(6, 9)]),
        Some(4),
        "to the end of the line"
    );
    assert_eq!(
        word_delete_stop(text, 4, true, [(6, 9)]),
        Some(5),
        "then one break at a time"
    );
    let text = "{1}\n\nword";
    assert_eq!(
        word_delete_stop(text, 9, false, [(0, 3)]),
        Some(5),
        "back to the start of the line"
    );
    assert_eq!(word_delete_stop(text, 5, false, [(0, 3)]), Some(4));
}

#[test]
fn atom_lookup() {
    use crate::marks::atom_at;
    let atoms = [(2, 5), (8, 11)];
    assert_eq!(atom_at(atoms, 3, 0), Some((2, 5)));
    assert_eq!(atom_at(atoms, 2, 0), None);
    assert_eq!(atom_at(atoms, 5, 0), None);
    assert_eq!(atom_at(atoms, 5, -1), Some((2, 5)));
    assert_eq!(atom_at(atoms, 8, 1), Some((8, 11)));
    assert_eq!(atom_at(atoms, 8, -1), None);
    assert_eq!(atom_at([(4, 4)], 4, 1), None, "an empty range is no atom");
}

#[test]
fn a_right_click_inside_a_selection_reports_where_the_click_was() {
    use slint::platform::PointerEventButton;
    let window = text_tools();
    window.set_prose("teh recieved".into());
    window.invoke_focus_editor();
    window.invoke_select(0, 12);
    settle();
    let field = ElementHandle::find_by_accessible_label(&window, "Scene text")
        .next()
        .expect("the editor's text field");
    let origin = field.absolute_position();
    let position = slint::LogicalPosition::new(origin.x + 2.0, origin.y + 6.0);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Right,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Right,
        });
    settle();
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Editor menu")
            .next()
            .is_some(),
        "the menu opened"
    );
    assert_eq!(
        selection(&window),
        (0, 12),
        "the selection is kept for Cut and Copy"
    );
    assert_eq!(
        window.get_menu_offset(),
        0,
        "the offset is the click's, not the caret's at the other end"
    );
}

#[test]
fn backspace_removes_an_emoji_of_several_characters_whole() {
    use crate::marks::emoji_start;
    let flag = "\u{1F1EF}\u{1F1F5}";
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let thumb = "\u{1F44D}\u{1F3FD}";
    for emoji in [flag, family, thumb, "1\u{FE0F}\u{20E3}"] {
        let text = format!("ab{emoji}");
        assert_eq!(emoji_start(&text, text.len()), Some(2), "{emoji}");
    }
    // One character, a letter with an accent, plain text: the default is right.
    assert_eq!(emoji_start("ab\u{1F600}", 6), None);
    assert_eq!(emoji_start("abe\u{301}", 5), None);
    assert_eq!(emoji_start("abc", 3), None);
    assert_eq!(emoji_start("abc", 0), None);
    assert_eq!(
        emoji_start("a\u{1F600}", 2),
        None,
        "not a character boundary"
    );
    // A zero-width joiner between Devanagari letters is not an emoji.
    let conjunct = "\u{915}\u{94D}\u{200D}\u{937}\u{93F}";
    assert_eq!(emoji_start(conjunct, conjunct.len()), None);

    let window = text_tools();
    let text = format!("ab{family}cd{flag}");
    window.set_prose(text.as_str().into());
    window.invoke_focus_editor();
    let end = text.len() as i32;
    window.invoke_select(end, end);
    settle();
    press(&window, Key::Backspace);
    assert_eq!(
        window.get_prose(),
        format!("ab{family}cd"),
        "the flag goes whole"
    );
    press(&window, Key::Backspace);
    assert_eq!(window.get_prose(), format!("ab{family}c"));
    press(&window, Key::Backspace);
    press(&window, Key::Backspace);
    assert_eq!(window.get_prose(), "ab", "the family goes whole");
    window.invoke_undo();
    assert_eq!(
        window.get_prose(),
        format!("ab{family}"),
        "as one undo step"
    );
}

#[test]
fn a_text_field_names_the_input_that_takes_the_focus() {
    i_slint_backend_testing::init_no_event_loop();
    let window = TestWindow::new().unwrap();
    window.install_runtime();
    // The group and the input inside it both carry the label; a screen reader reads the input.
    let named: Vec<_> = ElementHandle::find_by_accessible_label(&window, "Project name").collect();
    assert!(
        named.iter().any(|element| element.accessible_role()
            == Some(i_slint_backend_testing::AccessibleRole::TextInput)),
        "roles with the label: {:?}",
        named
            .iter()
            .map(|element| element.accessible_role())
            .collect::<Vec<_>>()
    );
}

#[test]
fn escape_closes_a_modal_whose_field_has_the_focus() {
    let window = shell();
    window.set_modal_open(true);
    settle();
    // Click into the field: an app cannot reach into the modal's popup to focus it.
    let field = ElementHandle::find_by_accessible_label(&window, "File name")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the field's input");
    let (origin, size) = (field.absolute_position(), field.size());
    let position =
        slint::LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: slint::platform::PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
    settle();
    type_text(&window, "plan");
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("plan"),
        "the field has the focus and takes the typing"
    );
    assert!(
        window.get_modal_open(),
        "typing in the field leaves the modal open"
    );
    press(&window, Key::Escape);
    assert!(
        !window.get_modal_open(),
        "Escape reaches the modal from inside a field"
    );
}

#[test]
fn enter_in_the_palette_runs_the_first_match_when_none_is_highlighted() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    ctrl(&window, "k");
    type_text(&window, "vect");
    press(&window, Key::Return);
    assert_eq!(*log.borrow(), ["file.export"]);
    assert!(!window.global::<ShellCommands>().get_palette_open());
}

#[test]
fn enter_on_the_palettes_close_button_closes_without_running_a_command() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    ctrl(&window, "k");
    type_text(&window, "vect");
    press(&window, Key::Tab);
    press(&window, Key::Return);
    assert!(
        log.borrow().is_empty(),
        "no command ran: {:?}",
        log.borrow()
    );
    assert!(
        !window.global::<ShellCommands>().get_palette_open(),
        "Close closed the palette"
    );
}

fn set_active(window: &impl ComponentHandle, active: bool) {
    window
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(active));
    settle();
}

fn click_on(window: &impl ComponentHandle, element: &ElementHandle) {
    let (origin, size) = (element.absolute_position(), element.size());
    let position =
        slint::LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: slint::platform::PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
    settle();
}

#[test]
fn enter_in_the_palette_works_while_the_window_is_inactive() {
    // An inactive window still gets the keys a self-test dispatches, but no
    // control in it has `has-focus` then (Housecat's self-test, 2026-11-25).
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    ctrl(&window, "k");
    set_active(&window, false);
    type_text(&window, "vect");
    press(&window, Key::Return);
    assert_eq!(*log.borrow(), ["file.export"], "Enter ran the match");
    assert!(!window.global::<ShellCommands>().get_palette_open());
    // And on the Close button Enter still closes without running anything.
    set_active(&window, true);
    ctrl(&window, "k");
    type_text(&window, "vect");
    press(&window, Key::Tab);
    set_active(&window, false);
    press(&window, Key::Return);
    assert_eq!(log.borrow().len(), 1, "no command ran: {:?}", log.borrow());
    assert!(
        !window.global::<ShellCommands>().get_palette_open(),
        "Close closed the palette"
    );
}

#[test]
fn enter_in_the_find_and_replace_fields_works_while_the_window_is_inactive() {
    let window = text_tools();
    window.set_prose("a b a b a".into());
    window.invoke_focus_editor();
    window.invoke_select(0, 0);
    settle();
    ctrl(&window, "h");
    type_text(&window, "a");
    assert_eq!(window.get_find_status(), "1 of 3");
    set_active(&window, false);
    press(&window, Key::Return);
    assert_eq!(
        window.get_find_status(),
        "2 of 3",
        "Enter in the find field steps on"
    );
    chord(&window, &[Key::Shift], Key::Return);
    assert_eq!(window.get_find_status(), "1 of 3", "Shift+Enter steps back");
    set_active(&window, true);
    let replace = ElementHandle::find_by_accessible_label(&window, "Replace with")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the replace field's input");
    click_on(&window, &replace);
    type_text(&window, "c");
    set_active(&window, false);
    press(&window, Key::Return);
    assert_eq!(
        window.get_prose(),
        "c b a b a",
        "Enter in the replace field replaces the current match"
    );
    // As winit sends it: with the text the key has without modifiers, which tells
    // Ctrl+Alt from AltGr on Windows (a bare dispatched Ctrl+Alt+Enter reads as AltGr+Enter).
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    for modifier in [Key::Control, Key::Alt] {
        window.window().dispatch_event(WindowEvent::KeyPressed {
            text: modifier.into(),
        });
    }
    let mut key_event = i_slint_core::input::KeyEvent::default();
    key_event.text = Key::Return.into();
    #[allow(unused_mut)]
    let mut enter = InternalKeyEvent {
        event_type: KeyEventType::KeyPressed,
        key_event,
        ..Default::default()
    };
    // Only Windows has the field, and only there is Ctrl+Alt taken for AltGr.
    #[cfg(target_os = "windows")]
    {
        enter.text_without_modifiers = Key::Return.into();
    }
    window.window().dispatch_event(WindowEvent::internal(enter));
    for modifier in [Key::Alt, Key::Control] {
        window.window().dispatch_event(WindowEvent::KeyReleased {
            text: modifier.into(),
        });
    }
    settle();
    assert_eq!(
        window.get_prose(),
        "c b c b c",
        "Ctrl+Alt+Enter replaces all"
    );
}

#[test]
fn a_modal_opened_in_an_inactive_window_still_takes_the_focus() {
    // Housecat's self-test runs with the window in the background: a form opens, its
    // field takes the focus, and the typing must go there, not to what had it before.
    let window = shell();
    let scratch = ElementHandle::find_by_accessible_label(&window, "Scratch")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the scratch field's input");
    click_on(&window, &scratch);
    type_text(&window, "x");
    assert_eq!(
        scratch.accessible_value().as_deref(),
        Some("x"),
        "the scratch field has the focus"
    );
    set_active(&window, false);
    window.set_form_open(true);
    settle();
    type_text(&window, "draft");
    let field = ElementHandle::find_by_accessible_label(&window, "New name")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the field's input");
    assert_eq!(
        scratch.accessible_value().as_deref(),
        Some("x"),
        "nothing went to the field behind the modal"
    );
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("draft"),
        "the modal's field took the focus in an inactive window"
    );
    // And when the window comes back the focus is still there.
    set_active(&window, true);
    type_text(&window, "s");
    assert_eq!(field.accessible_value().as_deref(), Some("drafts"));
}

#[test]
fn a_focus_moved_from_a_timer_in_an_inactive_window_sticks() {
    let window = text_tools();
    set_active(&window, false);
    // The way an app focuses a field a moment after a view opens.
    let weak = window.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
        if let Some(window) = weak.upgrade() {
            window.invoke_focus_editor();
        }
    });
    i_slint_backend_testing::mock_elapsed_time(40);
    settle();
    type_text(&window, "y");
    assert_eq!(
        window.get_prose(),
        "y",
        "the editor focused from a timer gets the keys"
    );
}

#[test]
fn a_modals_content_can_take_the_focus_when_it_opens() {
    let window = shell();
    window.set_form_open(true);
    settle();
    type_text(&window, "draft");
    let field = ElementHandle::find_by_accessible_label(&window, "New name")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the field's input");
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("draft"),
        "the field had the focus as the modal opened"
    );
    press(&window, Key::Escape);
    assert!(!window.get_form_open(), "and Escape still closes the modal");
}

#[test]
fn find_and_replace_leave_atomic_tags_alone() {
    use crate::marks::{Mark, MarkKind};
    let window = text_tools();
    let text = "1 {11} a1b";
    window.set_prose(text.into());
    let marks = vec![Mark::new(2..6, MarkKind::Tag, "{11}").atomic()];
    window.set_decorations(crate::editor_marks!(&marks));
    window.invoke_focus_editor();
    window.invoke_select(0, 0);
    settle();
    window.invoke_open_find(true);
    window.set_find_query("1".into());
    settle();
    window.invoke_find_next();
    settle();
    assert_eq!(
        window.get_find_count(),
        2,
        "the two digits in the tag are not counted"
    );
    assert_eq!(
        window.get_find_status(),
        "1 of 2, 2 in tags",
        "and the status says how many were passed over"
    );
    window.set_find_replacement("2".into());
    window.invoke_replace_all();
    settle();
    assert_eq!(
        window.get_prose(),
        "2 {11} a2b",
        "Replace all does not rewrite the tag"
    );
    assert_eq!(window.get_find_status(), "Replaced 2, 2 in tags left");
    window.set_find_query("11".into());
    settle();
    window.invoke_find_next();
    settle();
    assert_eq!(
        window.get_find_status(),
        "No results outside tags, 1 in tags"
    );
}

#[test]
fn shortcuts_still_work_after_the_focused_control_is_removed() {
    let window = shell();
    let log = Rc::new(RefCell::new(Vec::new()));
    window.set_commands(commands(log.clone()));
    let field = ElementHandle::find_by_accessible_label(&window, "Scratch")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput)
        })
        .expect("the field's input");
    let (origin, size) = (field.absolute_position(), field.size());
    let position =
        slint::LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: slint::platform::PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
    settle();
    type_text(&window, "x");
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("x"),
        "the field has the focus"
    );
    // The view with the focused field goes away: nothing has the focus now.
    window.set_scratch_shown(false);
    settle();
    ctrl(&window, "k");
    assert!(
        window.global::<ShellCommands>().get_palette_open(),
        "Ctrl+K still opens the palette"
    );
}

#[test]
fn text_that_arrives_inside_an_atomic_tag_is_moved_after_it() {
    use crate::marks::{Mark, MarkKind};
    let window = text_tools();
    window.set_prose("ab{1}cd".into());
    let marks = vec![Mark::new(2..5, MarkKind::Tag, "{1}").atomic()];
    window.set_decorations(crate::editor_marks!(&marks));
    window.invoke_focus_editor();
    window.invoke_select(0, 0);
    settle();
    // Text arrives at a point inside the tag, as a middle-click paste or a drop there does
    // (the caret cannot be put there, so the insertion is made directly).
    window.invoke_replace_range(3, 3, "XY".into());
    settle();
    assert_eq!(
        window.get_prose(),
        "ab{1}XYcd",
        "the tag is whole and the text is after it"
    );
    // It is one step of the history, and the tag is never seen broken on the way.
    window.invoke_undo();
    assert_eq!(window.get_prose(), "ab{1}cd");
    chord(&window, &[Key::Control], "y");
    assert_eq!(
        window.get_prose(),
        "ab{1}XYcd",
        "redo brings it back after the tag"
    );
    window.invoke_undo();
    assert_eq!(window.get_prose(), "ab{1}cd");
    // Text typed beside a tag is left where it is.
    window.invoke_select(5, 5);
    settle();
    type_text(&window, "Z");
    assert_eq!(window.get_prose(), "ab{1}Zcd");
}

// --- ThreadMap ---------------------------------------------------------------------------

crate::thread_map!(MapTestWindow);

fn thread_map() -> MapTestWindow {
    i_slint_backend_testing::init_no_event_loop();
    let window = MapTestWindow::new().unwrap();
    window.install_thread_map();
    window.show().unwrap();
    settle();
    window
}

#[test]
fn the_map_is_walked_with_the_arrow_keys() {
    let window = thread_map();
    window.invoke_focus_map();
    settle();
    // Coming in with nothing selected starts on the first thread's first place.
    assert_eq!(
        (
            window.get_selected_thread().as_str(),
            window.get_selected().as_str()
        ),
        ("corran", "c-1")
    );
    assert_eq!(window.get_changes(), "<corran>[c-1]");
    let sel = |window: &MapTestWindow| {
        (
            window.get_selected_thread().to_string(),
            window.get_selected().to_string(),
        )
    };
    let at = |thread: &str, id: &str| (thread.to_owned(), id.to_owned());
    // Along the thread.
    press(&window, Key::RightArrow);
    press(&window, Key::RightArrow);
    assert_eq!(sel(&window), at("corran", "c-7"));
    press(&window, Key::LeftArrow);
    assert_eq!(sel(&window), at("corran", "c-4"));
    press(&window, Key::End);
    assert_eq!(
        sel(&window),
        at("corran", "c-19"),
        "the planned beat is the thread's last place"
    );
    press(&window, Key::RightArrow);
    assert_eq!(sel(&window), at("corran", "c-19"), "the end of the thread");
    press(&window, Key::LeftArrow);
    assert_eq!(
        sel(&window),
        at("corran", "s-12"),
        "a shared scene is a place on the thread"
    );
    // A shared scene is on both threads: Down keeps it and changes thread.
    press(&window, Key::DownArrow);
    assert_eq!(sel(&window), at("mara", "s-12"));
    press(&window, Key::LeftArrow);
    assert_eq!(sel(&window), at("mara", "s-11"));
    press(&window, Key::LeftArrow);
    assert_eq!(sel(&window), at("mara", "m-5"));
    // Down again: the nearest place on the next thread.
    press(&window, Key::DownArrow);
    assert_eq!(sel(&window), at("clock", "k-3"));
    // A thread with nothing on it is selected by itself, and Left and Right stay on it.
    press(&window, Key::DownArrow);
    assert_eq!(sel(&window), at("idea", ""));
    press(&window, Key::RightArrow);
    assert_eq!(sel(&window), at("idea", ""));
    press(&window, Key::Return);
    assert_eq!(
        window.get_activated(),
        "idea",
        "Enter on a thread alone activates the thread"
    );
    // Up comes back near the column it left.
    press(&window, Key::UpArrow);
    assert_eq!(sel(&window), at("clock", "k-3"));
    press(&window, Key::End);
    press(&window, Key::Return);
    assert_eq!(window.get_activated(), "k-8");
    press(&window, Key::Menu);
    assert_eq!(window.get_context(), "k-8");
    // Tab leaves the map.
    assert!(window.get_map_focused());
    press(&window, Key::Tab);
    assert!(!window.get_map_focused(), "Tab is not kept by the map");
}

#[test]
fn the_map_tells_a_screen_reader_its_threads_and_what_is_selected() {
    use i_slint_backend_testing::AccessibleRole;
    let window = thread_map();
    // A list for each thread, named by the app's summary.
    for summary in [
        "Who sank the Corran, open",
        "Mara and Ilse, open",
        "The tide clock, overdue",
        "The bell rings, nothing on it yet",
    ] {
        assert!(
            ElementHandle::find_by_accessible_label(&window, summary)
                .any(|element| element.accessible_role() == Some(AccessibleRole::List)),
            "{summary}"
        );
    }
    // The places of a thread are its items, and a shared scene is an item of each thread it is on.
    let items = |label: &str| {
        ElementHandle::find_by_accessible_label(&window, label)
            .filter(|element| element.accessible_role() == Some(AccessibleRole::ListItem))
            .count()
    };
    assert_eq!(items("Chapter 4, the salvage ledger"), 1);
    assert_eq!(items("Chapter 12, shared scene: The Salt Office"), 2);
    // The map itself is one focus stop with the app's name for it.
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Story lines")
            .next()
            .is_some()
    );
    window.invoke_focus_map();
    settle();
    press(&window, Key::RightArrow);
    // What is selected is marked and announced.
    let selected =
        ElementHandle::find_by_accessible_label(&window, "Chapter 4, the salvage ledger")
            .filter(|element| element.accessible_item_selected() == Some(true))
            .count();
    assert_eq!(selected, 1);
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Chapter 4, the salvage ledger")
            .any(|element| element.accessible_live_region()
                == Some(i_slint_backend_testing::AccessibleLiveness::Polite)),
        "the selection is announced"
    );
    // A thread selected alone is announced by its summary.
    press(&window, Key::DownArrow);
    press(&window, Key::DownArrow);
    press(&window, Key::DownArrow);
    assert_eq!(window.get_selected_thread(), "idea");
    assert!(
        ElementHandle::find_by_accessible_label(&window, "The bell rings, nothing on it yet")
            .any(|element| element.accessible_live_region().is_some())
    );
}

#[test]
fn a_click_on_the_map_selects_what_is_there() {
    use slint::platform::PointerEventButton;
    let window = thread_map();
    let click = |x: f32, y: f32| {
        let position = slint::LogicalPosition::new(x, y);
        window
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        window.window().dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        window
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            });
        settle();
    };
    let centre = |label: &str| {
        let item = ElementHandle::find_by_accessible_label(&window, label)
            .find(|element| {
                element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
            })
            .expect(label);
        let (origin, size) = (item.absolute_position(), item.size());
        (origin.x + size.width / 2.0, origin.y + size.height / 2.0)
    };
    // On a beat.
    let (x, y) = centre("Chapter 5, the quarrel");
    click(x, y);
    assert_eq!(
        (
            window.get_selected_thread().as_str(),
            window.get_selected().as_str()
        ),
        ("mara", "m-5")
    );
    assert!(window.get_map_focused(), "and the map has the focus");
    // On the thread, away from any beat: the nearest place on it.
    let (near_x, _) = centre("Chapter 8, the clock is wound");
    let (_, clock_y) = centre("Chapter 3, the tide clock stops");
    click(near_x + 60.0, clock_y);
    assert_eq!(
        (
            window.get_selected_thread().as_str(),
            window.get_selected().as_str()
        ),
        ("clock", "k-8")
    );
    // Beside the line, or past its end, a click selects nothing new.
    click(near_x + 60.0, clock_y + 24.0);
    assert_eq!(window.get_selected(), "k-8");
    let (corran_x, corran_y) = centre("Chapter 7, the hull number");
    click(corran_x + 40.0, corran_y + 24.0);
    assert_eq!(window.get_selected(), "k-8", "between two lines");
    click(corran_x + 40.0, corran_y + 3.0);
    assert_eq!(
        (
            window.get_selected_thread().as_str(),
            window.get_selected().as_str()
        ),
        ("corran", "c-7"),
        "on the line"
    );
    // The two threads that share chapters 11 and 12 run together there; before that the
    // second is on its own lane, one lane below the first.
    let (_, mara_y) = centre("Chapter 5, the quarrel");
    let (_, corran_y) = centre("Chapter 4, the salvage ledger");
    assert!(
        (mara_y - corran_y - 70.0).abs() < 1.0,
        "a lane apart: {corran_y} and {mara_y}"
    );
}

#[test]
fn the_map_zooms_from_the_keyboard() {
    let window = thread_map();
    window.invoke_focus_map();
    settle();
    assert_eq!(window.get_zoom(), 1.0);
    chord(&window, &[Key::Control], "=");
    assert!((window.get_zoom() - 1.25).abs() < 0.001);
    chord(&window, &[Key::Control], "-");
    chord(&window, &[Key::Control], "-");
    assert!((window.get_zoom() - 0.8).abs() < 0.001);
    chord(&window, &[Key::Control], "0");
    assert_eq!(window.get_zoom(), 1.0);
    for _ in 0..12 {
        window.invoke_zoom_in();
    }
    assert_eq!(window.get_zoom(), 2.5, "it stops at two and a half times");
    // The selection still works at another size.
    press(&window, Key::RightArrow);
    assert_eq!(window.get_selected(), "c-4");
}

#[test]
fn something_is_placed_on_the_map_with_the_keyboard() {
    let window = thread_map();
    window.invoke_focus_map();
    settle();
    press(&window, Key::RightArrow);
    assert_eq!(window.get_selected(), "c-4");
    // Placing starts where the selection is: chapter 4 (column 3), the first thread.
    window.invoke_start_placing();
    settle();
    assert!(
        ElementHandle::find_by_accessible_label(
            &window,
            "The bell rings on its own, 4, Who sank the Corran, open"
        )
        .any(|element| element.accessible_live_region().is_some()),
        "what is being placed, and where, is announced"
    );
    // The arrow keys move where it would go, not the selection.
    press(&window, Key::RightArrow);
    press(&window, Key::RightArrow);
    press(&window, Key::DownArrow);
    assert_eq!(window.get_selected(), "c-4");
    assert!(
        ElementHandle::find_by_accessible_label(
            &window,
            "The bell rings on its own, 6, Mara and Ilse, open"
        )
        .next()
        .is_some()
    );
    press(&window, Key::Return);
    assert_eq!(window.get_placed(), "placed 5 1");
    assert!(!window.get_placing());
    // Under the last thread it becomes a thread of its own; Escape gives up.
    window.invoke_start_placing();
    settle();
    for _ in 0..6 {
        press(&window, Key::DownArrow);
    }
    assert!(
        ElementHandle::find_by_accessible_label(
            &window,
            "The bell rings on its own, 4, a thread of its own"
        )
        .next()
        .is_some()
    );
    press(&window, Key::Escape);
    assert_eq!(window.get_placed(), "cancelled");
    assert!(!window.get_placing());
    // The arrow keys are the selection's again.
    press(&window, Key::RightArrow);
    assert_eq!(window.get_selected(), "c-7");
}

#[test]
fn something_dragged_from_the_app_is_dropped_on_the_map() {
    use slint::platform::PointerEventButton;
    let window = thread_map();
    let centre = |label: &str| {
        let item = ElementHandle::find_by_accessible_label(&window, label)
            .find(|element| {
                element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
            })
            .expect(label);
        let (origin, size) = (item.absolute_position(), item.size());
        slint::LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0)
    };
    // Onto chapter 8 of the third thread, where a beat is.
    let target = centre("Chapter 8, the clock is wound");
    let start = slint::LogicalPosition::new(40.0, 15.0);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: start });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button: PointerEventButton::Left,
    });
    i_slint_backend_testing::mock_elapsed_time(20);
    // Past the threshold, still on the idea, a drag starts; then over the map.
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(start.x + 14.0, start.y + 6.0),
    });
    i_slint_backend_testing::mock_elapsed_time(20);
    assert!(window.get_dragging(), "a drag is under way");
    for step in 1..=10 {
        let position = slint::LogicalPosition::new(
            start.x + (target.x - start.x) * step as f32 / 10.0,
            start.y + (target.y - start.y) * step as f32 / 10.0,
        );
        window
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        i_slint_backend_testing::mock_elapsed_time(20);
    }
    assert!(window.get_dragging(), "a drag is under way");
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: target,
            button: PointerEventButton::Left,
        });
    i_slint_backend_testing::mock_elapsed_time(20);
    assert_eq!(
        window.get_placed(),
        "dropped idea-7 7 2",
        "the app is told what was dropped, the column and the thread"
    );
}

crate::thread_map!(GridTestWindow);

fn thread_grid() -> GridTestWindow {
    i_slint_backend_testing::init_no_event_loop();
    let window = GridTestWindow::new().unwrap();
    window.install_thread_map();
    window.show().unwrap();
    settle();
    window
}

#[test]
fn the_grid_is_walked_cell_by_cell() {
    let window = thread_grid();
    window.invoke_focus_grid();
    settle();
    let at = |window: &GridTestWindow| {
        (
            window.get_grid_row(),
            window.get_selected_thread().to_string(),
            window.get_selected().to_string(),
        )
    };
    let cell = |row: i32, thread: &str, id: &str| (row, thread.to_owned(), id.to_owned());
    // Coming in starts on the first row of the first thread: what is there is selected.
    assert_eq!(at(&window), cell(0, "corran", "c-1"));
    press(&window, Key::DownArrow);
    assert_eq!(
        at(&window),
        cell(1, "corran", ""),
        "an empty cell selects nothing, and is still a place to be"
    );
    press(&window, Key::RightArrow);
    assert_eq!(at(&window), cell(1, "mara", "m-2"));
    press(&window, Key::DownArrow);
    assert_eq!(
        at(&window),
        cell(2, "mara", "s-3"),
        "a shared scene is in each of its threads' cells"
    );
    press(&window, Key::LeftArrow);
    assert_eq!(at(&window), cell(2, "corran", "s-3"));
    press(&window, Key::DownArrow);
    assert_eq!(
        at(&window),
        cell(3, "corran", "c-4"),
        "a cell with two beats selects the first"
    );
    press(&window, Key::Return);
    assert_eq!(window.get_activated(), "c-4");
    press(&window, Key::End);
    assert_eq!(at(&window), cell(5, "corran", ""));
    press(&window, Key::RightArrow);
    press(&window, Key::RightArrow);
    press(&window, Key::RightArrow);
    assert_eq!(
        at(&window),
        cell(5, "clock", "k-6"),
        "the last thread is the end of the row"
    );
    press(&window, Key::Menu);
    assert_eq!(window.get_context(), "k-6");
    press(&window, Key::Home);
    assert_eq!(at(&window), cell(0, "clock", ""));
    // Tab leaves the grid.
    assert!(window.get_grid_focused());
    press(&window, Key::Tab);
    assert!(!window.get_grid_focused());
}

#[test]
fn the_grid_says_the_row_the_thread_and_what_is_there() {
    use i_slint_backend_testing::AccessibleRole;
    let window = thread_grid();
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Story lines as a grid")
            .any(|element| element.accessible_role() == Some(AccessibleRole::Table))
    );
    // A cell with something in it is an item named by its row, its thread and the app's words.
    let named = |label: &str| {
        ElementHandle::find_by_accessible_label(&window, label)
            .filter(|element| element.accessible_role() == Some(AccessibleRole::ListItem))
            .count()
    };
    assert_eq!(named("2, Mara and Ilse. Chapter 2, Mara meets Ilse"), 1);
    assert_eq!(
        named("4, Who sank the Corran. Chapter 4, the salvage ledger. Chapter 4, a second ledger"),
        1,
        "two beats in one cell are both said"
    );
    assert_eq!(
        named("3, Mara and Ilse. Chapter 3, shared scene: the harbour office"),
        1
    );
    // Moving is announced: an empty cell by its row and thread alone.
    window.invoke_focus_grid();
    settle();
    let announced = |label: &str| {
        ElementHandle::find_by_accessible_label(&window, label)
            .any(|element| element.accessible_live_region().is_some())
    };
    assert!(announced(
        "1, Who sank the Corran. Chapter 1, the Corran is lost"
    ));
    press(&window, Key::DownArrow);
    assert!(announced("2, Who sank the Corran"));
    // The cell shows the short text, or the label where there is none.
    assert!(
        ElementHandle::find_by_element_type_name(&window, "Text")
            .any(|element| element.accessible_label().is_none()
                && element.absolute_position().x > 0.0)
    );
}

#[test]
fn the_grid_follows_a_selection_made_elsewhere_and_a_click() {
    use slint::platform::PointerEventButton;
    let window = thread_grid();
    // Selected from outside (the map, say): the grid goes to that cell.
    window.set_selected("k-6".into());
    settle();
    assert_eq!(
        (window.get_grid_row(), window.get_selected_thread().as_str()),
        (5, "clock")
    );
    window.set_selected("s-3".into());
    settle();
    assert_eq!(
        (window.get_grid_row(), window.get_selected_thread().as_str()),
        (2, "corran"),
        "a shared scene: the first of its threads"
    );
    // A click on a cell selects it.
    let cell = ElementHandle::find_by_accessible_label(
        &window,
        "2, Mara and Ilse. Chapter 2, Mara meets Ilse",
    )
    .next()
    .expect("the cell");
    let (origin, size) = (cell.absolute_position(), cell.size());
    let position =
        slint::LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    settle();
    assert_eq!(
        (
            window.get_grid_row(),
            window.get_selected_thread().as_str(),
            window.get_selected().as_str()
        ),
        (1, "mara", "m-2")
    );
    assert!(window.get_grid_focused());
    // Offstage spans appear in ThreadGrid accessibility labels AND live announcement on navigation.
    assert!(
        ElementHandle::find_by_accessible_label(&window, "1, The tide clock. offstage")
            .next()
            .is_some(),
        "offstage span cell exposes offstage label"
    );
    window.invoke_focus_grid();
    settle();
    // From (row 1, thread 1), Home -> row 0, Right -> thread 2 (The tide clock, offstage at ch 1).
    press(&window, Key::Home);
    press(&window, Key::RightArrow);
    assert!(
        ElementHandle::find_by_accessible_label(&window, "1, The tide clock. offstage")
            .any(|el| el.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text)),
        "live announcement includes offstage status when navigating into an offstage cell"
    );
}

#[test]
fn a_field_in_a_repeater_inside_a_modal_takes_the_focus_as_it_is_created() {
    // Housecat's action form: inline content, fields in a `for` over a model set just
    // before the modal opens, the first field focusing itself in `init` (fixed by jethac/slint#85).
    let window = shell();
    for variant in [0, 1, 2] {
        window.set_form_variant(variant);
        for (round, text) in ["draft", "again"].into_iter().enumerate() {
            let fields: Vec<slint::SharedString> =
                vec![format!("Path {round}").into(), "Note".into()];
            window.set_form_fields(slint::ModelRc::new(slint::VecModel::from(fields)));
            window.set_fields_form_open(true);
            settle();
            type_text(&window, text);
            let field = ElementHandle::find_by_accessible_label(&window, &format!("Path {round}"))
                .find(|element| {
                    element.accessible_role()
                        == Some(i_slint_backend_testing::AccessibleRole::TextInput)
                })
                .expect("the first field's input");
            assert_eq!(
                field.accessible_value().as_deref(),
                Some(text),
                "variant {variant} round {round}: first field took focus on open"
            );
            window.set_fields_form_open(false);
            settle();
        }
    }
}

crate::shell_window!(DesignSystemTestWindow);

fn ds_window() -> DesignSystemTestWindow {
    i_slint_backend_testing::init_no_event_loop();
    let window = DesignSystemTestWindow::new().unwrap();
    window.install_runtime();
    window.show().unwrap();
    settle();
    window
}

#[test]
fn design_system_navigation_chips_collapsible_and_path_field() {
    let window = ds_window();
    // NavBar in ShellHeader switches active-nav on activation.
    assert_eq!(window.get_current_nav(), "desk");
    ElementHandle::find_by_accessible_label(&window, "Story Lines, 2")
        .next()
        .expect("Story Lines nav tab")
        .invoke_accessible_default_action();
    settle();
    assert_eq!(window.get_current_nav(), "lines");

    // SegmentedControl switches mode.
    ElementHandle::find_by_accessible_label(&window, "Grid")
        .next()
        .expect("Grid segment")
        .invoke_accessible_default_action();
    settle();
    assert_eq!(window.get_seg_value(), "grid");

    // Chip toggles and removable chip fires removed().
    assert!(!window.get_chip_selected());
    ElementHandle::find_by_accessible_label(&window, "Foreshadow")
        .next()
        .expect("Foreshadow chip")
        .invoke_accessible_default_action();
    settle();
    assert!(window.get_chip_selected());

    ElementHandle::find_by_accessible_label(&window, "Remove Mara")
        .next()
        .expect("Remove Mara button")
        .invoke_accessible_default_action();
    settle();
    assert_eq!(window.get_chip_removed_count(), 1);

    // CollapsibleSection toggles expanded state.
    assert!(!window.get_section_expanded());
    let header = ElementHandle::find_by_accessible_label(&window, "Later (2)")
        .next()
        .expect("Later collapsible header");
    header.invoke_accessible_default_action();
    settle();
    assert!(window.get_section_expanded());

    // PathField Browse button fires callback.
    ElementHandle::find_by_accessible_label(&window, "Browse…")
        .next()
        .expect("Browse button")
        .invoke_accessible_default_action();
    settle();
    assert_eq!(window.get_browse_count(), 1);

    // InlineDiff exposes individual removed/added spans to screen readers.
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Removed: old")
            .next()
            .is_some(),
        "InlineDiff exposes removed span text and kind"
    );
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Added: new")
            .next()
            .is_some(),
        "InlineDiff exposes added span text and kind"
    );

    // NavBar consecutive Right Arrow presses advance focus & active tab past the first hop.
    let desk_tab = ElementHandle::find_by_accessible_label(&window, "Desk")
        .next()
        .expect("Desk tab");
    let (origin, size) = (desk_tab.absolute_position(), desk_tab.size());
    let click_pos =
        slint::LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0);
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: click_pos,
    });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position: click_pos,
        button: slint::platform::PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: click_pos,
            button: slint::platform::PointerEventButton::Left,
        });
    settle();
    assert_eq!(window.get_current_nav(), "desk");
    press(&window, Key::RightArrow);
    assert_eq!(window.get_current_nav(), "lines");
    press(&window, Key::RightArrow);
    assert_eq!(window.get_current_nav(), "canon");
    // Enter activates the newly focused tab rather than reverting to Desk.
    press(&window, Key::Return);
    assert_eq!(window.get_current_nav(), "canon");

    // SegmentedControl consecutive Right Arrow presses move focus & wrap cleanly.
    let map_seg = ElementHandle::find_by_accessible_label(&window, "Map")
        .next()
        .expect("Map segment");
    let (m_orig, m_size) = (map_seg.absolute_position(), map_seg.size());
    let m_pos = slint::LogicalPosition::new(
        m_orig.x + m_size.width / 2.0,
        m_orig.y + m_size.height / 2.0,
    );
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: m_pos });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position: m_pos,
        button: slint::platform::PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: m_pos,
            button: slint::platform::PointerEventButton::Left,
        });
    settle();
    assert_eq!(window.get_seg_value(), "map");
    press(&window, Key::RightArrow);
    assert_eq!(window.get_seg_value(), "grid");
    press(&window, Key::Return);
    assert_eq!(window.get_seg_value(), "grid");
    press(&window, Key::RightArrow);
    assert_eq!(window.get_seg_value(), "map");
}

#[test]
fn key_list_keyboard_navigation_activation_and_delete() {
    let window = ds_window();
    window.invoke_focus_list();
    settle();
    assert_eq!(window.get_list_selected(), "a");
    press(&window, Key::DownArrow);
    assert_eq!(window.get_list_selected(), "b");
    press(&window, Key::Return);
    assert_eq!(window.get_list_activated(), "b");
    press(&window, Key::End);
    assert_eq!(window.get_list_selected(), "c");
    press(&window, Key::Delete);
    assert_eq!(window.get_list_deleted(), "c");
    press(&window, Key::Home);
    assert_eq!(window.get_list_selected(), "a");
}

#[test]
fn position_scrubber_and_popover_keyboard_behaviour() {
    let window = ds_window();
    // Click on slider track right side via PositionScrubber keyboard navigation.
    let slider = ElementHandle::find_by_accessible_label(&window, "Reader timeline")
        .next()
        .expect("Reader timeline slider");
    let (origin, size) = (slider.absolute_position(), slider.size());
    let right_end =
        slint::LogicalPosition::new(origin.x + size.width - 10.0, origin.y + size.height / 2.0);
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: right_end,
    });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position: right_end,
        button: slint::platform::PointerEventButton::Left,
    });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: right_end,
            button: slint::platform::PointerEventButton::Left,
        });
    settle();
    assert_eq!(window.get_scrub_index(), 3);
    press(&window, Key::LeftArrow);
    assert_eq!(window.get_scrub_index(), 2);
    press(&window, Key::Home);
    assert_eq!(window.get_scrub_index(), 0);

    // Popover opens and closes cleanly on Escape.
    window.set_popover_open(true);
    settle();
    assert!(window.get_popover_open());
    press(&window, Key::Escape);
    assert!(!window.get_popover_open());
}

#[test]
fn workspace_shell_resize_constraints_and_center_only_growth() {
    i_slint_backend_testing::init_no_event_loop();
    let window = ResizeShellWindow::new().unwrap();
    let inner = i_slint_core::window::WindowInner::from_pub(window.window());

    // Verify WorkspaceShell + SplitHandle + hidden SegmentedControl never cap max_size
    // and never bloat min_size beyond the window's declared min-width / min-height.
    let component = inner.component();
    let comp_ref = i_slint_core::item_tree::ItemTreeRc::borrow_pin(&component);
    let h = comp_ref
        .as_ref()
        .layout_info(i_slint_core::layout::Orientation::Horizontal);
    let v = comp_ref
        .as_ref()
        .layout_info(i_slint_core::layout::Orientation::Vertical);
    let (min_size, max_size) = i_slint_core::layout::min_max_size_for_layout_constraints(h, v);
    assert_eq!(
        max_size, None,
        "WorkspaceShell must remain unbounded (got max={max_size:?}, h={h:?}, v={v:?})"
    );
    let min_size = min_size.expect("min size declared");
    assert!(
        (min_size.width - 720.0).abs() <= 1.0 && (min_size.height - 480.0).abs() <= 1.0,
        "expected min size ~720x480, got {min_size:?}"
    );
    assert!(
        (h.preferred_bounded() - 1440.0).abs() <= 1.0
            && (v.preferred_bounded() - 900.0).abs() <= 1.0,
        "expected preferred size ~1440x900, got {}x{}",
        h.preferred_bounded(),
        v.preferred_bounded()
    );

    // Resize across narrow -> standard -> wide: left & right panes stay locked, ONLY center grows.
    window.show().unwrap();
    for width in [1024.0_f32, 1440.0, 2200.0] {
        window
            .window()
            .set_size(slint::LogicalSize::new(width, 900.0));
        settle();
        let left = window.get_measured_left();
        let center = window.get_measured_center();
        let right = window.get_measured_right();
        assert!(
            (left - 232.0).abs() <= 1.0,
            "left pane must stay 232px at width={width}, got {left}"
        );
        assert!(
            (right - 288.0).abs() <= 1.0,
            "right pane must stay 288px at width={width}, got {right}"
        );
        let expected_center = width - 232.0 - 288.0 - 10.0;
        assert!(
            (center - expected_center).abs() <= 2.0,
            "center pane should be ~{expected_center}px at width={width}, got {center}"
        );
    }
}
