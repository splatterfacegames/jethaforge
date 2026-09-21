use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tools_frontend_runtime_contracts::{
    BoundPayloadT, ExecutorBindingT, JobBudgetT, RuntimeCodec, WorkerStartT, runtime_codec,
};
use tools_frontend_workers::{
    AttachError, PayloadBindingKey, PreparedWorker, SessionIdentity, TerminalKind, TreeState,
    WorkerCommand, WorkerLimits, WorkerObservation, WorkerRegistration, WorkerSession,
    WorkerSupervisor,
};

static SERIAL: Mutex<()> = Mutex::new(());

fn package_root() -> PathBuf {
    let path = PathBuf::from(std::env::var_os("TOOLS_FRONTEND_WORKER_PACKAGE").expect(
        "TOOLS_FRONTEND_WORKER_PACKAGE must name the installed SDK package; no source fallback",
    ));
    assert!(
        path.join("packages/workers/python/tools_frontend_worker/__init__.py")
            .is_file()
    );
    assert!(
        path.join("packages/contracts/python/tools_frontend_contracts/__init__.py")
            .is_file()
    );
    path.canonicalize().unwrap()
}

fn python() -> std::ffi::OsString {
    std::env::var_os("TOOLS_FRONTEND_PYTHON").unwrap_or_else(|| "python".into())
}

fn prepared(codec: &RuntimeCodec, wall_ms: u64) -> PreparedWorker {
    prepared_with(codec, wall_ms, |_, _| {})
}

fn prepared_with(
    codec: &RuntimeCodec,
    wall_ms: u64,
    edit: impl FnOnce(&mut WorkerStartT, &mut SessionIdentity),
) -> PreparedWorker {
    try_prepared_with(codec, wall_ms, edit).unwrap()
}
fn try_prepared_with(
    codec: &RuntimeCodec,
    wall_ms: u64,
    edit: impl FnOnce(&mut WorkerStartT, &mut SessionIdentity),
) -> tools_frontend_workers::Result<PreparedWorker> {
    let payload = PayloadBindingKey::from_catalog(codec, "WorkerPing").unwrap();
    let mut executor = ExecutorBindingT::default();
    executor.executor_id = "fixture.rust.transport".into();
    executor.executor_version = "1".into();
    executor.bundle_sha256 = "0".repeat(64);
    executor.catalog_revision = payload.catalog_revision.clone();
    executor.kind = payload.kind.clone();
    executor.input_descriptor = payload.descriptor_sha256.clone();
    executor.result_descriptor = payload.descriptor_sha256.clone();
    let registration = WorkerRegistration {
        executor: executor.clone(),
        parameters: payload.clone(),
        result: payload.clone(),
        capabilities: BTreeSet::from(["progress".into(), "cooperative_cancel".into()]),
        stages: BTreeSet::from(["fixture".into()]),
    };
    let mut parameters = BoundPayloadT::default();
    parameters.catalog_revision = payload.catalog_revision;
    parameters.kind = payload.kind;
    parameters.descriptor_sha256 = payload.descriptor_sha256;
    parameters.root = payload.root;
    parameters.bytes = codec
        .encode_json("WorkerPing", &json!({"nonce":"rust-parameters"}))
        .unwrap();
    let mut budget = JobBudgetT::default();
    budget.wall_time_ms = wall_ms;
    budget.process_memory_bytes = 1_048_576;
    budget.scratch_bytes = 1_048_576;
    budget.output_bytes = 1_048_576;
    budget.output_count = 2;
    budget.max_processes = 1;
    let mut start = WorkerStartT::default();
    start.request_id = "rust-start".into();
    start.namespace = "rust-test".into();
    start.job_id = "rust-job".into();
    start.attempt_id = "rust-attempt".into();
    start.generation = u64::MAX;
    start.controller_epoch = u64::MAX;
    start.launch_id = "rust-launch".into();
    start.executor = Box::new(executor);
    start.parameters = Box::new(parameters);
    start.budget = Box::new(budget);
    let mut identity = SessionIdentity {
        session_id: "rust-session".into(),
        hello_request_id: "rust-hello".into(),
        host_nonce: "rust-host-nonce".into(),
    };
    edit(&mut start, &mut identity);
    PreparedWorker::new(identity, registration, start, codec)
}

