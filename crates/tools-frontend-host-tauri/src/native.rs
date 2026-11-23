use crate::{host_codec, registry::Registry};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::{path::PathBuf, sync::Mutex};
use tauri::{Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

struct HostState {
    registry: Mutex<Registry>,
    path: PathBuf,
    /// WebView profile directory for the windows the plugin opens (`HostOptions`).
    webview_data_directory: Option<PathBuf>,
}

/// Where the plugin keeps its files. The default is the app's own data
/// directories, derived from the Tauri application identifier. An app that can
/// run against scratch data (an isolated self-test, a second profile) sets
/// these so that nothing is written into the user's real profile.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HostOptions {
    /// Directory for `panel-recovery.json`. Default:
    /// `<app_local_data_dir>/tools-frontend-host`.
    pub state_dir: Option<PathBuf>,
    /// WebView profile (data) directory for the windows the plugin opens when a
    /// panel is detached. Default: the platform's default profile for the app.
    /// Give the same directory the app gives its main window: WebView2 windows
    /// of one process must share a profile.
    pub webview_data_directory: Option<PathBuf>,
}

impl HostOptions {
    pub fn state_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.state_dir = Some(directory.into());
        self
    }

    pub fn webview_data_directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.webview_data_directory = Some(directory.into());
        self
    }

    /// The recovery file, given the app's local data directory.
    fn recovery_path(&self, app_local_data_dir: impl FnOnce() -> tauri::Result<PathBuf>) -> tauri::Result<PathBuf> {
        let directory = match &self.state_dir {
            Some(directory) => directory.clone(),
            None => app_local_data_dir()?.join("tools-frontend-host"),
        };
        Ok(directory.join("panel-recovery.json"))
    }
}
/// The live host identity returned by the registry's `bootstrap` exchange.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WindowHostBinding {
    pub app_id: String,
    pub project_id: String,
    pub session_id: String,
    pub window_id: String,
    pub generation: u32,
}
/// Why a native host-panel ownership lease was denied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostOwnershipError { RegistryUnavailable, RegistryPoisoned, InvalidBinding, UnknownWindow, MismatchedBinding, PanelNotOwned, TransferPending }
impl fmt::Display for HostOwnershipError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::RegistryUnavailable => "host registry is unavailable",
            Self::RegistryPoisoned => "host registry is poisoned",
            Self::InvalidBinding => "host binding is invalid",
            Self::UnknownWindow => "host window is unknown",
            Self::MismatchedBinding => "host binding does not match the live window",
            Self::PanelNotOwned => "panel is not owned by the host window",
            Self::TransferPending => "panel transfer is pending",
        })
    }
}
impl std::error::Error for HostOwnershipError {}
impl HostState {
    fn with_owned_panel_label<T>(&self, label: &str, binding: &WindowHostBinding, panel_id: &str, operation: impl FnOnce() -> T) -> Result<T, HostOwnershipError> {
        let registry = self.registry.lock().map_err(|_| HostOwnershipError::RegistryPoisoned)?;
        registry.validate_owned_panel(label, binding, panel_id)?;
        Ok(operation())
    }
}
/// Runs a synchronous operation while the Tauri-injected invoking window still owns a panel.
///
/// The registry lock remains held from validation until `operation` returns.
/// `operation` must not re-enter host exchange or registry APIs, and must not
/// await. It may return a domain `Result`; returning an error still releases
/// the lease. This proves local registered-host ownership only, not a visible
/// window or multi-user operating-system guarantee.
///
/// Call this only with the `WebviewWindow` injected by Tauri for the command;
/// do not select a window from a renderer-provided binding or window lookup.
pub fn with_owned_panel<R: Runtime, T>(window: &WebviewWindow<R>, binding: &WindowHostBinding, panel_id: &str, operation: impl FnOnce() -> T) -> Result<T, HostOwnershipError> {
    let state = window.try_state::<HostState>().ok_or(HostOwnershipError::RegistryUnavailable)?;
    state.with_owned_panel_label(window.label(), binding, panel_id, operation)
}
impl HostState {
    fn save(&self, registry: &Registry) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(
            &serde_json::json!({"panels":registry.recovery,"layouts":registry.layouts}),
        )
        .map_err(|e| e.to_string())?;
        // Recovery contains only panel/layout intent, never application documents.
        let temporary = self.path.with_extension("tmp");
        std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(temporary, &self.path).map_err(|e| e.to_string())
    }
}

