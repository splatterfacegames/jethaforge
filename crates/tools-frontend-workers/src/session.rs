//! One uncontained attempt over owned pipes. Candidates are never publication authority.
use crate::{
    Result, WorkerError, WorkerLimits,
    framing::{read_frame, write_frame},
    limits::*,
};
use crate::supervise::{SupervisedProcess, TreeState};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, VecDeque},
    io::{self, Read, Write},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, ExitStatus},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tools_frontend_runtime_contracts::{ExecutorBindingT, RuntimeCodec, WorkerStartT};

fn error(code: &'static str, detail: impl Into<String>) -> WorkerError {
    WorkerError::new(code, detail)
}
fn require(ok: bool, code: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(error(code, "worker contract rejected"))
    }
}
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|e| e.into_inner())
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
fn identity(s: &str) -> bool {
    !s.is_empty() && s.len() <= 255 && !s.chars().any(char::is_control)
}
fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayloadBindingKey {
    pub catalog_revision: String,
    pub kind: String,
    pub descriptor_sha256: String,
    pub root: String,
}
impl PayloadBindingKey {
    pub fn from_catalog(codec: &RuntimeCodec, root: &str) -> Result<Self> {
        let v = &codec.catalog()[root];
        require(v.is_object(), "WORKER_REGISTRATION_INVALID")?;
        Ok(Self {
            catalog_revision: text(v, "catalog_revision").into(),
            kind: text(v, "kind").into(),
            descriptor_sha256: text(v, "descriptor_sha256").into(),
            root: root.into(),
        })
    }
    fn matches(&self, v: &Value) -> bool {
        text(v, "catalog_revision") == self.catalog_revision
            && text(v, "kind") == self.kind
            && text(v, "descriptor_sha256") == self.descriptor_sha256
            && text(v, "root") == self.root
    }
    fn valid(&self) -> bool {
        [&self.catalog_revision, &self.kind, &self.root]
            .iter()
            .all(|s| !s.is_empty() && s.len() <= 1024)
            && self.descriptor_sha256.len() == 64
            && self
                .descriptor_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}
#[derive(Clone, Debug)]
pub struct SessionIdentity {
    pub session_id: String,
    pub hello_request_id: String,
    pub host_nonce: String,
}
#[derive(Clone, Debug)]
pub struct WorkerRegistration {
    pub executor: ExecutorBindingT,
    pub parameters: PayloadBindingKey,
    pub result: PayloadBindingKey,
    pub capabilities: BTreeSet<String>,
    pub stages: BTreeSet<String>,
}
/// A validated, immutable Start and trusted registration; no executable or path selection.
#[derive(Clone, Debug)]
pub struct PreparedWorker {
    identity: SessionIdentity,
    registration: WorkerRegistration,
    start: Value,
    fence: Value,
}
impl PreparedWorker {
    pub fn new(
        identity: SessionIdentity,
        registration: WorkerRegistration,
        start: WorkerStartT,
        codec: &RuntimeCodec,
    ) -> Result<Self> {
        require(
            [
                &identity.session_id,
                &identity.hello_request_id,
                &identity.host_nonce,
                &start.request_id,
            ]
            .iter()
            .all(|s| self::identity(s)),
            "WORKER_CONFIGURATION_INVALID",
        )?;
        require(
            identity.hello_request_id != start.request_id,
            "WORKER_CORRELATION_INVALID",
        )?;
        require(
            registration.parameters.valid()
                && registration.result.valid()
                && registration.capabilities.len() <= 256
                && registration.stages.len() <= 256
                && registration
                    .capabilities
                    .iter()
                    .chain(&registration.stages)
                    .all(|s| !s.is_empty() && s.len() <= 1024),
            "WORKER_REGISTRATION_INVALID",
        )?;
        require(
            *start.executor == registration.executor
                && start.budget.wall_time_ms <= MAX_WALL_TIME_MS,
            "WORKER_REGISTRATION_INVALID",
        )?;
        let mut builder = flatbuffers::FlatBufferBuilder::new();
        let root = start.pack(&mut builder);
        builder.finish(root, None);
        let start = codec
            .decode_json("WorkerStart", builder.finished_data())
            .map_err(|e| error("WORKER_START_INVALID", e))?;
        require(
            registration.parameters.matches(&start["parameters"])
                && text(&start["executor"], "result_descriptor")
                    == registration.result.descriptor_sha256,
            "WORKER_REGISTRATION_INVALID",
        )?;
        let mut fence = json!({});
        for k in [
            "namespace",
            "job_id",
            "attempt_id",
            "generation",
            "controller_epoch",
            "launch_id",
        ] {
            fence[k] = start[k].clone();
        }
        // Exact declared artifact IDs, never a wire-selected filesystem lookup.
        let artifacts = start["artifacts"]
            .as_array()
            .ok_or_else(|| error("WORKER_START_INVALID", "artifacts"))?;
        let tokens = start["input_tokens"]
            .as_array()
            .ok_or_else(|| error("WORKER_START_INVALID", "input tokens"))?;
        let ids: BTreeSet<_> = artifacts
            .iter()
            .map(|v| text(&v["key"], "artifact_id"))
            .collect();
        let token_ids: BTreeSet<_> = tokens.iter().map(|v| text(v, "artifact_id")).collect();
        let token_names: BTreeSet<_> = tokens.iter().map(|v| text(v, "token")).collect();
        require(
            ids.len() == artifacts.len()
                && ids == token_ids
                && token_names.len() == tokens.len()
                && artifacts
                    .iter()
                    .all(|v| v["key"]["namespace"] == start["namespace"]),
            "WORKER_START_INVALID",
        )?;
        Ok(Self {
            identity,
            registration,
            start,
            fence,
        })
    }
    fn hello(&self, limits: &WorkerLimits) -> Value {
        json!({"versions":[1],"host_nonce":self.identity.host_nonce,"executor":self.start["executor"],"capabilities":self.registration.capabilities,"limits":{"frame_bytes":limits.frame_bytes,"chunk_bytes":limits.chunk_bytes,"queue_frames":limits.queue_frames,"heartbeat_interval_ms":limits.heartbeat_interval_ms.to_string(),"heartbeat_timeout_ms":limits.heartbeat_timeout_ms.to_string()}})
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalKind {
    Completed,
    Failed,
    Cancelled,
}
#[derive(Clone, Debug)]
pub struct DirectChildExit {
    pub code: Option<i32>,
    pub success: bool,
}
#[derive(Clone, Debug, Default)]
pub struct IoStatus {
    pub stdout_complete: bool,
    pub stderr_complete: bool,
    pub writer_complete: bool,
    pub joined_threads: usize,
    pub detached_threads: usize,
    /// Descendant teardown evidence at stream end: `Unknown` for unsupervised
    /// children, `Empty` only when the supervisor verified it, `Residual`
    /// when the bounded drain expired first. This is the bit the host maps
    /// onto `TerminationEvidence::process_tree_empty`.
    pub tree_state: TreeState,
}
#[derive(Clone)]
pub enum WorkerObservation {
    Ready(Vec<u8>),
    Progress(Vec<u8>),
    TerminalCandidate { kind: TerminalKind, frame: Vec<u8> },
    DirectChildExit(DirectChildExit),
    ProtocolFailure(WorkerError),
    StreamEnd(IoStatus),
}
impl std::fmt::Debug for WorkerObservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready(bytes) => f.debug_tuple("ReadyBytes").field(&bytes.len()).finish(),
            Self::Progress(bytes) => f.debug_tuple("ProgressBytes").field(&bytes.len()).finish(),
            Self::TerminalCandidate { kind, frame } => f
                .debug_struct("TerminalCandidate")
                .field("kind", kind)
                .field("bytes", &frame.len())
                .finish(),
            Self::DirectChildExit(exit) => f.debug_tuple("DirectChildExit").field(exit).finish(),
            Self::ProtocolFailure(error) => f.debug_tuple("ProtocolFailure").field(error).finish(),
            Self::StreamEnd(io) => f.debug_tuple("StreamEnd").field(io).finish(),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct StderrSnapshot {
    pub tail: Vec<u8>,
    pub diagnostic_prefix: Vec<u8>,
    pub total_bytes: u64,
    pub tail_discarded_bytes: u64,
    pub diagnostic_discarded_bytes: u64,
    pub complete: bool,
}
#[derive(Debug)]
pub enum AttachError<P = Child> {
    /// No pipe was taken and no process operation occurred; caller retains ownership.
    /// The process is boxed so a heavy contained process cannot bloat the Err
    /// variant on the hot Result.
    Preflight { error: WorkerError, process: Box<P> },
    /// Setup failed after ownership transfer. Stop/drain is bounded, never containment.
    Setup {
        error: WorkerError,
        direct_exit: Option<DirectChildExit>,
        io: IoStatus,
    },
}
impl<P> std::fmt::Display for AttachError<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Preflight { error, .. } | Self::Setup { error, .. } => write!(f, "{error}"),
        }
    }
}
impl<P: std::fmt::Debug> std::error::Error for AttachError<P> {}

