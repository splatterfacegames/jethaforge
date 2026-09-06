use std::io::{self, Cursor, Read, Write};

use tools_frontend_workers::{WorkerLimits, read_frame, write_frame};

const MAXIMUM: u32 = 1_048_576;

struct FragmentedReader {
    bytes: Cursor<Vec<u8>>,
    interrupt: bool,
}

impl Read for FragmentedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.interrupt = !self.interrupt;
        if self.interrupt {
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.bytes.read(&mut buffer[..1])
    }
}

#[test]
fn fragmented_interrupted_reads_preserve_consecutive_frame_boundaries() {
    let mut reader = FragmentedReader {
        bytes: Cursor::new(b"\x08\0\0\0abcdefgh\x0c\0\0\0abcdefghijkl".to_vec()),
        interrupt: false,
    };
    assert_eq!(
        read_frame(&mut reader, MAXIMUM).unwrap(),
        Some(b"abcdefgh".to_vec())
    );
    assert_eq!(
        read_frame(&mut reader, MAXIMUM).unwrap(),
        Some(b"abcdefghijkl".to_vec())
    );
    assert_eq!(read_frame(&mut reader, MAXIMUM).unwrap(), None);
}

#[test]
fn clean_eof_is_distinct_from_every_truncated_prefix_or_body() {
    assert_eq!(read_frame(&mut Cursor::new([]), MAXIMUM).unwrap(), None);
    let wire = b"\x08\0\0\0abcdefgh";
    for length in 1..wire.len() {
        let error = read_frame(&mut Cursor::new(&wire[..length]), MAXIMUM).unwrap_err();
        assert_eq!(error.code, "WORKER_TRUNCATED_FRAME", "length={length}");
    }
}

struct PrefixOnly {
    prefix: [u8; 4],
    consumed: bool,
}

impl Read for PrefixOnly {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        assert!(!self.consumed, "invalid size reached a body read");
        assert_eq!(
            buffer.len(),
            4,
            "the prefix must be bounded before the body"
        );
        self.consumed = true;
        buffer.copy_from_slice(&self.prefix);
        Ok(4)
    }
}

#[test]
fn invalid_lengths_are_rejected_before_requesting_body_bytes() {
    for (length, maximum) in [
        (0, MAXIMUM),
        (1, MAXIMUM),
        (7, MAXIMUM),
        (MAXIMUM + 1, MAXIMUM),
        (u32::MAX, MAXIMUM),
        (9, 8),
    ] {
        let mut reader = PrefixOnly {
            prefix: length.to_le_bytes(),
            consumed: false,
        };
        assert_eq!(
            read_frame(&mut reader, maximum).unwrap_err().code,
            "WORKER_FRAME_SIZE"
        );
        assert!(reader.consumed);
    }
}

#[test]
fn exact_hard_maximum_frame_is_accepted() {
    let mut wire = MAXIMUM.to_le_bytes().to_vec();
    wire.resize(4 + MAXIMUM as usize, 0x5a);
    let body = read_frame(&mut Cursor::new(wire), MAXIMUM)
        .unwrap()
        .unwrap();
    assert_eq!(body.len(), MAXIMUM as usize);
    assert!(body.iter().all(|byte| *byte == 0x5a));
}

struct NeverRead;

impl Read for NeverRead {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("invalid configuration reached the reader")
    }
}

#[test]
fn invalid_maxima_fail_without_touching_streams() {
    for maximum in [0, 7, MAXIMUM + 1, u32::MAX] {
        assert_eq!(
            read_frame(&mut NeverRead, maximum).unwrap_err().code,
            "WORKER_FRAME_SIZE"
        );
        let mut output = Vec::new();
        assert_eq!(
            write_frame(&mut output, b"abcdefgh", maximum)
                .unwrap_err()
                .code,
            "WORKER_FRAME_SIZE"
        );
        assert!(output.is_empty());
    }
}

#[test]
fn invalid_write_sizes_emit_no_prefix() {
    for (length, maximum) in [
        (0, MAXIMUM),
        (7, MAXIMUM),
        (9, 8),
        (MAXIMUM as usize + 1, MAXIMUM),
    ] {
        let mut output = Vec::new();
        assert_eq!(
            write_frame(&mut output, &vec![0; length], maximum)
                .unwrap_err()
                .code,
            "WORKER_FRAME_SIZE"
        );
        assert!(output.is_empty());
    }
}

struct ShortWriter {
    bytes: Vec<u8>,
    interrupt: bool,
    flushes: usize,
}

impl Write for ShortWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.interrupt = !self.interrupt;
        if self.interrupt {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let count = bytes.len().min(2);
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        if self.flushes == 1 {
            return Err(io::ErrorKind::Interrupted.into());
        }
        Ok(())
    }
}

#[test]
fn short_writes_and_interrupted_write_or_flush_deliver_one_complete_frame() {
    let mut writer = ShortWriter {
        bytes: Vec::new(),
        interrupt: false,
        flushes: 0,
    };
    write_frame(&mut writer, b"abcdefgh", MAXIMUM).unwrap();
    assert_eq!(writer.bytes, b"\x08\0\0\0abcdefgh");
    assert_eq!(writer.flushes, 2);
}

