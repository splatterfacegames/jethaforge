//! Windows containment: create suspended → assign to a kill-on-close Job
//! Object → resume. The child cannot run a single instruction before it is
//! contained, so no descendant can be spawned outside the job. Job membership
//! is inherited and KILL_ON_JOB_CLOSE makes teardown follow the handle —
//! including host crash, where the kernel closes it.
//!
//! std::process::Command still performs the actual CreateProcessW, so pipe
//! wiring and command-line quoting stay with the stdlib; only the suspend,
//! job assignment and thread resume are done here.

use super::{WorkerCommand, unavailable};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, ChildStdout, ChildStderr, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_PROCESS_ID_LIST,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, GetProcessTimes, OpenProcess, OpenThread, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, ResumeThread,
    THREAD_SUSPEND_RESUME,
};

const TERMINATE_CODE: u32 = 9;

/// Owns the direct child, its opened process handle (identity + stop
/// fallback) and the kill-on-close Job Object containing the whole tree.
pub(super) struct Contained {
    child: Child,
    job: OwnedHandle,
    process: OwnedHandle,
    launched: Instant,
    verified_empty: bool,
}

fn resume_threads(pid: u32) -> io::Result<()> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let result = (|| -> io::Result<()> {
            let mut entry: THREADENTRY32 = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
            if Thread32First(snapshot, &mut entry) == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut resumed = false;
            loop {
                if entry.th32OwnerProcessID == pid {
                    let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    if thread.is_null() {
                        return Err(io::Error::last_os_error());
                    }
                    // ResumeThread returns the previous suspend count or
                    // (DWORD)-1 on failure.
                    if ResumeThread(thread) == u32::MAX {
                        CloseHandle(thread);
                        return Err(io::Error::last_os_error());
                    }
                    CloseHandle(thread);
                    resumed = true;
                }
                if Thread32Next(snapshot, &mut entry) == 0 {
                    break;
                }
            }
            if resumed {
                Ok(())
            } else {
                Err(io::Error::other(
                    "no thread of the suspended worker was found",
                ))
            }
        })();
        CloseHandle(snapshot);
        result
    }
}

pub(super) fn launch(command: &WorkerCommand) -> crate::Result<Contained> {
    unsafe {
        // The job exists before the process does; a suspended child cannot
        // have run any user code when it is assigned.
        let raw_job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw_job.is_null() {
            return Err(unavailable(io::Error::last_os_error().to_string()));
        }
        let job = OwnedHandle::from_raw_handle(raw_job);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job.as_raw_handle() as HANDLE,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            return Err(unavailable(io::Error::last_os_error().to_string()));
        }
        let mut builder = Command::new(&command.program);
        builder
            .args(&command.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_SUSPENDED);
        if let Some(dir) = &command.current_dir {
            builder.current_dir(dir);
        }
        super::apply_env(&mut builder, command);
        let mut child = builder
            .spawn()
            .map_err(|error| unavailable(error.to_string()))?;
        let launched = Instant::now();
        // Every failure after the suspended spawn kills and reaps the child:
        // the caller is never handed an uncontained or leaked process.
        let outcome = (|| -> crate::Result<OwnedHandle> {
            let raw = OpenProcess(
                PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION
                    | PROCESS_SYNCHRONIZE,
                0,
                child.id(),
            );
            if raw.is_null() {
                return Err(unavailable(io::Error::last_os_error().to_string()));
            }
            let process = OwnedHandle::from_raw_handle(raw);
            if AssignProcessToJobObject(
                job.as_raw_handle() as HANDLE,
                process.as_raw_handle() as HANDLE,
            ) == 0
            {
                // Commonly ERROR_ACCESS_DENIED when the host itself runs
                // inside a non-breakaway job — refuse, never degrade.
                return Err(unavailable(io::Error::last_os_error().to_string()));
            }
            resume_threads(child.id()).map_err(|error| unavailable(error.to_string()))?;
            Ok(process)
        })();
        match outcome {
            Ok(process) => Ok(Contained {
                child,
                job,
                process,
                launched,
                verified_empty: false,
            }),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(error)
            }
        }
    }
}

impl Contained {
    pub(super) fn id(&self) -> u32 {
        self.child.id()
    }
    pub(super) fn launched_at(&self) -> Instant {
        self.launched
    }
    /// `pid` + creation timestamp pins identity against pid reuse; without a
    /// queryable creation time it degrades to the raw pid, never fabricated.
    pub(super) fn identity(&self) -> Vec<u8> {
        let pid = self.child.id();
        let mut creation: FILETIME = unsafe { std::mem::zeroed() };
        let mut exit: FILETIME = unsafe { std::mem::zeroed() };
        let mut kernel: FILETIME = unsafe { std::mem::zeroed() };
        let mut user: FILETIME = unsafe { std::mem::zeroed() };
        if unsafe {
            GetProcessTimes(
                self.process.as_raw_handle() as HANDLE,
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        } != 0
        {
            let stamp = ((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64;
            return format!("win:{pid}:{stamp}").into_bytes();
        }
        format!("win:{pid}").into_bytes()
    }
    pub(super) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }
    pub(super) fn tree_empty(&mut self) -> bool {
        if self.verified_empty {
            return true;
        }
        // NumberOfAssignedProcesses is authoritative even when the returned
        // id list is truncated by the caller's buffer. A usize buffer keeps
        // the reinterpreted header correctly aligned.
        let mut buffer = [0usize;
            std::mem::size_of::<JOBOBJECT_BASIC_PROCESS_ID_LIST>()
                / std::mem::size_of::<usize>()
                + 64];
        let mut returned = 0u32;
        let ok = unsafe {
            QueryInformationJobObject(
                self.job.as_raw_handle() as HANDLE,
                JobObjectBasicProcessIdList,
                buffer.as_mut_ptr().cast(),
                std::mem::size_of_val(&buffer) as u32,
                &mut returned,
            )
        };
        if ok != 0 {
            let list = unsafe { &*buffer.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() };
            if list.NumberOfAssignedProcesses == 0 {
                self.verified_empty = true;
            }
        }
        self.verified_empty
    }
    /// TerminateJobObject kills every member — descendants included. The
    /// direct-child kill is a fallback when the job call itself fails.
    pub(super) fn stop_tree(&mut self) -> io::Result<()> {
        if unsafe { TerminateJobObject(self.job.as_raw_handle() as HANDLE, TERMINATE_CODE) } == 0 {
            let error = io::Error::last_os_error();
            return self.child.kill().and(Err(error));
        }
        let _ = self.child.kill();
        Ok(())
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
        // The job's kill-on-close already guarantees teardown; bound the
        // leader reap rather than wait on a surviving member forever.
        for _ in 0..50 {
            match self.child.try_wait() {
                Ok(Some(_)) | Err(_) => return,
                Ok(None) => thread::sleep(Duration::from_millis(2)),
            }
        }
    }
}
