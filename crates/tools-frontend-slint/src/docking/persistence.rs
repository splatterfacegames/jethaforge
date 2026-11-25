//! Saved layout library, ported from `packages/ui/src/docking/persistence.ts`.
//!
//! The library is stored as a JSON string under the `library` key of a
//! per-app, per-workspace, per-window preference namespace, in the same format
//! as the React shell.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;

use super::model::{DockLayout, normalize_layout};
use crate::preferences::{PreferenceError, PreferenceStore, PreferenceValue, PreferenceValues};

/// Values key holding the dismissed onboarding-hint flag beside the layout library.
pub const DOCKING_HINTS_DISMISSED_KEY: &str = "dockingHintsDismissed";
/// Values key holding the serialized layout library.
pub const LIBRARY_KEY: &str = "library";

const MAX_NAMED_LAYOUTS: usize = 100;
const MAX_NAME_LENGTH: usize = 80;

/// Stable project and window identity supplied by a window host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersistenceScope {
    pub workspace_id: String,
    pub window_id: String,
}

/// Where and how an application's layouts are stored.
#[derive(Clone, Default)]
pub struct DockingRegistration {
    pub app_id: String,
    /// Stable project/workspace scope; defaults to the host scope, then `default`.
    pub workspace_id: Option<String>,
    /// Stable window scope; defaults to the host scope, then `main`.
    pub window_id: Option<String>,
    /// Preference version; defaults to 1.
    pub version: Option<u32>,
    /// Without a store, loads return the fallback and saves do nothing.
    pub preference_store: Option<Arc<dyn PreferenceStore>>,
    /// The window host's persistence scope, if any.
    pub host_scope: Option<PersistenceScope>,
    /// Report a generic warning when stored layouts name unavailable panels.
    pub report_unknown_panels: bool,
}

impl DockingRegistration {
    pub fn new(app_id: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            ..Self::default()
        }
    }
}

/// The current layout plus named layouts; `selected` is a key of `layouts` or empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockLayoutLibrary {
    pub current: DockLayout,
    pub selected: String,
    pub layouts: BTreeMap<String, DockLayout>,
}

impl DockLayoutLibrary {
    /// A library holding only `current`.
    pub fn empty(current: DockLayout) -> Self {
        Self {
            current,
            selected: String::new(),
            layouts: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
pub enum LayoutLoadError {
    Preferences(PreferenceError),
    Json(serde_json::Error),
    InvalidFormat,
    UnsupportedVersion,
    InvalidLayout,
    /// Not fatal: the library loaded, but unavailable panels were dropped.
    UnknownPanels,
}

impl fmt::Display for LayoutLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Preferences(error) => fmt::Display::fmt(error, f),
            Self::Json(error) => fmt::Display::fmt(error, f),
            Self::InvalidFormat => f.write_str("Saved layouts have an invalid format."),
            Self::UnsupportedVersion => f.write_str("Saved layouts have an unsupported version."),
            Self::InvalidLayout => f.write_str("Saved layouts contain an invalid layout."),
            Self::UnknownPanels => f.write_str(
                "Some saved panels are unavailable and were restored to the current registration.",
            ),
        }
    }
}

