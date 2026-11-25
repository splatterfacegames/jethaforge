//! Tests of the window host, after the registry tests of
//! `tools-frontend-host-tauri` and `windowCommands.test.ts` /
//! `ownerSession.test.ts`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;

#[derive(Default)]
struct FakeWindow {
    owned: RefCell<Vec<String>>,
    shown: Cell<bool>,
    closed: Cell<bool>,
    position: Cell<(f64, f64)>,
}

impl HostedWindow for FakeWindow {
    fn set_owned_panels(&self, panels: &[String]) {
        *self.owned.borrow_mut() = panels.to_vec();
    }
    fn show(&self) -> Result<(), String> {
        self.shown.set(true);
        Ok(())
    }
    fn close(&self) {
        self.closed.set(true);
    }
    fn position(&self) -> (f64, f64) {
        self.position.get()
    }
    fn set_position(&self, x: f64, y: f64) {
        self.position.set((x, y));
    }
}

type Opened = Rc<RefCell<Vec<(WindowIdentity, Rc<FakeWindow>)>>>;

fn host(fail: Rc<Cell<bool>>) -> (WindowHost, Opened) {
    let opened: Opened = Rc::default();
    let record = opened.clone();
    let factory: WindowFactory = Rc::new(
        move |_host: &WindowHost, identity: &WindowIdentity, _panels: &[String]| {
            if fail.get() {
                return Err("no display".to_owned());
            }
            let window = Rc::new(FakeWindow::default());
            window.position.set((100.0, 50.0));
            record.borrow_mut().push((identity.clone(), window.clone()));
            Ok(window as Rc<dyn HostedWindow>)
        },
    );
    let host = WindowHost::new(
        "atelier",
        "project-1",
        vec!["library".into(), "view-3d".into(), "objects".into()],
        factory,
    );
    host.open_main().unwrap();
    (host, opened)
}

fn window(opened: &Opened, id: &str) -> Rc<FakeWindow> {
    opened
        .borrow()
        .iter()
        .find(|(identity, _)| identity.window_id == id)
        .map(|(_, window)| window.clone())
        .unwrap()
}

#[test]
fn main_owns_every_panel() {
    let (host, opened) = host(Rc::default());
    assert_eq!(host.owned_panels("main"), ["library", "view-3d", "objects"]);
    assert!(window(&opened, "main").shown.get());
    let identity = host.identity("main").unwrap();
    assert!(!identity.secondary);
    assert_eq!(
        identity.persistence_scope().workspace_id,
        "atelier:project-1"
    );
}

#[test]
fn detaching_opens_a_window_for_the_same_project_and_moves_the_panel() {
    let (host, opened) = host(Rc::default());
    let revision = host.revision();
    let id = host
        .detach("main", "objects", Some((300.0, 200.0)))
        .unwrap();
    let identity = host.identity(&id).unwrap();
    assert!(identity.secondary);
    assert_eq!(
        (identity.project_id.as_str(), identity.session_id.clone()),
        ("project-1", host.identity("main").unwrap().session_id)
    );
    assert_eq!(host.owned_panels("main"), ["library", "view-3d"]);
    assert_eq!(host.owned_panels(&id), ["objects"]);
    assert_eq!(
        *window(&opened, "main").owned.borrow(),
        ["library", "view-3d"]
    );
    assert_eq!(*window(&opened, &id).owned.borrow(), ["objects"]);
    // The new window opens where the panel was dropped.
    assert_eq!(window(&opened, &id).position.get(), (360.0, 230.0));
    assert!(host.revision() > revision);
    assert_eq!(host.owner_of("objects").as_deref(), Some(id.as_str()));
}

#[test]
fn detaching_to_a_desktop_point_puts_the_window_there() {
    let (host, opened) = host(Rc::default());
    let id = host.detach_to("main", "objects", (2600.0, 40.0)).unwrap();
    assert_eq!(
        window(&opened, &id).position.get(),
        (2600.0, 40.0),
        "not offset by the source window"
    );
    assert_eq!(host.owned_panels(&id), ["objects"]);
}

