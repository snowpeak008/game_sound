#![doc = "Pure domain types and invariants for Timbre."]

mod audio;
mod error;
mod ids;
mod project_document;
mod time;

pub use audio::{Asset, AssetKind, ChannelCount, Clip, Track, TrackKind};
pub use error::DomainError;
pub use ids::{AssetId, CharacterId, ClipId, ProjectId, RightsRecordId, TrackId};
pub use project_document::{
    AudioSettings, ExtensionValue, PROJECT_DOCUMENT_SCHEMA_VERSION, ProjectAsset, ProjectAssetKind,
    ProjectClip, ProjectDocument, ProjectRevision, ProjectTimeline, ProjectTrackKind,
};
pub use time::{FrameCount, FramePosition, FrameRange, MAX_SAFE_FRAME};

/// The canonical project sample rate established by the product contract.
pub const PROJECT_SAMPLE_RATE_HZ: u32 = 48_000;

#[cfg(test)]
mod tests {
    use super::PROJECT_SAMPLE_RATE_HZ;

    #[test]
    fn project_sample_rate_is_locked_to_48_khz() {
        assert_eq!(PROJECT_SAMPLE_RATE_HZ, 48_000);
    }
}
