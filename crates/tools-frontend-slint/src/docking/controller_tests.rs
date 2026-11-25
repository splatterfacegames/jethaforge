//! Tests of [`super::DockController`], after DockWorkspace.test.tsx.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use super::*;
use crate::docking::model::{NamedSlotWidths, create_named_slot_layout};
use crate::preferences::MemoryPreferenceStore;

#[derive(Clone, Default)]
struct Recorder {
    view: Rc<RefCell<DockView>>,
    detached: Rc<RefCell<Vec<String>>>,
    overlay: Rc<Cell<bool>>,
    layouts: Rc<Cell<u32>>,
}

impl DockSink for Recorder {
    fn publish(&self, view: &DockView) {
        *self.view.borrow_mut() = view.clone();
    }
    fn detach(&self, panel_id: &str, _window_position: (f64, f64)) -> Option<Result<(), String>> {
        self.detached.borrow_mut().push(panel_id.to_owned());
        Some(Ok(()))
    }
    fn overlay_open(&self) -> bool {
        self.overlay.get()
    }
    fn layout_changed(&self, _layout: &DockLayout) {
        self.layouts.set(self.layouts.get() + 1);
    }
}

fn panels() -> Vec<DockPanelSpec> {
    vec![
        DockPanelSpec::new("library", "Library").min_size(Some(176.0), None),
        DockPanelSpec::new("view-3d", "3D view")
            .viewport()
            .min_size(Some(240.0), Some(180.0)),
        DockPanelSpec::new("objects", "Objects"),
        DockPanelSpec::new("inspector", "Inspector"),
    ]
}

fn controller(registration: Option<DockingRegistration>) -> (DockController, Recorder) {
    thread_local!(static PLATFORM: () = i_slint_backend_testing::init_no_event_loop());
    PLATFORM.with(|_| ());
    let recorder = Recorder::default();
    let controller = DockController::new(
        panels(),
        create_named_slot_layout(NamedSlotWidths::default()),
        registration,
        recorder.clone(),
    );
    controller.handle(DockEvent::Resized {
        width: 1200.0,
        height: 700.0,
        window_x: 0.0,
        window_y: 70.0,
        window_width: 1200.0,
        window_height: 800.0,
    });
    (controller, recorder)
}

fn panel(recorder: &Recorder, id: &str) -> PanelView {
    recorder
        .view
        .borrow()
        .panels
        .iter()
        .find(|panel| panel.id == id)
        .cloned()
        .unwrap()
}