fn spec(mode: &str, directory: &TempDir) -> WorkerCommand {
    let inputs = directory.path().join("inputs");
    let outputs = directory.path().join("outputs");
    let control = directory.path().join("control");
    fs::create_dir_all(&inputs).unwrap();
    fs::create_dir_all(&outputs).unwrap();
    fs::create_dir_all(&control).unwrap();
    let mut spec = WorkerCommand::new(python());
    spec.arg("-u")
        .arg("-B")
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/worker.py"))
        .arg(mode)
        .arg(package_root())
        .arg(inputs)
        .arg(outputs)
        .arg(control)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env_remove("PYTHONPATH");
    spec
}
fn command(mode: &str, directory: &TempDir) -> Command {
    let spec = spec(mode, directory);
    let mut command = Command::new(&spec.program);
    command.args(&spec.args);
    for (key, value) in &spec.envs {
        match value {
            Some(value) => {
                command.env(key, value);
            }
            None => {
                command.env_remove(key);
            }
        }
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

struct Harness {
    session: WorkerSession,
    directory: TempDir,
}
impl Harness {
    fn launch(mode: &str, limits: WorkerLimits, wall_ms: u64) -> Self {
        let directory = TempDir::new().unwrap();
        let codec = Arc::new(runtime_codec());
        let prepared = prepared(&codec, wall_ms);
        Self::attach(mode, limits, directory, codec, prepared)
    }
    /// Same fixture under containment: `cancel`/`stop` reach descendants and
    /// `StreamEnd`'s `tree_state` is verified, not merely reported.
    fn launch_supervised(mode: &str, limits: WorkerLimits, wall_ms: u64) -> Self {
        let directory = TempDir::new().unwrap();
        let codec = Arc::new(runtime_codec());
        let prepared = prepared(&codec, wall_ms);
        let spec = spec(mode, &directory);
        let process = WorkerSupervisor::new().launch(&spec).unwrap();
        Self {
            session: WorkerSession::attach_supervised(process, prepared, limits, codec).unwrap(),
            directory,
        }
    }
    fn attach(
        mode: &str,
        limits: WorkerLimits,
        directory: TempDir,
        codec: Arc<RuntimeCodec>,
        prepared: PreparedWorker,
    ) -> Self {
        let mut command = command(mode, &directory);
        let launched = Instant::now();
        let child = command.spawn().unwrap();
        Self {
            session: WorkerSession::attach(child, launched, prepared, limits, codec).unwrap(),
            directory,
        }
    }
    fn observations(&mut self, maximum: Duration) -> Vec<WorkerObservation> {
        let deadline = Instant::now() + maximum;
        let mut result = vec![];
        while Instant::now() < deadline {
            if let Some(observation) = self.session.next(Duration::from_millis(100)).unwrap() {
                let done = matches!(observation, WorkerObservation::StreamEnd(_));
                result.push(observation);
                if done {
                    return result;
                }
            }
        }
        panic!(
            "session did not end within {maximum:?}: {result:?}; stderr={:?}",
            self.session.stderr_snapshot()
        );
    }
    fn ready(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < deadline, "Ready deadline");
            if let Some(event) = self.session.next(Duration::from_millis(100)).unwrap() {
                match event {
                    WorkerObservation::Ready(_) => return,
                    other => panic!(
                        "unexpected before Ready: {other:?}; {:?}",
                        self.session.stderr_snapshot()
                    ),
                }
            }
        }
    }
}

#[test]
fn generated_request_ids_avoid_trusted_ids_and_maximum_nonce_is_supported() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let codec = Arc::new(runtime_codec());
    let prepared = prepared_with(&codec, 5000, |_, identity| {
        identity.hello_request_id = "host-ping-3".into();
        identity.host_nonce = "n".repeat(255);
    });
    let limits = WorkerLimits {
        heartbeat_interval_ms: 100,
        heartbeat_timeout_ms: 600,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::attach(
        "sdk_nonpolling",
        limits,
        TempDir::new().unwrap(),
        codec,
        prepared,
    );
    let events = worker.observations(Duration::from_secs(15));
    assert!(candidate(&events, TerminalKind::Completed), "{events:?}");
    assert!(
        !events
            .iter()
            .any(|v| matches!(v, WorkerObservation::ProtocolFailure(_))),
        "{events:?}"
    );
}

