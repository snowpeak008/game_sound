use std::{
    fmt::{Display, Formatter},
    path::Path,
    sync::Arc,
};

const MIN_WAVEFORM_BUCKETS: u32 = 16;
const MAX_WAVEFORM_BUCKETS: u32 = 8_192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformReadError {
    Io(String),
    InvalidWav(String),
    UnsupportedWav(String),
}

impl Display for WaveformReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(message) | Self::InvalidWav(message) | Self::UnsupportedWav(message) => {
                formatter.write_str(message)
            }
        }
    }
}

impl std::error::Error for WaveformReadError {}

pub trait WaveformReaderPort: Send + Sync {
    /// Reads a WAV file and returns one normalized absolute peak per time bucket.
    ///
    /// # Errors
    ///
    /// Returns a classified error when the file cannot be read or decoded safely.
    fn read_peaks(&self, wav_path: &Path, buckets: u32) -> Result<Vec<f32>, WaveformReadError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformError {
    InvalidBuckets,
    JobNotReady,
    ResultMissing,
    Read(WaveformReadError),
}

impl WaveformError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::InvalidBuckets => "WAVEFORM_INVALID_BUCKETS",
            Self::JobNotReady => "WAVEFORM_JOB_NOT_READY",
            Self::ResultMissing => "WAVEFORM_RESULT_MISSING",
            Self::Read(WaveformReadError::Io(_)) => "WAVEFORM_IO",
            Self::Read(WaveformReadError::InvalidWav(_)) => "WAVEFORM_INVALID_WAV",
            Self::Read(WaveformReadError::UnsupportedWav(_)) => "WAVEFORM_UNSUPPORTED_WAV",
        }
    }
}

impl Display for WaveformError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidBuckets => write!(
                formatter,
                "buckets must be between {MIN_WAVEFORM_BUCKETS} and {MAX_WAVEFORM_BUCKETS}"
            ),
            Self::JobNotReady => formatter.write_str("generation job has not succeeded"),
            Self::ResultMissing => formatter.write_str("successful generation job has no result"),
            Self::Read(error) => Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for WaveformError {}

impl From<WaveformReadError> for WaveformError {
    fn from(value: WaveformReadError) -> Self {
        Self::Read(value)
    }
}

#[derive(Clone)]
pub struct WaveformService {
    reader: Arc<dyn WaveformReaderPort>,
}

impl std::fmt::Debug for WaveformService {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WaveformService")
            .finish_non_exhaustive()
    }
}

impl WaveformService {
    #[must_use]
    pub fn new(reader: Arc<dyn WaveformReaderPort>) -> Self {
        Self { reader }
    }

    /// Returns normalized peaks for a successful generation result.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid bucket count or unreadable WAV data.
    pub fn get_peaks(&self, wav_path: &Path, buckets: u32) -> Result<Vec<f32>, WaveformError> {
        if !(MIN_WAVEFORM_BUCKETS..=MAX_WAVEFORM_BUCKETS).contains(&buckets) {
            return Err(WaveformError::InvalidBuckets);
        }
        self.reader
            .read_peaks(wav_path, buckets)
            .map_err(Into::into)
    }
}