#[test]
fn a_window_cannot_detach_a_panel_it_does_not_own() {
    let (host, _) = host(Rc::default());
    let id = host.detach("main", "objects", None).unwrap();
    assert_eq!(
        host.detach("main", "objects", None),
        Err(WindowError::NotOwned)
    );
    assert_eq!(
        host.detach("nowhere", "library", None),
        Err(WindowError::UnknownWindow)
    );
    assert!(host.can_detach(&id, "objects"));
}

#[test]
fn a_failed_window_leaves_the_panel_where_it_was() {
    let fail = Rc::new(Cell::new(false));
    let (host, _) = host(fail.clone());
    fail.set(true);
    let error = host.detach("main", "objects", None).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Could not open the new window. no display"
    );
    assert_eq!(host.owned_panels("main"), ["library", "view-3d", "objects"]);
    assert_eq!(host.window_ids(), ["main"]);
}

#[test]
fn closing_a_window_returns_its_panels_to_the_window_they_came_from() {
    let (host, opened) = host(Rc::default());
    let first = host.detach("main", "objects", None).unwrap();
    let second = host.detach("main", "library", None).unwrap();
    host.window_close_requested(&first);
    assert!(window(&opened, &first).closed.get());
    assert_eq!(host.owned_panels("main"), ["view-3d", "objects"]);
    assert_eq!(
        *window(&opened, "main").owned.borrow(),
        ["view-3d", "objects"]
    );
    host.return_to_main(&second).unwrap();
    assert_eq!(host.owned_panels("main"), ["library", "view-3d", "objects"]);
    assert_eq!(host.window_ids(), ["main"]);
}

#[test]
fn nested_detaches_return_to_a_surviving_window_when_their_source_closed() {
    let (host, _) = host(Rc::default());
    let child = host.detach("main", "objects", None).unwrap();
    let grandchild = host.detach(&child, "objects", None).unwrap();
    assert!(host.owned_panels(&child).is_empty());
    host.close(&child);
    host.close(&grandchild);
    assert_eq!(host.owned_panels("main"), ["library", "view-3d", "objects"]);
}

#[test]
fn closing_main_ends_the_session_and_closes_every_window() {
    let (host, opened) = host(Rc::default());
    let child = host.detach("main", "objects", None).unwrap();
    host.window_close_requested("main");
    assert!(window(&opened, "main").closed.get() && window(&opened, &child).closed.get());
    assert!(host.window_ids().is_empty());
    assert_eq!(
        host.detach("main", "library", None),
        Err(WindowError::Ended)
    );
}

#[test]
fn main_cannot_return_to_itself() {
    let (host, _) = host(Rc::default());
    assert_eq!(
        host.return_to_main("main"),
        Err(WindowError::MainCannotReturn)
    );
}

#[test]
fn window_commands_carry_the_react_disabled_reasons_and_recheck_when_run() {
    let (host, _) = host(Rc::default());
    let actions = host.window_commands("main", &[("objects", "Move Objects to a new window")]);
    assert_eq!(actions[0].id, "window.detach.objects");
    assert_eq!(actions[0].group.as_deref(), Some("Window"));
    assert!(!actions[0].is_disabled());
    assert!(actions[1].is_disabled());
    assert_eq!(
        actions[1].reason().as_deref(),
        Some("This is already the main window")
    );
    assert!(actions[0].invoke());
    let child = host.owner_of("objects").unwrap();
    assert_ne!(child, "main");
    let again = host.window_commands("main", &[("objects", "Move Objects to a new window")]);
    assert_eq!(
        again[0].reason().as_deref(),
        Some("This window does not own the panel")
    );
    let from_child = host.window_commands(&child, &[]);
    assert!(!from_child[0].is_disabled());
    assert!(from_child[0].invoke());
    assert_eq!(host.owner_of("objects").as_deref(), Some("main"));
}

