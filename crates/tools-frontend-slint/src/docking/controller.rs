//! The docking workspace's behaviour, after `DockWorkspace.tsx` and
//! `useSpaceHotbox.ts`: dragging panels and tabs to dock, tab or float them,
//! split and floating-window resizing, the move dialog, named layouts and
//! their persistence, tap-Space maximise and hold-Space hotbox, panel error
//! isolation and panel ownership for multi-window hosts.
//!
//! The [`DockController`] owns the state and publishes a [`DockView`] that the
//! Slint `DockWorkspace` and `DockSlot` components draw. Pointer coordinates
//! are in the dock surface's space unless named `window_*`.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::{Rc, Weak};
use std::time::Duration;

use slint::{Timer, TimerMode};

use super::model::{
    Axis, DockGeometry, DockLayout, DockPlacement, DockRect, DockSeparator, DockSize, PanelMinimum,
    activate_panel, clamp_rect, compute_geometry, move_panel, normalize_layout, resize_split,
    swap_panels, update_float,
};
use super::persistence::{
    DockLayoutLibrary, DockingRegistration, load_layout_library, save_layout_library,
};

/// A panel the workspace can show. Its content is declared in Slint as a
/// `DockSlot { panel-id: ... }`.
#[derive(Clone, Debug, PartialEq)]
pub struct DockPanelSpec {
    pub id: String,
    pub title: String,
    /// Viewports get no content padding, a maximise button and the Space keys.
    pub viewport: bool,
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
}

impl DockPanelSpec {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            viewport: false,
            min_width: None,
            min_height: None,
        }
    }
    pub fn viewport(mut self) -> Self {
        self.viewport = true;
        self
    }
    pub fn min_size(mut self, width: Option<f64>, height: Option<f64>) -> Self {
        self.min_width = width;
        self.min_height = height;
        self
    }
}

/// How long Space must be held before the hotbox opens (`hotboxDelayMs`).
pub const DEFAULT_HOTBOX_DELAY: Duration = Duration::from_millis(250);

/// A tab of a panel's group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabView {
    pub id: String,
    pub title: String,
    pub active: bool,
}

/// Where one panel's `DockSlot` draws itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelView {
    pub id: String,
    pub title: String,
    pub viewport: bool,
    pub rect: DockRect,
    /// Shown: owned, the active tab of its group, and not hidden by a maximised panel.
    pub visible: bool,
    pub floating: bool,
    pub maximized: bool,
    pub z: f32,
    pub group_id: String,
    /// The tabs of the panel's group, in order.
    pub tabs: Vec<TabView>,
    /// Content failed; the slot shows "Panel unavailable" and a retry button.
    pub failed: bool,
    pub moving: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeparatorView {
    pub id: String,
    /// A horizontal split (side by side): the separator is a vertical bar.
    pub horizontal: bool,
    pub rect: DockRect,
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropView {
    pub rect: DockRect,
    /// `left`, `right`, `top`, `bottom`, `center` or `float`.
    pub placement: String,
    pub label: String,
}

/// Everything the Slint dock components draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockView {
    pub panels: Vec<PanelView>,
    pub separators: Vec<SeparatorView>,
    pub drop: Option<DropView>,
    /// Size of the scrollable canvas.
    pub canvas: DockSize,
    pub maximized: bool,
    pub layouts_open: bool,
    pub selected_layout: String,
    pub layout_names: Vec<String>,
    pub layout_name: String,
    pub persistent: bool,
    /// The onboarding hint, when shown in the layout bar.
    pub hint: String,
    /// The hint text for the layouts panel once dismissed.
    pub dismissed_hint: String,
    pub error: String,
    /// Announced to assistive technology.
    pub notice: String,
    /// Shown while a detach is in flight.
    pub detaching: String,
    /// The move dialog: panel id and title, the candidate targets and the chosen one.
    pub moving: Option<(String, String)>,
    pub move_targets: Vec<(String, String)>,
    pub move_target: String,
    pub can_detach: bool,
    /// The hold-Space hotbox, at a surface position.
    pub hotbox: Option<(f64, f64)>,
}

/// Input from the Slint dock components.
#[derive(Clone, Debug, PartialEq)]
pub enum DockEvent {
    /// The surface's size, its position in the window and the window's size.
    Resized {
        width: f64,
        height: f64,
        window_x: f64,
        window_y: f64,
        window_width: f64,
        window_height: f64,
    },
    HeaderPressed {
        panel_id: String,
        x: f64,
        y: f64,
    },
    PointerMoved {
        x: f64,
        y: f64,
    },
    PointerReleased {
        x: f64,
        y: f64,
    },
    PointerCancelled,
    /// The pointer is over a panel (sets the Space keys' target and the hotbox position).
    PanelHovered {
        panel_id: String,
        x: f64,
        y: f64,
    },
    PanelFocused(String),
    PointerLeft,
    TabClicked(String),
    /// ArrowLeft/ArrowRight/Home/End on a tab.
    TabKey {
        panel_id: String,
        key: TabKey,
    },
    SeparatorPressed {
        id: String,
        x: f64,
        y: f64,
    },
    /// Arrow keys (+1/-1) or Home/End on a separator.
    SeparatorKey {
        id: String,
        key: SeparatorKey,
    },
    FloatResizePressed {
        panel_id: String,
        x: f64,
        y: f64,
    },
    FloatResizeKey {
        panel_id: String,
        dx: f64,
        dy: f64,
    },
    ToggleMaximize(String),
    /// "Restore layout": leaves the maximised view.
    Restore,
    OpenMove(String),
    MoveTargetChosen(String),
    MoveTo(DockPlacement),
    SwapWithTarget,
    DetachMoving,
    CancelMove,
    ToggleLayouts,
    LayoutNameEdited(String),
    SelectLayout(String),
    SaveLayout,
    RenameLayout,
    DeleteLayout,
    ResetLayout,
    DismissHints,
    DismissError,
    RetryPanel(String),
    SpacePressed,
    SpaceReleased,
    Escape,
}

