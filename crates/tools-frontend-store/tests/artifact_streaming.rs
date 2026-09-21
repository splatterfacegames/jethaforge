use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex, mpsc};
use tools_frontend_store::*;

struct PatternReader {
    remaining: u64,
    position: u64,
    largest: usize,
}
impl Read for PatternReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        assert!(out.len() <= 65536, "full-file allocation requested");
        self.largest = self.largest.max(out.len());
        let n = out.len().min(self.remaining as usize);
        for (i, b) in out[..n].iter_mut().enumerate() {
            *b = ((self.position + i as u64) % 251) as u8;
        }
        self.position += n as u64;
        self.remaining -= n as u64;
        Ok(n)
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

#[test]
fn streams_256_mib_with_64_kib_buffers_and_reopens_exact_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let total = 256 * 1024 * 1024;
    let mut reader = PatternReader {
        remaining: total,
        position: 0,
        largest: 0,
    };
    let published = store
        .artifact_io()
        .unwrap()
        .publish_verified_stream(&mut reader, total, None)
        .unwrap();
    assert_eq!(reader.largest, 65536);
    assert_eq!(published.blob().byte_count, total);
    let reference = published.blob().clone();
    drop(published);
    drop(store);
    let store = Store::open(dir.path()).unwrap();
    let mut reopened = store
        .artifact_io()
        .unwrap()
        .open_verified_blob(&reference)
        .unwrap();
    let mut digest = Sha256::new();
    let mut expected = Sha256::new();
    let mut offset = 0;
    while offset < total {
        let mut bytes = Vec::new();
        reopened.copy_range(offset, 65536, &mut bytes).unwrap();
        digest.update(&bytes);
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = ((offset + i as u64) % 251) as u8;
        }
        expected.update(bytes);
        offset += 65536;
    }
    assert_eq!(hex(&digest.finalize()), reference.sha256);
    assert_eq!(hex(&expected.finalize()), reference.sha256);
}

#[test]
fn empty_exact_cap_expected_identity_and_range_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let io = store.artifact_io().unwrap();
    let mut empty = io.publish_verified_stream(&mut &b""[..], 0, None).unwrap();
    assert_eq!(empty.blob().sha256, hash(b""));
    assert_eq!(empty.copy_range(0, 0, &mut Vec::new()).unwrap(), 0);
    assert!(io.publish_verified_stream(&mut &b"x"[..], 0, None).is_err());
    let expected = BlobRef {
        sha256: hash(b"abcdef"),
        byte_count: 6,
    };
    let mut blob = io
        .publish_verified_stream(&mut &b"abcdef"[..], 6, Some(&expected))
        .unwrap();
    let mut part = Vec::new();
    assert_eq!(blob.copy_range(2, 3, &mut part).unwrap(), 3);
    assert_eq!(part, b"cde");
    for (offset, count) in [(u64::MAX, 1), (5, 2), (0, 4 * 1024 * 1024 + 1)] {
        assert!(blob.copy_range(offset, count, &mut Vec::new()).is_err());
    }
    assert!(
        io.publish_verified_stream(&mut &b"abcdefg"[..], 6, None)
            .is_err()
    );
    assert!(
        io.publish_verified_stream(&mut &b"abcde"[..], 6, Some(&expected))
            .is_err()
    );
    assert!(
        io.publish_verified_stream(&mut &b"abcdeg"[..], 6, Some(&expected))
            .is_err()
    );
    assert!(
        io.open_verified_blob(&BlobRef {
            sha256: "../bad".into(),
            byte_count: 0
        })
        .is_err()
    );
}

#[test]
fn missing_corrupt_existing_blob_and_source_io_failure_are_not_published() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let io = store.artifact_io().unwrap();
    let reference = BlobRef {
        sha256: hash(b"original"),
        byte_count: 8,
    };
    assert!(matches!(
        io.open_verified_blob(&reference),
        Err(Error::MissingBlob(_))
    ));
    let blob = io
        .publish_verified_stream(&mut &b"original"[..], 8, None)
        .unwrap();
    drop(blob);
    std::fs::write(
        dir.path().join("blobs/artifact").join(&reference.sha256),
        b"modified",
    )
    .unwrap();
    assert!(matches!(
        io.open_verified_blob(&reference),
        Err(Error::CorruptBlob(_))
    ));
    assert!(matches!(
        io.publish_verified_stream(&mut &b"original"[..], 8, None),
        Err(Error::CorruptBlob(_))
    ));
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("broken reader"))
        }
    }
    assert!(matches!(
        io.publish_verified_stream(&mut Broken, 10, None),
        Err(Error::Io(_))
    ));
}

