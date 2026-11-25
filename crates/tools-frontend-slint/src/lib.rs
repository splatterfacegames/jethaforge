//! Slint version of the jethaforge application shell.
//!
//! The visual language is ported from `packages/ui`; colours, spacing and fonts
//! are generated from `packages/ui/src/tokens.ts` (see `tests/tokens.rs`).
//!
//! # Using the Slint library
//!
//! The components are a Slint library that the application compiles into its
//! own windows. In the application's `build.rs`:
//!
//! ```ignore
//! let ui = std::path::PathBuf::from(std::env::var_os("DEP_TOOLS_FRONTEND_SLINT_UI").unwrap());
//! let config = slint_build::CompilerConfiguration::new()
//!     .with_library_paths(std::collections::HashMap::from([("jethaforge".to_string(), ui)]));
//! slint_build::compile_with_config("ui/app.slint", config).unwrap();
//! ```
//!
//! The root `.slint` file re-exports the library (`export * from "@jethaforge";`)
//! so the shell's globals and structs exist in the generated Rust code, and
//! the Rust side implements [`ShellWindow`] for the generated window with
//! [`shell_window!`].

pub mod commands;
pub mod docking;
pub mod find;
pub mod gpu;
pub mod marks;
pub mod preferences;
pub mod runtime;
pub mod settings;
pub mod shortcuts;
pub mod spell;
pub mod theme;
pub mod threadmap;
pub mod toasts;
pub mod tokens;
pub mod viewport;
pub mod windows;

use std::rc::Rc;

pub use commands::{Action, Commands, Menu, MenuItem};
pub use slint;
pub use theme::{Palette, Rgba8, ThemeName};

/// Absolute path of the Slint library entry (`ui/index.slint`), the same value
/// build scripts receive as `DEP_TOOLS_FRONTEND_SLINT_UI`.
pub fn slint_library_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("ui")
        .join("index.slint")
}

/// The name the library is registered under: `import { .. } from "@jethaforge";`.
pub const SLINT_LIBRARY_NAME: &str = "jethaforge";

/// Shell operations on an application window generated from `.slint`.
/// Implement it with [`shell_window!`].
pub trait ShellWindow: slint::ComponentHandle + 'static {
    /// Installs the Rust helpers the Slint library calls (`ShellRuntime`).
    /// Call once after creating the window.
    fn install_runtime(&self);
    fn set_theme(&self, theme: ThemeName);
    fn theme(&self) -> ThemeName;

    /// Publishes the action catalogue and menus (`ShellCommands`) and runs
    /// actions the palette and menus invoke. Call again after a change.
    fn set_commands(&self, commands: Rc<Commands>);
    /// Shows the shell's context menu at window coordinates (logical pixels).
    fn show_context_menu(&self, commands: &Commands, items: &[MenuItem], x: f32, y: f32);

    /// Open modal layers (Modal, palette, settings).
    fn modal_depth(&self) -> i32;
    /// Fills `ShellToasts`. Use [`install_toasts`] rather than calling it.
    fn publish_toasts(&self, toasts: &[toasts::ToastView]);
    fn on_toast_event(&self, handler: Box<dyn Fn(toasts::ToastEvent)>);
    /// Fills `ShellSettings`. Use [`install_settings`] rather than calling it.
    fn publish_settings(&self, view: &settings::SettingsView);
    fn on_settings_event(&self, handler: Box<dyn Fn(settings::SettingsEvent)>);
    /// Fills `ShellDock`. Use [`install_dock`] rather than calling it.
    fn publish_dock(&self, view: &docking::DockView);
    fn on_dock_event(&self, handler: Box<dyn Fn(docking::DockEvent)>);
    /// Fills `ShellViewports`. Use [`install_viewports`] rather than calling it.
    fn publish_viewport_frames(&self, frames: &[viewport::controller::FrameView]);
    fn on_viewport_event(&self, handler: Box<dyn Fn(viewport::controller::ViewportEvent)>);
}

struct WindowViewportSink<W: ShellWindow> {
    window: slint::Weak<W>,
}

impl<W: ShellWindow> viewport::controller::ViewportSink for WindowViewportSink<W> {
    fn publish(&self, frames: &[viewport::controller::FrameView]) {
        if let Some(window) = self.window.upgrade() {
            window.publish_viewport_frames(frames);
        }
    }
    fn scale_factor(&self) -> f32 {
        self.window
            .upgrade()
            .map_or(1.0, |window| window.window().scale_factor())
    }
    fn request_redraw(&self) {
        if let Some(window) = self.window.upgrade() {
            window.window().request_redraw();
        }
    }
}