struct FailingReader {
    prefix: Cursor<Vec<u8>>,
}

impl Read for FailingReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.prefix.read(buffer)?;
        if count != 0 {
            return Ok(count);
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "fixture read failure",
        ))
    }
}

#[test]
fn read_io_errors_are_not_mistaken_for_clean_eof_or_truncation() {
    for prefix in [Vec::new(), b"\x08\0\0\0".to_vec()] {
        let mut reader = FailingReader {
            prefix: Cursor::new(prefix),
        };
        let error = read_frame(&mut reader, MAXIMUM).unwrap_err();
        assert_eq!(error.code, "WORKER_TRANSPORT_CLOSED");
        assert!(error.detail.contains("fixture read failure"));
    }
}

struct FailingWriter {
    accepted: usize,
    fail_at: usize,
    write_zero: bool,
    fail_flush: bool,
}

impl Write for FailingWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.accepted == self.fail_at {
            return if self.write_zero {
                Ok(0)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "fixture write failure",
                ))
            };
        }
        let count = bytes.len().min(self.fail_at - self.accepted);
        self.accepted += count;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fail_flush {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "fixture flush failure",
            ));
        }
        Ok(())
    }
}

#[test]
fn write_zero_or_broken_pipe_fails_during_prefix_and_body() {
    for fail_at in [0, 4] {
        for write_zero in [false, true] {
            let mut writer = FailingWriter {
                accepted: 0,
                fail_at,
                write_zero,
                fail_flush: false,
            };
            assert_eq!(
                write_frame(&mut writer, b"abcdefgh", MAXIMUM)
                    .unwrap_err()
                    .code,
                "WORKER_TRANSPORT_CLOSED"
            );
            assert_eq!(writer.accepted, fail_at);
        }
    }
}

#[test]
fn flush_error_does_not_report_successful_delivery() {
    let mut writer = FailingWriter {
        accepted: 0,
        fail_at: 12,
        write_zero: false,
        fail_flush: true,
    };
    let error = write_frame(&mut writer, b"abcdefgh", MAXIMUM).unwrap_err();
    assert_eq!(error.code, "WORKER_TRANSPORT_CLOSED");
    assert!(error.detail.contains("fixture flush failure"));
    assert_eq!(writer.accepted, 12);
}

#[test]
fn limits_accept_defaults_and_a_consistently_lowered_profile() {
    WorkerLimits::default().validate().unwrap();
    WorkerLimits {
        frame_bytes: 8,
        chunk_bytes: 1,
        queue_frames: 1,
        hello_timeout_ms: 1,
        heartbeat_interval_ms: 1,
        heartbeat_timeout_ms: 2,
        cancel_grace_ms: 1,
        write_timeout_ms: 1,
        drain_timeout_ms: 1,
    }
    .validate()
    .unwrap();
}

#[test]
fn limits_reject_zero_or_policy_increases_for_every_field() {
    type SetLimit = fn(&mut WorkerLimits, u64);
    let fields: [(&str, u64, SetLimit); 9] = [
        ("frame", 1_048_576, |value, n| value.frame_bytes = n as u32),
        ("chunk", 4_194_304, |value, n| value.chunk_bytes = n as u32),
        ("queue", 8, |value, n| value.queue_frames = n as u32),
        ("hello", 10_000, |value, n| value.hello_timeout_ms = n),
        ("heartbeat interval", 2_000, |value, n| {
            value.heartbeat_interval_ms = n
        }),
        ("heartbeat timeout", 10_000, |value, n| {
            value.heartbeat_timeout_ms = n
        }),
        ("cancel", 2_000, |value, n| value.cancel_grace_ms = n),
        ("write", 1_000, |value, n| value.write_timeout_ms = n),
        ("drain", 2_000, |value, n| value.drain_timeout_ms = n),
    ];
    for (name, maximum, set) in fields {
        for amount in [0, maximum + 1] {
            let mut limits = WorkerLimits::default();
            set(&mut limits, amount);
            assert_eq!(
                limits.validate().unwrap_err().code,
                "WORKER_LIMITS_INVALID",
                "{name}={amount}"
            );
        }
    }
}

#[test]
fn limits_require_a_valid_frame_minimum_and_heartbeat_window() {
    for frame_bytes in [1, 7] {
        assert_eq!(
            WorkerLimits {
                frame_bytes,
                ..WorkerLimits::default()
            }
            .validate()
            .unwrap_err()
            .code,
            "WORKER_LIMITS_INVALID"
        );
    }
    for heartbeat_timeout_ms in [1_999, 2_000] {
        assert_eq!(
            WorkerLimits {
                heartbeat_timeout_ms,
                ..WorkerLimits::default()
            }
            .validate()
            .unwrap_err()
            .code,
            "WORKER_LIMITS_INVALID"
        );
    }
}