#[test]
fn preparation_accepts_exact_nested_artifact_keys() {
    use tools_frontend_runtime_contracts::{
        ArtifactInputT, ArtifactKeyT, BlobRefT, WorkerInputTokenT,
    };
    let codec = runtime_codec();
    prepared_with(&codec, 5000, |start, _| {
        let mut key = ArtifactKeyT::default();
        key.namespace = "rust-test".into();
        key.artifact_id = "input".into();
        let mut blob = BlobRefT::default();
        blob.sha256 = "0".repeat(64);
        blob.byte_count = 0;
        let mut artifact = ArtifactInputT::default();
        artifact.key = Box::new(key);
        artifact.blob = Box::new(blob);
        start.artifacts.push(artifact);
        let mut token = WorkerInputTokenT::default();
        token.artifact_id = "input".into();
        token.token = "input.bin".into();
        start.input_tokens.push(token);
    });
}
impl Drop for Harness {
    fn drop(&mut self) {
        if std::env::var_os("TOOLS_FRONTEND_FIXTURE_TRACE").is_some() {
            if let Ok(trace) =
                fs::read_to_string(self.directory.path().join("control/startup.trace"))
            {
                eprintln!("fixture startup trace:\n{trace}");
            }
        }
        let _ = self.session.request_direct_child_stop();
        if self
            .directory
            .path()
            .join("control/descendant.pid")
            .exists()
        {
            let status = command("cleanup_descendant", &self.directory)
                .status()
                .unwrap();
            assert!(
                status.success(),
                "identified fixture descendant cleanup failed"
            );
        }
        if let Some((pid, token)) = supervised_pid(&self.directory) {
            // The supervisor must already have torn this down; kill defensively
            // so a regression can never leak a 5-minute fixture process.
            let _ = kill_identified(pid, token);
        }
    }
}

