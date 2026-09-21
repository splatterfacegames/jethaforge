//! Unix containment: the child is its own process-group leader before exec,
//! so `killpg` reaches every member that stays grouped. Not crash-persistent
//! and escapable via `setsid` — both limits are documented in the parent
//! module and never reported as containment.

use super::{WorkerCommand, unavailable};
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, ChildStdout, ChildStderr, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub(super) struct Contained {
    child: Child,
    /// The child's own pid pinned as a process-group id. Safe to signal while
    /// the leader is un-reaped: a zombie leader still owns the number, so it
    /// cannot be recycled into a foreign group.
    pgid: libc::pid_t,
    launched: Instant,
    verified_empty: bool,
}

pub(super) fn launch(command: &WorkerCommand) -> crate::Result<Contained> {
    let mut process = Command::new(&command.program);
    process
        .args(&command.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    if let Some(dir) = &command.current_dir {
        process.current_dir(dir);
    }
    super::apply_env(&mut process, command);
    let child = process
        .spawn()
        .map_err(|error| unavailable(error.to_string()))?;
    Ok(Contained {
        pgid: child.id() as libc::pid_t,
        child,
        launched: Instant::now(),
        verified_empty: false,
    })
}

impl Contained {
    pub(super) fn id(&self) -> u32 {
        self.child.id()
    }
    pub(super) fn launched_at(&self) -> Instant {
        self.launched
    }
    /// `pid` + `/proc` start-time pins identity against pid reuse. Without
    /// `/proc` (e.g. macOS) the identity degrades to the raw pid — a known,
    /// documented weakness rather than a fabricated stronger guarantee.
    pub(super) fn identity(&self) -> Vec<u8> {
        let pid = self.child.id();
        if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            // Field 22 (1-based) is starttime; index 19 of the tokens after
            // the "(comm)" field, whose ')' can legally contain spaces.
            if let Some((_, rest)) = stat.rsplit_once(") ") {
                if let Some(start) = rest.split_whitespace().nth(19) {
                    return format!("unix:{pid}:{start}").into_bytes();
                }
            }
        }
        format!("unix:{pid}").into_bytes()
    }
    pub(super) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }
    /// Signal-0 probe: 0 = members remain, EPERM = members remain (foreign,
    /// unexpected for our own group), ESRCH = the group is gone — verified.
    fn group_alive(&self) -> bool {
        if unsafe { libc::killpg(self.pgid, 0) } == 0 {
            return true;
        }
        io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
    pub(super) fn tree_empty(&mut self) -> bool {
        if !self.verified_empty {
            // Reap the leader first: a zombie still counts as a group member,
            // so probing before reaping would report live members forever.
            let _ = self.child.try_wait();
            if !self.group_alive() {
                // Once empty, latch: the freed pgid could later collide with
                // an unrelated group and must not re-arm the probe.
                self.verified_empty = true;
            }
        }
        self.verified_empty
    }
    pub(super) fn stop_tree(&mut self) -> io::Result<()> {
        let group = unsafe { libc::killpg(self.pgid, libc::SIGKILL) };
        let group_error = io::Error::last_os_error();
        // The leader itself could have moved groups; it is never skipped.
        let direct = self.child.kill();
        if group == 0 || group_error.raw_os_error() == Some(libc::ESRCH) {
            return match direct {
                Err(e) if e.raw_os_error() == Some(libc::ESRCH) => Ok(()),
                other => other,
            };
        }
        Err(group_error)
    }
    pub(super) fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin.take()
    }
    pub(super) fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }
    pub(super) fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }
}

impl Drop for Contained {
    fn drop(&mut self) {
        let _ = self.stop_tree();
        // Bound the reap — a process that survives SIGKILL (uninterruptible
        // state) is abandoned, never waited on forever.
        for _ in 0..50 {
            match self.child.try_wait() {
                Ok(Some(_)) | Err(_) => return,
                Ok(None) => thread::sleep(Duration::from_millis(2)),
            }
        }
    }
}
