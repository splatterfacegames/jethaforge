use super::{
    ArtifactIo, PublishedBlob, platform,
    types::{IO_BYTES, MAX_CHUNK},
};
use crate::{BlobRef, Error, Result};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, SeekFrom, Write};

fn validate_hash(hash: &str) -> Result<()> {
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::InvalidInput(
            "digest must be lowercase SHA-256 hex".into(),
        ));
    }
    Ok(())
}
fn read_retry<R: Read + ?Sized>(reader: &mut R, buffer: &mut [u8]) -> io::Result<usize> {
    loop {
        match reader.read(buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => return result,
        }
    }
}
fn hash_text(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

impl ArtifactIo {
    pub(super) fn capture(root: &std::path::Path) -> Result<Self> {
        Ok(Self {
            root: root.to_path_buf(),
            authority: std::sync::Arc::new(platform::capture_authority(root)?),
        })
    }
    fn check_authority(&self) -> Result<()> {
        let current = platform::capture_authority(&self.root)?;
        if current.identity != self.authority.identity {
            return Err(Error::CorruptMetadata(
                "detached artifact authority identity changed".into(),
            ));
        }
        Ok(())
    }
    /// Hashes and publishes with bounded buffers. No metadata authority is created.
    pub fn publish_verified_stream<R: Read + ?Sized>(
        &self,
        reader: &mut R,
        maximum_bytes: u64,
        expected: Option<&BlobRef>,
    ) -> Result<PublishedBlob> {
        if let Some(expected) = expected {
            validate_hash(&expected.sha256)?;
            if expected.byte_count > maximum_bytes {
                return Err(Error::InvalidInput(
                    "expected artifact exceeds admitted maximum".into(),
                ));
            }
        }
        self.check_authority()?;
        let _directories = platform::directories(&self.root)?;
        let directory = self.root.join("blobs/artifact");
        let mut temporary = tempfile::NamedTempFile::new_in(&directory)?;
        let mut buffer = [0u8; IO_BYTES];
        let mut count = 0u64;
        let mut hash = Sha256::new();
        loop {
            let remaining = maximum_bytes - count;
            let capacity = remaining.min(IO_BYTES as u64) as usize;
            if capacity == 0 {
                if read_retry(reader, &mut buffer[..1])? != 0 {
                    return Err(Error::InvalidInput(
                        "artifact exceeds admitted maximum".into(),
                    ));
                }
                break;
            }
            let n = read_retry(reader, &mut buffer[..capacity])?;
            if n == 0 {
                break;
            }
            count = count
                .checked_add(n as u64)
                .ok_or_else(|| Error::InvalidInput("artifact byte count overflow".into()))?;
            hash.update(&buffer[..n]);
            temporary.write_all(&buffer[..n])?;
        }
        let reference = BlobRef {
            sha256: hash_text(hash),
            byte_count: count,
        };
        if expected.is_some_and(|value| value != &reference) {
            return Err(Error::InvalidInput(
                "artifact does not match expected hash and byte count".into(),
            ));
        }
        temporary.as_file().sync_all()?;
        let target = directory.join(&reference.sha256);
        if target.try_exists()? {
            return self.open_verified_blob(&reference);
        }
        match crate::persist_immutable(temporary, &target) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::Io(e)),
        }
        #[cfg(unix)]
        std::fs::File::open(&directory)?.sync_all()?;
        self.open_verified_blob(&reference)
    }

    pub fn open_verified_blob(&self, reference: &BlobRef) -> Result<PublishedBlob> {
        self.open_verified(&reference.sha256, Some(reference.byte_count))
    }
    pub(crate) fn open_verified(
        &self,
        digest: &str,
        expected_size: Option<u64>,
    ) -> Result<PublishedBlob> {
        validate_hash(digest)?;
        self.check_authority()?;
        let directories = platform::directories(&self.root)?;
        let mut file = platform::open_read(&self.root.join("blobs/artifact").join(digest))
            .map_err(|error| match error {
                Error::Io(e) if e.kind() == io::ErrorKind::NotFound => {
                    Error::MissingBlob(digest.into())
                }
                other => other,
            })?;
        let length = file.metadata()?.len();
        if expected_size.is_some_and(|size| size != length) {
            return Err(Error::CorruptBlob(digest.into()));
        }
        let mut hash = Sha256::new();
        let mut buffer = [0u8; IO_BYTES];
        let mut count = 0u64;
        loop {
            let capacity = (length - count).min(IO_BYTES as u64) as usize;
            if capacity == 0 {
                if read_retry(&mut file, &mut buffer[..1])? != 0 {
                    return Err(Error::CorruptBlob(digest.into()));
                }
                break;
            }
            let n = read_retry(&mut file, &mut buffer[..capacity])?;
            if n == 0 {
                return Err(Error::CorruptBlob(digest.into()));
            }
            hash.update(&buffer[..n]);
            count += n as u64;
        }
        if hash_text(hash) != digest {
            return Err(Error::CorruptBlob(digest.into()));
        }
        file.seek(SeekFrom::Start(0))?;
        Ok(PublishedBlob {
            root: self.root.clone(),
            reference: BlobRef {
                sha256: digest.into(),
                byte_count: length,
            },
            file,
            _directories: directories,
            authority: self.authority.clone(),
        })
    }
}

impl PublishedBlob {
    /// Copies only from the same verified handle; arbitrary callers still need a namespaced read grant.
    pub fn copy_range<W: Write + ?Sized>(
        &mut self,
        offset: u64,
        count: u32,
        writer: &mut W,
    ) -> Result<u32> {
        let end = offset
            .checked_add(u64::from(count))
            .ok_or_else(|| Error::InvalidInput("artifact range overflow".into()))?;
        if count > MAX_CHUNK
            || offset > self.reference.byte_count
            || end > self.reference.byte_count
        {
            return Err(Error::InvalidInput("artifact range exceeds bounds".into()));
        }
        self.file.seek(SeekFrom::Start(offset))?;
        let mut remaining = count as usize;
        let mut buffer = [0u8; IO_BYTES];
        while remaining != 0 {
            let capacity = remaining.min(IO_BYTES);
            let n = read_retry(&mut self.file, &mut buffer[..capacity])?;
            if n == 0 {
                return Err(Error::CorruptBlob(self.reference.sha256.clone()));
            }
            writer.write_all(&buffer[..n])?;
            remaining -= n;
        }
        Ok(count)
    }
    pub(crate) fn read_all(&mut self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.file.seek(SeekFrom::Start(0))?;
        self.file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}