fn stream_end(events: &[WorkerObservation]) -> tools_frontend_workers::IoStatus {
    events
        .iter()
        .find_map(|event| match event {
            WorkerObservation::StreamEnd(io) => Some(io.clone()),
            _ => None,
        })
        .expect("StreamEnd")
}
fn supervised_pid(directory: &TempDir) -> Option<(u32, u64)> {
    let content = fs::read_to_string(directory.path().join("control/supervised.pid")).ok()?;
    let mut fields = content.split_whitespace();
    Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
}
fn wait_supervised_pid(directory: &TempDir) -> (u32, u64) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(identity) = supervised_pid(directory) {
            return identity;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("worker did not publish its supervised descendant identity")
}
/// True only while the *identified* descendant is still running — the
/// recorded creation token guards against pid reuse ever passing the check.
#[cfg(unix)]
fn identity_alive(pid: u32, token: u64) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some((_, rest)) = stat.rsplit_once(") ") else {
        return false;
    };
    rest.split_whitespace()
        .nth(19)
        .and_then(|field| field.parse::<u64>().ok())
        == Some(token)
}
#[cfg(windows)]
fn identity_alive(pid: u32, token: u64) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE,
    };
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if handle.is_null() {
            return false;
        }
        let mut times: [FILETIME; 4] = std::mem::zeroed();
        let alive = GetProcessTimes(handle, &mut times[0], &mut times[1], &mut times[2], &mut times[3]) != 0
            && ((times[0].dwHighDateTime as u64) << 32 | times[0].dwLowDateTime as u64) == token
            && WaitForSingleObject(handle, 0) == 258; // WAIT_TIMEOUT: still running.
        CloseHandle(handle);
        alive
    }
}
/// Kill only the identified descendant; never signal a recycled pid.
fn kill_identified(pid: u32, token: u64) -> bool {
    if !identity_alive(pid, token) {
        return false;
    }
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .arg("-9")
            .arg(pid.to_string())
            .status();
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/F", "/T"])
            .status();
    }
    true
}
fn wait_dead(pid: u32, token: u64, maximum: Duration) -> bool {
    let deadline = Instant::now() + maximum;
    while Instant::now() < deadline {
        if !identity_alive(pid, token) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    !identity_alive(pid, token)
}

fn add_input(start: &mut WorkerStartT, namespace: &str, data: &[u8]) {
    use sha2::{Digest, Sha256};
    use tools_frontend_runtime_contracts::{
        ArtifactInputT, ArtifactKeyT, BlobRefT, WorkerInputTokenT,
    };
    let mut key = ArtifactKeyT::default();
    key.namespace = namespace.into();
    key.artifact_id = "input".into();
    let mut blob = BlobRefT::default();
    blob.sha256 = Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    blob.byte_count = data.len() as u64;
    let mut artifact = ArtifactInputT::default();
    artifact.key = Box::new(key);
    artifact.blob = Box::new(blob);
    start.artifacts.push(artifact);
    let mut token = WorkerInputTokenT::default();
    token.artifact_id = "input".into();
    token.token = "input.bin".into();
    start.input_tokens.push(token);
}

#[test]
fn preparation_rejects_foreign_input_namespaces() {
    let codec = runtime_codec();
    let result = try_prepared_with(&codec, 5000, |start, _| {
        add_input(start, "another-namespace", b"input")
    });
    assert_eq!(result.unwrap_err().code, "WORKER_START_INVALID");
}

#[test]
fn installed_sdk_input_and_output_claims_preserve_binary_bytes() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let codec = Arc::new(runtime_codec());
    let data = b"input\0bytes\xff\x00declared";
    let prepared = prepared_with(&codec, 5000, |start, _| add_input(start, "rust-test", data));
    let directory = TempDir::new().unwrap();
    fs::create_dir(directory.path().join("inputs")).unwrap();
    fs::write(directory.path().join("inputs/input.bin"), data).unwrap();
    let mut worker = Harness::attach(
        "sdk_input_output",
        WorkerLimits::default(),
        directory,
        codec.clone(),
        prepared,
    );
    let events = worker.observations(Duration::from_secs(15));
    let wire = events
        .iter()
        .find_map(|event| match event {
            WorkerObservation::TerminalCandidate {
                kind: TerminalKind::Completed,
                frame,
            } => Some(frame),
            _ => None,
        })
        .expect("completed candidate");
    let frame = codec.decode_json("WorkerFrame", wire).unwrap();
    assert_eq!(frame["session_id"], "rust-session");
    assert_eq!(frame["reply_to"], "rust-start");
    let bytes: Vec<u8> = serde_json::from_value(frame["payload"].clone()).unwrap();
    let completed = codec.decode_json("WorkerCompleted", &bytes).unwrap();
    assert_eq!(completed["fence"]["generation"], u64::MAX.to_string());
    assert_eq!(completed["fence"]["controller_epoch"], u64::MAX.to_string());
    assert_eq!(completed["outputs"].as_array().unwrap().len(), 1);
    let output = &completed["outputs"][0];
    assert_eq!(output["kind"], "fixture.output");
    assert_eq!(output["media_type"], "application/octet-stream");
    assert!(output["claimed_bytes"].is_null()); // The SDK makes no size/hash publication claim.
    let token = output["token"].as_str().unwrap();
    assert_eq!(
        fs::read(worker.directory.path().join("outputs").join(token)).unwrap(),
        data
    );
    assert_eq!(
        fs::read(worker.directory.path().join("inputs/input.bin")).unwrap(),
        data
    );
    assert!(
        !events
            .iter()
            .any(|v| matches!(v, WorkerObservation::ProtocolFailure(_))),
        "{events:?}"
    );
}

#[test]
fn cancellation_requires_selected_capability_without_mutating_attempt() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch("no_cancel", WorkerLimits::default(), 5000);
    worker.ready();
    for _ in 0..2 {
        assert_eq!(
            worker.session.cancel("cancel").unwrap_err().code,
            "WORKER_CAPABILITY_UNAVAILABLE"
        );
    }
    let events = worker.observations(Duration::from_secs(5));
    assert!(candidate(&events, TerminalKind::Completed), "{events:?}");
    assert!(
        !events
            .iter()
            .any(|v| matches!(v, WorkerObservation::ProtocolFailure(_))),
        "{events:?}"
    );
}

fn failure(events: &[WorkerObservation], code: &str) -> bool {
    events
        .iter()
        .any(|v| matches!(v,WorkerObservation::ProtocolFailure(error) if error.code==code))
}
fn candidate(events: &[WorkerObservation], kind: TerminalKind) -> bool {
    events
        .iter()
        .any(|v| matches!(v,WorkerObservation::TerminalCandidate{kind:actual,..} if *actual==kind))
}

