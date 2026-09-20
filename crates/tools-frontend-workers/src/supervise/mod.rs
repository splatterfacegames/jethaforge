//! Process-tree containment for worker launch.
//!
//! Windows launch is atomic: the process is created suspended, assigned to a
//! kill-on-close Job Object, and only then resumed. There is no
//! spawn-then-assign gap in which user code could escape containment, and job
//! membership is inherited so the worker's descendants are created inside the
//! same job. Closing the job handle — including host crash, where the kernel
//! closes it — terminates everything inside.
//!
//! Unix launch makes the direct child its own process-group leader before it
//! can exec; [`SupervisedProcess::stop_tree`] signals the whole group and
//! [`SupervisedProcess::tree_empty`] verifies it is gone. Unix containment is
//! best-effort in two honest ways: a descendant that calls `setsid`/`setpgid`
//! leaves the group and is no longer counted or killed, and a host crash
//! leaves survivors — the process group is a transport-level bound, not a
//! crash boundary. `tree_empty` reports *group* emptiness; it does not claim
//! that nothing spawned by the worker survives.
//!
//! The session monitor consumes this through its process boundary: stop
//! requests terminate the entire containment, and `StreamEnd`'s
//! [`crate::TreeState`] records whether teardown was actually verified before
//! captured output is treated as evidence.

use crate::{Result, WorkerError};
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::{ChildStderr, ChildStdin, ChildStdout, ExitStatus};
use std::time::Instant;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;
#[cfg(unix)]
use unix as imp;
#[cfg(windows)]
use windows as imp;

#[cfg(not(any(unix, windows)))]
compile_error!("worker supervision requires unix or windows containment");

fn unavailable(detail: impl Into<String>) -> WorkerError {
    WorkerError::new("WORKER_CONTAINMENT_UNAVAILABLE", detail.into())
}

/// What the session knows about the worker's descendants at stream end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreeState {
    /// Unsupervised launch: descendants cannot be enumerated, killed, or
    /// proven absent. Never evidence of teardown.
    #[default]
    Unknown,
    /// Verified: no contained process remains.
    Empty,
    /// Containment existed but the bounded drain expired before teardown was
    /// verified — a contained process may remain.
    Residual,
}

/// A command to run under containment. stdin/stdout/stderr are always piped —
/// the transport requires all three. Environment and other `Command` options
/// are inherited from the host; containment, not generic launch, is the scope.
#[derive(Clone, Debug)]
pub struct WorkerCommand {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub current_dir: Option<PathBuf>,
    /// (key, value) pairs applied in order; `None` removes the variable.
    pub envs: Vec<(OsString, Option<OsString>)>,
}

impl WorkerCommand {
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            current_dir: None,
            envs: Vec::new(),
        }
    }
    pub fn arg(&mut self, arg: impl Into<OsString>) -> &mut Self {
        self.args.push(arg.into());
        self
    }
    pub fn args(&mut self, args: impl IntoIterator<Item = impl Into<OsString>>) -> &mut Self {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }
    pub fn current_dir(&mut self, dir: impl Into<PathBuf>) -> &mut Self {
        self.current_dir = Some(dir.into());
        self
    }
    pub fn env(&mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> &mut Self {
        self.envs.push((key.into(), Some(value.into())));
        self
    }
    pub fn env_remove(&mut self, key: impl Into<OsString>) -> &mut Self {
        self.envs.push((key.into(), None));
        self
    }
}

fn apply_env(process: &mut std::process::Command, command: &WorkerCommand) {
    for (key, value) in &command.envs {
        match value {
            Some(value) => {
                process.env(key, value);
            }
            None => {
                process.env_remove(key);
            }
        }
    }
}

/// A contained worker process. Dropping it terminates the whole containment
/// on both platforms (kill-on-close job on Windows, group signal + bounded
/// reap on Unix).
pub struct SupervisedProcess {
    inner: imp::Contained,
}

impl SupervisedProcess {
    /// The direct child's OS process id.
    pub fn id(&self) -> u32 {
        self.inner.id()
    }
    /// The instant the process was created; the Ready deadline counts from it.
    pub fn launched_at(&self) -> Instant {
        self.inner.launched_at()
    }
    /// Stable, reuse-resistant process identity bytes for
    /// `Store::record_started` and termination-evidence comparison.
    pub fn identity(&self) -> Vec<u8> {
        self.inner.identity()
    }
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.inner.try_wait()
    }
    /// Terminate everything inside containment — the whole Job Object or the
    /// whole process group — not only the direct child.
    pub fn stop_tree(&mut self) -> io::Result<()> {
        self.inner.stop_tree()
    }
    /// True only when containment reports zero remaining processes.
    ///
    /// Unix: certifies the worker's process group is empty. A descendant that
    /// escaped via `setsid`/`setpgid` is not contained and is not counted —
    /// containment is not claimed for it.
    /// Windows: the Job Object's assigned-process list is empty.
    pub fn tree_empty(&mut self) -> bool {
        self.inner.tree_empty()
    }
    /// Take the worker's stdin pipe (always present — supervision spawns
    /// with all three pipes). Ownership boundary mirrors `Child::stdin`.
    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.inner.take_stdin()
    }
    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.inner.take_stdout()
    }
    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.inner.take_stderr()
    }
}

impl std::fmt::Debug for SupervisedProcess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SupervisedProcess")
            .field("id", &self.id())
            .finish()
    }
}

/// Stateless containment factory. One per host is enough; it owns nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorkerSupervisor;
impl WorkerSupervisor {
    pub fn new() -> Self {
        Self
    }
    /// Launch under fresh containment. Atomic on both platforms: Windows
    /// assigns the job before the first instruction runs; Unix makes the
    /// child its own group leader before exec.
    ///
    /// Errors with `WORKER_CONTAINMENT_UNAVAILABLE` rather than returning an
    /// uncontained child.
    pub fn launch(&self, command: &WorkerCommand) -> Result<SupervisedProcess> {
        imp::launch(command).map(|inner| SupervisedProcess { inner })
    }
}
