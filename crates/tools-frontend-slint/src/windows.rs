//! Native windows for one project, after `packages/host` (`session.ts`,
//! `windowCommands.ts`, `ownerSession.ts`) and the window registry of
//! `tools-frontend-host-tauri`.
//!
//! Every window of a Slint app lives in one process, so the host is in-process:
//!
//! - [`WindowHost`] owns which window shows which panels. Dragging a panel out
//!   of a window (or "Move to new window") opens a new native window for the
//!   same project through the app's [`WindowFactory`] and moves the panel to
//!   it. Closing a window returns its panels to the window they came from, or
//!   to any surviving window; "Return to main window" does the same on purpose.
//! - [`WindowHost::window_commands`] is `createWindowCommands`: palette and menu
//!   actions with the same disabled reasons.
//! - [`OwnerSession`] is `createOwnerSession`: windows that don't own the
//!   workspace send intents to the one that does, checked against the
//!   selection they were based on.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::{Rc, Weak};

use crate::commands::Action;
use crate::docking::DockController;

/// Where [`WindowHost::detach_placed`] puts the new window.
#[derive(Clone, Copy)]
enum Placement {
    /// A point in the source window where the panel was dropped.
    Dropped((f64, f64)),
    /// The top left, on the desktop.
    Screen((f64, f64)),
}

/// Where a window sits in the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowIdentity {
    pub app_id: String,
    pub project_id: String,
    pub session_id: String,
    pub window_id: String,
    pub generation: u32,
    /// Opened by a detach (`secondary` in `WindowIdentity`).
    pub secondary: bool,
}

impl WindowIdentity {
    /// The docking persistence scope (`persistenceScope` in session.ts).
    pub fn persistence_scope(&self) -> crate::docking::PersistenceScope {
        crate::docking::PersistenceScope {
            workspace_id: format!("{}:{}", self.app_id, self.project_id),
            window_id: self.window_id.clone(),
        }
    }
}

/// A window the host manages. [`ShellHostedWindow`] implements it for any
/// [`crate::ShellWindow`] with a dock.
pub trait HostedWindow {
    /// Restricts the window's dock to these panels.
    fn set_owned_panels(&self, panels: &[String]);
    fn show(&self) -> Result<(), String>;
    /// Hides the window for good (the host already moved its panels).
    fn close(&self);
    /// Top-left of the window on screen, in logical pixels.
    fn position(&self) -> (f64, f64);
    fn set_position(&self, x: f64, y: f64);
}

/// Creates the native window for an identity, showing `panels` (the panels it
/// starts with). The factory installs the runtime, the dock and its commands,
/// and registers the window's close request with
/// [`WindowHost::window_close_requested`] (see [`ShellHostedWindow::new`]).
pub type WindowFactory =
    Rc<dyn Fn(&WindowHost, &WindowIdentity, &[String]) -> Result<Rc<dyn HostedWindow>, String>>;

/// Called with a window id and the panels it now owns.
pub type OwnershipListener = Rc<dyn Fn(&str, &[String])>;
/// Runs an intent at the owner against its current selection.
pub type IntentExecutor<S, I> = Rc<dyn Fn(&I, &S) -> Result<(), String>>;
type SelectionListener<S> = Rc<dyn Fn(&OwnerSelection<S>)>;
type OwnershipUpdate = (String, Vec<String>, Option<Rc<dyn HostedWindow>>);

/// The most windows one session may open (the registry's limit).
pub const WINDOW_LIMIT: usize = 32;

struct Record {
    identity: WindowIdentity,
    source: Option<String>,
    panels: BTreeSet<String>,
    window: Option<Rc<dyn HostedWindow>>,
}

struct HostState {
    app_id: String,
    project_id: String,
    session_id: String,
    panel_ids: Vec<String>,
    windows: BTreeMap<String, Record>,
    next_window: u32,
    revision: u64,
    factory: WindowFactory,
    listeners: Vec<OwnershipListener>,
    /// Main closed: every window goes, the session ends.
    ended: bool,
}

/// The windows of one project. Cloning shares it.
#[derive(Clone)]
pub struct WindowHost {
    state: Rc<RefCell<HostState>>,
}