#[test]
fn installed_python_sdk_exchanges_fenced_progress_and_candidate() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch("sdk_progress", WorkerLimits::default(), 5000);
    let events = worker.observations(Duration::from_secs(15));
    assert!(
        events
            .iter()
            .any(|v| matches!(v, WorkerObservation::Ready(_)))
    );
    assert!(
        events
            .iter()
            .any(|v| matches!(v, WorkerObservation::Progress(_)))
    );
    assert!(candidate(&events, TerminalKind::Completed));
    assert!(
        events
            .iter()
            .any(|v| matches!(v,WorkerObservation::DirectChildExit(exit) if exit.success))
    );
    assert!(
        !events
            .iter()
            .any(|v| matches!(v, WorkerObservation::ProtocolFailure(_))),
        "{events:?}"
    );
}

#[test]
fn monitor_heartbeats_continue_without_observation_polling() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let limits = WorkerLimits {
        heartbeat_interval_ms: 100,
        heartbeat_timeout_ms: 600,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::launch("sdk_nonpolling", limits, 5000);
    worker.ready();
    std::thread::sleep(Duration::from_millis(1300));
    let events = worker.observations(Duration::from_secs(5));
    assert!(
        candidate(&events, TerminalKind::Completed),
        "{events:?}; stderr={:?}",
        worker.session.stderr_snapshot()
    );
    assert!(!failure(&events, "WORKER_HEARTBEAT_TIMEOUT"));
}

#[test]
fn terminal_without_exit_gets_a_separate_stop_and_drain_window() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // Require confirmed OS exit under the published drain window. The separate
    // descendant-held-pipe test intentionally uses 150 ms and expects uncertainty.
    let limits = WorkerLimits::default();
    let mut worker = Harness::launch("completed_stays_alive", limits, 5000);
    let events = worker.observations(Duration::from_secs(15));
    assert!(candidate(&events, TerminalKind::Completed), "{events:?}");
    assert!(failure(&events, "WORKER_DRAIN_TIMEOUT"), "{events:?}");
    assert!(
        events
            .iter()
            .any(|v| matches!(v, WorkerObservation::DirectChildExit(_))),
        "direct stop must be observed: {events:?}"
    );
    assert!(events.iter().any(|v|matches!(v,WorkerObservation::StreamEnd(io) if io.detached_threads==0 && io.joined_threads==3)),"{events:?}");
}

#[test]
fn fabricated_pong_cannot_refresh_heartbeat() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let limits = WorkerLimits {
        heartbeat_interval_ms: 100,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::launch("bogus_pong", limits, 5000);
    let events = worker.observations(Duration::from_secs(15));
    assert!(failure(&events, "WORKER_CORRELATION_INVALID"), "{events:?}");
}

#[test]
fn blocked_start_write_expires_without_observation_polling() {
    use tools_frontend_runtime_contracts::RevisionPinT;
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let codec = Arc::new(runtime_codec());
    let prepared = prepared_with(&codec, 5000, |start, _| {
        for index in 0..400 {
            let mut pin = RevisionPinT::default();
            pin.namespace = "rust-test".into();
            pin.resource = format!("resource-{index}-{}", "r".repeat(120));
            pin.revision = "revision".into();
            pin.snapshot_sha256 = "0".repeat(64);
            start.sources.push(pin);
        }
    });
    let limits = WorkerLimits {
        write_timeout_ms: 150,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::attach(
        "blocked_stdin",
        limits,
        TempDir::new().unwrap(),
        codec,
        prepared,
    );
    worker.ready();
    std::thread::sleep(Duration::from_millis(300));
    let events = worker.observations(Duration::from_secs(5));
    assert!(failure(&events, "WORKER_WRITE_TIMEOUT"), "{events:?}");
    assert!(
        events
            .iter()
            .any(|v| matches!(v, WorkerObservation::DirectChildExit(_))),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|v| matches!(v,WorkerObservation::StreamEnd(io) if io.detached_threads==0)),
        "{events:?}"
    );
}