impl DockEvent {
    /// Decodes `ShellDock.event(kind, id, x, y)`.
    pub fn from_parts(kind: &str, id: &str, x: f64, y: f64) -> Option<Self> {
        let id = id.to_owned();
        Some(match kind {
            "header-pressed" => Self::HeaderPressed { panel_id: id, x, y },
            "pointer-moved" => Self::PointerMoved { x, y },
            "pointer-released" => Self::PointerReleased { x, y },
            "pointer-cancelled" => Self::PointerCancelled,
            "panel-hovered" => Self::PanelHovered { panel_id: id, x, y },
            "panel-focused" => Self::PanelFocused(id),
            "pointer-left" => Self::PointerLeft,
            "tab-clicked" => Self::TabClicked(id),
            "tab-key" => Self::TabKey {
                panel_id: id,
                key: match x as i32 {
                    -2 => TabKey::First,
                    2 => TabKey::Last,
                    value if value < 0 => TabKey::Previous,
                    _ => TabKey::Next,
                },
            },
            "separator-pressed" => Self::SeparatorPressed { id, x, y },
            "separator-key" => Self::SeparatorKey {
                id,
                key: match x as i32 {
                    -2 => SeparatorKey::Home,
                    2 => SeparatorKey::End,
                    value if value < 0 => SeparatorKey::Decrease,
                    _ => SeparatorKey::Increase,
                },
            },
            "float-resize-pressed" => Self::FloatResizePressed { panel_id: id, x, y },
            "float-resize-key" => Self::FloatResizeKey {
                panel_id: id,
                dx: x,
                dy: y,
            },
            "toggle-maximize" => Self::ToggleMaximize(id),
            "restore" => Self::Restore,
            "open-move" => Self::OpenMove(id),
            "move-target-chosen" => Self::MoveTargetChosen(id),
            "move-to" => Self::MoveTo(
                PLACEMENTS
                    .iter()
                    .find(|(_, name)| *name == id)
                    .map(|(placement, _)| *placement)?,
            ),
            "swap" => Self::SwapWithTarget,
            "detach-moving" => Self::DetachMoving,
            "cancel-move" => Self::CancelMove,
            "toggle-layouts" => Self::ToggleLayouts,
            "layout-name-edited" => Self::LayoutNameEdited(id),
            "select-layout" => Self::SelectLayout(id),
            "save-layout" => Self::SaveLayout,
            "rename-layout" => Self::RenameLayout,
            "delete-layout" => Self::DeleteLayout,
            "reset-layout" => Self::ResetLayout,
            "dismiss-hints" => Self::DismissHints,
            "dismiss-error" => Self::DismissError,
            "retry-panel" => Self::RetryPanel(id),
            "space-pressed" => Self::SpacePressed,
            "space-released" => Self::SpaceReleased,
            "escape" => Self::Escape,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKey {
    Previous,
    Next,
    First,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeparatorKey {
    Increase,
    Decrease,
    Home,
    End,
}

/// Where a controller publishes its view and asks the host for things.
pub trait DockSink {
    fn publish(&self, view: &DockView);
    /// Moves a panel to a new native window ([`DockController::detach`]).
    /// `None` when the host has no windows to offer.
    fn detach(&self, _panel_id: &str, _window_position: (f64, f64)) -> Option<Result<(), String>> {
        None
    }
    /// Whether a modal or menu is open (Space then does nothing).
    fn overlay_open(&self) -> bool {
        false
    }
    /// The layout changed (`onLayoutChange`).
    fn layout_changed(&self, _layout: &DockLayout) {}
    /// The docking surface's size changed (responsive layout policies).
    fn resized(&self, _width: f64, _height: f64) {}
}

enum Drag {
    Panel {
        panel_id: String,
        start: (f64, f64),
        rect: DockRect,
        moved: bool,
    },
    Split {
        separator: DockSeparator,
        start: (f64, f64),
        ratio: f64,
    },
    FloatResize {
        group_id: String,
        start: (f64, f64),
        rect: DockRect,
        minimum: DockSize,
    },
}

struct Drop {
    target_id: Option<String>,
    placement: DockPlacement,
    rect: DockRect,
}

struct SpacePress {
    panel_id: String,
    held: bool,
    timer: Timer,
}

struct State {
    panels: Vec<DockPanelSpec>,
    initial: DockLayout,
    library: DockLayoutLibrary,
    preview: Option<DockLayout>,
    bounds: DockSize,
    window_origin: (f64, f64),
    window_size: (f64, f64),
    /// The host can move panels to new windows ("Move to new window", drag-out).
    detach_supported: bool,
    maximized: Option<String>,
    context: Option<String>,
    pointer: (f64, f64),
    drag: Option<Drag>,
    drop: Option<Drop>,
    moving: Option<String>,
    move_target: String,
    layouts_open: bool,
    layout_name: String,
    error: String,
    notice: String,
    detaching: Option<String>,
    hints: bool,
    hints_dismissed: bool,
    registration: Option<DockingRegistration>,
    failed: BTreeSet<String>,
    /// Panels this workspace shows; `None` means all of them.
    owned: Option<Vec<String>>,
    space: Option<SpacePress>,
    hotbox: Option<(f64, f64)>,
    hotbox_delay: Duration,
    sink: Rc<dyn DockSink>,
}

const PLACEMENTS: [(DockPlacement, &str); 6] = [
    (DockPlacement::Left, "left"),
    (DockPlacement::Right, "right"),
    (DockPlacement::Top, "top"),
    (DockPlacement::Bottom, "bottom"),
    (DockPlacement::Center, "center"),
    (DockPlacement::Float, "float"),
];

fn placement_name(placement: DockPlacement) -> &'static str {
    PLACEMENTS
        .iter()
        .find(|(candidate, _)| *candidate == placement)
        .map(|(_, name)| *name)
        .unwrap_or("center")
}

fn normalized(layout: &DockLayout, ids: &[String], fallback: Option<&DockLayout>) -> DockLayout {
    let value = serde_json::to_value(layout).unwrap_or_default();
    normalize_layout(&value, ids, fallback)
}

fn hint_text(has_viewport: bool) -> &'static str {
    if has_viewport {
        "Drag tabs to dock · Space: maximize · Hold Space: menus"
    } else {
        "Drag tabs to dock"
    }
}

/// The separator's accessible metric (`legacyMetric` in DockWorkspace.tsx).
struct Metric {
    label: String,
    value: f64,
    min: f64,
    max: f64,
    from_value: Box<dyn Fn(f64) -> f64>,
    direction: f64,
    step: f64,
}

fn metric(separator: &DockSeparator) -> Metric {
    let ratio = separator.node.ratio;
    match separator.node.id.as_str() {
        "library-split" => Metric {
            label: "Resize library".into(),
            value: (ratio * 1440.0).round(),
            min: 176.0,
            max: 420.0,
            from_value: Box::new(|value: f64| value.clamp(176.0, 420.0) / 1440.0),
            direction: 1.0,
            step: 16.0,
        },
        "properties-split" => Metric {
            label: "Resize properties".into(),
            value: ((1.0 - ratio) * 1000.0).round(),
            min: 220.0,
            max: 440.0,
            from_value: Box::new(|value: f64| 1.0 - value.clamp(220.0, 440.0) / 1000.0),
            direction: -1.0,
            step: 16.0,
        },
        "bottom-split" => Metric {
            label: "Resize bottom panel".into(),
            value: ((1.0 - ratio) * 900.0).round(),
            min: 92.0,
            max: 360.0,
            from_value: Box::new(|value: f64| 1.0 - value.clamp(92.0, 360.0) / 900.0),
            direction: -1.0,
            step: 16.0,
        },
        _ => {
            let (min_ratio, max_ratio) = (separator.min_ratio, separator.max_ratio);
            Metric {
                label: if separator.node.axis == Axis::Horizontal {
                    "Resize columns".into()
                } else {
                    "Resize rows".into()
                },
                value: (ratio * 100.0).round(),
                min: (min_ratio * 100.0).round(),
                max: (max_ratio * 100.0).round(),
                from_value: Box::new(move |value: f64| (value / 100.0).clamp(min_ratio, max_ratio)),
                direction: 1.0,
                step: 2.0,
            }
        }
    }
}

/// The docking workspace of one window. Cloning shares it.
#[derive(Clone)]
pub struct DockController {
    state: Rc<RefCell<State>>,
}

impl DockController {
    /// `default_layout` is used when nothing is stored; `registration` names
    /// where layouts persist (none keeps them for the session).
    pub fn new(
        panels: Vec<DockPanelSpec>,
        default_layout: DockLayout,
        registration: Option<DockingRegistration>,
        sink: impl DockSink + 'static,
    ) -> Self {
        let ids: Vec<String> = panels.iter().map(|panel| panel.id.clone()).collect();
        let initial = normalized(&default_layout, &ids, Some(&default_layout));
        let mut library = DockLayoutLibrary::empty(initial.clone());
        let mut hints_dismissed = false;
        let mut error = String::new();
        if let Some(registration) = registration
            .as_ref()
            .filter(|registration| registration.preference_store.is_some())
        {
            let loaded = load_layout_library(registration, &ids, &initial);
            library = loaded.library;
            library.current = normalized(&library.current, &ids, Some(&initial));
            hints_dismissed = loaded.hints_dismissed;
            if let Some(load_error) = loaded.error {
                error = load_error.to_string();
            }
        }
        let state = State {
            panels,
            initial,
            library,
            preview: None,
            bounds: DockSize {
                width: 1200.0,
                height: 720.0,
            },
            window_origin: (0.0, 0.0),
            window_size: (0.0, 0.0),
            detach_supported: false,
            maximized: None,
            context: None,
            pointer: (300.0, 200.0),
            drag: None,
            drop: None,
            moving: None,
            move_target: String::new(),
            layouts_open: false,
            layout_name: String::new(),
            error,
            notice: String::new(),
            detaching: None,
            hints: true,
            hints_dismissed,
            registration,
            failed: BTreeSet::new(),
            owned: None,
            space: None,
            hotbox: None,
            hotbox_delay: DEFAULT_HOTBOX_DELAY,
            sink: Rc::new(sink),
        };
        let controller = Self {
            state: Rc::new(RefCell::new(state)),
        };
        controller.publish();
        controller
    }

    /// Shows or hides the onboarding hint (`hints`, default true).
    pub fn set_hints(&self, hints: bool) {
        self.state.borrow_mut().hints = hints;
        self.publish();
    }

    /// Enables "Move to new window" and dragging panels out of the window;
    /// the sink's [`DockSink::detach`] opens the window.
    pub fn set_detach_supported(&self, supported: bool) {
        self.state.borrow_mut().detach_supported = supported;
        self.publish();
    }

    pub fn set_hotbox_delay(&self, delay: Duration) {
        self.state.borrow_mut().hotbox_delay =
            delay.clamp(Duration::from_millis(100), Duration::from_millis(2000));
    }

    /// The saved layout as the user arranged it.
    pub fn layout(&self) -> DockLayout {
        self.state.borrow().library.current.clone()
    }

    pub fn library(&self) -> DockLayoutLibrary {
        self.state.borrow().library.clone()
    }

    pub fn maximized(&self) -> Option<String> {
        self.state.borrow().maximized.clone()
    }

    pub fn hotbox_open(&self) -> bool {
        self.state.borrow().hotbox.is_some()
    }

    /// Restricts the workspace to `owned` panels (a multi-window host), or
    /// shows every panel with `None`. Saved positions of other panels are kept.
    pub fn set_owned_panels(&self, owned: Option<Vec<String>>) {
        {
            let mut guard = self.state.borrow_mut();
            let state = &mut *guard;
            state.owned = owned;
            let owned_ids = state.owned_ids();
            for slot in [&mut state.maximized, &mut state.context, &mut state.moving] {
                if slot.as_ref().is_some_and(|id| !owned_ids.contains(id)) {
                    *slot = None;
                }
            }
            state.drag = None;
            state.drop = None;
            state.preview = None;
        }
        // The visible layout changed with ownership (React reports it then too).
        let (sink, visible) = {
            let state = self.state.borrow();
            (
                state.sink.clone(),
                normalized(&state.library.current, &state.owned_ids(), None),
            )
        };
        sink.layout_changed(&visible);
        self.publish();
    }

    /// Marks a panel's content as failed: the slot shows "Panel unavailable"
    /// with a Retry button until [`DockEvent::RetryPanel`] (`PanelErrorBoundary`).
    pub fn report_panel_error(&self, panel_id: &str, error: &dyn std::fmt::Display) {
        eprintln!("Panel {panel_id} failed to render: {error}");
        self.state.borrow_mut().failed.insert(panel_id.to_owned());
        self.publish();
    }

    /// Runs panel code, isolating a panic to that panel.
    pub fn guard<R>(&self, panel_id: &str, run: impl FnOnce() -> R) -> Option<R> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            Ok(value) => Some(value),
            Err(payload) => {
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "panic".to_owned());
                self.report_panel_error(panel_id, &message);
                None
            }
        }
    }