// The session owns its process and pipe handles through this boundary. A
// supervised launch promises contained, observable descendants; a bare Child
// deliberately promises nothing.
pub(crate) trait OwnedProcess: Send {
    fn has_pipes(&self) -> bool;
    fn take_stdin(&mut self) -> Option<ChildStdin>;
    fn take_stdout(&mut self) -> Option<ChildStdout>;
    fn take_stderr(&mut self) -> Option<ChildStderr>;
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>>;
    /// Stop what this handle is responsible for: the whole containment for a
    /// supervised process, only the direct child for a bare Child.
    fn direct_stop(&mut self) -> io::Result<()>;
    /// Whether descendants are contained so their teardown is observable.
    fn supervised(&self) -> bool {
        false
    }
    /// Cheap teardown probe, only meaningful when `supervised()` is true. The
    /// default returns `true` — an unsupervised child has nothing verifiable
    /// to wait on — and `TreeState` still reports `Unknown` for it.
    fn tree_empty(&mut self) -> bool {
        true
    }
}
impl OwnedProcess for Child {
    fn has_pipes(&self) -> bool {
        self.stdin.is_some() && self.stdout.is_some() && self.stderr.is_some()
    }
    fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.stdin.take()
    }
    fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.stdout.take()
    }
    fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.stderr.take()
    }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        Child::try_wait(self)
    }
    fn direct_stop(&mut self) -> io::Result<()> {
        self.kill()
    }
}
impl OwnedProcess for SupervisedProcess {
    fn has_pipes(&self) -> bool {
        true // Supervision always spawns with all three pipes.
    }
    fn take_stdin(&mut self) -> Option<ChildStdin> {
        SupervisedProcess::take_stdin(self)
    }
    fn take_stdout(&mut self) -> Option<ChildStdout> {
        SupervisedProcess::take_stdout(self)
    }
    fn take_stderr(&mut self) -> Option<ChildStderr> {
        SupervisedProcess::take_stderr(self)
    }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        SupervisedProcess::try_wait(self)
    }
    fn direct_stop(&mut self) -> io::Result<()> {
        self.stop_tree()
    }
    fn supervised(&self) -> bool {
        true
    }
    fn tree_empty(&mut self) -> bool {
        SupervisedProcess::tree_empty(self)
    }
}
type Reader = Box<dyn Read + Send>;
type Writer = Box<dyn Write + Send>;
struct Packet {
    wire: Vec<u8>,
    root: String,
    sequence: u64,
    reply: String,
    nonce: String,
    validated_at: Instant,
    ready_limits: Option<(u32, u32, bool)>,
}
struct PendingWrite {
    wire: Vec<u8>,
    queued: Instant,
}
struct State {
    inbound: VecDeque<Packet>,
    input_progress: Option<Packet>,
    input_error: Option<WorkerError>,
    input_closed: bool,
    stdout_done: bool,
    writes: VecDeque<PendingWrite>,
    writing: Option<Instant>,
    write_error: Option<WorkerError>,
    writer_closed: bool,
    writer_done: bool,
    ready: bool,
    started: bool,
    terminal: bool,
    cancel_allowed: bool,
    cancel: Option<String>,
    cancel_seen: bool,
    stop: bool,
    ended: bool,
    observations: VecDeque<WorkerObservation>,
    progress: Option<Vec<u8>>,
    progress_due: Instant,
    stderr: StderrSnapshot,
    tail: VecDeque<u8>,
    maximum: u32,
    capacity: usize,
    write_timeout: Duration,
}
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}
impl Shared {
    fn new(limits: &WorkerLimits) -> Self {
        Self {
            state: Mutex::new(State {
                inbound: VecDeque::new(),
                input_progress: None,
                input_error: None,
                input_closed: false,
                stdout_done: false,
                writes: VecDeque::new(),
                writing: None,
                write_error: None,
                writer_closed: false,
                writer_done: false,
                ready: false,
                started: false,
                terminal: false,
                cancel_allowed: false,
                cancel: None,
                cancel_seen: false,
                stop: false,
                ended: false,
                observations: VecDeque::new(),
                progress: None,
                progress_due: Instant::now(),
                stderr: StderrSnapshot::default(),
                tail: VecDeque::new(),
                maximum: limits.frame_bytes,
                capacity: limits.queue_frames as usize,
                write_timeout: ms(limits.write_timeout_ms),
            }),
            wake: Condvar::new(),
        }
    }
    fn enqueue(&self, wire: Vec<u8>) -> Result<()> {
        let mut s = lock(&self.state);
        require(!s.writer_closed, "WORKER_TRANSPORT_CLOSED")?;
        require(wire.len() <= s.maximum as usize, "WORKER_FRAME_SIZE")?;
        require(s.writes.len() < s.capacity, "WORKER_PROTOCOL_LIMIT")?;
        s.writes.push_back(PendingWrite {
            wire,
            queued: Instant::now(),
        });
        self.wake.notify_all();
        Ok(())
    }
}