#[test]
fn interrupted_short_reads_and_short_or_failed_writes() {
    let dir = tempfile::tempdir().unwrap();
    let io = Store::open(dir.path()).unwrap().artifact_io().unwrap();
    struct Fragment {
        calls: usize,
    }
    impl Read for Fragment {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            self.calls += 1;
            if self.calls == 1 {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.calls > 7 {
                return Ok(0);
            }
            out[0] = b'x';
            Ok(1)
        }
    }
    let mut blob = io
        .publish_verified_stream(&mut Fragment { calls: 0 }, 6, None)
        .unwrap();
    assert_eq!(blob.blob().sha256, hash(b"xxxxxx"));
    struct Short(Vec<u8>);
    impl Write for Short {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.push(b[0]);
            Ok(1)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut short = Short(vec![]);
    blob.copy_range(0, 6, &mut short).unwrap();
    assert_eq!(short.0, b"xxxxxx");
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken writer"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    assert!(blob.copy_range(0, 6, &mut Broken).is_err());
}

#[test]
fn detached_slow_publication_holds_neither_authority_mutex_nor_write_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Mutex::new(Store::open(dir.path()).unwrap()));
    let io = store.lock().unwrap().artifact_io().unwrap();
    let (started, ready) = mpsc::channel();
    let (finish, done) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        struct Slow {
            started: mpsc::Sender<()>,
            done: mpsc::Receiver<()>,
            read: bool,
        }
        impl Read for Slow {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                if self.read {
                    return Ok(0);
                }
                self.read = true;
                self.started.send(()).unwrap();
                self.done
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap();
                b[0] = 1;
                Ok(1)
            }
        }
        io.publish_verified_stream(
            &mut Slow {
                started,
                done,
                read: false,
            },
            1,
            None,
        )
        .unwrap()
    });
    ready
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    let submission = Submission {
        namespace: "n".into(),
        actor: "a".into(),
        resource: "r".into(),
        operation_id: "op".into(),
        binding: Binding {
            catalog_revision: "c".into(),
            kind: "k".into(),
            descriptor: "d".into(),
        },
        semantic_identity: vec![1],
        expected_revision: None,
        decision: Decision::Commit {
            snapshot: vec![1],
            result: vec![2],
        },
    };
    store.lock().unwrap().submit(&submission).unwrap();
    let mut second = Store::open(dir.path()).unwrap();
    assert_eq!(
        second.submit(&submission).unwrap().status,
        ReceiptStatus::Succeeded
    );
    finish.send(()).unwrap();
    thread.join().unwrap();
}

#[cfg(windows)]
#[test]
fn verified_handle_denies_writes_and_rename_until_guard_drops() {
    let dir = tempfile::tempdir().unwrap();
    let io = Store::open(dir.path()).unwrap().artifact_io().unwrap();
    let mut blob = io
        .publish_verified_stream(&mut &b"abc"[..], 3, None)
        .unwrap();
    let path = dir.path().join("blobs/artifact").join(&blob.blob().sha256);
    assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
    assert!(std::fs::rename(&path, path.with_extension("moved")).is_err());
    let mut bytes = vec![];
    blob.copy_range(0, 3, &mut bytes).unwrap();
    assert_eq!(bytes, b"abc");
    drop(blob);
    assert!(std::fs::OpenOptions::new().write(true).open(&path).is_ok());
}

#[test]
fn publication_process_entry() {
    let Some(root) = std::env::var_os("ARTIFACT_PUBLICATION_TEST_ROOT") else {
        return;
    };
    let store = Store::open(root).unwrap();
    let data = vec![73u8; 1024 * 1024];
    let blob = store
        .artifact_io()
        .unwrap()
        .publish_verified_stream(&mut &data[..], data.len() as u64, None)
        .unwrap();
    assert_eq!(blob.blob().sha256, hash(&data));
}

#[test]
fn separate_processes_publish_the_same_blob_without_replacing_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let children = (0..2)
        .map(|_| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "publication_process_entry", "--nocapture"])
                .env("ARTIFACT_PUBLICATION_TEST_ROOT", dir.path())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect::<Vec<_>>();
    for child in children {
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let reference = BlobRef {
        sha256: hash(&vec![73; 1024 * 1024]),
        byte_count: 1024 * 1024,
    };
    let blob = store
        .artifact_io()
        .unwrap()
        .open_verified_blob(&reference)
        .unwrap();
    assert!(store.artifact_io().unwrap().owns_publication(&blob));
    let other = tempfile::tempdir().unwrap();
    assert!(
        !Store::open(other.path())
            .unwrap()
            .artifact_io()
            .unwrap()
            .owns_publication(&blob)
    );
}

#[test]
fn detached_capability_never_follows_a_replacement_authority_root() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("authority");
    let store = Store::open(&root).unwrap();
    let io = store.artifact_io().unwrap();
    drop(store);
    match std::fs::rename(&root, parent.path().join("retired")) {
        Ok(()) => {
            let _replacement = Store::open(&root).unwrap();
            assert!(
                io.publish_verified_stream(&mut &b"old authority"[..], 13, None)
                    .is_err(),
                "old capability followed replacement root"
            );
        }
        Err(_) => {
            let blob = io
                .publish_verified_stream(&mut &b"old authority"[..], 13, None)
                .unwrap();
            assert_eq!(blob.blob().byte_count, 13);
        }
    }
}

#[test]
fn detached_capability_protects_the_database_identity_inside_its_root() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("authority");
    let store = Store::open(&root).unwrap();
    let io = store.artifact_io().unwrap();
    drop(store);
    match std::fs::rename(root.join("authority.sqlite3"), root.join("retired.sqlite3")) {
        Ok(()) => {
            let _replacement = Store::open(&root).unwrap();
            assert!(
                io.publish_verified_stream(&mut &b"old authority"[..], 13, None)
                    .is_err(),
                "old capability followed replacement database"
            );
        }
        Err(_) => {
            let mut same = Store::open(&root).unwrap();
            assert!(same.events_after(0, 1).unwrap().is_empty());
            let blob = io
                .publish_verified_stream(&mut &b"old authority"[..], 13, None)
                .unwrap();
            assert!(same.artifact_io().unwrap().owns_publication(&blob));
            let _ = &mut same;
        }
    }
}