impl fmt::Debug for WindowHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("WindowHost")
            .field("windows", &state.windows.keys().collect::<Vec<_>>())
            .field("revision", &state.revision)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowError {
    UnknownWindow,
    NotOwned,
    WindowLimit,
    MainCannotReturn,
    MainAlreadyOpen,
    Ended,
    Factory(String),
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownWindow => "Unknown window",
            Self::NotOwned => "This window does not own the panel",
            Self::WindowLimit => "Window limit exceeded",
            Self::MainCannotReturn => "This is already the main window",
            Self::MainAlreadyOpen => "The main window is already open",
            Self::Ended => "Window host session has ended",
            Self::Factory(message) => return write!(f, "Could not open the new window. {message}"),
        })
    }
}

impl std::error::Error for WindowError {}

impl WindowHost {
    /// Creates the session's host. `panel_ids` are every registered panel;
    /// [`open_main`](Self::open_main) gives them all to the main window.
    pub fn new(
        app_id: impl Into<String>,
        project_id: impl Into<String>,
        panel_ids: Vec<String>,
        factory: WindowFactory,
    ) -> Self {
        let state = HostState {
            app_id: app_id.into(),
            project_id: project_id.into(),
            session_id: format!("session-{}", std::process::id()),
            panel_ids,
            windows: BTreeMap::new(),
            next_window: 1,
            revision: 0,
            factory,
            listeners: Vec::new(),
            ended: false,
        };
        Self {
            state: Rc::new(RefCell::new(state)),
        }
    }

    /// Opens the main window with every panel.
    pub fn open_main(&self) -> Result<Rc<dyn HostedWindow>, WindowError> {
        let (identity, panels, factory) = {
            let state = self.state.borrow();
            if state.ended {
                return Err(WindowError::Ended);
            }
            if state.windows.contains_key("main") {
                return Err(WindowError::MainAlreadyOpen);
            }
            let identity = WindowIdentity {
                app_id: state.app_id.clone(),
                project_id: state.project_id.clone(),
                session_id: state.session_id.clone(),
                window_id: "main".into(),
                generation: 1,
                secondary: false,
            };
            (identity, state.panel_ids.clone(), state.factory.clone())
        };
        let window = factory(self, &identity, &panels).map_err(WindowError::Factory)?;
        {
            let mut state = self.state.borrow_mut();
            state.windows.insert(
                "main".into(),
                Record {
                    identity,
                    source: None,
                    panels: panels.iter().cloned().collect(),
                    window: Some(window.clone()),
                },
            );
            state.revision += 1;
        }
        window.set_owned_panels(&panels);
        if let Err(message) = window.show() {
            // A main window that never appeared owns nothing.
            {
                let mut state = self.state.borrow_mut();
                state.windows.remove("main");
                state.revision += 1;
            }
            window.close();
            return Err(WindowError::Factory(message));
        }
        Ok(window)
    }

    pub fn identity(&self, window_id: &str) -> Option<WindowIdentity> {
        self.state
            .borrow()
            .windows
            .get(window_id)
            .map(|record| record.identity.clone())
    }

    /// The window ids, main first.
    pub fn window_ids(&self) -> Vec<String> {
        let state = self.state.borrow();
        let mut ids: Vec<String> = state.windows.keys().cloned().collect();
        ids.sort_by_key(|id| (id != "main", id.clone()));
        ids
    }

    /// The panels a window shows (`ownedPanelIds`).
    pub fn owned_panels(&self, window_id: &str) -> Vec<String> {
        let state = self.state.borrow();
        let Some(record) = state.windows.get(window_id) else {
            return Vec::new();
        };
        state
            .panel_ids
            .iter()
            .filter(|id| record.panels.contains(*id))
            .cloned()
            .collect()
    }

    /// The window that shows `panel_id`.
    pub fn owner_of(&self, panel_id: &str) -> Option<String> {
        self.state
            .borrow()
            .windows
            .iter()
            .find(|(_, record)| record.panels.contains(panel_id))
            .map(|(id, _)| id.clone())
    }

    /// Bumped on every ownership change (`ownership_revision`).
    pub fn revision(&self) -> u64 {
        self.state.borrow().revision
    }

    /// Calls `listener(window_id, owned_panels)` after ownership changes.
    pub fn subscribe(&self, listener: impl Fn(&str, &[String]) + 'static) {
        self.state.borrow_mut().listeners.push(Rc::new(listener));
    }

