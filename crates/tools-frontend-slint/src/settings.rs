//! The shared settings screen, after `settings.ts` and SettingsScreen.tsx.
//!
//! An app registers its settings ([`SettingsRegistration`]); device and
//! operator values persist in a [`PreferenceStore`] under the app id and
//! version, project and document values go to the app's save handler. The
//! [`SettingsController`] keeps the draft, validates and saves it, and
//! publishes what the Slint `SettingsScreen` shows.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use crate::preferences::{PreferenceStore, PreferenceValue, PreferenceValues};
use crate::runtime::contains_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingScope {
    Device,
    Operator,
    Project,
    Document,
}

impl SettingScope {
    fn is_preference(self) -> bool {
        matches!(self, Self::Device | Self::Operator)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingKind {
    Boolean {
        default: bool,
    },
    Text {
        default: String,
        placeholder: Option<String>,
    },
    Number {
        default: f64,
        min: f64,
        max: f64,
        step: Option<f64>,
    },
    /// `(value, label)` pairs.
    Choice {
        default: String,
        choices: Vec<(String, String)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingField {
    pub id: String,
    pub label: String,
    pub description: Option<String>,
    pub scope: SettingScope,
    pub kind: SettingKind,
}

impl SettingField {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        scope: SettingScope,
        kind: SettingKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: None,
            scope,
            kind,
        }
    }
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
    fn matches(&self, query: &str) -> bool {
        let query = query.trim();
        contains_text(&self.label, query)
            || self
                .description
                .as_deref()
                .is_some_and(|description| contains_text(description, query))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsCategory {
    pub id: String,
    pub label: String,
    pub description: Option<String>,
    pub fields: Vec<SettingField>,
}

/// Project and document values handed to the app on save.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SemanticValues {
    pub project: PreferenceValues,
    pub document: PreferenceValues,
}

pub type SaveHandler = Rc<dyn Fn(&SemanticValues) -> Result<(), String>>;

/// Lets the host reflect a value at once, such as the theme while it is edited.
#[derive(Clone)]
pub struct AppearanceBinding {
    pub field_id: String,
    pub on_value_change: Rc<dyn Fn(&str)>,
}

#[derive(Clone)]
pub struct SettingsRegistration {
    /// Stable namespace for stored values.
    pub app_id: String,
    pub version: u32,
    pub categories: Vec<SettingsCategory>,
    pub store: Option<Arc<dyn PreferenceStore>>,
    /// Required when project or document fields should be saved.
    pub on_save: Option<SaveHandler>,
    pub appearance: Option<AppearanceBinding>,
}

impl fmt::Debug for SettingsRegistration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingsRegistration")
            .field("app_id", &self.app_id)
            .field("version", &self.version)
            .field("categories", &self.categories)
            .finish_non_exhaustive()
    }
}

impl SettingsRegistration {
    pub fn new(app_id: impl Into<String>, version: u32, categories: Vec<SettingsCategory>) -> Self {
        Self {
            app_id: app_id.into(),
            version,
            categories,
            store: None,
            on_save: None,
            appearance: None,
        }
    }

    pub fn fields(&self) -> impl Iterator<Item = &SettingField> {
        self.categories
            .iter()
            .flat_map(|category| category.fields.iter())
    }

