//! Application actions and menus, after `ActionPresentation` (CommandPalette.tsx)
//! and `MenuDefinition` (MenuBar.tsx).
//!
//! An app describes its [`Action`]s and [`Menu`]s once, in a [`Commands`]
//! catalogue, and hands it to the window with
//! [`ShellWindow::set_commands`](crate::ShellWindow::set_commands). The palette,
//! menu bar and context menus present the actions; invoking one runs its
//! callback unless it is disabled.

use std::fmt;
use std::rc::Rc;

/// The id of the action WorkspaceShell adds for its settings screen.
pub const SETTINGS_ACTION_ID: &str = "workspace.settings";

/// One application action.
#[derive(Clone)]
pub struct Action {
    /// Stable identifier, unique in the catalogue.
    pub id: String,
    pub label: String,
    /// Extra search terms for the palette.
    pub aliases: Vec<String>,
    /// Display text such as `"Ctrl S"`. The shell does not bind it.
    pub shortcut: Option<String>,
    pub group: Option<String>,
    pub disabled: bool,
    /// Shown under the label (palette) or as the description (menus).
    pub disabled_reason: Option<String>,
    on_invoke: Option<Rc<dyn Fn()>>,
    /// A live check (`get disabled()` in windowCommands.ts): `Some(reason)`
    /// while the action is unavailable. Read whenever the action is shown or run.
    availability: Option<Rc<dyn Fn() -> Option<String>>>,
    /// Toggle state (shown checked in menus, the palette and toolbars).
    pub pressed: bool,
    /// A toggle at all (set by `pressed` / `pressed_when`), so assistive
    /// technology hears "not checked" rather than an ordinary command.
    pub checkable: bool,
    pressed_check: Option<Rc<dyn Fn() -> bool>>,
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Action")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("aliases", &self.aliases)
            .field("shortcut", &self.shortcut)
            .field("group", &self.group)
            .field("disabled", &self.disabled)
            .field("disabled_reason", &self.disabled_reason)
            .finish_non_exhaustive()
    }
}

impl Action {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            aliases: Vec::new(),
            shortcut: None,
            group: None,
            disabled: false,
            disabled_reason: None,
            on_invoke: None,
            availability: None,
            pressed: false,
            checkable: false,
            pressed_check: None,
        }
    }

    pub fn aliases<I: IntoIterator<Item = S>, S: Into<String>>(mut self, aliases: I) -> Self {
        self.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Disables the action, optionally saying why.
    pub fn disabled(mut self, reason: Option<impl Into<String>>) -> Self {
        self.disabled = true;
        self.disabled_reason = reason.map(Into::into);
        self
    }

    pub fn on_invoke(mut self, callback: impl Fn() + 'static) -> Self {
        self.on_invoke = Some(Rc::new(callback));
        self
    }

    /// Adds a live availability check; it returns the disabled reason, or
    /// `None` while the action can run.
    pub fn availability(mut self, check: impl Fn() -> Option<String> + 'static) -> Self {
        self.availability = Some(Rc::new(check));
        self
    }

    /// A toggle that is on.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self.checkable = true;
        self
    }

    /// A toggle whose state is read whenever the action is shown.
    pub fn pressed_when(mut self, check: impl Fn() -> bool + 'static) -> Self {
        self.pressed_check = Some(Rc::new(check));
        self.checkable = true;
        self
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed_check
            .as_ref()
            .map_or(self.pressed, |check| check())
    }

    /// Disabled now: statically, or by its availability check.
    pub fn is_disabled(&self) -> bool {
        self.disabled
            || self
                .availability
                .as_ref()
                .is_some_and(|check| check().is_some())
    }

    /// Why the action is disabled now, if it says.
    pub fn reason(&self) -> Option<String> {
        if self.disabled {
            return self.disabled_reason.clone();
        }
        self.availability.as_ref().and_then(|check| check())
    }

    /// Runs the callback. Returns false (and does nothing) when disabled.
    pub fn invoke(&self) -> bool {
        if self.is_disabled() {
            return false;
        }
        if let Some(callback) = &self.on_invoke {
            callback();
        }
        true
    }

    /// Whether the palette query matches the label or an alias.
    pub fn matches(&self, query: &str) -> bool {
        action_matches(&self.label, self.aliases.iter().map(String::as_str), query)
    }
}

/// The palette filter: trimmed, case-insensitive substring of the label or any alias.
pub fn action_matches<'a>(
    label: &'a str,
    aliases: impl IntoIterator<Item = &'a str>,
    query: &str,
) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || std::iter::once(label)
            .chain(aliases)
            .any(|term| term.to_lowercase().contains(&needle))
}

/// A menu item. React allows submenus at any depth; the Slint menus nest one
/// level, so the items of deeper submenus are listed inline in their parent.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    Action {
        id: String,
        action_id: String,
    },
    Separator {
        id: String,
    },
    Submenu {
        id: String,
        label: String,
        items: Vec<MenuItem>,
    },
}