fn encode_end_session(
    registry: &mut Registry,
    label: &str,
    request: Value,
    encode: impl Fn(&Value) -> Result<Vec<u8>, String>,
    persist: impl FnOnce(&Registry) -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    let mut encoded = None;
    let response = registry.end_session(label, request, |candidate, response| {
        encoded = Some(encode(response)?);
        persist(candidate)
    })?;
    match encoded {
        Some(encoded) => Ok(encoded),
        None => encode(&response),
    }
}

/// The sole IPC command transports generated FlatBuffers, bound to the invoking native window.
#[tauri::command]
async fn exchange<R: Runtime>(
    window: WebviewWindow<R>,
    state: tauri::State<'_, HostState>,
    bytes: Vec<u8>,
) -> Result<Vec<u8>, String> {
    if bytes.len() > 128 * 1024 {
        return Err("Host message limit exceeded".into());
    }
    let request = host_codec().decode_json("HostMessage", &bytes)?;
    let operation = request["operation"].as_str().unwrap_or("");
    let response = {
        let mut registry = state
            .registry
            .lock()
            .map_err(|_| "Host registry unavailable")?;
        if operation == "end_session" {
            // Encode and persist before publishing the candidate; never destroy child windows here.
            return encode_end_session(
                &mut registry,
                window.label(),
                request,
                |response| host_codec().encode_json("HostMessage", response),
                |candidate| state.save(candidate),
            );
        }
        let response = registry.exchange(window.label(), request.clone())?;
        if matches!(operation, "detach" | "ready" | "return") {
            state.save(&registry)?;
        }
        response
    };
    if operation == "detach" {
        let label = response["destination_id"]
            .as_str()
            .ok_or("Missing destination")?;
        let session = response["session_id"].as_str().ok_or("Missing session")?;
        // Both values are generated UUID-derived identifiers. Callers cannot supply URLs, titles or geometry.
        let route = format!("index.html?hostWindow={label}&hostSession={session}");
        let mut builder =
            WebviewWindowBuilder::new(window.app_handle(), label, WebviewUrl::App(route.into()))
                .title("Project workbench")
                .inner_size(1100.0, 760.0)
                .min_inner_size(480.0, 320.0);
        // WebView2 windows sharing a data directory require consistent browser arguments.
        // Inherit only trusted native app configuration; detach messages cannot set these.
        if let Some(main) = window.app_handle().config().app.windows.iter().find(|config| config.label == "main") {
            if let Some(arguments) = &main.additional_browser_args {
                builder = builder.additional_browser_args(arguments);
            }
        }
        if let Some(directory) = &state.webview_data_directory {
            builder = builder.data_directory(directory.clone());
        }
        let created = builder.build();
        if let Err(error) = created {
            let mut registry = state
                .registry
                .lock()
                .map_err(|_| "Host registry unavailable")?;
            let mut cancel = request.clone();
            cancel["operation"] = Value::String("cancel".into());
            cancel["transfer_id"] = response["transfer_id"].clone();
            let _ = registry.exchange(window.label(), cancel);
            registry.close(label);
            return Err(format!("Native destination creation failed: {error}"));
        }
    }
    if operation == "return" {
        window.destroy().map_err(|e| e.to_string())?;
    }
    let cancelled = {
        state
            .registry
            .lock()
            .map_err(|_| "Host registry unavailable")?
            .cancelled_destinations()
    };
    for label in cancelled {
        if let Some(child) = window.app_handle().get_webview_window(&label) {
            let _ = child.destroy();
        }
    }
    host_codec().encode_json("HostMessage", &response)
}