#[test]
fn ownership_changes_reach_subscribers() {
    let (host, _) = host(Rc::default());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    host.subscribe(move |window_id, panels| {
        log.borrow_mut()
            .push((window_id.to_owned(), panels.to_vec()))
    });
    let child = host.detach("main", "objects", None).unwrap();
    assert_eq!(
        seen.borrow()[0],
        (
            "main".to_owned(),
            vec!["library".to_owned(), "view-3d".to_owned()]
        )
    );
    assert_eq!(seen.borrow()[1], (child, vec!["objects".to_owned()]));
}

#[derive(Clone, Debug, PartialEq)]
struct Selection {
    segment: Option<String>,
}

type OwnerFixture = (
    OwnerSession<Selection, String>,
    Rc<RefCell<Selection>>,
    Rc<Cell<bool>>,
    Rc<RefCell<Vec<String>>>,
);

fn owner_session() -> OwnerFixture {
    let session = OwnerSession::new();
    let selection = Rc::new(RefCell::new(Selection {
        segment: Some("first".into()),
    }));
    let owns = Rc::new(Cell::new(true));
    let executed = Rc::new(RefCell::new(Vec::new()));
    let (read, owner, log) = (selection.clone(), owns.clone(), executed.clone());
    session.join(OwnerParticipant {
        window_id: "main".into(),
        owns_workspace: Box::new(move || owner.get()),
        ready: Box::new(|| true),
        get_selection: Box::new(move || read.borrow().clone()),
        execute: Rc::new(move |intent: &String, selection: &Selection| {
            if selection.segment.is_none() {
                return Err("No editor segment is selected".into());
            }
            log.borrow_mut().push(intent.clone());
            Ok(())
        }),
    });
    session.join(OwnerParticipant {
        window_id: "host-1".into(),
        owns_workspace: Box::new(|| false),
        ready: Box::new(|| true),
        get_selection: Box::new(|| Selection { segment: None }),
        execute: Rc::new(|_: &String, _: &Selection| {
            panic!("a window that does not own the workspace executed")
        }),
    });
    (session, selection, owns, executed)
}

#[test]
fn intents_run_at_the_owner_against_the_selection_they_saw() {
    let (session, selection, _, executed) = owner_session();
    let seen = session.request_selection().unwrap();
    assert_eq!(seen.owner, "main");
    session.dispatch_intent(&"confirm".into(), &seen).unwrap();
    assert_eq!(*executed.borrow(), ["confirm"]);
    // The selection moved on: the old one is stale.
    selection.borrow_mut().segment = Some("second".into());
    assert_eq!(
        session.dispatch_intent(&"confirm".into(), &seen),
        Err("Stale selection; resync selection".into())
    );
    let fresh = session.request_selection().unwrap();
    assert!(fresh.sequence > seen.sequence);
    session.dispatch_intent(&"confirm".into(), &fresh).unwrap();
    // Owner validation errors come back to the sender.
    selection.borrow_mut().segment = None;
    let empty = session.request_selection().unwrap();
    assert_eq!(
        session.dispatch_intent(&"confirm".into(), &empty),
        Err("No editor segment is selected".into())
    );
    assert_eq!(executed.borrow().len(), 2);
}

#[test]
fn intents_fail_when_ownership_is_lost() {
    let (session, _, owns, executed) = owner_session();
    let seen = session.request_selection().unwrap();
    owns.set(false);
    assert_eq!(
        session.dispatch_intent(&"confirm".into(), &seen),
        Err("Session owner is unavailable or changed".into())
    );
    assert!(executed.borrow().is_empty());
}

#[test]
fn main_opens_once_and_a_failed_show_leaves_nothing_behind() {
    let (host, _) = host(Rc::default());
    assert_eq!(host.open_main().err(), Some(WindowError::MainAlreadyOpen));

    struct NoDisplay;
    impl HostedWindow for NoDisplay {
        fn set_owned_panels(&self, _: &[String]) {}
        fn show(&self) -> Result<(), String> {
            Err("display unavailable".into())
        }
        fn close(&self) {}
        fn position(&self) -> (f64, f64) {
            (0.0, 0.0)
        }
        fn set_position(&self, _: f64, _: f64) {}
    }
    let factory: WindowFactory = Rc::new(|_: &WindowHost, _: &WindowIdentity, _: &[String]| {
        Ok(Rc::new(NoDisplay) as Rc<dyn HostedWindow>)
    });
    let headless = WindowHost::new("atelier", "p", vec!["library".into()], factory);
    assert!(headless.open_main().is_err());
    assert!(headless.window_ids().is_empty());
    assert_eq!(
        headless.detach("main", "library", None),
        Err(WindowError::UnknownWindow)
    );
}