    fn check_detach(&self, window_id: &str, panel_id: &str) -> Result<(), WindowError> {
        let state = self.state.borrow();
        if state.ended {
            return Err(WindowError::Ended);
        }
        let record = state
            .windows
            .get(window_id)
            .ok_or(WindowError::UnknownWindow)?;
        if !record.panels.contains(panel_id) {
            return Err(WindowError::NotOwned);
        }
        if state.windows.len() >= WINDOW_LIMIT {
            return Err(WindowError::WindowLimit);
        }
        Ok(())
    }

    /// Whether `window_id` may move `panel_id` to a new window.
    pub fn can_detach(&self, window_id: &str, panel_id: &str) -> bool {
        self.check_detach(window_id, panel_id).is_ok()
    }

    /// Opens a new window for `panel_id` (owned by `window_id`) and moves the
    /// panel there. `at` is a point in the source window where the panel was
    /// dropped; the new window opens there. Returns the new window's id.
    pub fn detach(
        &self,
        window_id: &str,
        panel_id: &str,
        at: Option<(f64, f64)>,
    ) -> Result<String, WindowError> {
        self.detach_placed(window_id, panel_id, at.map(Placement::Dropped))
    }

    /// Like [`detach`](Self::detach), but the new window's top left is put at
    /// `screen`, a point of the desktop in logical coordinates: what
    /// [`monitors`] reports, so a panel can be sent to another monitor from a
    /// command (`point_on_other_monitor`).
    pub fn detach_to(
        &self,
        window_id: &str,
        panel_id: &str,
        screen: (f64, f64),
    ) -> Result<String, WindowError> {
        self.detach_placed(window_id, panel_id, Some(Placement::Screen(screen)))
    }

    fn detach_placed(
        &self,
        window_id: &str,
        panel_id: &str,
        placement: Option<Placement>,
    ) -> Result<String, WindowError> {
        self.check_detach(window_id, panel_id)?;
        let (identity, factory, source_position) = {
            let mut state = self.state.borrow_mut();
            let number = state.next_window;
            state.next_window += 1;
            let source = &state.windows[window_id];
            let identity = WindowIdentity {
                window_id: format!("host-{number}"),
                generation: 1,
                secondary: true,
                ..source.identity.clone()
            };
            let position = source.window.as_ref().map(|window| window.position());
            (identity, state.factory.clone(), position)
        };
        let panels = vec![panel_id.to_owned()];
        // The destination exists before ownership moves: a failed window
        // leaves the panel where it was (the registry's ready handshake).
        let window = factory(self, &identity, &panels).map_err(WindowError::Factory)?;
        match (placement, source_position) {
            (Some(Placement::Dropped((at_x, at_y))), Some((x, y))) => {
                window.set_position(x + at_x - 40.0, y + at_y - 20.0)
            }
            (Some(Placement::Screen((x, y))), _) => window.set_position(x, y),
            _ => {}
        }
        window.set_owned_panels(&panels);
        if let Err(message) = window.show() {
            window.close();
            return Err(WindowError::Factory(message));
        }
        let id = identity.window_id.clone();
        {
            let mut state = self.state.borrow_mut();
            if let Some(source) = state.windows.get_mut(window_id) {
                source.panels.remove(panel_id);
            }
            state.windows.insert(
                id.clone(),
                Record {
                    identity,
                    source: Some(window_id.to_owned()),
                    panels: panels.iter().cloned().collect(),
                    window: Some(window),
                },
            );
            state.revision += 1;
        }
        self.publish(&[window_id, &id]);
        Ok(id)
    }

    /// "Return to main window": closes a secondary window and gives its panels
    /// back.
    pub fn return_to_main(&self, window_id: &str) -> Result<(), WindowError> {
        {
            let state = self.state.borrow();
            let record = state
                .windows
                .get(window_id)
                .ok_or(WindowError::UnknownWindow)?;
            if !record.identity.secondary {
                return Err(WindowError::MainCannotReturn);
            }
        }
        self.close(window_id);
        Ok(())
    }

    /// The user closed a window (wire the window's close request here). A
    /// secondary window's panels return; closing main ends the session and
    /// closes every window.
    pub fn window_close_requested(&self, window_id: &str) {
        let is_main = self
            .identity(window_id)
            .is_some_and(|identity| !identity.secondary);
        if is_main {
            self.end_session();
        } else {
            self.close(window_id);
        }
    }

