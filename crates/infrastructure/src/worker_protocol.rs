//! Length-prefixed JSON protocol for supervised local workers.

use std::{
    fmt::{Display, Formatter},
    io::{Read, Write},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const WORKER_PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerMode {
    Echo,
    AwaitCancel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkerMessage {
    Hello {
        protocol_version: u16,
        nonce: String,
    },
    HelloAck {
        protocol_version: u16,
        nonce: String,
        worker: String,
    },
    Run {
        job_id: String,
        mode: WorkerMode,
        payload: String,
    },
    Started {
        job_id: String,
    },
    Progress {
        job_id: String,
        progress: f64,
        stage: String,
    },
    Result {
        job_id: String,
        payload: String,
    },
    Cancel {
        job_id: String,
    },
    Cancelled {
        job_id: String,
    },
    Shutdown,
    Bye,
    Error {
        code: String,
        message: String,
    },
}

#[derive(Debug)]
pub enum WorkerProtocolError {
    Io(std::io::Error),
    FrameTooLarge(usize),
    InvalidJson(serde_json::Error),
}

impl Display for WorkerProtocolError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "worker protocol I/O failed: {error}"),
            Self::FrameTooLarge(length) => {
                write!(formatter, "worker frame exceeds limit: {length}")
            }
            Self::InvalidJson(error) => {
                write!(formatter, "worker frame contains invalid JSON: {error}")
            }
        }
    }
}

impl std::error::Error for WorkerProtocolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::InvalidJson(error) => Some(error),
            Self::FrameTooLarge(_) => None,
        }
    }
}

impl From<std::io::Error> for WorkerProtocolError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes one bounded JSON message with a four-byte little-endian length prefix.
///
/// # Errors
///
/// Returns an error when serialization, frame-size validation or I/O fails.
pub fn write_frame<W: Write, T: Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<(), WorkerProtocolError> {
    let payload = serde_json::to_vec(value).map_err(WorkerProtocolError::InvalidJson)?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(WorkerProtocolError::FrameTooLarge(payload.len()));
    }
    let length = u32::try_from(payload.len())
        .map_err(|_| WorkerProtocolError::FrameTooLarge(payload.len()))?;
    writer.write_all(&length.to_le_bytes())?;
    writer.write_all(&payload)?;
    writer.flush()?;
    Ok(())
}

/// Reads one bounded JSON message from a length-prefixed stream.
///
/// # Errors
///
/// Returns an error for truncated I/O, frames over 1 MiB or malformed JSON.
pub fn read_frame<R: Read, T: DeserializeOwned>(reader: &mut R) -> Result<T, WorkerProtocolError> {
    let mut prefix = [0_u8; 4];
    reader.read_exact(&mut prefix)?;
    let length = u32::from_le_bytes(prefix) as usize;
    if length > MAX_FRAME_BYTES {
        return Err(WorkerProtocolError::FrameTooLarge(length));
    }
    let mut payload = vec![0_u8; length];
    reader.read_exact(&mut payload)?;
    serde_json::from_slice(&payload).map_err(WorkerProtocolError::InvalidJson)
}

#[cfg(test)]
mod tests {
    use super::{MAX_FRAME_BYTES, WorkerMessage, WorkerProtocolError, read_frame, write_frame};
    use std::io::Cursor;

    #[test]
    fn message_round_trips_through_length_prefix() {
        let expected = WorkerMessage::Hello {
            protocol_version: 1,
            nonce: "nonce-123".into(),
        };
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &expected).expect("write frame");
        let actual: WorkerMessage = read_frame(&mut Cursor::new(bytes)).expect("read frame");
        assert_eq!(actual, expected);
    }

    #[test]
    fn oversized_frame_is_rejected_before_allocation() {
        let length = u32::try_from(MAX_FRAME_BYTES + 1).expect("frame limit fits u32");
        let error = read_frame::<_, WorkerMessage>(&mut Cursor::new(length.to_le_bytes()))
            .expect_err("oversized frame must fail");
        assert!(matches!(error, WorkerProtocolError::FrameTooLarge(_)));
    }

    #[test]
    fn invalid_json_is_rejected() {
        let bytes = [1_u32.to_le_bytes().as_slice(), b"{"].concat();
        let error = read_frame::<_, WorkerMessage>(&mut Cursor::new(bytes))
            .expect_err("invalid JSON must fail");
        assert!(matches!(error, WorkerProtocolError::InvalidJson(_)));
    }
}