#[test]
fn window_commands_built_before_registration_follow_ownership() {
    let built = Rc::new(RefCell::new(Vec::new()));
    let keep = built.clone();
    let factory: WindowFactory = Rc::new(
        move |host: &WindowHost, identity: &WindowIdentity, _: &[String]| {
            // Apps build their commands inside the factory, before the window is registered.
            keep.borrow_mut()
                .push(host.window_commands(&identity.window_id, &[("objects", "Move Objects")]));
            Ok(Rc::new(FakeWindow::default()) as Rc<dyn HostedWindow>)
        },
    );
    let host = WindowHost::new(
        "atelier",
        "p",
        vec!["library".into(), "objects".into()],
        factory,
    );
    host.open_main().unwrap();
    let main = built.borrow()[0].clone();
    assert!(!main[0].is_disabled(), "{:?}", main[0].reason());
    assert!(main[0].invoke());
    assert_eq!(
        main[0].reason().as_deref(),
        Some("This window does not own the panel")
    );
    assert_eq!(
        main[1].reason().as_deref(),
        Some("This is already the main window")
    );
}

#[test]
fn intents_may_publish_their_new_selection() {
    let session: OwnerSession<Selection, String> = OwnerSession::new();
    let republish = Rc::new(RefCell::new(None::<OwnerSession<Selection, String>>));
    let inner = republish.clone();
    session.join(OwnerParticipant {
        window_id: "main".into(),
        owns_workspace: Box::new(|| true),
        ready: Box::new(|| true),
        get_selection: Box::new(|| Selection {
            segment: Some("a".into()),
        }),
        execute: Rc::new(move |_: &String, _: &Selection| {
            inner.borrow().as_ref().unwrap().publish_selection();
            Ok(())
        }),
    });
    *republish.borrow_mut() = Some(session.clone());
    let seen = session.request_selection().unwrap();
    session.dispatch_intent(&"confirm".into(), &seen).unwrap();
}

fn monitor(x: f64, y: f64, width: f64, height: f64, primary: bool) -> Monitor {
    Monitor {
        name: None,
        x,
        y,
        width,
        height,
        scale_factor: 1.0,
        primary,
    }
}

#[test]
fn a_point_on_another_monitor_is_on_the_first_monitor_the_window_is_not_on() {
    // The primary at the origin, a second to its left (negative x), a third to its right.
    let screens = [
        monitor(0.0, 0.0, 2560.0, 1440.0, true),
        monitor(-1920.0, 200.0, 1920.0, 1080.0, false),
        monitor(2560.0, 0.0, 1920.0, 1080.0, false),
    ];
    assert!(
        screens[0].contains(0.0, 0.0) && !screens[0].contains(2560.0, 10.0),
        "the right and bottom edges are outside"
    );
    assert_eq!(
        point_on_other_monitor(&screens, (100.0, 100.0), 40.0),
        Some((-1880.0, 240.0))
    );
    assert_eq!(
        point_on_other_monitor(&screens, (-500.0, 300.0), 40.0),
        Some((40.0, 40.0))
    );
    assert_eq!(
        point_on_other_monitor(&screens[..1], (100.0, 100.0), 40.0),
        None,
        "one monitor: nowhere else to go"
    );
}

#[test]
fn a_window_with_no_native_window_reports_no_monitors() {
    use slint::ComponentHandle;
    i_slint_backend_testing::init_no_event_loop();
    let window = crate::generated::TestWindow::new().unwrap();
    window.show().unwrap();
    assert!(
        monitors(window.window()).is_empty(),
        "the testing backend has no winit window"
    );
}