    /// Closes every window (main last).
    pub fn end_session(&self) {
        let windows: Vec<Rc<dyn HostedWindow>> = {
            let mut state = self.state.borrow_mut();
            state.ended = true;
            state.revision += 1;
            let mut ids: Vec<String> = state.windows.keys().cloned().collect();
            ids.sort_by_key(|id| id == "main");
            ids.iter()
                .filter_map(|id| state.windows.remove(id))
                .filter_map(|record| record.window)
                .collect()
        };
        for window in windows {
            window.close();
        }
    }

    /// Removes a window, returning its panels to the window they came from
    /// when it is still open, or else to main or any surviving window.
    pub fn close(&self, window_id: &str) {
        let (closed, target) = {
            let mut state = self.state.borrow_mut();
            let Some(record) = state.windows.remove(window_id) else {
                return;
            };
            state.revision += 1;
            let target = record
                .source
                .clone()
                .filter(|source| state.windows.contains_key(source))
                .or_else(|| {
                    state
                        .windows
                        .contains_key("main")
                        .then(|| "main".to_owned())
                })
                .or_else(|| state.windows.keys().next().cloned());
            // Windows opened from the closed one now return to its target.
            for other in state.windows.values_mut() {
                if other.source.as_deref() == Some(window_id) {
                    other.source = target.clone();
                }
            }
            if let Some(target) = &target {
                state
                    .windows
                    .get_mut(target)
                    .expect("target exists")
                    .panels
                    .extend(record.panels.iter().cloned());
            }
            (record.window, target)
        };
        if let Some(window) = closed {
            window.close();
        }
        if let Some(target) = target {
            self.publish(&[&target]);
        }
    }

    fn publish(&self, window_ids: &[&str]) {
        let (updates, listeners) = {
            let state = self.state.borrow();
            let updates: Vec<OwnershipUpdate> = window_ids
                .iter()
                .filter_map(|id| {
                    state.windows.get(*id).map(|record| {
                        (
                            (*id).to_owned(),
                            state
                                .panel_ids
                                .iter()
                                .filter(|panel| record.panels.contains(*panel))
                                .cloned()
                                .collect(),
                            record.window.clone(),
                        )
                    })
                })
                .collect();
            (updates, state.listeners.clone())
        };
        for (id, panels, window) in updates {
            if let Some(window) = window {
                window.set_owned_panels(&panels);
            }
            for listener in &listeners {
                listener(&id, &panels);
            }
        }
    }

    /// Palette and menu actions for `window_id` (`createWindowCommands`):
    /// "Move <panel> to a new window" for each of `panels` (panel id, label)
    /// and "Return to main window". Each re-checks ownership when run.
    pub fn window_commands(&self, window_id: &str, panels: &[(&str, &str)]) -> Vec<Action> {
        fn host(weak: &Weak<RefCell<HostState>>) -> Option<WindowHost> {
            Weak::upgrade(weak).map(|state| WindowHost { state })
        }
        let weak = Rc::downgrade(&self.state);
        let mut actions: Vec<Action> = panels
            .iter()
            .map(|(panel_id, label)| {
                let (check, run) = (weak.clone(), weak.clone());
                let (window, panel) = (window_id.to_owned(), (*panel_id).to_owned());
                let (run_window, run_panel) = (window.clone(), panel.clone());
                Action::new(format!("window.detach.{panel_id}"), *label)
                    .group("Window")
                    // Re-checked whenever the action is shown or run.
                    .availability(move || match host(&check) {
                        Some(host) => host
                            .check_detach(&window, &panel)
                            .err()
                            .map(|error| error.to_string()),
                        None => Some("Window host is unavailable".to_owned()),
                    })
                    .on_invoke(move || {
                        if let Some(host) = host(&run)
                            && let Err(error) = host.detach(&run_window, &run_panel, None)
                        {
                            eprintln!("{error}");
                        }
                    })
            })
            .collect();
        let (check, run) = (weak.clone(), weak);
        let (window, run_window) = (window_id.to_owned(), window_id.to_owned());
        actions.push(
            Action::new("window.return-to-main", "Return to main window")
                .group("Window")
                .availability(
                    move || match host(&check).and_then(|host| host.identity(&window)) {
                        Some(identity) if identity.secondary => None,
                        Some(_) => Some(WindowError::MainCannotReturn.to_string()),
                        None => Some(WindowError::UnknownWindow.to_string()),
                    },
                )
                .on_invoke(move || {
                    if let Some(host) = host(&run) {
                        let _ = host.return_to_main(&run_window);
                    }
                }),
        );
        actions
    }
}