fn center(rect: DockRect) -> (f64, f64) {
    (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

#[test]
fn the_default_layout_places_every_registered_panel() {
    let (_, recorder) = controller(None);
    let view = recorder.view.borrow().clone();
    assert!(
        view.panels
            .iter()
            .all(|panel| panel.visible && panel.rect.width > 0.0)
    );
    assert_eq!(view.separators.len(), 3);
    assert_eq!(
        view.hint,
        "Drag tabs to dock · Space: maximize · Hold Space: menus"
    );
    let library = panel(&recorder, "library");
    assert_eq!(
        library.tabs,
        vec![TabView {
            id: "library".into(),
            title: "Library".into(),
            active: true
        }]
    );
}

#[test]
fn dragging_a_panel_onto_the_middle_of_another_adds_it_as_a_tab() {
    let (controller, recorder) = controller(None);
    let start = center(panel(&recorder, "objects").rect);
    let target = center(panel(&recorder, "library").rect);
    controller.handle(DockEvent::HeaderPressed {
        panel_id: "objects".into(),
        x: start.0,
        y: start.1,
    });
    controller.handle(DockEvent::PointerMoved {
        x: target.0,
        y: target.1,
    });
    assert_eq!(
        recorder.view.borrow().drop.as_ref().unwrap().label,
        "Add as tab"
    );
    controller.handle(DockEvent::PointerReleased {
        x: target.0,
        y: target.1,
    });
    let library = panel(&recorder, "library");
    assert_eq!(
        library
            .tabs
            .iter()
            .map(|tab| tab.id.as_str())
            .collect::<Vec<_>>(),
        ["library", "objects"]
    );
    assert!(panel(&recorder, "objects").visible);
    assert!(!panel(&recorder, "library").visible);
    assert_eq!(recorder.view.borrow().notice, "Objects docked.");
    assert!(recorder.view.borrow().drop.is_none());
    controller.handle(DockEvent::TabClicked("library".into()));
    assert!(panel(&recorder, "library").visible);
}

#[test]
fn dragging_near_an_edge_docks_beside_the_target() {
    let (controller, recorder) = controller(None);
    let start = center(panel(&recorder, "inspector").rect);
    let library = panel(&recorder, "library").rect;
    let target = (
        library.x + library.width - 4.0,
        library.y + library.height / 2.0,
    );
    controller.handle(DockEvent::HeaderPressed {
        panel_id: "inspector".into(),
        x: start.0,
        y: start.1,
    });
    controller.handle(DockEvent::PointerMoved {
        x: target.0,
        y: target.1,
    });
    assert_eq!(
        recorder.view.borrow().drop.as_ref().unwrap().placement,
        "right"
    );
    controller.handle(DockEvent::PointerReleased {
        x: target.0,
        y: target.1,
    });
    let (library, inspector) = (
        panel(&recorder, "library").rect,
        panel(&recorder, "inspector").rect,
    );
    assert!(inspector.x > library.x);
    assert!((inspector.y - library.y).abs() < 1.0);
}

#[test]
fn small_pointer_moves_do_not_start_a_drag() {
    let (controller, recorder) = controller(None);
    let before = controller.layout();
    controller.handle(DockEvent::HeaderPressed {
        panel_id: "objects".into(),
        x: 10.0,
        y: 10.0,
    });
    controller.handle(DockEvent::PointerMoved { x: 12.0, y: 12.0 });
    controller.handle(DockEvent::PointerReleased { x: 12.0, y: 12.0 });
    assert!(recorder.view.borrow().drop.is_none());
    assert_eq!(controller.layout(), before);
}

#[test]
fn the_move_dialog_floats_and_swaps_panels() {
    let (controller, recorder) = controller(None);
    controller.handle(DockEvent::OpenMove("objects".into()));
    assert_eq!(
        recorder.view.borrow().moving,
        Some(("objects".into(), "Objects".into()))
    );
    assert_eq!(recorder.view.borrow().move_target, "library");
    controller.handle(DockEvent::MoveTo(DockPlacement::Float));
    let objects = panel(&recorder, "objects");
    assert!(objects.floating);
    assert_eq!(objects.rect, DockRect::new(60.0, 60.0, 420.0, 300.0));
    assert!(objects.z >= 10.0);
    controller.handle(DockEvent::OpenMove("library".into()));
    controller.handle(DockEvent::MoveTargetChosen("inspector".into()));
    let (library, inspector) = (
        panel(&recorder, "library").rect,
        panel(&recorder, "inspector").rect,
    );
    controller.handle(DockEvent::SwapWithTarget);
    assert_eq!(panel(&recorder, "library").rect, inspector);
    assert_eq!(panel(&recorder, "inspector").rect, library);
}

#[test]
fn separators_resize_by_drag_and_keyboard() {
    let (controller, recorder) = controller(None);
    let separator = recorder
        .view
        .borrow()
        .separators
        .iter()
        .find(|separator| separator.id == "library-split")
        .cloned()
        .unwrap();
    assert_eq!(separator.label, "Resize library");
    let width = panel(&recorder, "library").rect.width;
    let (x, y) = center(separator.rect);
    controller.handle(DockEvent::SeparatorPressed {
        id: separator.id.clone(),
        x,
        y,
    });
    controller.handle(DockEvent::PointerMoved { x: x + 40.0, y });
    controller.handle(DockEvent::PointerReleased { x: x + 40.0, y });
    let wider = panel(&recorder, "library").rect.width;
    assert!(wider > width + 30.0, "{wider} vs {width}");
    controller.handle(DockEvent::SeparatorKey {
        id: separator.id.clone(),
        key: SeparatorKey::Home,
    });
    let value = recorder
        .view
        .borrow()
        .separators
        .iter()
        .find(|separator| separator.id == "library-split")
        .unwrap()
        .value;
    assert_eq!(value, 176.0);
}

#[test]
fn tapping_space_over_a_viewport_maximises_and_holding_opens_the_hotbox() {
    let (controller, recorder) = controller(None);
    // Space does nothing until the pointer is over a viewport.
    controller.handle(DockEvent::SpacePressed);
    controller.handle(DockEvent::SpaceReleased);
    assert!(controller.maximized().is_none());
    controller.handle(DockEvent::PanelHovered {
        panel_id: "view-3d".into(),
        x: 500.0,
        y: 300.0,
    });
    controller.handle(DockEvent::SpacePressed);
    controller.handle(DockEvent::SpaceReleased);
    assert_eq!(controller.maximized().as_deref(), Some("view-3d"));
    let view3d = panel(&recorder, "view-3d");
    assert!(view3d.maximized && view3d.visible);
    assert_eq!(view3d.rect, DockRect::new(0.0, 0.0, 1200.0, 700.0));
    assert!(!panel(&recorder, "library").visible);
    assert!(recorder.view.borrow().separators.is_empty());
    // Hold: the hotbox opens after the delay and releasing does not toggle.
    controller.handle(DockEvent::SpacePressed);
    i_slint_backend_testing::mock_elapsed_time(300);
    assert!(controller.hotbox_open());
    assert_eq!(recorder.view.borrow().hotbox, Some((350.0, 255.0)));
    controller.handle(DockEvent::SpaceReleased);
    assert!(!controller.hotbox_open());
    assert_eq!(controller.maximized().as_deref(), Some("view-3d"));
    // A tap restores.
    controller.handle(DockEvent::SpacePressed);
    controller.handle(DockEvent::SpaceReleased);
    assert!(controller.maximized().is_none());
}

#[test]
fn space_does_nothing_while_an_overlay_is_open() {
    let (controller, recorder) = controller(None);
    recorder.overlay.set(true);
    controller.handle(DockEvent::PanelHovered {
        panel_id: "view-3d".into(),
        x: 10.0,
        y: 10.0,
    });
    controller.handle(DockEvent::SpacePressed);
    controller.handle(DockEvent::SpaceReleased);
    assert!(controller.maximized().is_none());
}

#[test]
fn named_layouts_save_select_rename_delete_and_persist() {
    let store = Arc::new(MemoryPreferenceStore::new());
    let mut registration = DockingRegistration::new("atelier");
    registration.preference_store = Some(store);
    let (controller, recorder) = controller(Some(registration.clone()));
    assert!(recorder.view.borrow().persistent);
    controller.handle(DockEvent::LayoutNameEdited("   ".into()));
    controller.handle(DockEvent::SaveLayout);
    assert_eq!(
        recorder.view.borrow().error,
        "Enter a layout name between 1 and 80 characters."
    );
    controller.handle(DockEvent::DismissError);
    controller.handle(DockEvent::LayoutNameEdited("Editing".into()));
    controller.handle(DockEvent::SaveLayout);
    assert_eq!(recorder.view.borrow().selected_layout, "Editing");
    assert_eq!(recorder.view.borrow().notice, "Saved layout Editing.");
    // Change the layout, then bring the saved one back.
    controller.handle(DockEvent::OpenMove("objects".into()));
    controller.handle(DockEvent::MoveTo(DockPlacement::Float));
    controller.handle(DockEvent::SelectLayout("Editing".into()));
    assert!(!panel(&recorder, "objects").floating);
    controller.handle(DockEvent::LayoutNameEdited("Review".into()));
    controller.handle(DockEvent::RenameLayout);
    assert_eq!(recorder.view.borrow().layout_names, ["Review"]);
    // A new controller on the same store loads the library and hint state.
    controller.handle(DockEvent::DismissHints);
    let (reloaded, reloaded_view) = super::tests::controller(Some(registration));
    assert_eq!(
        reloaded.library().layouts.keys().collect::<Vec<_>>(),
        ["Review"]
    );
    assert_eq!(reloaded_view.view.borrow().hint, "");
    assert!(!reloaded_view.view.borrow().dismissed_hint.is_empty());
    reloaded.handle(DockEvent::SelectLayout("Review".into()));
    reloaded.handle(DockEvent::DeleteLayout);
    assert!(reloaded.library().layouts.is_empty());
}

#[test]
fn failed_panels_are_isolated_until_retried() {
    let (controller, recorder) = controller(None);
    let value = controller.guard("objects", || -> u32 { panic!("bad data") });
    assert_eq!(value, None);
    assert!(panel(&recorder, "objects").failed);
    assert!(!panel(&recorder, "library").failed);
    controller.handle(DockEvent::RetryPanel("objects".into()));
    assert!(!panel(&recorder, "objects").failed);
    assert_eq!(controller.guard("objects", || 7), Some(7));
}

#[test]
fn ownership_hides_panels_other_windows_own() {
    let (controller, recorder) = controller(None);
    controller.set_owned_panels(Some(vec!["library".into(), "objects".into()]));
    assert!(!panel(&recorder, "view-3d").visible);
    assert!(panel(&recorder, "library").visible && panel(&recorder, "objects").visible);
    assert_eq!(
        controller.activate("view-3d"),
        Err("Panel is not owned by this workspace.".into())
    );
    assert_eq!(
        controller.activate("nope"),
        Err("Panel is not registered.".into())
    );
    controller.set_owned_panels(None);
    assert!(panel(&recorder, "view-3d").visible);
}

#[test]
fn dropping_outside_the_window_detaches_when_the_host_supports_it() {
    let (controller, recorder) = controller(None);
    controller.set_detach_supported(true);
    let start = center(panel(&recorder, "objects").rect);
    controller.handle(DockEvent::HeaderPressed {
        panel_id: "objects".into(),
        x: start.0,
        y: start.1,
    });
    controller.handle(DockEvent::PointerMoved {
        x: 1300.0,
        y: 200.0,
    });
    controller.handle(DockEvent::PointerReleased {
        x: 1300.0,
        y: 200.0,
    });
    assert_eq!(*recorder.detached.borrow(), ["objects"]);
    assert!(!panel(&recorder, "objects").visible);
    assert_eq!(
        recorder.view.borrow().notice,
        "Objects moved to a new window."
    );
}

#[test]
fn events_decode_from_the_slint_callback() {
    assert_eq!(
        DockEvent::from_parts("move-to", "left", 0.0, 0.0),
        Some(DockEvent::MoveTo(DockPlacement::Left))
    );
    assert_eq!(
        DockEvent::from_parts("tab-key", "a", -2.0, 0.0),
        Some(DockEvent::TabKey {
            panel_id: "a".into(),
            key: TabKey::First
        })
    );
    assert_eq!(
        DockEvent::from_parts("separator-key", "s", 1.0, 0.0),
        Some(DockEvent::SeparatorKey {
            id: "s".into(),
            key: SeparatorKey::Increase
        })
    );
    assert_eq!(DockEvent::from_parts("nonsense", "", 0.0, 0.0), None);
}

#[test]
fn ownership_changes_report_the_visible_layout() {
    let (controller, recorder) = controller(None);
    let before = recorder.layouts.get();
    controller.set_owned_panels(Some(vec!["library".into()]));
    assert_eq!(recorder.layouts.get(), before + 1);
}

#[test]
fn layout_names_are_limited_in_utf16_units() {
    let (controller, recorder) = controller(None);
    controller.handle(DockEvent::LayoutNameEdited("😀".repeat(41)));
    controller.handle(DockEvent::SaveLayout);
    assert_eq!(
        recorder.view.borrow().error,
        "Enter a layout name between 1 and 80 characters."
    );
    assert!(controller.library().layouts.is_empty());
}

#[test]
fn presets_reseat_the_layout_and_keep_every_panel() {
    let (controller, recorder) = controller(None);
    // A preset naming only two panels: the others are added back as tabs.
    let preset = DockLayout::new(
        Some(crate::docking::model::DockNode::Tabs(
            crate::docking::model::DockTabs::with_id(
                "preset",
                vec!["view-3d".into(), "objects".into()],
            ),
        )),
        Vec::new(),
    );
    controller.apply_layout(&preset);
    let ids: Vec<String> = recorder
        .view
        .borrow()
        .panels
        .iter()
        .map(|panel| panel.id.clone())
        .collect();
    assert_eq!(ids.len(), 4);
    let tabs = &panel(&recorder, "view-3d").tabs;
    assert!(
        tabs.iter().any(|tab| tab.id == "library") && tabs.iter().any(|tab| tab.id == "inspector"),
        "{tabs:?}"
    );
    assert_eq!(controller.surface_size().width, 1200.0);
}