pub struct WorkerSession {
    shared: Arc<Shared>,
    monitor: Option<JoinHandle<()>>,
}
impl WorkerSession {
    pub fn attach(
        child: Child,
        launched_at: Instant,
        prepared: PreparedWorker,
        limits: WorkerLimits,
        codec: Arc<RuntimeCodec>,
    ) -> std::result::Result<Self, AttachError<Child>> {
        Self::attach_owned(child, launched_at, prepared, limits, codec)
    }
    /// Attach a contained process: `stop` kills the whole tree, and the final
    /// [`IoStatus::tree_state`] records whether teardown was verified before
    /// the captured pipes drained.
    pub fn attach_supervised(
        process: SupervisedProcess,
        prepared: PreparedWorker,
        limits: WorkerLimits,
        codec: Arc<RuntimeCodec>,
    ) -> std::result::Result<Self, AttachError<SupervisedProcess>> {
        let launched_at = process.launched_at();
        Self::attach_owned(process, launched_at, prepared, limits, codec)
    }
    fn attach_owned<P>(
        mut process: P,
        launched_at: Instant,
        prepared: PreparedWorker,
        limits: WorkerLimits,
        codec: Arc<RuntimeCodec>,
    ) -> std::result::Result<Self, AttachError<P>>
    where
        P: OwnedProcess + 'static,
    {
        let hello = prepared.hello(&limits);
        let preflight = (|| {
            limits.validate()?;
            require(
                launched_at <= Instant::now(),
                "WORKER_CONFIGURATION_INVALID",
            )?;
            require(process.has_pipes(), "WORKER_PIPES_REQUIRED")?;
            let wire = encode_frame(
                &codec,
                &prepared,
                1,
                "WorkerHello",
                &hello,
                Some(&prepared.identity.hello_request_id),
            )?;
            require(
                wire.len() <= limits.frame_bytes as usize,
                "WORKER_FRAME_SIZE",
            )?;
            let start = encode_frame(
                &codec,
                &prepared,
                2,
                "WorkerStart",
                &prepared.start,
                Some(text(&prepared.start, "request_id")),
            )?;
            require(
                start.len() <= limits.frame_bytes as usize,
                "WORKER_FRAME_SIZE",
            )?;
            Ok(wire)
        })();
        let hello_wire = match preflight {
            Ok(v) => v,
            Err(error) => {
                return Err(AttachError::Preflight {
                    error,
                    process: Box::new(process),
                });
            }
        };
        let shared = Arc::new(Shared::new(&limits));
        // Park all threads before transferring any pipes/process. Thread creation
        // failure therefore retains the original process and all of its pipes.
        let (read_tx, read_rx) = std::sync::mpsc::sync_channel::<Reader>(1);
        let (err_tx, err_rx) = std::sync::mpsc::sync_channel::<Reader>(1);
        let (write_tx, write_rx) = std::sync::mpsc::sync_channel::<Writer>(1);
        let (monitor_tx, monitor_rx) =
            std::sync::mpsc::sync_channel::<(Box<dyn OwnedProcess>, Vec<JoinHandle<()>>)>(1);
        let mut threads = vec![];
        let s = shared.clone();
        let p = prepared.clone();
        let c = codec.clone();
        let h = hello.clone();
        let read = thread::Builder::new()
            .name("worker-stdout".into())
            .spawn(move || {
                if let Ok(pipe) = read_rx.recv() {
                    reader_loop(pipe, s, p, c, h)
                }
            });
        match read {
            Ok(t) => threads.push(t),
            Err(e) => {
                return Err(AttachError::Preflight {
                    error: error("WORKER_SETUP_FAILED", e.to_string()),
                    process: Box::new(process),
                });
            }
        }
        let s = shared.clone();
        let stderr = thread::Builder::new()
            .name("worker-stderr".into())
            .spawn(move || {
                if let Ok(pipe) = err_rx.recv() {
                    stderr_loop(pipe, s)
                }
            });
        match stderr {
            Ok(t) => threads.push(t),
            Err(e) => {
                drop(read_tx);
                return Err(AttachError::Preflight {
                    error: error("WORKER_SETUP_FAILED", e.to_string()),
                    process: Box::new(process),
                });
            }
        }
        let s = shared.clone();
        let writer = thread::Builder::new()
            .name("worker-stdin".into())
            .spawn(move || {
                if let Ok(pipe) = write_rx.recv() {
                    writer_loop(pipe, s)
                }
            });
        match writer {
            Ok(t) => threads.push(t),
            Err(e) => {
                drop(read_tx);
                drop(err_tx);
                return Err(AttachError::Preflight {
                    error: error("WORKER_SETUP_FAILED", e.to_string()),
                    process: Box::new(process),
                });
            }
        }
        let s = shared.clone();
        let l = limits.clone();
        let monitor = thread::Builder::new()
            .name("worker-monitor".into())
            .spawn(move || {
                if let Ok((process, threads)) = monitor_rx.recv() {
                    monitor_loop(process, threads, s, prepared, codec, l, launched_at)
                }
            });
        let monitor = match monitor {
            Ok(t) => t,
            Err(e) => {
                drop(read_tx);
                drop(err_tx);
                drop(write_tx);
                return Err(AttachError::Preflight {
                    error: error("WORKER_SETUP_FAILED", e.to_string()),
                    process: Box::new(process),
                });
            }
        };
        // No fallible setup remains: parked receivers cannot exit before receiving.
        shared
            .enqueue(hello_wire)
            .expect("preflight frame and empty queue");
        let stdout: Reader = Box::new(process.take_stdout().unwrap());
        let stderr: Reader = Box::new(process.take_stderr().unwrap());
        let stdin: Writer = Box::new(process.take_stdin().unwrap());
        read_tx.send(stdout).expect("parked reader");
        err_tx.send(stderr).expect("parked stderr");
        write_tx.send(stdin).expect("parked writer");
        let process: Box<dyn OwnedProcess> = Box::new(process);
        if let Err(failed) = monitor_tx.send((process, threads)) {
            let (mut process, threads) = failed.0;
            let _ = process.direct_stop();
            let (direct_exit, io) = bounded_setup_drain(&mut *process, threads, &shared, &limits);
            return Err(AttachError::Setup {
                error: error("WORKER_SETUP_FAILED", "monitor startup failed"),
                direct_exit,
                io,
            });
        }
        Ok(Self {
            shared,
            monitor: Some(monitor),
        })
    }
    /// Wait at most `timeout`; monitor deadlines do not depend on this call.
    pub fn next(&mut self, timeout: Duration) -> Result<Option<WorkerObservation>> {
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or_else(|| error("WORKER_CONFIGURATION_INVALID", "timeout overflow"))?;
        let mut s = lock(&self.shared.state);
        loop {
            // Preserve progress before the terminal if it was not consumed yet.
            let terminal_next = matches!(
                s.observations.front(),
                Some(WorkerObservation::TerminalCandidate { .. })
            );
            if s.progress.is_some()
                && (s.observations.is_empty() || terminal_next)
                && Instant::now() >= s.progress_due
            {
                let progress = s.progress.take().unwrap();
                s.progress_due = Instant::now() + ms(200);
                return Ok(Some(WorkerObservation::Progress(progress)));
            }
            if let Some(v) = s.observations.pop_front() {
                if matches!(
                    v,
                    WorkerObservation::TerminalCandidate { .. }
                        | WorkerObservation::ProtocolFailure(_)
                        | WorkerObservation::StreamEnd(_)
                ) {
                    s.progress = None;
                }
                return Ok(Some(v));
            }
            if s.ended || Instant::now() >= deadline {
                return Ok(None);
            }
            let mut wait = deadline.saturating_duration_since(Instant::now());
            if s.progress.is_some() {
                wait = wait.min(s.progress_due.saturating_duration_since(Instant::now()));
            }
            s = self
                .shared
                .wake
                .wait_timeout(s, wait)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
    pub fn cancel(&mut self, control_operation_id: &str) -> Result<()> {
        require(identity(control_operation_id), "WORKER_CORRELATION_INVALID")?;
        let mut s = lock(&self.shared.state);
        require(
            s.ready && !s.terminal && !s.ended && !s.cancel_seen,
            "WORKER_MESSAGE_UNEXPECTED",
        )?;
        require(s.cancel_allowed, "WORKER_CAPABILITY_UNAVAILABLE")?;
        s.cancel_seen = true;
        s.cancel = Some(control_operation_id.into());
        self.shared.wake.notify_all();
        Ok(())
    }
    /// Request direct-child stop only. This is not descendant cleanup evidence.
    pub fn request_direct_child_stop(&mut self) -> Result<()> {
        let mut s = lock(&self.shared.state);
        s.stop = true;
        self.shared.wake.notify_all();
        Ok(())
    }
    pub fn stderr_snapshot(&self) -> StderrSnapshot {
        let s = lock(&self.shared.state);
        let mut result = s.stderr.clone();
        result.tail = s.tail.iter().copied().collect();
        result
    }
}
impl Drop for WorkerSession {
    fn drop(&mut self) {
        let _ = self.request_direct_child_stop();
        if self.monitor.as_ref().is_some_and(|t| t.is_finished()) {
            let _ = self.monitor.take().unwrap().join();
        } /* Otherwise explicitly detached; bounded monitor drain continues. */
    }
}

fn encode_frame(
    codec: &RuntimeCodec,
    p: &PreparedWorker,
    seq: u64,
    root: &str,
    value: &Value,
    request: Option<&str>,
) -> Result<Vec<u8>> {
    let frame = codec
        .frame(root, value, &p.identity.session_id, seq, request, None)
        .map_err(|e| error("WORKER_FRAME_INVALID", e))?;
    codec
        .encode_json("WorkerFrame", &frame)
        .map_err(|e| error("WORKER_FRAME_INVALID", e))
}
fn request_id(p: &PreparedWorker, kind: &str, sequence: u64) -> String {
    let mut id = format!("host-{kind}-{sequence}");
    while id == p.identity.hello_request_id || id == text(&p.start, "request_id") {
        id.push('-');
    }
    id
}
fn reserve_request(requests: &mut usize) -> Result<()> {
    require(*requests < MAX_REQUESTS, "WORKER_PROTOCOL_LIMIT")?;
    *requests += 1;
    Ok(())
}
fn packet_expired(
    received: Instant,
    ready: Option<Instant>,
    wall: Option<Instant>,
    cancel: Option<Instant>,
    heartbeat: Option<Instant>,
) -> Option<&'static str> {
    [
        (ready, "WORKER_READY_TIMEOUT"),
        (wall, "WORKER_WALL_TIME_LIMIT"),
        (cancel, "WORKER_CANCEL_LIMIT"),
        (heartbeat, "WORKER_HEARTBEAT_TIMEOUT"),
    ]
    .into_iter()
    .find_map(|(deadline, code)| {
        deadline
            .filter(|deadline| received >= *deadline)
            .map(|_| code)
    })
}
fn decode_packet(
    codec: &RuntimeCodec,
    p: &PreparedWorker,
    wire: Vec<u8>,
    previous: u64,
) -> Result<(Packet, Value)> {
    let frame = codec
        .decode_json("WorkerFrame", &wire)
        .map_err(|e| error("WORKER_FRAME_INVALID", e))?;
    require(
        text(&frame, "session_id") == p.identity.session_id,
        "WORKER_SESSION_MISMATCH",
    )?;
    let sequence = text(&frame, "sequence")
        .parse::<u64>()
        .map_err(|_| error("WORKER_SEQUENCE_INVALID", "sequence"))?;
    require(sequence > previous, "WORKER_SEQUENCE_INVALID")?;
    let registration = codec
        .catalog()
        .as_object()
        .unwrap()
        .values()
        .find(|r| {
            r["kind"] == frame["kind"]
                && r["catalog_revision"] == frame["payload_catalog_revision"]
                && r["descriptor_sha256"] == frame["payload_descriptor"]
                && r["correlation"].is_string()
        })
        .ok_or_else(|| error("WORKER_FRAME_INVALID", "unregistered envelope"))?;
    let root = text(registration, "root").to_owned();
    let bytes: Vec<u8> = serde_json::from_value(frame["payload"].clone())
        .map_err(|e| error("WORKER_FRAME_INVALID", e.to_string()))?;
    let body = codec
        .decode_json(&root, &bytes)
        .map_err(|e| error("WORKER_FRAME_INVALID", e))?;
    Ok((
        Packet {
            wire,
            root,
            sequence,
            reply: text(&frame, "reply_to").into(),
            nonce: text(&body, "nonce").into(),
            validated_at: Instant::now(),
            ready_limits: None,
        },
        body,
    ))
}
fn outputs_valid(p: &PreparedWorker, body: &Value) -> Result<()> {
    if let Some(outputs) = body["outputs"].as_array() {
        let count = p.start["budget"]["output_count"].as_u64().unwrap();
        require(outputs.len() <= count as usize, "WORKER_OUTPUT_LIMIT")?;
        let names: BTreeSet<_> = outputs.iter().map(|v| text(v, "token")).collect();
        require(names.len() == outputs.len(), "WORKER_OUTPUT_LIMIT")?;
        let max = text(&p.start["budget"], "output_bytes")
            .parse::<u64>()
            .unwrap();
        let mut claimed = 0u64;
        for output in outputs {
            if let Some(n) = output["claimed_bytes"].as_str() {
                let n = n.parse::<u64>().unwrap();
                claimed = claimed
                    .checked_add(n)
                    .ok_or_else(|| error("WORKER_OUTPUT_LIMIT", "claimed byte overflow"))?;
            }
            require(claimed <= max, "WORKER_OUTPUT_LIMIT")?;
        }
    }
    Ok(())
}
fn reader_loop(
    mut pipe: Reader,
    shared: Arc<Shared>,
    p: PreparedWorker,
    codec: Arc<RuntimeCodec>,
    hello: Value,
) {
    let result = (|| -> Result<()> {
        let mut previous = 0;
        let mut ready = false;
        let mut terminal = false;
        let mut progress_allowed = false;
        let mut window = Instant::now();
        let mut count = 0;
        let mut size = 0;
        let mut total = 0;
        loop {
            let maximum = {
                let s = lock(&shared.state);
                if s.input_closed {
                    return Ok(());
                }
                s.maximum
            };
            let Some(wire) = read_frame(&mut pipe, maximum)? else {
                return Ok(());
            };
            if window.elapsed() >= Duration::from_secs(1) {
                window = Instant::now();
                count = 0;
                size = 0;
            }
            count += 1;
            size += wire.len() + 4;
            total += 1;
            require(
                count <= MAX_INBOUND_FRAMES_PER_SECOND
                    && size <= MAX_INBOUND_BYTES_PER_SECOND
                    && total <= MAX_REQUESTS,
                "WORKER_PROTOCOL_LIMIT",
            )?;
            let (mut packet, body) = decode_packet(&codec, &p, wire, previous)?;
            previous = packet.sequence;
            require(!terminal, "WORKER_MESSAGE_UNEXPECTED")?;
            match packet.root.as_str() {
                "WorkerReady" => {
                    require(!ready, "WORKER_MESSAGE_UNEXPECTED")?;
                    require(
                        packet.reply == p.identity.hello_request_id,
                        "WORKER_CORRELATION_INVALID",
                    )?;
                    codec
                        .validate_ready(&hello, &body)
                        .map_err(|e| error("WORKER_CAPABILITY_MISMATCH", e))?;
                    let caps = body["capabilities"].as_array().unwrap();
                    let distinct: BTreeSet<_> = caps.iter().map(|v| v.as_str().unwrap()).collect();
                    require(distinct.len() == caps.len(), "WORKER_CAPABILITY_MISMATCH")?;
                    progress_allowed = distinct.contains("progress");
                    let maximum = body["limits"]["frame_bytes"].as_u64().unwrap() as u32;
                    let capacity = body["limits"]["queue_frames"].as_u64().unwrap() as u32;
                    require(packet.wire.len() <= maximum as usize, "WORKER_FRAME_SIZE")?;
                    packet.ready_limits =
                        Some((maximum, capacity, distinct.contains("cooperative_cancel")));
                    ready = true;
                }
                "WorkerProgress" | "WorkerPong" | "WorkerCompleted" | "WorkerFailed"
                | "WorkerCancelled" => {
                    require(
                        ready && lock(&shared.state).started,
                        "WORKER_MESSAGE_UNEXPECTED",
                    )?;
                    require(body["fence"] == p.fence, "WORKER_ATTEMPT_MISMATCH")?;
                    match packet.root.as_str() {
                        "WorkerProgress" => require(
                            progress_allowed
                                && p.registration.stages.contains(text(&body, "stage_id")),
                            "WORKER_CAPABILITY_MISMATCH",
                        )?,
                        "WorkerPong" => {}
                        _ => {
                            require(
                                packet.reply == text(&p.start, "request_id"),
                                "WORKER_CORRELATION_INVALID",
                            )?;
                            if packet.root == "WorkerCompleted" {
                                require(
                                    p.registration.result.matches(&body["result"]),
                                    "WORKER_PAYLOAD_MISMATCH",
                                )?;
                            }
                            outputs_valid(&p, &body)?;
                            terminal = true;
                        }
                    }
                }
                _ => {
                    return Err(error(
                        "WORKER_MESSAGE_UNEXPECTED",
                        "host-only or unsupported message",
                    ));
                }
            }
            packet.validated_at = Instant::now();
            let mut s = lock(&shared.state);
            if s.input_closed {
                return Ok(());
            }
            if let Some((maximum, capacity, cancel_allowed)) = packet.ready_limits {
                s.maximum = maximum;
                s.capacity = capacity as usize;
                s.cancel_allowed = cancel_allowed;
            }
            if packet.root == "WorkerProgress" {
                s.input_progress = Some(packet);
            } else {
                require(s.inbound.len() < s.capacity, "WORKER_PROTOCOL_LIMIT")?;
                s.inbound.push_back(packet);
            }
            shared.wake.notify_all();
        }
    })();
    let mut s = lock(&shared.state);
    if let Err(e) = result {
        if !s.input_closed {
            s.input_error = Some(e);
        }
    }
    s.stdout_done = true;
    shared.wake.notify_all();
}
fn writer_loop(mut pipe: Writer, shared: Arc<Shared>) {
    loop {
        let (pending, maximum, timeout) = {
            let mut s = lock(&shared.state);
            while s.writes.is_empty() && !s.writer_closed {
                s = shared.wake.wait(s).unwrap_or_else(|e| e.into_inner());
            }
            if s.writer_closed {
                break;
            }
            let pending = s.writes.pop_front().unwrap();
            s.writing = Some(pending.queued);
            (pending, s.maximum, s.write_timeout)
        };
        let mut result = write_frame(&mut pipe, &pending.wire, maximum);
        if pending.queued.elapsed() >= timeout {
            result = Err(error(
                "WORKER_WRITE_TIMEOUT",
                "pipe write completed after deadline",
            ));
        }
        let mut s = lock(&shared.state);
        s.writing = None;
        if let Err(e) = result {
            s.write_error = Some(e);
            break;
        }
        shared.wake.notify_all();
    }
    drop(pipe);
    let mut s = lock(&shared.state);
    s.writer_done = true;
    shared.wake.notify_all();
}
fn stderr_loop(mut pipe: Reader, shared: Arc<Shared>) {
    let mut buffer = [0u8; 8192];
    let complete = loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break true,
            Ok(n) => {
                let mut s = lock(&shared.state);
                s.stderr.total_bytes = s.stderr.total_bytes.saturating_add(n as u64);
                let room = STDERR_DIAGNOSTIC_BYTES - s.stderr.diagnostic_prefix.len();
                s.stderr
                    .diagnostic_prefix
                    .extend_from_slice(&buffer[..n.min(room)]);
                let discard = (s.tail.len() + n).saturating_sub(STDERR_TAIL_BYTES);
                s.tail.drain(..discard);
                s.tail.extend(&buffer[..n]);
                s.stderr.tail_discarded_bytes =
                    s.stderr.total_bytes.saturating_sub(s.tail.len() as u64);
                s.stderr.diagnostic_discarded_bytes = s
                    .stderr
                    .total_bytes
                    .saturating_sub(s.stderr.diagnostic_prefix.len() as u64);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                lock(&shared.state)
                    .input_error
                    .get_or_insert_with(|| error("WORKER_STDERR_IO", e.to_string()));
                break false;
            }
        }
    };
    let mut s = lock(&shared.state);
    s.stderr.complete = complete;
    shared.wake.notify_all();
}
fn take_packet(s: &mut State) -> Option<Packet> {
    if s.input_progress
        .as_ref()
        .is_some_and(|p| s.inbound.front().is_none_or(|c| p.sequence < c.sequence))
    {
        s.input_progress.take()
    } else {
        s.inbound.pop_front()
    }
}
fn input_resolved(s: &State) -> bool {
    s.inbound.is_empty()
        && s.input_progress.is_none()
        && s.input_error.is_none()
        && s.write_error.is_none()
}
fn fail(shared: &Shared, failure: &mut bool, e: WorkerError) {
    if !*failure {
        let mut s = lock(&shared.state);
        s.observations
            .push_back(WorkerObservation::ProtocolFailure(e));
        s.writer_closed = true;
        s.writes.clear();
        *failure = true;
        shared.wake.notify_all();
    }
}
fn exit_value(exit: ExitStatus) -> DirectChildExit {
    DirectChildExit {
        code: exit.code(),
        success: exit.success(),
    }
}
fn tree_state(process: &mut dyn OwnedProcess, tree_empty: bool) -> TreeState {
    if !process.supervised() {
        TreeState::Unknown
    } else if tree_empty {
        TreeState::Empty
    } else {
        TreeState::Residual
    }
}
fn finish_io(threads: Vec<JoinHandle<()>>, shared: &Shared, tree: TreeState) -> IoStatus {
    let mut joined = 0;
    let mut detached = 0;
    for thread in threads {
        if thread.is_finished() {
            let _ = thread.join();
            joined += 1;
        } else {
            detached += 1;
        }
    }
    let s = lock(&shared.state);
    IoStatus {
        stdout_complete: s.stdout_done,
        stderr_complete: s.stderr.complete,
        writer_complete: s.writer_done,
        joined_threads: joined,
        detached_threads: detached,
        tree_state: tree,
    }
}
fn bounded_setup_drain(
    process: &mut dyn OwnedProcess,
    threads: Vec<JoinHandle<()>>,
    shared: &Shared,
    limits: &WorkerLimits,
) -> (Option<DirectChildExit>, IoStatus) {
    let deadline = Instant::now() + ms(limits.drain_timeout_ms);
    {
        let mut s = lock(&shared.state);
        s.writer_closed = true;
        shared.wake.notify_all();
    }
    let mut exit = None;
    let mut tree_empty = false;
    while Instant::now() < deadline {
        if let Ok(Some(status)) = process.try_wait() {
            exit = Some(exit_value(status));
        }
        if exit.is_some() && !tree_empty {
            tree_empty = process.tree_empty();
        }
        if threads.iter().all(JoinHandle::is_finished) && (exit.is_none() || tree_empty) {
            break;
        }
        thread::sleep(ms(2));
    }
    (exit, finish_io(threads, shared, tree_state(process, tree_empty)))
}