/// [`HostedWindow`] for a shell window and its dock.
pub struct ShellHostedWindow<W: crate::ShellWindow> {
    pub window: W,
    pub dock: DockController,
    /// Republished whenever this window's panels change, so window
    /// commands' enabled states stay current in the menus and palette.
    commands: RefCell<Option<Rc<crate::Commands>>>,
}

impl<W: crate::ShellWindow> ShellHostedWindow<W> {
    /// Wraps a window and routes its close button to `host`.
    pub fn new(
        host: &WindowHost,
        identity: &WindowIdentity,
        window: W,
        dock: DockController,
    ) -> Rc<Self> {
        let weak = Rc::downgrade(&host.state);
        let window_id = identity.window_id.clone();
        window.window().on_close_requested(move || {
            if let Some(state) = Weak::upgrade(&weak) {
                WindowHost { state }.window_close_requested(&window_id);
            }
            slint::CloseRequestResponse::HideWindow
        });
        Rc::new(Self {
            window,
            dock,
            commands: RefCell::new(None),
        })
    }

    /// Sets the window's commands (`ShellWindow::set_commands`) and keeps
    /// them current as the host moves panels.
    pub fn set_commands(&self, commands: Rc<crate::Commands>) {
        self.window.set_commands(commands.clone());
        *self.commands.borrow_mut() = Some(commands);
    }
}

impl<W: crate::ShellWindow> HostedWindow for ShellHostedWindow<W> {
    fn set_owned_panels(&self, panels: &[String]) {
        self.dock.set_owned_panels(Some(panels.to_vec()));
        let commands = self.commands.borrow().clone();
        if let Some(commands) = commands {
            self.window.set_commands(commands);
        }
    }
    fn show(&self) -> Result<(), String> {
        self.window.show().map_err(|error| error.to_string())
    }
    fn close(&self) {
        let _ = self.window.hide();
    }
    fn position(&self) -> (f64, f64) {
        let window = self.window.window();
        let position = window.position().to_logical(window.scale_factor());
        (f64::from(position.x), f64::from(position.y))
    }
    fn set_position(&self, x: f64, y: f64) {
        self.window
            .window()
            .set_position(slint::LogicalPosition::new(x as f32, y as f32));
    }
}

/// A selection published by the window that owns the workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnerSelection<S> {
    pub selection: S,
    pub sequence: u64,
    pub owner: String,
}

/// One window's side of the owner session.
pub struct OwnerParticipant<S, I> {
    pub window_id: String,
    pub owns_workspace: Box<dyn Fn() -> bool>,
    pub ready: Box<dyn Fn() -> bool>,
    pub get_selection: Box<dyn Fn() -> S>,
    pub execute: IntentExecutor<S, I>,
}

struct OwnerState<S, I> {
    participants: Vec<OwnerParticipant<S, I>>,
    current: Option<OwnerSelection<S>>,
    sequence: u64,
    listeners: Vec<SelectionListener<S>>,
}

/// Application-scoped routing of intents to the live workspace owner
/// (`createOwnerSession`). In-process, so messages are calls; the rules are
/// the same: only the owner executes, and an intent based on a selection that
/// has since changed is rejected ("Stale selection; resync selection").
pub struct OwnerSession<S, I> {
    state: Rc<RefCell<OwnerState<S, I>>>,
}

impl<S, I> Clone for OwnerSession<S, I> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

