//! Toast notifications, after `ToastProvider` and `toast` in Toast.tsx.
//!
//! A [`ToastManager`] belongs to one window. `show` appends a toast (or
//! replaces the visible one with the same dedupe key), each toast dismisses
//! itself after its duration, the timer pauses while the pointer is over it,
//! and dismissal plays a 200 ms exit before the toast is removed. Toasts with
//! an action wait, timer stopped, while a modal is open.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use slint::{Timer, TimerMode};

/// The exit transition length (`transition: opacity 200ms, transform 200ms`).
pub const EXIT_DURATION: Duration = Duration::from_millis(200);
/// The default auto-dismiss delay.
pub const DEFAULT_DURATION: Duration = Duration::from_millis(5000);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// An action button on a toast. Running it dismisses the toast.
#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub on_click: Rc<dyn Fn()>,
}

impl ToastAction {
    pub fn new(label: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            on_click: Rc::new(on_click),
        }
    }
}

#[derive(Clone)]
pub struct ToastOptions {
    pub kind: ToastKind,
    pub title: Option<String>,
    /// `None` keeps the toast until it is dismissed.
    pub duration: Option<Duration>,
    pub dismissible: bool,
    pub action: Option<ToastAction>,
    /// A visible toast with the same non-empty key is replaced instead of
    /// stacking, and its timer restarts.
    pub dedupe_key: Option<String>,
}

impl Default for ToastOptions {
    fn default() -> Self {
        Self {
            kind: ToastKind::Info,
            title: None,
            duration: Some(DEFAULT_DURATION),
            dismissible: true,
            action: None,
            dedupe_key: None,
        }
    }
}

impl ToastOptions {
    pub fn kind(kind: ToastKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn duration(mut self, duration: Option<Duration>) -> Self {
        self.duration = duration;
        self
    }
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }
    pub fn action(mut self, action: ToastAction) -> Self {
        self.action = Some(action);
        self
    }
    pub fn dedupe_key(mut self, key: impl Into<String>) -> Self {
        self.dedupe_key = Some(key.into());
        self
    }
}

/// A toast as the Slint `ToastEntry` struct carries it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToastView {
    pub id: String,
    pub kind: ToastKind,
    pub title: String,
    pub message: String,
    pub action_label: String,
    pub dismissible: bool,
    pub exiting: bool,
}

/// What the toast layer reports back.
#[derive(Clone, Debug, PartialEq)]
pub enum ToastEvent {
    Dismiss(String),
    Action(String),
    Hover(String, bool),
    /// A modal opened (true) or the last one closed (false).
    ModalChanged(bool),
}

