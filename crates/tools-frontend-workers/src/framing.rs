//! Bounded stream framing; the session validates each FlatBuffer body separately.

use std::io::{self, Read, Write};

use crate::WorkerError;
use crate::limits::{MAX_FRAME_BYTES, MIN_FRAME_BYTES};

fn validate_maximum(maximum: u32) -> crate::Result<()> {
    if !(MIN_FRAME_BYTES..=MAX_FRAME_BYTES).contains(&maximum) {
        return Err(WorkerError::new(
            "WORKER_FRAME_SIZE",
            "frame maximum must be between 8 and 1048576 bytes",
        ));
    }
    Ok(())
}

fn transport_error(error: io::Error) -> WorkerError {
    WorkerError::new("WORKER_TRANSPORT_CLOSED", error.to_string())
}

fn fill(reader: &mut impl Read, buffer: &mut [u8], allow_eof: bool) -> crate::Result<bool> {
    let mut offset = 0;
    while offset < buffer.len() {
        match reader.read(&mut buffer[offset..]) {
            Ok(0) if allow_eof && offset == 0 => return Ok(false),
            Ok(0) => {
                return Err(WorkerError::new(
                    "WORKER_TRUNCATED_FRAME",
                    "stream ended inside a frame prefix or body",
                ));
            }
            Ok(count) if count <= buffer.len() - offset => offset += count,
            Ok(_) => {
                return Err(WorkerError::new(
                    "WORKER_TRANSPORT_CLOSED",
                    "reader returned more bytes than requested",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(transport_error(error)),
        }
    }
    Ok(true)
}

/// Read one body, returning `None` only for EOF between complete frames.
///
/// The four-byte prefix is checked against the negotiated and hard limits before
/// allocating its body. Blocking-I/O deadlines belong to the session adapter.
pub fn read_frame(reader: &mut impl Read, maximum: u32) -> crate::Result<Option<Vec<u8>>> {
    validate_maximum(maximum)?;
    let mut prefix = [0; 4];
    if !fill(reader, &mut prefix, true)? {
        return Ok(None);
    }
    let size = u32::from_le_bytes(prefix);
    if !(MIN_FRAME_BYTES..=maximum).contains(&size) {
        return Err(WorkerError::new(
            "WORKER_FRAME_SIZE",
            format!("frame body length {size} exceeds the allowed 8..={maximum} range"),
        ));
    }
    let mut body = vec![0; size as usize];
    fill(reader, &mut body, false)?;
    Ok(Some(body))
}

/// Write and flush one bounded prefix/body, retrying interrupted I/O.
///
/// A write error may leave a partial frame on the transport. Callers must treat
/// that stream as failed instead of retrying the complete frame on it.
pub fn write_frame(writer: &mut impl Write, body: &[u8], maximum: u32) -> crate::Result<()> {
    validate_maximum(maximum)?;
    if !(MIN_FRAME_BYTES as usize..=maximum as usize).contains(&body.len()) {
        return Err(WorkerError::new(
            "WORKER_FRAME_SIZE",
            "frame body does not fit the negotiated size range",
        ));
    }
    writer
        .write_all(&(body.len() as u32).to_le_bytes())
        .map_err(transport_error)?;
    writer.write_all(body).map_err(transport_error)?;
    loop {
        match writer.flush() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => return result.map_err(transport_error),
        }
    }
}