impl<S: Clone + PartialEq + 'static, I: 'static> Default for OwnerSession<S, I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Clone + PartialEq + 'static, I: 'static> OwnerSession<S, I> {
    pub fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(OwnerState {
                participants: Vec::new(),
                current: None,
                sequence: 0,
                listeners: Vec::new(),
            })),
        }
    }

    pub fn join(&self, participant: OwnerParticipant<S, I>) {
        self.state.borrow_mut().participants.push(participant);
    }

    pub fn leave(&self, window_id: &str) {
        self.state
            .borrow_mut()
            .participants
            .retain(|participant| participant.window_id != window_id);
    }

    pub fn subscribe(&self, listener: impl Fn(&OwnerSelection<S>) + 'static) {
        self.state.borrow_mut().listeners.push(Rc::new(listener));
    }

    fn owner(&self) -> Option<usize> {
        self.state
            .borrow()
            .participants
            .iter()
            .position(|participant| (participant.ready)() && (participant.owns_workspace)())
    }

    /// The owner's current selection, numbered: the number grows when it changes.
    fn snapshot(&self) -> Option<OwnerSelection<S>> {
        let index = self.owner()?;
        let (selection, owner) = {
            let state = self.state.borrow();
            let participant = &state.participants[index];
            ((participant.get_selection)(), participant.window_id.clone())
        };
        let mut state = self.state.borrow_mut();
        let unchanged = state
            .current
            .as_ref()
            .is_some_and(|current| current.owner == owner && current.selection == selection);
        if !unchanged {
            state.sequence += 1;
            state.current = Some(OwnerSelection {
                selection,
                sequence: state.sequence,
                owner,
            });
        }
        state.current.clone()
    }

    /// Announces the owner's selection to every window (`publishSelection`).
    pub fn publish_selection(&self) -> Option<OwnerSelection<S>> {
        let snapshot = self.snapshot()?;
        let listeners = self.state.borrow().listeners.clone();
        for listener in listeners {
            listener(&snapshot);
        }
        Some(snapshot)
    }

    /// The selection as the owner has it now (`requestSelection`).
    pub fn request_selection(&self) -> Result<OwnerSelection<S>, String> {
        self.snapshot()
            .ok_or_else(|| "Session owner is unavailable or changed".to_owned())
    }

    /// Runs `intent` at the owner, provided the selection is still `expected`.
    pub fn dispatch_intent(&self, intent: &I, expected: &OwnerSelection<S>) -> Result<(), String> {
        let current = self
            .snapshot()
            .ok_or_else(|| "Session owner is unavailable or changed".to_owned())?;
        if current.owner != expected.owner {
            return Err("Session owner is unavailable or changed".into());
        }
        if current.sequence != expected.sequence || current.selection != expected.selection {
            return Err("Stale selection; resync selection".into());
        }
        let index = self
            .owner()
            .ok_or_else(|| "Session owner is unavailable or changed".to_owned())?;
        // No borrow is held while the app's code runs: it may publish its
        // new selection or dispatch again.
        let execute = self.state.borrow().participants[index].execute.clone();
        execute(intent, &current.selection)?;
        // A failed announcement must not fail a completed write.
        self.publish_selection();
        Ok(())
    }
}

// --- monitors ----------------------------------------------------------------
/// One display, in the logical coordinates of the window it was asked
/// through: the coordinates [`WindowHost::detach`] and
/// [`HostedWindow::set_position`] take (the desktop's physical pixels divided
/// by that window's scale factor). `scale_factor` is the monitor's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub name: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale_factor: f64,
    pub primary: bool,
}

impl Monitor {
    /// Whether the point is on this monitor.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
}

/// The displays, primary first, as the window system reports them through
/// `window`. Empty when the window has no native window (not shown yet, or
/// another backend such as the testing one).
pub fn monitors(window: &slint::Window) -> Vec<Monitor> {
    use slint::winit_031::WinitWindowAccessor;
    use std::borrow::Cow;
    let scale = f64::from(window.scale_factor());
    window
        .with_winit_window(|native| {
            let primary = native.primary_monitor();
            let mut out: Vec<Monitor> = native
                .available_monitors()
                .filter_map(|handle| {
                    let position = handle.position()?;
                    let size = handle.current_video_mode()?.size();
                    Some(Monitor {
                        name: handle.name().map(Cow::into_owned),
                        x: f64::from(position.x) / scale,
                        y: f64::from(position.y) / scale,
                        width: f64::from(size.width) / scale,
                        height: f64::from(size.height) / scale,
                        scale_factor: handle.scale_factor(),
                        primary: primary.as_ref() == Some(&handle),
                    })
                })
                .collect();
            out.sort_by_key(|monitor| !monitor.primary);
            out
        })
        .unwrap_or_default()
}

/// A point to put a window on a monitor other than the one `at` is on: the
/// top left of the first such monitor, inset by `inset` pixels. None with a
/// single monitor.
pub fn point_on_other_monitor(
    monitors: &[Monitor],
    at: (f64, f64),
    inset: f64,
) -> Option<(f64, f64)> {
    monitors
        .iter()
        .find(|monitor| !monitor.contains(at.0, at.1))
        .map(|monitor| (monitor.x + inset, monitor.y + inset))
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