/// Register on `tauri::Builder` and grant `tools-frontend-host:default` to main and host-*.
pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    init_with(HostOptions::default())
}

/// Like [`init`], with the plugin's file locations chosen by the app.
pub fn init_with<R: Runtime>(options: HostOptions) -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("tools-frontend-host")
        .invoke_handler(tauri::generate_handler![exchange])
        .setup(move |app, _| {
            let path = options.recovery_path(|| app.path().app_local_data_dir())?;
            let mut registry = Registry::default();
            if let Ok(bytes) = std::fs::read(&path) {
                // Invalid interrupted writes are ignored; the app's registered IDs remain the fallback.
                if let Ok(recovery) = serde_json::from_slice::<Value>(&bytes) {
                    if let Ok(panels) = serde_json::from_value(recovery["panels"].clone()) {
                        registry.recovery = panels;
                    }
                    if let Ok(layouts) = serde_json::from_value(recovery["layouts"].clone()) {
                        registry.layouts = layouts;
                    }
                }
            }
            app.manage(HostState {
                registry: Mutex::new(registry),
                path,
                webview_data_directory: options.webview_data_directory.clone(),
            });
            Ok(())
        })
        .on_event(|app, event| {
            if let tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } = event
            {
                let state = app.state::<HostState>();
                if let Ok(mut registry) = state.registry.lock() {
                    registry.close(label);
                    let _ = state.save(&registry);
                };
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_recovery_file_follows_the_state_directory_the_app_chose() {
        let local = || Ok(PathBuf::from("local-data"));
        assert_eq!(
            HostOptions::default().recovery_path(local).unwrap(),
            PathBuf::from("local-data").join("tools-frontend-host").join("panel-recovery.json")
        );
        // With a state directory the app's local data directory is not even looked up.
        let options = HostOptions::default().state_dir("scratch").webview_data_directory("profile");
        assert_eq!(
            options.recovery_path(|| panic!("the default location must not be resolved")).unwrap(),
            PathBuf::from("scratch").join("panel-recovery.json")
        );
        assert_eq!(options.webview_data_directory, Some(PathBuf::from("profile")));
    }
    use std::cell::Cell;
    use std::{sync::{mpsc, Arc, TryLockError}, thread, time::Duration};

    #[test]
    fn release_acknowledgement_uses_registry_state_and_replays_exactly() {
        let mut registry = Registry::default();
        let first = registry.exchange("main", json!({"operation":"bootstrap","app_id":"app","project_id":"p1","panel_ids":["editor"]})).unwrap();
        let mut release = first.clone();
        release["operation"] = json!("end_session");
        release["panel_ids"] = json!(["request-panel"]);
        release["owned_panel_ids"] = json!(["request-owned"]);
        release["ownership_revision"] = json!("request-revision");
        let encoded = encode_end_session(&mut registry, "main", release.clone(), |response| {
            host_codec().encode_json("HostMessage", response)
        }, |_| Ok(())).unwrap();
        let acknowledgement = host_codec().decode_json("HostMessage", &encoded).unwrap();
        assert_eq!(acknowledgement["operation"], "state");
        assert_eq!(acknowledgement["status"], "ended");
        assert_eq!(acknowledgement["session_id"], first["session_id"]);
        assert_eq!(acknowledgement["window_id"], "main");
        assert_eq!(acknowledgement["panel_ids"], json!(["editor"]));
        assert_eq!(acknowledgement["owned_panel_ids"], json!(["editor"]));
        assert_eq!(acknowledgement["ownership_revision"], first["ownership_revision"]);
        let replay = encode_end_session(&mut registry, "main", release, |response| {
            host_codec().encode_json("HostMessage", response)
        }, |_| Err("replay must not persist".into())).unwrap();
        assert_eq!(host_codec().decode_json("HostMessage", &replay).unwrap(), acknowledgement);
    }

    #[test]
    fn failed_release_encoding_prevents_persistence_and_keeps_session_retryable() {
        let mut registry = Registry::default();
        let first = registry.exchange("main", json!({"operation":"bootstrap","app_id":"app","project_id":"p1","panel_ids":["editor"]})).unwrap();
        let mut release = first.clone();
        release["operation"] = json!("end_session");
        let persisted = Cell::new(false);
        assert_eq!(encode_end_session(&mut registry, "main", release.clone(), |_| {
            Err("response encode failed".into())
        }, |_| {
            persisted.set(true);
            Ok(())
        }).unwrap_err(), "response encode failed");
        assert!(!persisted.get());
        assert_eq!(registry.exchange("main", first.clone()).unwrap()["owned_panel_ids"], json!(["editor"]));
        encode_end_session(&mut registry, "main", release, |response| {
            host_codec().encode_json("HostMessage", response)
        }, |_| Ok(())).unwrap();
        assert!(registry.exchange("main", first).is_err());
    }


    fn test_state() -> HostState { HostState { registry: Mutex::new(Registry::default()), path: std::env::temp_dir().join(format!("host-lease-{}", uuid::Uuid::new_v4())), webview_data_directory: None } }
    fn binding(state: &Value) -> WindowHostBinding { WindowHostBinding { app_id: state["app_id"].as_str().unwrap().into(), project_id: state["project_id"].as_str().unwrap().into(), session_id: state["session_id"].as_str().unwrap().into(), window_id: state["window_id"].as_str().unwrap().into(), generation: state["generation"].as_u64().unwrap() as u32 } }
    fn boot(state: &HostState) -> WindowHostBinding {
        let response = state.registry.lock().unwrap().exchange("main", json!({"operation":"bootstrap","app_id":"app","project_id":"project","panel_ids":["editor"]})).unwrap();
        binding(&response)
    }
    fn operation(binding: &WindowHostBinding, name: &str) -> Value { json!({"operation":name,"app_id":binding.app_id,"project_id":binding.project_id,"session_id":binding.session_id,"window_id":binding.window_id,"generation":binding.generation}) }
    #[test]
    fn owned_panel_runs_once_and_domain_errors_release_the_lease() {
        let state = test_state(); let binding = boot(&state); let mut calls = 0;
        let result = state.with_owned_panel_label("main", &binding, "editor", || { calls += 1; Err::<(), _>("database failed") });
        assert_eq!(calls, 1); assert_eq!(result, Ok(Err("database failed"))); assert!(state.registry.try_lock().is_ok());
    }
    #[test]
    fn rejects_stale_foreign_unknown_and_invalid_bindings_without_running() {
        let state = test_state(); let binding = boot(&state);
        let cases = [
            ("other", binding.clone(), "editor", HostOwnershipError::UnknownWindow),
            ("main", WindowHostBinding { app_id: "other".into(), ..binding.clone() }, "editor", HostOwnershipError::MismatchedBinding),
            ("main", WindowHostBinding { project_id: "other".into(), ..binding.clone() }, "editor", HostOwnershipError::MismatchedBinding),
            ("main", WindowHostBinding { session_id: "other".into(), ..binding.clone() }, "editor", HostOwnershipError::MismatchedBinding),
            ("main", WindowHostBinding { window_id: "other".into(), ..binding.clone() }, "editor", HostOwnershipError::MismatchedBinding),
            ("main", WindowHostBinding { generation: binding.generation + 1, ..binding.clone() }, "editor", HostOwnershipError::MismatchedBinding),
            ("main", binding.clone(), "", HostOwnershipError::InvalidBinding),
            ("main", binding.clone(), "not/valid", HostOwnershipError::InvalidBinding),
            ("main", binding.clone(), "viewport", HostOwnershipError::PanelNotOwned),
        ];
        for (label, candidate, panel, expected) in cases { let mut called = false; assert_eq!(state.with_owned_panel_label(label, &candidate, panel, || called = true), Err(expected)); assert!(!called); }
        let mut missing = binding.clone(); missing.app_id.clear();
        assert_eq!(state.with_owned_panel_label("main", &missing, "editor", || ()), Err(HostOwnershipError::InvalidBinding));
        assert!(serde_json::from_value::<WindowHostBinding>(json!({"app_id":"app","project_id":"project","session_id":"session","window_id":"main","generation":1,"extra":true})).is_err());
    }
    #[test]
    fn pending_transfer_denies_both_source_and_destination() {
        let state = test_state(); let source = boot(&state);
        let destination = { let mut registry = state.registry.lock().unwrap(); let transfer = registry.exchange("main", json!({"operation":"detach","app_id":source.app_id,"project_id":source.project_id,"session_id":source.session_id,"window_id":source.window_id,"generation":source.generation,"panel_ids":["editor"]})).unwrap(); let label = transfer["destination_id"].as_str().unwrap(); binding(&registry.exchange(label, json!({"operation":"bootstrap","app_id":"app"})).unwrap()) };
        assert_eq!(state.with_owned_panel_label("main", &source, "editor", || ()), Err(HostOwnershipError::TransferPending));
        assert_eq!(state.with_owned_panel_label(&destination.window_id, &destination, "editor", || ()), Err(HostOwnershipError::TransferPending));
    }
    #[test]
    fn ready_transfers_authorize_destination_and_return_restores_source() {
        let state = test_state(); let source = boot(&state);
        let (destination, transfer_id) = { let mut registry = state.registry.lock().unwrap(); let mut detach = operation(&source, "detach"); detach["panel_ids"] = json!(["editor"]); let transfer = registry.exchange("main", detach).unwrap(); let id = transfer["transfer_id"].as_str().unwrap().to_owned(); let label = transfer["destination_id"].as_str().unwrap(); (binding(&registry.exchange(label, json!({"operation":"bootstrap","app_id":"app"})).unwrap()), id) };
        let mut ready = operation(&destination, "ready"); ready["transfer_id"] = json!(transfer_id); state.registry.lock().unwrap().exchange(&destination.window_id, ready).unwrap();
        assert_eq!(state.with_owned_panel_label("main", &source, "editor", || ()), Err(HostOwnershipError::PanelNotOwned));
        assert_eq!(state.with_owned_panel_label(&destination.window_id, &destination, "editor", || true), Ok(true));
        state.registry.lock().unwrap().exchange(&destination.window_id, operation(&destination, "return")).unwrap();
        assert_eq!(state.with_owned_panel_label(&destination.window_id, &destination, "editor", || ()), Err(HostOwnershipError::UnknownWindow));
        assert_eq!(state.with_owned_panel_label("main", &source, "editor", || true), Ok(true));
    }
    #[test]
    fn poisoned_registry_fails_closed_without_running_the_operation() {
        let state = Arc::new(test_state()); let binding = boot(&state); let poisoned = Arc::clone(&state);
        assert!(thread::spawn(move || { let _guard = poisoned.registry.lock().unwrap(); panic!("poison registry"); }).join().is_err());
        let mut called = false;
        assert_eq!(state.with_owned_panel_label("main", &binding, "editor", || called = true), Err(HostOwnershipError::RegistryPoisoned));
        assert!(!called);
    }
    #[test]
    fn ended_or_destroyed_hosts_make_bindings_stale() {
        let state = test_state(); let binding = boot(&state); state.registry.lock().unwrap().close("main");
        assert_eq!(state.with_owned_panel_label("main", &binding, "editor", || ()), Err(HostOwnershipError::UnknownWindow));
        let binding = boot(&state); let request = json!({"operation":"end_session","app_id":binding.app_id,"project_id":binding.project_id,"session_id":binding.session_id,"window_id":binding.window_id,"generation":binding.generation});
        state.registry.lock().unwrap().end_session("main", request, |_, _| Ok(())).unwrap();
        assert_eq!(state.with_owned_panel_label("main", &binding, "editor", || ()), Err(HostOwnershipError::UnknownWindow));
    }
    #[test]
    fn lease_holds_the_registry_lock_without_a_reentrant_gap() {
        let state = Arc::new(test_state()); let owner_binding = boot(&state);
        let (entered_sender, entered_receiver) = mpsc::channel(); let (release_sender, release_receiver) = mpsc::channel();
        let lease_state = Arc::clone(&state); let lease_binding = owner_binding.clone();
        let lease = thread::spawn(move || { lease_state.with_owned_panel_label("main", &lease_binding, "editor", || { assert!(matches!(lease_state.registry.try_lock(), Err(TryLockError::WouldBlock))); entered_sender.send(()).unwrap(); release_receiver.recv_timeout(Duration::from_secs(2)).unwrap(); }).unwrap(); });
        entered_receiver.recv_timeout(Duration::from_secs(2)).unwrap();
        let (attempted_sender, attempted_receiver) = mpsc::channel(); let (completed_sender, completed_receiver) = mpsc::channel(); let transition_state = Arc::clone(&state);
        let transition_binding = owner_binding.clone();
        let transition = thread::spawn(move || { assert!(matches!(transition_state.registry.try_lock(), Err(TryLockError::WouldBlock))); attempted_sender.send(()).unwrap(); let mut request = operation(&transition_binding, "detach"); request["panel_ids"] = json!(["editor"]); let transfer = transition_state.registry.lock().unwrap().exchange("main", request).unwrap(); completed_sender.send(transfer).unwrap(); });
        attempted_receiver.recv_timeout(Duration::from_secs(2)).unwrap(); assert!(completed_receiver.try_recv().is_err()); release_sender.send(()).unwrap(); let transfer = completed_receiver.recv_timeout(Duration::from_secs(2)).unwrap(); lease.join().unwrap(); transition.join().unwrap();
        assert_eq!(state.with_owned_panel_label("main", &owner_binding, "editor", || ()), Err(HostOwnershipError::TransferPending));
        let label = transfer["destination_id"].as_str().unwrap(); let destination = binding(&state.registry.lock().unwrap().exchange(label, json!({"operation":"bootstrap","app_id":"app"})).unwrap());
        assert_eq!(state.with_owned_panel_label(&destination.window_id, &destination, "editor", || ()), Err(HostOwnershipError::TransferPending));
    }

    #[test]
    fn failed_recovery_write_leaves_session_live_and_retry_releases_it() {
        let path = std::env::temp_dir().join(format!("host-release-{}", uuid::Uuid::new_v4()));
        // A file where the recovery parent directory should be forces a real I/O error.
        std::fs::write(&path, b"blocked").unwrap();
        let state = HostState { registry: Mutex::new(Registry::default()), path: path.join("recovery.json"), webview_data_directory: None };
        let mut registry = state.registry.lock().unwrap();
        let first = registry.exchange("main", json!({"operation":"bootstrap","app_id":"app","project_id":"p1","panel_ids":["editor"]})).unwrap();
        let mut release = first.clone(); release["operation"] = json!("end_session"); release["layout"] = json!("layout");
        let bytes = host_codec().encode_json("HostMessage", &release).unwrap();
        let release = host_codec().decode_json("HostMessage", &bytes).unwrap();
        assert!(registry.end_session("main", release.clone(), |candidate, _| state.save(candidate)).is_err());
        assert!(registry.exchange("main", first.clone()).is_ok());
        std::fs::remove_file(&path).unwrap();
        registry.end_session("main", release, |candidate, _| state.save(candidate)).unwrap();
        let recovery: Value = serde_json::from_slice(&std::fs::read(&state.path).unwrap()).unwrap();
        assert_eq!(recovery["panels"]["app/p1"], json!(["editor"]));
        assert_eq!(recovery["layouts"]["app/p1"], "layout");
        assert!(registry.exchange("main", first).is_err());
        std::fs::remove_file(&state.path).unwrap();
        std::fs::remove_dir(&path).unwrap();
    }
}