impl MenuItem {
    pub fn action(id: impl Into<String>, action_id: impl Into<String>) -> Self {
        Self::Action {
            id: id.into(),
            action_id: action_id.into(),
        }
    }
    /// An action item whose id is the action id.
    pub fn of(action_id: impl Into<String>) -> Self {
        let action_id = action_id.into();
        Self::Action {
            id: action_id.clone(),
            action_id,
        }
    }
    pub fn separator(id: impl Into<String>) -> Self {
        Self::Separator { id: id.into() }
    }
    pub fn submenu(id: impl Into<String>, label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self::Submenu {
            id: id.into(),
            label: label.into(),
            items,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub id: String,
    pub label: String,
    pub items: Vec<MenuItem>,
}

impl Menu {
    pub fn new(id: impl Into<String>, label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items,
        }
    }
}

/// The action catalogue and menus of one window.
#[derive(Clone, Debug, Default)]
pub struct Commands {
    pub actions: Vec<Action>,
    pub menus: Vec<Menu>,
}

impl Commands {
    pub fn new(actions: Vec<Action>, menus: Vec<Menu>) -> Self {
        Self { actions, menus }
    }

    /// Adds WorkspaceShell's "Settings" action ([`SETTINGS_ACTION_ID`]), which
    /// opens the settings screen, replacing an action with the same id.
    pub fn with_settings_action(
        mut self,
        label: impl Into<String>,
        shortcut: Option<&str>,
    ) -> Self {
        self.actions
            .retain(|action| action.id != SETTINGS_ACTION_ID);
        let mut action = Action::new(SETTINGS_ACTION_ID, label);
        action.shortcut = shortcut.map(str::to_owned);
        self.actions.push(action);
        self
    }

    pub fn action(&self, id: &str) -> Option<&Action> {
        self.actions.iter().find(|action| action.id == id)
    }

    /// Runs an action by id. Returns false when it is missing or disabled.
    pub fn invoke(&self, id: &str) -> bool {
        self.action(id).is_some_and(Action::invoke)
    }

    pub fn action_views(&self) -> Vec<ActionView> {
        self.actions
            .iter()
            .map(|action| ActionView {
                id: action.id.clone(),
                label: action.label.clone(),
                aliases: action.aliases.join("\n"),
                shortcut: action.shortcut.clone().unwrap_or_default(),
                group: action.group.clone().unwrap_or_default(),
                enabled: !action.is_disabled(),
                disabled_reason: action.reason().unwrap_or_default(),
                pressed: action.is_pressed(),
                checkable: action.checkable,
            })
            .collect()
    }

    /// The menus with each item resolved against its action. Items whose
    /// action is missing are left out, as MenuBar.tsx does.
    pub fn menu_views(&self) -> Vec<MenuView> {
        self.menus
            .iter()
            .map(|menu| MenuView {
                id: menu.id.clone(),
                label: menu.label.clone(),
                items: menu
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        MenuItem::Submenu { id, label, items } => {
                            let key = format!("{}/{id}", menu.id);
                            let mut children = Vec::new();
                            self.flatten_entries(&key, items, &mut children);
                            Some(MenuNodeView {
                                entry: EntryView::submenu(key, label),
                                children,
                            })
                        }
                        _ => self.entry_view(&menu.id, item).map(|entry| MenuNodeView {
                            entry,
                            children: Vec::new(),
                        }),
                    })
                    .collect(),
            })
            .collect()
    }

    /// Context menu entries (actions and separators; submenus are inlined).
    pub fn context_entries(&self, items: &[MenuItem]) -> Vec<EntryView> {
        let mut entries = Vec::new();
        self.flatten_entries("context", items, &mut entries);
        entries
    }

    fn flatten_entries(&self, prefix: &str, items: &[MenuItem], out: &mut Vec<EntryView>) {
        for item in items {
            match item {
                MenuItem::Submenu { id, items, .. } => {
                    self.flatten_entries(&format!("{prefix}/{id}"), items, out)
                }
                _ => out.extend(self.entry_view(prefix, item)),
            }
        }
    }

    fn entry_view(&self, prefix: &str, item: &MenuItem) -> Option<EntryView> {
        match item {
            MenuItem::Separator { id } => Some(EntryView {
                kind: MenuKind::Separator,
                key: format!("{prefix}/{id}"),
                ..EntryView::default()
            }),
            MenuItem::Action { id, action_id } => self.action(action_id).map(|action| EntryView {
                kind: MenuKind::Action,
                key: format!("{prefix}/{id}"),
                action_id: action.id.clone(),
                label: action.label.clone(),
                shortcut: action.shortcut.clone().unwrap_or_default(),
                enabled: !action.is_disabled(),
                disabled_reason: action.reason().unwrap_or_default(),
                pressed: action.is_pressed(),
                checkable: action.checkable,
            }),
            MenuItem::Submenu { .. } => None,
        }
    }
}