/// Where a manager publishes toasts. [`ShellWindow`](crate::ShellWindow)
/// windows implement it through `shell_window!`; tests can use closures.
pub trait ToastSink {
    fn publish(&self, toasts: &[ToastView]);
    /// Whether a modal is open (toasts with actions wait).
    fn modal_open(&self) -> bool;
    /// The clock used to measure paused time. Tests substitute a mocked one.
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A [`ToastSink`] from two closures.
pub struct CallbackSink<P, M> {
    pub publish: P,
    pub modal_open: M,
}

impl<P: Fn(&[ToastView]), M: Fn() -> bool> ToastSink for CallbackSink<P, M> {
    fn publish(&self, toasts: &[ToastView]) {
        (self.publish)(toasts)
    }
    fn modal_open(&self) -> bool {
        (self.modal_open)()
    }
}

struct Entry {
    view: ToastView,
    action: Option<ToastAction>,
    dedupe_key: Option<String>,
    duration: Option<Duration>,
    /// Time left before the exit starts.
    remaining: Duration,
    /// When the running timer started, if it is running.
    started: Option<Instant>,
    hovered: bool,
    timer: Timer,
    exit_timer: Timer,
}

struct State {
    entries: Vec<Entry>,
    next_id: u64,
    sink: Box<dyn ToastSink>,
}

/// The toast store of one window. Cloning shares it.
#[derive(Clone)]
pub struct ToastManager {
    state: Rc<RefCell<State>>,
}

impl ToastManager {
    pub fn new(sink: impl ToastSink + 'static) -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                entries: Vec::new(),
                next_id: 1,
                sink: Box::new(sink),
            })),
        }
    }

    /// Shows a toast and returns its id.
    pub fn show(&self, message: impl Into<String>, options: ToastOptions) -> String {
        let key = options.dedupe_key.filter(|key| !key.is_empty());
        let duration = options.duration.filter(|duration| !duration.is_zero());
        let mut state = self.state.borrow_mut();
        let id = match &key {
            Some(key) => format!("toast-key:{key}"),
            None => {
                state.next_id += 1;
                format!("toast-{}", state.next_id - 1)
            }
        };
        let view = ToastView {
            id: id.clone(),
            kind: options.kind,
            title: options.title.unwrap_or_default(),
            message: message.into(),
            action_label: options
                .action
                .as_ref()
                .map(|action| action.label.clone())
                .unwrap_or_default(),
            dismissible: options.dismissible,
            exiting: false,
        };
        let replaced = key.as_ref().and_then(|key| {
            state
                .entries
                .iter()
                .position(|entry| entry.dedupe_key.as_deref() == Some(key))
        });
        let entry = Entry {
            view,
            action: options.action,
            dedupe_key: key,
            duration,
            remaining: duration.unwrap_or_default(),
            started: None,
            hovered: false,
            timer: Timer::default(),
            exit_timer: Timer::default(),
        };
        match replaced {
            Some(index) => {
                let old = std::mem::replace(&mut state.entries[index], entry);
                // A replacement keeps the pointer state of the toast it replaces.
                state.entries[index].hovered = old.hovered;
            }
            None => state.entries.push(entry),
        }
        drop(state);
        self.schedule(&id);
        self.publish();
        id
    }

    pub fn info(&self, message: impl Into<String>) -> String {
        self.show(message, ToastOptions::kind(ToastKind::Info))
    }
    pub fn success(&self, message: impl Into<String>) -> String {
        self.show(message, ToastOptions::kind(ToastKind::Success))
    }
    pub fn warning(&self, message: impl Into<String>) -> String {
        self.show(message, ToastOptions::kind(ToastKind::Warning))
    }
    pub fn error(&self, message: impl Into<String>) -> String {
        self.show(message, ToastOptions::kind(ToastKind::Error))
    }

    /// Starts the exit of a toast (the dismiss button).
    pub fn dismiss(&self, id: &str) {
        let mut state = self.state.borrow_mut();
        let Some(entry) = state.entries.iter_mut().find(|entry| entry.view.id == id) else {
            return;
        };
        if entry.view.exiting {
            return;
        }
        entry.view.exiting = true;
        entry.timer.stop();
        let weak = Rc::downgrade(&self.state);
        let id = id.to_owned();
        entry
            .exit_timer
            .start(TimerMode::SingleShot, EXIT_DURATION, move || {
                if let Some(state) = weak.upgrade() {
                    ToastManager { state }.remove(&id);
                }
            });
        drop(state);
        self.publish();
    }

    /// Removes a toast at once.
    pub fn remove(&self, id: &str) {
        self.state
            .borrow_mut()
            .entries
            .retain(|entry| entry.view.id != id);
        self.publish();
    }

    pub fn clear(&self) {
        self.state.borrow_mut().entries.clear();
        self.publish();
    }

    /// The toasts currently held, oldest first.
    pub fn views(&self) -> Vec<ToastView> {
        self.state
            .borrow()
            .entries
            .iter()
            .map(|entry| entry.view.clone())
            .collect()
    }

    /// Handles an event from the toast layer.
    pub fn handle(&self, event: ToastEvent) {
        match event {
            ToastEvent::Dismiss(id) => self.dismiss(&id),
            ToastEvent::Action(id) => {
                let action = self
                    .state
                    .borrow()
                    .entries
                    .iter()
                    .find(|entry| entry.view.id == id && !entry.view.exiting)
                    .and_then(|entry| entry.action.clone());
                if let Some(action) = action {
                    // The action may open a modal; the toast goes either way.
                    (action.on_click)();
                    self.remove(&id);
                }
            }
            ToastEvent::ModalChanged(open) => {
                // Action toasts are hidden while a modal is open: their timers
                // pause and resume with the time they had left.
                let ids: Vec<String> = self
                    .state
                    .borrow()
                    .entries
                    .iter()
                    .filter(|entry| entry.action.is_some())
                    .map(|entry| entry.view.id.clone())
                    .collect();
                if open {
                    let mut state = self.state.borrow_mut();
                    let now = state.sink.now();
                    for entry in state
                        .entries
                        .iter_mut()
                        .filter(|entry| entry.action.is_some())
                    {
                        Self::pause(entry, now);
                    }
                } else {
                    for id in ids {
                        self.schedule(&id);
                    }
                }
            }
            ToastEvent::Hover(id, hovered) => {
                {
                    let mut state = self.state.borrow_mut();
                    let now = state.sink.now();
                    let Some(entry) = state.entries.iter_mut().find(|entry| entry.view.id == id)
                    else {
                        return;
                    };
                    entry.hovered = hovered;
                    if hovered {
                        Self::pause(entry, now);
                    }
                }
                if !hovered {
                    self.schedule(&id);
                }
            }
        }
    }

    fn pause(entry: &mut Entry, now: Instant) {
        if let Some(started) = entry.started.take() {
            entry.remaining = entry
                .remaining
                .saturating_sub(now.saturating_duration_since(started));
            entry.timer.stop();
        }
    }

    /// (Re)starts the auto-dismiss timer of a toast unless it is paused.
    fn schedule(&self, id: &str) {
        let mut state = self.state.borrow_mut();
        let modal_open = state.sink.modal_open();
        let now = state.sink.now();
        let Some(entry) = state.entries.iter_mut().find(|entry| entry.view.id == id) else {
            return;
        };
        if entry.duration.is_none() || entry.hovered || entry.view.exiting {
            return;
        }
        let weak: Weak<RefCell<State>> = Rc::downgrade(&self.state);
        let id = id.to_owned();
        if entry.action.is_some() && modal_open {
            // Deferred: check again shortly; the timer does not run meanwhile.
            entry.started = None;
            entry.timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(250),
                move || {
                    if let Some(state) = weak.upgrade() {
                        ToastManager { state }.schedule(&id);
                    }
                },
            );
            return;
        }
        entry.started = Some(now);
        entry
            .timer
            .start(TimerMode::SingleShot, entry.remaining, move || {
                if let Some(state) = weak.upgrade() {
                    ToastManager { state }.dismiss(&id);
                }
            });
    }

    fn publish(&self) {
        let state = self.state.borrow();
        let views: Vec<ToastView> = state
            .entries
            .iter()
            .map(|entry| entry.view.clone())
            .collect();
        state.sink.publish(&views);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Clone)]
    struct Recorder {
        published: Rc<RefCell<Vec<ToastView>>>,
        modal: Rc<Cell<bool>>,
        start: Instant,
    }

    impl Default for Recorder {
        fn default() -> Self {
            Self {
                published: Rc::default(),
                modal: Rc::default(),
                start: Instant::now(),
            }
        }
    }

    impl ToastSink for Recorder {
        fn publish(&self, toasts: &[ToastView]) {
            *self.published.borrow_mut() = toasts.to_vec();
        }
        fn modal_open(&self) -> bool {
            self.modal.get()
        }
        fn now(&self) -> Instant {
            self.start + Duration::from_millis(i_slint_backend_testing::get_mocked_time())
        }
    }

    fn manager() -> (ToastManager, Recorder) {
        i_slint_backend_testing::init_no_event_loop();
        let recorder = Recorder::default();
        (ToastManager::new(recorder.clone()), recorder)
    }

    fn advance(duration: Duration) {
        i_slint_backend_testing::mock_elapsed_time(duration.as_millis() as u64);
    }

    #[test]
    fn toasts_stack_and_dedupe_by_key() {
        let (toasts, recorder) = manager();
        toasts.info("one");
        toasts.show(
            "two",
            ToastOptions::kind(ToastKind::Error).dedupe_key("sync"),
        );
        toasts.show(
            "three",
            ToastOptions::kind(ToastKind::Warning).dedupe_key("sync"),
        );
        let published = recorder.published.borrow();
        assert_eq!(
            published
                .iter()
                .map(|toast| toast.message.as_str())
                .collect::<Vec<_>>(),
            ["one", "three"]
        );
        assert_eq!(published[1].id, "toast-key:sync");
        assert_eq!(published[1].kind, ToastKind::Warning);
    }

    #[test]
    fn toasts_expire_after_their_duration_and_exit() {
        let (toasts, recorder) = manager();
        toasts.show(
            "saved",
            ToastOptions::kind(ToastKind::Success).duration(Some(Duration::from_millis(1000))),
        );
        advance(Duration::from_millis(999));
        assert!(!recorder.published.borrow()[0].exiting);
        advance(Duration::from_millis(2));
        assert!(recorder.published.borrow()[0].exiting);
        advance(EXIT_DURATION);
        assert!(recorder.published.borrow().is_empty());
    }

    #[test]
    fn hovering_pauses_the_timer() {
        let (toasts, recorder) = manager();
        let id = toasts.show(
            "hold",
            ToastOptions::default().duration(Some(Duration::from_millis(1000))),
        );
        advance(Duration::from_millis(600));
        toasts.handle(ToastEvent::Hover(id.clone(), true));
        advance(Duration::from_millis(5000));
        assert!(!recorder.published.borrow()[0].exiting);
        toasts.handle(ToastEvent::Hover(id, false));
        advance(Duration::from_millis(390));
        assert!(!recorder.published.borrow()[0].exiting);
        advance(Duration::from_millis(20));
        assert!(recorder.published.borrow()[0].exiting);
    }

    #[test]
    fn sticky_toasts_stay_and_actions_dismiss() {
        let (toasts, recorder) = manager();
        let ran = Rc::new(Cell::new(false));
        let flag = ran.clone();
        let id = toasts.show(
            "undo?",
            ToastOptions::default()
                .duration(None)
                .action(ToastAction::new("Undo", move || flag.set(true))),
        );
        advance(Duration::from_secs(60));
        assert_eq!(recorder.published.borrow().len(), 1);
        assert_eq!(recorder.published.borrow()[0].action_label, "Undo");
        toasts.handle(ToastEvent::Action(id));
        assert!(ran.get());
        assert!(recorder.published.borrow().is_empty());
    }

    #[test]
    fn a_modal_opening_pauses_a_running_action_toast() {
        let (toasts, recorder) = manager();
        toasts.show(
            "retry",
            ToastOptions::default()
                .duration(Some(Duration::from_millis(1000)))
                .action(ToastAction::new("Retry", || {})),
        );
        advance(Duration::from_millis(400));
        recorder.modal.set(true);
        toasts.handle(ToastEvent::ModalChanged(true));
        advance(Duration::from_secs(5));
        assert!(
            !recorder.published.borrow()[0].exiting,
            "the hidden toast keeps its action"
        );
        recorder.modal.set(false);
        toasts.handle(ToastEvent::ModalChanged(false));
        advance(Duration::from_millis(590));
        assert!(!recorder.published.borrow()[0].exiting);
        advance(Duration::from_millis(20));
        assert!(recorder.published.borrow()[0].exiting);
    }

    #[test]
    fn toasts_with_actions_wait_while_a_modal_is_open() {
        let (toasts, recorder) = manager();
        recorder.modal.set(true);
        toasts.show(
            "retry",
            ToastOptions::default()
                .duration(Some(Duration::from_millis(500)))
                .action(ToastAction::new("Retry", || {})),
        );
        advance(Duration::from_secs(5));
        assert!(!recorder.published.borrow()[0].exiting);
        recorder.modal.set(false);
        advance(Duration::from_millis(260));
        advance(Duration::from_millis(510));
        assert!(recorder.published.borrow()[0].exiting);
    }
}