#[test]
fn cooperative_and_ignored_cancel_are_distinct_observations() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch("sdk_cancel", WorkerLimits::default(), 5000);
    worker.ready();
    worker.session.cancel("cancel-operation").unwrap();
    let events = worker.observations(Duration::from_secs(5));
    assert!(candidate(&events, TerminalKind::Cancelled), "{events:?}");
    let limits = WorkerLimits {
        cancel_grace_ms: 150,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::launch("sdk_ignore_cancel", limits, 5000);
    worker.ready();
    worker.session.cancel("cancel-operation").unwrap();
    let events = worker.observations(Duration::from_secs(5));
    assert!(failure(&events, "WORKER_CANCEL_LIMIT"), "{events:?}");
}

#[test]
fn stderr_drains_beyond_both_capture_caps_without_failing_candidate() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch("sdk_stderr", WorkerLimits::default(), 5000);
    let events = worker.observations(Duration::from_secs(15));
    assert!(candidate(&events, TerminalKind::Completed), "{events:?}");
    let capture = worker.session.stderr_snapshot();
    assert_eq!(capture.total_bytes, 6 * 1024 * 1024 + 17);
    assert_eq!(capture.tail.len(), 1024 * 1024);
    assert_eq!(capture.diagnostic_prefix.len(), 4 * 1024 * 1024);
    assert_eq!(
        capture.tail_discarded_bytes,
        capture.total_bytes - 1024 * 1024
    );
    assert_eq!(
        capture.diagnostic_discarded_bytes,
        capture.total_bytes - 4 * 1024 * 1024
    );
}

#[test]
fn fragmented_manual_frames_and_fast_exit_preserve_buffered_terminal() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    for mode in ["fragmented", "fast_exit"] {
        let mut worker = Harness::launch(mode, WorkerLimits::default(), 5000);
        let events = worker.observations(Duration::from_secs(15));
        assert!(
            candidate(&events, TerminalKind::Completed),
            "{mode}: {events:?}"
        );
        assert!(
            !failure(&events, "WORKER_EXIT_WITHOUT_RESULT"),
            "{events:?}"
        );
    }
}

#[test]
fn completion_does_not_hide_nonzero_exit_or_trailing_protocol_failures() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    for (mode, code) in [
        ("nonzero_after_completed", None),
        ("duplicate_terminal", Some("WORKER_MESSAGE_UNEXPECTED")),
        ("truncated_after_completed", Some("WORKER_TRUNCATED_FRAME")),
    ] {
        let mut worker = Harness::launch(mode, WorkerLimits::default(), 5000);
        let events = worker.observations(Duration::from_secs(15));
        assert!(
            candidate(&events, TerminalKind::Completed),
            "{mode}: {events:?}"
        );
        if let Some(code) = code {
            assert!(failure(&events, code), "{mode}: {events:?}");
        } else {
            assert!(events.iter().any(|v|matches!(v,WorkerObservation::DirectChildExit(exit) if exit.code==Some(7) && !exit.success)),"{events:?}");
        }
    }
}

#[test]
fn malformed_misbound_replayed_and_flooded_frames_are_rejected() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    for (mode, code) in [
        ("oversized", "WORKER_FRAME_SIZE"),
        ("truncated", "WORKER_TRUNCATED_FRAME"),
        ("garbage", "WORKER_FRAME_INVALID"),
        ("wrong_nonce", "WORKER_CAPABILITY_MISMATCH"),
        ("wrong_session", "WORKER_SESSION_MISMATCH"),
        ("wrong_fence", "WORKER_ATTEMPT_MISMATCH"),
        ("replayed_sequence", "WORKER_SEQUENCE_INVALID"),
        ("wrong_reply", "WORKER_CORRELATION_INVALID"),
        ("nonfinite", "WORKER_FRAME_INVALID"),
        ("flood", "WORKER_PROTOCOL_LIMIT"),
    ] {
        let mut worker = Harness::launch(mode, WorkerLimits::default(), 5000);
        let events = worker.observations(Duration::from_secs(15));
        assert!(failure(&events, code), "{mode}: {events:?}");
    }
}

#[test]
fn zero_exit_without_terminal_is_failure_after_stdout_eof() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch("exit_without_terminal", WorkerLimits::default(), 5000);
    let events = worker.observations(Duration::from_secs(15));
    assert!(failure(&events, "WORKER_EXIT_WITHOUT_RESULT"), "{events:?}");
}