/// An action as the Slint `ShellAction` struct carries it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionView {
    pub id: String,
    pub label: String,
    /// Newline-separated.
    pub aliases: String,
    pub shortcut: String,
    pub group: String,
    pub enabled: bool,
    pub disabled_reason: String,
    pub pressed: bool,
    pub checkable: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuKind {
    #[default]
    Action,
    Separator,
    Submenu,
}

/// A resolved menu item (Slint `MenuEntry`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntryView {
    pub kind: MenuKind,
    pub key: String,
    pub action_id: String,
    pub label: String,
    pub shortcut: String,
    pub enabled: bool,
    pub disabled_reason: String,
    pub pressed: bool,
    pub checkable: bool,
}

impl EntryView {
    fn submenu(key: String, label: &str) -> Self {
        Self {
            kind: MenuKind::Submenu,
            key,
            label: label.to_owned(),
            enabled: true,
            ..Self::default()
        }
    }
}

/// A top-level menu item with its submenu entries (Slint `MenuNode`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuNodeView {
    pub entry: EntryView,
    pub children: Vec<EntryView>,
}

/// Slint `MenuDefinition`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuView {
    pub id: String,
    pub label: String,
    pub items: Vec<MenuNodeView>,
}

pub use crate::runtime::step_key;

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn catalogue(count: Rc<Cell<u32>>) -> Commands {
        Commands::new(
            vec![
                Action::new("file.new", "New project")
                    .shortcut("Ctrl N")
                    .aliases(["create"])
                    .on_invoke(move || count.set(count.get() + 1)),
                Action::new("file.open", "Open…"),
                Action::new("file.export", "Export").disabled(Some("Nothing to export")),
            ],
            vec![Menu::new(
                "file",
                "File",
                vec![
                    MenuItem::of("file.new"),
                    MenuItem::separator("sep"),
                    MenuItem::submenu(
                        "recent",
                        "Open recent",
                        vec![
                            MenuItem::of("file.open"),
                            MenuItem::submenu("more", "More", vec![MenuItem::of("file.export")]),
                        ],
                    ),
                    MenuItem::of("missing"),
                ],
            )],
        )
    }

    #[test]
    fn invoking_runs_enabled_actions_only() {
        let count = Rc::new(Cell::new(0));
        let commands = catalogue(count.clone());
        assert!(commands.invoke("file.new"));
        assert!(!commands.invoke("file.export"));
        assert!(!commands.invoke("nope"));
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn palette_matches_label_and_aliases_case_insensitively() {
        let commands = catalogue(Rc::default());
        let new = commands.action("file.new").unwrap();
        assert!(new.matches("  PROJ "));
        assert!(new.matches("creat"));
        assert!(new.matches(""));
        assert!(!new.matches("open"));
    }

    #[test]
    fn menus_resolve_actions_and_flatten_deep_submenus() {
        let views = catalogue(Rc::default()).menu_views();
        let items = &views[0].items;
        let keys: Vec<_> = items.iter().map(|item| item.entry.key.as_str()).collect();
        // The item with a missing action is left out.
        assert_eq!(keys, ["file/file.new", "file/sep", "file/recent"]);
        assert_eq!(items[0].entry.label, "New project");
        assert_eq!(items[0].entry.shortcut, "Ctrl N");
        assert_eq!(items[2].entry.kind, MenuKind::Submenu);
        let children: Vec<_> = items[2]
            .children
            .iter()
            .map(|entry| (entry.key.as_str(), entry.enabled))
            .collect();
        assert_eq!(
            children,
            [
                ("file/recent/file.open", true),
                ("file/recent/more/file.export", false)
            ]
        );
        assert_eq!(items[2].children[1].disabled_reason, "Nothing to export");
    }

    #[test]
    fn settings_action_replaces_an_existing_one() {
        let commands = Commands::new(vec![Action::new(SETTINGS_ACTION_ID, "Old")], Vec::new())
            .with_settings_action("Settings", Some("Ctrl ,"));
        assert_eq!(commands.actions.len(), 1);
        assert_eq!(commands.actions[0].label, "Settings");
        assert_eq!(commands.actions[0].shortcut.as_deref(), Some("Ctrl ,"));
    }

    #[test]
    fn step_key_wraps_and_starts_at_either_end() {
        let keys = ["a", "b", "c"];
        assert_eq!(step_key(keys, "", 1), "a");
        assert_eq!(step_key(keys, "", 0), "a");
        assert_eq!(step_key(keys, "", -1), "c");
        assert_eq!(step_key(keys, "", -2), "c");
        assert_eq!(step_key(keys, "c", 1), "a");
        assert_eq!(step_key(keys, "a", -1), "c");
        assert_eq!(step_key(keys, "b", 0), "b");
        assert_eq!(step_key(keys, "gone", 1), "a");
        assert_eq!(step_key([], "a", 1), "");
    }
}
