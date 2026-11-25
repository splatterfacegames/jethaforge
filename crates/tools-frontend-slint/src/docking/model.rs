//! Docking layout model, ported from `packages/ui/src/docking/model.ts`.
//!
//! Layouts contain panel ids and geometry only, never document state. The JSON
//! shape matches the React shell, so layouts saved there load here.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Gap between split children, in logical pixels.
pub const DOCK_GAP: f64 = 6.0;
/// Default minimum size of a floating window rectangle (see [`clamp_rect`]).
pub const DEFAULT_RECT_MINIMUM: DockSize = DockSize {
    width: 180.0,
    height: 100.0,
};

const MAX_DEPTH: usize = 40;
const MAX_NODES: usize = 1000;
const MAX_PANELS_PER_GROUP: usize = 500;
const MAX_FLOATING: usize = 100;
const FLOAT_BOUNDS: DockSize = DockSize {
    width: 16384.0,
    height: 16384.0,
};

/// A tab group. `active` is one of `panels`, or empty when there are none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockTabs {
    pub id: String,
    pub panels: Vec<String>,
    pub active: String,
}

/// Split direction: `Horizontal` places children side by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Two children divided at `ratio` of the available span.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockSplit {
    pub id: String,
    pub axis: Axis,
    pub ratio: f64,
    pub first: Box<DockNode>,
    pub second: Box<DockNode>,
}

/// A node of the docking tree, tagged by `kind` (`"tabs"` or `"split"`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DockNode {
    Tabs(DockTabs),
    Split(DockSplit),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DockRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DockSize {
    pub width: f64,
    pub height: f64,
}

/// A floating subwindow holding one tab group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockFloat {
    #[serde(flatten)]
    pub rect: DockRect,
    #[serde(with = "tagged_tabs")]
    pub group: DockTabs,
}

/// A complete layout. `version` is always 1.
///
/// Deserializing with serde does not validate; use [`normalize_layout`] for
/// untrusted input.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockLayout {
    pub version: u32,
    pub root: Option<DockNode>,
    pub floating: Vec<DockFloat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DockPlacement {
    Center,
    Left,
    Right,
    Top,
    Bottom,
    Float,
}

/// A registered panel's minimum size; `None` means the default (180 x 100).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelMinimum {
    pub id: String,
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockPanelGeometry {
    pub rect: DockRect,
    pub group: DockTabs,
    pub visible: bool,
    pub floating: bool,
    pub z_index: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockGroupGeometry {
    pub rect: DockRect,
    pub group: DockTabs,
    pub floating: bool,
}

/// A draggable separator between the children of `node`.
#[derive(Clone, Debug, PartialEq)]
pub struct DockSeparator {
    pub rect: DockRect,
    pub node: DockSplit,
    pub span: f64,
    pub min_ratio: f64,
    pub max_ratio: f64,
}

/// Placed rectangles for a layout. `width`/`height` may exceed the bounds so
/// that minimums are respected (the canvas then scrolls).
#[derive(Clone, Debug, PartialEq)]
pub struct DockGeometry {
    pub width: f64,
    pub height: f64,
    pub panels: BTreeMap<String, DockPanelGeometry>,
    pub groups: Vec<DockGroupGeometry>,
    pub separators: Vec<DockSeparator>,
}

/// Sizes for [`create_named_slot_layout`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NamedSlotWidths {
    pub library_width: f64,
    pub right_dock_width: f64,
    pub bottom_height: f64,
}

impl Default for NamedSlotWidths {
    fn default() -> Self {
        Self {
            library_width: 238.0,
            right_dock_width: 280.0,
            bottom_height: 154.0,
        }
    }
}

/// Serializes a floating window's group with its `"kind": "tabs"` tag.
mod tagged_tabs {
    use super::DockTabs;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize)]
    struct Out<'a> {
        kind: &'static str,
        id: &'a str,
        panels: &'a [String],
        active: &'a str,
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "lowercase")]
    enum In {
        Tabs(DockTabs),
    }

    pub fn serialize<S: Serializer>(tabs: &DockTabs, serializer: S) -> Result<S::Ok, S::Error> {
        Out {
            kind: "tabs",
            id: &tabs.id,
            panels: &tabs.panels,
            active: &tabs.active,
        }
        .serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<DockTabs, D::Error> {
        let In::Tabs(tabs) = In::deserialize(deserializer)?;
        Ok(tabs)
    }
}

impl DockTabs {
    /// A tab group with a newly generated id; the first panel is active.
    pub fn new(panels: Vec<String>) -> Self {
        Self::with_id(next_node_id(), panels)
    }

    /// A tab group with the given id; the first panel is active.
    pub fn with_id(id: impl Into<String>, panels: Vec<String>) -> Self {
        let active = panels.first().cloned().unwrap_or_default();
        Self {
            id: id.into(),
            panels,
            active,
        }
    }
}