    /// Brings a panel to the front of its group (`DockCommand` `activate`).
    pub fn activate(&self, panel_id: &str) -> Result<(), String> {
        let layout = {
            let state = self.state.borrow();
            if !state.panels.iter().any(|panel| panel.id == panel_id) {
                return Err("Panel is not registered.".into());
            }
            if !state.owned_ids().iter().any(|id| id == panel_id) {
                return Err("Panel is not owned by this workspace.".into());
            }
            activate_panel(
                &normalized(&state.library.current, &state.ids(), Some(&state.initial)),
                panel_id,
            )
        };
        self.commit(layout);
        Ok(())
    }

    /// Restores the default layout (`DockCommand` `reset`).
    /// Replaces the whole layout (an app preset: split ratios and active
    /// tabs), normalised against the registered panels: missing panels are
    /// added and unknown ones dropped, so every panel stays reachable.
    pub fn apply_layout(&self, layout: &DockLayout) {
        let layout = {
            let mut state = self.state.borrow_mut();
            state.library.selected.clear();
            state.maximized = None;
            normalized(layout, &state.ids(), Some(&state.initial))
        };
        self.update_current(layout, true);
    }

    /// The docking surface's current size.
    pub fn surface_size(&self) -> DockSize {
        self.state.borrow().bounds
    }