    fn field(&self, id: &str) -> Option<&SettingField> {
        self.fields().find(|field| field.id == id)
    }
}

/// A draft value: booleans for checkboxes, text for everything else.
#[derive(Clone, Debug, PartialEq)]
pub enum DraftValue {
    Bool(bool),
    Text(String),
}

pub type SettingsDraft = BTreeMap<String, DraftValue>;

/// `String(number)` for the numbers settings hold.
fn number_text(value: f64) -> String {
    format!("{value}")
}

fn draft_from_stored(field: &SettingField, value: &PreferenceValue) -> DraftValue {
    match (&field.kind, value) {
        (SettingKind::Boolean { .. }, PreferenceValue::Bool(value)) => DraftValue::Bool(*value),
        (SettingKind::Boolean { .. }, PreferenceValue::Number(value)) => {
            DraftValue::Bool(*value != 0.0 && !value.is_nan())
        }
        (SettingKind::Boolean { .. }, PreferenceValue::String(value)) => {
            DraftValue::Bool(!value.is_empty())
        }
        (_, PreferenceValue::Bool(value)) => DraftValue::Text(value.to_string()),
        (_, PreferenceValue::Number(value)) => DraftValue::Text(number_text(*value)),
        (_, PreferenceValue::String(value)) => DraftValue::Text(value.clone()),
    }
}

pub fn default_draft(registration: &SettingsRegistration) -> SettingsDraft {
    registration
        .fields()
        .map(|field| {
            let value = match &field.kind {
                SettingKind::Boolean { default } => DraftValue::Bool(*default),
                SettingKind::Text { default, .. } | SettingKind::Choice { default, .. } => {
                    DraftValue::Text(default.clone())
                }
                SettingKind::Number { default, .. } => DraftValue::Text(number_text(*default)),
            };
            (field.id.clone(), value)
        })
        .collect()
}

/// The defaults overlaid with stored device and operator values. A read error
/// comes back beside the defaults, for a visible, retryable state.
pub fn load_draft(registration: &SettingsRegistration) -> (SettingsDraft, Option<String>) {
    let mut draft = default_draft(registration);
    let Some(store) = &registration.store else {
        return (draft, None);
    };
    match store.read(&registration.app_id, registration.version) {
        Ok(values) => {
            for (id, value) in &values {
                if let Some(field) = registration
                    .field(id)
                    .filter(|field| field.scope.is_preference())
                {
                    draft.insert(id.clone(), draft_from_stored(field, value));
                }
            }
            (draft, None)
        }
        Err(error) => (draft, Some(error.to_string())),
    }
}

fn stored_value(field: &SettingField, value: Option<&DraftValue>) -> Option<PreferenceValue> {
    match (&field.kind, value?) {
        (SettingKind::Boolean { .. }, DraftValue::Bool(value)) => {
            Some(PreferenceValue::Bool(*value))
        }
        (SettingKind::Number { .. }, DraftValue::Text(text)) => {
            let text = text.trim();
            if text.is_empty() {
                return None;
            }
            text.parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(PreferenceValue::Number)
        }
        (SettingKind::Text { .. } | SettingKind::Choice { .. }, DraftValue::Text(text)) => {
            Some(PreferenceValue::String(text.clone()))
        }
        _ => None,
    }
}

/// Converts and checks a draft: the values that can be stored, and a message
/// per invalid field.
pub fn validate_draft(
    registration: &SettingsRegistration,
    draft: &SettingsDraft,
) -> (PreferenceValues, BTreeMap<String, String>) {
    let mut values = PreferenceValues::new();
    let mut errors = BTreeMap::new();
    for field in registration.fields() {
        let Some(value) = stored_value(field, draft.get(&field.id)) else {
            let message = if matches!(field.kind, SettingKind::Number { .. }) {
                "Enter a finite number."
            } else {
                "Enter a value."
            };
            errors.insert(field.id.clone(), message.to_owned());
            continue;
        };
        match (&field.kind, &value) {
            (SettingKind::Number { min, max, .. }, PreferenceValue::Number(number)) => {
                if number < min {
                    errors.insert(
                        field.id.clone(),
                        format!("Must be at least {}.", number_text(*min)),
                    );
                }
                if number > max {
                    errors.insert(
                        field.id.clone(),
                        format!("Must be at most {}.", number_text(*max)),
                    );
                }
            }
            (SettingKind::Choice { choices, .. }, PreferenceValue::String(text))
                if !choices.iter().any(|(choice, _)| choice == text) =>
            {
                errors.insert(field.id.clone(), "Choose a listed option.".to_owned());
            }
            _ => {}
        }
        values.insert(field.id.clone(), value);
    }
    (values, errors)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveFailure {
    pub errors: BTreeMap<String, String>,
    pub message: Option<String>,
}

/// Validates the draft, writes device and operator values to the store and
/// hands project and document values to the save handler.
pub fn save_draft(
    registration: &SettingsRegistration,
    draft: &SettingsDraft,
) -> Result<PreferenceValues, SaveFailure> {
    let (values, errors) = validate_draft(registration, draft);
    if !errors.is_empty() {
        return Err(SaveFailure {
            errors,
            message: None,
        });
    }
    let failure = |message: &str| SaveFailure {
        errors: BTreeMap::new(),
        message: Some(message.to_owned()),
    };
    let mut preferences = PreferenceValues::new();
    let mut semantic = SemanticValues::default();
    for (id, value) in &values {
        match registration.field(id).map(|field| field.scope) {
            Some(SettingScope::Device | SettingScope::Operator) => {
                preferences.insert(id.clone(), value.clone());
            }
            Some(SettingScope::Project) => {
                semantic.project.insert(id.clone(), value.clone());
            }
            Some(SettingScope::Document) => {
                semantic.document.insert(id.clone(), value.clone());
            }
            None => {}
        }
    }
    if !preferences.is_empty() {
        let Some(store) = &registration.store else {
            return Err(failure(
                "A preference adapter is required for device or operator settings.",
            ));
        };
        store
            .write(&registration.app_id, registration.version, &preferences)
            .map_err(|error| failure(&error.to_string()))?;
    }
    if !semantic.project.is_empty() || !semantic.document.is_empty() {
        let Some(on_save) = &registration.on_save else {
            return Err(failure(
                "A semantic save handler is required for project or document settings.",
            ));
        };
        on_save(&semantic).map_err(|message| failure(&message))?;
    }
    Ok(values)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldKindView {
    #[default]
    Boolean,
    Text,
    Number,
    Choice,
}

/// A field as the Slint `SettingFieldView` struct carries it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldView {
    pub id: String,
    pub label: String,
    pub description: String,
    pub kind: FieldKindView,
    pub checked: bool,
    pub text: String,
    pub placeholder: String,
    pub choices: Vec<(String, String)>,
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionView {
    pub key: String,
    pub label: String,
    pub description: String,
    pub fields: Vec<FieldView>,
}

/// Everything the Slint `ShellSettings` global shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsView {
    pub open: bool,
    pub sections: Vec<SectionView>,
    pub active_key: String,
    pub query: String,
    pub save_error: String,
    pub saving: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsEvent {
    RequestOpen,
    QueryEdited(String),
    SelectSection(String),
    ValueChanged {
        field_id: String,
        checked: bool,
        text: String,
    },
    Save,
    Cancel,
    Reset,
}

/// Where a controller publishes its view.
pub trait SettingsSink {
    fn publish(&self, view: &SettingsView);
}

impl<F: Fn(&SettingsView)> SettingsSink for F {
    fn publish(&self, view: &SettingsView) {
        self(view)
    }
}

struct State {
    registration: SettingsRegistration,
    /// The app's `initial_values`, applied over every fresh read of the store.
    overrides: SettingsDraft,
    draft: SettingsDraft,
    errors: BTreeMap<String, String>,
    save_error: Option<String>,
    saving: bool,
    query: String,
    active: String,
    open: bool,
    dirty: bool,
    appearance_baseline: Option<String>,
    appearance_previewed: bool,
    sink: Box<dyn SettingsSink>,
}

/// The settings screen of one window. Cloning shares it.
#[derive(Clone)]
pub struct SettingsController {
    state: Rc<RefCell<State>>,
}

impl SettingsController {
    /// `initial_values` are app-supplied values applied over the defaults and
    /// over anything stored (`initialValues` in SettingsScreen.tsx).
    pub fn new(
        registration: SettingsRegistration,
        initial_values: SettingsDraft,
        sink: impl SettingsSink + 'static,
    ) -> Self {
        let mut initial = default_draft(&registration);
        initial.extend(initial_values.clone());
        let active = registration
            .categories
            .first()
            .map(|category| category.id.clone())
            .unwrap_or_default();
        let state = State {
            registration,
            draft: initial,
            overrides: initial_values,
            errors: BTreeMap::new(),
            save_error: None,
            saving: false,
            query: String::new(),
            active,
            open: false,
            dirty: false,
            appearance_baseline: None,
            appearance_previewed: false,
            sink: Box::new(sink),
        };
        let controller = Self {
            state: Rc::new(RefCell::new(state)),
        };
        controller.publish();
        controller
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().open
    }

    pub fn draft(&self) -> SettingsDraft {
        self.state.borrow().draft.clone()
    }

    /// Opens the screen with the stored values loaded.
    pub fn open(&self) {
        {
            let mut state = self.state.borrow_mut();
            if state.open {
                return;
            }
            // Always read the store afresh (another window may have saved),
            // then apply the app's own values on top.
            let (loaded, error) = load_draft(&state.registration);
            let mut draft = loaded;
            draft.extend(state.overrides.clone());
            state.appearance_baseline = Self::appearance_value(&state.registration, &draft);
            state.appearance_previewed = false;
            state.draft = draft;
            state.errors.clear();
            state.save_error = error;
            state.saving = false;
            state.query.clear();
            state.active = state
                .registration
                .categories
                .first()
                .map(|category| category.id.clone())
                .unwrap_or_default();
            state.dirty = false;
            state.open = true;
        }
        self.publish();
    }

    pub fn handle(&self, event: SettingsEvent) {
        match event {
            SettingsEvent::RequestOpen => return self.open(),
            SettingsEvent::QueryEdited(query) => self.state.borrow_mut().query = query,
            SettingsEvent::SelectSection(key) => self.state.borrow_mut().active = key,
            SettingsEvent::ValueChanged {
                field_id,
                checked,
                text,
            } => self.set_value(&field_id, checked, text),
            SettingsEvent::Save => return self.save(),
            SettingsEvent::Cancel => return self.cancel(),
            SettingsEvent::Reset => self.reset(),
        }
        self.publish();
    }

    fn appearance_value(
        registration: &SettingsRegistration,
        draft: &SettingsDraft,
    ) -> Option<String> {
        let id = &registration.appearance.as_ref()?.field_id;
        match draft.get(id) {
            Some(DraftValue::Text(text)) => Some(text.clone()),
            _ => None,
        }
    }

    fn set_value(&self, field_id: &str, checked: bool, text: String) {
        let preview = {
            let mut state = self.state.borrow_mut();
            let Some(field) = state.registration.field(field_id) else {
                return;
            };
            let value = if matches!(field.kind, SettingKind::Boolean { .. }) {
                DraftValue::Bool(checked)
            } else {
                DraftValue::Text(text.clone())
            };
            state.dirty = true;
            state.errors.remove(field_id);
            state.save_error = None;
            state.draft.insert(field_id.to_owned(), value);
            match &state.registration.appearance {
                Some(binding)
                    if binding.field_id == field_id
                        && !matches!(state.draft.get(field_id), Some(DraftValue::Bool(_))) =>
                {
                    let callback = binding.on_value_change.clone();
                    state.appearance_previewed = true;
                    Some(callback)
                }
                _ => None,
            }
        };
        if let Some(callback) = preview {
            callback(&text);
        }
    }

    fn restore_appearance(&self) {
        let restore = {
            let mut state = self.state.borrow_mut();
            let restore = match (&state.registration.appearance, &state.appearance_baseline) {
                (Some(binding), Some(baseline)) if state.appearance_previewed => {
                    Some((binding.on_value_change.clone(), baseline.clone()))
                }
                _ => None,
            };
            state.appearance_previewed = false;
            restore
        };
        if let Some((callback, baseline)) = restore {
            callback(&baseline);
        }
    }

    fn close(&self) {
        let mut state = self.state.borrow_mut();
        state.open = false;
        let mut draft = default_draft(&state.registration);
        draft.extend(state.overrides.clone());
        state.draft = draft;
        state.errors.clear();
        state.save_error = None;
        state.saving = false;
    }

    pub fn cancel(&self) {
        self.restore_appearance();
        self.close();
        self.publish();
    }

    pub fn save(&self) {
        let (registration, draft) = {
            let mut state = self.state.borrow_mut();
            state.saving = true;
            state.save_error = None;
            (state.registration.clone(), state.draft.clone())
        };
        self.publish();
        let result = save_draft(&registration, &draft);
        match result {
            Ok(_) => {
                let mut state = self.state.borrow_mut();
                state.appearance_previewed = false;
                // The next open reads the saved values back from the store.
                state.open = false;
                state.saving = false;
                state.errors.clear();
            }
            Err(failure) => {
                let mut state = self.state.borrow_mut();
                state.saving = false;
                state.errors = failure.errors;
                state.save_error = failure.message;
            }
        }
        self.publish();
    }

    fn reset(&self) {
        let preview = {
            let mut state = self.state.borrow_mut();
            let defaults = default_draft(&state.registration);
            state.dirty = true;
            state.errors.clear();
            state.save_error = None;
            let appearance = Self::appearance_value(&state.registration, &defaults);
            state.draft = defaults;
            let preview = match (&state.registration.appearance, appearance) {
                (Some(binding), Some(value)) => Some((binding.on_value_change.clone(), value)),
                _ => None,
            };
            state.appearance_previewed |= preview.is_some();
            preview
        };
        if let Some((callback, value)) = preview {
            callback(&value);
        }
    }

    /// The current view (what `publish` sends).
    pub fn view(&self) -> SettingsView {
        let state = self.state.borrow();
        let sections: Vec<SectionView> = state
            .registration
            .categories
            .iter()
            .filter(|category| {
                category
                    .fields
                    .iter()
                    .any(|field| field.matches(&state.query))
            })
            .map(|category| SectionView {
                key: category.id.clone(),
                label: category.label.clone(),
                description: category.description.clone().unwrap_or_default(),
                fields: category
                    .fields
                    .iter()
                    .filter(|field| field.matches(&state.query))
                    .map(|field| {
                        let value = state.draft.get(&field.id);
                        let text = match value {
                            Some(DraftValue::Text(text)) => text.clone(),
                            _ => String::new(),
                        };
                        let (kind, placeholder, choices) = match &field.kind {
                            SettingKind::Boolean { .. } => {
                                (FieldKindView::Boolean, String::new(), Vec::new())
                            }
                            SettingKind::Text { placeholder, .. } => (
                                FieldKindView::Text,
                                placeholder.clone().unwrap_or_default(),
                                Vec::new(),
                            ),
                            SettingKind::Number { .. } => {
                                (FieldKindView::Number, String::new(), Vec::new())
                            }
                            SettingKind::Choice { choices, .. } => {
                                (FieldKindView::Choice, String::new(), choices.clone())
                            }
                        };
                        FieldView {
                            id: field.id.clone(),
                            label: field.label.clone(),
                            description: field.description.clone().unwrap_or_default(),
                            kind,
                            checked: matches!(value, Some(DraftValue::Bool(true))),
                            text,
                            placeholder,
                            choices,
                            error: state.errors.get(&field.id).cloned().unwrap_or_default(),
                        }
                    })
                    .collect(),
            })
            .collect();
        let active_key = sections
            .iter()
            .find(|section| section.key == state.active)
            .or(sections.first())
            .map(|section| section.key.clone())
            .unwrap_or_default();
        SettingsView {
            open: state.open,
            sections,
            active_key,
            query: state.query.clone(),
            save_error: state.save_error.clone().unwrap_or_default(),
            saving: state.saving,
        }
    }

    fn publish(&self) {
        let view = self.view();
        self.state.borrow().sink.publish(&view);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::preferences::MemoryPreferenceStore;

    fn registration(store: Option<Arc<MemoryPreferenceStore>>) -> SettingsRegistration {
        let mut registration = SettingsRegistration::new(
            "atelier",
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
                            SettingKind::Choice {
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
                            SettingKind::Boolean { default: true },
                        )
                        .description("Save while you work"),
                    ],
                },
                SettingsCategory {
                    id: "project".into(),
                    label: "Project".into(),
                    description: Some("Stored in the project".into()),
                    fields: vec![SettingField::new(
                        "grid",
                        "Grid size",
                        SettingScope::Project,
                        SettingKind::Number {
                            default: 10.0,
                            min: 1.0,
                            max: 100.0,
                            step: None,
                        },
                    )],
                },
            ],
        );
        registration.store = store.map(|store| store as Arc<dyn PreferenceStore>);
        registration
    }

    #[derive(Clone, Default)]
    struct Recorder(Rc<RefCell<SettingsView>>);
    impl Recorder {
        fn sink(&self) -> impl Fn(&SettingsView) + 'static {
            let target = self.0.clone();
            move |view: &SettingsView| *target.borrow_mut() = view.clone()
        }
    }

