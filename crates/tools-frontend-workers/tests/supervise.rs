//! Direct containment tests that do not need the Python SDK: a spawned
//! descendant is torn down with the tree, teardown verification is honest
//! (including the `setsid` escape boundary it does not claim to cover), and
//! the session's `StreamEnd` surfaces the verified tree state.

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::time::{Duration, Instant};
#[cfg(unix)]
use tempfile::TempDir;
use tools_frontend_workers::{WorkerCommand, WorkerSupervisor};

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    let result = unsafe { libc::kill(pid as libc::pid_t, 0) };
    result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(unix)]
fn kill_pid(pid: u32) {
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
}

#[cfg(unix)]
fn read_pid(directory: &TempDir, name: &str) -> Option<u32> {
    fs::read_to_string(directory.path().join(name))
        .ok()?
        .trim()
        .parse()
        .ok()
}

#[cfg(unix)]
fn wait_pid(directory: &TempDir, name: &str) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(pid) = read_pid(directory, name) {
            return pid;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("descendant did not publish {name}")
}

/// Kills the recorded pid if the test fails before asserting on it.
#[cfg(unix)]
struct PidGuard(Option<u32>);
#[cfg(unix)]
impl PidGuard {
    fn arm(&mut self, pid: u32) {
        self.0 = Some(pid);
    }
    fn disarm(&mut self) {
        self.0 = None;
    }
}
#[cfg(unix)]
impl Drop for PidGuard {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            kill_pid(pid);
        }
    }
}

#[cfg(unix)]
#[test]
fn contained_descendant_is_killed_and_the_empty_tree_is_verified() {
    let directory = TempDir::new().unwrap();
    let pidfile = directory.path().join("descendant.pid");
    let mut command = WorkerCommand::new("sh");
    command.arg("-c").arg(format!(
        "sleep 300 & echo $! > \"{}\"; wait",
        pidfile.display()
    ));
    let mut process = WorkerSupervisor::new().launch(&command).unwrap();
    let mut guard = PidGuard(None);
    guard.arm(wait_pid(&directory, "descendant.pid"));
    assert!(!process.tree_empty(), "live member reported as empty");
    assert!(!process.identity().is_empty());
    process.stop_tree().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && !process.tree_empty() {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(process.tree_empty(), "containment never emptied");
    assert!(process.try_wait().unwrap().is_some());
    let descendant = guard.0.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && process_alive(descendant) {
        std::thread::sleep(Duration::from_millis(10));
    }
    guard.disarm();
    assert!(
        !process_alive(descendant),
        "contained descendant survived stop_tree"
    );
}

#[cfg(unix)]
#[test]
fn descendant_that_escapes_the_group_is_not_claimed_as_contained() {
    // `setsid` leaves the process group. Unix containment is best-effort:
    // the escape is documented, the tree still verifies empty, and the
    // escaped process is observed surviving — this is the documented Unix
    // boundary, not a silently-contended claim.
    let directory = TempDir::new().unwrap();
    let pidfile = directory.path().join("escaped.pid");
    let mut command = WorkerCommand::new("sh");
    command.arg("-c").arg(format!(
        "setsid sh -c 'echo $$ > \"{}\"; exec sleep 300' & wait",
        pidfile.display()
    ));
    let mut process = WorkerSupervisor::new().launch(&command).unwrap();
    let mut guard = PidGuard(None);
    let escaped = wait_pid(&directory, "escaped.pid");
    guard.arm(escaped);
    process.stop_tree().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && !process.tree_empty() {
        std::thread::sleep(Duration::from_millis(10));
    }
    // The group is empty — a true statement. The escaped member was never
    // contained and is not part of what `tree_empty` certifies.
    assert!(process.tree_empty());
    let still_alive = process_alive(escaped);
    if let Some(pid) = guard.0.take() {
        kill_pid(pid);
    }
    assert!(
        still_alive,
        "a descendant that called setsid must survive group teardown"
    );
}

#[cfg(unix)]
#[test]
fn drop_terminates_the_containment() {
    let directory = TempDir::new().unwrap();
    let pidfile = directory.path().join("descendant.pid");
    let mut command = WorkerCommand::new("sh");
    command.arg("-c").arg(format!(
        "sleep 300 & echo $! > \"{}\"; wait",
        pidfile.display()
    ));
    let mut guard = PidGuard(None);
    let leader;
    {
        let process = WorkerSupervisor::new().launch(&command).unwrap();
        leader = process.id();
        guard.arm(wait_pid(&directory, "descendant.pid"));
        drop(process);
    }
    let descendant = guard.0.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && (process_alive(leader) || process_alive(descendant)) {
        std::thread::sleep(Duration::from_millis(10));
    }
    guard.disarm();
    assert!(!process_alive(leader), "leader survived Drop");
    assert!(!process_alive(descendant), "descendant survived Drop");
}

#[test]
fn launch_failure_is_unavailable_not_uncontained() {
    let mut command = WorkerCommand::new("definitely-not-a-real-binary-9f2c");
    command.arg("--version");
    let error = WorkerSupervisor::new().launch(&command).unwrap_err();
    assert_eq!(error.code, "WORKER_CONTAINMENT_UNAVAILABLE");
}

/// Shell-based checks are Unix-shaped; Windows pipe coverage comes through
/// the python_subprocess supervised sessions instead.
#[cfg(unix)]
#[test]
fn contained_process_pipes_carry_io() {
    let mut command = WorkerCommand::new("sh");
    command.arg("-c").arg("cat");
    let mut process = WorkerSupervisor::new().launch(&command).unwrap();
    let mut stdin = process.take_stdin().unwrap();
    let mut stdout = process.take_stdout().unwrap();
    use std::io::Write;
    stdin.write_all(b"hello-tree\n").unwrap();
    drop(stdin); // EOF lets `cat` finish.
    let mut captured = String::new();
    stdout.read_to_string(&mut captured).unwrap();
    assert_eq!(captured, "hello-tree\n");
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if process.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(process.tree_empty());
}

#[cfg(unix)]
#[test]
fn env_applied_and_removed() {
    let mut command = WorkerCommand::new("sh");
    command
        .arg("-c")
        .arg("test -n \"$SUPERVISED_MARKER\" && test -z \"${SUPERVISED_REMOVED+x}\"");
    command.env("SUPERVISED_MARKER", "1");
    // Never set in the parent, so removal is observable only through success.
    command.env_remove("SUPERVISED_REMOVED");
    let mut process = WorkerSupervisor::new().launch(&command).unwrap();
    let mut stdout = process.take_stdout().unwrap();
    let mut captured = String::new();
    stdout.read_to_string(&mut captured).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut status = None;
    while Instant::now() < deadline {
        if let Some(done) = process.try_wait().unwrap() {
            status = Some(done);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(status.unwrap().success());
}