    pub fn reset(&self) {
        let initial = self.state.borrow().initial.clone();
        {
            let mut state = self.state.borrow_mut();
            state.library.selected.clear();
            state.maximized = None;
        }
        self.update_current(initial, true);
    }

    pub fn handle(&self, event: DockEvent) {
        match event {
            DockEvent::Resized {
                width,
                height,
                window_x,
                window_y,
                window_width,
                window_height,
            } => {
                let sink = {
                    let mut state = self.state.borrow_mut();
                    if width > 0.0 && height > 0.0 {
                        state.bounds = DockSize { width, height };
                    }
                    state.window_origin = (window_x, window_y);
                    state.window_size = (window_width, window_height);
                    state.sink.clone()
                };
                sink.resized(width, height);
            }
            DockEvent::HeaderPressed { panel_id, x, y } => {
                let mut state = self.state.borrow_mut();
                let geometry = state.geometry();
                if let Some(placement) = geometry.panels.get(&panel_id) {
                    state.drag = Some(Drag::Panel {
                        panel_id,
                        start: (x, y),
                        rect: placement.rect,
                        moved: false,
                    });
                }
                return;
            }
            DockEvent::PointerMoved { x, y } => {
                if !self.pointer_moved(x, y) {
                    return;
                }
            }
            DockEvent::PointerReleased { x, y } => return self.pointer_released(x, y),
            DockEvent::PointerCancelled => self.cancel_drag(),
            DockEvent::PanelHovered { panel_id, x, y } => {
                let mut state = self.state.borrow_mut();
                if state.drag.is_some() {
                    return;
                }
                let viewport = state
                    .panels
                    .iter()
                    .any(|panel| panel.id == panel_id && panel.viewport);
                state.context = viewport.then_some(panel_id);
                state.pointer = (x, y);
                return;
            }
            DockEvent::PanelFocused(panel_id) => {
                let mut state = self.state.borrow_mut();
                let viewport = state
                    .panels
                    .iter()
                    .any(|panel| panel.id == panel_id && panel.viewport);
                state.context = viewport.then_some(panel_id);
                return;
            }
            DockEvent::PointerLeft => {
                let mut state = self.state.borrow_mut();
                if state.drag.is_none() {
                    state.context = None;
                }
                return;
            }
            DockEvent::TabClicked(panel_id) => {
                let layout = activate_panel(&self.state.borrow().library.current, &panel_id);
                self.commit(layout);
                return;
            }
            DockEvent::TabKey { panel_id, key } => return self.tab_key(&panel_id, key),
            DockEvent::SeparatorPressed { id, x, y } => {
                let mut state = self.state.borrow_mut();
                if let Some(separator) = state
                    .geometry()
                    .separators
                    .into_iter()
                    .find(|separator| separator.node.id == id)
                {
                    let ratio = separator
                        .node
                        .ratio
                        .clamp(separator.min_ratio, separator.max_ratio);
                    state.drag = Some(Drag::Split {
                        separator,
                        start: (x, y),
                        ratio,
                    });
                }
                return;
            }
            DockEvent::SeparatorKey { id, key } => return self.separator_key(&id, key),
            DockEvent::FloatResizePressed { panel_id, x, y } => {
                let mut state = self.state.borrow_mut();
                let geometry = state.geometry();
                let minimum = state.minimum(&panel_id);
                if let Some(placement) = geometry
                    .panels
                    .get(&panel_id)
                    .filter(|placement| placement.floating)
                {
                    state.drag = Some(Drag::FloatResize {
                        group_id: placement.group.id.clone(),
                        start: (x, y),
                        rect: placement.rect,
                        minimum,
                    });
                }
                return;
            }
            DockEvent::FloatResizeKey { panel_id, dx, dy } => {
                let layout = {
                    let state = self.state.borrow();
                    let geometry = state.geometry();
                    let Some(placement) = geometry
                        .panels
                        .get(&panel_id)
                        .filter(|placement| placement.floating)
                    else {
                        return;
                    };
                    let rect = DockRect {
                        width: placement.rect.width + dx,
                        height: placement.rect.height + dy,
                        ..placement.rect
                    };
                    update_float(
                        &state.library.current,
                        &placement.group.id,
                        clamp_rect(rect, state.bounds, state.minimum(&panel_id)),
                    )
                };
                return self.commit(layout);
            }
            DockEvent::ToggleMaximize(panel_id) => {
                let mut state = self.state.borrow_mut();
                state.maximized = if state.maximized.as_deref() == Some(panel_id.as_str()) {
                    None
                } else {
                    Some(panel_id)
                };
            }
            DockEvent::Restore => self.state.borrow_mut().maximized = None,
            DockEvent::OpenMove(panel_id) => {
                let mut state = self.state.borrow_mut();
                if state.moving.as_deref() == Some(panel_id.as_str()) {
                    state.moving = None;
                } else {
                    let owned = state.owned_ids();
                    state.move_target = owned
                        .iter()
                        .find(|id| **id != panel_id)
                        .cloned()
                        .unwrap_or_default();
                    state.moving = Some(panel_id);
                }
            }
            DockEvent::MoveTargetChosen(target) => self.state.borrow_mut().move_target = target,
            DockEvent::MoveTo(placement) => {
                let (moving, target, bounds) = {
                    let state = self.state.borrow();
                    (
                        state.moving.clone(),
                        state.move_target.clone(),
                        state.bounds,
                    )
                };
                let Some(moving) = moving else { return };
                if placement == DockPlacement::Float {
                    let rect = clamp_rect(
                        DockRect::new(60.0, 60.0, 420.0, 300.0),
                        bounds,
                        super::model::DEFAULT_RECT_MINIMUM,
                    );
                    return self.move_to(&moving, None, placement, Some(rect));
                }
                if target.is_empty() {
                    return;
                }
                return self.move_to(&moving, Some(&target), placement, None);
            }
            DockEvent::SwapWithTarget => {
                let layout = {
                    let mut state = self.state.borrow_mut();
                    let Some(moving) = state.moving.take() else {
                        return;
                    };
                    if state.move_target.is_empty() {
                        return;
                    }
                    swap_panels(&state.library.current, &moving, &state.move_target)
                };
                return self.commit(layout);
            }
            DockEvent::DetachMoving => {
                let moving = self.state.borrow().moving.clone();
                if let Some(moving) = moving {
                    self.detach(&moving, None);
                }
                return;
            }
            DockEvent::CancelMove => self.state.borrow_mut().moving = None,
            DockEvent::ToggleLayouts => {
                let mut state = self.state.borrow_mut();
                state.layouts_open = !state.layouts_open;
            }
            DockEvent::LayoutNameEdited(name) => self.state.borrow_mut().layout_name = name,
            DockEvent::SelectLayout(name) => {
                let layout = {
                    let mut state = self.state.borrow_mut();
                    let Some(layout) = state.library.layouts.get(&name).cloned() else {
                        return;
                    };
                    state.library.selected = name.clone();
                    state.layout_name = name;
                    state.maximized = None;
                    normalized(&layout, &state.ids(), Some(&state.initial))
                };
                return self.update_current(layout, true);
            }
            DockEvent::SaveLayout => {
                let Some(name) = self.checked_name() else {
                    return self.publish();
                };
                {
                    let mut state = self.state.borrow_mut();
                    let current = state.library.current.clone();
                    state.library.layouts.insert(name.clone(), current);
                    state.library.selected = name.clone();
                    state.notice = format!("Saved layout {name}.");
                }
                return self.library_changed();
            }
            DockEvent::RenameLayout => {
                let Some(name) = self.checked_name() else {
                    return self.publish();
                };
                {
                    let mut state = self.state.borrow_mut();
                    let selected = state.library.selected.clone();
                    if selected.is_empty() {
                        return;
                    }
                    if name != selected && state.library.layouts.contains_key(&name) {
                        state.error = "A layout already has that name.".into();
                        drop(state);
                        return self.publish();
                    }
                    if let Some(layout) = state.library.layouts.remove(&selected) {
                        state.library.layouts.insert(name.clone(), layout);
                    }
                    state.library.selected = name;
                }
                return self.library_changed();
            }
            DockEvent::DeleteLayout => {
                {
                    let mut state = self.state.borrow_mut();
                    let selected = std::mem::take(&mut state.library.selected);
                    if selected.is_empty() {
                        return;
                    }
                    state.library.layouts.remove(&selected);
                    state.layout_name.clear();
                }
                return self.library_changed();
            }
            DockEvent::ResetLayout => return self.reset(),
            DockEvent::DismissHints => {
                self.state.borrow_mut().hints_dismissed = true;
                self.persist();
            }
            DockEvent::DismissError => self.state.borrow_mut().error.clear(),
            DockEvent::RetryPanel(panel_id) => {
                self.state.borrow_mut().failed.remove(&panel_id);
            }
            DockEvent::SpacePressed => return self.space_pressed(),
            DockEvent::SpaceReleased => return self.space_released(),
            DockEvent::Escape => {
                let had_space = self.state.borrow().space.is_some();
                if had_space {
                    self.close_space();
                }
                self.cancel_drag();
                self.state.borrow_mut().moving = None;
            }
        }
        self.publish();
    }

