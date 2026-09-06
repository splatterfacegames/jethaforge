use crate::{Error, Result};
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct FileIdentity {
    volume: u64,
    id: u128,
}
#[derive(Debug)]
pub(super) struct AuthorityGuard {
    pub identity: Vec<FileIdentity>,
    _handles: Vec<File>,
}

pub(super) fn capture_authority(root: &Path) -> Result<AuthorityGuard> {
    let mut handles = directories(root)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
        };
        // SQLite must retain ordinary write access; renaming/replacing this file must not switch authority.
        options
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let database = options.open(root.join("authority.sqlite3"))?;
    let metadata = database.metadata()?;
    if !metadata.is_file() || reparse(&metadata) {
        return Err(Error::CorruptMetadata(
            "artifact authority database is not ordinary".into(),
        ));
    }
    handles.push(database);
    let identity = handles
        .iter()
        .map(file_identity)
        .collect::<Result<Vec<_>>>()?;
    Ok(AuthorityGuard {
        identity,
        _handles: handles,
    })
}

#[cfg(windows)]
fn file_identity(file: &File) -> Result<FileIdentity> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ID_INFO, FileIdInfo, GetFileInformationByHandleEx,
    };
    // SAFETY: owned live handle; initialized correctly-sized output storage for FILE_ID_INFO.
    let info = unsafe {
        let mut info: FILE_ID_INFO = std::mem::zeroed();
        if GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&mut info as *mut FILE_ID_INFO).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        info
    };
    Ok(FileIdentity {
        volume: info.VolumeSerialNumber,
        id: u128::from_le_bytes(info.FileId.Identifier),
    })
}
#[cfg(unix)]
fn file_identity(file: &File) -> Result<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok(FileIdentity {
        volume: metadata.dev(),
        id: u128::from(metadata.ino()),
    })
}
#[cfg(not(any(unix, windows)))]
fn file_identity(_file: &File) -> Result<FileIdentity> {
    Err(Error::InvalidInput(
        "artifact authority identity unsupported on this platform".into(),
    ))
}

pub(super) fn directories(root: &Path) -> Result<Vec<File>> {
    let mut result = Vec::new();
    for path in [
        root.to_path_buf(),
        root.join("blobs"),
        root.join("blobs/artifact"),
    ] {
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
                FILE_SHARE_WRITE,
            };
            options
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY);
        }
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_dir() || reparse(&metadata) {
            return Err(Error::CorruptMetadata(
                "artifact directory is not an ordinary directory".into(),
            ));
        }
        result.push(file);
    }
    Ok(result)
}

pub(super) fn open_read(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        options
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || reparse(&metadata) {
        return Err(Error::CorruptMetadata(
            "artifact blob is not an ordinary file".into(),
        ));
    }
    Ok(file)
}

#[cfg(windows)]
fn reparse(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes()
        & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
        != 0
}
#[cfg(not(windows))]
fn reparse(_metadata: &std::fs::Metadata) -> bool {
    false
}