/// Creates the viewports of `window` on the shared device. Register each
/// Slint `Viewport2D`/`Viewport3D` with `add_2d`/`add_3d` and its `viewport-id`.
pub fn install_viewports<W: ShellWindow>(
    window: &W,
    gpu: gpu::GpuContext,
) -> viewport::controller::ViewportHost {
    let host = viewport::controller::ViewportHost::new(
        gpu,
        WindowViewportSink {
            window: window.as_weak(),
        },
    );
    let handler = host.clone();
    window.on_viewport_event(Box::new(move |event| handler.handle(event)));
    host
}

/// Opens a native window for a panel at a window-relative point.
pub type DetachHook = Rc<dyn Fn(&str, (f64, f64)) -> Result<(), String>>;
/// Receives the visible layout after a change.
pub type LayoutHook = Rc<dyn Fn(&docking::DockLayout)>;

/// Host hooks for a docking workspace.
#[derive(Clone, Default)]
pub struct DockHooks {
    /// Opens a new native window for a panel dragged out of the window or
    /// sent there with "Move to new window" (see the multi-window host).
    pub detach: Option<DetachHook>,
    /// The visible layout changed (`onLayoutChange`).
    pub layout_changed: Option<LayoutHook>,
    /// The docking surface was resized (width, height in logical pixels):
    /// run a responsive policy here and call `DockController::apply_layout`.
    pub resized: Option<Rc<dyn Fn(f64, f64)>>,
}

struct WindowDockSink<W: ShellWindow> {
    window: slint::Weak<W>,
    hooks: DockHooks,
}

impl<W: ShellWindow> docking::DockSink for WindowDockSink<W> {
    fn publish(&self, view: &docking::DockView) {
        if let Some(window) = self.window.upgrade() {
            window.publish_dock(view);
        }
    }
    fn detach(&self, panel_id: &str, window_position: (f64, f64)) -> Option<Result<(), String>> {
        self.hooks
            .detach
            .as_ref()
            .map(|detach| detach(panel_id, window_position))
    }
    fn overlay_open(&self) -> bool {
        self.window
            .upgrade()
            .is_some_and(|window| window.modal_depth() > 0)
    }
    fn layout_changed(&self, layout: &docking::DockLayout) {
        if let Some(changed) = &self.hooks.layout_changed {
            changed(layout);
        }
    }
    fn resized(&self, width: f64, height: f64) {
        if let Some(resized) = &self.hooks.resized {
            resized(width, height);
        }
    }
}

/// Creates the docking workspace of `window`: `panels` are the registered
/// panels (their content is declared as `DockSlot`s), `default_layout` the
/// layout to start from and `registration` where named layouts persist.
pub fn install_dock<W: ShellWindow>(
    window: &W,
    panels: Vec<docking::DockPanelSpec>,
    default_layout: docking::DockLayout,
    registration: Option<docking::DockingRegistration>,
    hooks: DockHooks,
) -> docking::DockController {
    let detach = hooks.detach.is_some();
    let controller = docking::DockController::new(
        panels,
        default_layout,
        registration,
        WindowDockSink {
            window: window.as_weak(),
            hooks,
        },
    );
    controller.set_detach_supported(detach);
    let handler = controller.clone();
    window.on_dock_event(Box::new(move |event| handler.handle(event)));
    controller
}

/// Creates the toast store of `window` and connects it to the toast layer.
pub fn install_toasts<W: ShellWindow>(window: &W) -> toasts::ToastManager {
    let publish = window.as_weak();
    let modal = window.as_weak();
    let manager = toasts::ToastManager::new(toasts::CallbackSink {
        publish: move |views: &[toasts::ToastView]| {
            if let Some(window) = publish.upgrade() {
                window.publish_toasts(views);
            }
        },
        modal_open: move || {
            modal
                .upgrade()
                .is_some_and(|window| window.modal_depth() > 0)
        },
    });
    let handler = manager.clone();
    window.on_toast_event(Box::new(move |event| handler.handle(event)));
    manager
}

