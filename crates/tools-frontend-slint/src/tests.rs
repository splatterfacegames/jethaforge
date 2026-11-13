//! Behaviour tests against the library compiled into `ui/tests/test-window.slint`,
//! driven through Slint's testing backend and accessibility actions.

use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;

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

fn press(window: &TestWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    window.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    window.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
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