fn monitor_loop(
    mut process: Box<dyn OwnedProcess>,
    threads: Vec<JoinHandle<()>>,
    shared: Arc<Shared>,
    p: PreparedWorker,
    codec: Arc<RuntimeCodec>,
    limits: WorkerLimits,
    launched: Instant,
) {
    let mut seq = 1u64;
    let mut failure = false;
    let mut ready = false;
    let mut terminal = false;
    let mut exited = false;
    let mut stop_sent = false;
    let mut drain = None;
    let mut tree_empty = false;
    let mut finalizing = false;
    let mut terminal_exit_deadline = None;
    let mut started = None;
    let mut cancel_deadline = None;
    let mut last_pong = Instant::now();
    let mut last_ping = Instant::now();
    let mut ping: Option<(String, String)> = None;
    let mut requests = 1usize;
    let wall = ms(text(&p.start["budget"], "wall_time_ms").parse().unwrap());
    loop {
        // At most nine bounded packets per turn; deadlines cannot be starved by a flood.
        for _ in 0..9 {
            let packet = { take_packet(&mut lock(&shared.state)) };
            let Some(packet) = packet else {
                break;
            };
            if failure {
                continue;
            }
            if let Some(code) = packet_expired(
                packet.validated_at,
                (!ready).then_some(launched + ms(limits.hello_timeout_ms)),
                started.map(|t| t + wall),
                cancel_deadline,
                ready.then_some(last_pong + ms(limits.heartbeat_timeout_ms)),
            ) {
                fail(
                    &shared,
                    &mut failure,
                    error(code, "frame validated after its phase deadline"),
                );
                continue;
            }
            let outcome = (|| -> Result<()> {
                match packet.root.as_str() {
                    "WorkerReady" => {
                        require(!ready, "WORKER_MESSAGE_UNEXPECTED")?;
                        seq += 1;
                        let wire = encode_frame(
                            &codec,
                            &p,
                            seq,
                            "WorkerStart",
                            &p.start,
                            Some(text(&p.start, "request_id")),
                        )?;
                        {
                            let mut s = lock(&shared.state);
                            s.started = true;
                        }
                        shared.enqueue(wire)?;
                        ready = true;
                        started = Some(Instant::now());
                        last_ping = Instant::now();
                        last_pong = last_ping;
                        requests += 1;
                        let mut s = lock(&shared.state);
                        s.ready = true;
                        s.observations
                            .push_back(WorkerObservation::Ready(packet.wire));
                    }
                    "WorkerPong" => {
                        let Some((request, nonce)) = ping.as_ref() else {
                            return Err(error("WORKER_CORRELATION_INVALID", "unsolicited Pong"));
                        };
                        require(
                            packet.reply == *request && packet.nonce == *nonce,
                            "WORKER_CORRELATION_INVALID",
                        )?;
                        ping = None;
                        last_pong = packet.validated_at;
                    }
                    "WorkerProgress" => {
                        lock(&shared.state).progress = Some(packet.wire);
                    }
                    root => {
                        let kind = match root {
                            "WorkerCompleted" => TerminalKind::Completed,
                            "WorkerFailed" => TerminalKind::Failed,
                            "WorkerCancelled" => TerminalKind::Cancelled,
                            _ => return Err(error("WORKER_MESSAGE_UNEXPECTED", root)),
                        };
                        terminal = true;
                        terminal_exit_deadline = Some(Instant::now() + ms(limits.drain_timeout_ms));
                        let mut s = lock(&shared.state);
                        s.terminal = true;
                        s.writer_closed = true;
                        s.writes.clear();
                        s.observations
                            .push_back(WorkerObservation::TerminalCandidate {
                                kind,
                                frame: packet.wire,
                            });
                    }
                }
                Ok(())
            })();
            if let Err(e) = outcome {
                fail(&shared, &mut failure, e);
            }
            shared.wake.notify_all();
        }
        let (input_error, write_error, stdout_done, stop, cancel, write_since) = {
            let mut s = lock(&shared.state);
            (
                s.input_error.take(),
                s.write_error.take(),
                s.stdout_done,
                s.stop,
                s.cancel.take(),
                s.writing.or_else(|| s.writes.front().map(|w| w.queued)),
            )
        };
        if let Some(e) = input_error {
            fail(&shared, &mut failure, e);
        }
        if let Some(e) = write_error {
            if e.code == "WORKER_WRITE_TIMEOUT" || (!terminal && !exited) {
                fail(&shared, &mut failure, e);
            }
        }
        let now = Instant::now();
        if write_since.is_some_and(|t| now.duration_since(t) >= ms(limits.write_timeout_ms)) {
            fail(
                &shared,
                &mut failure,
                error("WORKER_WRITE_TIMEOUT", "pipe write deadline"),
            );
        }
        if !failure && !terminal && !exited {
            if !ready && now.duration_since(launched) >= ms(limits.hello_timeout_ms) {
                fail(
                    &shared,
                    &mut failure,
                    error(
                        "WORKER_READY_TIMEOUT",
                        "Ready deadline from original launch",
                    ),
                );
            }
            if started.is_some_and(|t| now.duration_since(t) >= wall) {
                fail(
                    &shared,
                    &mut failure,
                    error("WORKER_WALL_TIME_LIMIT", "attempt wall deadline"),
                );
            }
            if ready && now.duration_since(last_pong) >= ms(limits.heartbeat_timeout_ms) {
                fail(
                    &shared,
                    &mut failure,
                    error(
                        "WORKER_HEARTBEAT_TIMEOUT",
                        "no matching Pong within deadline",
                    ),
                );
            }
            if cancel_deadline.is_some_and(|t| now >= t) {
                fail(
                    &shared,
                    &mut failure,
                    error(
                        "WORKER_CANCEL_LIMIT",
                        "cooperative cancellation grace expired",
                    ),
                );
            }
            if !failure {
                let outgoing = (|| -> Result<()> {
                    if let Some(control) = cancel {
                        require(ready, "WORKER_MESSAGE_UNEXPECTED")?;
                        reserve_request(&mut requests)?;
                        seq = seq
                            .checked_add(1)
                            .ok_or_else(|| error("WORKER_PROTOCOL_LIMIT", "sequence exhausted"))?;
                        let id = request_id(&p, "cancel", seq);
                        let body = json!({"fence":p.fence,"control_operation_id":control});
                        shared.enqueue(encode_frame(
                            &codec,
                            &p,
                            seq,
                            "WorkerCancel",
                            &body,
                            Some(&id),
                        )?)?;
                        cancel_deadline = Some(now + ms(limits.cancel_grace_ms));
                    }
                    if ready
                        && ping.is_none()
                        && now.duration_since(last_ping) >= ms(limits.heartbeat_interval_ms)
                    {
                        reserve_request(&mut requests)?;
                        seq = seq
                            .checked_add(1)
                            .ok_or_else(|| error("WORKER_PROTOCOL_LIMIT", "sequence exhausted"))?;
                        let id = request_id(&p, "ping", seq);
                        let nonce = format!("ping-{seq}");
                        let body = json!({"fence":p.fence,"nonce":nonce});
                        shared.enqueue(encode_frame(
                            &codec,
                            &p,
                            seq,
                            "WorkerPing",
                            &body,
                            Some(&id),
                        )?)?;
                        ping = Some((id, nonce));
                        last_ping = now;
                    }
                    Ok(())
                })();
                if let Err(e) = outgoing {
                    fail(&shared, &mut failure, e);
                }
            }
        }
        if !exited {
            match process.try_wait() {
                Ok(Some(status)) => {
                    exited = true;
                    drain.get_or_insert(now + ms(limits.drain_timeout_ms));
                    let mut s = lock(&shared.state);
                    s.writer_closed = true;
                    s.writes.clear();
                    s.observations
                        .push_back(WorkerObservation::DirectChildExit(exit_value(status)));
                    shared.wake.notify_all();
                }
                Ok(None) => {}
                Err(e) => fail(
                    &shared,
                    &mut failure,
                    error("WORKER_PROCESS_ERROR", e.to_string()),
                ),
            }
        }
        if exited && stdout_done && !terminal && !failure && input_resolved(&lock(&shared.state)) {
            fail(
                &shared,
                &mut failure,
                error(
                    "WORKER_EXIT_WITHOUT_RESULT",
                    "direct process exited after stdout exhausted",
                ),
            );
        }
        if !exited && terminal_exit_deadline.is_some_and(|deadline| now >= deadline) {
            fail(
                &shared,
                &mut failure,
                error(
                    "WORKER_DRAIN_TIMEOUT",
                    "terminal candidate was not followed by direct-child exit",
                ),
            );
        }
        // A supervised session does not finish cleanly while containment
        // still reports live members; the drain deadline bounds the wait.
        if exited && !tree_empty {
            tree_empty = process.tree_empty();
        }
        if (failure || stop) && !exited && !stop_sent {
            let stop_requested_at = Instant::now();
            let result = process.direct_stop();
            stop_sent = true;
            drain = Some(stop_requested_at + ms(limits.drain_timeout_ms));
            {
                let mut s = lock(&shared.state);
                s.writer_closed = true;
                s.writes.clear();
                shared.wake.notify_all();
            }
            if let Err(e) = result {
                fail(
                    &shared,
                    &mut failure,
                    error("WORKER_PROCESS_ERROR", e.to_string()),
                );
            }
        }
        let all_done = threads.iter().all(JoinHandle::is_finished);
        if finalizing {
            fail(
                &shared,
                &mut failure,
                error(
                    "WORKER_DRAIN_TIMEOUT",
                    "direct stop/exit did not close all owned pipes within deadline",
                ),
            );
            break;
        }
        if exited && all_done && tree_empty {
            if input_resolved(&lock(&shared.state)) {
                if !terminal && !failure {
                    fail(
                        &shared,
                        &mut failure,
                        error(
                            "WORKER_EXIT_WITHOUT_RESULT",
                            "direct process exited after stdout exhausted",
                        ),
                    );
                }
                break;
            } else {
                continue;
            }
        }
        if drain.is_some_and(|deadline| now >= deadline) {
            lock(&shared.state).input_closed = true;
            finalizing = true;
            continue;
        }
        let s = lock(&shared.state);
        let _ = shared
            .wake
            .wait_timeout(s, ms(5))
            .unwrap_or_else(|e| e.into_inner());
    }
    let io = finish_io(threads, &shared, tree_state(&mut *process, tree_empty));
    let mut s = lock(&shared.state);
    s.ended = true;
    s.writer_closed = true;
    s.observations.push_back(WorkerObservation::StreamEnd(io));
    shared.wake.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queued_late_frames_cannot_bypass_phase_deadlines() {
        let deadline = Instant::now() + ms(100);
        for (ready, wall, cancel, heartbeat, code) in [
            (Some(deadline), None, None, None, "WORKER_READY_TIMEOUT"),
            (None, Some(deadline), None, None, "WORKER_WALL_TIME_LIMIT"),
            (None, None, Some(deadline), None, "WORKER_CANCEL_LIMIT"),
            (None, None, None, Some(deadline), "WORKER_HEARTBEAT_TIMEOUT"),
        ] {
            assert_eq!(
                packet_expired(deadline - ms(1), ready, wall, cancel, heartbeat),
                None
            );
            assert_eq!(
                packet_expired(deadline, ready, wall, cancel, heartbeat),
                Some(code)
            );
            assert_eq!(
                packet_expired(deadline + ms(1), ready, wall, cancel, heartbeat),
                Some(code)
            );
        }
    }
    struct DelayedWriter {
        shared: Arc<Shared>,
        delayed: bool,
    }
    impl Write for DelayedWriter {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            if !self.delayed {
                self.delayed = true;
                thread::sleep(ms(30));
                lock(&self.shared.state).writer_closed = true;
            }
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn successful_late_write_preserves_deadline_failure() {
        let shared = Arc::new(Shared::new(&WorkerLimits::default()));
        shared.enqueue(vec![0; 8]).unwrap();
        // Queue residence already exceeds the deadline when the first write returns.
        lock(&shared.state).writes.front_mut().unwrap().queued = Instant::now() - ms(1100);
        writer_loop(
            Box::new(DelayedWriter {
                shared: shared.clone(),
                delayed: false,
            }),
            shared.clone(),
        );
        assert_eq!(
            lock(&shared.state).write_error.as_ref().map(|e| e.code),
            Some("WORKER_WRITE_TIMEOUT")
        );
    }
    fn prepared() -> PreparedWorker {
        let codec = RuntimeCodec::new();
        let binding = PayloadBindingKey::from_catalog(&codec, "WorkerPing").unwrap();
        let executor = json!({"executor_id":"test","executor_version":"1","bundle_sha256":"0".repeat(64),"catalog_revision":binding.catalog_revision,"kind":binding.kind,"input_descriptor":binding.descriptor_sha256,"result_descriptor":binding.descriptor_sha256});
        let fence = json!({"namespace":"n","job_id":"j","attempt_id":"a","generation":"1","controller_epoch":"1","launch_id":"l"});
        let mut start = fence.clone();
        start["request_id"] = json!("start");
        start["executor"] = executor;
        start["parameters"] = codec
            .payload("WorkerPing", &json!({"nonce":"parameters"}))
            .unwrap();
        for key in ["sources", "artifacts", "input_tokens"] {
            start[key] = json!([]);
        }
        start["budget"] = json!({"wall_time_ms":"5000","process_memory_bytes":"1","scratch_bytes":"1","output_bytes":"1","output_count":1,"max_processes":1});
        PreparedWorker {
            identity: SessionIdentity {
                session_id: "s".into(),
                hello_request_id: "hello".into(),
                host_nonce: "nonce".into(),
            },
            registration: WorkerRegistration {
                executor: ExecutorBindingT::default(),
                parameters: binding.clone(),
                result: binding,
                capabilities: BTreeSet::new(),
                stages: BTreeSet::new(),
            },
            start,
            fence,
        }
    }
    fn packet(root: &str, sequence: u64) -> Packet {
        Packet {
            wire: vec![],
            root: root.into(),
            sequence,
            reply: String::new(),
            nonce: String::new(),
            validated_at: Instant::now(),
            ready_limits: None,
        }
    }
    fn exited() -> ExitStatus {
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            ExitStatus::from_raw(0)
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            ExitStatus::from_raw(0)
        }
    }
    // Inject exactly between monitor's queue snapshot and process-exit decision.
    struct ExitRace {
        shared: Arc<Shared>,
        poll: usize,
        held_stderr: bool,
        trailing_error: bool,
    }
    impl OwnedProcess for ExitRace {
        fn has_pipes(&self) -> bool {
            true
        }
        fn take_stdin(&mut self) -> Option<ChildStdin> {
            None
        }
        fn take_stdout(&mut self) -> Option<ChildStdout> {
            None
        }
        fn take_stderr(&mut self) -> Option<ChildStderr> {
            None
        }
        fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
            self.poll += 1;
            let mut s = lock(&self.shared.state);
            if self.poll == 1 {
                s.inbound.push_back(packet("WorkerReady", 1));
                return Ok(None);
            }
            if self.held_stderr && self.poll == 2 {
                return Ok(Some(exited()));
            }
            s.inbound.push_back(packet("WorkerCompleted", 2));
            if self.trailing_error {
                s.input_error = Some(error(
                    "WORKER_TRUNCATED_FRAME",
                    "injected trailing read error",
                ));
            }
            s.stdout_done = true;
            s.writer_done = true;
            s.writer_closed = true;
            s.writes.clear();
            s.stderr.complete = !self.held_stderr;
            Ok(Some(exited()))
        }
        fn direct_stop(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn final_queue_is_consumed_when_reader_finishes_during_exit_poll() {
        for trailing_error in [false, true] {
            let limits = WorkerLimits::default();
            let shared = Arc::new(Shared::new(&limits));
            monitor_loop(
                Box::new(ExitRace {
                    shared: shared.clone(),
                    poll: 0,
                    held_stderr: false,
                    trailing_error,
                }),
                vec![],
                shared.clone(),
                prepared(),
                Arc::new(RuntimeCodec::new()),
                limits,
                Instant::now(),
            );
            let s = lock(&shared.state);
            assert!(
                s.observations.iter().any(|e| matches!(
                    e,
                    WorkerObservation::TerminalCandidate {
                        kind: TerminalKind::Completed,
                        ..
                    }
                )),
                "{:?}",
                s.observations
            );
            assert_eq!(s.observations.iter().any(|e|matches!(e,WorkerObservation::ProtocolFailure(error) if error.code=="WORKER_TRUNCATED_FRAME")),trailing_error);
        }
    }
    #[test]
    fn outbound_budget_is_reserved_before_any_extra_enqueue() {
        let mut requests = MAX_REQUESTS - 1;
        reserve_request(&mut requests).unwrap();
        assert_eq!(requests, MAX_REQUESTS);
        assert_eq!(
            reserve_request(&mut requests).unwrap_err().code,
            "WORKER_PROTOCOL_LIMIT"
        );
        assert_eq!(requests, MAX_REQUESTS);
    }
    struct FailedReader;
    impl Read for FailedReader {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("injected stderr failure"))
        }
    }
    #[test]
    fn stderr_read_failure_is_not_reported_as_complete_capture() {
        let shared = Arc::new(Shared::new(&WorkerLimits::default()));
        stderr_loop(Box::new(FailedReader), shared.clone());
        let s = lock(&shared.state);
        assert!(!s.stderr.complete);
        assert_eq!(s.input_error.as_ref().unwrap().code, "WORKER_STDERR_IO");
    }
}