/// Creates the settings screen of `window`: enables the settings button and
/// palette action, loads stored values when it opens and saves on Save.
pub fn install_settings<W: ShellWindow>(
    window: &W,
    registration: settings::SettingsRegistration,
    initial_values: settings::SettingsDraft,
) -> settings::SettingsController {
    let weak = window.as_weak();
    let controller = settings::SettingsController::new(
        registration,
        initial_values,
        move |view: &settings::SettingsView| {
            if let Some(window) = weak.upgrade() {
                window.publish_settings(view);
            }
        },
    );
    let handler = controller.clone();
    window.on_settings_event(Box::new(move |event| handler.handle(event)));
    controller
}

/// Implements [`ShellWindow`] for a generated window type. The window's root
/// `.slint` file must re-export the library: `export * from "@jethaforge";`.
#[macro_export]
macro_rules! shell_window {
    ($window:ty) => {
        impl $crate::ShellWindow for $window {
            fn install_runtime(&self) {
                use $crate::slint::{ComponentHandle as _, Model as _};
                fn matches(action: &ShellAction, query: &str) -> bool {
                    $crate::commands::action_matches(
                        &action.label,
                        action.aliases.split('\n').filter(|alias| !alias.is_empty()),
                        query,
                    )
                }
                if self.global::<Theme>().get_font_mono() == "monospace" {
                    self.global::<Theme>()
                        .set_font_mono($crate::runtime::monospace_family().into());
                }
                let runtime = self.global::<ShellRuntime>();
                runtime.on_contains_text(|haystack, needle| {
                    $crate::runtime::contains_text(&haystack, &needle)
                });
                runtime.on_byte_length(|text| text.len() as i32);
                runtime.on_byte_slice(|text, start, end| {
                    let (start, end) = (start.max(0) as usize, end.max(0) as usize);
                    text.get(start..end).unwrap_or_default().into()
                });
                fn find_options(match_case: bool, regex: bool) -> $crate::find::FindOptions {
                    $crate::find::FindOptions { match_case, regex }
                }
                // Matches that touch an atomic mark (an inline tag) are not matches.
                fn protected(
                    marks: &$crate::slint::ModelRc<EditorMark>,
                ) -> Vec<std::ops::Range<usize>> {
                    marks
                        .iter()
                        .filter(|mark| mark.atomic)
                        .map(|mark| mark.start.max(0) as usize..mark.end.max(0) as usize)
                        .collect()
                }
                runtime.on_find_step(|text, query, match_case, regex, from, direction, marks| {
                    let found = $crate::find::step_outside_for_slint(
                        &text,
                        &query,
                        find_options(match_case, regex),
                        from,
                        direction,
                        &protected(&marks),
                    );
                    $crate::slint::ModelRc::new($crate::slint::VecModel::from(found.to_vec()))
                });
                runtime.on_find_skipped(|text, query, match_case, regex, marks| {
                    match $crate::find::Query::new(&query, find_options(match_case, regex)) {
                        Ok(Some(query)) => query.skipped(&text, &protected(&marks)) as i32,
                        _ => 0,
                    }
                });
                runtime.on_find_error(|query, match_case, regex| {
                    $crate::find::Query::new(&query, find_options(match_case, regex))
                        .err()
                        .unwrap_or_default()
                        .into()
                });
                runtime.on_find_replacement(
                    |text, query, match_case, regex, start, end, template| {
                        let (start, end) = (start.max(0) as usize, end.max(0) as usize);
                        match $crate::find::Query::new(&query, find_options(match_case, regex)) {
                            Ok(Some(query)) if text.get(start..end).is_some() => {
                                query.replacement(&text, start..end, &template).into()
                            }
                            _ => template,
                        }
                    },
                );
                runtime.on_find_replace_all(|text, query, match_case, regex, template, marks| {
                    match $crate::find::Query::new(&query, find_options(match_case, regex)) {
                        Ok(Some(query)) => query
                            .replace_all_outside(&text, &template, &protected(&marks))
                            .0
                            .into(),
                        _ => text,
                    }
                });
                runtime.on_emoji_start(|text, offset| {
                    $crate::marks::emoji_start(&text, offset.max(0) as usize)
                        .map_or(-1, |start| start as i32)
                });
                runtime.on_word_delete_stop(|text, offset, forward, marks| {
                    let atoms = marks
                        .iter()
                        .filter(|mark: &EditorMark| mark.atomic)
                        .map(|mark| (mark.start, mark.end));
                    $crate::marks::word_delete_stop(&text, offset.max(0) as usize, forward, atoms)
                        .map_or(-1, |stop| stop as i32)
                });
                runtime.on_atom_at(|marks, offset, edge| {
                    let atoms = marks
                        .iter()
                        .filter(|mark: &EditorMark| mark.atomic)
                        .map(|mark| (mark.start, mark.end));
                    let found = $crate::marks::atom_at(atoms, offset, edge)
                        .map(|(start, end)| vec![start, end])
                        .unwrap_or_default();
                    $crate::slint::ModelRc::new($crate::slint::VecModel::from(found))
                });
                runtime.on_concat_entries(|first, second| {
                    let mut all: Vec<MenuEntry> = first.iter().collect();
                    if !all.is_empty() && second.row_count() > 0 {
                        all.push(MenuEntry {
                            kind: MenuItemKind::Separator,
                            key: "concat/separator".into(),
                            ..Default::default()
                        });
                    }
                    all.extend(second.iter());
                    $crate::slint::ModelRc::new($crate::slint::VecModel::from(all))
                });
                runtime.on_step_option(|options, query, value, current, direction| {
                    let shown: Vec<SelectOption> = options
                        .iter()
                        .filter(|option| {
                            option.enabled
                                && (query.is_empty()
                                    || option.value == value
                                    || $crate::runtime::contains_text(&option.label, &query))
                        })
                        .collect();
                    $crate::runtime::step_key(
                        shown.iter().map(|option| option.value.as_str()),
                        &current,
                        direction,
                    )
                    .into()
                });
                runtime.on_action_matches(|action, query| matches(&action, &query));
                runtime.on_count_matching(|actions, query| {
                    actions
                        .iter()
                        .filter(|action| matches(action, &query))
                        .count() as i32
                });
                runtime.on_step_action(|actions, query, current, direction| {
                    let rows: Vec<ShellAction> = actions
                        .iter()
                        .filter(|action| action.enabled && matches(action, &query))
                        .collect();
                    $crate::commands::step_key(
                        rows.iter().map(|action| action.id.as_str()),
                        &current,
                        direction,
                    )
                    .into()
                });
                runtime.on_step_menu(|items, current, direction| {
                    let rows: Vec<MenuNode> = items
                        .iter()
                        .filter(|item| item.kind != MenuItemKind::Separator)
                        .collect();
                    $crate::commands::step_key(
                        rows.iter().map(|item| item.key.as_str()),
                        &current,
                        direction,
                    )
                    .into()
                });
                runtime.on_step_entries(|items, current, direction, skip_disabled| {
                    let rows: Vec<MenuEntry> = items
                        .iter()
                        .filter(|item| {
                            item.kind != MenuItemKind::Separator && (!skip_disabled || item.enabled)
                        })
                        .collect();
                    $crate::commands::step_key(
                        rows.iter().map(|item| item.key.as_str()),
                        &current,
                        direction,
                    )
                    .into()
                });
                runtime.on_find_menu(|items, key| {
                    items
                        .iter()
                        .find(|item| item.key == key)
                        .unwrap_or_default()
                });
                runtime.on_find_entry(|items, key| {
                    items
                        .iter()
                        .find(|item| item.key == key)
                        .unwrap_or_default()
                });
                runtime.on_find_action(|actions, id| {
                    actions
                        .iter()
                        .find(|action| action.id == id)
                        .unwrap_or_default()
                });
            }

            fn set_theme(&self, theme: $crate::ThemeName) {
                $crate::slint::ComponentHandle::global::<Theme>(self)
                    .set_dark(theme == $crate::ThemeName::Dark);
            }

            fn theme(&self) -> $crate::ThemeName {
                if $crate::slint::ComponentHandle::global::<Theme>(self).get_dark() {
                    $crate::ThemeName::Dark
                } else {
                    $crate::ThemeName::Light
                }
            }

            fn set_commands(&self, commands: ::std::rc::Rc<$crate::Commands>) {
                use $crate::slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};
                fn kind(kind: $crate::commands::MenuKind) -> MenuItemKind {
                    match kind {
                        $crate::commands::MenuKind::Action => MenuItemKind::Action,
                        $crate::commands::MenuKind::Separator => MenuItemKind::Separator,
                        $crate::commands::MenuKind::Submenu => MenuItemKind::Submenu,
                    }
                }
                fn entry(view: &$crate::commands::EntryView) -> MenuEntry {
                    MenuEntry {
                        kind: kind(view.kind),
                        key: view.key.as_str().into(),
                        action_id: view.action_id.as_str().into(),
                        label: view.label.as_str().into(),
                        shortcut: view.shortcut.as_str().into(),
                        enabled: view.enabled,
                        disabled_reason: view.disabled_reason.as_str().into(),
                        pressed: view.pressed,
                        checkable: view.checkable,
                    }
                }
                let global = self.global::<ShellCommands>();
                let actions: Vec<ShellAction> = commands
                    .action_views()
                    .iter()
                    .map(|action| ShellAction {
                        id: action.id.as_str().into(),
                        label: action.label.as_str().into(),
                        aliases: action.aliases.as_str().into(),
                        shortcut: action.shortcut.as_str().into(),
                        group: action.group.as_str().into(),
                        enabled: action.enabled,
                        disabled_reason: action.disabled_reason.as_str().into(),
                        pressed: action.pressed,
                        checkable: action.checkable,
                    })
                    .collect();
                global.set_actions(ModelRc::new(VecModel::from(actions)));
                let menus: Vec<MenuDefinition> = commands
                    .menu_views()
                    .iter()
                    .map(|menu| MenuDefinition {
                        id: menu.id.as_str().into(),
                        label: menu.label.as_str().into(),
                        items: ModelRc::new(VecModel::from(
                            menu.items
                                .iter()
                                .map(|node| {
                                    let head = entry(&node.entry);
                                    MenuNode {
                                        kind: head.kind,
                                        key: head.key,
                                        action_id: head.action_id,
                                        label: head.label,
                                        shortcut: head.shortcut,
                                        enabled: head.enabled,
                                        disabled_reason: head.disabled_reason,
                                        pressed: head.pressed,
                                        checkable: head.checkable,
                                        children: ModelRc::new(VecModel::from(
                                            node.children.iter().map(entry).collect::<Vec<_>>(),
                                        )),
                                    }
                                })
                                .collect::<Vec<_>>(),
                        )),
                    })
                    .collect();
                global.set_menus(ModelRc::new(VecModel::from(menus)));
                let shortcuts = commands.clone();
                let weak = self.as_weak();
                global.on_shortcut(move |text: SharedString, control, alt, shift, meta| {
                    let chord =
                        $crate::shortcuts::KeyChord::from_event(&text, control, alt, shift, meta);
                    let Some(id) = shortcuts.action_for_chord(&chord).map(str::to_owned) else {
                        return false;
                    };
                    if id == $crate::commands::SETTINGS_ACTION_ID {
                        if let Some(window) = weak.upgrade() {
                            window.global::<ShellSettings>().invoke_request_open();
                        }
                        return true;
                    }
                    shortcuts.invoke(&id)
                });
                let weak = self.as_weak();
                global.on_invoke(move |id: SharedString| {
                    if id == $crate::commands::SETTINGS_ACTION_ID {
                        if let Some(window) = weak.upgrade() {
                            window.global::<ShellSettings>().invoke_request_open();
                        }
                        return;
                    }
                    commands.invoke(&id);
                });
            }

            fn show_context_menu(
                &self,
                commands: &$crate::Commands,
                items: &[$crate::MenuItem],
                x: f32,
                y: f32,
            ) {
                use $crate::slint::{ComponentHandle as _, ModelRc, VecModel};
                let entries: Vec<MenuEntry> = commands
                    .context_entries(items)
                    .iter()
                    .map(|view| MenuEntry {
                        kind: match view.kind {
                            $crate::commands::MenuKind::Separator => MenuItemKind::Separator,
                            _ => MenuItemKind::Action,
                        },
                        key: view.key.as_str().into(),
                        action_id: view.action_id.as_str().into(),
                        label: view.label.as_str().into(),
                        shortcut: view.shortcut.as_str().into(),
                        enabled: view.enabled,
                        disabled_reason: view.disabled_reason.as_str().into(),
                        pressed: view.pressed,
                        checkable: view.checkable,
                    })
                    .collect();
                let global = self.global::<ShellCommands>();
                // Items run with the catalogue they were resolved from.
                let catalogue = ::std::rc::Rc::new(commands.clone());
                let weak = self.as_weak();
                global.on_context_invoke(move |id| {
                    if id == $crate::commands::SETTINGS_ACTION_ID {
                        if let Some(window) = weak.upgrade() {
                            window.global::<ShellSettings>().invoke_request_open();
                        }
                        return;
                    }
                    catalogue.invoke(&id);
                });
                global.set_context_items(ModelRc::new(VecModel::from(entries)));
                global.set_context_x(x);
                global.set_context_y(y);
                global.set_context_serial(global.get_context_serial() + 1);
            }

            fn modal_depth(&self) -> i32 {
                $crate::slint::ComponentHandle::global::<ShellRuntime>(self).get_modal_depth()
            }

            fn publish_toasts(&self, toasts: &[$crate::toasts::ToastView]) {
                use $crate::slint::{ComponentHandle as _, ModelRc, VecModel};
                let entries: Vec<ToastEntry> = toasts
                    .iter()
                    .map(|toast| ToastEntry {
                        id: toast.id.as_str().into(),
                        kind: match toast.kind {
                            $crate::toasts::ToastKind::Info => ToastKind::Info,
                            $crate::toasts::ToastKind::Success => ToastKind::Success,
                            $crate::toasts::ToastKind::Warning => ToastKind::Warning,
                            $crate::toasts::ToastKind::Error => ToastKind::Error,
                        },
                        title: toast.title.as_str().into(),
                        message: toast.message.as_str().into(),
                        action_label: toast.action_label.as_str().into(),
                        dismissible: toast.dismissible,
                        exiting: toast.exiting,
                    })
                    .collect();
                self.global::<ShellToasts>()
                    .set_toasts(ModelRc::new(VecModel::from(entries)));
            }

            fn on_toast_event(
                &self,
                handler: ::std::boxed::Box<dyn Fn($crate::toasts::ToastEvent)>,
            ) {
                use $crate::slint::ComponentHandle as _;
                let handler = ::std::rc::Rc::new(handler);
                let global = self.global::<ShellToasts>();
                let dismiss = handler.clone();
                global.on_dismiss(move |id| {
                    dismiss($crate::toasts::ToastEvent::Dismiss(id.to_string()))
                });
                let action = handler.clone();
                global.on_action(move |id| {
                    action($crate::toasts::ToastEvent::Action(id.to_string()))
                });
                let hover = handler.clone();
                global.on_hover_changed(move |id, hovered| {
                    hover($crate::toasts::ToastEvent::Hover(id.to_string(), hovered))
                });
                global.on_modal_changed(move |open| {
                    handler($crate::toasts::ToastEvent::ModalChanged(open))
                });
            }

            fn publish_settings(&self, view: &$crate::settings::SettingsView) {
                use $crate::slint::{ComponentHandle as _, ModelRc, VecModel};
                let sections: Vec<SettingsSection> = view
                    .sections
                    .iter()
                    .map(|section| SettingsSection {
                        key: section.key.as_str().into(),
                        label: section.label.as_str().into(),
                        description: section.description.as_str().into(),
                        fields: ModelRc::new(VecModel::from(
                            section
                                .fields
                                .iter()
                                .map(|field| SettingFieldView {
                                    id: field.id.as_str().into(),
                                    label: field.label.as_str().into(),
                                    description: field.description.as_str().into(),
                                    kind: match field.kind {
                                        $crate::settings::FieldKindView::Boolean => {
                                            SettingKind::Boolean
                                        }
                                        $crate::settings::FieldKindView::Text => SettingKind::Text,
                                        $crate::settings::FieldKindView::Number => {
                                            SettingKind::Number
                                        }
                                        $crate::settings::FieldKindView::Choice => {
                                            SettingKind::Choice
                                        }
                                    },
                                    checked: field.checked,
                                    text: field.text.as_str().into(),
                                    placeholder: field.placeholder.as_str().into(),
                                    choices: ModelRc::new(VecModel::from(
                                        field
                                            .choices
                                            .iter()
                                            .map(|(value, label)| SelectOption {
                                                value: value.as_str().into(),
                                                label: label.as_str().into(),
                                                enabled: true,
                                            })
                                            .collect::<Vec<_>>(),
                                    )),
                                    error: field.error.as_str().into(),
                                })
                                .collect::<Vec<_>>(),
                        )),
                    })
                    .collect();
                let global = self.global::<ShellSettings>();
                global.set_available(true);
                global.set_sections(ModelRc::new(VecModel::from(sections)));
                global.set_active_key(view.active_key.as_str().into());
                global.set_save_error(view.save_error.as_str().into());
                global.set_saving(view.saving);
                if global.get_query() != view.query.as_str() {
                    global.set_query(view.query.as_str().into());
                }
                global.set_open(view.open);
            }

            fn on_settings_event(
                &self,
                handler: ::std::boxed::Box<dyn Fn($crate::settings::SettingsEvent)>,
            ) {
                use $crate::settings::SettingsEvent;
                use $crate::slint::ComponentHandle as _;
                let handler = ::std::rc::Rc::new(handler);
                let global = self.global::<ShellSettings>();
                let h = handler.clone();
                global.on_request_open(move || h(SettingsEvent::RequestOpen));
                let h = handler.clone();
                global
                    .on_query_edited(move |query| h(SettingsEvent::QueryEdited(query.to_string())));
                let h = handler.clone();
                global
                    .on_select_section(move |key| h(SettingsEvent::SelectSection(key.to_string())));
                let h = handler.clone();
                global.on_value_changed(move |field_id, checked, text| {
                    h(SettingsEvent::ValueChanged {
                        field_id: field_id.to_string(),
                        checked,
                        text: text.to_string(),
                    })
                });
                let h = handler.clone();
                global.on_save(move || h(SettingsEvent::Save));
                let h = handler.clone();
                global.on_cancel(move || h(SettingsEvent::Cancel));
                global.on_reset(move || handler(SettingsEvent::Reset));
            }

            fn publish_dock(&self, view: &$crate::docking::DockView) {
                use $crate::slint::{ComponentHandle as _, ModelRc, VecModel};
                let px = |value: f64| value as f32;
                let options = |items: &[(String, String)]| {
                    ModelRc::new(VecModel::from(
                        items
                            .iter()
                            .map(|(value, label)| SelectOption {
                                value: value.as_str().into(),
                                label: label.as_str().into(),
                                enabled: true,
                            })
                            .collect::<Vec<_>>(),
                    ))
                };
                let global = self.global::<ShellDock>();
                let panels: Vec<DockPanelView> = view
                    .panels
                    .iter()
                    .map(|panel| DockPanelView {
                        id: panel.id.as_str().into(),
                        title: panel.title.as_str().into(),
                        viewport: panel.viewport,
                        x: px(panel.rect.x),
                        y: px(panel.rect.y),
                        width: px(panel.rect.width),
                        height: px(panel.rect.height),
                        visible: panel.visible,
                        floating: panel.floating,
                        maximized: panel.maximized,
                        z: panel.z,
                        group_id: panel.group_id.as_str().into(),
                        tabs: ModelRc::new(VecModel::from(
                            panel
                                .tabs
                                .iter()
                                .map(|tab| DockTab {
                                    id: tab.id.as_str().into(),
                                    title: tab.title.as_str().into(),
                                    active: tab.active,
                                })
                                .collect::<Vec<_>>(),
                        )),
                        failed: panel.failed,
                        moving: panel.moving,
                    })
                    .collect();
                global.set_panels(ModelRc::new(VecModel::from(panels)));
                let separators: Vec<DockSeparatorView> = view
                    .separators
                    .iter()
                    .map(|separator| DockSeparatorView {
                        id: separator.id.as_str().into(),
                        horizontal: separator.horizontal,
                        x: px(separator.rect.x),
                        y: px(separator.rect.y),
                        width: px(separator.rect.width),
                        height: px(separator.rect.height),
                        label: separator.label.as_str().into(),
                        value: separator.value as f32,
                        min: separator.min as f32,
                        max: separator.max as f32,
                    })
                    .collect();
                global.set_separators(ModelRc::new(VecModel::from(separators)));
                global.set_canvas_width(px(view.canvas.width));
                global.set_canvas_height(px(view.canvas.height));
                global.set_maximized(view.maximized);
                global.set_drop_visible(view.drop.is_some());
                if let Some(drop) = &view.drop {
                    global.set_drop_x(px(drop.rect.x));
                    global.set_drop_y(px(drop.rect.y));
                    global.set_drop_width(px(drop.rect.width));
                    global.set_drop_height(px(drop.rect.height));
                    global.set_drop_placement(drop.placement.as_str().into());
                    global.set_drop_label(drop.label.as_str().into());
                }
                global.set_layouts_open(view.layouts_open);
                global.set_selected_layout(view.selected_layout.as_str().into());
                global.set_layout_options(options(
                    &view
                        .layout_names
                        .iter()
                        .map(|name| (name.clone(), name.clone()))
                        .collect::<Vec<_>>(),
                ));
                if global.get_layout_name() != view.layout_name.as_str() {
                    global.set_layout_name(view.layout_name.as_str().into());
                }
                global.set_persistent(view.persistent);
                global.set_hint(view.hint.as_str().into());
                global.set_dismissed_hint(view.dismissed_hint.as_str().into());
                global.set_error(view.error.as_str().into());
                global.set_notice(view.notice.as_str().into());
                global.set_detaching(view.detaching.as_str().into());
                let (moving_id, moving_title) = view.moving.clone().unwrap_or_default();
                global.set_moving_id(moving_id.into());
                global.set_moving_title(moving_title.into());
                global.set_move_targets(options(&view.move_targets));
                global.set_move_target(view.move_target.as_str().into());
                global.set_can_detach(view.can_detach);
                global.set_hotbox_visible(view.hotbox.is_some());
                if let Some((x, y)) = view.hotbox {
                    global.set_hotbox_x(px(x));
                    global.set_hotbox_y(px(y));
                }
            }

            fn publish_viewport_frames(&self, frames: &[$crate::viewport::controller::FrameView]) {
                use $crate::slint::{ComponentHandle as _, ModelRc, VecModel};
                let rows: Vec<ViewportFrame> = frames
                    .iter()
                    .map(|frame| ViewportFrame {
                        id: frame.id.as_str().into(),
                        image: frame.image.clone(),
                        error: frame.error.as_str().into(),
                        hint: frame.hint.as_str().into(),
                        can_fit_selection: frame.can_fit_selection,
                        badge: frame.badge.as_str().into(),
                    })
                    .collect();
                self.global::<ShellViewports>()
                    .set_frames(ModelRc::new(VecModel::from(rows)));
            }

            fn on_viewport_event(
                &self,
                handler: ::std::boxed::Box<dyn Fn($crate::viewport::controller::ViewportEvent)>,
            ) {
                use $crate::slint::{ComponentHandle as _, Model as _};
                use $crate::viewport::controller::{Modifiers, ViewportEvent};
                let handler = ::std::rc::Rc::new(handler);
                let global = self.global::<ShellViewports>();
                global.on_frame(|frames, id| {
                    frames
                        .iter()
                        .find(|frame| frame.id == id)
                        .unwrap_or_default()
                });
                let h = handler.clone();
                global.on_pointer(move |id, kind, button, x, y, modifiers| {
                    h(ViewportEvent::pointer(
                        &id,
                        kind,
                        button,
                        f64::from(x),
                        f64::from(y),
                        modifiers,
                    ))
                });
                let h = handler.clone();
                global.on_wheel(move |id, delta_y, x, y, modifiers| {
                    h(ViewportEvent::Wheel {
                        id: id.to_string(),
                        delta_y: f64::from(delta_y),
                        x: f64::from(x),
                        y: f64::from(y),
                        modifiers: Modifiers::from_bits(modifiers),
                    })
                });
                let h = handler.clone();
                global.on_resized(move |id, width, height| {
                    h(ViewportEvent::Resized {
                        id: id.to_string(),
                        width: f64::from(width),
                        height: f64::from(height),
                    })
                });
                global.on_command(move |id, command| {
                    handler(ViewportEvent::Command {
                        id: id.to_string(),
                        command: command.to_string(),
                    })
                });
                // Viewports reported their size before these handlers existed.
                global.set_size_request(global.get_size_request() + 1);
            }

            fn on_dock_event(
                &self,
                handler: ::std::boxed::Box<dyn Fn($crate::docking::DockEvent)>,
            ) {
                use $crate::slint::{ComponentHandle as _, Model as _};
                let handler = ::std::rc::Rc::new(handler);
                let global = self.global::<ShellDock>();
                global.on_panel(|panels, id| {
                    panels
                        .iter()
                        .find(|panel| panel.id == id)
                        .unwrap_or_default()
                });
                let h = handler.clone();
                global.on_event(move |kind, id, x, y| {
                    if let Some(event) = $crate::docking::DockEvent::from_parts(
                        &kind,
                        &id,
                        f64::from(x),
                        f64::from(y),
                    ) {
                        h(event);
                    }
                });
                // The surface reported its size before this handler existed.
                global.set_size_request(global.get_size_request() + 1);
                global.on_resized(
                    move |width, height, window_x, window_y, window_width, window_height| {
                        handler($crate::docking::DockEvent::Resized {
                            width: f64::from(width),
                            height: f64::from(height),
                            window_x: f64::from(window_x),
                            window_y: f64::from(window_y),
                            window_width: f64::from(window_width),
                            window_height: f64::from(window_height),
                        })
                    },
                );
            }
        }
    };
}

#[cfg(test)]
mod generated {
    slint::include_modules!();
}

#[cfg(test)]
mod tests;
