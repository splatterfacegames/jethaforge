//! Docking layout model and saved-layout persistence, ported from
//! `packages/ui/src/docking`. Pure logic; the Slint views consume it.

pub mod controller;
pub mod model;
pub mod persistence;

pub use model::{
    activate_panel, clamp_rect, compute_geometry, create_named_slot_layout, move_panel, next_node_id, normalize_layout,
    panel_ids, remove_panel, resize_split, swap_panels, update_float, Axis, DockFloat, DockGeometry, DockGroupGeometry,
    DockLayout, DockNode, DockPanelGeometry, DockPlacement, DockRect, DockSeparator, DockSize, DockSplit, DockTabs,
    NamedSlotWidths, PanelMinimum, DEFAULT_RECT_MINIMUM, DOCK_GAP,
};
pub use persistence::{
    layout_preference_namespace, library_to_json, load_layout_library, save_layout_library, DockLayoutLibrary,
    DockingRegistration, LayoutLoadError, LoadedLayoutLibrary, PersistenceScope, DOCKING_HINTS_DISMISSED_KEY, LIBRARY_KEY,
};
pub use controller::{DockController, DockEvent, DockPanelSpec, DockSink, DockView, DropView, PanelView, SeparatorKey, SeparatorView, TabKey, TabView, DEFAULT_HOTBOX_DELAY};