    fn checked_name(&self) -> Option<String> {
        let mut state = self.state.borrow_mut();
        let name = state.layout_name.trim().to_owned();
        // UTF-16 units, as the stored library (and the React shell) counts them.
        if name.is_empty()
            || name.encode_utf16().count() > 80
            || ["__proto__", "constructor", "prototype"].contains(&name.as_str())
        {
            state.error = "Enter a layout name between 1 and 80 characters.".into();
            return None;
        }
        Some(name)
    }

    fn tab_key(&self, panel_id: &str, key: TabKey) {
        let layout = {
            let state = self.state.borrow();
            let geometry = state.geometry();
            let Some(placement) = geometry.panels.get(panel_id) else {
                return;
            };
            let group = &placement.group.panels;
            let len = group.len() as i64;
            if len == 0 {
                return;
            }
            let index = group.iter().position(|id| id == panel_id).unwrap_or(0) as i64;
            let next = match key {
                TabKey::First => 0,
                TabKey::Last => len - 1,
                TabKey::Next => (index + 1).rem_euclid(len),
                TabKey::Previous => (index - 1).rem_euclid(len),
            };
            activate_panel(&state.library.current, &group[next as usize])
        };
        self.commit(layout);
    }

    fn separator_key(&self, id: &str, key: SeparatorKey) {
        let layout = {
            let state = self.state.borrow();
            let Some(separator) = state
                .geometry()
                .separators
                .into_iter()
                .find(|separator| separator.node.id == id)
            else {
                return;
            };
            let metric = metric(&separator);
            let value = match key {
                SeparatorKey::Home => metric.min,
                SeparatorKey::End => metric.max,
                SeparatorKey::Increase => metric.value + metric.direction * metric.step,
                SeparatorKey::Decrease => metric.value - metric.direction * metric.step,
            };
            resize_split(&state.library.current, id, (metric.from_value)(value))
        };
        self.commit(layout);
    }