#[test]
fn deadlines_include_launch_and_progress_without_caller_polling() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let limits = WorkerLimits {
        hello_timeout_ms: 100,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::launch("sdk_delayed_ready", limits, 5000);
    std::thread::sleep(Duration::from_millis(300));
    assert!(failure(
        &worker.observations(Duration::from_secs(4)),
        "WORKER_READY_TIMEOUT"
    ));
    let mut worker = Harness::launch("sdk_ignore_cancel", WorkerLimits::default(), 150);
    worker.ready();
    std::thread::sleep(Duration::from_millis(300));
    assert!(failure(
        &worker.observations(Duration::from_secs(4)),
        "WORKER_WALL_TIME_LIMIT"
    ));
}

#[test]
fn failed_preflight_returns_original_live_child() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let directory = TempDir::new().unwrap();
    let codec = Arc::new(runtime_codec());
    let prepared = prepared(&codec, 5000);
    let launched = Instant::now();
    let child = command("sdk_delayed_ready", &directory).spawn().unwrap();
    let pid = child.id();
    let limits = WorkerLimits {
        frame_bytes: 0,
        ..WorkerLimits::default()
    };
    match WorkerSession::attach(child, launched, prepared, limits, codec) {
        Err(AttachError::Preflight { error, mut process }) => {
            assert_eq!(error.code, "WORKER_LIMITS_INVALID");
            assert_eq!(process.id(), pid);
            assert!(process.try_wait().unwrap().is_none());
            process.kill().unwrap();
            process.wait().unwrap();
        }
        other => panic!("unexpected attach result: {}", other.is_ok()),
    }
}

#[cfg(windows)]
#[test]
fn descendant_held_pipe_is_reported_detached_and_fixture_descendant_is_cleaned() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let limits = WorkerLimits {
        drain_timeout_ms: 150,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::launch("descendant_pipe", limits, 5000);
    let events = worker.observations(Duration::from_secs(15));
    assert!(candidate(&events, TerminalKind::Completed), "{events:?}");
    assert!(failure(&events, "WORKER_DRAIN_TIMEOUT"), "{events:?}");
    assert!(events.iter().any(|v|matches!(v,WorkerObservation::StreamEnd(status) if status.detached_threads>0 && !status.stdout_complete)),"{events:?}");
    drop(worker); // Harness waits on the identified descendant's real process handle.
}

#[test]
fn supervised_cancel_kills_descendant_and_reports_verified_tree() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let limits = WorkerLimits {
        cancel_grace_ms: 150,
        drain_timeout_ms: 2_000,
        ..WorkerLimits::default()
    };
    let mut worker = Harness::launch_supervised("sdk_descendant", limits, 5000);
    worker.ready();
    let (pid, token) = wait_supervised_pid(&worker.directory);
    assert!(identity_alive(pid, token), "descendant was not running");
    worker.session.cancel("cancel-op").unwrap();
    let events = worker.observations(Duration::from_secs(15));
    assert!(failure(&events, "WORKER_CANCEL_LIMIT"), "{events:?}");
    assert!(
        events
            .iter()
            .any(|v| matches!(v, WorkerObservation::DirectChildExit(_))),
        "{events:?}"
    );
    let io = stream_end(&events);
    assert_eq!(io.tree_state, TreeState::Empty, "{io:?}");
    assert!(
        wait_dead(pid, token, Duration::from_secs(10)),
        "contained descendant survived tree termination"
    );
}

#[test]
fn supervised_direct_stop_kills_descendant_before_stream_end() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch_supervised(
        "sdk_descendant",
        WorkerLimits::default(),
        5000,
    );
    worker.ready();
    let (pid, token) = wait_supervised_pid(&worker.directory);
    worker.session.request_direct_child_stop().unwrap();
    let events = worker.observations(Duration::from_secs(15));
    let io = stream_end(&events);
    assert_eq!(io.tree_state, TreeState::Empty, "{io:?}");
    assert!(
        wait_dead(pid, token, Duration::from_secs(10)),
        "contained descendant survived direct stop"
    );
}

#[test]
fn unsupervised_stream_end_reports_tree_state_unknown() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut worker = Harness::launch("sdk_progress", WorkerLimits::default(), 5000);
    worker.ready();
    let events = worker.observations(Duration::from_secs(15));
    assert!(candidate(&events, TerminalKind::Completed), "{events:?}");
    // Never fabricated: a bare child cannot prove anything about descendants.
    assert_eq!(stream_end(&events).tree_state, TreeState::Unknown);
}
