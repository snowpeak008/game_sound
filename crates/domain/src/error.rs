use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq)]
pub enum DomainError {
    InvalidId {
        kind: &'static str,
        value: String,
    },
    FrameValueOutOfRange {
        value: u64,
    },
    EmptyFrameRange {
        start_frame: u64,
        end_frame: u64,
    },
    FrameOverflow {
        start_frame: u64,
        frame_count: u64,
    },
    SourceRangeOutOfBounds {
        asset_frame_count: u64,
        source_end_frame: u64,
    },
    InvalidChannelCount {
        channels: u8,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    InvalidPan {
        pan: f64,
    },
    InvalidFade {
        fade_in_frames: u64,
        fade_out_frames: u64,
        duration_frames: u64,
    },
    InvalidTrackName,
    DuplicateClipId {
        clip_id: String,
    },
    InvalidProjectDocument {
        field: String,
        message: String,
    },
    ProjectRevisionOverflow,
}

impl Display for DomainError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidId { kind, value } => {
                write!(formatter, "invalid {kind}: {value}")
            }
            Self::FrameValueOutOfRange { value } => {
                write!(
                    formatter,
                    "frame value exceeds the safe integer range: {value}"
                )
            }
            Self::EmptyFrameRange {
                start_frame,
                end_frame,
            } => {
                write!(
                    formatter,
                    "frame range must be half-open and non-empty: {start_frame}..{end_frame}"
                )
            }
            Self::FrameOverflow {
                start_frame,
                frame_count,
            } => {
                write!(
                    formatter,
                    "frame range overflows: start={start_frame}, count={frame_count}"
                )
            }
            Self::SourceRangeOutOfBounds {
                asset_frame_count,
                source_end_frame,
            } => {
                write!(
                    formatter,
                    "source end frame {source_end_frame} exceeds asset frame count {asset_frame_count}"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    formatter,
                    "channel count must be mono or stereo: {channels}"
                )
            }
            Self::InvalidGainDb { gain_db } => {
                write!(
                    formatter,
                    "gain must be finite and between -120 dB and 24 dB: {gain_db}"
                )
            }
            Self::InvalidPan { pan } => {
                write!(formatter, "pan must be finite and between -1 and 1: {pan}")
            }
            Self::InvalidFade {
                fade_in_frames,
                fade_out_frames,
                duration_frames,
            } => {
                write!(
                    formatter,
                    "clip fades exceed source duration: fade_in={fade_in_frames}, fade_out={fade_out_frames}, duration={duration_frames}"
                )
            }
            Self::InvalidTrackName => formatter.write_str("track name must be non-empty"),
            Self::DuplicateClipId { clip_id } => {
                write!(formatter, "track already contains clip id: {clip_id}")
            }
            Self::InvalidProjectDocument { field, message } => {
                write!(
                    formatter,
                    "invalid project document field {field}: {message}"
                )
            }
            Self::ProjectRevisionOverflow => {
                formatter.write_str("project revision exceeds the safe integer range")
            }
        }
    }
}

impl std::error::Error for DomainError {}