    /// Returns whether the view changed.
    fn pointer_moved(&self, x: f64, y: f64) -> bool {
        let mut state = self.state.borrow_mut();
        let Some(drag) = state.drag.as_mut() else {
            return false;
        };
        match drag {
            Drag::Panel { start, moved, .. } => {
                let (dx, dy) = (x - start.0, y - start.1);
                if !*moved && dx.hypot(dy) < 5.0 {
                    return false;
                }
                *moved = true;
                let drop = state.find_drop(x, y);
                state.drop = Some(drop);
            }
            Drag::Split {
                separator,
                start,
                ratio,
            } => {
                let delta = if separator.node.axis == Axis::Horizontal {
                    x - start.0
                } else {
                    y - start.1
                };
                let next = (*ratio + delta / separator.span)
                    .clamp(separator.min_ratio, separator.max_ratio);
                let id = separator.node.id.clone();
                let preview = resize_split(&state.library.current, &id, next);
                state.preview = Some(preview);
            }
            Drag::FloatResize {
                group_id,
                start,
                rect,
                minimum,
            } => {
                let next = DockRect {
                    width: rect.width + x - start.0,
                    height: rect.height + y - start.1,
                    ..*rect
                };
                let (group_id, minimum) = (group_id.clone(), *minimum);
                let rect = clamp_rect(next, state.bounds, minimum);
                let preview = update_float(&state.library.current, &group_id, rect);
                state.preview = Some(preview);
            }
        }
        true
    }

    fn pointer_released(&self, x: f64, y: f64) {
        let (drag, preview, outside) = {
            let mut state = self.state.borrow_mut();
            state.drop = None;
            let (window_x, window_y) = (x + state.window_origin.0, y + state.window_origin.1);
            // Released outside the window: a detach candidate.
            let (width, height) = state.window_size;
            let outside = state.detach_supported
                && width > 0.0
                && (window_x < 0.0 || window_y < 0.0 || window_x > width || window_y > height);
            (
                state.drag.take(),
                state.preview.take(),
                outside.then_some((window_x, window_y)),
            )
        };
        match drag {
            Some(Drag::Panel {
                panel_id,
                moved: true,
                start,
                rect,
            }) => {
                if let Some(window_position) = outside
                    && self.detach(&panel_id, Some(window_position))
                {
                    return;
                }
                let (drop, existing_float, current) = {
                    let state = self.state.borrow();
                    let mut drop = state.find_drop_from(x, y, &panel_id, start, rect);
                    if drop.target_id.is_none() {
                        drop.placement = DockPlacement::Float;
                    }
                    let float = state
                        .library
                        .current
                        .floating
                        .iter()
                        .find(|window| window.group.panels.contains(&panel_id))
                        .map(|window| window.group.id.clone());
                    (drop, float, state.library.current.clone())
                };
                match existing_float {
                    Some(group_id) if drop.placement == DockPlacement::Float => {
                        self.commit(update_float(&current, &group_id, drop.rect))
                    }
                    _ => self.move_to(
                        &panel_id,
                        drop.target_id.as_deref(),
                        drop.placement,
                        Some(drop.rect),
                    ),
                }
            }
            Some(_) if preview.is_some() => self.commit(preview.unwrap()),
            _ => self.publish(),
        }
    }

    fn cancel_drag(&self) {
        let mut state = self.state.borrow_mut();
        state.drag = None;
        state.drop = None;
        state.preview = None;
    }

    fn move_to(
        &self,
        panel_id: &str,
        target: Option<&str>,
        placement: DockPlacement,
        rect: Option<DockRect>,
    ) {
        let layout = {
            let mut state = self.state.borrow_mut();
            state.moving = None;
            let title = state.title(panel_id);
            state.notice = format!(
                "{title} {}.",
                if placement == DockPlacement::Float {
                    "floated in workspace"
                } else {
                    "docked"
                }
            );
            move_panel(&state.library.current, panel_id, target, placement, rect)
        };
        self.commit(layout);
    }

    /// Asks the host to move a panel to a new native window. Returns whether
    /// the host took it.
    pub fn detach(&self, panel_id: &str, window_position: Option<(f64, f64)>) -> bool {
        let position = {
            let mut state = self.state.borrow_mut();
            if state.detaching.is_some() {
                return false;
            }
            state.detaching = Some(panel_id.to_owned());
            state.moving = None;
            state.error.clear();
            window_position.unwrap_or((
                state.window_origin.0 + state.pointer.0,
                state.window_origin.1 + state.pointer.1,
            ))
        };
        self.publish();
        // The host updates this controller's ownership while detaching, so
        // no borrow may be held across the call.
        let sink = self.state.borrow().sink.clone();
        let result = sink.detach(panel_id, position);
        let mut state = self.state.borrow_mut();
        state.detaching = None;
        let taken = match result {
            None => false,
            Some(Ok(())) => {
                if state.owned.is_none() {
                    let mut owned = state.ids();
                    owned.retain(|id| id != panel_id);
                    state.owned = Some(owned);
                }
                if let Some(owned) = state.owned.as_mut() {
                    owned.retain(|id| id != panel_id);
                }
                state.maximized = None;
                state.context = None;
                let title = state.title(panel_id);
                state.notice = format!("{title} moved to a new window.");
                true
            }
            Some(Err(message)) => {
                state.error = if message.is_empty() {
                    "Could not open the new window. The panel remains here.".into()
                } else {
                    message
                };
                false
            }
        };
        drop(state);
        self.publish();
        taken
    }

