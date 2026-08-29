use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    AssetId, ClipId, DomainError, FrameCount, FramePosition, MAX_SAFE_FRAME,
    PROJECT_SAMPLE_RATE_HZ, ProjectId, RightsRecordId, TrackId,
};

pub const PROJECT_DOCUMENT_SCHEMA_VERSION: &str = "1.0.0";
const TIMELINE_UNIT: &str = "sample_frame";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct ProjectRevision(u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioSettings {
    sample_rate_hz: u32,
    timeline_unit: String,
}

/// JSON-compatible extension data without coupling the domain to a JSON adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExtensionValue {
    Null,
    Bool(bool),
    Integer(i64),
    Unsigned(u64),
    Number(f64),
    String(String),
    Array(Vec<Self>),
    Object(BTreeMap<String, Self>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectAssetKind {
    Source,
    Generated,
    Rendered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectAsset {
    asset_id: AssetId,
    kind: ProjectAssetKind,
    relative_path: String,
    media_sha256: String,
    rights_record_id: RightsRecordId,
    sample_rate_hz: u32,
    channels: u8,
    frame_count: FrameCount,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectClip {
    clip_id: ClipId,
    asset_id: AssetId,
    timeline_start_frame: FramePosition,
    source_start_frame: FramePosition,
    source_end_frame: FramePosition,
    gain_db: f64,
    pan: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectTrackKind {
    Sfx,
    Bgm,
    Dialogue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectTimeline {
    track_id: TrackId,
    kind: ProjectTrackKind,
    name: String,
    clips: Vec<ProjectClip>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDocument {
    schema_version: String,
    project_id: ProjectId,
    revision: ProjectRevision,
    display_name: String,
    saved_at: String,
    audio_settings: AudioSettings,
    assets: BTreeMap<AssetId, ProjectAsset>,
    timelines: Vec<ProjectTimeline>,
    characters: BTreeMap<String, ExtensionValue>,
    character_voice_assignments: Vec<ExtensionValue>,
    extensions: BTreeMap<String, ExtensionValue>,
}

impl ProjectRevision {
    pub fn new(value: u64) -> Result<Self, DomainError> {
        if value <= MAX_SAFE_FRAME {
            Ok(Self(value))
        } else {
            Err(DomainError::ProjectRevisionOverflow)
        }
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    fn next(self) -> Result<Self, DomainError> {
        Self::new(
            self.0
                .checked_add(1)
                .ok_or(DomainError::ProjectRevisionOverflow)?,
        )
    }
}

impl<'de> Deserialize<'de> for ProjectRevision {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(u64::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            sample_rate_hz: PROJECT_SAMPLE_RATE_HZ,
            timeline_unit: TIMELINE_UNIT.to_owned(),
        }
    }
}

impl AudioSettings {
    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub fn timeline_unit(&self) -> &str {
        &self.timeline_unit
    }

    fn validate(&self) -> Result<(), DomainError> {
        if self.sample_rate_hz != PROJECT_SAMPLE_RATE_HZ || self.timeline_unit != TIMELINE_UNIT {
            return Err(invalid(
                "audio_settings",
                "must use 48000 Hz integer sample frames",
            ));
        }
        Ok(())
    }
}

impl ProjectAsset {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        asset_id: AssetId,
        kind: ProjectAssetKind,
        relative_path: impl Into<String>,
        media_sha256: impl Into<String>,
        rights_record_id: RightsRecordId,
        channels: u8,
        frame_count: u64,
    ) -> Result<Self, DomainError> {
        let asset = Self {
            asset_id,
            kind,
            relative_path: relative_path.into(),
            media_sha256: media_sha256.into().to_ascii_lowercase(),
            rights_record_id,
            sample_rate_hz: PROJECT_SAMPLE_RATE_HZ,
            channels,
            frame_count: FrameCount::new(frame_count)?,
        };
        asset.validate()?;
        Ok(asset)
    }

    #[must_use]
    pub const fn asset_id(&self) -> &AssetId {
        &self.asset_id
    }

    #[must_use]
    pub const fn kind(&self) -> ProjectAssetKind {
        self.kind
    }

    #[must_use]
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    /// Returns the immutable media identity recorded by the authoritative ProjectDocument.
    #[must_use]
    pub fn media_sha256(&self) -> &str {
        &self.media_sha256
    }

    /// Returns the rights record identity bound to this ProjectDocument asset.
    #[must_use]
    pub const fn rights_record_id(&self) -> &RightsRecordId {
        &self.rights_record_id
    }

    /// Returns the fixed project sample rate recorded for this asset.
    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    /// Returns the bounded channel count recorded for this asset.
    #[must_use]
    pub const fn channels(&self) -> u8 {
        self.channels
    }

    /// Returns the immutable frame count recorded for this asset.
    #[must_use]
    pub const fn frame_count(&self) -> u64 {
        self.frame_count.get()
    }

    fn validate(&self) -> Result<(), DomainError> {
        if !is_relative_project_path(&self.relative_path) {
            return Err(invalid(
                "assets.relative_path",
                "must be a safe relative path",
            ));
        }
        if self.media_sha256.len() != 64
            || !self
                .media_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(invalid(
                "assets.media_sha256",
                "must contain exactly 64 hexadecimal characters",
            ));
        }
        if self.sample_rate_hz != PROJECT_SAMPLE_RATE_HZ {
            return Err(invalid("assets.sample_rate_hz", "must equal 48000"));
        }
        if !matches!(self.channels, 1 | 2) {
            return Err(invalid("assets.channels", "must be mono or stereo"));
        }
        Ok(())
    }
}

impl ProjectClip {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        clip_id: ClipId,
        asset_id: AssetId,
        timeline_start_frame: u64,
        source_start_frame: u64,
        source_end_frame: u64,
        gain_db: f64,
        pan: f64,
    ) -> Result<Self, DomainError> {
        let clip = Self {
            clip_id,
            asset_id,
            timeline_start_frame: FramePosition::new(timeline_start_frame)?,
            source_start_frame: FramePosition::new(source_start_frame)?,
            source_end_frame: FramePosition::new(source_end_frame)?,
            gain_db,
            pan,
        };
        clip.validate()?;
        Ok(clip)
    }

    fn validate(&self) -> Result<(), DomainError> {
        if self.source_end_frame <= self.source_start_frame {
            return Err(invalid(
                "timelines.clips.source_end_frame",
                "must be greater than source_start_frame",
            ));
        }
        if !self.gain_db.is_finite() || !(-120.0..=24.0).contains(&self.gain_db) {
            return Err(invalid(
                "timelines.clips.gain_db",
                "must be between -120 and 24",
            ));
        }
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            return Err(invalid("timelines.clips.pan", "must be between -1 and 1"));
        }
        Ok(())
    }
}

impl ProjectTimeline {
    pub fn new(
        track_id: TrackId,
        kind: ProjectTrackKind,
        name: impl Into<String>,
        clips: Vec<ProjectClip>,
    ) -> Result<Self, DomainError> {
        let timeline = Self {
            track_id,
            kind,
            name: name.into(),
            clips,
        };
        timeline.validate()?;
        Ok(timeline)
    }

    fn validate(&self) -> Result<(), DomainError> {
        if self.name.is_empty() || self.name.chars().count() > 120 {
            return Err(invalid(
                "timelines.name",
                "must contain 1 to 120 characters",
            ));
        }
        if self.clips.len() > 100_000 {
            return Err(invalid(
                "timelines.clips",
                "must contain at most 100000 clips",
            ));
        }
        for clip in &self.clips {
            clip.validate()?;
        }
        Ok(())
    }
}

impl ProjectDocument {
    pub fn empty(
        project_id: ProjectId,
        display_name: impl Into<String>,
        saved_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let document = Self {
            schema_version: PROJECT_DOCUMENT_SCHEMA_VERSION.to_owned(),
            project_id,
            revision: ProjectRevision::new(0)?,
            display_name: display_name.into(),
            saved_at: saved_at.into(),
            audio_settings: AudioSettings::default(),
            assets: BTreeMap::new(),
            timelines: Vec::new(),
            characters: BTreeMap::new(),
            character_voice_assignments: Vec::new(),
            extensions: BTreeMap::new(),
        };
        document.validate()?;
        Ok(document)
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if self.schema_version != PROJECT_DOCUMENT_SCHEMA_VERSION {
            return Err(invalid("schema_version", "unsupported schema version"));
        }
        if self.display_name.is_empty() || self.display_name.chars().count() > 120 {
            return Err(invalid("display_name", "must contain 1 to 120 characters"));
        }
        if !is_schema_timestamp(&self.saved_at) {
            return Err(invalid("saved_at", "must be an RFC 3339 timestamp"));
        }
        self.audio_settings.validate()?;
        for (asset_id, asset) in &self.assets {
            if asset_id != asset.asset_id() {
                return Err(invalid("assets", "map key must match asset_id"));
            }
            asset.validate()?;
        }
        if self.timelines.len() > 256 {
            return Err(invalid("timelines", "must contain at most 256 tracks"));
        }
        for timeline in &self.timelines {
            timeline.validate()?;
        }
        if !self.characters.is_empty() || !self.character_voice_assignments.is_empty() {
            return Err(invalid(
                "characters",
                "character voice data is reserved and must remain empty in Timbre 1.0",
            ));
        }
        for key in self.extensions.keys() {
            if !is_extension_key(key) {
                return Err(invalid("extensions", "contains an invalid extension key"));
            }
        }
        Ok(())
    }

    pub fn upsert_asset(
        &mut self,
        asset: ProjectAsset,
        saved_at: impl Into<String>,
    ) -> Result<bool, DomainError> {
        asset.validate()?;
        if self.assets.get(asset.asset_id()) == Some(&asset) {
            return Ok(false);
        }
        let saved_at = saved_at.into();
        validate_saved_at(&saved_at)?;
        self.revision = self.revision.next()?;
        self.saved_at = saved_at;
        self.assets.insert(asset.asset_id().clone(), asset);
        Ok(true)
    }

    pub fn set_extension(
        &mut self,
        key: impl Into<String>,
        value: ExtensionValue,
        saved_at: impl Into<String>,
    ) -> Result<bool, DomainError> {
        let key = key.into();
        if !is_extension_key(&key) {
            return Err(invalid("extensions", "contains an invalid extension key"));
        }
        if self.extensions.get(&key) == Some(&value) {
            return Ok(false);
        }
        let saved_at = saved_at.into();
        validate_saved_at(&saved_at)?;
        self.revision = self.revision.next()?;
        self.saved_at = saved_at;
        self.extensions.insert(key, value);
        Ok(true)
    }

    #[must_use]
    pub const fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    #[must_use]
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    #[must_use]
    pub const fn revision(&self) -> ProjectRevision {
        self.revision
    }

    #[must_use]
    pub fn assets(&self) -> &BTreeMap<AssetId, ProjectAsset> {
        &self.assets
    }

    #[must_use]
    pub fn extensions(&self) -> &BTreeMap<String, ExtensionValue> {
        &self.extensions
    }

    #[must_use]
    pub fn schema_version(&self) -> &str {
        &self.schema_version
    }

    #[must_use]
    pub const fn audio_settings(&self) -> &AudioSettings {
        &self.audio_settings
    }

    #[must_use]
    pub fn character_placeholders_are_empty(&self) -> bool {
        self.characters.is_empty() && self.character_voice_assignments.is_empty()
    }
}

fn validate_saved_at(saved_at: &str) -> Result<(), DomainError> {
    if is_schema_timestamp(saved_at) {
        Ok(())
    } else {
        Err(invalid("saved_at", "must be an RFC 3339 timestamp"))
    }
}

fn invalid(field: &str, message: &str) -> DomainError {
    DomainError::InvalidProjectDocument {
        field: field.to_owned(),
        message: message.to_owned(),
    }
}

fn is_relative_project_path(value: &str) -> bool {
    if value.is_empty()
        || value.len() > 1_024
        || value.starts_with('/')
        || value.contains(['\\', '<', '>', ':', '"', '|', '?', '*'])
        || (value.len() >= 2 && value.as_bytes()[1] == b':')
    {
        return false;
    }
    !value.split('/').any(|segment| segment == "..")
}

fn is_extension_key(value: &str) -> bool {
    let mut segments = value.split(['.', '-']);
    let Some(first) = segments.next() else {
        return false;
    };
    if first.is_empty()
        || !first
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        || !first.as_bytes()[0].is_ascii_lowercase()
    {
        return false;
    }
    let rest: Vec<_> = segments.collect();
    !rest.is_empty()
        && rest.iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn is_schema_timestamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || ![0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18]
            .into_iter()
            .all(|index| bytes.get(index).is_some_and(u8::is_ascii_digit))
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return false;
    }
    let suffix = &value[19..];
    if suffix == "Z" {
        return true;
    }
    if let Some(fraction) = suffix.strip_suffix('Z') {
        return valid_timestamp_fraction(fraction);
    }
    let offset_start = suffix.find(['+', '-']);
    let Some(offset_start) = offset_start else {
        return false;
    };
    let fraction = &suffix[..offset_start];
    if !valid_timestamp_fraction(fraction) {
        return false;
    }
    let offset = &suffix[offset_start..];
    offset.len() == 6
        && matches!(offset.as_bytes()[0], b'+' | b'-')
        && offset.as_bytes()[1..3].iter().all(u8::is_ascii_digit)
        && offset.as_bytes()[3] == b':'
        && offset.as_bytes()[4..6].iter().all(u8::is_ascii_digit)
}

fn valid_timestamp_fraction(value: &str) -> bool {
    value.is_empty()
        || (value.starts_with('.')
            && value.len() > 1
            && value[1..].bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use crate::{AssetId, DomainError, ProjectId, RightsRecordId};

    use super::{ExtensionValue, ProjectAsset, ProjectAssetKind, ProjectDocument, ProjectRevision};

    fn empty_document() -> ProjectDocument {
        ProjectDocument::empty(
            ProjectId::parse("550e8400-e29b-41d4-a716-446655440000").expect("project id"),
            "Untitled Project",
            "2026-08-02T12:00:00Z",
        )
        .expect("empty document")
    }

    #[test]
    fn empty_document_matches_schema_required_shape_and_voice_placeholders() {
        let document = empty_document();
        assert_eq!(document.schema_version(), "1.0.0");
        assert_eq!(document.audio_settings().sample_rate_hz(), 48_000);
        assert_eq!(document.audio_settings().timeline_unit(), "sample_frame");
        assert!(document.character_placeholders_are_empty());
        assert_eq!(document.revision().get(), 0);
    }

    #[test]
    fn mutations_advance_revision_monotonically_and_validate_assets() {
        let mut document = empty_document();
        document
            .set_extension(
                "timbre.generation",
                ExtensionValue::Object(std::collections::BTreeMap::new()),
                "2026-08-02T12:00:01Z",
            )
            .expect("extension");
        assert_eq!(document.revision().get(), 1);

        let asset = ProjectAsset::new(
            AssetId::parse("550e8400-e29b-41d4-a716-446655440001").expect("asset id"),
            ProjectAssetKind::Generated,
            "generated/chime.wav",
            "ab".repeat(32),
            RightsRecordId::parse("550e8400-e29b-41d4-a716-446655440002").expect("rights id"),
            2,
            48_000,
        )
        .expect("asset");
        document
            .upsert_asset(asset, "2026-08-02T12:00:02Z")
            .expect("upsert asset");
        assert_eq!(document.revision().get(), 2);
        assert_eq!(document.assets().len(), 1);

        assert!(matches!(
            ProjectAsset::new(
                AssetId::parse("550e8400-e29b-41d4-a716-446655440003").expect("asset id"),
                ProjectAssetKind::Generated,
                "../escape.wav",
                "ab".repeat(32),
                RightsRecordId::parse("550e8400-e29b-41d4-a716-446655440004").expect("rights id"),
                3,
                1,
            ),
            Err(DomainError::InvalidProjectDocument { .. })
        ));
    }

    #[test]
    fn revisions_cannot_exceed_the_json_safe_integer_range() {
        assert!(ProjectRevision::new(crate::MAX_SAFE_FRAME).is_ok());
        assert!(matches!(
            ProjectRevision::new(crate::MAX_SAFE_FRAME + 1),
            Err(DomainError::ProjectRevisionOverflow)
        ));
    }
}