impl DockNode {
    pub fn id(&self) -> &str {
        match self {
            DockNode::Tabs(tabs) => &tabs.id,
            DockNode::Split(split) => &split.id,
        }
    }
}

impl DockRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

impl DockLayout {
    /// A version 1 layout.
    pub fn new(root: Option<DockNode>, floating: Vec<DockFloat>) -> Self {
        Self {
            version: 1,
            root,
            floating,
        }
    }
}

impl Default for DockLayout {
    fn default() -> Self {
        Self::new(None, Vec::new())
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// A unique node id, `dock-<base36 millis>-<counter>` like the React shell.
pub fn next_node_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!(
        "dock-{}-{}",
        base36(millis),
        NEXT_ID.fetch_add(1, Ordering::Relaxed) + 1
    )
}

fn base36(mut value: u128) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;
        if value == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).expect("ascii")
}

fn finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

// `Math.min`/`Math.max` semantics: NaN propagates.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    js_max(min, js_min(max, value))
}

/// All panel ids: the docked tree depth first, then floating windows.
pub fn panel_ids(layout: &DockLayout) -> Vec<String> {
    fn walk(node: &DockNode, out: &mut Vec<String>) {
        match node {
            DockNode::Tabs(tabs) => out.extend(tabs.panels.iter().cloned()),
            DockNode::Split(split) => {
                walk(&split.first, out);
                walk(&split.second, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(root) = &layout.root {
        walk(root, &mut out);
    }
    for window in &layout.floating {
        out.extend(window.group.panels.iter().cloned());
    }
    out
}

fn contains_panel(layout: &DockLayout, panel_id: &str) -> bool {
    panel_ids(layout).iter().any(|id| id == panel_id)
}

/// Post-order map; a split whose child maps to `None` collapses to the other child.
fn map_node<F>(node: DockNode, visit: &mut F) -> Option<DockNode>
where
    F: FnMut(DockNode) -> Option<DockNode>,
{
    match node {
        DockNode::Tabs(_) => visit(node),
        DockNode::Split(DockSplit {
            id,
            axis,
            ratio,
            first,
            second,
        }) => {
            let first = map_node(*first, visit);
            let second = map_node(*second, visit);
            match (first, second) {
                (None, second) => second,
                (first, None) => first,
                (Some(first), Some(second)) => visit(DockNode::Split(DockSplit {
                    id,
                    axis,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                })),
            }
        }
    }
}

fn map_layout<F>(layout: DockLayout, mut visit: F) -> DockLayout
where
    F: FnMut(DockNode) -> Option<DockNode>,
{
    let root = layout.root.and_then(|root| map_node(root, &mut visit));
    let floating = layout
        .floating
        .into_iter()
        .filter_map(|window| match visit(DockNode::Tabs(window.group)) {
            Some(DockNode::Tabs(group)) => Some(DockFloat {
                rect: window.rect,
                group,
            }),
            _ => None,
        })
        .collect();
    DockLayout {
        version: layout.version,
        root,
        floating,
    }
}

/// Removes a panel; empty groups and their splits collapse.
pub fn remove_panel(layout: &DockLayout, panel_id: &str) -> DockLayout {
    map_layout(layout.clone(), |node| match node {
        DockNode::Tabs(tabs) if tabs.panels.iter().any(|p| p == panel_id) => {
            let panels: Vec<String> = tabs.panels.into_iter().filter(|p| p != panel_id).collect();
            if panels.is_empty() {
                return None;
            }
            let active = if tabs.active == panel_id {
                panels[0].clone()
            } else {
                tabs.active
            };
            Some(DockNode::Tabs(DockTabs {
                id: tabs.id,
                panels,
                active,
            }))
        }
        node => Some(node),
    })
}

/// Makes a panel the active tab of its group.
pub fn activate_panel(layout: &DockLayout, panel_id: &str) -> DockLayout {
    map_layout(layout.clone(), |node| match node {
        DockNode::Tabs(mut tabs) if tabs.panels.iter().any(|p| p == panel_id) => {
            tabs.active = panel_id.to_owned();
            Some(DockNode::Tabs(tabs))
        }
        node => Some(node),
    })
}

/// Moves a panel beside or into the group holding `target_id`, to the docked
/// root (`target_id` of `None`), or into a new floating window.
pub fn move_panel(
    layout: &DockLayout,
    panel_id: &str,
    target_id: Option<&str>,
    placement: DockPlacement,
    rectangle: Option<DockRect>,
) -> DockLayout {
    if target_id == Some(panel_id) || !contains_panel(layout, panel_id) {
        return layout.clone();
    }
    if placement != DockPlacement::Float
        && target_id.is_some_and(|target| !contains_panel(layout, target))
    {
        return layout.clone();
    }
    let mut result = remove_panel(layout, panel_id);
    let group = DockTabs::new(vec![panel_id.to_owned()]);
    if placement == DockPlacement::Float {
        let rect = rectangle.unwrap_or(DockRect::new(60.0, 60.0, 420.0, 300.0));
        result.floating.push(DockFloat { rect, group });
        return result;
    }
    let Some(target_id) = target_id else {
        result.root = Some(match result.root.take() {
            Some(root) => DockNode::Split(DockSplit {
                id: next_node_id(),
                axis: Axis::Horizontal,
                ratio: 0.65,
                first: Box::new(root),
                second: Box::new(DockNode::Tabs(group)),
            }),
            None => DockNode::Tabs(group),
        });
        return result;
    };
    let target_floating = result
        .floating
        .iter()
        .any(|window| window.group.panels.iter().any(|p| p == target_id));
    // Floating subwindows are tab groups; edge docking beside one joins the main tree.
    if target_floating && placement != DockPlacement::Center {
        return move_panel(layout, panel_id, None, placement, None);
    }
    map_layout(result, |node| match node {
        DockNode::Tabs(mut tabs) if tabs.panels.iter().any(|p| p == target_id) => {
            if placement == DockPlacement::Center {
                tabs.panels.push(panel_id.to_owned());
                tabs.active = panel_id.to_owned();
                return Some(DockNode::Tabs(tabs));
            }
            let before = matches!(placement, DockPlacement::Left | DockPlacement::Top);
            let axis = if matches!(placement, DockPlacement::Left | DockPlacement::Right) {
                Axis::Horizontal
            } else {
                Axis::Vertical
            };
            let new_group = Box::new(DockNode::Tabs(group.clone()));
            let existing = Box::new(DockNode::Tabs(tabs));
            let (first, second) = if before {
                (new_group, existing)
            } else {
                (existing, new_group)
            };
            Some(DockNode::Split(DockSplit {
                id: next_node_id(),
                axis,
                ratio: 0.5,
                first,
                second,
            }))
        }
        node => Some(node),
    })
}

/// Exchanges two panels' positions (and active state).
pub fn swap_panels(layout: &DockLayout, first: &str, second: &str) -> DockLayout {
    if !contains_panel(layout, first) || !contains_panel(layout, second) {
        return layout.clone();
    }
    let replace = |value: String| {
        if value == first {
            second.to_owned()
        } else if value == second {
            first.to_owned()
        } else {
            value
        }
    };
    map_layout(layout.clone(), |node| match node {
        DockNode::Tabs(tabs) => Some(DockNode::Tabs(DockTabs {
            id: tabs.id,
            panels: tabs.panels.into_iter().map(replace).collect(),
            active: replace(tabs.active),
        })),
        node => Some(node),
    })
}

/// Sets a split's ratio, clamped to `0.01..=0.99` (non-finite becomes 0.5).
pub fn resize_split(layout: &DockLayout, split_id: &str, ratio: f64) -> DockLayout {
    map_layout(layout.clone(), |node| match node {
        DockNode::Split(mut split) if split.id == split_id => {
            split.ratio = clamp(finite(ratio, 0.5), 0.01, 0.99);
            Some(DockNode::Split(split))
        }
        node => Some(node),
    })
}

/// Replaces the rectangle of the floating window holding group `group_id`.
pub fn update_float(layout: &DockLayout, group_id: &str, rect: DockRect) -> DockLayout {
    let mut result = layout.clone();
    for window in &mut result.floating {
        if window.group.id == group_id {
            window.rect = rect;
        }
    }
    result
}

/// Clamps a rectangle inside `bounds`, at least `minimum` in size where the
/// bounds allow. Non-finite values fall back to defaults.
pub fn clamp_rect(rect: DockRect, bounds: DockSize, minimum: DockSize) -> DockRect {
    let max_width = js_max(1.0, finite(bounds.width, 800.0));
    let max_height = js_max(1.0, finite(bounds.height, 600.0));
    let width = clamp(
        finite(rect.width, 360.0),
        js_min(minimum.width, max_width),
        max_width,
    );
    let height = clamp(
        finite(rect.height, 240.0),
        js_min(minimum.height, max_height),
        max_height,
    );
    DockRect {
        x: clamp(finite(rect.x, 0.0), 0.0, max_width - width),
        y: clamp(finite(rect.y, 0.0), 0.0, max_height - height),
        width,
        height,
    }
}

type ParseResult<T> = Result<T, &'static str>;

fn number(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64).filter(|n| n.is_finite())
}

fn unique_registered<S: AsRef<str>>(registered: &[S]) -> Vec<String> {
    let mut seen = HashSet::new();
    registered
        .iter()
        .map(AsRef::as_ref)
        .filter(|id| seen.insert(*id))
        .map(str::to_owned)
        .collect()
}

struct LayoutParser<'a> {
    allowed: &'a HashSet<&'a str>,
    node_ids: HashSet<String>,
    panels: HashSet<String>,
    count: usize,
}

impl LayoutParser<'_> {
    /// `None` is an absent field (invalid); JSON `null` is an empty node.
    fn walk(&mut self, value: Option<&Value>, depth: usize) -> ParseResult<Option<DockNode>> {
        let value = value.ok_or("Invalid layout tree")?;
        if value.is_null() {
            return Ok(None);
        }
        let node = value.as_object().ok_or("Invalid layout tree")?;
        self.count += 1;
        if depth > MAX_DEPTH || self.count > MAX_NODES {
            return Err("Invalid layout tree");
        }
        let id = node
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or("Duplicate layout node")?;
        if !self.node_ids.insert(id.to_owned()) {
            return Err("Duplicate layout node");
        }
        let kind = node.get("kind").and_then(Value::as_str);
        if kind == Some("tabs") {
            let entries = node
                .get("panels")
                .and_then(Value::as_array)
                .filter(|panels| panels.len() <= MAX_PANELS_PER_GROUP)
                .ok_or("Invalid panel list")?;
            let mut ids = Vec::new();
            for entry in entries {
                let entry = entry.as_str().ok_or("Duplicate panel")?;
                if !self.panels.insert(entry.to_owned()) {
                    return Err("Duplicate panel");
                }
                if self.allowed.contains(entry) {
                    ids.push(entry.to_owned());
                }
            }
            if ids.is_empty() {
                return Ok(None);
            }
            let active = node
                .get("active")
                .and_then(Value::as_str)
                .filter(|active| ids.iter().any(|id| id == active))
                .map_or_else(|| ids[0].clone(), str::to_owned);
            return Ok(Some(DockNode::Tabs(DockTabs {
                id: id.to_owned(),
                panels: ids,
                active,
            })));
        }
        let axis = match node.get("axis").and_then(Value::as_str) {
            Some("horizontal") => Axis::Horizontal,
            Some("vertical") => Axis::Vertical,
            _ => return Err("Invalid split"),
        };
        let ratio = number(node.get("ratio"));
        let (Some("split"), Some(ratio)) = (kind, ratio) else {
            return Err("Invalid split");
        };
        let first = self.walk(node.get("first"), depth + 1)?;
        let second = self.walk(node.get("second"), depth + 1)?;
        Ok(match (first, second) {
            (None, second) => second,
            (first, None) => first,
            (Some(first), Some(second)) => Some(DockNode::Split(DockSplit {
                id: id.to_owned(),
                axis,
                ratio: clamp(ratio, 0.01, 0.99),
                first: Box::new(first),
                second: Box::new(second),
            })),
        })
    }
}

fn parse_layout(value: &Value, registered: &[String]) -> ParseResult<DockLayout> {
    let allowed: HashSet<&str> = registered.iter().map(String::as_str).collect();
    let mut parser = LayoutParser {
        allowed: &allowed,
        node_ids: HashSet::new(),
        panels: HashSet::new(),
        count: 0,
    };
    let layout = value.as_object().ok_or("Invalid layout")?;
    let floating = layout
        .get("floating")
        .and_then(Value::as_array)
        .filter(|floating| floating.len() <= MAX_FLOATING);
    let version = layout.get("version").and_then(Value::as_f64);
    let Some(floating_values) = floating.filter(|_| version == Some(1.0)) else {
        return Err("Invalid layout version");
    };
    let mut root = parser.walk(layout.get("root"), 0)?;
    let mut floating = Vec::new();
    for value in floating_values {
        let window = value.as_object().ok_or("Invalid subwindow")?;
        let group = match parser.walk(window.get("group"), 0)? {
            None => continue,
            Some(DockNode::Tabs(group)) => group,
            Some(DockNode::Split(_)) => return Err("Invalid floating group"),
        };
        let (Some(x), Some(y), Some(width), Some(height)) = (
            number(window.get("x")),
            number(window.get("y")),
            number(window.get("width")),
            number(window.get("height")),
        ) else {
            return Err("Invalid window rectangle");
        };
        let rect = clamp_rect(
            DockRect {
                x,
                y,
                width,
                height,
            },
            FLOAT_BOUNDS,
            DEFAULT_RECT_MINIMUM,
        );
        floating.push(DockFloat { rect, group });
    }
    let missing: Vec<String> = registered
        .iter()
        .filter(|id| !parser.panels.contains(id.as_str()))
        .cloned()
        .collect();
    if !missing.is_empty() {
        root = match root {
            None => Some(DockNode::Tabs(DockTabs::new(missing))),
            Some(root) => {
                let mut missing = Some(missing);
                map_node(root, &mut |node| match node {
                    DockNode::Tabs(mut tabs) if missing.is_some() => {
                        tabs.panels.extend(missing.take().unwrap_or_default());
                        Some(DockNode::Tabs(tabs))
                    }
                    node => Some(node),
                })
            }
        };
    }
    Ok(DockLayout::new(root, floating))
}

/// Validates an untrusted layout (JSON), prunes unregistered panels and adds
/// registered panels that are missing to the first docked group.
///
/// Invalid input (bad structure, duplicate node or panel ids, depth over 40,
/// more than 1000 nodes, 500 panels per group or 100 floating windows) yields
/// the normalized `fallback`, or else one tab group of all registered panels.
pub fn normalize_layout<S: AsRef<str>>(
    input: &Value,
    registered: &[S],
    fallback: Option<&DockLayout>,
) -> DockLayout {
    let registered = unique_registered(registered);
    if let Ok(layout) = parse_layout(input, &registered) {
        return layout;
    }
    // A malformed fallback also degrades to registered tabs.
    if let Some(Ok(layout)) = fallback
        .and_then(|fallback| serde_json::to_value(fallback).ok())
        .map(|value| parse_layout(&value, &registered))
    {
        return layout;
    }
    let root = (!registered.is_empty())
        .then(|| DockNode::Tabs(DockTabs::with_id("default-tabs", registered)));
    DockLayout::new(root, Vec::new())
}

/// Places every group, panel and separator. Floating windows are clamped to
/// `bounds` and stacked above the docked tree (`z_index` 10 and up).
pub fn compute_geometry(
    layout: &DockLayout,
    registrations: &[PanelMinimum],
    bounds: DockSize,
) -> DockGeometry {
    let registry: std::collections::HashMap<&str, &PanelMinimum> = registrations
        .iter()
        .map(|panel| (panel.id.as_str(), panel))
        .collect();
    let minimum = |node: &DockNode| -> DockSize {
        fn walk(
            node: &DockNode,
            registry: &std::collections::HashMap<&str, &PanelMinimum>,
        ) -> DockSize {
            match node {
                DockNode::Tabs(tabs) => {
                    let lookup =
                        |id: &String, get: fn(&PanelMinimum) -> Option<f64>, default: f64| {
                            finite(
                                registry
                                    .get(id.as_str())
                                    .copied()
                                    .and_then(get)
                                    .unwrap_or(default),
                                default,
                            )
                        };
                    DockSize {
                        width: tabs
                            .panels
                            .iter()
                            .map(|id| lookup(id, |p| p.min_width, 180.0))
                            .fold(80.0, js_max),
                        height: tabs
                            .panels
                            .iter()
                            .map(|id| lookup(id, |p| p.min_height, 100.0))
                            .fold(60.0, js_max),
                    }
                }
                DockNode::Split(split) => {
                    let a = walk(&split.first, registry);
                    let b = walk(&split.second, registry);
                    match split.axis {
                        Axis::Horizontal => DockSize {
                            width: a.width + b.width + DOCK_GAP,
                            height: js_max(a.height, b.height),
                        },
                        Axis::Vertical => DockSize {
                            width: js_max(a.width, b.width),
                            height: a.height + b.height + DOCK_GAP,
                        },
                    }
                }
            }
        }
        walk(node, &registry)
    };
    let min = layout.root.as_ref().map(&minimum).unwrap_or_default();
    let mut result = DockGeometry {
        width: js_max(bounds.width, min.width),
        height: js_max(bounds.height, min.height),
        panels: BTreeMap::new(),
        groups: Vec::new(),
        separators: Vec::new(),
    };

    fn place(
        node: &DockNode,
        rect: DockRect,
        floating: bool,
        z_index: u32,
        minimum: &dyn Fn(&DockNode) -> DockSize,
        result: &mut DockGeometry,
    ) {
        let split = match node {
            DockNode::Tabs(tabs) => {
                result.groups.push(DockGroupGeometry {
                    rect,
                    group: tabs.clone(),
                    floating,
                });
                for panel in &tabs.panels {
                    let geometry = DockPanelGeometry {
                        rect,
                        group: tabs.clone(),
                        visible: tabs.active == *panel,
                        floating,
                        z_index,
                    };
                    result.panels.insert(panel.clone(), geometry);
                }
                return;
            }
            DockNode::Split(split) => split,
        };
        let horizontal = split.axis == Axis::Horizontal;
        let span = (if horizontal { rect.width } else { rect.height }) - DOCK_GAP;
        let a = minimum(&split.first);
        let b = minimum(&split.second);
        let min_ratio = (if horizontal { a.width } else { a.height }) / span;
        let max_ratio = 1.0 - (if horizontal { b.width } else { b.height }) / span;
        let size = clamp(span * split.ratio, span * min_ratio, span * max_ratio);
        let (first, separator, second) = if horizontal {
            (
                DockRect {
                    width: size,
                    ..rect
                },
                DockRect {
                    x: rect.x + size,
                    width: DOCK_GAP,
                    ..rect
                },
                DockRect {
                    x: rect.x + size + DOCK_GAP,
                    width: span - size,
                    ..rect
                },
            )
        } else {
            (
                DockRect {
                    height: size,
                    ..rect
                },
                DockRect {
                    y: rect.y + size,
                    height: DOCK_GAP,
                    ..rect
                },
                DockRect {
                    y: rect.y + size + DOCK_GAP,
                    height: span - size,
                    ..rect
                },
            )
        };
        place(&split.first, first, floating, z_index, minimum, result);
        result.separators.push(DockSeparator {
            rect: separator,
            node: split.clone(),
            span,
            min_ratio,
            max_ratio,
        });
        place(&split.second, second, floating, z_index, minimum, result);
    }

    if let Some(root) = &layout.root {
        let rect = DockRect::new(0.0, 0.0, result.width, result.height);
        place(root, rect, false, 1, &minimum, &mut result);
    }
    for (index, window) in layout.floating.iter().enumerate() {
        let group = DockNode::Tabs(window.group.clone());
        let rect = clamp_rect(window.rect, bounds, minimum(&group));
        place(&group, rect, true, index as u32 + 10, &minimum, &mut result);
    }
    result
}

/// The default editor layout: library, 3D/2D views, objects/inspector and a
/// bottom dock, with named node ids.
pub fn create_named_slot_layout(widths: NamedSlotWidths) -> DockLayout {
    fn split(id: &str, axis: Axis, ratio: f64, first: DockNode, second: DockNode) -> DockNode {
        DockNode::Split(DockSplit {
            id: id.to_owned(),
            axis,
            ratio,
            first: Box::new(first),
            second: Box::new(second),
        })
    }
    fn tabs(panel: &str, id: &str) -> DockNode {
        DockNode::Tabs(DockTabs::with_id(id, vec![panel.to_owned()]))
    }
    let root = split(
        "bottom-split",
        Axis::Vertical,
        1.0 - widths.bottom_height / 900.0,
        split(
            "library-split",
            Axis::Horizontal,
            widths.library_width / 1440.0,
            tabs("library", "library-tabs"),
            split(
                "properties-split",
                Axis::Horizontal,
                1.0 - widths.right_dock_width / 1000.0,
                split(
                    "views-split",
                    Axis::Horizontal,
                    0.5,
                    tabs("view-3d", "view-3d-tabs"),
                    tabs("view-2d", "view-2d-tabs"),
                ),
                split(
                    "inspector-split",
                    Axis::Vertical,
                    0.38,
                    tabs("objects", "objects-tabs"),
                    tabs("inspector", "inspector-tabs"),
                ),
            ),
        ),
        tabs("bottom", "bottom-tabs"),
    );
    DockLayout::new(Some(root), Vec::new())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn tabs(id: &str, panels: &[&str], active: &str) -> DockNode {
        DockNode::Tabs(DockTabs {
            id: id.into(),
            panels: panels.iter().map(|p| p.to_string()).collect(),
            active: active.into(),
        })
    }

    pub(crate) fn initial() -> DockLayout {
        DockLayout::new(
            Some(DockNode::Split(DockSplit {
                id: "main".into(),
                axis: Axis::Horizontal,
                ratio: 0.5,
                first: Box::new(tabs("left", &["a"], "a")),
                second: Box::new(tabs("right", &["b", "c"], "b")),
            })),
            Vec::new(),
        )
    }

    fn as_split(node: &Option<DockNode>) -> &DockSplit {
        match node {
            Some(DockNode::Split(split)) => split,
            other => panic!("expected split, got {other:?}"),
        }
    }

    fn as_tabs(node: &DockNode) -> &DockTabs {
        match node {
            DockNode::Tabs(tabs) => tabs,
            other => panic!("expected tabs, got {other:?}"),
        }
    }

    const ABC: [&str; 3] = ["a", "b", "c"];

    #[test]
    fn moves_to_tabs_without_mutating_then_floats_and_redocks() {
        let layout = initial();
        let before = layout.clone();
        let tabbed = move_panel(&layout, "a", Some("b"), DockPlacement::Center, None);
        let root = as_tabs(tabbed.root.as_ref().unwrap());
        assert_eq!(root.panels, ["b", "c", "a"]);
        assert_eq!(root.active, "a");
        assert_eq!(layout, before);

        let floating = move_panel(
            &tabbed,
            "a",
            None,
            DockPlacement::Float,
            Some(DockRect::new(30.0, 40.0, 300.0, 200.0)),
        );
        assert_eq!(floating.floating[0].group.panels, ["a"]);
        assert_eq!(floating.floating[0].rect.x, 30.0);

        let docked = move_panel(&floating, "a", Some("b"), DockPlacement::Left, None);
        assert!(docked.floating.is_empty());
        let split = as_split(&docked.root);
        assert_eq!(split.axis, Axis::Horizontal);
        assert_eq!(as_tabs(&split.first).panels, ["a"]);
        assert_eq!(as_tabs(&split.second).panels, ["b", "c"]);
    }

    #[test]
    fn swaps_viewports_and_keeps_unrelated_tabs() {
        let swapped = swap_panels(&initial(), "a", "b");
        let split = as_split(&swapped.root);
        assert_eq!(
            as_tabs(&split.first),
            &DockTabs {
                id: "left".into(),
                panels: vec!["b".into()],
                active: "b".into()
            }
        );
        let second = as_tabs(&split.second);
        assert_eq!(second.panels, ["a", "c"]);
        assert_eq!(second.active, "a");
    }

    #[test]
    fn rejects_cycles_duplicate_ids_unknown_versions_and_nonfinite_geometry() {
        let initial = initial();
        // JSON values cannot form cycles; the bounded depth guards runaway nesting instead.
        let mut deep = json!({ "kind": "tabs", "id": "leaf", "panels": ["a"], "active": "a" });
        for depth in 0..45 {
            deep = json!({ "kind": "split", "id": format!("s{depth}"), "axis": "horizontal", "ratio": 0.5, "first": deep, "second": null });
        }
        assert_eq!(
            normalize_layout(
                &json!({ "version": 1, "root": deep, "floating": [] }),
                &ABC,
                Some(&initial)
            ),
            initial
        );
        // A reused subtree repeats its node ids.
        let shared = serde_json::to_value(&initial.root).unwrap();
        let repeated = json!({ "kind": "split", "id": "cycle", "axis": "horizontal", "ratio": 0.5, "first": shared, "second": shared });
        assert_eq!(
            normalize_layout(
                &json!({ "version": 1, "root": repeated, "floating": [] }),
                &ABC,
                Some(&initial)
            ),
            initial
        );

        let mut version = serde_json::to_value(&initial).unwrap();
        version["version"] = json!(99);
        assert_eq!(normalize_layout(&version, &ABC, Some(&initial)), initial);

        let duplicate = json!({ "version": 1, "root": { "kind": "tabs", "id": "t", "panels": ["a", "a"], "active": "a" }, "floating": [] });
        assert_eq!(normalize_layout(&duplicate, &ABC, Some(&initial)), initial);

        let rect = DockRect::new(f64::INFINITY, -400.0, f64::NAN, 9999.0);
        assert_eq!(
            clamp_rect(
                rect,
                DockSize {
                    width: 500.0,
                    height: 400.0
                },
                DEFAULT_RECT_MINIMUM
            ),
            DockRect::new(0.0, 0.0, 360.0, 400.0)
        );
    }

    #[test]
    fn removes_missing_registrations_and_adds_new_panels() {
        let restored = normalize_layout(
            &serde_json::to_value(initial()).unwrap(),
            &["a", "d"],
            Some(&initial()),
        );
        let root = as_tabs(restored.root.as_ref().unwrap());
        assert_eq!(root.panels, ["a", "d"]);
        assert_eq!(root.active, "a");
    }

    #[test]
    fn respects_minima_and_provides_a_scrollable_minimum_canvas() {
        let panel = |id: &str, w: f64, h: f64| PanelMinimum {
            id: id.into(),
            min_width: Some(w),
            min_height: Some(h),
        };
        let panels = [
            panel("a", 200.0, 100.0),
            panel("b", 300.0, 100.0),
            panel("c", 100.0, 100.0),
        ];
        let geometry = compute_geometry(
            &resize_split(&initial(), "main", 0.01),
            &panels,
            DockSize {
                width: 1000.0,
                height: 600.0,
            },
        );
        assert_eq!(geometry.panels["a"].rect.width, 200.0);
        let narrow = compute_geometry(
            &initial(),
            &panels,
            DockSize {
                width: 200.0,
                height: 80.0,
            },
        );
        assert_eq!(narrow.width, 506.0);
        assert_eq!(narrow.panels["b"].rect.width, 300.0);
        assert_eq!(narrow.height, 100.0);
    }

    #[test]
    fn json_shape_matches_the_react_shell() {
        let react = json!({
            "version": 1,
            "root": { "kind": "split", "id": "main", "axis": "horizontal", "ratio": 0.5,
                "first": { "kind": "tabs", "id": "left", "panels": ["a"], "active": "a" },
                "second": { "kind": "tabs", "id": "right", "panels": ["b", "c"], "active": "b" } },
            "floating": [{ "x": 10, "y": 20, "width": 300, "height": 200, "group": { "kind": "tabs", "id": "f", "panels": ["d"], "active": "d" } }]
        });
        let layout: DockLayout = serde_json::from_value(react.clone()).unwrap();
        assert_eq!(layout.root, initial().root);
        assert_eq!(
            layout.floating[0].rect,
            DockRect::new(10.0, 20.0, 300.0, 200.0)
        );
        let saved = serde_json::to_value(&layout).unwrap();
        assert_eq!(saved["root"]["kind"], "split");
        assert_eq!(saved["root"]["first"]["kind"], "tabs");
        assert_eq!(saved["floating"][0]["group"]["kind"], "tabs");
        assert_eq!(saved["floating"][0]["x"], 10.0);
        assert_eq!(serde_json::from_value::<DockLayout>(saved).unwrap(), layout);
        assert_eq!(
            normalize_layout(&react, &["a", "b", "c", "d"], None),
            layout
        );
    }

    #[test]
    fn edits_layouts() {
        let layout = initial();
        let removed = remove_panel(&layout, "a");
        assert_eq!(removed.root, Some(tabs("right", &["b", "c"], "b")));
        let removed = remove_panel(&layout, "b");
        assert_eq!(as_tabs(&as_split(&removed.root).second).active, "c");
        let activated = activate_panel(&layout, "c");
        assert_eq!(as_tabs(&as_split(&activated.root).second).active, "c");
        assert_eq!(panel_ids(&layout), ["a", "b", "c"]);

        let edge = move_panel(&layout, "c", Some("a"), DockPlacement::Bottom, None);
        let first = as_split(&edge.root).first.as_ref();
        let DockNode::Split(inner) = first else {
            panic!("expected split")
        };
        assert_eq!(inner.axis, Axis::Vertical);
        assert_eq!(as_tabs(&inner.second).panels, ["c"]);

        assert_eq!(
            move_panel(&layout, "a", Some("missing"), DockPlacement::Center, None),
            layout
        );
        assert_eq!(
            move_panel(&layout, "a", Some("a"), DockPlacement::Center, None),
            layout
        );
        assert_eq!(resize_split(&layout, "main", f64::NAN), layout);
        assert_eq!(
            as_split(&resize_split(&layout, "main", 5.0).root).ratio,
            0.99
        );

        let floated = move_panel(&layout, "c", None, DockPlacement::Float, None);
        assert_eq!(
            floated.floating[0].rect,
            DockRect::new(60.0, 60.0, 420.0, 300.0)
        );
        let group = floated.floating[0].group.id.clone();
        let moved = update_float(&floated, &group, DockRect::new(1.0, 2.0, 3.0, 4.0));
        assert_eq!(moved.floating[0].rect, DockRect::new(1.0, 2.0, 3.0, 4.0));
        // Edge docking beside a floating window joins the main tree.
        let beside = move_panel(&floated, "a", Some("c"), DockPlacement::Right, None);
        assert_eq!(beside.floating.len(), 1);
        assert_eq!(as_tabs(&as_split(&beside.root).second).panels, ["a"]);
        let into = move_panel(&floated, "a", Some("c"), DockPlacement::Center, None);
        assert_eq!(into.floating[0].group.panels, ["c", "a"]);
    }

    #[test]
    fn falls_back_to_registered_tabs() {
        let layout = normalize_layout(&json!("nonsense"), &["a", "b", "a"], None);
        assert_eq!(layout.root, Some(tabs("default-tabs", &["a", "b"], "a")));
        assert_eq!(
            normalize_layout(&Value::Null, &[] as &[&str], None),
            DockLayout::default()
        );
        let recovered = normalize_layout(
            &json!({ "version": 1, "root": null, "floating": [] }),
            &["x"],
            None,
        );
        assert_eq!(as_tabs(recovered.root.as_ref().unwrap()).panels, ["x"]);
    }

    #[test]
    fn floats_are_validated_and_stacked() {
        let input = json!({ "version": 1, "root": { "kind": "tabs", "id": "t", "panels": ["a"], "active": "a" },
            "floating": [{ "x": -5, "y": 0, "width": 99999, "height": 50, "group": { "kind": "tabs", "id": "f", "panels": ["b"], "active": "b" } }] });
        let layout = normalize_layout(&input, &["a", "b"], None);
        assert_eq!(
            layout.floating[0].rect,
            DockRect::new(0.0, 0.0, 16384.0, 100.0)
        );
        let geometry = compute_geometry(
            &layout,
            &[],
            DockSize {
                width: 800.0,
                height: 600.0,
            },
        );
        assert_eq!(geometry.panels["a"].z_index, 1);
        assert!(geometry.panels["b"].floating);
        assert_eq!(geometry.panels["b"].z_index, 10);
        assert_eq!(geometry.panels["b"].rect.width, 800.0);
        let split_group = json!({ "version": 1, "root": null, "floating": [{ "x": 0, "y": 0, "width": 1, "height": 1,
            "group": { "kind": "split", "id": "s", "axis": "vertical", "ratio": 0.5,
                "first": { "kind": "tabs", "id": "x", "panels": ["a"], "active": "a" },
                "second": { "kind": "tabs", "id": "y", "panels": ["b"], "active": "b" } } }] });
        assert_eq!(
            normalize_layout(&split_group, &["a", "b"], None).root,
            Some(tabs("default-tabs", &["a", "b"], "a"))
        );
    }

    #[test]
    fn named_slot_layout_has_every_slot() {
        let layout = create_named_slot_layout(NamedSlotWidths::default());
        assert_eq!(
            panel_ids(&layout),
            [
                "library",
                "view-3d",
                "view-2d",
                "objects",
                "inspector",
                "bottom"
            ]
        );
        let geometry = compute_geometry(
            &layout,
            &[],
            DockSize {
                width: 1440.0,
                height: 900.0,
            },
        );
        assert_eq!(geometry.separators.len(), 5);
        assert!(geometry.panels.values().all(|panel| panel.visible));
    }
}