    fn commit(&self, layout: DockLayout) {
        self.state.borrow_mut().maximized = None;
        self.update_current(layout, true);
    }

    fn update_current(&self, layout: DockLayout, notify: bool) {
        self.state.borrow_mut().library.current = layout;
        if notify {
            let (sink, visible) = {
                let state = self.state.borrow();
                (
                    state.sink.clone(),
                    normalized(&state.library.current, &state.owned_ids(), None),
                )
            };
            sink.layout_changed(&visible);
        }
        self.library_changed();
    }

    fn library_changed(&self) {
        {
            let mut state = self.state.borrow_mut();
            state.preview = None;
        }
        self.persist();
        self.publish();
    }

    fn persist(&self) {
        let result = {
            let state = self.state.borrow();
            let Some(registration) = &state.registration else {
                return;
            };
            if registration.preference_store.is_none() {
                return;
            }
            save_layout_library(registration, &state.library, state.hints_dismissed)
        };
        if let Err(error) = result {
            self.state.borrow_mut().error = format!("Could not save layouts. {error}");
        }
    }

    fn space_pressed(&self) {
        let mut state = self.state.borrow_mut();
        if state.space.is_some() {
            return;
        }
        let Some(panel_id) = state
            .context
            .clone()
            .filter(|id| state.owned_ids().contains(id))
        else {
            return;
        };
        if state.sink.overlay_open() {
            return;
        }
        let timer = Timer::default();
        let weak: Weak<RefCell<State>> = Rc::downgrade(&self.state);
        timer.start(TimerMode::SingleShot, state.hotbox_delay, move || {
            let Some(state) = weak.upgrade() else { return };
            {
                let mut state = state.borrow_mut();
                let pointer = state.pointer;
                let bounds = state.bounds;
                let Some(space) = state.space.as_mut() else {
                    return;
                };
                space.held = true;
                // `useSpaceHotbox` keeps the 400 x 340 hotbox inside the viewport.
                state.hotbox = Some((
                    (pointer.0 - 150.0).min(bounds.width - 420.0).max(8.0),
                    (pointer.1 - 45.0).min(bounds.height - 340.0).max(8.0),
                ));
            }
            DockController { state }.publish();
        });
        state.space = Some(SpacePress {
            panel_id,
            held: false,
            timer,
        });
    }

    fn space_released(&self) {
        let press = {
            let mut state = self.state.borrow_mut();
            let Some(press) = state.space.take() else {
                return;
            };
            press.timer.stop();
            state.hotbox = None;
            press
        };
        if !press.held {
            let mut state = self.state.borrow_mut();
            state.maximized = if state.maximized.as_deref() == Some(press.panel_id.as_str()) {
                None
            } else {
                Some(press.panel_id)
            };
        }
        self.publish();
    }

    /// Closes the hotbox without toggling (Escape, focus loss, an action ran).
    pub fn close_space(&self) {
        {
            let mut state = self.state.borrow_mut();
            if let Some(press) = state.space.take() {
                press.timer.stop();
            }
            state.hotbox = None;
        }
        self.publish();
    }

    /// The current view (what `publish` sends).
    pub fn view(&self) -> DockView {
        let state = self.state.borrow();
        let owned = state.owned_ids();
        let layout = state.preview.as_ref().unwrap_or(&state.library.current);
        let visible_layout = normalized(layout, &owned, None);
        let geometry = compute_geometry(&visible_layout, &state.minimums(), state.bounds);
        let maximized = state.maximized.as_deref();
        let panels = state
            .panels
            .iter()
            .map(|panel| {
                let placement = geometry.panels.get(&panel.id);
                let is_owned = owned.contains(&panel.id);
                let visible = is_owned
                    && placement.is_some_and(|placement| placement.visible)
                    && maximized.is_none_or(|id| id == panel.id);
                let is_maximized = maximized == Some(panel.id.as_str());
                let rect = if is_maximized {
                    DockRect::new(0.0, 0.0, state.bounds.width, state.bounds.height)
                } else {
                    placement
                        .map(|placement| placement.rect)
                        .unwrap_or_default()
                };
                let group = placement.map(|placement| placement.group.clone());
                PanelView {
                    id: panel.id.clone(),
                    title: panel.title.clone(),
                    viewport: panel.viewport,
                    rect,
                    visible,
                    floating: placement.is_some_and(|placement| placement.floating),
                    maximized: is_maximized,
                    z: if is_maximized {
                        100.0
                    } else {
                        placement.map_or(0.0, |placement| placement.z_index as f32)
                    },
                    group_id: group
                        .as_ref()
                        .map(|group| group.id.clone())
                        .unwrap_or_default(),
                    tabs: group
                        .map(|group| {
                            group
                                .panels
                                .iter()
                                .map(|id| TabView {
                                    id: id.clone(),
                                    title: state.title_or_unavailable(id),
                                    active: *id == group.active,
                                })
                                .collect()
                        })
                        .unwrap_or_else(|| {
                            vec![TabView {
                                id: panel.id.clone(),
                                title: panel.title.clone(),
                                active: true,
                            }]
                        }),
                    failed: state.failed.contains(&panel.id),
                    moving: state.moving.as_deref() == Some(panel.id.as_str()),
                }
            })
            .collect();
        let separators = if maximized.is_some() {
            Vec::new()
        } else {
            geometry
                .separators
                .iter()
                .map(|separator| {
                    let metric = metric(separator);
                    SeparatorView {
                        id: separator.node.id.clone(),
                        horizontal: separator.node.axis == Axis::Horizontal,
                        rect: separator.rect,
                        label: metric.label,
                        value: metric.value,
                        min: metric.min,
                        max: metric.max,
                    }
                })
                .collect()
        };
        let drop = state.drop.as_ref().map(|drop| DropView {
            rect: drop.rect,
            placement: placement_name(drop.placement).into(),
            label: match drop.placement {
                DockPlacement::Float => "Float in workspace".into(),
                DockPlacement::Center => "Add as tab".into(),
                other => format!("Dock {}", placement_name(other)),
            },
        });
        let has_viewport = state
            .panels
            .iter()
            .any(|panel| panel.viewport && owned.contains(&panel.id));
        let persistent = state
            .registration
            .as_ref()
            .is_some_and(|registration| registration.preference_store.is_some());
        DockView {
            panels,
            separators,
            drop,
            canvas: if maximized.is_some() {
                state.bounds
            } else {
                DockSize {
                    width: geometry.width,
                    height: geometry.height,
                }
            },
            maximized: maximized.is_some(),
            layouts_open: state.layouts_open,
            selected_layout: state.library.selected.clone(),
            layout_names: state.library.layouts.keys().cloned().collect(),
            layout_name: state.layout_name.clone(),
            persistent,
            hint: if state.hints && !state.hints_dismissed {
                hint_text(has_viewport).into()
            } else {
                String::new()
            },
            dismissed_hint: if state.hints && state.hints_dismissed {
                hint_text(has_viewport).into()
            } else {
                String::new()
            },
            error: state.error.clone(),
            notice: state.notice.clone(),
            detaching: state
                .detaching
                .as_ref()
                .map(|id| format!("Opening {} in a new window…", state.title(id)))
                .unwrap_or_default(),
            moving: state
                .moving
                .as_ref()
                .map(|id| (id.clone(), state.title(id))),
            move_targets: state
                .panels
                .iter()
                .filter(|panel| {
                    Some(&panel.id) != state.moving.as_ref() && owned.contains(&panel.id)
                })
                .map(|panel| (panel.id.clone(), panel.title.clone()))
                .collect(),
            move_target: state.move_target.clone(),
            can_detach: state.detach_supported,
            hotbox: state.hotbox,
        }
    }