    #[test]
    fn defaults_stringify_numbers_like_javascript() {
        let draft = default_draft(&registration(None));
        assert_eq!(draft["grid"], DraftValue::Text("10".into()));
        assert_eq!(draft["autosave"], DraftValue::Bool(true));
        assert_eq!(number_text(0.5), "0.5");
    }

    #[test]
    fn validation_reports_the_react_messages() {
        let registration = registration(None);
        let mut draft = default_draft(&registration);
        draft.insert("grid".into(), DraftValue::Text(" ".into()));
        assert_eq!(
            validate_draft(&registration, &draft).1["grid"],
            "Enter a finite number."
        );
        draft.insert("grid".into(), DraftValue::Text("0".into()));
        assert_eq!(
            validate_draft(&registration, &draft).1["grid"],
            "Must be at least 1."
        );
        draft.insert("grid".into(), DraftValue::Text("101".into()));
        assert_eq!(
            validate_draft(&registration, &draft).1["grid"],
            "Must be at most 100."
        );
        draft.insert("theme".into(), DraftValue::Text("sepia".into()));
        assert_eq!(
            validate_draft(&registration, &draft).1["theme"],
            "Choose a listed option."
        );
    }

    #[test]
    fn saving_splits_preferences_from_project_values() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let mut registration = registration(Some(store.clone()));
        let saved = Rc::new(RefCell::new(SemanticValues::default()));
        let sink = saved.clone();
        registration.on_save = Some(Rc::new(move |values: &SemanticValues| {
            *sink.borrow_mut() = values.clone();
            Ok(())
        }));
        let mut draft = default_draft(&registration);
        draft.insert("theme".into(), DraftValue::Text("dark".into()));
        save_draft(&registration, &draft).unwrap();
        let stored = store.read("atelier", 1).unwrap();
        assert_eq!(stored["theme"], PreferenceValue::String("dark".into()));
        assert!(!stored.contains_key("grid"));
        assert_eq!(
            saved.borrow().project["grid"],
            PreferenceValue::Number(10.0)
        );
        let (loaded, error) = load_draft(&registration);
        assert_eq!(error, None);
        assert_eq!(loaded["theme"], DraftValue::Text("dark".into()));
    }

    #[test]
    fn saving_without_handlers_fails_with_a_message() {
        let failure =
            save_draft(&registration(None), &default_draft(&registration(None))).unwrap_err();
        assert_eq!(
            failure.message.as_deref(),
            Some("A preference adapter is required for device or operator settings.")
        );
    }

    #[test]
    fn controller_filters_previews_and_restores_appearance_on_cancel() {
        let applied = Rc::new(RefCell::new(Vec::<String>::new()));
        let log = applied.clone();
        let mut registration = registration(Some(Arc::new(MemoryPreferenceStore::new())));
        registration.appearance = Some(AppearanceBinding {
            field_id: "theme".into(),
            on_value_change: Rc::new(move |value| log.borrow_mut().push(value.to_owned())),
        });
        let recorder = Recorder::default();
        let controller =
            SettingsController::new(registration, SettingsDraft::new(), recorder.sink());
        controller.handle(SettingsEvent::RequestOpen);
        assert!(recorder.0.borrow().open);
        assert_eq!(recorder.0.borrow().sections.len(), 2);
        controller.handle(SettingsEvent::QueryEdited("work".into()));
        {
            let view = recorder.0.borrow();
            assert_eq!(view.sections.len(), 1);
            assert_eq!(
                view.sections[0]
                    .fields
                    .iter()
                    .map(|field| field.id.as_str())
                    .collect::<Vec<_>>(),
                ["autosave"]
            );
        }
        controller.handle(SettingsEvent::ValueChanged {
            field_id: "theme".into(),
            checked: false,
            text: "dark".into(),
        });
        controller.handle(SettingsEvent::Cancel);
        assert_eq!(*applied.borrow(), ["dark", "light"]);
        assert!(!recorder.0.borrow().open);
    }

    #[test]
    fn reopening_reads_values_another_window_saved() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let recorder = Recorder::default();
        let controller = SettingsController::new(
            registration_with_save(store.clone()),
            SettingsDraft::new(),
            recorder.sink(),
        );
        controller.open();
        controller.handle(SettingsEvent::ValueChanged {
            field_id: "theme".into(),
            checked: false,
            text: "dark".into(),
        });
        controller.handle(SettingsEvent::Save);
        assert!(!controller.is_open());
        // Another window stores "light"; reopening shows it, so a later Save
        // can't write the stale "dark" back.
        let mut values = store.read("atelier", 1).unwrap();
        values.insert("theme".into(), PreferenceValue::String("light".into()));
        store.write("atelier", 1, &values).unwrap();
        controller.open();
        assert_eq!(
            controller.draft()["theme"],
            DraftValue::Text("light".into())
        );
        // App-supplied values still win over the store, even when they equal the default.
        values.insert("theme".into(), PreferenceValue::String("dark".into()));
        store.write("atelier", 1, &values).unwrap();
        let pinned = SettingsController::new(
            registration_with_save(store),
            SettingsDraft::from([("theme".into(), DraftValue::Text("light".into()))]),
            recorder.sink(),
        );
        pinned.open();
        assert_eq!(pinned.draft()["theme"], DraftValue::Text("light".into()));
    }

    fn registration_with_save(store: Arc<MemoryPreferenceStore>) -> SettingsRegistration {
        let mut registration = registration(Some(store));
        registration.on_save = Some(Rc::new(|_: &SemanticValues| Ok(())));
        registration
    }

    #[test]
    fn controller_shows_field_errors_and_keeps_the_screen_open() {
        let store = Arc::new(MemoryPreferenceStore::new());
        let mut registration = registration(Some(store));
        registration.on_save = Some(Rc::new(|_: &SemanticValues| Ok(())));
        let recorder = Recorder::default();
        let controller =
            SettingsController::new(registration, SettingsDraft::new(), recorder.sink());
        controller.open();
        controller.handle(SettingsEvent::ValueChanged {
            field_id: "grid".into(),
            checked: false,
            text: "500".into(),
        });
        controller.handle(SettingsEvent::Save);
        let view = recorder.0.borrow().clone();
        assert!(view.open);
        let grid = view
            .sections
            .iter()
            .flat_map(|section| &section.fields)
            .find(|field| field.id == "grid")
            .unwrap();
        assert_eq!(grid.error, "Must be at most 100.");
        controller.handle(SettingsEvent::ValueChanged {
            field_id: "grid".into(),
            checked: false,
            text: "50".into(),
        });
        controller.handle(SettingsEvent::Save);
        assert!(!recorder.0.borrow().open);
    }
}