impl std::error::Error for LayoutLoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Preferences(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

/// The result of [`load_layout_library`]. On a fatal error `library` holds the fallback.
#[derive(Debug)]
pub struct LoadedLayoutLibrary {
    pub library: DockLayoutLibrary,
    pub error: Option<LayoutLoadError>,
    pub hints_dismissed: bool,
}

/// `encodeURIComponent`.
fn encode_uri_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `<appId>:layouts:<workspace>:<window>`, with the scope parts URI-encoded.
pub fn layout_preference_namespace(registration: &DockingRegistration) -> String {
    let scope = registration.host_scope.as_ref();
    let workspace = registration
        .workspace_id
        .as_deref()
        .or(scope.map(|s| s.workspace_id.as_str()))
        .unwrap_or("default");
    let window = registration
        .window_id
        .as_deref()
        .or(scope.map(|s| s.window_id.as_str()))
        .unwrap_or("main");
    format!(
        "{}:layouts:{}:{}",
        registration.app_id,
        encode_uri_component(workspace),
        encode_uri_component(window)
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Inspection {
    valid: bool,
    unknown: bool,
}

struct Inspector<'a> {
    allowed: &'a HashSet<&'a str>,
    node_ids: HashSet<&'a str>,
    panels: HashSet<&'a str>,
    count: usize,
    unknown: bool,
}

impl<'a> Inspector<'a> {
    fn walk(&mut self, value: Option<&'a Value>, depth: usize) -> Result<(), ()> {
        let value = value.ok_or(())?;
        if value.is_null() {
            return Ok(());
        }
        let node = value.as_object().ok_or(())?;
        self.count += 1;
        if depth > 40 || self.count > 1000 {
            return Err(());
        }
        let id = node
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or(())?;
        if !self.node_ids.insert(id) {
            return Err(());
        }
        let kind = node.get("kind").and_then(Value::as_str);
        if kind == Some("tabs") {
            let panels = node
                .get("panels")
                .and_then(Value::as_array)
                .filter(|p| p.len() <= 500)
                .ok_or(())?;
            for panel in panels {
                let panel = panel.as_str().ok_or(())?;
                if !self.panels.insert(panel) {
                    return Err(());
                }
                self.unknown |= !self.allowed.contains(panel);
            }
            let active = node.get("active").and_then(Value::as_str).ok_or(())?;
            return if panels.iter().any(|p| p.as_str() == Some(active)) {
                Ok(())
            } else {
                Err(())
            };
        }
        let axis_ok = matches!(
            node.get("axis").and_then(Value::as_str),
            Some("horizontal" | "vertical")
        );
        let ratio_ok = node
            .get("ratio")
            .and_then(Value::as_f64)
            .is_some_and(f64::is_finite);
        if kind != Some("split") || !axis_ok || !ratio_ok {
            return Err(());
        }
        self.walk(node.get("first"), depth + 1)?;
        self.walk(node.get("second"), depth + 1)
    }

    fn layout(&mut self, input: Option<&'a Value>) -> Result<(), ()> {
        let layout = input.and_then(Value::as_object).ok_or(())?;
        let version = layout.get("version").and_then(Value::as_f64);
        let floating = layout
            .get("floating")
            .and_then(Value::as_array)
            .filter(|f| f.len() <= 100);
        let Some(floating) = floating.filter(|_| version == Some(1.0)) else {
            return Err(());
        };
        self.walk(layout.get("root"), 0)?;
        for entry in floating {
            let window = entry.as_object().ok_or(())?;
            self.walk(window.get("group"), 0)?;
            let group_is_tabs = window
                .get("group")
                .and_then(|g| g.get("kind"))
                .and_then(Value::as_str)
                == Some("tabs");
            let rect_ok = ["x", "y", "width", "height"].iter().all(|key| {
                window
                    .get(*key)
                    .and_then(Value::as_f64)
                    .is_some_and(f64::is_finite)
            });
            if !group_is_tabs || !rect_ok {
                return Err(());
            }
        }
        Ok(())
    }
}

/// Strict validation of a stored layout (an absent or unknown `active` is
/// invalid here), and whether it names panels outside `registered`.
fn inspect_stored_layout(input: Option<&Value>, registered: &[String]) -> Inspection {
    let allowed: HashSet<&str> = registered.iter().map(String::as_str).collect();
    let mut inspector = Inspector {
        allowed: &allowed,
        node_ids: HashSet::new(),
        panels: HashSet::new(),
        count: 0,
        unknown: false,
    };
    match inspector.layout(input) {
        Ok(()) => Inspection {
            valid: true,
            unknown: inspector.unknown,
        },
        Err(()) => Inspection {
            valid: false,
            unknown: false,
        },
    }
}

fn is_reserved_name(name: &str) -> bool {
    name.trim().is_empty()
        || name.encode_utf16().count() > MAX_NAME_LENGTH
        || matches!(name, "__proto__" | "constructor" | "prototype")
}

fn parse_library(
    registration: &DockingRegistration,
    values: &PreferenceValues,
    panels: &[String],
    fallback: &DockLayout,
) -> Result<(DockLayoutLibrary, bool), LayoutLoadError> {
    let raw = match values.get(LIBRARY_KEY) {
        None => return Ok((DockLayoutLibrary::empty(fallback.clone()), false)),
        Some(PreferenceValue::String(raw)) => raw,
        Some(_) => return Err(LayoutLoadError::InvalidFormat),
    };
    let data: Value = serde_json::from_str(raw).map_err(LayoutLoadError::Json)?;
    let stored = data
        .as_object()
        .filter(|d| d.get("version").and_then(Value::as_f64) == Some(1.0));
    let stored = stored.ok_or(LayoutLoadError::UnsupportedVersion)?;
    let current = stored.get("current");
    if current.is_some() && !inspect_stored_layout(current, panels).valid {
        return Err(LayoutLoadError::InvalidLayout);
    }
    let mut layouts = BTreeMap::new();
    let mut unknown_panels = false;
    if let Some(stored_layouts) = stored.get("layouts").and_then(Value::as_object) {
        for (name, layout) in stored_layouts.iter().take(MAX_NAMED_LAYOUTS) {
            if is_reserved_name(name) {
                continue;
            }
            let inspected = inspect_stored_layout(Some(layout), panels);
            if !inspected.valid {
                return Err(LayoutLoadError::InvalidLayout);
            }
            unknown_panels |= registration.report_unknown_panels && inspected.unknown;
            layouts.insert(
                name.clone(),
                normalize_layout(layout, panels, Some(fallback)),
            );
        }
    }
    unknown_panels |=
        registration.report_unknown_panels && inspect_stored_layout(current, panels).unknown;
    let current = normalize_layout(current.unwrap_or(&Value::Null), panels, Some(fallback));
    let selected = stored
        .get("selected")
        .and_then(Value::as_str)
        .filter(|selected| layouts.contains_key(*selected))
        .unwrap_or_default()
        .to_owned();
    Ok((
        DockLayoutLibrary {
            current,
            selected,
            layouts,
        },
        unknown_panels,
    ))
}

/// Loads and validates the saved library. Stored layouts are normalized against
/// `panels`; any structural problem returns `fallback` with an error.
pub fn load_layout_library<S: AsRef<str>>(
    registration: &DockingRegistration,
    panels: &[S],
    fallback: &DockLayout,
) -> LoadedLayoutLibrary {
    let empty = || DockLayoutLibrary::empty(fallback.clone());
    let Some(store) = &registration.preference_store else {
        return LoadedLayoutLibrary {
            library: empty(),
            error: None,
            hints_dismissed: false,
        };
    };
    let values = match store.read(
        &layout_preference_namespace(registration),
        registration.version.unwrap_or(1),
    ) {
        Ok(values) => values,
        Err(error) => {
            return LoadedLayoutLibrary {
                library: empty(),
                error: Some(LayoutLoadError::Preferences(error)),
                hints_dismissed: false,
            };
        }
    };
    let hints_dismissed =
        values.get(DOCKING_HINTS_DISMISSED_KEY) == Some(&PreferenceValue::Bool(true));
    let panels: Vec<String> = panels.iter().map(|p| p.as_ref().to_owned()).collect();
    match parse_library(registration, &values, &panels, fallback) {
        Ok((library, unknown)) => LoadedLayoutLibrary {
            library,
            error: unknown.then_some(LayoutLoadError::UnknownPanels),
            hints_dismissed,
        },
        Err(error) => LoadedLayoutLibrary {
            library: empty(),
            error: Some(error),
            hints_dismissed,
        },
    }
}

#[derive(Serialize)]
struct StoredLibrary<'a> {
    version: u32,
    current: &'a DockLayout,
    selected: &'a str,
    layouts: &'a BTreeMap<String, DockLayout>,
}

/// Serializes the library as the React shell does: `{"version":1,"current",..}`.
pub fn library_to_json(library: &DockLayoutLibrary) -> String {
    let stored = StoredLibrary {
        version: 1,
        current: &library.current,
        selected: &library.selected,
        layouts: &library.layouts,
    };
    serde_json::to_string(&stored).expect("layout library serializes")
}

/// Saves the library (and the hints flag when set). Without a store this does nothing.
pub fn save_layout_library(
    registration: &DockingRegistration,
    library: &DockLayoutLibrary,
    hints_dismissed: bool,
) -> Result<(), PreferenceError> {
    let Some(store) = &registration.preference_store else {
        return Ok(());
    };
    let mut values = PreferenceValues::from([(
        LIBRARY_KEY.to_owned(),
        PreferenceValue::String(library_to_json(library)),
    )]);
    if hints_dismissed {
        values.insert(
            DOCKING_HINTS_DISMISSED_KEY.to_owned(),
            PreferenceValue::Bool(true),
        );
    }
    store.write(
        &layout_preference_namespace(registration),
        registration.version.unwrap_or(1),
        &values,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docking::model::tests::initial;
    use crate::docking::model::{DockNode, DockTabs};
    use crate::preferences::{JsonFilePreferenceStore, MemoryPreferenceStore};
    use serde_json::json;

    const ABC: [&str; 3] = ["a", "b", "c"];

    fn registration(app_id: &str, store: &Arc<MemoryPreferenceStore>) -> DockingRegistration {
        DockingRegistration {
            preference_store: Some(store.clone()),
            ..DockingRegistration::new(app_id)
        }
    }

    fn editing_library() -> DockLayoutLibrary {
        DockLayoutLibrary {
            current: initial(),
            selected: "Editing".into(),
            layouts: BTreeMap::from([("Editing".into(), initial())]),
        }
    }

    fn write_library(store: &MemoryPreferenceStore, namespace: &str, library: Value) {
        let values = PreferenceValues::from([(
            LIBRARY_KEY.to_owned(),
            PreferenceValue::String(library.to_string()),
        )]);
        store.write(namespace, 1, &values).unwrap();
    }

    fn root_tabs(layout: &DockLayout) -> &DockTabs {
        match &layout.root {
            Some(DockNode::Tabs(tabs)) => tabs,
            other => panic!("expected tabs, got {other:?}"),
        }
    }

    #[test]
    fn persists_named_layouts_in_an_application_namespace_and_validates_reloads() {
        let store = Arc::new(MemoryPreferenceStore::new());
        save_layout_library(&registration("one", &store), &editing_library(), false).unwrap();
        let loaded = load_layout_library(&registration("one", &store), &ABC, &initial());
        assert_eq!(loaded.library.layouts["Editing"], initial());
        assert!(loaded.error.is_none());
        assert!(
            load_layout_library(&registration("two", &store), &ABC, &initial())
                .library
                .layouts
                .is_empty()
        );

        let values =
            PreferenceValues::from([(LIBRARY_KEY.to_owned(), PreferenceValue::from("{bad json"))]);
        store.write("one:layouts:default:main", 1, &values).unwrap();
        let broken = load_layout_library(&registration("one", &store), &ABC, &initial());
        assert_eq!(broken.library.current, initial());
        assert!(matches!(broken.error, Some(LayoutLoadError::Json(_))));
    }

    #[test]
    fn isolates_saved_layouts_by_project_and_window_with_one_shared_store() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let main = DockingRegistration {
            workspace_id: Some("project-a".into()),
            window_id: Some("main".into()),
            ..registration("shared-app", &store)
        };
        save_layout_library(&main, &editing_library(), false).unwrap();
        let child = DockingRegistration {
            window_id: Some("child".into()),
            ..main.clone()
        };
        assert!(
            load_layout_library(&child, &ABC, &initial())
                .library
                .layouts
                .is_empty()
        );
        let other = DockingRegistration {
            workspace_id: Some("project-b".into()),
            ..main.clone()
        };
        assert!(
            load_layout_library(&other, &ABC, &initial())
                .library
                .layouts
                .is_empty()
        );
        assert_eq!(
            load_layout_library(&main, &ABC, &initial())
                .library
                .selected,
            "Editing"
        );
    }

    #[test]
    fn uses_host_project_and_window_identity_as_the_default_scope() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let hosted = DockingRegistration {
            host_scope: Some(PersistenceScope {
                workspace_id: "host-project".into(),
                window_id: "host-window".into(),
            }),
            ..registration("shared-app", &store)
        };
        let owned = DockLayoutLibrary {
            current: initial(),
            selected: "Owned".into(),
            layouts: BTreeMap::from([("Owned".into(), initial())]),
        };
        save_layout_library(&hosted, &owned, false).unwrap();
        let explicit = DockingRegistration {
            workspace_id: Some("host-project".into()),
            window_id: Some("host-window".into()),
            ..registration("shared-app", &store)
        };
        assert_eq!(
            load_layout_library(&explicit, &["a"], &initial())
                .library
                .selected,
            "Owned"
        );
        assert!(
            load_layout_library(&registration("shared-app", &store), &["a"], &initial())
                .library
                .layouts
                .is_empty()
        );
    }

    #[test]
    fn reports_a_generic_opt_in_warning_for_unknown_panels() {
        let store = Arc::new(MemoryPreferenceStore::new());
        write_library(
            &store,
            "warn:layouts:default:main",
            json!({ "version": 1,
                "current": { "version": 1, "root": { "kind": "tabs", "id": "current", "panels": ["a", "orphan-current"], "active": "orphan-current" }, "floating": [] },
                "selected": "Saved",
                "layouts": { "Saved": { "version": 1, "root": { "kind": "tabs", "id": "saved", "panels": ["orphan-saved", "a"], "active": "orphan-saved" }, "floating": [] } } }),
        );
        let reporting = DockingRegistration {
            report_unknown_panels: true,
            ..registration("warn", &store)
        };
        let result = load_layout_library(&reporting, &["a"], &initial());
        assert_eq!(root_tabs(&result.library.current).panels, ["a"]);
        assert_eq!(root_tabs(&result.library.layouts["Saved"]).panels, ["a"]);
        let message = result.error.unwrap().to_string();
        assert_eq!(
            message,
            "Some saved panels are unavailable and were restored to the current registration."
        );
        assert!(!message.contains("orphan"));
    }

    #[test]
    fn keeps_unknown_panel_recovery_silent_by_default() {
        let store = Arc::new(MemoryPreferenceStore::new());
        write_library(
            &store,
            "silent:layouts:default:main",
            json!({ "version": 1, "current": { "version": 1, "root": { "kind": "tabs", "id": "current", "panels": ["a", "orphan"], "active": "orphan" }, "floating": [] }, "selected": "", "layouts": {} }),
        );
        assert!(
            load_layout_library(&registration("silent", &store), &["a"], &initial())
                .error
                .is_none()
        );
    }

    #[test]
    fn returns_defaults_and_an_error_for_a_structurally_corrupt_layout() {
        let store = Arc::new(MemoryPreferenceStore::new());
        write_library(
            &store,
            "corrupt:layouts:default:main",
            json!({ "version": 1, "current": { "version": 1, "root": { "kind": "tabs", "id": "bad", "panels": ["a", "a"], "active": "a" }, "floating": [] }, "selected": "", "layouts": {} }),
        );
        let reporting = DockingRegistration {
            report_unknown_panels: true,
            ..registration("corrupt", &store)
        };
        let result = load_layout_library(&reporting, &["a"], &initial());
        assert_eq!(result.library, DockLayoutLibrary::empty(initial()));
        assert_eq!(
            result.error.unwrap().to_string(),
            "Saved layouts contain an invalid layout."
        );
    }

    #[test]
    fn returns_defaults_and_an_error_for_an_invalid_stored_active_tab() {
        for (label, active) in [
            ("non-string", Some(json!(1))),
            ("missing", None),
            ("unknown", Some(json!("missing"))),
        ] {
            let store = Arc::new(MemoryPreferenceStore::new());
            let mut tabs = json!({ "kind": "tabs", "id": "tabs", "panels": ["a"] });
            if let Some(active) = active {
                tabs["active"] = active;
            }
            let app = format!("active-{label}");
            write_library(
                &store,
                &format!("{app}:layouts:default:main"),
                json!({ "version": 1, "current": { "version": 1, "root": tabs, "floating": [] }, "selected": "", "layouts": {} }),
            );
            let result = load_layout_library(&registration(&app, &store), &["a"], &initial());
            assert_eq!(
                result.library,
                DockLayoutLibrary::empty(initial()),
                "{label}"
            );
            assert_eq!(
                result.error.unwrap().to_string(),
                "Saved layouts contain an invalid layout.",
                "{label}"
            );
        }
    }

    #[test]
    fn rejects_invalid_library_formats_and_versions() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let namespace = "fmt:layouts:default:main";
        store
            .write(
                namespace,
                1,
                &PreferenceValues::from([(LIBRARY_KEY.to_owned(), PreferenceValue::Number(3.0))]),
            )
            .unwrap();
        let result = load_layout_library(&registration("fmt", &store), &ABC, &initial());
        assert_eq!(
            result.error.unwrap().to_string(),
            "Saved layouts have an invalid format."
        );
        for library in [json!({ "version": 2 }), json!([1]), json!(null)] {
            write_library(&store, namespace, library);
            let result = load_layout_library(&registration("fmt", &store), &ABC, &initial());
            assert_eq!(
                result.error.unwrap().to_string(),
                "Saved layouts have an unsupported version."
            );
            assert_eq!(result.library, DockLayoutLibrary::empty(initial()));
        }
        store.write_raw(namespace, 1, "{\"library\": null}");
        let result = load_layout_library(&registration("fmt", &store), &ABC, &initial());
        assert!(matches!(
            result.error,
            Some(LayoutLoadError::Preferences(PreferenceError::InvalidFormat))
        ));
        // Absent data and a missing store both yield the fallback without error.
        store.write(namespace, 1, &PreferenceValues::new()).unwrap();
        assert!(
            load_layout_library(&registration("fmt", &store), &ABC, &initial())
                .error
                .is_none()
        );
        let unstored = load_layout_library(&DockingRegistration::new("fmt"), &ABC, &initial());
        assert!(
            unstored.error.is_none() && unstored.library == DockLayoutLibrary::empty(initial())
        );
        assert!(
            save_layout_library(&DockingRegistration::new("fmt"), &editing_library(), true).is_ok()
        );
    }

    #[test]
    fn skips_reserved_names_and_unknown_selection() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let layout = serde_json::to_value(initial()).unwrap();
        let long = "x".repeat(81);
        let mut layouts = serde_json::Map::new();
        for name in [" ", "__proto__", long.as_str(), "Kept"] {
            layouts.insert(name.to_owned(), layout.clone());
        }
        write_library(
            &store,
            "names:layouts:default:main",
            json!({ "version": 1, "current": layout, "selected": "__proto__", "layouts": layouts }),
        );
        let result = load_layout_library(&registration("names", &store), &ABC, &initial());
        assert!(result.error.is_none());
        assert_eq!(result.library.layouts.keys().collect::<Vec<_>>(), ["Kept"]);
        assert_eq!(result.library.selected, "");
    }

    #[test]
    fn round_trips_hints_and_react_format_through_a_json_file_store() {
        let dir = std::env::temp_dir().join(format!("jf-dock-persist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Arc::new(JsonFilePreferenceStore::new(&dir));
        let reg = DockingRegistration {
            preference_store: Some(store.clone()),
            workspace_id: Some("proj/ä b".into()),
            ..DockingRegistration::new("atelier")
        };
        assert_eq!(
            layout_preference_namespace(&reg),
            "atelier:layouts:proj%2F%C3%A4%20b:main"
        );
        save_layout_library(&reg, &editing_library(), true).unwrap();
        let loaded = load_layout_library(&reg, &ABC, &DockLayout::default());
        assert!(loaded.error.is_none());
        assert!(loaded.hints_dismissed);
        assert_eq!(loaded.library, editing_library());

        let raw = store.read(&layout_preference_namespace(&reg), 1).unwrap();
        let PreferenceValue::String(text) = &raw[LIBRARY_KEY] else {
            panic!("library is a string")
        };
        let stored: Value = serde_json::from_str(text).unwrap();
        assert_eq!(stored["version"], 1);
        assert_eq!(stored["current"]["root"]["kind"], "split");
        assert_eq!(
            stored["layouts"]["Editing"]["root"]["second"]["panels"],
            json!(["b", "c"])
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