    fn publish(&self) {
        let view = self.view();
        let sink = self.state.borrow().sink.clone();
        sink.publish(&view);
    }
}

impl State {
    fn ids(&self) -> Vec<String> {
        self.panels.iter().map(|panel| panel.id.clone()).collect()
    }

    fn owned_ids(&self) -> Vec<String> {
        match &self.owned {
            Some(owned) => self
                .panels
                .iter()
                .filter(|panel| owned.contains(&panel.id))
                .map(|panel| panel.id.clone())
                .collect(),
            None => self.ids(),
        }
    }

    fn title(&self, id: &str) -> String {
        self.panels
            .iter()
            .find(|panel| panel.id == id)
            .map(|panel| panel.title.clone())
            .unwrap_or_else(|| id.to_owned())
    }

    fn title_or_unavailable(&self, id: &str) -> String {
        self.panels
            .iter()
            .find(|panel| panel.id == id)
            .map(|panel| panel.title.clone())
            .unwrap_or_else(|| format!("Unavailable panel: {id}"))
    }

    fn minimums(&self) -> Vec<PanelMinimum> {
        self.panels
            .iter()
            .map(|panel| PanelMinimum {
                id: panel.id.clone(),
                min_width: panel.min_width,
                min_height: panel.min_height,
            })
            .collect()
    }

    fn minimum(&self, panel_id: &str) -> DockSize {
        let panel = self.panels.iter().find(|panel| panel.id == panel_id);
        DockSize {
            width: panel.and_then(|panel| panel.min_width).unwrap_or(180.0),
            height: panel.and_then(|panel| panel.min_height).unwrap_or(100.0),
        }
    }

    fn geometry(&self) -> DockGeometry {
        let layout = self.preview.as_ref().unwrap_or(&self.library.current);
        compute_geometry(
            &normalized(layout, &self.owned_ids(), None),
            &self.minimums(),
            self.bounds,
        )
    }

    fn find_drop(&self, x: f64, y: f64) -> Drop {
        match &self.drag {
            Some(Drag::Panel {
                panel_id,
                start,
                rect,
                ..
            }) => self.find_drop_from(x, y, panel_id, *start, *rect),
            _ => Drop {
                target_id: None,
                placement: DockPlacement::Float,
                rect: DockRect::default(),
            },
        }
    }

    fn find_drop_from(
        &self,
        x: f64,
        y: f64,
        panel_id: &str,
        start: (f64, f64),
        rect: DockRect,
    ) -> Drop {
        let geometry = self.geometry();
        let target = geometry.groups.iter().rev().find(|group| {
            x >= group.rect.x
                && y >= group.rect.y
                && x <= group.rect.x + group.rect.width
                && y <= group.rect.y + group.rect.height
                && !group.group.panels.iter().any(|id| id == panel_id)
        });
        let Some(target) = target else {
            let moved = DockRect {
                x: rect.x + x - start.0,
                y: rect.y + y - start.1,
                ..rect
            };
            return Drop {
                target_id: None,
                placement: DockPlacement::Float,
                rect: clamp_rect(moved, self.bounds, super::model::DEFAULT_RECT_MINIMUM),
            };
        };
        let fx = (x - target.rect.x) / target.rect.width;
        let fy = (y - target.rect.y) / target.rect.height;
        let edge = fx.min(1.0 - fx).min(fy).min(1.0 - fy);
        let placement = if target.floating || edge > 0.24 {
            DockPlacement::Center
        } else if edge == fx {
            DockPlacement::Left
        } else if edge == 1.0 - fx {
            DockPlacement::Right
        } else if edge == fy {
            DockPlacement::Top
        } else {
            DockPlacement::Bottom
        };
        Drop {
            target_id: Some(target.group.active.clone()),
            placement,
            rect: target.rect,
        }
    }
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
