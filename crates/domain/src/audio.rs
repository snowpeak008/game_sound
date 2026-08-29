use crate::{
    AssetId, ClipId, DomainError, FrameCount, FramePosition, FrameRange, PROJECT_SAMPLE_RATE_HZ,
    RightsRecordId, TrackId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Source,
    Generated,
    Rendered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    Sfx,
    Bgm,
    Dialogue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelCount(u8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    id: AssetId,
    kind: AssetKind,
    rights_record_id: RightsRecordId,
    channels: ChannelCount,
    frame_count: FrameCount,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    id: ClipId,
    asset_id: AssetId,
    timeline_start: FramePosition,
    source_range: FrameRange,
    gain_db: f64,
    pan: f64,
    fade_in: FrameCount,
    fade_out: FrameCount,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    id: TrackId,
    kind: TrackKind,
    name: String,
    clips: Vec<Clip>,
}

impl ChannelCount {
    pub fn new(channels: u8) -> Result<Self, DomainError> {
        if matches!(channels, 1 | 2) {
            Ok(Self(channels))
        } else {
            Err(DomainError::InvalidChannelCount { channels })
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Asset {
    pub fn new(
        id: AssetId,
        kind: AssetKind,
        rights_record_id: RightsRecordId,
        channels: u8,
        frame_count: u64,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            id,
            kind,
            rights_record_id,
            channels: ChannelCount::new(channels)?,
            frame_count: FrameCount::new(frame_count)?,
        })
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        PROJECT_SAMPLE_RATE_HZ
    }

    #[must_use]
    pub const fn id(&self) -> &AssetId {
        &self.id
    }

    #[must_use]
    pub const fn kind(&self) -> AssetKind {
        self.kind
    }

    #[must_use]
    pub const fn rights_record_id(&self) -> &RightsRecordId {
        &self.rights_record_id
    }

    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    #[must_use]
    pub const fn frame_count(&self) -> FrameCount {
        self.frame_count
    }

    #[must_use]
    pub fn contains_source_range(&self, range: FrameRange) -> bool {
        range.end().get() <= self.frame_count.get()
    }
}

impl Clip {
    pub fn new(
        id: ClipId,
        asset: &Asset,
        timeline_start_frame: u64,
        source_start_frame: u64,
        source_end_frame: u64,
        gain_db: f64,
        pan: f64,
    ) -> Result<Self, DomainError> {
        Self::new_with_fades(
            id,
            asset,
            timeline_start_frame,
            source_start_frame,
            source_end_frame,
            gain_db,
            pan,
            0,
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_fades(
        id: ClipId,
        asset: &Asset,
        timeline_start_frame: u64,
        source_start_frame: u64,
        source_end_frame: u64,
        gain_db: f64,
        pan: f64,
        fade_in_frames: u64,
        fade_out_frames: u64,
    ) -> Result<Self, DomainError> {
        if !gain_db.is_finite() || !(-120.0..=24.0).contains(&gain_db) {
            return Err(DomainError::InvalidGainDb { gain_db });
        }
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(DomainError::InvalidPan { pan });
        }

        let source_range = FrameRange::new(source_start_frame, source_end_frame)?;
        let fade_in = FrameCount::new(fade_in_frames)?;
        let fade_out = FrameCount::new(fade_out_frames)?;
        validate_fades(source_range, fade_in, fade_out)?;
        let timeline_start = FramePosition::new(timeline_start_frame)?;
        timeline_start.checked_add(source_range.duration())?;
        if !asset.contains_source_range(source_range) {
            return Err(DomainError::SourceRangeOutOfBounds {
                asset_frame_count: asset.frame_count().get(),
                source_end_frame,
            });
        }

        Ok(Self {
            id,
            asset_id: asset.id().clone(),
            timeline_start,
            source_range,
            gain_db,
            pan,
            fade_in,
            fade_out,
        })
    }

    #[must_use]
    pub const fn id(&self) -> &ClipId {
        &self.id
    }

    #[must_use]
    pub const fn asset_id(&self) -> &AssetId {
        &self.asset_id
    }

    #[must_use]
    pub const fn timeline_start(&self) -> FramePosition {
        self.timeline_start
    }

    #[must_use]
    pub const fn source_range(&self) -> FrameRange {
        self.source_range
    }

    #[must_use]
    pub const fn gain_db(&self) -> f64 {
        self.gain_db
    }

    #[must_use]
    pub const fn pan(&self) -> f64 {
        self.pan
    }

    #[must_use]
    pub const fn fade_in(&self) -> FrameCount {
        self.fade_in
    }

    #[must_use]
    pub const fn fade_out(&self) -> FrameCount {
        self.fade_out
    }

    pub fn timeline_range(&self) -> Result<FrameRange, DomainError> {
        FrameRange::from_start_and_count(self.timeline_start, self.source_range.duration())
    }

    pub fn with_timeline_start(&self, timeline_start_frame: u64) -> Result<Self, DomainError> {
        let timeline_start = FramePosition::new(timeline_start_frame)?;
        timeline_start.checked_add(self.source_range.duration())?;
        Ok(Self {
            timeline_start,
            ..self.clone()
        })
    }

    pub fn with_source_range(
        &self,
        asset: &Asset,
        source_start_frame: u64,
        source_end_frame: u64,
    ) -> Result<Self, DomainError> {
        let source_range = FrameRange::new(source_start_frame, source_end_frame)?;
        validate_fades(source_range, self.fade_in, self.fade_out)?;
        if !asset.contains_source_range(source_range) {
            return Err(DomainError::SourceRangeOutOfBounds {
                asset_frame_count: asset.frame_count().get(),
                source_end_frame,
            });
        }
        Ok(Self {
            source_range,
            ..self.clone()
        })
    }

    pub fn with_gain_db(&self, gain_db: f64) -> Result<Self, DomainError> {
        if !gain_db.is_finite() || !(-120.0..=24.0).contains(&gain_db) {
            return Err(DomainError::InvalidGainDb { gain_db });
        }
        Ok(Self {
            gain_db,
            ..self.clone()
        })
    }

    pub fn with_fades(
        &self,
        fade_in_frames: u64,
        fade_out_frames: u64,
    ) -> Result<Self, DomainError> {
        let fade_in = FrameCount::new(fade_in_frames)?;
        let fade_out = FrameCount::new(fade_out_frames)?;
        validate_fades(self.source_range, fade_in, fade_out)?;
        Ok(Self {
            fade_in,
            fade_out,
            ..self.clone()
        })
    }

    pub fn split_at_source_frame(
        &self,
        asset: &Asset,
        first_clip_id: ClipId,
        second_clip_id: ClipId,
        split_source_frame: u64,
    ) -> Result<(Self, Self), DomainError> {
        let first = Self::new(
            first_clip_id,
            asset,
            self.timeline_start.get(),
            self.source_range.start().get(),
            split_source_frame,
            self.gain_db,
            self.pan,
        )?;
        let second_timeline_start = self
            .timeline_start
            .checked_add(first.source_range().duration())?;
        let second = Self::new(
            second_clip_id,
            asset,
            second_timeline_start.get(),
            split_source_frame,
            self.source_range.end().get(),
            self.gain_db,
            self.pan,
        )?;
        Ok((first, second))
    }
}

impl Track {
    pub fn new(id: TrackId, kind: TrackKind, name: impl Into<String>) -> Result<Self, DomainError> {
        let name = name.into().trim().to_owned();
        if name.is_empty() || name.chars().count() > 120 {
            return Err(DomainError::InvalidTrackName);
        }
        Ok(Self {
            id,
            kind,
            name,
            clips: Vec::new(),
        })
    }

    pub fn add_clip(&mut self, clip: Clip) -> Result<(), DomainError> {
        if self
            .clips
            .iter()
            .any(|candidate| candidate.id() == clip.id())
        {
            return Err(DomainError::DuplicateClipId {
                clip_id: clip.id().to_string(),
            });
        }
        self.clips.push(clip);
        Ok(())
    }

    #[must_use]
    pub fn clip(&self, clip_id: &ClipId) -> Option<&Clip> {
        self.clips
            .iter()
            .find(|candidate| candidate.id() == clip_id)
    }

    pub fn remove_clip(&mut self, clip_id: &ClipId) -> Option<Clip> {
        let index = self
            .clips
            .iter()
            .position(|candidate| candidate.id() == clip_id)?;
        Some(self.clips.remove(index))
    }

    pub fn replace_clip(&mut self, clip: Clip) -> Option<Clip> {
        let index = self
            .clips
            .iter()
            .position(|candidate| candidate.id() == clip.id())?;
        Some(std::mem::replace(&mut self.clips[index], clip))
    }

    #[must_use]
    pub const fn id(&self) -> &TrackId {
        &self.id
    }

    #[must_use]
    pub const fn kind(&self) -> TrackKind {
        self.kind
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    #[must_use]
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }
}

fn validate_fades(
    source_range: FrameRange,
    fade_in: FrameCount,
    fade_out: FrameCount,
) -> Result<(), DomainError> {
    let combined = fade_in
        .get()
        .checked_add(fade_out.get())
        .ok_or(DomainError::InvalidFade {
            fade_in_frames: fade_in.get(),
            fade_out_frames: fade_out.get(),
            duration_frames: source_range.duration().get(),
        })?;
    if combined > source_range.duration().get() {
        return Err(DomainError::InvalidFade {
            fade_in_frames: fade_in.get(),
            fade_out_frames: fade_out.get(),
            duration_frames: source_range.duration().get(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        Asset, AssetId, AssetKind, Clip, ClipId, DomainError, RightsRecordId, Track, TrackId,
        TrackKind,
    };

    fn asset() -> Asset {
        Asset::new(
            AssetId::parse("550e8400-e29b-41d4-a716-446655440000").expect("asset id"),
            AssetKind::Source,
            RightsRecordId::parse("550e8400-e29b-41d4-a716-446655440001").expect("rights id"),
            1,
            48_000,
        )
        .expect("asset")
    }

    fn clip(id_suffix: u8) -> Clip {
        let clip_id = format!("550e8400-e29b-41d4-a716-4466554400{id_suffix:02}");
        Clip::new(
            ClipId::parse(clip_id).expect("clip id"),
            &asset(),
            12_000,
            4_800,
            24_000,
            -3.0,
            0.25,
        )
        .expect("clip")
    }

    #[test]
    fn assets_lock_the_audio_contract_to_48khz_mono_or_stereo() {
        let asset = asset();
        assert_eq!(asset.sample_rate_hz(), 48_000);
        assert_eq!(asset.channels().get(), 1);
        assert_eq!(asset.frame_count().get(), 48_000);
        assert!(matches!(
            Asset::new(
                AssetId::parse("550e8400-e29b-41d4-a716-446655440010").expect("asset id"),
                AssetKind::Generated,
                RightsRecordId::parse("550e8400-e29b-41d4-a716-446655440011").expect("rights id"),
                3,
                48_000,
            ),
            Err(DomainError::InvalidChannelCount { channels: 3 })
        ));
    }

    #[test]
    fn clips_are_non_empty_and_cannot_read_past_the_asset() {
        let asset = asset();
        let clip = Clip::new(
            ClipId::parse("550e8400-e29b-41d4-a716-446655440020").expect("clip id"),
            &asset,
            0,
            0,
            48_000,
            0.0,
            0.0,
        )
        .expect("full asset clip");
        assert_eq!(
            clip.timeline_range()
                .expect("timeline range")
                .duration()
                .get(),
            48_000
        );

        assert!(matches!(
            Clip::new(
                ClipId::parse("550e8400-e29b-41d4-a716-446655440021").expect("clip id"),
                &asset,
                0,
                48_000,
                48_000,
                0.0,
                0.0,
            ),
            Err(DomainError::EmptyFrameRange { .. })
        ));
        assert!(matches!(
            Clip::new(
                ClipId::parse("550e8400-e29b-41d4-a716-446655440022").expect("clip id"),
                &asset,
                0,
                47_999,
                48_001,
                0.0,
                0.0,
            ),
            Err(DomainError::SourceRangeOutOfBounds { .. })
        ));
    }

    #[test]
    fn clip_gain_and_pan_stay_in_the_edit_contract() {
        let asset = asset();
        for gain_db in [-120.0, -6.0, 0.0, 24.0] {
            Clip::new(
                ClipId::parse("550e8400-e29b-41d4-a716-446655440030").expect("clip id"),
                &asset,
                0,
                0,
                1,
                gain_db,
                0.0,
            )
            .expect("valid gain");
        }
        assert!(matches!(
            Clip::new(
                ClipId::parse("550e8400-e29b-41d4-a716-446655440031").expect("clip id"),
                &asset,
                0,
                0,
                1,
                f64::NAN,
                0.0,
            ),
            Err(DomainError::InvalidGainDb { .. })
        ));
        assert!(matches!(
            Clip::new(
                ClipId::parse("550e8400-e29b-41d4-a716-446655440032").expect("clip id"),
                &asset,
                0,
                0,
                1,
                0.0,
                1.5,
            ),
            Err(DomainError::InvalidPan { pan: 1.5 })
        ));
    }

    #[test]
    fn tracks_reject_empty_names_and_duplicate_clip_ids() {
        assert!(matches!(
            Track::new(
                TrackId::parse("550e8400-e29b-41d4-a716-446655440040").expect("track id"),
                TrackKind::Sfx,
                " ",
            ),
            Err(DomainError::InvalidTrackName)
        ));

        let mut track = Track::new(
            TrackId::parse("550e8400-e29b-41d4-a716-446655440041").expect("track id"),
            TrackKind::Sfx,
            "SFX",
        )
        .expect("track");
        let first = clip(42);
        let duplicate = first.clone();
        track.add_clip(first).expect("first clip");
        assert_eq!(track.clip_count(), 1);
        assert!(matches!(
            track.add_clip(duplicate),
            Err(DomainError::DuplicateClipId { .. })
        ));
    }
}
