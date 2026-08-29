use std::{
    collections::HashMap,
    fmt::{Display, Formatter},
};

use timbre_domain::{Asset, AssetId, Clip, ClipId, DomainError, Track, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditErrorCode {
    StaleRevision,
    AssetNotFound,
    TrackNotFound,
    ClipNotFound,
    DomainInvariant,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EditCommand {
    AddClip {
        track_id: TrackId,
        clip: Clip,
    },
    RemoveClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    MoveClip {
        track_id: TrackId,
        clip_id: ClipId,
        timeline_start_frame: u64,
    },
    TrimClip {
        track_id: TrackId,
        clip_id: ClipId,
        source_start_frame: u64,
        source_end_frame: u64,
    },
    SplitClip {
        track_id: TrackId,
        clip_id: ClipId,
        first_clip_id: ClipId,
        second_clip_id: ClipId,
        split_source_frame: u64,
    },
    SetGain {
        track_id: TrackId,
        clip_id: ClipId,
        gain_db: f64,
    },
    SetFade {
        track_id: TrackId,
        clip_id: ClipId,
        fade_in_frames: u64,
        fade_out_frames: u64,
    },
    RestoreClip {
        track_id: TrackId,
        clip: Clip,
    },
    RestoreSplit {
        track_id: TrackId,
        original: Clip,
        first_clip_id: ClipId,
        second_clip_id: ClipId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditCommandEnvelope {
    base_revision: u64,
    command: EditCommand,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppliedEdit {
    new_revision: u64,
    inverse: EditCommand,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditSession {
    revision: u64,
    assets: HashMap<AssetId, Asset>,
    tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditReadModel {
    revision: u64,
    assets: Vec<AssetReadModel>,
    tracks: Vec<TrackReadModel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetReadModel {
    asset_id: AssetId,
    kind: timbre_domain::AssetKind,
    sample_rate_hz: u32,
    channels: u8,
    frame_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackReadModel {
    track_id: TrackId,
    kind: timbre_domain::TrackKind,
    name: String,
    clip_count: usize,
    clips: Vec<ClipReadModel>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipReadModel {
    clip_id: ClipId,
    asset_id: AssetId,
    timeline_start_frame: u64,
    timeline_end_frame: u64,
    source_start_frame: u64,
    source_end_frame: u64,
    gain_db: f64,
    fade_in_frames: u64,
    fade_out_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditContentSnapshot {
    assets: HashMap<AssetId, Asset>,
    tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EditError {
    StaleRevision { expected: u64, actual: u64 },
    AssetNotFound { asset_id: AssetId },
    TrackNotFound { track_id: TrackId },
    ClipNotFound { clip_id: ClipId },
    Domain(DomainError),
}

impl EditCommandEnvelope {
    #[must_use]
    pub const fn new(base_revision: u64, command: EditCommand) -> Self {
        Self {
            base_revision,
            command,
        }
    }

    #[must_use]
    pub const fn base_revision(&self) -> u64 {
        self.base_revision
    }

    #[must_use]
    pub const fn command(&self) -> &EditCommand {
        &self.command
    }
}

impl AppliedEdit {
    #[must_use]
    pub const fn new_revision(&self) -> u64 {
        self.new_revision
    }

    #[must_use]
    pub const fn inverse(&self) -> &EditCommand {
        &self.inverse
    }

    #[must_use]
    pub fn into_inverse(self) -> EditCommand {
        self.inverse
    }
}

impl EditSession {
    #[must_use]
    pub fn new(revision: u64, assets: impl IntoIterator<Item = Asset>, tracks: Vec<Track>) -> Self {
        let assets = assets
            .into_iter()
            .map(|asset| (asset.id().clone(), asset))
            .collect();
        Self {
            revision,
            assets,
            tracks,
        }
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn content_snapshot(&self) -> EditContentSnapshot {
        EditContentSnapshot {
            assets: self.assets.clone(),
            tracks: self.tracks.clone(),
        }
    }

    pub fn read_model(&self) -> Result<EditReadModel, EditError> {
        let mut assets = self
            .assets
            .values()
            .map(|asset| AssetReadModel {
                asset_id: asset.id().clone(),
                kind: asset.kind(),
                sample_rate_hz: asset.sample_rate_hz(),
                channels: asset.channels().get(),
                frame_count: asset.frame_count().get(),
            })
            .collect::<Vec<_>>();
        assets.sort_by(|left, right| left.asset_id.as_str().cmp(right.asset_id.as_str()));

        let tracks = self
            .tracks
            .iter()
            .map(|track| {
                let clips = track
                    .clips()
                    .iter()
                    .map(ClipReadModel::from_clip)
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(TrackReadModel {
                    track_id: track.id().clone(),
                    kind: track.kind(),
                    name: track.name().to_owned(),
                    clip_count: track.clip_count(),
                    clips,
                })
            })
            .collect::<Result<Vec<_>, EditError>>()?;

        Ok(EditReadModel {
            revision: self.revision,
            assets,
            tracks,
        })
    }

    pub fn apply(&mut self, envelope: EditCommandEnvelope) -> Result<AppliedEdit, EditError> {
        if envelope.base_revision != self.revision {
            return Err(EditError::StaleRevision {
                expected: self.revision,
                actual: envelope.base_revision,
            });
        }

        let tracks_before = self.tracks.clone();
        match self.apply_inner(envelope.command) {
            Ok(inverse) => {
                self.revision = self
                    .revision
                    .checked_add(1)
                    .expect("revision overflow is unreachable in edit tests");
                Ok(AppliedEdit {
                    new_revision: self.revision,
                    inverse,
                })
            }
            Err(error) => {
                self.tracks = tracks_before;
                Err(error)
            }
        }
    }

    fn apply_inner(&mut self, command: EditCommand) -> Result<EditCommand, EditError> {
        match command {
            EditCommand::AddClip { track_id, clip } => {
                self.asset(clip.asset_id())?;
                self.track_mut(&track_id)?.add_clip(clip.clone())?;
                Ok(EditCommand::RemoveClip {
                    track_id,
                    clip_id: clip.id().clone(),
                })
            }
            EditCommand::RemoveClip { track_id, clip_id } => {
                let removed = self
                    .track_mut(&track_id)?
                    .remove_clip(&clip_id)
                    .ok_or_else(|| EditError::ClipNotFound {
                        clip_id: clip_id.clone(),
                    })?;
                Ok(EditCommand::AddClip {
                    track_id,
                    clip: removed,
                })
            }
            EditCommand::MoveClip {
                track_id,
                clip_id,
                timeline_start_frame,
            } => {
                let original = self.clip(&track_id, &clip_id)?.clone();
                let replacement = original.with_timeline_start(timeline_start_frame)?;
                self.replace_clip(&track_id, replacement)?;
                Ok(EditCommand::MoveClip {
                    track_id,
                    clip_id,
                    timeline_start_frame: original.timeline_start().get(),
                })
            }
            EditCommand::TrimClip {
                track_id,
                clip_id,
                source_start_frame,
                source_end_frame,
            } => {
                let original = self.clip(&track_id, &clip_id)?.clone();
                let asset = self.asset(original.asset_id())?;
                let replacement =
                    original.with_source_range(asset, source_start_frame, source_end_frame)?;
                self.replace_clip(&track_id, replacement)?;
                Ok(EditCommand::RestoreClip {
                    track_id,
                    clip: original,
                })
            }
            EditCommand::SplitClip {
                track_id,
                clip_id,
                first_clip_id,
                second_clip_id,
                split_source_frame,
            } => {
                let original = self.clip(&track_id, &clip_id)?.clone();
                let asset = self.asset(original.asset_id())?;
                let (first, second) = original.split_at_source_frame(
                    asset,
                    first_clip_id.clone(),
                    second_clip_id.clone(),
                    split_source_frame,
                )?;
                let track = self.track_mut(&track_id)?;
                let removed =
                    track
                        .remove_clip(&clip_id)
                        .ok_or_else(|| EditError::ClipNotFound {
                            clip_id: clip_id.clone(),
                        })?;
                debug_assert_eq!(removed.id(), original.id());
                track.add_clip(first)?;
                track.add_clip(second)?;
                Ok(EditCommand::RestoreSplit {
                    track_id,
                    original,
                    first_clip_id,
                    second_clip_id,
                })
            }
            EditCommand::SetGain {
                track_id,
                clip_id,
                gain_db,
            } => {
                let original = self.clip(&track_id, &clip_id)?.clone();
                let replacement = original.with_gain_db(gain_db)?;
                self.replace_clip(&track_id, replacement)?;
                Ok(EditCommand::SetGain {
                    track_id,
                    clip_id,
                    gain_db: original.gain_db(),
                })
            }
            EditCommand::SetFade {
                track_id,
                clip_id,
                fade_in_frames,
                fade_out_frames,
            } => {
                let original = self.clip(&track_id, &clip_id)?.clone();
                let replacement = original.with_fades(fade_in_frames, fade_out_frames)?;
                self.replace_clip(&track_id, replacement)?;
                Ok(EditCommand::SetFade {
                    track_id,
                    clip_id,
                    fade_in_frames: original.fade_in().get(),
                    fade_out_frames: original.fade_out().get(),
                })
            }
            EditCommand::RestoreClip { track_id, clip } => {
                let previous = self.replace_clip(&track_id, clip.clone())?;
                Ok(EditCommand::RestoreClip {
                    track_id,
                    clip: previous,
                })
            }
            EditCommand::RestoreSplit {
                track_id,
                original,
                first_clip_id,
                second_clip_id,
            } => {
                let track = self.track_mut(&track_id)?;
                let first =
                    track
                        .remove_clip(&first_clip_id)
                        .ok_or_else(|| EditError::ClipNotFound {
                            clip_id: first_clip_id.clone(),
                        })?;
                let second =
                    track
                        .remove_clip(&second_clip_id)
                        .ok_or_else(|| EditError::ClipNotFound {
                            clip_id: second_clip_id.clone(),
                        })?;
                track.add_clip(original.clone())?;
                Ok(EditCommand::SplitClip {
                    track_id,
                    clip_id: original.id().clone(),
                    first_clip_id: first.id().clone(),
                    second_clip_id: second.id().clone(),
                    split_source_frame: second.source_range().start().get(),
                })
            }
        }
    }

    fn asset(&self, asset_id: &AssetId) -> Result<&Asset, EditError> {
        self.assets
            .get(asset_id)
            .ok_or_else(|| EditError::AssetNotFound {
                asset_id: asset_id.clone(),
            })
    }

    fn track_mut(&mut self, track_id: &TrackId) -> Result<&mut Track, EditError> {
        self.tracks
            .iter_mut()
            .find(|track| track.id() == track_id)
            .ok_or_else(|| EditError::TrackNotFound {
                track_id: track_id.clone(),
            })
    }

    fn track(&self, track_id: &TrackId) -> Result<&Track, EditError> {
        self.tracks
            .iter()
            .find(|track| track.id() == track_id)
            .ok_or_else(|| EditError::TrackNotFound {
                track_id: track_id.clone(),
            })
    }

    fn clip(&self, track_id: &TrackId, clip_id: &ClipId) -> Result<&Clip, EditError> {
        self.track(track_id)?
            .clip(clip_id)
            .ok_or_else(|| EditError::ClipNotFound {
                clip_id: clip_id.clone(),
            })
    }

    fn replace_clip(&mut self, track_id: &TrackId, clip: Clip) -> Result<Clip, EditError> {
        let clip_id = clip.id().clone();
        self.track_mut(track_id)?
            .replace_clip(clip)
            .ok_or(EditError::ClipNotFound { clip_id })
    }
}

impl From<DomainError> for EditError {
    fn from(value: DomainError) -> Self {
        Self::Domain(value)
    }
}

impl Display for EditError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StaleRevision { expected, actual } => {
                write!(
                    formatter,
                    "stale revision: expected {expected}, got {actual}"
                )
            }
            Self::AssetNotFound { asset_id } => write!(formatter, "asset not found: {asset_id}"),
            Self::TrackNotFound { track_id } => write!(formatter, "track not found: {track_id}"),
            Self::ClipNotFound { clip_id } => write!(formatter, "clip not found: {clip_id}"),
            Self::Domain(error) => Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for EditError {}

impl EditError {
    #[must_use]
    pub const fn code(&self) -> EditErrorCode {
        match self {
            Self::StaleRevision { .. } => EditErrorCode::StaleRevision,
            Self::AssetNotFound { .. } => EditErrorCode::AssetNotFound,
            Self::TrackNotFound { .. } => EditErrorCode::TrackNotFound,
            Self::ClipNotFound { .. } => EditErrorCode::ClipNotFound,
            Self::Domain(_) => EditErrorCode::DomainInvariant,
        }
    }

    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self.code() {
            EditErrorCode::StaleRevision => "EDIT_STALE_REVISION",
            EditErrorCode::AssetNotFound => "EDIT_ASSET_NOT_FOUND",
            EditErrorCode::TrackNotFound => "EDIT_TRACK_NOT_FOUND",
            EditErrorCode::ClipNotFound => "EDIT_CLIP_NOT_FOUND",
            EditErrorCode::DomainInvariant => "EDIT_DOMAIN_INVARIANT",
        }
    }
}

impl EditReadModel {
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn assets(&self) -> &[AssetReadModel] {
        &self.assets
    }

    #[must_use]
    pub fn tracks(&self) -> &[TrackReadModel] {
        &self.tracks
    }
}

impl TrackReadModel {
    #[must_use]
    pub const fn track_id(&self) -> &TrackId {
        &self.track_id
    }

    #[must_use]
    pub const fn kind(&self) -> timbre_domain::TrackKind {
        self.kind
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn clip_count(&self) -> usize {
        self.clip_count
    }

    #[must_use]
    pub fn clips(&self) -> &[ClipReadModel] {
        &self.clips
    }
}

impl ClipReadModel {
    fn from_clip(clip: &Clip) -> Result<Self, EditError> {
        let timeline_range = clip.timeline_range()?;
        Ok(Self {
            clip_id: clip.id().clone(),
            asset_id: clip.asset_id().clone(),
            timeline_start_frame: timeline_range.start().get(),
            timeline_end_frame: timeline_range.end().get(),
            source_start_frame: clip.source_range().start().get(),
            source_end_frame: clip.source_range().end().get(),
            gain_db: clip.gain_db(),
            fade_in_frames: clip.fade_in().get(),
            fade_out_frames: clip.fade_out().get(),
        })
    }

    #[must_use]
    pub const fn clip_id(&self) -> &ClipId {
        &self.clip_id
    }

    #[must_use]
    pub const fn asset_id(&self) -> &AssetId {
        &self.asset_id
    }

    #[must_use]
    pub const fn timeline_start_frame(&self) -> u64 {
        self.timeline_start_frame
    }

    #[must_use]
    pub const fn timeline_end_frame(&self) -> u64 {
        self.timeline_end_frame
    }

    #[must_use]
    pub const fn source_start_frame(&self) -> u64 {
        self.source_start_frame
    }

    #[must_use]
    pub const fn source_end_frame(&self) -> u64 {
        self.source_end_frame
    }

    #[must_use]
    pub const fn gain_db(&self) -> f64 {
        self.gain_db
    }

    #[must_use]
    pub const fn fade_in_frames(&self) -> u64 {
        self.fade_in_frames
    }

    #[must_use]
    pub const fn fade_out_frames(&self) -> u64 {
        self.fade_out_frames
    }
}

impl AssetReadModel {
    #[must_use]
    pub const fn asset_id(&self) -> &AssetId {
        &self.asset_id
    }

    #[must_use]
    pub const fn kind(&self) -> timbre_domain::AssetKind {
        self.kind
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn channels(&self) -> u8 {
        self.channels
    }

    #[must_use]
    pub const fn frame_count(&self) -> u64 {
        self.frame_count
    }
}

#[cfg(test)]
mod tests {
    use super::{EditCommand, EditCommandEnvelope, EditError, EditSession};
    use timbre_domain::{
        Asset, AssetId, AssetKind, Clip, ClipId, RightsRecordId, Track, TrackId, TrackKind,
    };

    fn asset() -> Asset {
        Asset::new(
            AssetId::parse("550e8400-e29b-41d4-a716-446655440000").expect("asset id"),
            AssetKind::Source,
            RightsRecordId::parse("550e8400-e29b-41d4-a716-446655440001").expect("rights id"),
            1,
            96_000,
        )
        .expect("asset")
    }

    fn track_id() -> TrackId {
        TrackId::parse("550e8400-e29b-41d4-a716-446655440010").expect("track id")
    }

    fn clip_id(suffix: u8) -> ClipId {
        ClipId::parse(format!("550e8400-e29b-41d4-a716-4466554400{suffix:02}")).expect("clip id")
    }

    fn clip(suffix: u8) -> Clip {
        Clip::new(clip_id(suffix), &asset(), 0, 0, 48_000, -3.0, 0.0).expect("clip")
    }

    fn faded_clip(suffix: u8) -> Clip {
        Clip::new_with_fades(
            clip_id(suffix),
            &asset(),
            1_000,
            2_000,
            26_000,
            -6.0,
            0.0,
            240,
            480,
        )
        .expect("faded clip")
    }

    fn session_with_clip() -> EditSession {
        let mut track = Track::new(track_id(), TrackKind::Sfx, "SFX").expect("track");
        track.add_clip(clip(20)).expect("clip");
        EditSession::new(7, [asset()], vec![track])
    }

    fn session_with_faded_clip() -> EditSession {
        let mut track = Track::new(track_id(), TrackKind::Sfx, "SFX").expect("track");
        track.add_clip(faded_clip(23)).expect("clip");
        EditSession::new(11, [asset()], vec![track])
    }

    fn session_without_clip() -> EditSession {
        let track = Track::new(track_id(), TrackKind::Sfx, "SFX").expect("track");
        EditSession::new(7, [asset()], vec![track])
    }

    fn assert_round_trip(mut session: EditSession, command: EditCommand) {
        let before = session.content_snapshot();
        let base_revision = session.revision();
        let applied = session
            .apply(EditCommandEnvelope::new(base_revision, command))
            .expect("apply command");
        assert_eq!(applied.new_revision(), base_revision + 1);

        let undo = applied.into_inverse();
        let undo_revision = session.revision();
        let reverted = session
            .apply(EditCommandEnvelope::new(undo_revision, undo))
            .expect("apply undo");
        assert_eq!(reverted.new_revision(), base_revision + 2);
        assert_eq!(session.content_snapshot(), before);
    }

    #[test]
    fn add_clip_round_trips_with_remove_inverse() {
        assert_round_trip(
            session_without_clip(),
            EditCommand::AddClip {
                track_id: track_id(),
                clip: clip(21),
            },
        );
    }

    #[test]
    fn move_trim_gain_and_fade_commands_round_trip() {
        assert_round_trip(
            session_with_clip(),
            EditCommand::MoveClip {
                track_id: track_id(),
                clip_id: clip_id(20),
                timeline_start_frame: 12_000,
            },
        );
        assert_round_trip(
            session_with_clip(),
            EditCommand::TrimClip {
                track_id: track_id(),
                clip_id: clip_id(20),
                source_start_frame: 4_800,
                source_end_frame: 24_000,
            },
        );
        assert_round_trip(
            session_with_clip(),
            EditCommand::SetGain {
                track_id: track_id(),
                clip_id: clip_id(20),
                gain_db: 6.0,
            },
        );
        assert_round_trip(
            session_with_clip(),
            EditCommand::SetFade {
                track_id: track_id(),
                clip_id: clip_id(20),
                fade_in_frames: 2_400,
                fade_out_frames: 2_400,
            },
        );
    }

    #[test]
    fn split_command_uses_memento_inverse() {
        assert_round_trip(
            session_with_clip(),
            EditCommand::SplitClip {
                track_id: track_id(),
                clip_id: clip_id(20),
                first_clip_id: clip_id(30),
                second_clip_id: clip_id(31),
                split_source_frame: 24_000,
            },
        );
    }

    #[test]
    fn one_successful_command_advances_exactly_one_revision() {
        let mut session = session_with_clip();
        let applied = session
            .apply(EditCommandEnvelope::new(
                7,
                EditCommand::SetGain {
                    track_id: track_id(),
                    clip_id: clip_id(20),
                    gain_db: -9.0,
                },
            ))
            .expect("apply");
        assert_eq!(applied.new_revision(), 8);
        assert_eq!(session.revision(), 8);
    }

    #[test]
    fn stale_revision_does_not_change_content_or_revision() {
        let mut session = session_with_clip();
        let before = session.content_snapshot();
        let error = session
            .apply(EditCommandEnvelope::new(
                6,
                EditCommand::SetGain {
                    track_id: track_id(),
                    clip_id: clip_id(20),
                    gain_db: -9.0,
                },
            ))
            .expect_err("stale revision");

        assert_eq!(
            error,
            EditError::StaleRevision {
                expected: 7,
                actual: 6
            }
        );
        assert_eq!(session.revision(), 7);
        assert_eq!(session.content_snapshot(), before);
    }

    #[test]
    fn read_model_projects_assets_tracks_and_clips_without_mutating_state() {
        let session = session_with_faded_clip();
        let before = session.content_snapshot();
        let read_model = session.read_model().expect("read model");

        assert_eq!(session.revision(), 11);
        assert_eq!(session.content_snapshot(), before);
        assert_eq!(read_model.revision(), 11);
        assert_eq!(read_model.assets().len(), 1);
        assert_eq!(read_model.assets()[0].sample_rate_hz(), 48_000);
        assert_eq!(read_model.assets()[0].channels(), 1);
        assert_eq!(read_model.assets()[0].frame_count(), 96_000);

        let track = &read_model.tracks()[0];
        assert_eq!(track.track_id(), &track_id());
        assert_eq!(track.kind(), TrackKind::Sfx);
        assert_eq!(track.name(), "SFX");
        assert_eq!(track.clip_count(), 1);

        let clip = &track.clips()[0];
        assert_eq!(clip.clip_id(), &clip_id(23));
        assert_eq!(clip.timeline_start_frame(), 1_000);
        assert_eq!(clip.timeline_end_frame(), 25_000);
        assert_eq!(clip.source_start_frame(), 2_000);
        assert_eq!(clip.source_end_frame(), 26_000);
        assert_eq!(clip.gain_db(), -6.0);
        assert_eq!(clip.fade_in_frames(), 240);
        assert_eq!(clip.fade_out_frames(), 480);
    }

    #[test]
    fn stale_revision_reports_a_stable_error_code_and_does_not_write() {
        let mut session = session_with_clip();
        let before = session.read_model().expect("read model");
        let error = session
            .apply(EditCommandEnvelope::new(
                999,
                EditCommand::MoveClip {
                    track_id: track_id(),
                    clip_id: clip_id(20),
                    timeline_start_frame: 30_000,
                },
            ))
            .expect_err("stale revision");

        assert_eq!(error.code(), super::EditErrorCode::StaleRevision);
        assert_eq!(error.stable_code(), "EDIT_STALE_REVISION");
        assert_eq!(session.revision(), before.revision());
        assert_eq!(session.read_model().expect("read model"), before);
    }
}
