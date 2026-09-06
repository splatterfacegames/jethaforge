use crate::{Error, Result};
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
};

fn ordinary_directory(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        use windows_sys::Win32::Storage::FileSystem::*;
        options
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        let file = options.open(path)?;
        let m = file.metadata()?;
        if !m.is_dir() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Error::CorruptMetadata(
                "upload directory is not ordinary".into(),
            ));
        }
        Ok(file)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY);
        Ok(options.open(path)?)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = options;
        Err(Error::InvalidInput(
            "artifact uploads unavailable on this platform".into(),
        ))
    }
}
fn create_directory(path: &Path) -> Result<()> {
    match std::fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.into()),
    }
}
pub(super) fn directory(root: &Path) -> Result<(PathBuf, Vec<File>)> {
    let mut guards = vec![ordinary_directory(root)?];
    let staging = root.join("staging");
    create_directory(&staging)?;
    guards.push(ordinary_directory(&staging)?);
    let uploads = staging.join("uploads");
    create_directory(&uploads)?;
    guards.push(ordinary_directory(&uploads)?);
    Ok((uploads, guards))
}
pub(super) fn create(root: &Path) -> Result<String> {
    let (directory, _guards) = directory(root)?;
    let temporary = tempfile::Builder::new()
        .prefix("stage-")
        .rand_bytes(16)
        .tempfile_in(&directory)?;
    temporary.as_file().sync_all()?;
    let (file, path) = temporary.keep().map_err(|e| Error::Io(e.error))?;
    file.sync_all()?;
    #[cfg(unix)]
    File::open(&directory)?.sync_all()?;
    let token = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::CorruptMetadata("generated staging token invalid".into()))?
        .to_owned();
    super::upload_types::id(&token)?;
    Ok(token)
}
struct UploadLock(File);
impl Drop for UploadLock {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::{Storage::FileSystem::UnlockFileEx, System::IO::OVERLAPPED};
            // SAFETY: zero offset matches the acquired one-byte lock; handle remains owned here.
            unsafe {
                let mut overlap: OVERLAPPED = std::mem::zeroed();
                UnlockFileEx(self.0.as_raw_handle(), 0, 1, 0, &mut overlap);
            }
        }
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            // SAFETY: this object owns the live descriptor and its advisory lock.
            unsafe {
                libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}
pub(super) struct LockedUpload {
    pub file: File,
    _lock: UploadLock,
    _directories: Vec<File>,
}
pub(super) fn lock(root: &Path, token: &str) -> Result<LockedUpload> {
    super::upload_types::id(token)?;
    if !token.starts_with("stage-") {
        return Err(Error::CorruptMetadata("invalid staging token".into()));
    }
    let (directory, guards) = directory(root)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        options
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(directory.join(format!("{token}-lock")))?;
    if !file.metadata()?.is_file() {
        return Err(Error::CorruptMetadata(
            "upload lock is not an ordinary file".into(),
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
        use windows_sys::Win32::{Storage::FileSystem::*, System::IO::OVERLAPPED};
        if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Error::CorruptMetadata(
                "upload lock is a reparse point".into(),
            ));
        }
        // SAFETY: owned synchronous noninherited file, initialized zero-offset OVERLAPPED, one-byte range.
        let ok = unsafe {
            let mut overlap: OVERLAPPED = std::mem::zeroed();
            LockFileEx(
                file.as_raw_handle(),
                LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                0,
                1,
                0,
                &mut overlap,
            )
        };
        if ok == 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(33) {
                return Err(Error::Io(std::io::Error::new(
                    std::io::ErrorKind::WouldBlock,
                    "upload is busy",
                )));
            }
            return Err(e.into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: owned live file descriptor; nonblocking exclusive advisory lock.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    let lock = UploadLock(file);
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options
            .share_mode(0)
            .custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(directory.join(token))?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(Error::CorruptMetadata(
            "upload staging file is not ordinary".into(),
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
        {
            return Err(Error::CorruptMetadata(
                "upload staging reparse point".into(),
            ));
        }
    }
    Ok(LockedUpload {
        file,
        _lock: lock,
        _directories: guards,
    })
}
