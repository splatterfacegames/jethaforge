//! Docking layout model and saved-layout persistence, ported from
//! `packages/ui/src/docking`. Pure logic; the Slint views consume it.

pub mod controller;
pub mod model;
pub mod persistence;

pub use controller::{
    DEFAULT_HOTBOX_DELAY, DockController, DockEvent, DockPanelSpec, DockSink, DockView, DropView,
    PanelView, SeparatorKey, SeparatorView, TabKey, TabView,
};
pub use model::{
    Axis, DEFAULT_RECT_MINIMUM, DOCK_GAP, DockFloat, DockGeometry, DockGroupGeometry, DockLayout,
    DockNode, DockPanelGeometry, DockPlacement, DockRect, DockSeparator, DockSize, DockSplit,
    DockTabs, NamedSlotWidths, PanelMinimum, activate_panel, clamp_rect, compute_geometry,
    create_named_slot_layout, move_panel, next_node_id, normalize_layout, panel_ids, remove_panel,
    resize_split, swap_panels, update_float,
};
pub use persistence::{
    DOCKING_HINTS_DISMISSED_KEY, DockLayoutLibrary, DockingRegistration, LIBRARY_KEY,
    LayoutLoadError, LoadedLayoutLibrary, PersistenceScope, layout_preference_namespace,
    library_to_json, load_layout_library, save_layout_library,
};
