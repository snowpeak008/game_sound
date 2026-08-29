//! Authoritative local compiler for the frozen popular-music arrangement v2 contract.
//!
//! This module deliberately contains no worker, model, path, or transport knowledge.  Its
//! output is a deterministic arrangement intent and section plan that can be persisted before a
//! later layer decides whether an execution route is available.

use std::{
    collections::BTreeMap,
    fmt::{Display, Formatter},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{
    Deserialize, Serialize,
    de::{MapAccess, Visitor},
};
use serde_json::Value;
use timbre_domain::{
    AssetId, ExtensionValue, MAX_SAFE_FRAME, PROJECT_SAMPLE_RATE_HZ, ProjectDocument, ProjectId,
};

use crate::{
    ArrangementRouteRequestV1, ArtifactConflictPolicy, ArtifactDeliveryRequest,
    MusicExecutionAdmissionError, MusicExecutionAdmissionPort, MusicExecutionAdmissionV1,
    ProjectDocumentStoreCasOutcome, ProjectDocumentStorePort, ValidatedProjectDocument,
};

/// Deserializes a nullable contract field while preserving JSON Schema's distinction between an
/// explicit `null` and an omitted required property. Serde normally treats a missing `Option<T>`
/// as `None`; every use of this helper is a schema-required nullable field.
fn required_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

/// The frozen arrangement-contract version accepted by this compiler.
pub const ARRANGEMENT_CONTRACT_VERSION: &str = "1.0.0";
/// The versioned implementation identity included in all canonical fingerprints.
pub const ARRANGEMENT_COMPILER_VERSION: &str = "popular-music-arranger-v1";
/// The local lexical rule-set used for simple/advanced sparse-arrangement conflict detection.
pub const ARRANGEMENT_LEXICON_VERSION: &str = "arrangement-conflict-lexicon-v1";
/// The only Batch 2 route that may reach the current ACE single-mix adapter.
pub const ACE_SINGLE_MIX_CANDIDATE_ROUTE: &str = "ace_single_mix_candidate_v1";

const MAX_REQUEST_DESCRIPTION_CHARS: usize = 2_000;
const MAX_LYRICS_CHARS: usize = 12_000;
const MAX_MINIMAL_REASON_CHARS: usize = 500;
const MAX_TITLE_CHARS: usize = 120;
const MAX_SUMMARY_CHARS: usize = 500;
const MAX_SECTION_COUNT: usize = 64;
/// ProjectDocument extension key for the authoritative arrangement aggregate.
pub const MUSIC_ARRANGEMENT_EXTENSION_KEY: &str = "timbre.music-arrangement";
const PROJECT_DOCUMENT_CAS_RETRY_LIMIT: usize = 4;
/// Dispatch acknowledgement can see many concurrent recovery callers after a process restart.
/// It remains bounded, while being deliberately larger than initial aggregate creation retries.
const DISPATCH_ACK_CAS_RETRY_LIMIT: usize = 128;
/// Bounded so malformed/manual extension data cannot make rehydration unbounded.
pub const MAX_PERSISTED_ARRANGEMENT_RECORDS: usize = 1_024;

/// Product-facing mode.  There is intentionally no catch-all variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductMode {
    Simple,
    Advanced,
    Expert,
}

/// The seven frozen deterministic arrangement profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StyleProfileId {
    #[serde(rename = "rock-balanced-v1")]
    RockBalancedV1,
    #[serde(rename = "rnb-balanced-v1")]
    RnbBalancedV1,
    #[serde(rename = "folk-balanced-v1")]
    FolkBalancedV1,
    #[serde(rename = "rap-balanced-v1")]
    RapBalancedV1,
    #[serde(rename = "edm-balanced-v1")]
    EdmBalancedV1,
    #[serde(rename = "mainstream-pop-balanced-v1")]
    MainstreamPopBalancedV1,
    #[serde(rename = "pop-ballad-balanced-v1")]
    PopBalladBalancedV1,
}

impl StyleProfileId {
    /// Every frozen public Expert profile in a stable display/order projection.
    pub const ALL: [Self; 7] = [
        Self::RockBalancedV1,
        Self::RnbBalancedV1,
        Self::FolkBalancedV1,
        Self::RapBalancedV1,
        Self::EdmBalancedV1,
        Self::MainstreamPopBalancedV1,
        Self::PopBalladBalancedV1,
    ];

    const fn title(self) -> &'static str {
        match self {
            Self::RockBalancedV1 => "Rock",
            Self::RnbBalancedV1 => "R&B",
            Self::FolkBalancedV1 => "Folk",
            Self::RapBalancedV1 => "Rap",
            Self::EdmBalancedV1 => "EDM",
            Self::MainstreamPopBalancedV1 => "Mainstream Pop",
            Self::PopBalladBalancedV1 => "Pop Ballad",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityPolicy {
    ArrangementGuarded,
    CandidateOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderScope {
    FullSong,
    Section,
    Layer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DensityProfileId {
    #[serde(rename = "balanced-v1")]
    BalancedV1,
    #[serde(rename = "intentional-minimal-v1")]
    IntentionalMinimalV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangementRole {
    Rhythm,
    Bass,
    Harmony,
    MotifCountermelody,
    TextureSpace,
    TransitionFill,
}

impl ArrangementRole {
    const ALL: [Self; 6] = [
        Self::Rhythm,
        Self::Bass,
        Self::Harmony,
        Self::MotifCountermelody,
        Self::TextureSpace,
        Self::TransitionFill,
    ];
}

/// A section or layer target.  `role: null` is meaningful for a section target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderTarget {
    pub section_id: String,
    #[serde(deserialize_with = "required_nullable")]
    pub role: Option<ArrangementRole>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VocalPresence {
    Instrumental,
    LeadVocal,
    LeadDuet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VocalDelivery {
    Restrained,
    Intimate,
    Breathy,
    Clear,
    Powerful,
    Belting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VocalForegroundPriority {
    None,
    Low,
    Medium,
    High,
}

/// Explicit local vocal intent.  It is never inferred from text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VocalPerformance {
    pub presence: VocalPresence,
    #[serde(deserialize_with = "required_nullable")]
    pub delivery: Option<VocalDelivery>,
    pub foreground_priority: VocalForegroundPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tonic {
    #[serde(rename = "C")]
    C,
    #[serde(rename = "C#")]
    CSharp,
    #[serde(rename = "Db")]
    DFlat,
    #[serde(rename = "D")]
    D,
    #[serde(rename = "D#")]
    DSharp,
    #[serde(rename = "Eb")]
    EFlat,
    #[serde(rename = "E")]
    E,
    #[serde(rename = "F")]
    F,
    #[serde(rename = "F#")]
    FSharp,
    #[serde(rename = "Gb")]
    GFlat,
    #[serde(rename = "G")]
    G,
    #[serde(rename = "G#")]
    GSharp,
    #[serde(rename = "Ab")]
    AFlat,
    #[serde(rename = "A")]
    A,
    #[serde(rename = "A#")]
    ASharp,
    #[serde(rename = "Bb")]
    BFlat,
    #[serde(rename = "B")]
    B,
}

impl Tonic {
    const fn text(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::DFlat => "Db",
            Self::D => "D",
            Self::DSharp => "D#",
            Self::EFlat => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::GFlat => "Gb",
            Self::G => "G",
            Self::GSharp => "G#",
            Self::AFlat => "Ab",
            Self::A => "A",
            Self::ASharp => "A#",
            Self::BFlat => "Bb",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    const fn text(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeySignature {
    pub tonic: Tonic,
    pub mode: KeyMode,
}

impl KeySignature {
    #[must_use]
    pub fn canonical_text(&self) -> String {
        format!("{} {}", self.tonic.text(), self.mode.text())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    #[must_use]
    pub fn canonical_text(&self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    fn validate(
        &self,
        request: Option<&MusicGenerationRequestV2>,
    ) -> Result<(), MusicArrangementError> {
        if !(1..=16).contains(&self.numerator) || !matches!(self.denominator, 2 | 4 | 8 | 16) {
            return Err(error_for(
                request,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "advanced_controls.time_signature",
                "time signature numerator must be 1..16 and denominator must be 2, 4, 8, or 16",
            ));
        }
        Ok(())
    }
}

/// Bounded advanced-only controls. `guidance_milli` remains fixed point throughout hashing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvancedControls {
    pub steps: u16,
    pub guidance_milli: u32,
    #[serde(deserialize_with = "required_nullable")]
    pub bpm: Option<u16>,
    #[serde(deserialize_with = "required_nullable")]
    pub key_signature: Option<KeySignature>,
    pub time_signature: TimeSignature,
    pub lm_thinking: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceScope {
    None,
    TimbreOnly,
    VocalCharacter,
    Groove,
    Arrangement,
    FullAcoustic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceUse {
    #[serde(deserialize_with = "required_nullable")]
    pub asset_id: Option<String>,
    pub scope: ReferenceScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuralContrast {
    Sectional,
    Continuous,
    MinimalEvolving,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinalChorusLift {
    Required,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuralRequirements {
    pub required_structural_contrast: StructuralContrast,
    pub final_chorus_lift: FinalChorusLift,
}

/// The sole external/application v2 music request shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicGenerationRequestV2 {
    pub schema_version: String,
    pub request_id: String,
    pub project_id: String,
    pub product_mode: ProductMode,
    pub style_profile_id: StyleProfileId,
    pub quality_policy: QualityPolicy,
    pub render_scope: RenderScope,
    #[serde(deserialize_with = "required_nullable")]
    pub render_target: Option<RenderTarget>,
    pub density_profile_id: DensityProfileId,
    #[serde(deserialize_with = "required_nullable")]
    pub intentional_minimal_reason: Option<String>,
    pub vocal_performance: VocalPerformance,
    #[serde(deserialize_with = "required_nullable")]
    pub advanced_controls: Option<AdvancedControls>,
    pub arrangement_contract_version: String,
    pub duration_frames: u64,
    pub description: String,
    #[serde(deserialize_with = "required_nullable")]
    pub lyrics: Option<String>,
    pub reference_use: ReferenceUse,
    #[serde(deserialize_with = "required_nullable")]
    pub parent_candidate_sha256: Option<String>,
}

/// Strict, persisted orchestration metadata attached to a Batch 2 music submission.
///
/// This is deliberately distinct from the legacy camelCase controller DTO.  It is part of the
/// private snake_case arrangement envelope, is hash-bound to the durable outbox record, and is
/// never reconstructed from an in-memory side map after restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementOrchestrationContextV1 {
    schema_version: String,
    #[serde(deserialize_with = "required_nullable")]
    workflow_id: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    delivery: Option<MusicArrangementDeliveryV1>,
}

/// A strict snake_case delivery address retained inside the arrangement aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementDeliveryV1 {
    schema_version: String,
    root_id: String,
    relative_path: String,
    conflict_policy: MusicArrangementDeliveryConflictPolicyV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicArrangementDeliveryConflictPolicyV1 {
    Fail,
    Replace,
}

impl MusicArrangementOrchestrationContextV1 {
    /// Builds the only persisted context form accepted by the Batch 2 entry facade.
    ///
    /// The registered-root check is intentionally performed by the injected delivery-admission
    /// port before the initial pending CAS.  This constructor validates only the untrusted
    /// shape, so application code remains independent of infrastructure paths.
    pub fn new(
        workflow_id: Option<String>,
        delivery: Option<MusicArrangementDeliveryV1>,
    ) -> Result<Self, MusicArrangementError> {
        let context = Self {
            schema_version: "1.0.0".to_owned(),
            workflow_id,
            delivery,
        };
        context.validate()?;
        Ok(context)
    }

    #[must_use]
    pub fn workflow_id(&self) -> Option<&str> {
        self.workflow_id.as_deref()
    }

    #[must_use]
    pub fn delivery(&self) -> Option<&MusicArrangementDeliveryV1> {
        self.delivery.as_ref()
    }

    /// Converts the hash-bound persisted delivery projection into the legacy execution DTO only
    /// at the dispatcher boundary.
    #[must_use]
    pub fn artifact_delivery_request(&self) -> Option<ArtifactDeliveryRequest> {
        self.delivery
            .as_ref()
            .map(MusicArrangementDeliveryV1::artifact_delivery_request)
    }

    pub fn validate(&self) -> Result<(), MusicArrangementError> {
        if self.schema_version != "1.0.0" {
            return Err(error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "orchestration_context.schema_version",
                "orchestration context schema_version must be 1.0.0",
            ));
        }
        if let Some(workflow_id) = &self.workflow_id {
            if !is_safe_orchestration_identifier(workflow_id, 128) {
                return Err(error_for(
                    None,
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "orchestration_context.workflow_id",
                    "workflow_id must be a 1..=128 byte ASCII orchestration identifier",
                ));
            }
        }
        if let Some(delivery) = &self.delivery {
            delivery.validate()?;
        }
        Ok(())
    }
}

impl MusicArrangementDeliveryV1 {
    /// Builds a strict delivery projection.  The root itself is admitted separately against the
    /// production delivery authority before persistence.
    pub fn new(
        root_id: impl Into<String>,
        relative_path: impl Into<String>,
        conflict_policy: MusicArrangementDeliveryConflictPolicyV1,
    ) -> Result<Self, MusicArrangementError> {
        let delivery = Self {
            schema_version: "1.0.0".to_owned(),
            root_id: root_id.into(),
            relative_path: relative_path.into(),
            conflict_policy,
        };
        delivery.validate()?;
        Ok(delivery)
    }

    #[must_use]
    pub fn root_id(&self) -> &str {
        &self.root_id
    }

    #[must_use]
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    #[must_use]
    pub const fn conflict_policy(&self) -> MusicArrangementDeliveryConflictPolicyV1 {
        self.conflict_policy
    }

    #[must_use]
    pub fn artifact_delivery_request(&self) -> ArtifactDeliveryRequest {
        ArtifactDeliveryRequest {
            root_id: self.root_id.clone(),
            relative_path: self.relative_path.clone(),
            conflict_policy: match self.conflict_policy {
                MusicArrangementDeliveryConflictPolicyV1::Fail => ArtifactConflictPolicy::Fail,
                MusicArrangementDeliveryConflictPolicyV1::Replace => {
                    ArtifactConflictPolicy::Replace
                }
            },
        }
    }

    pub fn validate(&self) -> Result<(), MusicArrangementError> {
        if self.schema_version != "1.0.0" {
            return Err(error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "orchestration_context.delivery.schema_version",
                "delivery schema_version must be 1.0.0",
            ));
        }
        self.artifact_delivery_request().validate().map_err(|_| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "orchestration_context.delivery",
                "delivery must use a safe registered-root relative .wav address",
            )
        })
    }
}

/// Product-normalized arrangement intent.  It intentionally has no advanced-controls field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementIntentV1 {
    pub schema_version: String,
    pub intent_id: String,
    pub product_mode: ProductMode,
    pub style_profile_id: StyleProfileId,
    pub quality_policy: QualityPolicy,
    pub render_scope: RenderScope,
    #[serde(deserialize_with = "required_nullable")]
    pub render_target: Option<RenderTarget>,
    pub density_profile_id: DensityProfileId,
    #[serde(deserialize_with = "required_nullable")]
    pub intentional_minimal_reason: Option<String>,
    pub vocal_performance: VocalPerformance,
    pub structural_requirements: StructuralRequirements,
    pub reference_use: ReferenceUse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionFunction {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    FinalChorus,
    Bridge,
    Breakdown,
    Outro,
    Transition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DensityBand {
    Minimal,
    Low,
    Medium,
    High,
    Peak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastFromPrevious {
    OpeningStatement,
    RoleEntry,
    RoleExit,
    RhythmSubdivisionChange,
    HarmonyExpansion,
    MotifVariation,
    TextureChange,
    SpaceChange,
    TransitionFillChange,
    Breakdown,
    ReturnLift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RolePresence {
    Absent,
    Enter,
    Continue,
    Thin,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleActivity {
    None,
    Sparse,
    Supporting,
    Active,
    Featured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleRegister {
    Sub,
    Low,
    LowMid,
    Mid,
    HighMid,
    High,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForegroundRole {
    None,
    Background,
    Support,
    Counterpoint,
    Lead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryMethod {
    None,
    Cut,
    Pickup,
    FadeIn,
    FilterOpen,
    LayerIn,
    FillIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitMethod {
    None,
    Cut,
    FadeOut,
    FilterClose,
    LayerOut,
    Tail,
    FillOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleContract {
    pub presence: RolePresence,
    pub activity: RoleActivity,
    pub register: RoleRegister,
    pub foreground_role: ForegroundRole,
    pub entry_method: EntryMethod,
    pub exit_method: ExitMethod,
}

impl RoleContract {
    const fn is_active(&self) -> bool {
        !matches!(self.presence, RolePresence::Absent)
            && !matches!(self.activity, RoleActivity::None)
    }

    const fn is_exit_or_thin(&self) -> bool {
        matches!(self.presence, RolePresence::Thin | RolePresence::Exit)
            || !matches!(self.exit_method, ExitMethod::None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionRoles {
    pub rhythm: RoleContract,
    pub bass: RoleContract,
    pub harmony: RoleContract,
    pub motif_countermelody: RoleContract,
    pub texture_space: RoleContract,
    pub transition_fill: RoleContract,
}

impl SectionRoles {
    fn all(&self) -> [(&ArrangementRole, &RoleContract); 6] {
        // Constants make the returned references valid without allocating a map.
        const RHYTHM: ArrangementRole = ArrangementRole::Rhythm;
        const BASS: ArrangementRole = ArrangementRole::Bass;
        const HARMONY: ArrangementRole = ArrangementRole::Harmony;
        const MOTIF: ArrangementRole = ArrangementRole::MotifCountermelody;
        const TEXTURE: ArrangementRole = ArrangementRole::TextureSpace;
        const FILL: ArrangementRole = ArrangementRole::TransitionFill;
        [
            (&RHYTHM, &self.rhythm),
            (&BASS, &self.bass),
            (&HARMONY, &self.harmony),
            (&MOTIF, &self.motif_countermelody),
            (&TEXTURE, &self.texture_space),
            (&FILL, &self.transition_fill),
        ]
    }

    fn get(&self, role: ArrangementRole) -> &RoleContract {
        match role {
            ArrangementRole::Rhythm => &self.rhythm,
            ArrangementRole::Bass => &self.bass,
            ArrangementRole::Harmony => &self.harmony,
            ArrangementRole::MotifCountermelody => &self.motif_countermelody,
            ArrangementRole::TextureSpace => &self.texture_space,
            ArrangementRole::TransitionFill => &self.transition_fill,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidrangeOccupancy {
    Minimal,
    Guarded,
    Moderate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VocalSpaceBudget {
    pub lead_vocal_present: bool,
    pub center_image_reserved: bool,
    pub midrange_occupancy: MidrangeOccupancy,
    pub max_foreground_roles: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    Fill,
    Drop,
    Pickup,
    Tail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionWindow {
    pub kind: TransitionKind,
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifRelationship {
    Introduced,
    Restated,
    Varied,
    Answered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotifRef {
    pub motif_id: String,
    pub relationship: MotifRelationship,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservableEvidenceType {
    WorkerEventManifest,
    AudioProxy,
    ManualReviewRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservableEvidenceStatus {
    Planned,
    Observable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedObservableEvidence {
    pub role: ArrangementRole,
    pub evidence_type: ObservableEvidenceType,
    pub status: ObservableEvidenceStatus,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementIntentRef {
    pub intent_id: String,
    pub canonical_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementSectionV1 {
    pub section_id: String,
    pub section_function: SectionFunction,
    pub start_frame: u64,
    pub end_frame: u64,
    pub density_band: DensityBand,
    pub active_role_floor: u8,
    pub active_role_ceiling: u8,
    pub contrast_from_previous: ContrastFromPrevious,
    pub roles: SectionRoles,
    pub vocal_space_budget: VocalSpaceBudget,
    pub transition_windows: Vec<TransitionWindow>,
    pub motif_refs: Vec<MotifRef>,
    pub expected_observable_evidence: Vec<ExpectedObservableEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionArrangementPlanV1 {
    pub schema_version: String,
    pub plan_id: String,
    pub arrangement_intent_ref: ArrangementIntentRef,
    pub compiler_version: String,
    pub sample_rate_hz: u32,
    pub sections: Vec<ArrangementSectionV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicQualityStatus {
    Planned,
    RenderedPendingProxy,
    ProxyRejectedNeedsRemediation,
    ProxyInconclusivePendingHumanReview,
    ProxyPassedPendingHumanReview,
    UserSkippedCandidate,
    HumanAcceptedForProject,
    HumanAcceptedWithProxyWarning,
    SourceQuality90Candidate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateLineage {
    pub attempt_id: String,
    pub attempt_number: u64,
    pub seed: u64,
    #[serde(deserialize_with = "required_nullable")]
    pub parent_candidate_sha256: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub supersedes_candidate_sha256: Option<String>,
    pub prior_candidates_retained: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyStatus {
    NotRun,
    Rejected,
    Inconclusive,
    Passed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProxyDisposition {
    pub status: ProxyStatus,
    #[serde(deserialize_with = "required_nullable")]
    pub analyzer_version: Option<String>,
    pub warning_codes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HumanReviewer {
    pub kind: HumanReviewerKind,
    pub reviewer_id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HumanReviewerKind {
    #[serde(rename = "human")]
    Human,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceQualityReviewReference {
    pub review_aggregate_schema_id: String,
    pub review_aggregate_schema_version: String,
    pub review_pack_sha256: String,
    pub review_aggregate_sha256: String,
    pub candidate_blind_label: String,
    pub review_record_schema_id: String,
    pub review_record_schema_version: String,
    pub review_record_sha256s: Vec<String>,
}

/// The complete schema DTO. Normal generation only uses [`Self::planned`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicQualityDispositionV1 {
    schema_version: String,
    disposition_id: String,
    candidate_id: String,
    candidate_sha256: Option<String>,
    arrangement_intent_sha256: String,
    status: MusicQualityStatus,
    candidate_lineage: CandidateLineage,
    proxy: ProxyDisposition,
    reviewer: Option<HumanReviewer>,
    listened_complete: bool,
    source_quality_review: Option<SourceQualityReviewReference>,
}

impl MusicQualityDispositionV1 {
    fn planned(
        identity: &LocalAttemptIdentity,
        intent_sha256: String,
        parent_candidate_sha256: Option<String>,
    ) -> Self {
        Self {
            schema_version: "1.0.0".to_owned(),
            disposition_id: format!(
                "music-disposition-{}",
                suffix_from_hash(&sha256_hex(
                    format!("{}:{}", identity.candidate_id, intent_sha256).as_bytes(),
                )),
            ),
            candidate_id: identity.candidate_id.clone(),
            candidate_sha256: None,
            arrangement_intent_sha256: intent_sha256,
            status: MusicQualityStatus::Planned,
            candidate_lineage: CandidateLineage {
                attempt_id: identity.attempt_id.clone(),
                attempt_number: identity.attempt_number,
                seed: identity.seed,
                parent_candidate_sha256: parent_candidate_sha256.clone(),
                supersedes_candidate_sha256: parent_candidate_sha256,
                prior_candidates_retained: true,
            },
            proxy: ProxyDisposition {
                status: ProxyStatus::NotRun,
                analyzer_version: None,
                warning_codes: Vec::new(),
            },
            reviewer: None,
            listened_complete: false,
            source_quality_review: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicalFormV2 {
    pub bpm_start: u16,
    pub bpm_end: u16,
    pub key_center: String,
    pub time_signature: String,
    pub target_duration_frames: u64,
    pub instrumental: bool,
}

/// Typed v2 aggregate held in the ProjectDocument extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicDesignPlanV2 {
    schema_version: String,
    plan_id: String,
    project_id: String,
    title: String,
    summary: String,
    musical_form: MusicalFormV2,
    plan_sha256: String,
    arrangement_intent: ArrangementIntentV1,
    section_arrangement_plan: SectionArrangementPlanV1,
    generation_request: MusicGenerationRequestV2,
    initial_quality_disposition: MusicQualityDispositionV1,
}

/// Fully resolved local controls. These are deliberately internal, but are persisted in a
/// hash-linked record so null/default resolution is never ambiguous after restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedRenderControlsV1 {
    pub schema_version: String,
    pub steps: u16,
    pub guidance_milli: u32,
    pub bpm: u16,
    pub key_signature: KeySignature,
    pub time_signature: TimeSignature,
    pub lm_thinking: bool,
    pub instrumental: bool,
}

/// Result of the pure compiler before local candidate identity is assigned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompiledArrangement {
    pub arrangement_intent: ArrangementIntentV1,
    pub arrangement_intent_sha256: String,
    pub section_arrangement_plan: SectionArrangementPlanV1,
    pub musical_form: MusicalFormV2,
    pub resolved_render_controls: ResolvedRenderControlsV1,
    pub canonical_plan_sha256: String,
}

/// Local-only identity that is intentionally absent from the external request DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalAttemptIdentity {
    pub attempt_id: String,
    pub attempt_number: u64,
    pub candidate_id: String,
    pub seed: u64,
}

/// Stable error tags: callers must inspect these rather than parse display messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MusicArrangementErrorCode {
    ArrangementPlanInvalid,
    ArrangementProfileUnsupported,
    ArrangementIntentConflict,
    ArrangementPolicyNotAllowed,
    ArrangementScopeNotAllowed,
    ArrangementRouteUnavailable,
    ReferenceAssetNotFound,
    ReferenceRightsUnavailable,
    ReferenceScopeNotApproved,
    ReferenceRouteUnsupported,
    ReferenceIntegrityMismatch,
    ReferencePathUnsafe,
    ArrangementContractVersionUnsupported,
    ArrangementDispatchPending,
    ArrangementDispatchConflict,
    ProjectDocumentPersistenceFailed,
}

impl MusicArrangementErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ArrangementPlanInvalid => "ARRANGEMENT_PLAN_INVALID",
            Self::ArrangementProfileUnsupported => "ARRANGEMENT_PROFILE_UNSUPPORTED",
            Self::ArrangementIntentConflict => "ARRANGEMENT_INTENT_CONFLICT",
            Self::ArrangementPolicyNotAllowed => "ARRANGEMENT_POLICY_NOT_ALLOWED",
            Self::ArrangementScopeNotAllowed => "ARRANGEMENT_SCOPE_NOT_ALLOWED",
            Self::ArrangementRouteUnavailable => "ARRANGEMENT_ROUTE_UNAVAILABLE",
            Self::ReferenceAssetNotFound => "REFERENCE_ASSET_NOT_FOUND",
            Self::ReferenceRightsUnavailable => "REFERENCE_RIGHTS_UNAVAILABLE",
            Self::ReferenceScopeNotApproved => "REFERENCE_SCOPE_NOT_APPROVED",
            Self::ReferenceRouteUnsupported => "REFERENCE_ROUTE_UNSUPPORTED",
            Self::ReferenceIntegrityMismatch => "REFERENCE_INTEGRITY_MISMATCH",
            Self::ReferencePathUnsafe => "REFERENCE_PATH_UNSAFE",
            Self::ArrangementContractVersionUnsupported => {
                "ARRANGEMENT_CONTRACT_VERSION_UNSUPPORTED"
            }
            Self::ArrangementDispatchPending => "ARRANGEMENT_DISPATCH_PENDING",
            Self::ArrangementDispatchConflict => "ARRANGEMENT_DISPATCH_CONFLICT",
            Self::ProjectDocumentPersistenceFailed => "PROJECT_DOCUMENT_PERSISTENCE_FAILED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementErrorMetadata {
    pub profile_id: Option<StyleProfileId>,
    pub product_mode: Option<ProductMode>,
    pub quality_policy: Option<QualityPolicy>,
    pub render_scope: Option<RenderScope>,
    pub route: Option<String>,
    pub reference_scope: Option<ReferenceScope>,
    pub asset_id: Option<String>,
    pub field: String,
    pub guidance: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicArrangementError {
    pub code: MusicArrangementErrorCode,
    pub metadata: MusicArrangementErrorMetadata,
}

impl MusicArrangementError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        self.code.as_str()
    }

    /// Creates the stable Batch 2 fail-closed route error while retaining all request metadata
    /// required by IPC and MCP clients.
    #[must_use]
    pub fn route_unavailable(
        request: &MusicGenerationRequestV2,
        route: impl Into<String>,
        guidance: impl Into<String>,
    ) -> Self {
        let mut error = error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementRouteUnavailable,
            "execution_route",
            guidance,
        );
        error.metadata.route = Some(route.into());
        error
    }

    /// Creates a typed local-contract failure for an entry-facade-only invariant.
    #[must_use]
    pub fn plan_invalid(
        request: &MusicGenerationRequestV2,
        field: impl Into<String>,
        guidance: impl Into<String>,
    ) -> Self {
        error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            field,
            guidance,
        )
    }

    /// Creates a bounded reference admission failure without opening, exposing, or persisting a
    /// filesystem path.  The caller supplies only trusted request/projection identity facts.
    #[must_use]
    pub fn reference_failure(
        request: &MusicGenerationRequestV2,
        code: MusicArrangementErrorCode,
        field: impl Into<String>,
        guidance: impl Into<String>,
    ) -> Self {
        debug_assert!(matches!(
            code,
            MusicArrangementErrorCode::ReferenceAssetNotFound
                | MusicArrangementErrorCode::ReferenceRightsUnavailable
                | MusicArrangementErrorCode::ReferenceScopeNotApproved
                | MusicArrangementErrorCode::ReferenceRouteUnsupported
                | MusicArrangementErrorCode::ReferenceIntegrityMismatch
                | MusicArrangementErrorCode::ReferencePathUnsafe
        ));
        let mut error = error_for(Some(request), code, field, guidance);
        error.metadata.reference_scope = Some(request.reference_use.scope);
        error.metadata.asset_id = request.reference_use.asset_id.clone();
        error
    }
}

impl Display for MusicArrangementError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}: {} ({})",
            self.code.as_str(),
            self.metadata.guidance,
            self.metadata.field
        )
    }
}

impl std::error::Error for MusicArrangementError {}

fn error_for(
    request: Option<&MusicGenerationRequestV2>,
    code: MusicArrangementErrorCode,
    field: impl Into<String>,
    guidance: impl Into<String>,
) -> MusicArrangementError {
    MusicArrangementError {
        code,
        metadata: MusicArrangementErrorMetadata {
            profile_id: request.map(|value| value.style_profile_id),
            product_mode: request.map(|value| value.product_mode),
            quality_policy: request.map(|value| value.quality_policy),
            render_scope: request.map(|value| value.render_scope),
            route: None,
            reference_scope: request.map(|value| value.reference_use.scope),
            asset_id: request.and_then(|value| value.reference_use.asset_id.clone()),
            field: field.into(),
            guidance: guidance.into(),
        },
    }
}

impl MusicGenerationRequestV2 {
    /// Validates all schema-expressible and application mode constraints before compilation.
    pub fn validate(&self) -> Result<(), MusicArrangementError> {
        if self.schema_version != "2.0.0" {
            return Err(error_for(
                Some(self),
                MusicArrangementErrorCode::ArrangementContractVersionUnsupported,
                "schema_version",
                "music request schema_version must be 2.0.0",
            ));
        }
        if self.arrangement_contract_version != ARRANGEMENT_CONTRACT_VERSION {
            return Err(error_for(
                Some(self),
                MusicArrangementErrorCode::ArrangementContractVersionUnsupported,
                "arrangement_contract_version",
                "arrangement contract version is not supported",
            ));
        }
        if !matches_prefixed_hex_id(&self.request_id, "music-request-v2-") {
            return Err(error_for(
                Some(self),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "request_id",
                "request_id must be music-request-v2 followed by 16 lowercase hexadecimal characters",
            ));
        }
        if ProjectId::parse(&self.project_id).is_err() {
            return Err(error_for(
                Some(self),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "project_id",
                "project_id must be a supported UUID",
            ));
        }
        if self.duration_frames == 0 || self.duration_frames > MAX_SAFE_FRAME {
            return Err(error_for(
                Some(self),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "duration_frames",
                "duration_frames must be a positive cross-language safe integer",
            ));
        }
        validate_text(
            Some(self),
            "description",
            &self.description,
            MAX_REQUEST_DESCRIPTION_CHARS,
        )?;
        if let Some(lyrics) = &self.lyrics {
            validate_text(Some(self), "lyrics", lyrics, MAX_LYRICS_CHARS)?;
        }
        validate_render_target(Some(self), self.render_scope, self.render_target.as_ref())?;
        validate_reference_use(Some(self), &self.reference_use)?;
        if let Some(parent) = &self.parent_candidate_sha256
            && !is_lower_sha256(parent)
        {
            return Err(error_for(
                Some(self),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "parent_candidate_sha256",
                "parent_candidate_sha256 must be a lowercase SHA-256",
            ));
        }
        validate_vocal_performance(Some(self), &self.vocal_performance)?;
        validate_mode_permissions(self)?;
        Ok(())
    }
}

impl ArrangementIntentV1 {
    pub fn validate(&self) -> Result<(), MusicArrangementError> {
        if self.schema_version != "1.0.0" {
            return Err(error_for(
                None,
                MusicArrangementErrorCode::ArrangementContractVersionUnsupported,
                "intent.schema_version",
                "arrangement intent schema_version must be 1.0.0",
            ));
        }
        if !matches_prefixed_hex_id(&self.intent_id, "arrangement-intent-") {
            return Err(error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "intent_id",
                "intent_id must be arrangement-intent followed by 16 lowercase hexadecimal characters",
            ));
        }
        let request_projection = MusicGenerationRequestV2 {
            schema_version: "2.0.0".to_owned(),
            request_id: "music-request-v2-0000000000000000".to_owned(),
            project_id: "550e8400-e29b-41d4-a716-446655440000".to_owned(),
            product_mode: self.product_mode,
            style_profile_id: self.style_profile_id,
            quality_policy: self.quality_policy,
            render_scope: self.render_scope,
            render_target: self.render_target.clone(),
            density_profile_id: self.density_profile_id,
            intentional_minimal_reason: self.intentional_minimal_reason.clone(),
            vocal_performance: self.vocal_performance.clone(),
            advanced_controls: if self.product_mode == ProductMode::Advanced {
                Some(default_advanced_controls(
                    self.style_profile_id,
                    &self.vocal_performance,
                ))
            } else {
                None
            },
            arrangement_contract_version: ARRANGEMENT_CONTRACT_VERSION.to_owned(),
            duration_frames: 1,
            description: "intent validation projection".to_owned(),
            lyrics: None,
            reference_use: self.reference_use.clone(),
            parent_candidate_sha256: None,
        };
        validate_render_target(
            Some(&request_projection),
            self.render_scope,
            self.render_target.as_ref(),
        )?;
        validate_reference_use(Some(&request_projection), &self.reference_use)?;
        validate_vocal_performance(Some(&request_projection), &self.vocal_performance)?;
        validate_mode_permissions(&request_projection)?;
        let expected_structural_contrast = match self.density_profile_id {
            DensityProfileId::BalancedV1 => StructuralContrast::Sectional,
            DensityProfileId::IntentionalMinimalV1 => StructuralContrast::MinimalEvolving,
        };
        if self.structural_requirements.required_structural_contrast != expected_structural_contrast
            || self.structural_requirements.final_chorus_lift != FinalChorusLift::Required
        {
            return Err(error_for(
                Some(&request_projection),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "structural_requirements",
                "structural requirements must be the deterministic density-profile projection",
            ));
        }
        match self.density_profile_id {
            DensityProfileId::BalancedV1 if self.intentional_minimal_reason.is_some() => {
                Err(error_for(
                    Some(&request_projection),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "intentional_minimal_reason",
                    "balanced-v1 must not carry an intentional minimal reason",
                ))
            }
            DensityProfileId::IntentionalMinimalV1
                if self
                    .intentional_minimal_reason
                    .as_ref()
                    .is_none_or(|reason| {
                        reason.is_empty() || reason.chars().count() > MAX_MINIMAL_REASON_CHARS
                    }) =>
            {
                Err(error_for(
                    Some(&request_projection),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "intentional_minimal_reason",
                    "intentional-minimal-v1 requires a non-empty bounded reason",
                ))
            }
            _ => Ok(()),
        }
    }
}

fn validate_mode_permissions(
    request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    let simple_or_advanced = matches!(
        request.product_mode,
        ProductMode::Simple | ProductMode::Advanced
    );
    if simple_or_advanced {
        if request.quality_policy != QualityPolicy::ArrangementGuarded {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPolicyNotAllowed,
                "quality_policy",
                "simple and advanced mode require arrangement_guarded",
            ));
        }
        if request.render_scope != RenderScope::FullSong {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementScopeNotAllowed,
                "render_scope",
                "simple and advanced mode require full_song",
            ));
        }
        if request.density_profile_id != DensityProfileId::BalancedV1 {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPolicyNotAllowed,
                "density_profile_id",
                "simple and advanced mode require balanced-v1",
            ));
        }
        if request.intentional_minimal_reason.is_some() {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPolicyNotAllowed,
                "intentional_minimal_reason",
                "simple and advanced mode cannot request intentional minimal density",
            ));
        }
    }
    if request.product_mode == ProductMode::Expert
        && request.quality_policy == QualityPolicy::ArrangementGuarded
        && request.render_scope != RenderScope::FullSong
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementScopeNotAllowed,
            "render_scope",
            "expert arrangement_guarded requests require full_song",
        ));
    }
    if request.density_profile_id == DensityProfileId::IntentionalMinimalV1 {
        if request.product_mode != ProductMode::Expert {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPolicyNotAllowed,
                "density_profile_id",
                "intentional-minimal-v1 is expert-only",
            ));
        }
        match &request.intentional_minimal_reason {
            Some(reason)
                if !reason.is_empty() && reason.chars().count() <= MAX_MINIMAL_REASON_CHARS => {}
            _ => {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "intentional_minimal_reason",
                    "intentional-minimal-v1 requires a non-empty bounded reason",
                ));
            }
        }
    } else if request.intentional_minimal_reason.is_some() {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "intentional_minimal_reason",
            "balanced-v1 requires intentional_minimal_reason to be null",
        ));
    }
    match (request.product_mode, request.advanced_controls.as_ref()) {
        (ProductMode::Advanced, Some(controls)) => validate_advanced_controls(request, controls),
        (ProductMode::Advanced, None) => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "advanced_controls",
            "advanced mode requires bounded advanced_controls",
        )),
        (ProductMode::Simple | ProductMode::Expert, None) => Ok(()),
        (ProductMode::Simple | ProductMode::Expert, Some(_)) => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPolicyNotAllowed,
            "advanced_controls",
            "advanced_controls must be null outside advanced mode",
        )),
    }
}

fn validate_advanced_controls(
    request: &MusicGenerationRequestV2,
    controls: &AdvancedControls,
) -> Result<(), MusicArrangementError> {
    if !(1..=200).contains(&controls.steps) {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "advanced_controls.steps",
            "steps must be in 1..=200",
        ));
    }
    if controls.guidance_milli > 30_000 {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "advanced_controls.guidance_milli",
            "guidance_milli must be in 0..=30000",
        ));
    }
    if controls.bpm.is_some_and(|bpm| !(30..=300).contains(&bpm)) {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "advanced_controls.bpm",
            "bpm must be null or in 30..=300",
        ));
    }
    controls.time_signature.validate(Some(request))?;
    if request.vocal_performance.presence != VocalPresence::Instrumental && !controls.lm_thinking {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "advanced_controls.lm_thinking",
            "vocal advanced requests require lm_thinking=true",
        ));
    }
    Ok(())
}

fn validate_render_target(
    request: Option<&MusicGenerationRequestV2>,
    scope: RenderScope,
    target: Option<&RenderTarget>,
) -> Result<(), MusicArrangementError> {
    match (scope, target) {
        (RenderScope::FullSong, None) => Ok(()),
        (RenderScope::FullSong, Some(_)) => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementScopeNotAllowed,
            "render_target",
            "full_song requires render_target=null",
        )),
        (
            RenderScope::Section,
            Some(RenderTarget {
                section_id,
                role: None,
            }),
        ) if is_safe_section_id(section_id) => Ok(()),
        (RenderScope::Section, _) => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementScopeNotAllowed,
            "render_target",
            "section requires a safe section_id and role=null",
        )),
        (
            RenderScope::Layer,
            Some(RenderTarget {
                section_id,
                role: Some(_),
            }),
        ) if is_safe_section_id(section_id) => Ok(()),
        (RenderScope::Layer, _) => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementScopeNotAllowed,
            "render_target",
            "layer requires a safe section_id and one frozen arrangement role",
        )),
    }
}

fn validate_reference_use(
    request: Option<&MusicGenerationRequestV2>,
    reference: &ReferenceUse,
) -> Result<(), MusicArrangementError> {
    match (&reference.scope, &reference.asset_id) {
        (ReferenceScope::None, None) => Ok(()),
        (ReferenceScope::None, Some(_)) => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "reference_use.asset_id",
            "reference scope none requires asset_id=null",
        )),
        (_, Some(asset_id)) if AssetId::parse(asset_id).is_ok() => Ok(()),
        (_, _) => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "reference_use.asset_id",
            "non-none reference scope requires an asset UUID",
        )),
    }
}

fn validate_vocal_performance(
    request: Option<&MusicGenerationRequestV2>,
    vocal: &VocalPerformance,
) -> Result<(), MusicArrangementError> {
    match (vocal.presence, vocal.delivery, vocal.foreground_priority) {
        (VocalPresence::Instrumental, None, VocalForegroundPriority::None) => Ok(()),
        (VocalPresence::Instrumental, _, _) => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "vocal_performance",
            "instrumental requires delivery=null and foreground_priority=none",
        )),
        (
            VocalPresence::LeadVocal | VocalPresence::LeadDuet,
            Some(_),
            VocalForegroundPriority::Low
            | VocalForegroundPriority::Medium
            | VocalForegroundPriority::High,
        ) => Ok(()),
        _ => Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "vocal_performance",
            "vocal requests require a frozen delivery and low, medium, or high foreground priority",
        )),
    }
}

fn validate_text(
    request: Option<&MusicGenerationRequestV2>,
    field: &'static str,
    value: &str,
    maximum: usize,
) -> Result<(), MusicArrangementError> {
    if value.is_empty() || value.chars().count() > maximum {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            field,
            format!("{field} must contain 1..={maximum} Unicode scalar values"),
        ));
    }
    Ok(())
}

/// A pure, deterministic compiler. It has no clock, random source, or worker dependency.
#[derive(Debug, Clone)]
pub struct ArrangementCompiler {
    compiler_version: String,
    lexicon_version: String,
}

impl Default for ArrangementCompiler {
    fn default() -> Self {
        Self {
            compiler_version: ARRANGEMENT_COMPILER_VERSION.to_owned(),
            lexicon_version: ARRANGEMENT_LEXICON_VERSION.to_owned(),
        }
    }
}

impl ArrangementCompiler {
    #[must_use]
    pub fn new(compiler_version: impl Into<String>, lexicon_version: impl Into<String>) -> Self {
        Self {
            compiler_version: compiler_version.into(),
            lexicon_version: lexicon_version.into(),
        }
    }

    #[must_use]
    pub fn compiler_version(&self) -> &str {
        &self.compiler_version
    }

    #[must_use]
    pub fn lexicon_version(&self) -> &str {
        &self.lexicon_version
    }

    /// Compiles a request into a local plan without assigning a candidate identity.
    pub fn compile(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<CompiledArrangement, MusicArrangementError> {
        request.validate()?;
        self.validate_text_arrangement_conflict(request)?;
        if self.compiler_version.is_empty() || self.compiler_version.chars().count() > 80 {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementProfileUnsupported,
                "compiler_version",
                "compiler version must be a non-empty bounded identifier",
            ));
        }
        if self.lexicon_version.is_empty() || self.lexicon_version.chars().count() > 80 {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementProfileUnsupported,
                "lexicon_version",
                "lexicon version must be a non-empty bounded identifier",
            ));
        }

        let intent = self.compile_intent(request)?;
        let intent_sha256 = canonical_sha256(&intent)?;
        let controls = resolve_render_controls(request)?;
        let musical_form = musical_form_for(request, &controls);
        let section_plan = self.compile_section_plan(request, &intent, &intent_sha256)?;
        validate_section_plan(&section_plan, request.duration_frames, request)?;
        validate_actual_render_target(request, &section_plan)?;
        let canonical_plan_sha256 = canonical_sha256(&CanonicalPlanHashInput {
            request,
            intent: &intent,
            section_plan: &section_plan,
            musical_form: &musical_form,
            resolved_render_controls: &controls,
            arrangement_contract_version: ARRANGEMENT_CONTRACT_VERSION,
            compiler_version: &self.compiler_version,
            lexicon_version: &self.lexicon_version,
        })?;
        Ok(CompiledArrangement {
            arrangement_intent: intent,
            arrangement_intent_sha256: intent_sha256,
            section_arrangement_plan: section_plan,
            musical_form,
            resolved_render_controls: controls,
            canonical_plan_sha256,
        })
    }

    fn compile_intent(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<ArrangementIntentV1, MusicArrangementError> {
        let request_hash = canonical_sha256(request)?;
        let structural_requirements = StructuralRequirements {
            required_structural_contrast: if request.density_profile_id
                == DensityProfileId::IntentionalMinimalV1
            {
                StructuralContrast::MinimalEvolving
            } else {
                StructuralContrast::Sectional
            },
            final_chorus_lift: FinalChorusLift::Required,
        };
        let intent = ArrangementIntentV1 {
            schema_version: "1.0.0".to_owned(),
            intent_id: format!("arrangement-intent-{}", suffix_from_hash(&request_hash)),
            product_mode: request.product_mode,
            style_profile_id: request.style_profile_id,
            quality_policy: request.quality_policy,
            render_scope: request.render_scope,
            render_target: request.render_target.clone(),
            density_profile_id: request.density_profile_id,
            intentional_minimal_reason: request.intentional_minimal_reason.clone(),
            vocal_performance: request.vocal_performance.clone(),
            structural_requirements,
            reference_use: request.reference_use.clone(),
        };
        intent.validate()?;
        Ok(intent)
    }

    fn compile_section_plan(
        &self,
        request: &MusicGenerationRequestV2,
        intent: &ArrangementIntentV1,
        intent_sha256: &str,
    ) -> Result<SectionArrangementPlanV1, MusicArrangementError> {
        let template = template_for(request.style_profile_id).ok_or_else(|| {
            error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementProfileUnsupported,
                "style_profile_id",
                "the selected style profile has no deterministic compiler template",
            )
        })?;
        if template.is_empty() || template.len() > MAX_SECTION_COUNT {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementProfileUnsupported,
                "style_profile_id",
                "profile template section count is invalid",
            ));
        }
        let template_len = u64::try_from(template.len()).map_err(|_| {
            error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "sections",
                "template length cannot be represented as frames",
            )
        })?;
        if request.duration_frames < template_len {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "duration_frames",
                "duration_frames must permit at least one frame for every profile section",
            ));
        }
        let base_span = request.duration_frames / template_len;
        let remainder = request.duration_frames % template_len;
        let mut start_frame = 0_u64;
        let mut sections = Vec::with_capacity(template.len());
        for (index, specification) in template.iter().enumerate() {
            let extra = u64::from(index < usize::try_from(remainder).unwrap_or(usize::MAX));
            let span = base_span.checked_add(extra).ok_or_else(|| {
                error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "duration_frames",
                    "frame allocation overflow",
                )
            })?;
            let end_frame = start_frame.checked_add(span).ok_or_else(|| {
                error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "duration_frames",
                    "section end frame overflow",
                )
            })?;
            let is_last = index + 1 == template.len();
            let roles = role_schedule(
                request.style_profile_id,
                specification.section_function,
                is_last,
            );
            let (density_band, active_role_floor) = density_and_floor(
                specification.density_band,
                specification.active_role_floor,
                request.density_profile_id,
            );
            sections.push(ArrangementSectionV1 {
                section_id: specification.section_id.to_owned(),
                section_function: specification.section_function,
                start_frame,
                end_frame,
                density_band,
                active_role_floor,
                active_role_ceiling: specification.active_role_ceiling,
                contrast_from_previous: specification.contrast_from_previous,
                roles,
                vocal_space_budget: vocal_space_budget(&request.vocal_performance),
                transition_windows: transition_windows_for(
                    specification.section_function,
                    start_frame,
                    end_frame,
                ),
                motif_refs: motif_refs_for(index, template.len(), specification.section_function),
                expected_observable_evidence: vec![ExpectedObservableEvidence {
                    role: ArrangementRole::MotifCountermelody,
                    evidence_type: ObservableEvidenceType::ManualReviewRequired,
                    status: ObservableEvidenceStatus::Unknown,
                    detail: "Plan-only role contract; execution evidence is unavailable until a later route records it."
                        .to_owned(),
                }],
            });
            start_frame = end_frame;
        }
        Ok(SectionArrangementPlanV1 {
            schema_version: "1.0.0".to_owned(),
            plan_id: format!(
                "section-arrangement-plan-{}",
                suffix_from_hash(&sha256_hex(
                    format!(
                        "{}:{}:{}",
                        intent_sha256, request.duration_frames, self.compiler_version
                    )
                    .as_bytes(),
                )),
            ),
            arrangement_intent_ref: ArrangementIntentRef {
                intent_id: intent.intent_id.clone(),
                canonical_sha256: intent_sha256.to_owned(),
            },
            compiler_version: self.compiler_version.clone(),
            sample_rate_hz: PROJECT_SAMPLE_RATE_HZ,
            sections,
        })
    }

    fn validate_text_arrangement_conflict(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<(), MusicArrangementError> {
        if !matches!(
            request.product_mode,
            ProductMode::Simple | ProductMode::Advanced
        ) {
            return Ok(());
        }
        if contains_explicit_sparse_arrangement_instruction(&request.description) {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementIntentConflict,
                "description",
                "simple and advanced mode require a balanced arrangement; use expert mode with an explicit intentional-minimal reason for sparse arrangement",
            ));
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct CanonicalPlanHashInput<'a> {
    request: &'a MusicGenerationRequestV2,
    intent: &'a ArrangementIntentV1,
    section_plan: &'a SectionArrangementPlanV1,
    musical_form: &'a MusicalFormV2,
    resolved_render_controls: &'a ResolvedRenderControlsV1,
    arrangement_contract_version: &'a str,
    compiler_version: &'a str,
    lexicon_version: &'a str,
}

#[derive(Clone, Copy)]
struct TemplateSection {
    section_id: &'static str,
    section_function: SectionFunction,
    density_band: DensityBand,
    active_role_floor: u8,
    active_role_ceiling: u8,
    contrast_from_previous: ContrastFromPrevious,
}

const ROCK_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "verse_1",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::RoleEntry,
    ),
    section(
        "pre_chorus",
        SectionFunction::PreChorus,
        DensityBand::High,
        4,
        ContrastFromPrevious::HarmonyExpansion,
    ),
    section(
        "chorus_1",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "verse_2",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::RoleExit,
    ),
    section(
        "bridge",
        SectionFunction::Bridge,
        DensityBand::Low,
        3,
        ContrastFromPrevious::TextureChange,
    ),
    section(
        "final_chorus",
        SectionFunction::FinalChorus,
        DensityBand::Peak,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
];

const RNB_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "verse_1",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::SpaceChange,
    ),
    section(
        "pre_chorus",
        SectionFunction::PreChorus,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::HarmonyExpansion,
    ),
    section(
        "chorus_1",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::MotifVariation,
    ),
    section(
        "verse_2",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::RoleExit,
    ),
    section(
        "bridge",
        SectionFunction::Bridge,
        DensityBand::Low,
        3,
        ContrastFromPrevious::TextureChange,
    ),
    section(
        "final_chorus",
        SectionFunction::FinalChorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::SpaceChange,
    ),
];

const FOLK_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "verse_1",
        SectionFunction::Verse,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleEntry,
    ),
    section(
        "chorus_1",
        SectionFunction::Chorus,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::HarmonyExpansion,
    ),
    section(
        "verse_2",
        SectionFunction::Verse,
        DensityBand::Medium,
        3,
        ContrastFromPrevious::MotifVariation,
    ),
    section(
        "bridge",
        SectionFunction::Bridge,
        DensityBand::Low,
        3,
        ContrastFromPrevious::SpaceChange,
    ),
    section(
        "final_chorus",
        SectionFunction::FinalChorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
];

const RAP_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "verse_1",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::RhythmSubdivisionChange,
    ),
    section(
        "chorus_1",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "verse_2",
        SectionFunction::Verse,
        DensityBand::High,
        4,
        ContrastFromPrevious::MotifVariation,
    ),
    section(
        "breakdown",
        SectionFunction::Breakdown,
        DensityBand::Low,
        3,
        ContrastFromPrevious::Breakdown,
    ),
    section(
        "final_chorus",
        SectionFunction::FinalChorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
];

const EDM_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "build_up_1",
        SectionFunction::Transition,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::TransitionFillChange,
    ),
    section(
        "drop_1",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "breakdown",
        SectionFunction::Breakdown,
        DensityBand::Minimal,
        2,
        ContrastFromPrevious::Breakdown,
    ),
    section(
        "build_up_2",
        SectionFunction::Transition,
        DensityBand::High,
        4,
        ContrastFromPrevious::TransitionFillChange,
    ),
    section(
        "final_drop",
        SectionFunction::FinalChorus,
        DensityBand::Peak,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
];

const MAINSTREAM_POP_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "verse_1",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::RoleEntry,
    ),
    section(
        "pre_chorus_1",
        SectionFunction::PreChorus,
        DensityBand::High,
        4,
        ContrastFromPrevious::HarmonyExpansion,
    ),
    section(
        "chorus_1",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "verse_2",
        SectionFunction::Verse,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::RoleExit,
    ),
    section(
        "pre_chorus_2",
        SectionFunction::PreChorus,
        DensityBand::High,
        4,
        ContrastFromPrevious::MotifVariation,
    ),
    section(
        "chorus_2",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "bridge",
        SectionFunction::Bridge,
        DensityBand::Low,
        3,
        ContrastFromPrevious::SpaceChange,
    ),
    section(
        "final_chorus",
        SectionFunction::FinalChorus,
        DensityBand::Peak,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
];

const POP_BALLAD_TEMPLATE: &[TemplateSection] = &[
    section(
        "intro",
        SectionFunction::Intro,
        DensityBand::Minimal,
        2,
        ContrastFromPrevious::OpeningStatement,
    ),
    section(
        "verse_1",
        SectionFunction::Verse,
        DensityBand::Low,
        3,
        ContrastFromPrevious::SpaceChange,
    ),
    section(
        "pre_chorus",
        SectionFunction::PreChorus,
        DensityBand::Medium,
        4,
        ContrastFromPrevious::HarmonyExpansion,
    ),
    section(
        "chorus_1",
        SectionFunction::Chorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "verse_2",
        SectionFunction::Verse,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
    section(
        "bridge",
        SectionFunction::Bridge,
        DensityBand::Minimal,
        2,
        ContrastFromPrevious::TextureChange,
    ),
    section(
        "final_chorus",
        SectionFunction::FinalChorus,
        DensityBand::High,
        5,
        ContrastFromPrevious::ReturnLift,
    ),
    section(
        "outro",
        SectionFunction::Outro,
        DensityBand::Low,
        3,
        ContrastFromPrevious::RoleExit,
    ),
];

const fn section(
    section_id: &'static str,
    section_function: SectionFunction,
    density_band: DensityBand,
    active_role_floor: u8,
    contrast_from_previous: ContrastFromPrevious,
) -> TemplateSection {
    TemplateSection {
        section_id,
        section_function,
        density_band,
        active_role_floor,
        active_role_ceiling: 6,
        contrast_from_previous,
    }
}

fn template_for(profile: StyleProfileId) -> Option<&'static [TemplateSection]> {
    match profile {
        StyleProfileId::RockBalancedV1 => Some(ROCK_TEMPLATE),
        StyleProfileId::RnbBalancedV1 => Some(RNB_TEMPLATE),
        StyleProfileId::FolkBalancedV1 => Some(FOLK_TEMPLATE),
        StyleProfileId::RapBalancedV1 => Some(RAP_TEMPLATE),
        StyleProfileId::EdmBalancedV1 => Some(EDM_TEMPLATE),
        StyleProfileId::MainstreamPopBalancedV1 => Some(MAINSTREAM_POP_TEMPLATE),
        StyleProfileId::PopBalladBalancedV1 => Some(POP_BALLAD_TEMPLATE),
    }
}

fn density_and_floor(
    density: DensityBand,
    floor: u8,
    profile: DensityProfileId,
) -> (DensityBand, u8) {
    if profile == DensityProfileId::BalancedV1 {
        return (density, floor);
    }
    let adjusted_density = match density {
        DensityBand::Peak => DensityBand::High,
        DensityBand::High => DensityBand::Medium,
        DensityBand::Medium => DensityBand::Low,
        DensityBand::Low | DensityBand::Minimal => DensityBand::Minimal,
    };
    (adjusted_density, floor.saturating_sub(1).max(2))
}

fn role_schedule(
    profile: StyleProfileId,
    function: SectionFunction,
    is_last: bool,
) -> SectionRoles {
    let [
        rhythm_register,
        bass_register,
        harmony_register,
        motif_register,
        texture_register,
        fill_register,
    ] = profile_registers(profile);
    let absent = || {
        role(
            RolePresence::Absent,
            RoleActivity::None,
            RoleRegister::Mid,
            ForegroundRole::None,
            EntryMethod::None,
            ExitMethod::None,
        )
    };
    let mut roles = match function {
        SectionFunction::Intro => SectionRoles {
            rhythm: role(
                RolePresence::Enter,
                RoleActivity::Sparse,
                rhythm_register,
                ForegroundRole::Background,
                EntryMethod::FadeIn,
                ExitMethod::None,
            ),
            bass: absent(),
            harmony: role(
                RolePresence::Enter,
                RoleActivity::Supporting,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::LayerIn,
                ExitMethod::None,
            ),
            motif_countermelody: role(
                RolePresence::Enter,
                RoleActivity::Sparse,
                motif_register,
                ForegroundRole::Background,
                EntryMethod::Pickup,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Enter,
                RoleActivity::Sparse,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::FadeIn,
                ExitMethod::None,
            ),
            transition_fill: absent(),
        },
        SectionFunction::Verse => SectionRoles {
            rhythm: role(
                RolePresence::Continue,
                RoleActivity::Active,
                rhythm_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            bass: role(
                RolePresence::Enter,
                RoleActivity::Supporting,
                bass_register,
                ForegroundRole::Support,
                EntryMethod::LayerIn,
                ExitMethod::None,
            ),
            harmony: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            motif_countermelody: role(
                RolePresence::Thin,
                RoleActivity::Sparse,
                motif_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Sparse,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            transition_fill: absent(),
        },
        SectionFunction::PreChorus => SectionRoles {
            rhythm: role(
                RolePresence::Continue,
                RoleActivity::Active,
                rhythm_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            bass: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                bass_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            harmony: role(
                RolePresence::Continue,
                RoleActivity::Active,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::FilterOpen,
                ExitMethod::None,
            ),
            motif_countermelody: role(
                RolePresence::Enter,
                RoleActivity::Supporting,
                motif_register,
                ForegroundRole::Counterpoint,
                EntryMethod::Pickup,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            transition_fill: role(
                RolePresence::Enter,
                RoleActivity::Sparse,
                fill_register,
                ForegroundRole::Background,
                EntryMethod::FillIn,
                ExitMethod::FillOut,
            ),
        },
        SectionFunction::Chorus => SectionRoles {
            rhythm: role(
                RolePresence::Continue,
                RoleActivity::Active,
                rhythm_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            bass: role(
                RolePresence::Continue,
                RoleActivity::Active,
                bass_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            harmony: role(
                RolePresence::Continue,
                RoleActivity::Active,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::LayerIn,
                ExitMethod::None,
            ),
            motif_countermelody: role(
                RolePresence::Enter,
                RoleActivity::Supporting,
                motif_register,
                ForegroundRole::Counterpoint,
                EntryMethod::LayerIn,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::FilterOpen,
                ExitMethod::None,
            ),
            transition_fill: role(
                RolePresence::Enter,
                RoleActivity::Supporting,
                fill_register,
                ForegroundRole::Background,
                EntryMethod::FillIn,
                ExitMethod::FillOut,
            ),
        },
        SectionFunction::FinalChorus => SectionRoles {
            rhythm: role(
                RolePresence::Continue,
                RoleActivity::Featured,
                RoleRegister::Full,
                ForegroundRole::Support,
                EntryMethod::LayerIn,
                ExitMethod::Tail,
            ),
            bass: role(
                RolePresence::Continue,
                RoleActivity::Active,
                bass_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::Tail,
            ),
            harmony: role(
                RolePresence::Continue,
                RoleActivity::Featured,
                RoleRegister::Full,
                ForegroundRole::Support,
                EntryMethod::LayerIn,
                ExitMethod::LayerOut,
            ),
            motif_countermelody: role(
                RolePresence::Continue,
                RoleActivity::Active,
                motif_register,
                ForegroundRole::Counterpoint,
                EntryMethod::Pickup,
                ExitMethod::Tail,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Active,
                RoleRegister::Full,
                ForegroundRole::Background,
                EntryMethod::FilterOpen,
                ExitMethod::FadeOut,
            ),
            transition_fill: role(
                RolePresence::Continue,
                RoleActivity::Active,
                fill_register,
                ForegroundRole::Background,
                EntryMethod::FillIn,
                ExitMethod::FillOut,
            ),
        },
        SectionFunction::Bridge => SectionRoles {
            rhythm: role(
                RolePresence::Thin,
                RoleActivity::Sparse,
                rhythm_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FilterClose,
            ),
            bass: role(
                RolePresence::Thin,
                RoleActivity::Sparse,
                bass_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FadeOut,
            ),
            harmony: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::None,
            ),
            motif_countermelody: role(
                RolePresence::Enter,
                RoleActivity::Supporting,
                motif_register,
                ForegroundRole::Counterpoint,
                EntryMethod::Pickup,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Sparse,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            transition_fill: absent(),
        },
        SectionFunction::Breakdown => SectionRoles {
            rhythm: role(
                RolePresence::Thin,
                RoleActivity::Sparse,
                rhythm_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FilterClose,
            ),
            bass: absent(),
            harmony: role(
                RolePresence::Thin,
                RoleActivity::Sparse,
                harmony_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FadeOut,
            ),
            motif_countermelody: role(
                RolePresence::Continue,
                RoleActivity::Sparse,
                motif_register,
                ForegroundRole::Counterpoint,
                EntryMethod::None,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Sparse,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            transition_fill: absent(),
        },
        SectionFunction::Outro => SectionRoles {
            rhythm: role(
                RolePresence::Exit,
                RoleActivity::Sparse,
                rhythm_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FadeOut,
            ),
            bass: role(
                RolePresence::Exit,
                RoleActivity::Sparse,
                bass_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::Tail,
            ),
            harmony: role(
                RolePresence::Exit,
                RoleActivity::Supporting,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::None,
                ExitMethod::LayerOut,
            ),
            motif_countermelody: role(
                RolePresence::Exit,
                RoleActivity::Sparse,
                motif_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::Tail,
            ),
            texture_space: role(
                RolePresence::Exit,
                RoleActivity::Sparse,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FadeOut,
            ),
            transition_fill: role(
                RolePresence::Exit,
                RoleActivity::Sparse,
                fill_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::FillOut,
            ),
        },
        SectionFunction::Transition => SectionRoles {
            rhythm: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                rhythm_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            bass: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                bass_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            harmony: role(
                RolePresence::Continue,
                RoleActivity::Supporting,
                harmony_register,
                ForegroundRole::Support,
                EntryMethod::FilterOpen,
                ExitMethod::None,
            ),
            motif_countermelody: role(
                RolePresence::Thin,
                RoleActivity::Sparse,
                motif_register,
                ForegroundRole::Background,
                EntryMethod::None,
                ExitMethod::None,
            ),
            texture_space: role(
                RolePresence::Continue,
                RoleActivity::Active,
                texture_register,
                ForegroundRole::Background,
                EntryMethod::FilterOpen,
                ExitMethod::None,
            ),
            transition_fill: role(
                RolePresence::Enter,
                RoleActivity::Active,
                fill_register,
                ForegroundRole::Background,
                EntryMethod::FillIn,
                ExitMethod::FillOut,
            ),
        },
    };
    if is_last {
        for role in ArrangementRole::ALL {
            let contract = match role {
                ArrangementRole::Rhythm => &mut roles.rhythm,
                ArrangementRole::Bass => &mut roles.bass,
                ArrangementRole::Harmony => &mut roles.harmony,
                ArrangementRole::MotifCountermelody => &mut roles.motif_countermelody,
                ArrangementRole::TextureSpace => &mut roles.texture_space,
                ArrangementRole::TransitionFill => &mut roles.transition_fill,
            };
            contract.presence = RolePresence::Exit;
            if matches!(contract.activity, RoleActivity::None) {
                contract.activity = RoleActivity::Sparse;
            }
            if matches!(contract.exit_method, ExitMethod::None) {
                contract.exit_method = ExitMethod::Tail;
            }
        }
    }
    roles
}

const fn role(
    presence: RolePresence,
    activity: RoleActivity,
    register: RoleRegister,
    foreground_role: ForegroundRole,
    entry_method: EntryMethod,
    exit_method: ExitMethod,
) -> RoleContract {
    RoleContract {
        presence,
        activity,
        register,
        foreground_role,
        entry_method,
        exit_method,
    }
}

fn profile_registers(profile: StyleProfileId) -> [RoleRegister; 6] {
    match profile {
        StyleProfileId::RockBalancedV1 => [
            RoleRegister::Mid,
            RoleRegister::Low,
            RoleRegister::Mid,
            RoleRegister::High,
            RoleRegister::HighMid,
            RoleRegister::High,
        ],
        StyleProfileId::RnbBalancedV1 => [
            RoleRegister::LowMid,
            RoleRegister::Sub,
            RoleRegister::LowMid,
            RoleRegister::HighMid,
            RoleRegister::High,
            RoleRegister::HighMid,
        ],
        StyleProfileId::FolkBalancedV1 => [
            RoleRegister::LowMid,
            RoleRegister::Low,
            RoleRegister::Mid,
            RoleRegister::High,
            RoleRegister::HighMid,
            RoleRegister::Mid,
        ],
        StyleProfileId::RapBalancedV1 => [
            RoleRegister::Low,
            RoleRegister::Sub,
            RoleRegister::LowMid,
            RoleRegister::HighMid,
            RoleRegister::High,
            RoleRegister::High,
        ],
        StyleProfileId::EdmBalancedV1 => [
            RoleRegister::Mid,
            RoleRegister::Sub,
            RoleRegister::HighMid,
            RoleRegister::High,
            RoleRegister::Full,
            RoleRegister::High,
        ],
        StyleProfileId::MainstreamPopBalancedV1 => [
            RoleRegister::Mid,
            RoleRegister::Low,
            RoleRegister::Mid,
            RoleRegister::HighMid,
            RoleRegister::High,
            RoleRegister::High,
        ],
        StyleProfileId::PopBalladBalancedV1 => [
            RoleRegister::LowMid,
            RoleRegister::Low,
            RoleRegister::Mid,
            RoleRegister::High,
            RoleRegister::HighMid,
            RoleRegister::Mid,
        ],
    }
}

fn vocal_space_budget(vocal: &VocalPerformance) -> VocalSpaceBudget {
    match vocal.foreground_priority {
        VocalForegroundPriority::None => VocalSpaceBudget {
            lead_vocal_present: false,
            center_image_reserved: false,
            midrange_occupancy: MidrangeOccupancy::Moderate,
            max_foreground_roles: 3,
        },
        VocalForegroundPriority::Low => VocalSpaceBudget {
            lead_vocal_present: true,
            center_image_reserved: true,
            midrange_occupancy: MidrangeOccupancy::Moderate,
            max_foreground_roles: 3,
        },
        VocalForegroundPriority::Medium => VocalSpaceBudget {
            lead_vocal_present: true,
            center_image_reserved: true,
            midrange_occupancy: MidrangeOccupancy::Guarded,
            max_foreground_roles: 2,
        },
        VocalForegroundPriority::High => VocalSpaceBudget {
            lead_vocal_present: true,
            center_image_reserved: true,
            midrange_occupancy: MidrangeOccupancy::Guarded,
            max_foreground_roles: 1,
        },
    }
}

fn transition_windows_for(
    function: SectionFunction,
    start_frame: u64,
    end_frame: u64,
) -> Vec<TransitionWindow> {
    if end_frame.saturating_sub(start_frame) < 3 {
        return Vec::new();
    }
    let kind = match function {
        SectionFunction::PreChorus | SectionFunction::Transition => TransitionKind::Pickup,
        SectionFunction::Bridge | SectionFunction::Breakdown => TransitionKind::Drop,
        SectionFunction::Outro => TransitionKind::Tail,
        SectionFunction::Chorus | SectionFunction::FinalChorus => TransitionKind::Fill,
        SectionFunction::Intro | SectionFunction::Verse => return Vec::new(),
    };
    let span = end_frame - start_frame;
    let window = (span / 8).max(1);
    vec![TransitionWindow {
        kind,
        start_frame: end_frame - window,
        end_frame,
    }]
}

fn motif_refs_for(index: usize, length: usize, function: SectionFunction) -> Vec<MotifRef> {
    let relationship = if index == 0 {
        MotifRelationship::Introduced
    } else if index + 1 == length {
        MotifRelationship::Varied
    } else if matches!(
        function,
        SectionFunction::Bridge | SectionFunction::Breakdown
    ) {
        MotifRelationship::Answered
    } else {
        MotifRelationship::Restated
    };
    vec![MotifRef {
        motif_id: "main_hook".to_owned(),
        relationship,
    }]
}

fn resolve_render_controls(
    request: &MusicGenerationRequestV2,
) -> Result<ResolvedRenderControlsV1, MusicArrangementError> {
    request.validate()?;
    let defaults = profile_defaults(request.style_profile_id);
    let (steps, guidance_milli, bpm, key_signature, time_signature, lm_thinking) =
        match &request.advanced_controls {
            Some(advanced) => (
                advanced.steps,
                advanced.guidance_milli,
                advanced.bpm.unwrap_or(defaults.bpm),
                advanced
                    .key_signature
                    .clone()
                    .unwrap_or_else(|| defaults.key_signature.clone()),
                advanced.time_signature.clone(),
                advanced.lm_thinking,
            ),
            None => (
                defaults.steps,
                defaults.guidance_milli,
                defaults.bpm,
                defaults.key_signature.clone(),
                defaults.time_signature.clone(),
                defaults.lm_thinking,
            ),
        };
    Ok(ResolvedRenderControlsV1 {
        schema_version: "1.0.0".to_owned(),
        steps,
        guidance_milli,
        bpm,
        key_signature,
        time_signature,
        lm_thinking,
        instrumental: request.vocal_performance.presence == VocalPresence::Instrumental,
    })
}

#[derive(Clone)]
struct ProfileDefaults {
    steps: u16,
    guidance_milli: u32,
    bpm: u16,
    key_signature: KeySignature,
    time_signature: TimeSignature,
    lm_thinking: bool,
}

fn profile_defaults(profile: StyleProfileId) -> ProfileDefaults {
    match profile {
        StyleProfileId::RockBalancedV1 => defaults(72, 8_500, 126, Tonic::E, KeyMode::Minor, 4, 4),
        StyleProfileId::RnbBalancedV1 => {
            defaults(72, 8_000, 92, Tonic::CSharp, KeyMode::Minor, 4, 4)
        }
        StyleProfileId::FolkBalancedV1 => defaults(64, 7_500, 104, Tonic::G, KeyMode::Major, 4, 4),
        StyleProfileId::RapBalancedV1 => defaults(72, 8_000, 96, Tonic::A, KeyMode::Minor, 4, 4),
        StyleProfileId::EdmBalancedV1 => {
            defaults(80, 9_000, 128, Tonic::FSharp, KeyMode::Minor, 4, 4)
        }
        StyleProfileId::MainstreamPopBalancedV1 => {
            defaults(72, 8_000, 112, Tonic::D, KeyMode::Minor, 4, 4)
        }
        StyleProfileId::PopBalladBalancedV1 => {
            defaults(72, 7_500, 76, Tonic::BFlat, KeyMode::Major, 4, 4)
        }
    }
}

fn defaults(
    steps: u16,
    guidance_milli: u32,
    bpm: u16,
    tonic: Tonic,
    mode: KeyMode,
    numerator: u8,
    denominator: u8,
) -> ProfileDefaults {
    ProfileDefaults {
        steps,
        guidance_milli,
        bpm,
        key_signature: KeySignature { tonic, mode },
        time_signature: TimeSignature {
            numerator,
            denominator,
        },
        lm_thinking: true,
    }
}

fn default_advanced_controls(
    profile: StyleProfileId,
    vocal: &VocalPerformance,
) -> AdvancedControls {
    let values = profile_defaults(profile);
    AdvancedControls {
        steps: values.steps,
        guidance_milli: values.guidance_milli,
        bpm: Some(values.bpm),
        key_signature: Some(values.key_signature),
        time_signature: values.time_signature,
        lm_thinking: vocal.presence != VocalPresence::Instrumental || values.lm_thinking,
    }
}

fn musical_form_for(
    request: &MusicGenerationRequestV2,
    controls: &ResolvedRenderControlsV1,
) -> MusicalFormV2 {
    MusicalFormV2 {
        bpm_start: controls.bpm,
        bpm_end: controls.bpm,
        key_center: controls.key_signature.canonical_text(),
        time_signature: controls.time_signature.canonical_text(),
        target_duration_frames: request.duration_frames,
        instrumental: controls.instrumental,
    }
}

/// Validates plan-wide structural rules which JSON schema deliberately cannot express.
pub fn validate_section_plan(
    plan: &SectionArrangementPlanV1,
    target_duration_frames: u64,
    request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    if plan.schema_version != "1.0.0"
        || plan.sample_rate_hz != PROJECT_SAMPLE_RATE_HZ
        || plan.compiler_version.is_empty()
        || plan.compiler_version.chars().count() > 80
        || !matches_prefixed_hex_id(&plan.plan_id, "section-arrangement-plan-")
        || !matches_prefixed_hex_id(
            &plan.arrangement_intent_ref.intent_id,
            "arrangement-intent-",
        )
        || !is_lower_sha256(&plan.arrangement_intent_ref.canonical_sha256)
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "section_arrangement_plan",
            "section arrangement plan header is invalid",
        ));
    }
    if target_duration_frames == 0
        || target_duration_frames > MAX_SAFE_FRAME
        || plan.sections.is_empty()
        || plan.sections.len() > MAX_SECTION_COUNT
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "sections",
            "plan must contain 1..=64 sections and a safe positive target duration",
        ));
    }
    let mut expected_start = 0_u64;
    let mut introduced_motifs = BTreeMap::<String, usize>::new();
    let mut previous_core: Option<&ArrangementSectionV1> = None;
    let mut first_chorus: Option<&ArrangementSectionV1> = None;
    let mut final_chorus: Option<&ArrangementSectionV1> = None;
    let mut bridge_or_breakdown_floor: Option<u8> = None;
    for (index, section) in plan.sections.iter().enumerate() {
        if !is_safe_section_id(&section.section_id)
            || section.start_frame != expected_start
            || section.end_frame <= section.start_frame
            || section.end_frame > MAX_SAFE_FRAME
            || section.active_role_floor > section.active_role_ceiling
            || section.active_role_ceiling > 6
        {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}]"),
                "section frame continuity, ID, or role bounds are invalid",
            ));
        }
        validate_section_roles(section, request, index)?;
        if section.transition_windows.len() > 16 {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].transition_windows"),
                "transition windows must contain at most sixteen entries",
            ));
        }
        for window in &section.transition_windows {
            if window.end_frame <= window.start_frame
                || window.start_frame < section.start_frame
                || window.end_frame > section.end_frame
            {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    format!("sections[{index}].transition_windows"),
                    "transition windows must be positive and contained by their section",
                ));
            }
        }
        if section.motif_refs.is_empty() || section.motif_refs.len() > 32 {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].motif_refs"),
                "every generated section must carry bounded motif references",
            ));
        }
        for motif in &section.motif_refs {
            if !is_safe_section_id(&motif.motif_id) {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    format!("sections[{index}].motif_refs"),
                    "motif IDs must be safe IDs",
                ));
            }
            match motif.relationship {
                MotifRelationship::Introduced => {
                    introduced_motifs
                        .entry(motif.motif_id.clone())
                        .or_insert(index);
                }
                MotifRelationship::Restated
                | MotifRelationship::Varied
                | MotifRelationship::Answered
                    if !introduced_motifs.contains_key(&motif.motif_id) =>
                {
                    return Err(error_for(
                        Some(request),
                        MusicArrangementErrorCode::ArrangementPlanInvalid,
                        format!("sections[{index}].motif_refs"),
                        "motifs must be introduced before restatement, variation, or answer",
                    ));
                }
                _ => {}
            }
        }
        if section.expected_observable_evidence.is_empty()
            || section.expected_observable_evidence.len() > 24
            || section
                .expected_observable_evidence
                .iter()
                .any(|evidence| evidence.detail.is_empty() || evidence.detail.chars().count() > 240)
        {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].expected_observable_evidence"),
                "observable evidence must be conservative, non-empty, and bounded",
            ));
        }
        if is_core_section(section.section_function) {
            if request.density_profile_id == DensityProfileId::BalancedV1
                && section.active_role_floor < 3
            {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    format!("sections[{index}].active_role_floor"),
                    "balanced core sections must retain at least three active roles",
                ));
            }
            if let Some(previous) = previous_core
                && !has_non_loudness_change(previous, section)
            {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    format!("sections[{index}]"),
                    "adjacent core sections require a non-loudness role development",
                ));
            }
            previous_core = Some(section);
        }
        if section.section_function == SectionFunction::Chorus && first_chorus.is_none() {
            first_chorus = Some(section);
        }
        if section.section_function == SectionFunction::FinalChorus {
            final_chorus = Some(section);
        }
        if matches!(
            section.section_function,
            SectionFunction::Bridge | SectionFunction::Breakdown
        ) {
            bridge_or_breakdown_floor = Some(section.active_role_floor);
        }
        expected_start = section.end_frame;
    }
    if expected_start != target_duration_frames {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "sections",
            "final section must end exactly at target duration frames",
        ));
    }
    let (Some(first_chorus), Some(final_chorus)) = (first_chorus, final_chorus) else {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "sections",
            "profile plan requires an initial chorus and a final_chorus",
        ));
    };
    if non_loudness_change_count(first_chorus, final_chorus) < 2
        || final_chorus
            .roles
            .all()
            .iter()
            .any(|(_, role)| role.exit_method == ExitMethod::None)
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "final_chorus",
            "final chorus requires two non-loudness developments and exit strategies for all roles",
        ));
    }
    let max_core_floor = plan
        .sections
        .iter()
        .filter(|section| is_core_section(section.section_function))
        .map(|section| section.active_role_floor)
        .max()
        .unwrap_or(0);
    if bridge_or_breakdown_floor.is_none_or(|floor| floor >= max_core_floor) {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "sections",
            "profile plan requires a bridge or breakdown with genuine role subtraction",
        ));
    }
    if request.density_profile_id == DensityProfileId::IntentionalMinimalV1
        && !has_real_minimal_development(&plan.sections)
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "sections",
            "intentional minimal plans still require motif, role, or spatial development",
        ));
    }
    for role in ArrangementRole::ALL {
        let mut entered_or_continued = false;
        let mut exited_or_thinned = false;
        for section in &plan.sections {
            let contract = section.roles.get(role);
            entered_or_continued |= matches!(
                contract.presence,
                RolePresence::Enter | RolePresence::Continue
            );
            if entered_or_continued && contract.is_exit_or_thin() {
                exited_or_thinned = true;
            }
        }
        if entered_or_continued && !exited_or_thinned {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "sections.roles",
                "every entered or continuing role requires an eventual exit, thinning, or replacement strategy",
            ));
        }
    }
    Ok(())
}

fn validate_section_roles(
    section: &ArrangementSectionV1,
    request: &MusicGenerationRequestV2,
    index: usize,
) -> Result<(), MusicArrangementError> {
    let mut active_count = 0_u8;
    for (role_name, role) in section.roles.all() {
        if role.presence == RolePresence::Absent
            && (!matches!(role.activity, RoleActivity::None)
                || !matches!(role.foreground_role, ForegroundRole::None)
                || !matches!(role.entry_method, EntryMethod::None)
                || !matches!(role.exit_method, ExitMethod::None))
        {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].roles.{role_name:?}"),
                "absent roles must not declare activity, foreground, entry, or exit",
            ));
        }
        if role.presence != RolePresence::Absent && role.activity == RoleActivity::None {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].roles.{role_name:?}"),
                "present roles must have non-none activity",
            ));
        }
        if role.presence == RolePresence::Enter && role.entry_method == EntryMethod::None {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].roles.{role_name:?}"),
                "entering roles require an entry method",
            ));
        }
        if role.presence == RolePresence::Exit && role.exit_method == ExitMethod::None {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                format!("sections[{index}].roles.{role_name:?}"),
                "exiting roles require an exit method",
            ));
        }
        active_count += u8::from(role.is_active());
    }
    if active_count < section.active_role_floor || active_count > section.active_role_ceiling {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            format!("sections[{index}].active_role_floor"),
            "active role count must remain within the declared floor and ceiling",
        ));
    }
    if section.vocal_space_budget.max_foreground_roles > 6
        || (section.vocal_space_budget.lead_vocal_present
            != (request.vocal_performance.presence != VocalPresence::Instrumental))
        || (section.vocal_space_budget.center_image_reserved
            != (request.vocal_performance.presence != VocalPresence::Instrumental))
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            format!("sections[{index}].vocal_space_budget"),
            "vocal-space budget must match explicit vocal presence",
        ));
    }
    Ok(())
}

fn is_core_section(function: SectionFunction) -> bool {
    matches!(
        function,
        SectionFunction::Verse
            | SectionFunction::PreChorus
            | SectionFunction::Chorus
            | SectionFunction::FinalChorus
            | SectionFunction::Transition
    )
}

fn has_non_loudness_change(left: &ArrangementSectionV1, right: &ArrangementSectionV1) -> bool {
    non_loudness_change_count(left, right) > 0
}

fn non_loudness_change_count(left: &ArrangementSectionV1, right: &ArrangementSectionV1) -> usize {
    ArrangementRole::ALL
        .into_iter()
        .filter(|role| left.roles.get(*role) != right.roles.get(*role))
        .count()
}

fn has_real_minimal_development(sections: &[ArrangementSectionV1]) -> bool {
    sections.windows(2).any(|pair| {
        pair[0].contrast_from_previous != pair[1].contrast_from_previous
            || pair[0].motif_refs != pair[1].motif_refs
            || pair[0].roles != pair[1].roles
    })
}

impl MusicDesignPlanV2 {
    /// Rejects cross-object mismatches instead of treating musical form as an editable override.
    pub fn validate_semantics(&self) -> Result<(), MusicArrangementError> {
        self.generation_request.validate()?;
        self.arrangement_intent.validate()?;
        let request = &self.generation_request;
        if self.schema_version != "2.0.0"
            || !matches_prefixed_hex_id(&self.plan_id, "music-design-v2-")
            || self.project_id != request.project_id
            || self.title.is_empty()
            || self.title.chars().count() > MAX_TITLE_CHARS
            || self.summary.is_empty()
            || self.summary.chars().count() > MAX_SUMMARY_CHARS
            || !is_lower_sha256(&self.plan_sha256)
        {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "music_design_plan",
                "music design aggregate header is invalid",
            ));
        }
        if !same_request_intent_projection(request, &self.arrangement_intent) {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "arrangement_intent",
                "request and arrangement intent must match exactly on normalized authority fields",
            ));
        }
        let intent_sha256 = canonical_sha256(&self.arrangement_intent)?;
        if self
            .section_arrangement_plan
            .arrangement_intent_ref
            .intent_id
            != self.arrangement_intent.intent_id
            || self
                .section_arrangement_plan
                .arrangement_intent_ref
                .canonical_sha256
                != intent_sha256
        {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "section_arrangement_plan.arrangement_intent_ref",
                "section plan must hash-reference the exact normalized intent",
            ));
        }
        validate_section_plan(
            &self.section_arrangement_plan,
            request.duration_frames,
            request,
        )?;
        let controls = resolve_render_controls(request)?;
        let expected_form = musical_form_for(request, &controls);
        if self.musical_form != expected_form {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "musical_form",
                "musical_form must be the deterministic projection of request vocal and advanced controls/defaults",
            ));
        }
        if self.initial_quality_disposition.status != MusicQualityStatus::Planned
            || self.initial_quality_disposition.candidate_sha256.is_some()
            || self.initial_quality_disposition.arrangement_intent_sha256 != intent_sha256
            || self
                .initial_quality_disposition
                .candidate_lineage
                .parent_candidate_sha256
                != request.parent_candidate_sha256
        {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "initial_quality_disposition",
                "initial quality disposition must be planned and aligned with request parent and intent hash",
            ));
        }
        validate_disposition(&self.initial_quality_disposition, Some(request))
    }
}

fn same_request_intent_projection(
    request: &MusicGenerationRequestV2,
    intent: &ArrangementIntentV1,
) -> bool {
    request.product_mode == intent.product_mode
        && request.style_profile_id == intent.style_profile_id
        && request.quality_policy == intent.quality_policy
        && request.render_scope == intent.render_scope
        && request.render_target == intent.render_target
        && request.density_profile_id == intent.density_profile_id
        && request.intentional_minimal_reason == intent.intentional_minimal_reason
        && request.vocal_performance == intent.vocal_performance
        && request.reference_use == intent.reference_use
}

fn validate_disposition(
    disposition: &MusicQualityDispositionV1,
    request: Option<&MusicGenerationRequestV2>,
) -> Result<(), MusicArrangementError> {
    if disposition.schema_version != "1.0.0"
        || !matches_prefixed_hex_id(&disposition.disposition_id, "music-disposition-")
        || !matches_prefixed_hex_id(&disposition.candidate_id, "music-candidate-")
        || !is_lower_sha256(&disposition.arrangement_intent_sha256)
        || !matches_prefixed_hex_id(&disposition.candidate_lineage.attempt_id, "music-attempt-")
        || disposition.candidate_lineage.attempt_number == 0
        || disposition.candidate_lineage.attempt_number > MAX_SAFE_FRAME
        || disposition.candidate_lineage.seed > MAX_SAFE_FRAME
        || !disposition.candidate_lineage.prior_candidates_retained
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "quality_disposition",
            "quality disposition identity or lineage is invalid",
        ));
    }
    for hash in [
        disposition.candidate_sha256.as_ref(),
        disposition
            .candidate_lineage
            .parent_candidate_sha256
            .as_ref(),
        disposition
            .candidate_lineage
            .supersedes_candidate_sha256
            .as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        if !is_lower_sha256(hash) {
            return Err(error_for(
                request,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "quality_disposition",
                "quality disposition hashes must be lowercase SHA-256",
            ));
        }
    }
    if disposition.candidate_lineage.supersedes_candidate_sha256
        != disposition.candidate_lineage.parent_candidate_sha256
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "candidate_lineage.supersedes_candidate_sha256",
            "initial lineage supersedes must match the parent candidate when present",
        ));
    }
    if disposition
        .proxy
        .analyzer_version
        .as_ref()
        .is_some_and(|version| version.is_empty() || version.chars().count() > 80)
        || disposition.proxy.warning_codes.len() > 16
        || disposition
            .proxy
            .warning_codes
            .iter()
            .any(|code| !is_safe_warning_code(code))
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "proxy",
            "proxy analyzer metadata and warning codes are invalid",
        ));
    }
    if disposition.reviewer.as_ref().is_some_and(|reviewer| {
        reviewer.reviewer_id.is_empty()
            || reviewer.reviewer_id.chars().count() > 100
            || reviewer.display_name.is_empty()
            || reviewer.display_name.chars().count() > 120
    }) {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "reviewer",
            "human reviewer identifiers must be non-empty bounded text",
        ));
    }
    if disposition.status == MusicQualityStatus::UserSkippedCandidate
        && disposition.reviewer.is_none()
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "reviewer",
            "user_skipped_candidate requires an explicit human reviewer",
        ));
    }
    let pending = matches!(
        disposition.status,
        MusicQualityStatus::Planned
            | MusicQualityStatus::RenderedPendingProxy
            | MusicQualityStatus::ProxyRejectedNeedsRemediation
            | MusicQualityStatus::ProxyInconclusivePendingHumanReview
            | MusicQualityStatus::ProxyPassedPendingHumanReview
    );
    if disposition.status == MusicQualityStatus::Planned && disposition.candidate_sha256.is_some() {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "candidate_sha256",
            "planned disposition requires candidate_sha256=null",
        ));
    }
    if disposition.status != MusicQualityStatus::Planned
        && disposition
            .candidate_sha256
            .as_ref()
            .is_none_or(|hash| !is_lower_sha256(hash))
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "candidate_sha256",
            "rendered or reviewed disposition requires an actual SHA-256",
        ));
    }
    if pending
        && (disposition.reviewer.is_some()
            || disposition.listened_complete
            || disposition.source_quality_review.is_some())
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "quality_disposition",
            "planned and pending dispositions cannot carry human/source review fields",
        ));
    }
    let expected_proxy = match disposition.status {
        MusicQualityStatus::Planned | MusicQualityStatus::RenderedPendingProxy => {
            Some(ProxyStatus::NotRun)
        }
        MusicQualityStatus::ProxyRejectedNeedsRemediation => Some(ProxyStatus::Rejected),
        MusicQualityStatus::ProxyInconclusivePendingHumanReview => Some(ProxyStatus::Inconclusive),
        MusicQualityStatus::ProxyPassedPendingHumanReview => Some(ProxyStatus::Passed),
        _ => None,
    };
    if expected_proxy.is_some_and(|status| disposition.proxy.status != status) {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "proxy.status",
            "quality disposition proxy status is incompatible with the state",
        ));
    }
    if matches!(
        disposition.status,
        MusicQualityStatus::HumanAcceptedForProject
            | MusicQualityStatus::HumanAcceptedWithProxyWarning
            | MusicQualityStatus::SourceQuality90Candidate
    ) && (disposition.reviewer.is_none() || !disposition.listened_complete)
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "reviewer",
            "human acceptance requires an explicit human reviewer and complete listening",
        ));
    }
    if disposition.status == MusicQualityStatus::HumanAcceptedForProject
        && (disposition.proxy.status != ProxyStatus::Passed
            || !disposition.proxy.warning_codes.is_empty())
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "proxy",
            "ordinary human acceptance requires passed proxy with no warnings",
        ));
    }
    if disposition.status == MusicQualityStatus::HumanAcceptedWithProxyWarning
        && (matches!(disposition.proxy.status, ProxyStatus::NotRun)
            || disposition.proxy.warning_codes.is_empty())
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "proxy",
            "warning acceptance requires a completed proxy status and at least one warning",
        ));
    }
    if disposition.status == MusicQualityStatus::SourceQuality90Candidate
        && (disposition.proxy.status != ProxyStatus::Passed
            || !disposition.proxy.warning_codes.is_empty()
            || disposition.source_quality_review.is_none())
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "source_quality_review",
            "source-quality-90 requires trusted resolution evidence and passed clean proxy",
        ));
    }
    if disposition.status != MusicQualityStatus::SourceQuality90Candidate
        && disposition.source_quality_review.is_some()
    {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "source_quality_review",
            "only source_quality_90_candidate may carry source-quality review references",
        ));
    }
    if let Some(reference) = &disposition.source_quality_review {
        validate_source_quality_review_reference(reference, request)?;
    }
    Ok(())
}

fn validate_source_quality_review_reference(
    reference: &SourceQualityReviewReference,
    request: Option<&MusicGenerationRequestV2>,
) -> Result<(), MusicArrangementError> {
    let correct_schemas = reference.review_aggregate_schema_id
        == "https://schemas.local.timbre.dev/music/music-quality-review-aggregate/v1.json"
        && reference.review_aggregate_schema_version == "1.0.0"
        && reference.review_record_schema_id
            == "https://schemas.local.timbre.dev/music/music-quality-review-record/v1.json"
        && reference.review_record_schema_version == "1.0.0";
    let hashes_valid = is_lower_sha256(&reference.review_pack_sha256)
        && is_lower_sha256(&reference.review_aggregate_sha256)
        && reference.review_record_sha256s.len() == 2
        && reference
            .review_record_sha256s
            .iter()
            .all(|hash| is_lower_sha256(hash))
        && reference.review_record_sha256s[0] != reference.review_record_sha256s[1];
    if !correct_schemas || !hashes_valid || !is_blind_label(&reference.candidate_blind_label) {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "source_quality_review",
            "source-quality review references must use exact schema IDs, two distinct hashes, and a blind label",
        ));
    }
    Ok(())
}

/// A narrow seam for a future trusted Batch 6 review resolver. There is intentionally no normal
/// request path that accepts a source-quality status or caller-declared review facts.
pub trait SourceQuality90ResolverPort: Send + Sync {
    fn resolve(
        &self,
        candidate_sha256: &str,
        reference: &SourceQualityReviewReference,
    ) -> Result<(), SourceQuality90ResolverError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceQuality90ResolverError {
    Unavailable,
    EvidenceInvalid,
}

impl Display for SourceQuality90ResolverError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("source-quality-90 resolver is unavailable"),
            Self::EvidenceInvalid => formatter.write_str("source-quality-90 evidence is invalid"),
        }
    }
}

impl std::error::Error for SourceQuality90ResolverError {}

/// The fail-closed default until a trusted ProjectDocument evidence resolver exists.
#[derive(Debug, Default)]
pub struct UnavailableSourceQuality90Resolver;

impl SourceQuality90ResolverPort for UnavailableSourceQuality90Resolver {
    fn resolve(
        &self,
        _candidate_sha256: &str,
        _reference: &SourceQualityReviewReference,
    ) -> Result<(), SourceQuality90ResolverError> {
        Err(SourceQuality90ResolverError::Unavailable)
    }
}

/// Internal submission projection persisted inside the durable outbox. It has no path, worker,
/// model, command, SFZ, or arbitrary instrument selector.
///
/// Batch 2 intentionally retains the full execution fact set even though the current ACE single
/// mix adapter only consumes a subset.  This prevents a later adapter or restart path from
/// silently losing advanced controls, explicit vocal intent, arrangement scope, or the bound
/// plan hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InternalMusicSubmissionV1 {
    schema_version: String,
    submission_id: String,
    request_id: String,
    candidate_id: String,
    seed: u64,
    prompt: String,
    lyrics: Option<String>,
    instrumental: bool,
    duration_frames: u64,
    product_mode: ProductMode,
    style_profile_id: StyleProfileId,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    render_target: Option<RenderTarget>,
    density_profile_id: DensityProfileId,
    vocal_performance: VocalPerformance,
    advanced_controls: Option<AdvancedControls>,
    resolved_render_controls: ResolvedRenderControlsV1,
    section_arrangement_plan: SectionArrangementPlanV1,
    arrangement_plan_sha256: String,
    expert_draft_fingerprint_sha256: Option<String>,
    resolved_prompt_provider_id: Option<String>,
    orchestration_context: Option<MusicArrangementOrchestrationContextV1>,
    /// Versioned initial route/reference facts. This is not a permanent readiness flag: the
    /// dispatcher pre-spawn authority must re-resolve and compare it against live state.
    execution_admission: MusicExecutionAdmissionV1,
}

/// Public read-only execution projection provided to the infrastructure dispatcher.  It is a
/// clone of the persisted outbox payload rather than a transport DTO, so the adapter cannot
/// consult mutable UI state or reconstruct missing facts after restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementExecutionProjectionV1 {
    pub schema_version: String,
    pub submission_id: String,
    pub request_id: String,
    pub candidate_id: String,
    pub seed: u64,
    pub prompt: String,
    pub lyrics: Option<String>,
    pub instrumental: bool,
    pub duration_frames: u64,
    pub product_mode: ProductMode,
    pub style_profile_id: StyleProfileId,
    pub quality_policy: QualityPolicy,
    pub render_scope: RenderScope,
    pub render_target: Option<RenderTarget>,
    pub density_profile_id: DensityProfileId,
    pub vocal_performance: VocalPerformance,
    pub advanced_controls: Option<AdvancedControls>,
    pub resolved_render_controls: ResolvedRenderControlsV1,
    pub section_arrangement_plan: SectionArrangementPlanV1,
    pub arrangement_plan_sha256: String,
    pub expert_draft_fingerprint_sha256: Option<String>,
    pub resolved_prompt_provider_id: Option<String>,
    pub orchestration_context: Option<MusicArrangementOrchestrationContextV1>,
    pub execution_admission: MusicExecutionAdmissionV1,
}

impl InternalMusicSubmissionV1 {
    #[must_use]
    pub fn submission_id(&self) -> &str {
        &self.submission_id
    }

    #[must_use]
    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Returns the exact persisted projection required by a durable execution adapter.
    #[must_use]
    pub fn execution_projection(&self) -> MusicArrangementExecutionProjectionV1 {
        MusicArrangementExecutionProjectionV1 {
            schema_version: self.schema_version.clone(),
            submission_id: self.submission_id.clone(),
            request_id: self.request_id.clone(),
            candidate_id: self.candidate_id.clone(),
            seed: self.seed,
            prompt: self.prompt.clone(),
            lyrics: self.lyrics.clone(),
            instrumental: self.instrumental,
            duration_frames: self.duration_frames,
            product_mode: self.product_mode,
            style_profile_id: self.style_profile_id,
            quality_policy: self.quality_policy,
            render_scope: self.render_scope,
            render_target: self.render_target.clone(),
            density_profile_id: self.density_profile_id,
            vocal_performance: self.vocal_performance.clone(),
            advanced_controls: self.advanced_controls.clone(),
            resolved_render_controls: self.resolved_render_controls.clone(),
            section_arrangement_plan: self.section_arrangement_plan.clone(),
            arrangement_plan_sha256: self.arrangement_plan_sha256.clone(),
            expert_draft_fingerprint_sha256: self.expert_draft_fingerprint_sha256.clone(),
            resolved_prompt_provider_id: self.resolved_prompt_provider_id.clone(),
            orchestration_context: self.orchestration_context.clone(),
            execution_admission: self.execution_admission.clone(),
        }
    }
}

/// Durable receipt returned by an idempotent dispatcher.  A receipt can be constructed by a
/// dispatcher adapter, but it cannot be inserted into the ProjectDocument without the aggregate
/// validator checking its submission binding and fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementDispatchReceiptV1 {
    schema_version: String,
    submission_id: String,
    submission_fingerprint_sha256: String,
    job_reference: String,
}

impl MusicArrangementDispatchReceiptV1 {
    /// Creates a receipt proposed by a durable dispatcher.
    ///
    /// # Errors
    ///
    /// Returns a stable error if the adapter offers malformed identity/fingerprint data.
    pub fn new(
        submission_id: impl Into<String>,
        submission_fingerprint_sha256: impl Into<String>,
        job_reference: impl Into<String>,
    ) -> Result<Self, MusicArrangementDispatchError> {
        let receipt = Self {
            schema_version: "1.0.0".to_owned(),
            submission_id: submission_id.into(),
            submission_fingerprint_sha256: submission_fingerprint_sha256.into(),
            job_reference: job_reference.into(),
        };
        if !is_identifier(&receipt.submission_id, "music-candidate-")
            || !is_lower_sha256(&receipt.submission_fingerprint_sha256)
            || receipt.job_reference.is_empty()
            || receipt.job_reference.len() > 160
            || !receipt.job_reference.chars().all(|character| {
                character.is_ascii_lowercase()
                    || character.is_ascii_digit()
                    || matches!(character, '-' | '_' | '.')
            })
        {
            return Err(MusicArrangementDispatchError::invalid(
                "dispatcher receipt has an invalid identity, fingerprint, or job reference",
            ));
        }
        Ok(receipt)
    }

    #[must_use]
    pub fn job_reference(&self) -> &str {
        &self.job_reference
    }
}

/// A future route/dispatcher receives only a persisted, internal submission projection.
pub trait MusicArrangementDispatcherPort: Send + Sync {
    /// Durable idempotency contract: the same `(submission_id, fingerprint)` returns the same
    /// receipt without creating another job; the same id with a different fingerprint is a
    /// stable conflict.
    fn ensure_enqueued(
        &self,
        submission: &InternalMusicSubmissionV1,
        submission_fingerprint_sha256: &str,
    ) -> Result<MusicArrangementDispatchReceiptV1, MusicArrangementDispatchError>;

    /// Gives a trusted dispatcher one opportunity to requeue the *same* durable job after a
    /// pre-spawn admission failure. The default preserves existing accepted-outbox semantics for
    /// ports that have no generation-ledger recovery capability. It never allocates a new
    /// submission identity or accepts caller supplied route facts.
    fn retry_pre_spawn_failure(
        &self,
        _submission: &InternalMusicSubmissionV1,
        _submission_fingerprint_sha256: &str,
    ) -> Result<Option<MusicArrangementDispatchReceiptV1>, MusicArrangementDispatchError> {
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicArrangementDispatchErrorKind {
    Unavailable,
    IdentityFingerprintConflict,
    InvalidReceipt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicArrangementDispatchError {
    kind: MusicArrangementDispatchErrorKind,
    message: String,
}

impl MusicArrangementDispatchError {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            kind: MusicArrangementDispatchErrorKind::Unavailable,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn identity_fingerprint_conflict(message: impl Into<String>) -> Self {
        Self {
            kind: MusicArrangementDispatchErrorKind::IdentityFingerprintConflict,
            message: message.into(),
        }
    }

    #[must_use]
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            kind: MusicArrangementDispatchErrorKind::InvalidReceipt,
            message: message.into(),
        }
    }

    #[must_use]
    pub const fn kind(&self) -> MusicArrangementDispatchErrorKind {
        self.kind
    }
}

impl Display for MusicArrangementDispatchError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MusicArrangementDispatchError {}

/// Supplies the local-only seed/attempt/candidate identity. It is intentionally absent from the
/// v2 request and injected so tests can be deterministic.
pub trait LocalAttemptIdentityPort: Send + Sync {
    fn allocate(
        &self,
        request: &MusicGenerationRequestV2,
        attempt_number: u64,
    ) -> Result<LocalAttemptIdentity, MusicArrangementError>;
}

/// Default local identity source. The monotonic counter is combined with clock entropy; neither
/// the external request nor a timestamp alone determines an attempt identity.
#[derive(Debug, Default)]
pub struct LocalAttemptIdentityGenerator {
    sequence: AtomicU64,
}

impl LocalAttemptIdentityPort for LocalAttemptIdentityGenerator {
    fn allocate(
        &self,
        request: &MusicGenerationRequestV2,
        attempt_number: u64,
    ) -> Result<LocalAttemptIdentity, MusicArrangementError> {
        if attempt_number == 0 || attempt_number > MAX_SAFE_FRAME {
            return Err(error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "candidate_lineage.attempt_number",
                "attempt number must be a positive cross-language safe integer",
            ));
        }
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let material = format!(
            "{}:{}:{}:{}:{}",
            request.request_id, request.project_id, attempt_number, sequence, nanos
        );
        let hash = sha256_hex(material.as_bytes());
        let seed_material = u64::from_str_radix(&hash[..16], 16).unwrap_or(0);
        let seed = seed_material % (MAX_SAFE_FRAME + 1);
        Ok(LocalAttemptIdentity {
            attempt_id: format!("music-attempt-{}", &hash[..16]),
            attempt_number,
            candidate_id: format!("music-candidate-{}", &hash[16..32]),
            seed,
        })
    }
}

/// A clock only supplies the ProjectDocument saved-at value; it is never a compiler/hash input.
pub trait MusicArrangementClockPort: Send + Sync {
    fn now_rfc3339(&self) -> String;
}

#[derive(Debug, Default)]
pub struct SystemMusicArrangementClock;

impl MusicArrangementClockPort for SystemMusicArrangementClock {
    fn now_rfc3339(&self) -> String {
        let duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let seconds = i64::try_from(duration.as_secs()).unwrap_or(i64::MAX);
        let days = seconds.div_euclid(86_400);
        let seconds_of_day = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_date_from_days(days);
        let hour = seconds_of_day / 3_600;
        let minute = seconds_of_day % 3_600 / 60;
        let second = seconds_of_day % 60;
        format!(
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z",
            duration.subsec_millis()
        )
    }
}

/// A strict versioned extension envelope; it is the only mutable source for B1 arrangements.
///
/// This is intentionally not `Deserialize`: rehydration goes through a private wire DTO and the
/// complete aggregate validator before a value can become a persistence token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementExtensionV1 {
    schema_version: String,
    records: BTreeMap<String, PersistedMusicArrangementRecordV1>,
}

impl Default for MusicArrangementExtensionV1 {
    fn default() -> Self {
        Self {
            schema_version: "1.0.0".to_owned(),
            records: BTreeMap::new(),
        }
    }
}

impl MusicArrangementExtensionV1 {
    #[must_use]
    pub fn record(&self, request_id: &str) -> Option<&PersistedMusicArrangementRecordV1> {
        self.records.get(request_id)
    }

    #[must_use]
    pub fn records(&self) -> impl Iterator<Item = (&str, &PersistedMusicArrangementRecordV1)> {
        self.records
            .iter()
            .map(|(request_id, record)| (request_id.as_str(), record))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicArrangementDispatchStatusV1 {
    Pending,
    Accepted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct MusicArrangementDispatchOutboxV1 {
    status: MusicArrangementDispatchStatusV1,
    receipt: Option<MusicArrangementDispatchReceiptV1>,
}

impl MusicArrangementDispatchOutboxV1 {
    fn pending() -> Self {
        Self {
            status: MusicArrangementDispatchStatusV1::Pending,
            receipt: None,
        }
    }

    fn accepted(receipt: MusicArrangementDispatchReceiptV1) -> Self {
        Self {
            status: MusicArrangementDispatchStatusV1::Accepted,
            receipt: Some(receipt),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PersistedMusicArrangementRecordV1 {
    schema_version: String,
    compiler_version: String,
    lexicon_version: String,
    request_fingerprint_sha256: String,
    persistent_fingerprint_sha256: String,
    compiled_arrangement: CompiledArrangement,
    music_design_plan: MusicDesignPlanV2,
    /// Starts equal to the aggregate's immutable initial disposition. Future trusted batches may
    /// advance this independently without rewriting the initial-plan fact.
    current_quality_disposition: MusicQualityDispositionV1,
    local_attempt_identity: LocalAttemptIdentity,
    internal_submission: InternalMusicSubmissionV1,
    submission_fingerprint_sha256: String,
    dispatch: MusicArrangementDispatchOutboxV1,
}

impl PersistedMusicArrangementRecordV1 {
    #[must_use]
    pub fn request_fingerprint_sha256(&self) -> &str {
        &self.request_fingerprint_sha256
    }

    #[must_use]
    pub fn persistent_fingerprint_sha256(&self) -> &str {
        &self.persistent_fingerprint_sha256
    }

    #[must_use]
    pub fn local_attempt_identity(&self) -> &LocalAttemptIdentity {
        &self.local_attempt_identity
    }

    #[must_use]
    pub fn dispatch_status(&self) -> MusicArrangementDispatchStatusV1 {
        self.dispatch.status
    }

    #[must_use]
    pub fn dispatch_receipt(&self) -> Option<&MusicArrangementDispatchReceiptV1> {
        self.dispatch.receipt.as_ref()
    }

    #[must_use]
    pub fn request_id(&self) -> &str {
        &self.music_design_plan.generation_request.request_id
    }

    #[must_use]
    pub fn candidate_id(&self) -> &str {
        &self.local_attempt_identity.candidate_id
    }

    #[must_use]
    pub fn generation_request(&self) -> &MusicGenerationRequestV2 {
        &self.music_design_plan.generation_request
    }

    #[must_use]
    pub fn arrangement_plan_sha256(&self) -> &str {
        &self.compiled_arrangement.canonical_plan_sha256
    }

    #[must_use]
    pub fn quality_status(&self) -> MusicQualityStatus {
        self.current_quality_disposition.status
    }
}

/// Returned both for a newly persisted request and an idempotent replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedMusicGeneration {
    record: PersistedMusicArrangementRecordV1,
    idempotent_replay: bool,
}

/// A bounded, typed result for the last admission boundary immediately before a local worker
/// may be started.  The generation ledger deliberately stores only this safe code/message pair;
/// it never receives a route snapshot, filesystem path, or ModelPack location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicArrangementPreSpawnAdmissionFailure {
    code: String,
    guidance: String,
}

impl MusicArrangementPreSpawnAdmissionFailure {
    #[must_use]
    pub fn new(code: impl Into<String>, guidance: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            guidance: guidance.into(),
        }
    }

    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    #[must_use]
    pub fn guidance(&self) -> &str {
        &self.guidance
    }
}

/// Revalidates a durable arrangement submission immediately before the generation engine is
/// allowed to start a worker.  The opaque handle contains only the persisted submission identity
/// and its canonical fingerprint; implementations must reload the private submission record
/// rather than trusting process-local request state.
pub trait MusicArrangementPreSpawnAdmissionPort: Send + Sync {
    fn revalidate_before_worker_start(
        &self,
        submission_id: &str,
        submission_fingerprint_sha256: &str,
    ) -> Result<(), MusicArrangementPreSpawnAdmissionFailure>;
}

/// Deferred, one-time composition bridge for the circular relationship between the durable
/// arrangement use case and the generation dispatcher.  It never contains an admission result:
/// it merely hands the worker boundary the trusted service that will reload and re-resolve the
/// durable record.  An uninstalled registry fails closed.
#[derive(Clone, Default)]
pub struct MusicArrangementPreSpawnAdmissionRegistry {
    authority: Arc<Mutex<Option<Arc<dyn MusicArrangementPreSpawnAdmissionPort>>>>,
}

impl std::fmt::Debug for MusicArrangementPreSpawnAdmissionRegistry {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MusicArrangementPreSpawnAdmissionRegistry")
            .finish_non_exhaustive()
    }
}

impl MusicArrangementPreSpawnAdmissionRegistry {
    /// Installs exactly one trusted production authority during composition. Replacing a live
    /// authority would make the worker boundary depend on mutable process state, so it is
    /// rejected rather than silently swapped.
    pub fn install(
        &self,
        authority: Arc<dyn MusicArrangementPreSpawnAdmissionPort>,
    ) -> Result<(), MusicArrangementPreSpawnAdmissionFailure> {
        let mut slot = self
            .authority
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if slot.is_some() {
            return Err(MusicArrangementPreSpawnAdmissionFailure::new(
                "ARRANGEMENT_ROUTE_UNAVAILABLE",
                "the local pre-spawn arrangement authority is already configured",
            ));
        }
        *slot = Some(authority);
        Ok(())
    }
}

impl MusicArrangementPreSpawnAdmissionPort for MusicArrangementPreSpawnAdmissionRegistry {
    fn revalidate_before_worker_start(
        &self,
        submission_id: &str,
        submission_fingerprint_sha256: &str,
    ) -> Result<(), MusicArrangementPreSpawnAdmissionFailure> {
        let authority = self
            .authority
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .ok_or_else(|| {
                MusicArrangementPreSpawnAdmissionFailure::new(
                    "ARRANGEMENT_ROUTE_UNAVAILABLE",
                    "the local pre-spawn arrangement authority is unavailable",
                )
            })?;
        authority.revalidate_before_worker_start(submission_id, submission_fingerprint_sha256)
    }
}

/// Safe candidate-only projection for UI and MCP list views.  A queued, accepted, or rendered
/// job is never described here as final project acceptance; the immutable quality disposition
/// remains visible as its own state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicArrangementCandidateProjectionV2 {
    pub request_id: String,
    pub candidate_id: String,
    pub product_mode: ProductMode,
    pub style_profile_id: StyleProfileId,
    pub quality_policy: QualityPolicy,
    pub render_scope: RenderScope,
    pub density_profile_id: DensityProfileId,
    pub quality_status: MusicQualityStatus,
    pub dispatch_status: MusicArrangementDispatchStatusV1,
    pub job_reference: Option<String>,
    pub arrangement_plan_sha256: String,
}

impl PreparedMusicGeneration {
    #[must_use]
    pub fn record(&self) -> &PersistedMusicArrangementRecordV1 {
        &self.record
    }

    #[must_use]
    pub const fn is_idempotent_replay(&self) -> bool {
        self.idempotent_replay
    }

    #[must_use]
    pub fn candidate_id(&self) -> &str {
        self.record.candidate_id()
    }

    #[must_use]
    pub fn job_reference(&self) -> Option<&str> {
        self.record
            .dispatch_receipt()
            .map(MusicArrangementDispatchReceiptV1::job_reference)
    }
}

/// Creates the authoritative arrangement plan and persists it before delegating queue work.
/// There is deliberately no local Mutex: contention is resolved against ProjectDocument revision.
#[derive(Clone)]
pub struct PrepareAndSubmitMusicGeneration {
    store: Arc<dyn ProjectDocumentStorePort>,
    compiler: ArrangementCompiler,
    identity_source: Arc<dyn LocalAttemptIdentityPort>,
    clock: Arc<dyn MusicArrangementClockPort>,
    execution_admission: Arc<dyn MusicExecutionAdmissionPort>,
    dispatcher: Arc<dyn MusicArrangementDispatcherPort>,
}

impl std::fmt::Debug for PrepareAndSubmitMusicGeneration {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PrepareAndSubmitMusicGeneration")
            .field("compiler", &self.compiler)
            .finish_non_exhaustive()
    }
}

impl PrepareAndSubmitMusicGeneration {
    #[must_use]
    pub fn new(
        store: Arc<dyn ProjectDocumentStorePort>,
        compiler: ArrangementCompiler,
        identity_source: Arc<dyn LocalAttemptIdentityPort>,
        clock: Arc<dyn MusicArrangementClockPort>,
        execution_admission: Arc<dyn MusicExecutionAdmissionPort>,
        dispatcher: Arc<dyn MusicArrangementDispatcherPort>,
    ) -> Self {
        Self {
            store,
            compiler,
            identity_source,
            clock,
            execution_admission,
            dispatcher,
        }
    }

    /// Lists persisted Batch 2 candidate projections without compiling, dispatching, or reading
    /// generation output.  Strict extension decoding remains the only source of this view.
    pub fn list_candidates(
        &self,
    ) -> Result<Vec<MusicArrangementCandidateProjectionV2>, MusicArrangementError> {
        let current = self.store.load().map_err(|_| {
            error_for(
                None,
                MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
                "project_document",
                "ProjectDocument load failed while listing music candidates",
            )
        })?;
        let extension = match current
            .document()
            .extensions()
            .get(MUSIC_ARRANGEMENT_EXTENSION_KEY)
        {
            Some(value) => decode_arrangement_extension_value(value, None)?,
            None => MusicArrangementExtensionV1::default(),
        };
        Ok(extension
            .records()
            .map(|(_, record)| MusicArrangementCandidateProjectionV2 {
                request_id: record.request_id().to_owned(),
                candidate_id: record.candidate_id().to_owned(),
                product_mode: record.generation_request().product_mode,
                style_profile_id: record.generation_request().style_profile_id,
                quality_policy: record.generation_request().quality_policy,
                render_scope: record.generation_request().render_scope,
                density_profile_id: record.generation_request().density_profile_id,
                quality_status: record.quality_status(),
                dispatch_status: record.dispatch_status(),
                job_reference: record
                    .dispatch_receipt()
                    .map(MusicArrangementDispatchReceiptV1::job_reference)
                    .map(str::to_owned),
                arrangement_plan_sha256: record.arrangement_plan_sha256().to_owned(),
            })
            .collect())
    }

    /// Performs the read-only ProjectDocument checks that must precede an expert Prompt Writer
    /// call.  It does not persist, allocate an attempt, or touch a dispatcher.
    pub fn preflight_submission(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<(), MusicArrangementError> {
        request.validate()?;
        let current = self.store.load().map_err(|_| {
            error_for(
                Some(request),
                MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
                "project_document",
                "ProjectDocument load failed during local music preflight",
            )
        })?;
        validate_document_project_id(request, current.document())?;
        let extension = decode_arrangement_extension(current.document(), request)?;
        validate_parent_candidate(request, &extension)
    }

    /// Resolves the current, trusted ModelPack route and reference closure before any Prompt
    /// Writer, ProjectDocument pending CAS, or dispatcher side effect.  The returned value is a
    /// private immutable snapshot only; worker start still performs live revalidation.
    pub fn admit_execution(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<MusicExecutionAdmissionV1, MusicExecutionAdmissionError> {
        request
            .validate()
            .map_err(MusicExecutionAdmissionError::Arrangement)?;
        let current = self.store.load().map_err(|_| {
            MusicExecutionAdmissionError::Arrangement(error_for(
                Some(request),
                MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
                "project_document",
                "ProjectDocument load failed during execution admission",
            ))
        })?;
        validate_document_project_id(request, current.document())
            .map_err(MusicExecutionAdmissionError::Arrangement)?;
        let extension = decode_arrangement_extension(current.document(), request)
            .map_err(MusicExecutionAdmissionError::Arrangement)?;
        validate_parent_candidate(request, &extension)
            .map_err(MusicExecutionAdmissionError::Arrangement)?;
        let compiled = self
            .compiler
            .compile(request)
            .map_err(MusicExecutionAdmissionError::Arrangement)?;
        self.execution_admission
            .admit_pre_submit(current.document(), request, &compiled)
    }

    /// Looks up a previously persisted expert origin before any Prompt Writer call.  The origin
    /// fingerprint is stored inside the durable outbox record, so a restart never relies on an
    /// in-memory deduplication map.
    pub fn replay_expert_if_present(
        &self,
        draft_request: &MusicGenerationRequestV2,
        requested_provider_id: Option<&str>,
        orchestration_context: Option<&MusicArrangementOrchestrationContextV1>,
    ) -> Result<Option<PreparedMusicGeneration>, MusicArrangementError> {
        draft_request.validate()?;
        if let Some(context) = orchestration_context {
            context.validate()?;
        }
        let current = self.store.load().map_err(|_| {
            error_for(
                Some(draft_request),
                MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
                "project_document",
                "ProjectDocument load failed while resolving expert replay",
            )
        })?;
        validate_document_project_id(draft_request, current.document())?;
        let extension = decode_arrangement_extension(current.document(), draft_request)?;
        let Some(existing) = extension.records.get(&draft_request.request_id) else {
            return Ok(None);
        };
        let Some(stored_provider_id) = existing
            .internal_submission
            .resolved_prompt_provider_id
            .as_deref()
        else {
            return Err(expert_replay_conflict(draft_request));
        };
        let Some(stored_fingerprint) = existing
            .internal_submission
            .expert_draft_fingerprint_sha256
            .as_deref()
        else {
            return Err(expert_replay_conflict(draft_request));
        };
        let requested_provider_id = requested_provider_id
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if requested_provider_id.is_some_and(|provider_id| provider_id != stored_provider_id)
            || existing.internal_submission.orchestration_context.as_ref() != orchestration_context
        {
            return Err(expert_replay_conflict(draft_request));
        }
        let expected_fingerprint = canonical_expert_draft_fingerprint(
            draft_request,
            stored_provider_id,
            orchestration_context,
        )?;
        if stored_fingerprint != expected_fingerprint {
            return Err(expert_replay_conflict(draft_request));
        }
        let final_request = existing.music_design_plan.generation_request.clone();
        self.recover_dispatch(
            &final_request,
            current,
            &existing.request_fingerprint_sha256,
            true,
        )
        .map(Some)
    }

    /// Validates, persists a durable pending outbox via bounded CAS, then asks a dispatcher to
    /// idempotently ensure the persisted submission is enqueued. No dispatcher invocation can
    /// occur when the initial ProjectDocument commit fails.
    pub fn prepare_and_submit(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<PreparedMusicGeneration, MusicArrangementError> {
        self.prepare_and_submit_with_context(request, None)
    }

    /// Same durable Batch 1 authority with a strict, hash-bound Batch 2 orchestration context.
    /// Product entry points must validate the delivery root through their registered-root
    /// admission port before calling this method; this method independently validates the
    /// persisted context shape before any ProjectDocument load or pending CAS.
    pub fn prepare_and_submit_with_context(
        &self,
        request: &MusicGenerationRequestV2,
        orchestration_context: Option<MusicArrangementOrchestrationContextV1>,
    ) -> Result<PreparedMusicGeneration, MusicArrangementError> {
        self.prepare_and_submit_with_context_and_expert_draft(
            request,
            orchestration_context,
            None,
            None,
        )
    }

    /// Batch 2 expert variant. The origin fingerprint is a local hash of the strict draft,
    /// selected provider identity, and delivery context. It enables retrying the same expert
    /// request without a second Prompt Writer call while never exposing user text in the outbox.
    pub fn prepare_and_submit_with_context_and_expert_draft(
        &self,
        request: &MusicGenerationRequestV2,
        orchestration_context: Option<MusicArrangementOrchestrationContextV1>,
        expert_draft_fingerprint_sha256: Option<String>,
        resolved_prompt_provider_id: Option<String>,
    ) -> Result<PreparedMusicGeneration, MusicArrangementError> {
        request.validate()?;
        validate_execution_vocal_lyrics(request)?;
        if let Some(context) = &orchestration_context {
            context.validate()?;
        }
        validate_expert_prompt_provenance(
            request,
            expert_draft_fingerprint_sha256.as_deref(),
            resolved_prompt_provider_id.as_deref(),
        )?;
        let execution_admission = self
            .admit_execution(request)
            .map_err(|error| execution_admission_error_for_request(request, error))?;
        let request_fingerprint_sha256 = canonical_sha256(&RequestReplayFingerprint {
            request,
            orchestration_context: orchestration_context.as_ref(),
            expert_draft_fingerprint_sha256: expert_draft_fingerprint_sha256.as_deref(),
            resolved_prompt_provider_id: resolved_prompt_provider_id.as_deref(),
            execution_admission: ExecutionAdmissionReplayFingerprint::from(&execution_admission),
            compiler_version: self.compiler.compiler_version(),
            lexicon_version: self.compiler.lexicon_version(),
        })?;
        let mut current = self
            .store
            .load()
            .map_err(|_| persistence_error(request, "load"))?;
        for _ in 0..PROJECT_DOCUMENT_CAS_RETRY_LIMIT {
            validate_document_project_id(request, current.document())?;
            let mut extension = decode_arrangement_extension(current.document(), request)?;
            if let Some(existing) = extension.records.get(&request.request_id) {
                if existing.request_fingerprint_sha256 == request_fingerprint_sha256 {
                    return self.recover_dispatch(
                        request,
                        current,
                        &request_fingerprint_sha256,
                        true,
                    );
                }
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementDispatchConflict,
                    "request_id",
                    "request_id is already bound to a different canonical request fingerprint",
                ));
            }
            validate_parent_candidate(request, &extension)?;
            let attempt_number = next_attempt_number(&extension, request)?;
            let identity = self.identity_source.allocate(request, attempt_number)?;
            validate_local_identity(request, &identity)?;
            let compiled = self.compiler.compile(request)?;
            validate_actual_render_target(request, &compiled.section_arrangement_plan)?;
            let design_plan = design_plan_from_compiled(request, &compiled, &identity);
            design_plan.validate_semantics()?;
            let current_quality_disposition = design_plan.initial_quality_disposition.clone();
            let internal_submission = internal_submission_from_compiled(
                &design_plan.generation_request,
                &compiled,
                &identity,
                orchestration_context.clone(),
                expert_draft_fingerprint_sha256.clone(),
                resolved_prompt_provider_id.clone(),
                execution_admission.clone(),
            );
            let submission_fingerprint_sha256 = canonical_sha256(&internal_submission)?;
            let persistent_fingerprint_sha256 =
                canonical_sha256(&PersistentArrangementFingerprint {
                    request_fingerprint_sha256: &request_fingerprint_sha256,
                    compiled_arrangement: &compiled,
                    music_design_plan: &design_plan,
                    local_attempt_identity: &identity,
                    internal_submission: &internal_submission,
                    submission_fingerprint_sha256: &submission_fingerprint_sha256,
                    compiler_version: self.compiler.compiler_version(),
                    lexicon_version: self.compiler.lexicon_version(),
                })?;
            let record = PersistedMusicArrangementRecordV1 {
                schema_version: "1.0.0".to_owned(),
                compiler_version: self.compiler.compiler_version().to_owned(),
                lexicon_version: self.compiler.lexicon_version().to_owned(),
                request_fingerprint_sha256: request_fingerprint_sha256.clone(),
                persistent_fingerprint_sha256,
                compiled_arrangement: compiled,
                music_design_plan: design_plan,
                current_quality_disposition,
                local_attempt_identity: identity,
                internal_submission,
                submission_fingerprint_sha256,
                dispatch: MusicArrangementDispatchOutboxV1::pending(),
            };
            extension
                .records
                .insert(request.request_id.clone(), record.clone());
            let mut next = current.document().clone();
            let extension_value = extension_to_value(&extension, request)?;
            next.set_extension(
                MUSIC_ARRANGEMENT_EXTENSION_KEY,
                extension_value,
                self.clock.now_rfc3339(),
            )
            .map_err(|_| persistence_error(request, "update arrangement extension"))?;
            let expected_revision = current.revision();
            let next = ValidatedProjectDocument::new(next)
                .map_err(|_| persistence_error(request, "validate arrangement extension"))?;
            match self
                .store
                .compare_and_swap(expected_revision, &next)
                .map_err(|_| persistence_error(request, "compare-and-swap arrangement extension"))?
            {
                ProjectDocumentStoreCasOutcome::Applied { document } => {
                    return self.recover_dispatch(
                        request,
                        document,
                        &request_fingerprint_sha256,
                        false,
                    );
                }
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.revision",
            "project document changed concurrently; retry limit was reached",
        ))
    }

    /// Drives an already persisted outbox record to accepted.  Every retry uses the exact
    /// persisted submission id and fingerprint; it never allocates another local attempt.
    fn recover_dispatch(
        &self,
        request: &MusicGenerationRequestV2,
        mut current: ValidatedProjectDocument,
        request_fingerprint_sha256: &str,
        idempotent_replay: bool,
    ) -> Result<PreparedMusicGeneration, MusicArrangementError> {
        for _ in 0..DISPATCH_ACK_CAS_RETRY_LIMIT {
            validate_document_project_id(request, current.document())?;
            let mut extension = decode_arrangement_extension(current.document(), request)?;
            let Some(existing) = extension.records.get(&request.request_id).cloned() else {
                return Err(persistence_error(
                    request,
                    "recover missing arrangement record",
                ));
            };
            if existing.request_fingerprint_sha256 != request_fingerprint_sha256 {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementDispatchConflict,
                    "request_id",
                    "request_id changed fingerprint while recovering a durable dispatch",
                ));
            }
            if existing.dispatch.status == MusicArrangementDispatchStatusV1::Accepted {
                if let Some(receipt) = self
                    .dispatcher
                    .retry_pre_spawn_failure(
                        &existing.internal_submission,
                        &existing.submission_fingerprint_sha256,
                    )
                    .map_err(|error| match error.kind() {
                        MusicArrangementDispatchErrorKind::IdentityFingerprintConflict => error_for(
                            Some(request),
                            MusicArrangementErrorCode::ArrangementDispatchConflict,
                            "dispatch.submission_fingerprint_sha256",
                            "dispatcher reports the persisted submission id is bound to another fingerprint",
                        ),
                        MusicArrangementDispatchErrorKind::Unavailable
                        | MusicArrangementDispatchErrorKind::InvalidReceipt => error_for(
                            Some(request),
                            MusicArrangementErrorCode::ArrangementDispatchPending,
                            "dispatch",
                            "the accepted arrangement job remains unavailable for same-identity pre-spawn retry",
                        ),
                    })?
                    && !dispatch_receipt_matches_record(&existing, &receipt)
                {
                    return Err(error_for(
                        Some(request),
                        MusicArrangementErrorCode::ArrangementDispatchConflict,
                        "dispatch.receipt",
                        "same-identity pre-spawn retry returned a receipt outside the durable record",
                    ));
                }
                return Ok(PreparedMusicGeneration {
                    record: existing,
                    idempotent_replay,
                });
            }

            let receipt = self
                .dispatcher
                .ensure_enqueued(
                    &existing.internal_submission,
                    &existing.submission_fingerprint_sha256,
                )
                .map_err(|error| match error.kind() {
                    MusicArrangementDispatchErrorKind::IdentityFingerprintConflict => error_for(
                        Some(request),
                        MusicArrangementErrorCode::ArrangementDispatchConflict,
                        "dispatch.submission_fingerprint_sha256",
                        "dispatcher reports the persisted submission id is bound to another fingerprint",
                    ),
                    MusicArrangementDispatchErrorKind::Unavailable
                    | MusicArrangementDispatchErrorKind::InvalidReceipt => error_for(
                        Some(request),
                        MusicArrangementErrorCode::ArrangementDispatchPending,
                        "dispatch",
                        "arrangement is durably pending; retry will use the same submission identity",
                    ),
                })?;
            if !dispatch_receipt_matches_record(&existing, &receipt) {
                return Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementDispatchConflict,
                    "dispatch.receipt",
                    "dispatcher receipt is not bound to the persisted submission identity and fingerprint",
                ));
            }

            let mut accepted = existing.clone();
            accepted.dispatch = MusicArrangementDispatchOutboxV1::accepted(receipt);
            extension
                .records
                .insert(request.request_id.clone(), accepted.clone());
            let mut next = current.document().clone();
            next.set_extension(
                MUSIC_ARRANGEMENT_EXTENSION_KEY,
                extension_to_value(&extension, request)?,
                self.clock.now_rfc3339(),
            )
            .map_err(|_| persistence_error(request, "acknowledge arrangement dispatch"))?;
            let expected_revision = current.revision();
            let next = ValidatedProjectDocument::new(next).map_err(|_| {
                persistence_error(request, "validate accepted arrangement dispatch")
            })?;
            match self
                .store
                .compare_and_swap(expected_revision, &next)
                .map_err(|_| persistence_error(request, "acknowledge arrangement dispatch"))?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => {
                    return Ok(PreparedMusicGeneration {
                        record: accepted,
                        idempotent_replay,
                    });
                }
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(persistence_error(
            request,
            "acknowledge arrangement dispatch after bounded CAS retries",
        ))
    }
}

impl MusicArrangementPreSpawnAdmissionPort for PrepareAndSubmitMusicGeneration {
    fn revalidate_before_worker_start(
        &self,
        submission_id: &str,
        submission_fingerprint_sha256: &str,
    ) -> Result<(), MusicArrangementPreSpawnAdmissionFailure> {
        if !is_identifier(submission_id, "music-candidate-")
            || !is_lower_sha256(submission_fingerprint_sha256)
        {
            return Err(MusicArrangementPreSpawnAdmissionFailure::new(
                "ARRANGEMENT_ROUTE_UNAVAILABLE",
                "the queued arrangement submission identity is invalid",
            ));
        }
        let current = self.store.load().map_err(|_| {
            MusicArrangementPreSpawnAdmissionFailure::new(
                "PROJECT_DOCUMENT_PERSISTENCE_FAILED",
                "the authoritative ProjectDocument could not be loaded before worker start",
            )
        })?;
        let extension = match current
            .document()
            .extensions()
            .get(MUSIC_ARRANGEMENT_EXTENSION_KEY)
        {
            Some(value) => decode_arrangement_extension_value(value, None).map_err(|_| {
                MusicArrangementPreSpawnAdmissionFailure::new(
                    "ARRANGEMENT_ROUTE_UNAVAILABLE",
                    "the durable arrangement admission record is missing or invalid",
                )
            })?,
            None => {
                return Err(MusicArrangementPreSpawnAdmissionFailure::new(
                    "ARRANGEMENT_ROUTE_UNAVAILABLE",
                    "the durable arrangement admission record is unavailable",
                ));
            }
        };
        let mut matches = extension
            .records
            .values()
            .filter(|record| record.internal_submission.submission_id() == submission_id);
        let Some(record) = matches.next() else {
            return Err(MusicArrangementPreSpawnAdmissionFailure::new(
                "ARRANGEMENT_ROUTE_UNAVAILABLE",
                "the durable arrangement submission is unavailable",
            ));
        };
        if matches.next().is_some()
            || record.submission_fingerprint_sha256 != submission_fingerprint_sha256
        {
            return Err(MusicArrangementPreSpawnAdmissionFailure::new(
                "ARRANGEMENT_ROUTE_UNAVAILABLE",
                "the durable arrangement submission identity does not close",
            ));
        }
        self.execution_admission
            .revalidate_pre_spawn(
                current.document(),
                &record.music_design_plan.generation_request,
                &record.compiled_arrangement,
                &record.internal_submission.execution_admission,
            )
            .map_err(pre_spawn_admission_failure)
    }
}

fn pre_spawn_admission_failure(
    error: MusicExecutionAdmissionError,
) -> MusicArrangementPreSpawnAdmissionFailure {
    match error {
        MusicExecutionAdmissionError::ModelRuntime(error) => {
            MusicArrangementPreSpawnAdmissionFailure::new(
                error.stable_code(),
                "the current local ModelPack route admission did not close before worker start",
            )
        }
        MusicExecutionAdmissionError::Arrangement(error) => {
            MusicArrangementPreSpawnAdmissionFailure::new(
                error.stable_code(),
                "the current arrangement route or reference admission did not close before worker start",
            )
        }
    }
}

/// Enforces the execution-only vocal/lyrics closure. Expert drafts deliberately retain
/// `lyrics=null` before Prompt Writer; this validator is therefore called only after text has
/// been assembled and at the durable submission boundary, never by draft preview/preflight.
pub(crate) fn validate_execution_vocal_lyrics(
    request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    validate_execution_vocal_lyrics_parts(
        Some(request),
        &request.vocal_performance,
        request.vocal_performance.presence == VocalPresence::Instrumental,
        request.lyrics.as_deref(),
    )
}

fn validate_execution_vocal_lyrics_parts(
    request: Option<&MusicGenerationRequestV2>,
    vocal_performance: &VocalPerformance,
    instrumental: bool,
    lyrics: Option<&str>,
) -> Result<(), MusicArrangementError> {
    let expected_instrumental = vocal_performance.presence == VocalPresence::Instrumental;
    if instrumental != expected_instrumental {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "instrumental",
            "execution instrumental flag must match the persisted vocal presence",
        ));
    }
    if instrumental {
        if lyrics.is_some_and(|value| value.trim().eq_ignore_ascii_case("[Instrumental]")) {
            return Err(error_for(
                request,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "lyrics",
                "the legacy instrumental sentinel is adapter-only and must not be persisted",
            ));
        }
        return Ok(());
    }
    let Some(lyrics) = lyrics else {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "lyrics",
            "vocal execution requires non-empty lyrics from the Prompt Writer",
        ));
    };
    let trimmed = lyrics.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("[Instrumental]") {
        return Err(error_for(
            request,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "lyrics",
            "vocal execution requires real non-instrumental lyrics from the Prompt Writer",
        ));
    }
    validate_text(request, "lyrics", lyrics, MAX_LYRICS_CHARS)
}

fn validate_expert_prompt_provenance(
    request: &MusicGenerationRequestV2,
    expert_draft_fingerprint_sha256: Option<&str>,
    resolved_prompt_provider_id: Option<&str>,
) -> Result<(), MusicArrangementError> {
    match (expert_draft_fingerprint_sha256, resolved_prompt_provider_id) {
        (None, None) => Ok(()),
        (Some(fingerprint), Some(provider_id))
            if request.product_mode == ProductMode::Expert
                && is_lower_sha256(fingerprint)
                && is_canonical_prompt_provider_id(provider_id) =>
        {
            Ok(())
        }
        (Some(fingerprint), _) if !is_lower_sha256(fingerprint) => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "expert_draft_fingerprint_sha256",
            "expert draft fingerprint must be a lowercase SHA-256 hash",
        )),
        (_, Some(_)) if request.product_mode != ProductMode::Expert => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "resolved_prompt_provider_id",
            "resolved Prompt Writer provenance is only valid for expert submissions",
        )),
        (_, Some(provider_id)) if !is_canonical_prompt_provider_id(provider_id) => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "resolved_prompt_provider_id",
            "resolved Prompt Writer provider id must be a canonical bounded provider identifier",
        )),
        _ => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "resolved_prompt_provider_id",
            "expert draft fingerprint and resolved Prompt Writer provider id must be present together",
        )),
    }
}

fn is_canonical_prompt_provider_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value == value.trim()
        && !value.chars().any(char::is_control)
}

/// Hashes the strict local expert draft with the actual selected Prompt Writer identity. The
/// identity is resolved locally and never accepted as an IPC/MCP field.
pub(crate) fn canonical_expert_draft_fingerprint(
    request: &MusicGenerationRequestV2,
    resolved_prompt_provider_id: &str,
    orchestration_context: Option<&MusicArrangementOrchestrationContextV1>,
) -> Result<String, MusicArrangementError> {
    if !is_canonical_prompt_provider_id(resolved_prompt_provider_id) {
        return Err(MusicArrangementError::plan_invalid(
            request,
            "resolved_prompt_provider_id",
            "resolved Prompt Writer provider id must be a canonical bounded provider identifier",
        ));
    }
    #[derive(Serialize)]
    #[serde(deny_unknown_fields)]
    struct ExpertDraftFingerprint<'a> {
        request: &'a MusicGenerationRequestV2,
        resolved_prompt_provider_id: &'a str,
        orchestration_context: Option<&'a MusicArrangementOrchestrationContextV1>,
        route: &'static str,
    }
    canonical_sha256(&ExpertDraftFingerprint {
        request,
        resolved_prompt_provider_id,
        orchestration_context,
        route: ACE_SINGLE_MIX_CANDIDATE_ROUTE,
    })
}

fn expert_replay_conflict(request: &MusicGenerationRequestV2) -> MusicArrangementError {
    error_for(
        Some(request),
        MusicArrangementErrorCode::ArrangementDispatchConflict,
        "request_id",
        "request_id is already bound to a different durable music submission",
    )
}

fn execution_admission_error_for_request(
    request: &MusicGenerationRequestV2,
    error: MusicExecutionAdmissionError,
) -> MusicArrangementError {
    match error {
        MusicExecutionAdmissionError::Arrangement(error) => error,
        // Product entry facades call `admit_execution` themselves and preserve this concrete
        // ModelPack error before Prompt Writer/persistence. This fallback keeps direct internal
        // use-case callers fail-closed without teaching the durable arrangement contract about
        // infrastructure paths or ModelPack internals.
        MusicExecutionAdmissionError::ModelRuntime(_) => MusicArrangementError::route_unavailable(
            request,
            "modelpack_route_dependency",
            "the current local ModelPack cannot form the required execution route closure",
        ),
    }
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct RequestReplayFingerprint<'a> {
    request: &'a MusicGenerationRequestV2,
    orchestration_context: Option<&'a MusicArrangementOrchestrationContextV1>,
    expert_draft_fingerprint_sha256: Option<&'a str>,
    resolved_prompt_provider_id: Option<&'a str>,
    execution_admission: ExecutionAdmissionReplayFingerprint<'a>,
    compiler_version: &'a str,
    lexicon_version: &'a str,
}

/// A replay key binds the complete route/reference *identity* but intentionally excludes the
/// observed ProjectDocument revision. The initial revision remains inside the private durable
/// `execution_admission` and therefore the submission/persistent fingerprints; ordinary ledger
/// checkpoints advance that revision after the first admission and must not turn an identical
/// request into a second candidate. The mapping fingerprint is the authoritative comparable
/// reference identity at both pre-submit and pre-spawn.
#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct ExecutionAdmissionReplayFingerprint<'a> {
    schema_version: &'a str,
    route_assessment: &'a crate::ArrangementRouteAssessmentV1,
    reference_snapshot: ReferenceSnapshotReplayFingerprint<'a>,
}

impl<'a> From<&'a MusicExecutionAdmissionV1> for ExecutionAdmissionReplayFingerprint<'a> {
    fn from(value: &'a MusicExecutionAdmissionV1) -> Self {
        Self {
            schema_version: &value.schema_version,
            route_assessment: &value.route_assessment,
            reference_snapshot: ReferenceSnapshotReplayFingerprint {
                schema_version: &value.reference_snapshot.schema_version,
                scope: value.reference_snapshot.scope,
                asset_id: value.reference_snapshot.asset_id.as_deref(),
                rights_record_id: value.reference_snapshot.rights_record_id.as_deref(),
                media_sha256: value.reference_snapshot.media_sha256.as_deref(),
                review_fingerprint_sha256: value
                    .reference_snapshot
                    .review_fingerprint_sha256
                    .as_deref(),
                project_mapping_fingerprint_sha256: &value
                    .reference_snapshot
                    .project_mapping_fingerprint_sha256,
            },
        }
    }
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct ReferenceSnapshotReplayFingerprint<'a> {
    schema_version: &'a str,
    scope: ReferenceScope,
    asset_id: Option<&'a str>,
    rights_record_id: Option<&'a str>,
    media_sha256: Option<&'a str>,
    review_fingerprint_sha256: Option<&'a str>,
    project_mapping_fingerprint_sha256: &'a str,
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct PersistentArrangementFingerprint<'a> {
    request_fingerprint_sha256: &'a str,
    compiled_arrangement: &'a CompiledArrangement,
    music_design_plan: &'a MusicDesignPlanV2,
    local_attempt_identity: &'a LocalAttemptIdentity,
    internal_submission: &'a InternalMusicSubmissionV1,
    submission_fingerprint_sha256: &'a str,
    compiler_version: &'a str,
    lexicon_version: &'a str,
}

fn design_plan_from_compiled(
    request: &MusicGenerationRequestV2,
    compiled: &CompiledArrangement,
    identity: &LocalAttemptIdentity,
) -> MusicDesignPlanV2 {
    MusicDesignPlanV2 {
        schema_version: "2.0.0".to_owned(),
        plan_id: format!(
            "music-design-v2-{}",
            suffix_from_hash(&compiled.canonical_plan_sha256)
        ),
        project_id: request.project_id.clone(),
        title: format!("{} arrangement", request.style_profile_id.title()),
        summary: "Deterministic local arrangement plan awaiting execution routing.".to_owned(),
        musical_form: compiled.musical_form.clone(),
        plan_sha256: compiled.canonical_plan_sha256.clone(),
        arrangement_intent: compiled.arrangement_intent.clone(),
        section_arrangement_plan: compiled.section_arrangement_plan.clone(),
        generation_request: request.clone(),
        initial_quality_disposition: MusicQualityDispositionV1::planned(
            identity,
            compiled.arrangement_intent_sha256.clone(),
            request.parent_candidate_sha256.clone(),
        ),
    }
}

fn internal_submission_from_compiled(
    request: &MusicGenerationRequestV2,
    compiled: &CompiledArrangement,
    identity: &LocalAttemptIdentity,
    orchestration_context: Option<MusicArrangementOrchestrationContextV1>,
    expert_draft_fingerprint_sha256: Option<String>,
    resolved_prompt_provider_id: Option<String>,
    execution_admission: MusicExecutionAdmissionV1,
) -> InternalMusicSubmissionV1 {
    InternalMusicSubmissionV1 {
        schema_version: "1.0.0".to_owned(),
        submission_id: identity.candidate_id.clone(),
        request_id: request.request_id.clone(),
        candidate_id: identity.candidate_id.clone(),
        seed: identity.seed,
        prompt: request.description.clone(),
        lyrics: request.lyrics.clone(),
        instrumental: request.vocal_performance.presence == VocalPresence::Instrumental,
        duration_frames: request.duration_frames,
        product_mode: request.product_mode,
        style_profile_id: request.style_profile_id,
        quality_policy: request.quality_policy,
        render_scope: request.render_scope,
        render_target: request.render_target.clone(),
        density_profile_id: request.density_profile_id,
        vocal_performance: request.vocal_performance.clone(),
        advanced_controls: request.advanced_controls.clone(),
        resolved_render_controls: compiled.resolved_render_controls.clone(),
        section_arrangement_plan: compiled.section_arrangement_plan.clone(),
        arrangement_plan_sha256: compiled.canonical_plan_sha256.clone(),
        expert_draft_fingerprint_sha256,
        resolved_prompt_provider_id,
        orchestration_context,
        execution_admission,
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMusicArrangementExtensionV1 {
    schema_version: String,
    #[serde(deserialize_with = "deserialize_arrangement_records")]
    records: BTreeMap<String, RawPersistedMusicArrangementRecordV1>,
}

fn deserialize_arrangement_records<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, RawPersistedMusicArrangementRecordV1>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct RecordsVisitor;

    impl<'de> Visitor<'de> for RecordsVisitor {
        type Value = BTreeMap<String, RawPersistedMusicArrangementRecordV1>;

        fn expecting(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("an object with a bounded number of arrangement records")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut records = BTreeMap::new();
            while let Some((request_id, record)) = map.next_entry()? {
                if records.len() == MAX_PERSISTED_ARRANGEMENT_RECORDS {
                    return Err(serde::de::Error::custom(format!(
                        "arrangement records exceeds maxProperties={MAX_PERSISTED_ARRANGEMENT_RECORDS}"
                    )));
                }
                if records.insert(request_id, record).is_some() {
                    return Err(serde::de::Error::custom("duplicate arrangement record key"));
                }
            }
            Ok(records)
        }
    }

    deserializer.deserialize_map(RecordsVisitor)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPersistedMusicArrangementRecordV1 {
    schema_version: String,
    compiler_version: String,
    lexicon_version: String,
    request_fingerprint_sha256: String,
    persistent_fingerprint_sha256: String,
    compiled_arrangement: CompiledArrangement,
    music_design_plan: RawMusicDesignPlanV2,
    current_quality_disposition: RawMusicQualityDispositionV1,
    local_attempt_identity: LocalAttemptIdentity,
    internal_submission: RawInternalMusicSubmissionV1,
    submission_fingerprint_sha256: String,
    dispatch: RawMusicArrangementDispatchOutboxV1,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawMusicQualityStatus {
    Planned,
    RenderedPendingProxy,
    ProxyRejectedNeedsRemediation,
    ProxyInconclusivePendingHumanReview,
    ProxyPassedPendingHumanReview,
    UserSkippedCandidate,
    HumanAcceptedForProject,
    HumanAcceptedWithProxyWarning,
    SourceQuality90Candidate,
}

impl From<RawMusicQualityStatus> for MusicQualityStatus {
    fn from(status: RawMusicQualityStatus) -> Self {
        match status {
            RawMusicQualityStatus::Planned => Self::Planned,
            RawMusicQualityStatus::RenderedPendingProxy => Self::RenderedPendingProxy,
            RawMusicQualityStatus::ProxyRejectedNeedsRemediation => {
                Self::ProxyRejectedNeedsRemediation
            }
            RawMusicQualityStatus::ProxyInconclusivePendingHumanReview => {
                Self::ProxyInconclusivePendingHumanReview
            }
            RawMusicQualityStatus::ProxyPassedPendingHumanReview => {
                Self::ProxyPassedPendingHumanReview
            }
            RawMusicQualityStatus::UserSkippedCandidate => Self::UserSkippedCandidate,
            RawMusicQualityStatus::HumanAcceptedForProject => Self::HumanAcceptedForProject,
            RawMusicQualityStatus::HumanAcceptedWithProxyWarning => {
                Self::HumanAcceptedWithProxyWarning
            }
            RawMusicQualityStatus::SourceQuality90Candidate => Self::SourceQuality90Candidate,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMusicQualityDispositionV1 {
    schema_version: String,
    disposition_id: String,
    candidate_id: String,
    #[serde(deserialize_with = "required_nullable")]
    candidate_sha256: Option<String>,
    arrangement_intent_sha256: String,
    status: RawMusicQualityStatus,
    candidate_lineage: CandidateLineage,
    proxy: ProxyDisposition,
    #[serde(deserialize_with = "required_nullable")]
    reviewer: Option<HumanReviewer>,
    listened_complete: bool,
    #[serde(deserialize_with = "required_nullable")]
    source_quality_review: Option<SourceQualityReviewReference>,
}

impl From<RawMusicQualityDispositionV1> for MusicQualityDispositionV1 {
    fn from(raw: RawMusicQualityDispositionV1) -> Self {
        Self {
            schema_version: raw.schema_version,
            disposition_id: raw.disposition_id,
            candidate_id: raw.candidate_id,
            candidate_sha256: raw.candidate_sha256,
            arrangement_intent_sha256: raw.arrangement_intent_sha256,
            status: raw.status.into(),
            candidate_lineage: raw.candidate_lineage,
            proxy: raw.proxy,
            reviewer: raw.reviewer,
            listened_complete: raw.listened_complete,
            source_quality_review: raw.source_quality_review,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMusicDesignPlanV2 {
    schema_version: String,
    plan_id: String,
    project_id: String,
    title: String,
    summary: String,
    musical_form: MusicalFormV2,
    plan_sha256: String,
    arrangement_intent: ArrangementIntentV1,
    section_arrangement_plan: SectionArrangementPlanV1,
    generation_request: MusicGenerationRequestV2,
    initial_quality_disposition: RawMusicQualityDispositionV1,
}

impl From<RawMusicDesignPlanV2> for MusicDesignPlanV2 {
    fn from(raw: RawMusicDesignPlanV2) -> Self {
        Self {
            schema_version: raw.schema_version,
            plan_id: raw.plan_id,
            project_id: raw.project_id,
            title: raw.title,
            summary: raw.summary,
            musical_form: raw.musical_form,
            plan_sha256: raw.plan_sha256,
            arrangement_intent: raw.arrangement_intent,
            section_arrangement_plan: raw.section_arrangement_plan,
            generation_request: raw.generation_request,
            initial_quality_disposition: raw.initial_quality_disposition.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawInternalMusicSubmissionV1 {
    schema_version: String,
    submission_id: String,
    request_id: String,
    candidate_id: String,
    seed: u64,
    prompt: String,
    #[serde(deserialize_with = "required_nullable")]
    lyrics: Option<String>,
    instrumental: bool,
    duration_frames: u64,
    product_mode: ProductMode,
    style_profile_id: StyleProfileId,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    #[serde(deserialize_with = "required_nullable")]
    render_target: Option<RenderTarget>,
    density_profile_id: DensityProfileId,
    vocal_performance: VocalPerformance,
    #[serde(deserialize_with = "required_nullable")]
    advanced_controls: Option<AdvancedControls>,
    resolved_render_controls: ResolvedRenderControlsV1,
    section_arrangement_plan: SectionArrangementPlanV1,
    arrangement_plan_sha256: String,
    #[serde(deserialize_with = "required_nullable")]
    expert_draft_fingerprint_sha256: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    resolved_prompt_provider_id: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    orchestration_context: Option<MusicArrangementOrchestrationContextV1>,
    execution_admission: MusicExecutionAdmissionV1,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawMusicArrangementDispatchStatusV1 {
    Pending,
    Accepted,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMusicArrangementDispatchOutboxV1 {
    status: RawMusicArrangementDispatchStatusV1,
    #[serde(deserialize_with = "required_nullable")]
    receipt: Option<RawMusicArrangementDispatchReceiptV1>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMusicArrangementDispatchReceiptV1 {
    schema_version: String,
    submission_id: String,
    submission_fingerprint_sha256: String,
    job_reference: String,
}

impl From<RawMusicArrangementExtensionV1> for MusicArrangementExtensionV1 {
    fn from(raw: RawMusicArrangementExtensionV1) -> Self {
        Self {
            schema_version: raw.schema_version,
            records: raw
                .records
                .into_iter()
                .map(|(request_id, record)| (request_id, record.into()))
                .collect(),
        }
    }
}

impl From<RawPersistedMusicArrangementRecordV1> for PersistedMusicArrangementRecordV1 {
    fn from(raw: RawPersistedMusicArrangementRecordV1) -> Self {
        Self {
            schema_version: raw.schema_version,
            compiler_version: raw.compiler_version,
            lexicon_version: raw.lexicon_version,
            request_fingerprint_sha256: raw.request_fingerprint_sha256,
            persistent_fingerprint_sha256: raw.persistent_fingerprint_sha256,
            compiled_arrangement: raw.compiled_arrangement,
            music_design_plan: raw.music_design_plan.into(),
            current_quality_disposition: raw.current_quality_disposition.into(),
            local_attempt_identity: raw.local_attempt_identity,
            internal_submission: raw.internal_submission.into(),
            submission_fingerprint_sha256: raw.submission_fingerprint_sha256,
            dispatch: raw.dispatch.into(),
        }
    }
}

impl From<RawInternalMusicSubmissionV1> for InternalMusicSubmissionV1 {
    fn from(raw: RawInternalMusicSubmissionV1) -> Self {
        Self {
            schema_version: raw.schema_version,
            submission_id: raw.submission_id,
            request_id: raw.request_id,
            candidate_id: raw.candidate_id,
            seed: raw.seed,
            prompt: raw.prompt,
            lyrics: raw.lyrics,
            instrumental: raw.instrumental,
            duration_frames: raw.duration_frames,
            product_mode: raw.product_mode,
            style_profile_id: raw.style_profile_id,
            quality_policy: raw.quality_policy,
            render_scope: raw.render_scope,
            render_target: raw.render_target,
            density_profile_id: raw.density_profile_id,
            vocal_performance: raw.vocal_performance,
            advanced_controls: raw.advanced_controls,
            resolved_render_controls: raw.resolved_render_controls,
            section_arrangement_plan: raw.section_arrangement_plan,
            arrangement_plan_sha256: raw.arrangement_plan_sha256,
            expert_draft_fingerprint_sha256: raw.expert_draft_fingerprint_sha256,
            resolved_prompt_provider_id: raw.resolved_prompt_provider_id,
            orchestration_context: raw.orchestration_context,
            execution_admission: raw.execution_admission,
        }
    }
}

impl From<RawMusicArrangementDispatchOutboxV1> for MusicArrangementDispatchOutboxV1 {
    fn from(raw: RawMusicArrangementDispatchOutboxV1) -> Self {
        let status = match raw.status {
            RawMusicArrangementDispatchStatusV1::Pending => {
                MusicArrangementDispatchStatusV1::Pending
            }
            RawMusicArrangementDispatchStatusV1::Accepted => {
                MusicArrangementDispatchStatusV1::Accepted
            }
        };
        Self {
            status,
            receipt: raw
                .receipt
                .map(|receipt| MusicArrangementDispatchReceiptV1 {
                    schema_version: receipt.schema_version,
                    submission_id: receipt.submission_id,
                    submission_fingerprint_sha256: receipt.submission_fingerprint_sha256,
                    job_reference: receipt.job_reference,
                }),
        }
    }
}

fn decode_arrangement_extension(
    document: &ProjectDocument,
    request: &MusicGenerationRequestV2,
) -> Result<MusicArrangementExtensionV1, MusicArrangementError> {
    let Some(value) = document.extensions().get(MUSIC_ARRANGEMENT_EXTENSION_KEY) else {
        return Ok(MusicArrangementExtensionV1::default());
    };
    decode_arrangement_extension_value(value, Some(request))
}

/// Validates only application-reserved extensions; unknown extension keys intentionally remain
/// unconstrained so other bounded contexts retain their evolution path.
pub(crate) fn validate_known_project_extensions(
    document: &ProjectDocument,
) -> Result<(), MusicArrangementError> {
    let Some(value) = document.extensions().get(MUSIC_ARRANGEMENT_EXTENSION_KEY) else {
        return Ok(());
    };
    decode_arrangement_extension_value(value, None).map(|_| ())
}

fn decode_arrangement_extension_value(
    value: &ExtensionValue,
    request_context: Option<&MusicGenerationRequestV2>,
) -> Result<MusicArrangementExtensionV1, MusicArrangementError> {
    let json = serde_json::to_value(value).map_err(|_| {
        error_for(
            request_context,
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.extensions.timbre.music-arrangement",
            "arrangement extension could not be decoded",
        )
    })?;
    let raw: RawMusicArrangementExtensionV1 = serde_json::from_value(json).map_err(|_| {
        error_for(
            request_context,
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.extensions.timbre.music-arrangement",
            "arrangement extension is not the supported strict v1 envelope",
        )
    })?;
    let extension = MusicArrangementExtensionV1::from(raw);
    if extension.schema_version != "1.0.0" {
        return Err(error_for(
            request_context,
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.extensions.timbre.music-arrangement",
            "arrangement extension has an unsupported envelope version",
        ));
    }
    if extension.records.len() > MAX_PERSISTED_ARRANGEMENT_RECORDS {
        return Err(error_for(
            request_context,
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.extensions.timbre.music-arrangement.records",
            "arrangement extension exceeds the frozen maximum record count",
        ));
    }
    for (request_id, record) in &extension.records {
        if request_id != &record.music_design_plan.generation_request.request_id {
            return Err(persisted_record_error(
                request_context.unwrap_or(&record.music_design_plan.generation_request),
                "project_document.extensions.timbre.music-arrangement.records",
                "arrangement extension record key must equal its persisted request_id",
            ));
        }
        validate_persisted_arrangement_record(
            record,
            request_context.unwrap_or(&record.music_design_plan.generation_request),
        )?;
    }
    Ok(extension)
}

/// Checks a rehydrated record before it may participate in idempotency, lineage, or a CAS merge.
/// This prevents a syntactically valid extension from silently becoming a second authority.
fn validate_persisted_arrangement_record(
    record: &PersistedMusicArrangementRecordV1,
    current_request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    let request = &record.music_design_plan.generation_request;
    if record.schema_version != "1.0.0"
        || record.compiler_version.is_empty()
        || record.compiler_version.chars().count() > 80
        || record.lexicon_version.is_empty()
        || record.lexicon_version.chars().count() > 80
        || !is_lower_sha256(&record.request_fingerprint_sha256)
        || !is_lower_sha256(&record.persistent_fingerprint_sha256)
    {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records",
            "arrangement record version or fingerprint header is invalid",
        ));
    }
    request.validate().map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.generation_request",
            "persisted generation request no longer satisfies the strict v2 contract",
        )
    })?;
    record.music_design_plan.validate_semantics().map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.music_design_plan",
            "persisted music design plan fails semantic validation",
        )
    })?;
    validate_local_identity(request, &record.local_attempt_identity).map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.local_attempt_identity",
            "persisted local attempt identity is invalid",
        )
    })?;
    validate_disposition(&record.current_quality_disposition, Some(request)).map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.current_quality_disposition",
            "persisted current quality disposition is invalid",
        )
    })?;
    let initial = &record.music_design_plan.initial_quality_disposition;
    let current = &record.current_quality_disposition;
    if current.status != MusicQualityStatus::Planned
        || current != initial
        || current.candidate_id != record.local_attempt_identity.candidate_id
    {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.current_quality_disposition",
            "Batch 1 records only admit the immutable planned disposition; human and source-quality transitions require a future trusted aggregate",
        ));
    }
    let intent_sha256 =
        canonical_sha256(&record.compiled_arrangement.arrangement_intent).map_err(|_| {
            persisted_record_error(
                current_request,
                "project_document.extensions.timbre.music-arrangement.records.compiled_arrangement",
                "persisted arrangement intent cannot be canonicalized",
            )
        })?;
    if record.compiled_arrangement.arrangement_intent != record.music_design_plan.arrangement_intent
        || record.compiled_arrangement.arrangement_intent_sha256 != intent_sha256
        || record.compiled_arrangement.section_arrangement_plan
            != record.music_design_plan.section_arrangement_plan
        || record.compiled_arrangement.musical_form != record.music_design_plan.musical_form
        || record.compiled_arrangement.canonical_plan_sha256 != record.music_design_plan.plan_sha256
        || record
            .compiled_arrangement
            .section_arrangement_plan
            .compiler_version
            != record.compiler_version
    {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.compiled_arrangement",
            "compiled arrangement must match the persisted music design plan and compiler version",
        ));
    }
    let expected_controls = resolve_render_controls(request).map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.resolved_render_controls",
            "persisted render controls cannot be resolved from the request",
        )
    })?;
    if record.compiled_arrangement.resolved_render_controls != expected_controls {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.resolved_render_controls",
            "persisted render controls must be the deterministic request projection",
        ));
    }
    let expected_plan_sha256 = canonical_sha256(&CanonicalPlanHashInput {
        request,
        intent: &record.compiled_arrangement.arrangement_intent,
        section_plan: &record.compiled_arrangement.section_arrangement_plan,
        musical_form: &record.compiled_arrangement.musical_form,
        resolved_render_controls: &record.compiled_arrangement.resolved_render_controls,
        arrangement_contract_version: ARRANGEMENT_CONTRACT_VERSION,
        compiler_version: &record.compiler_version,
        lexicon_version: &record.lexicon_version,
    })
    .map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.plan_sha256",
            "persisted canonical plan cannot be recomputed",
        )
    })?;
    if record.compiled_arrangement.canonical_plan_sha256 != expected_plan_sha256 {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.plan_sha256",
            "persisted canonical plan hash does not match its semantic inputs",
        ));
    }
    let expected_request_fingerprint = canonical_sha256(&RequestReplayFingerprint {
        request,
        orchestration_context: record.internal_submission.orchestration_context.as_ref(),
        expert_draft_fingerprint_sha256: record
            .internal_submission
            .expert_draft_fingerprint_sha256
            .as_deref(),
        resolved_prompt_provider_id: record
            .internal_submission
            .resolved_prompt_provider_id
            .as_deref(),
        execution_admission: ExecutionAdmissionReplayFingerprint::from(
            &record.internal_submission.execution_admission,
        ),
        compiler_version: &record.compiler_version,
        lexicon_version: &record.lexicon_version,
    })
    .map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.request_fingerprint_sha256",
            "persisted request fingerprint cannot be recomputed",
        )
    })?;
    if record.request_fingerprint_sha256 != expected_request_fingerprint {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.request_fingerprint_sha256",
            "persisted request fingerprint does not match its semantic inputs",
        ));
    }
    validate_internal_submission(record, current_request)?;
    validate_dispatch_state(record, current_request)?;
    let expected_persistent_fingerprint = canonical_sha256(&PersistentArrangementFingerprint {
        request_fingerprint_sha256: &record.request_fingerprint_sha256,
        compiled_arrangement: &record.compiled_arrangement,
        music_design_plan: &record.music_design_plan,
        local_attempt_identity: &record.local_attempt_identity,
        internal_submission: &record.internal_submission,
        submission_fingerprint_sha256: &record.submission_fingerprint_sha256,
        compiler_version: &record.compiler_version,
        lexicon_version: &record.lexicon_version,
    })
    .map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.persistent_fingerprint_sha256",
            "persisted arrangement fingerprint cannot be recomputed",
        )
    })?;
    if record.persistent_fingerprint_sha256 != expected_persistent_fingerprint {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.persistent_fingerprint_sha256",
            "persisted arrangement fingerprint does not match its semantic inputs",
        ));
    }
    Ok(())
}

fn validate_internal_submission(
    record: &PersistedMusicArrangementRecordV1,
    current_request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    let request = &record.music_design_plan.generation_request;
    validate_execution_vocal_lyrics_parts(
        Some(request),
        &record.internal_submission.vocal_performance,
        record.internal_submission.instrumental,
        record.internal_submission.lyrics.as_deref(),
    )
    .map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.internal_submission.lyrics",
            "persisted execution lyrics must satisfy the strict vocal execution contract",
        )
    })?;
    validate_expert_prompt_provenance(
        request,
        record
            .internal_submission
            .expert_draft_fingerprint_sha256
            .as_deref(),
        record
            .internal_submission
            .resolved_prompt_provider_id
            .as_deref(),
    )
    .map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.internal_submission.resolved_prompt_provider_id",
            "persisted Prompt Writer provenance must be complete and strict",
        )
    })?;
    if let Some(context) = &record.internal_submission.orchestration_context {
        context.validate().map_err(|_| {
            persisted_record_error(
                current_request,
                "project_document.extensions.timbre.music-arrangement.records.internal_submission.orchestration_context",
                "persisted orchestration context must retain its strict versioned delivery envelope",
            )
        })?;
    }
    if record
        .internal_submission
        .expert_draft_fingerprint_sha256
        .as_deref()
        .is_some_and(|fingerprint| !is_lower_sha256(fingerprint))
    {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.internal_submission.expert_draft_fingerprint_sha256",
            "persisted expert draft fingerprint must be a lowercase SHA-256 hash",
        ));
    }
    let route_request = ArrangementRouteRequestV1::from_trusted_execution(
        request,
        &record.compiled_arrangement.resolved_render_controls,
    )
    .map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.internal_submission.execution_admission",
            "persisted execution admission cannot form a strict request-scoped route projection",
        )
    })?;
    record
        .internal_submission
        .execution_admission
        .validate_against(&route_request)
        .map_err(|_| {
            persisted_record_error(
                current_request,
                "project_document.extensions.timbre.music-arrangement.records.internal_submission.execution_admission",
                "persisted execution admission is missing, unsupported, or inconsistent",
            )
        })?;
    let expected = internal_submission_from_compiled(
        request,
        &record.compiled_arrangement,
        &record.local_attempt_identity,
        record.internal_submission.orchestration_context.clone(),
        record
            .internal_submission
            .expert_draft_fingerprint_sha256
            .clone(),
        record
            .internal_submission
            .resolved_prompt_provider_id
            .clone(),
        record.internal_submission.execution_admission.clone(),
    );
    if record.internal_submission != expected
        || record.internal_submission.schema_version != "1.0.0"
        || !is_identifier(
            &record.internal_submission.submission_id,
            "music-candidate-",
        )
        || record.internal_submission.submission_id != record.local_attempt_identity.candidate_id
        || record.internal_submission.request_id != request.request_id
        || record.internal_submission.candidate_id != record.local_attempt_identity.candidate_id
        || !is_lower_sha256(&record.submission_fingerprint_sha256)
    {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.internal_submission",
            "persisted internal submission must be the exact deterministic projection of the immutable plan",
        ));
    }
    let actual_fingerprint = canonical_sha256(&record.internal_submission).map_err(|_| {
        persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.submission_fingerprint_sha256",
            "persisted internal submission cannot be canonicalized",
        )
    })?;
    if actual_fingerprint != record.submission_fingerprint_sha256 {
        return Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.submission_fingerprint_sha256",
            "persisted submission fingerprint does not match its immutable payload",
        ));
    }
    Ok(())
}

fn validate_dispatch_state(
    record: &PersistedMusicArrangementRecordV1,
    current_request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    match (&record.dispatch.status, &record.dispatch.receipt) {
        (MusicArrangementDispatchStatusV1::Pending, None) => Ok(()),
        (MusicArrangementDispatchStatusV1::Accepted, Some(receipt)) => {
            validate_dispatch_receipt(record, receipt, current_request)
        }
        _ => Err(persisted_record_error(
            current_request,
            "project_document.extensions.timbre.music-arrangement.records.dispatch",
            "dispatch pending requires no receipt and accepted requires one bound receipt",
        )),
    }
}

fn validate_dispatch_receipt(
    record: &PersistedMusicArrangementRecordV1,
    receipt: &MusicArrangementDispatchReceiptV1,
    request: &MusicGenerationRequestV2,
) -> Result<(), MusicArrangementError> {
    if !dispatch_receipt_matches_record(record, receipt) {
        return Err(persisted_record_error(
            request,
            "project_document.extensions.timbre.music-arrangement.records.dispatch.receipt",
            "dispatch receipt must be bound to the immutable submission identity and fingerprint",
        ));
    }
    Ok(())
}

fn dispatch_receipt_matches_record(
    record: &PersistedMusicArrangementRecordV1,
    receipt: &MusicArrangementDispatchReceiptV1,
) -> bool {
    receipt.schema_version == "1.0.0"
        && receipt.submission_id == record.internal_submission.submission_id
        && receipt.submission_fingerprint_sha256 == record.submission_fingerprint_sha256
        && is_identifier(&receipt.submission_id, "music-candidate-")
        && is_lower_sha256(&receipt.submission_fingerprint_sha256)
        && !receipt.job_reference.is_empty()
        && receipt.job_reference.len() <= 160
        && receipt.job_reference.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '-' | '_' | '.')
        })
}

fn persisted_record_error(
    request: &MusicGenerationRequestV2,
    field: &'static str,
    guidance: &'static str,
) -> MusicArrangementError {
    error_for(
        Some(request),
        MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
        field,
        guidance,
    )
}

fn extension_to_value(
    extension: &MusicArrangementExtensionV1,
    request: &MusicGenerationRequestV2,
) -> Result<ExtensionValue, MusicArrangementError> {
    serde_json::from_value(serde_json::to_value(extension).map_err(|_| {
        error_for(
            Some(request),
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.extensions.timbre.music-arrangement",
            "arrangement extension could not be encoded",
        )
    })?)
    .map_err(|_| {
        error_for(
            Some(request),
            MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
            "project_document.extensions.timbre.music-arrangement",
            "arrangement extension is not JSON-compatible",
        )
    })
}

fn validate_document_project_id(
    request: &MusicGenerationRequestV2,
    document: &ProjectDocument,
) -> Result<(), MusicArrangementError> {
    if document.project_id().as_str() != request.project_id.to_ascii_lowercase() {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "project_id",
            "request project_id must equal the authoritative ProjectDocument project_id",
        ));
    }
    Ok(())
}

fn validate_parent_candidate(
    request: &MusicGenerationRequestV2,
    extension: &MusicArrangementExtensionV1,
) -> Result<(), MusicArrangementError> {
    let Some(parent) = request.parent_candidate_sha256.as_ref() else {
        return Ok(());
    };
    let found = extension
        .records
        .values()
        .any(|record| record.current_quality_disposition.candidate_sha256.as_ref() == Some(parent));
    if !found {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "parent_candidate_sha256",
            "parent candidate SHA must be an existing rendered candidate in ProjectDocument",
        ));
    }
    Ok(())
}

fn next_attempt_number(
    extension: &MusicArrangementExtensionV1,
    request: &MusicGenerationRequestV2,
) -> Result<u64, MusicArrangementError> {
    extension
        .records
        .values()
        .map(|record| record.local_attempt_identity.attempt_number)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .filter(|number| *number <= MAX_SAFE_FRAME)
        .ok_or_else(|| {
            error_for(
                Some(request),
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "candidate_lineage.attempt_number",
                "attempt number exceeds the cross-language safe integer limit",
            )
        })
}

fn validate_local_identity(
    request: &MusicGenerationRequestV2,
    identity: &LocalAttemptIdentity,
) -> Result<(), MusicArrangementError> {
    if !matches_prefixed_hex_id(&identity.attempt_id, "music-attempt-")
        || !matches_prefixed_hex_id(&identity.candidate_id, "music-candidate-")
        || identity.attempt_number == 0
        || identity.attempt_number > MAX_SAFE_FRAME
        || identity.seed > MAX_SAFE_FRAME
    {
        return Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "local_attempt_identity",
            "local attempt, candidate, number, and seed must use strict local identity bounds",
        ));
    }
    Ok(())
}

fn validate_actual_render_target(
    request: &MusicGenerationRequestV2,
    plan: &SectionArrangementPlanV1,
) -> Result<(), MusicArrangementError> {
    match (request.render_scope, request.render_target.as_ref()) {
        (RenderScope::FullSong, None) => Ok(()),
        (RenderScope::Section, Some(target)) if target.role.is_none() => {
            if plan
                .sections
                .iter()
                .any(|section| section.section_id == target.section_id)
            {
                Ok(())
            } else {
                Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementScopeNotAllowed,
                    "render_target.section_id",
                    "section target must exist in the compiled plan",
                ))
            }
        }
        (RenderScope::Layer, Some(target)) if target.role.is_some() => {
            if plan
                .sections
                .iter()
                .any(|section| section.section_id == target.section_id)
            {
                Ok(())
            } else {
                Err(error_for(
                    Some(request),
                    MusicArrangementErrorCode::ArrangementScopeNotAllowed,
                    "render_target.section_id",
                    "layer target must exist in the compiled plan",
                ))
            }
        }
        _ => Err(error_for(
            Some(request),
            MusicArrangementErrorCode::ArrangementScopeNotAllowed,
            "render_target",
            "render target shape does not match render scope",
        )),
    }
}

fn persistence_error(
    request: &MusicGenerationRequestV2,
    operation: &'static str,
) -> MusicArrangementError {
    error_for(
        Some(request),
        MusicArrangementErrorCode::ProjectDocumentPersistenceFailed,
        "project_document",
        format!("ProjectDocument {operation} failed; no dispatcher call was made"),
    )
}

/// Version identifier for the exact source bytes hashed by [`project_v1_unverified`].
pub const V1_SOURCE_CANONICALIZATION_VERSION: &str = "rfc8785-jcs-1.0.0";

/// Explicit, read-only migration projection for a caller-provided legacy v1 plan. There is no
/// implicit ProjectDocument scan or write because the repository has no frozen legacy source key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct V1UnverifiedMusicDesignProjection {
    pub projection_schema_version: String,
    pub quality_status: V1UnverifiedQualityStatus,
    pub source_schema_version: String,
    pub source_canonical_sha256: String,
    pub source_plan: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum V1UnverifiedQualityStatus {
    #[serde(rename = "v1_unverified")]
    V1Unverified,
}

/// Private wire DTO for the frozen v1 schema.  It intentionally accepts v1's normal decimal
/// fields, but rejects every unknown/missing field before the read-only projection is produced.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1MusicDesignPlanWire {
    schema_version: String,
    plan_id: String,
    title: String,
    source: V1SourceWire,
    intent: V1IntentWire,
    musical_form: V1MusicalFormWire,
    sections: Vec<V1SectionWire>,
    tracks: Vec<V1TrackWire>,
    generation_strategy: V1GenerationStrategyWire,
    acceptance_focus: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1SourceWire {
    user_prompt: String,
    rough_duration_seconds: f64,
    strict_duration: bool,
    instrumental: bool,
    #[serde(deserialize_with = "required_nullable")]
    lyrics_language: Option<String>,
    design_pack_refs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1IntentWire {
    use_case: String,
    summary: String,
    mood_arc: Vec<String>,
    negative_constraints: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1MusicalFormWire {
    natural_duration_seconds: f64,
    duration_reason: String,
    bpm_start: f64,
    bpm_end: f64,
    key_center: String,
    time_signature: String,
    #[serde(deserialize_with = "v1_json_integer")]
    section_count: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1SectionWire {
    section_id: String,
    role: String,
    start_seconds: f64,
    end_seconds: f64,
    intensity: f64,
    tension: f64,
    emotion: String,
    arrangement_goal: String,
    lead_motifs: Vec<String>,
    required_layers: Vec<String>,
    ace_caption: String,
    #[serde(deserialize_with = "required_nullable")]
    lyrics_text: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1TrackWire {
    track_id: String,
    role: String,
    timbre: String,
    register: String,
    stereo_position: String,
    appears_in_sections: Vec<String>,
    function: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1GenerationStrategyWire {
    primary_route: String,
    ace_step_model: String,
    lm_required: bool,
    #[serde(deserialize_with = "required_nullable")]
    lm_model: Option<String>,
    allow_model_duration_override: bool,
    #[serde(deserialize_with = "v1_json_integer")]
    candidates_per_section: u64,
    #[serde(deserialize_with = "v1_json_integer")]
    seed_base: u64,
    assembly: V1AssemblyWire,
    repair_pass: V1RepairPassWire,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1AssemblyWire {
    route: String,
    handle_seconds: f64,
    crossfade_seconds: f64,
    target_loudness_lufs: f64,
    preserve_section_markers: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1RepairPassWire {
    enabled: bool,
    task_type: String,
    repair_windows_from_quality_report: bool,
    max_window_seconds: f64,
}

fn v1_json_integer<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let number = serde_json::Number::deserialize(deserializer)?;
    if let Some(value) = number.as_u64() {
        return Ok(value);
    }
    let value = number
        .as_f64()
        .filter(|value| {
            value.is_finite()
                && *value >= 0.0
                && value.fract() == 0.0
                && *value <= MAX_SAFE_FRAME as f64
        })
        .ok_or_else(|| serde::de::Error::custom("expected a non-negative safe JSON integer"))?;
    Ok(value as u64)
}

pub fn project_v1_unverified(
    source_plan: Value,
) -> Result<V1UnverifiedMusicDesignProjection, MusicArrangementError> {
    let wire: V1MusicDesignPlanWire =
        serde_json::from_value(source_plan.clone()).map_err(|_| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementContractVersionUnsupported,
                "v1_music_design_plan",
                "explicit v1 projection requires the complete strict v1 music-design-plan shape",
            )
        })?;
    validate_v1_music_design_plan(&wire)?;
    let source_schema_version = wire.schema_version;
    let source_canonical_sha256 = canonical_v1_sha256(&source_plan)?;
    Ok(V1UnverifiedMusicDesignProjection {
        projection_schema_version: "1.0.0".to_owned(),
        quality_status: V1UnverifiedQualityStatus::V1Unverified,
        source_schema_version,
        source_canonical_sha256,
        source_plan,
    })
}

fn validate_v1_music_design_plan(
    wire: &V1MusicDesignPlanWire,
) -> Result<(), MusicArrangementError> {
    let invalid = |field: &'static str, guidance: &'static str| {
        error_for(
            None,
            MusicArrangementErrorCode::ArrangementContractVersionUnsupported,
            field,
            guidance,
        )
    };
    let bounded = |value: &str, min: usize, max: usize| {
        let length = value.chars().count();
        (min..=max).contains(&length)
    };
    let in_range =
        |value: f64, min: f64, max: f64| value.is_finite() && value >= min && value <= max;
    // These booleans are schema-required facts. Reading them here documents that the strict DTO
    // deliberately retains them even where v1 has no additional cross-field restriction.
    let _ = (
        wire.source.strict_duration,
        wire.source.instrumental,
        wire.generation_strategy.lm_required,
        wire.generation_strategy.allow_model_duration_override,
        wire.generation_strategy.assembly.preserve_section_markers,
        wire.generation_strategy
            .repair_pass
            .repair_windows_from_quality_report,
    );
    if wire.schema_version != "1.0.0" {
        return Err(invalid(
            "v1_music_design_plan.schema_version",
            "only frozen music-design-plan v1.0.0 is projectable",
        ));
    }
    if !matches_prefixed_hex_id(&wire.plan_id, "music-design-")
        || !bounded(&wire.title, 1, 120)
        || !bounded(&wire.source.user_prompt, 1, 2_000)
        || !in_range(wire.source.rough_duration_seconds, 10.0, 600.0)
        || wire.source.design_pack_refs.is_empty()
        || wire
            .source
            .design_pack_refs
            .iter()
            .any(|value| !bounded(value, 1, 180))
        || wire
            .source
            .lyrics_language
            .as_ref()
            .is_some_and(|value| !bounded(value, 2, 32))
    {
        return Err(invalid(
            "v1_music_design_plan.source",
            "v1 source fields violate frozen bounds",
        ));
    }
    if !bounded(&wire.intent.use_case, 1, 160)
        || !bounded(&wire.intent.summary, 1, 500)
        || !(2..=12).contains(&wire.intent.mood_arc.len())
        || wire
            .intent
            .mood_arc
            .iter()
            .any(|value| !bounded(value, 1, 120))
        || wire.intent.negative_constraints.len() < 3
        || wire
            .intent
            .negative_constraints
            .iter()
            .any(|value| !bounded(value, 1, 160))
    {
        return Err(invalid(
            "v1_music_design_plan.intent",
            "v1 intent fields violate frozen bounds",
        ));
    }
    if !in_range(wire.musical_form.natural_duration_seconds, 10.0, 600.0)
        || !bounded(&wire.musical_form.duration_reason, 1, 500)
        || !in_range(wire.musical_form.bpm_start, 30.0, 300.0)
        || !in_range(wire.musical_form.bpm_end, 30.0, 300.0)
        || !bounded(&wire.musical_form.key_center, 1, 40)
        || !is_v1_time_signature(&wire.musical_form.time_signature)
        || !(2..=24).contains(&wire.musical_form.section_count)
        || wire.musical_form.section_count != wire.sections.len() as u64
        || !(2..=24).contains(&wire.sections.len())
        || !(3..=24).contains(&wire.tracks.len())
        || wire.acceptance_focus.len() < 3
        || wire
            .acceptance_focus
            .iter()
            .any(|value| !bounded(value, 1, 160))
    {
        return Err(invalid(
            "v1_music_design_plan.musical_form",
            "v1 form, section, track, or acceptance bounds are invalid",
        ));
    }
    let valid_roles = [
        "intro",
        "statement",
        "buildup",
        "release",
        "relapse",
        "climax",
        "aftermath",
        "outro",
        "verse",
        "pre_chorus",
        "chorus",
        "bridge",
        "breakdown",
        "transition",
    ];
    let mut previous_end: Option<f64> = None;
    let mut section_ids = std::collections::BTreeSet::new();
    for (index, section) in wire.sections.iter().enumerate() {
        if !is_safe_section_id(&section.section_id)
            || !section_ids.insert(section.section_id.as_str())
            || !valid_roles.contains(&section.role.as_str())
            || !in_range(section.start_seconds, 0.0, 600.0)
            || !in_range(section.end_seconds, 0.0, 600.0)
            || section.end_seconds <= section.start_seconds
            || !in_range(section.intensity, 0.0, 1.0)
            || !in_range(section.tension, 0.0, 1.0)
            || !bounded(&section.emotion, 1, 120)
            || !bounded(&section.arrangement_goal, 1, 500)
            || section.lead_motifs.is_empty()
            || section
                .lead_motifs
                .iter()
                .any(|value| !bounded(value, 1, 120))
            || section.required_layers.len() < 2
            || section
                .required_layers
                .iter()
                .any(|value| !bounded(value, 1, 120))
            || !bounded(&section.ace_caption, 1, 1_200)
            || section
                .lyrics_text
                .as_ref()
                .is_some_and(|value| value.chars().count() > 1_200)
            || (index == 0 && section.start_seconds != 0.0)
            || previous_end.is_some_and(|end| (section.start_seconds - end).abs() > 0.05)
        {
            return Err(invalid(
                "v1_music_design_plan.sections",
                "v1 sections violate strict schema or continuity semantics",
            ));
        }
        previous_end = Some(section.end_seconds);
    }
    if previous_end
        .is_none_or(|end| (end - wire.musical_form.natural_duration_seconds).abs() > 0.05)
    {
        return Err(invalid(
            "v1_music_design_plan.sections",
            "v1 final section must end at natural duration",
        ));
    }
    let valid_track_roles = [
        "drums",
        "percussion",
        "bass",
        "harmony",
        "melody",
        "pad",
        "texture",
        "transition",
        "voice",
        "choir",
        "fx",
    ];
    let valid_registers = ["sub", "low", "mid", "high", "full"];
    let valid_stereo = ["center", "left", "right", "wide", "moving"];
    let mut track_ids = std::collections::BTreeSet::new();
    for track in &wire.tracks {
        if !is_safe_section_id(&track.track_id)
            || !track_ids.insert(track.track_id.as_str())
            || !valid_track_roles.contains(&track.role.as_str())
            || !bounded(&track.timbre, 1, 160)
            || !valid_registers.contains(&track.register.as_str())
            || !valid_stereo.contains(&track.stereo_position.as_str())
            || track.appears_in_sections.is_empty()
            || track
                .appears_in_sections
                .iter()
                .any(|id| !section_ids.contains(id.as_str()))
            || !bounded(&track.function, 1, 240)
        {
            return Err(invalid(
                "v1_music_design_plan.tracks",
                "v1 tracks violate strict schema or refer to an unknown section",
            ));
        }
    }
    let strategy = &wire.generation_strategy;
    if !["segmented_text2music", "segmented_text2music_then_repaint"]
        .contains(&strategy.primary_route.as_str())
        || ![
            "acestep-v15-turbo",
            "acestep-v15-base",
            "acestep-v15-xl-turbo",
            "acestep-v15-xl-base",
        ]
        .contains(&strategy.ace_step_model.as_str())
        || strategy.lm_model.as_ref().is_some_and(|model| {
            ![
                "acestep-5Hz-lm-0.6B",
                "acestep-5Hz-lm-1.7B",
                "acestep-5Hz-lm-4B",
            ]
            .contains(&model.as_str())
        })
        || !(1..=4).contains(&strategy.candidates_per_section)
        || strategy.seed_base == 0
        || strategy.seed_base > MAX_SAFE_FRAME
        || strategy.assembly.route != "bar_aligned_section_assembly"
        || !in_range(strategy.assembly.handle_seconds, 0.0, 12.0)
        || !in_range(strategy.assembly.crossfade_seconds, 0.0, 12.0)
        || !in_range(strategy.assembly.target_loudness_lufs, -30.0, -8.0)
        || !["repaint", "none"].contains(&strategy.repair_pass.task_type.as_str())
        || !in_range(strategy.repair_pass.max_window_seconds, 1.0, 120.0)
        || (strategy.repair_pass.enabled && strategy.repair_pass.task_type != "repaint")
    {
        return Err(invalid(
            "v1_music_design_plan.generation_strategy",
            "v1 generation strategy violates frozen values or bounds",
        ));
    }
    Ok(())
}

fn is_v1_time_signature(value: &str) -> bool {
    let Some((numerator, denominator)) = value.split_once('/') else {
        return false;
    };
    let Ok(numerator) = numerator.parse::<u8>() else {
        return false;
    };
    matches!(numerator, 1..=99) && matches!(denominator, "1" | "2" | "4" | "8")
}

fn canonical_v1_sha256(value: &Value) -> Result<String, MusicArrangementError> {
    canonical_v1_json(value).map(|output| sha256_hex(output.as_bytes()))
}

/// RFC 8785/JCS canonical JSON for the frozen read-only v1 projection. This deliberately remains
/// separate from the integer-only arrangement canonicalizer because the legacy schema contains
/// ordinary IEEE-754 decimal fields.
fn canonical_v1_json(value: &Value) -> Result<String, MusicArrangementError> {
    let mut output = String::new();
    append_v1_canonical_json(value, &mut output)?;
    Ok(output)
}

fn append_v1_canonical_json(
    value: &Value,
    output: &mut String,
) -> Result<(), MusicArrangementError> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(boolean) => output.push_str(if *boolean { "true" } else { "false" }),
        Value::String(text) => output.push_str(&serde_json::to_string(text).map_err(|_| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "v1_canonical_json",
                "v1 string encoding failed",
            )
        })?),
        Value::Number(number) => {
            let parsed = number.as_f64().ok_or_else(|| {
                error_for(
                    None,
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "v1_canonical_json",
                    "v1 number is not finite",
                )
            })?;
            if !parsed.is_finite() {
                return Err(error_for(
                    None,
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "v1_canonical_json",
                    "v1 number is not finite",
                ));
            }
            output.push_str(&ecmascript_number_to_string(parsed)?);
        }
        Value::Array(values) => {
            output.push('[');
            for (index, item) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                append_v1_canonical_json(item, output)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            output.push('{');
            let mut keys: Vec<_> = values.keys().collect();
            keys.sort_unstable_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(&serde_json::to_string(key).map_err(|_| {
                    error_for(
                        None,
                        MusicArrangementErrorCode::ArrangementPlanInvalid,
                        "v1_canonical_json",
                        "v1 key encoding failed",
                    )
                })?);
                output.push(':');
                append_v1_canonical_json(&values[key], output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

/// Formats one finite IEEE-754 value according to ECMAScript NumberToString/JCS thresholds.
///
/// The formatter searches increasing significant-digit counts for the closest decimal that
/// round-trips to the same IEEE-754 value, then applies ECMAScript's exact fixed/scientific
/// placement. This avoids Rust `Display`'s different choice in shortest-decimal tie intervals.
/// The final form includes `-0 -> 0`, fixed notation for `[1e-6, 1e21)`, lowercase `e`, and a
/// mandatory plus sign for non-negative scientific exponents.
fn ecmascript_number_to_string(value: f64) -> Result<String, MusicArrangementError> {
    if !value.is_finite() {
        return Err(error_for(
            None,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "v1_canonical_json",
            "v1 number is not finite",
        ));
    }
    if value == 0.0 {
        return Ok("0".to_owned());
    }

    let negative = value.is_sign_negative();
    let absolute = value.abs();
    let raw = (1_usize..=17)
        .find_map(|significant_digits| {
            let candidate = format!("{:.*e}", significant_digits - 1, absolute);
            candidate
                .parse::<f64>()
                .ok()
                .filter(|parsed| parsed.to_bits() == absolute.to_bits())
                .map(|_| candidate)
        })
        .ok_or_else(|| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "v1_canonical_json",
                "finite v1 number has no round-tripping decimal representation",
            )
        })?;
    let (mantissa, explicit_exponent) = match raw.find(['e', 'E']) {
        Some(index) => {
            let exponent = raw[index + 1..].parse::<i32>().map_err(|_| {
                error_for(
                    None,
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "v1_canonical_json",
                    "shortest decimal exponent is invalid",
                )
            })?;
            (&raw[..index], exponent)
        }
        None => (raw.as_str(), 0),
    };
    let decimal_position = mantissa
        .find('.')
        .unwrap_or(mantissa.len())
        .try_into()
        .map_err(|_| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "v1_canonical_json",
                "shortest decimal representation is too long",
            )
        })?;
    let digits: Vec<u8> = mantissa.bytes().filter(|byte| *byte != b'.').collect();
    let first_non_zero = digits
        .iter()
        .position(|digit| *digit != b'0')
        .ok_or_else(|| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "v1_canonical_json",
                "nonzero number has no significant digits",
            )
        })?;
    let mut significant_end = digits.len();
    while significant_end > first_non_zero + 1 && digits[significant_end - 1] == b'0' {
        significant_end -= 1;
    }
    let significant =
        std::str::from_utf8(&digits[first_non_zero..significant_end]).map_err(|_| {
            error_for(
                None,
                MusicArrangementErrorCode::ArrangementPlanInvalid,
                "v1_canonical_json",
                "shortest decimal digits are invalid",
            )
        })?;
    let first_non_zero: i32 = first_non_zero.try_into().map_err(|_| {
        error_for(
            None,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "v1_canonical_json",
            "shortest decimal representation is too long",
        )
    })?;
    let decimal_position: i32 = decimal_position;
    let k = decimal_position + explicit_exponent - first_non_zero;

    let mut output = String::new();
    if negative {
        output.push('-');
    }
    if k > 0 && k <= 21 {
        let k = usize::try_from(k).expect("positive ECMAScript decimal position");
        if k >= significant.len() {
            output.push_str(significant);
            output.extend(std::iter::repeat_n('0', k - significant.len()));
        } else {
            output.push_str(&significant[..k]);
            output.push('.');
            output.push_str(&significant[k..]);
        }
    } else if k <= 0 && k > -6 {
        output.push_str("0.");
        output.extend(std::iter::repeat_n(
            '0',
            usize::try_from(-k).expect("bounded fixed decimal zero count"),
        ));
        output.push_str(significant);
    } else {
        output.push(significant.as_bytes()[0] as char);
        if significant.len() > 1 {
            output.push('.');
            output.push_str(&significant[1..]);
        }
        let exponent = k - 1;
        output.push('e');
        if exponent >= 0 {
            output.push('+');
        }
        output.push_str(&exponent.to_string());
    }
    Ok(output)
}

fn civil_date_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted = days_since_epoch + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

/// Returns canonical JSON with lexicographically sorted object keys and no incidental map order.
pub fn canonical_json<T: Serialize>(value: &T) -> Result<String, MusicArrangementError> {
    let value = serde_json::to_value(value).map_err(|_| {
        error_for(
            None,
            MusicArrangementErrorCode::ArrangementPlanInvalid,
            "canonical_json",
            "value cannot be serialized for canonical hashing",
        )
    })?;
    let mut output = String::new();
    append_canonical_json(&value, &mut output)?;
    Ok(output)
}

/// Calculates a SHA-256 hash over canonical JSON. No platform paths, time, or random values are
/// introduced by this function.
pub fn canonical_sha256<T: Serialize>(value: &T) -> Result<String, MusicArrangementError> {
    canonical_json(value).map(|json| sha256_hex(json.as_bytes()))
}

fn append_canonical_json(value: &Value, output: &mut String) -> Result<(), MusicArrangementError> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => {
            if value.is_f64() {
                return Err(error_for(
                    None,
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "canonical_json",
                    "canonical arrangement data must not contain floating-point values",
                ));
            }
            output.push_str(&value.to_string());
        }
        Value::String(value) => {
            let encoded = serde_json::to_string(value).map_err(|_| {
                error_for(
                    None,
                    MusicArrangementErrorCode::ArrangementPlanInvalid,
                    "canonical_json",
                    "canonical string encoding failed",
                )
            })?;
            output.push_str(&encoded);
        }
        Value::Array(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                append_canonical_json(value, output)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            output.push('{');
            let mut keys: Vec<_> = values.keys().collect();
            keys.sort_unstable();
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                let encoded = serde_json::to_string(key).map_err(|_| {
                    error_for(
                        None,
                        MusicArrangementErrorCode::ArrangementPlanInvalid,
                        "canonical_json",
                        "canonical object key encoding failed",
                    )
                })?;
                output.push_str(&encoded);
                output.push(':');
                append_canonical_json(&values[key], output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

fn matches_prefixed_hex_id(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|suffix| {
        suffix.len() == 16
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    })
}

fn suffix_from_hash(hash: &str) -> &str {
    &hash[..16]
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn is_identifier(value: &str, required_prefix: &str) -> bool {
    value.starts_with(required_prefix)
        && value.len() > required_prefix.len()
        && value.len() <= 160
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

fn is_safe_orchestration_identifier(value: &str, maximum_bytes: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum_bytes
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn is_safe_section_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes[1..].iter().copied().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

fn is_safe_warning_code(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=80).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes[1..].iter().copied().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b':' | b'-')
        })
}

fn is_blind_label(value: &str) -> bool {
    value.len() == 5
        && value.starts_with("MQ-")
        && value.as_bytes()[3..].iter().all(u8::is_ascii_digit)
}

fn contains_explicit_sparse_arrangement_instruction(text: &str) -> bool {
    let folded = text.to_lowercase();
    // Deliberately narrow, versioned lexical rules.  Delivery words such as restrained, intimate,
    // breathy, or their Chinese equivalents do not occur here and therefore cannot lower density.
    let english = [
        "sparse arrangement",
        "minimal arrangement",
        "strip the arrangement",
        "only voice and guitar",
        "only vocal and guitar",
        "no accompaniment",
    ];
    let chinese = ["稀疏编曲", "极简编曲", "只要人声和吉他", "不要伴奏"];
    let has_sparse = english.iter().any(|term| folded.contains(term))
        || chinese.iter().any(|term| text.contains(term));
    if !has_sparse {
        return false;
    }
    // Contextual negation keeps “restrained vocal but full arrangement” legal.
    let negated = [
        "not sparse",
        "not minimal arrangement",
        "full arrangement",
        "编曲丰满",
        "不要稀疏编曲",
        "不要极简编曲",
    ];
    !negated
        .iter()
        .any(|term| folded.contains(term) || text.contains(term))
}

pub(crate) fn sha256_hex(input: &[u8]) -> String {
    const INITIAL: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let bit_length = u64::try_from(input.len())
        .unwrap_or(u64::MAX)
        .wrapping_mul(8);
    let mut padded = input.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_length.to_be_bytes());
    let mut state = INITIAL;
    for chunk in padded.chunks_exact(64) {
        let mut schedule = [0_u32; 64];
        for (index, word) in schedule[..16].iter_mut().enumerate() {
            let offset = index * 4;
            *word = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = schedule[index - 15].rotate_right(7)
                ^ schedule[index - 15].rotate_right(18)
                ^ (schedule[index - 15] >> 3);
            let s1 = schedule[index - 2].rotate_right(17)
                ^ schedule[index - 2].rotate_right(19)
                ^ (schedule[index - 2] >> 10);
            schedule[index] = schedule[index - 16]
                .wrapping_add(s0)
                .wrapping_add(schedule[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..64 {
            let sigma1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ ((!e) & g);
            let temporary_one = h
                .wrapping_add(sigma1)
                .wrapping_add(choice)
                .wrapping_add(K[index])
                .wrapping_add(schedule[index]);
            let sigma0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let temporary_two = sigma0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temporary_one);
            d = c;
            c = b;
            b = a;
            a = temporary_one.wrapping_add(temporary_two);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    state
        .iter()
        .map(|word| format!("{word:08x}"))
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(profile: StyleProfileId) -> MusicGenerationRequestV2 {
        MusicGenerationRequestV2 {
            schema_version: "2.0.0".to_owned(),
            request_id: "music-request-v2-0123456789abcdef".to_owned(),
            project_id: "550e8400-e29b-41d4-a716-446655440000".to_owned(),
            product_mode: ProductMode::Expert,
            style_profile_id: profile,
            quality_policy: QualityPolicy::CandidateOnly,
            render_scope: RenderScope::FullSong,
            render_target: None,
            density_profile_id: DensityProfileId::BalancedV1,
            intentional_minimal_reason: None,
            vocal_performance: vocal(),
            advanced_controls: None,
            arrangement_contract_version: ARRANGEMENT_CONTRACT_VERSION.to_owned(),
            duration_frames: 480_000,
            description: "restrained vocal with a full arrangement".to_owned(),
            lyrics: Some("A short local lyric".to_owned()),
            reference_use: ReferenceUse {
                asset_id: None,
                scope: ReferenceScope::None,
            },
            parent_candidate_sha256: None,
        }
    }

    fn vocal() -> VocalPerformance {
        VocalPerformance {
            presence: VocalPresence::LeadVocal,
            delivery: Some(VocalDelivery::Restrained),
            foreground_priority: VocalForegroundPriority::High,
        }
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn batch0_canonical_fixture_round_trips_through_all_five_typed_contracts() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/music/pop-arrangement-contracts-v2.minimal.json"
        ))
        .expect("fixture JSON");
        assert!(
            serde_json::from_value::<ArrangementIntentV1>(fixture["arrangement_intent"].clone())
                .is_ok()
        );
        assert!(
            serde_json::from_value::<SectionArrangementPlanV1>(
                fixture["section_arrangement_plan"].clone()
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<RawMusicQualityDispositionV1>(
                fixture["music_quality_disposition"].clone()
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<MusicGenerationRequestV2>(
                fixture["music_generation_request"].clone()
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<RawMusicDesignPlanV2>(fixture["music_design_plan"].clone())
                .is_ok()
        );
    }

    #[test]
    fn schema_required_nullable_fields_reject_omission_but_accept_explicit_null() {
        let source =
            serde_json::to_value(request(StyleProfileId::RockBalancedV1)).expect("request JSON");
        for field in [
            "render_target",
            "intentional_minimal_reason",
            "advanced_controls",
            "lyrics",
            "parent_candidate_sha256",
        ] {
            let mut missing = source.clone();
            missing
                .as_object_mut()
                .expect("request object")
                .remove(field);
            assert!(
                serde_json::from_value::<MusicGenerationRequestV2>(missing).is_err(),
                "missing request.{field} must not collapse into null"
            );
        }
        for nested_field in ["delivery", "asset_id"] {
            let mut missing = source.clone();
            let object = missing.as_object_mut().expect("request object");
            let nested = if nested_field == "delivery" {
                object
                    .get_mut("vocal_performance")
                    .and_then(Value::as_object_mut)
                    .expect("vocal object")
            } else {
                object
                    .get_mut("reference_use")
                    .and_then(Value::as_object_mut)
                    .expect("reference object")
            };
            nested.remove(nested_field);
            assert!(
                serde_json::from_value::<MusicGenerationRequestV2>(missing).is_err(),
                "missing nested request.{nested_field} must be rejected"
            );
        }

        let advanced = AdvancedControls {
            steps: 64,
            guidance_milli: 8_000,
            bpm: None,
            key_signature: None,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            lm_thinking: false,
        };
        for field in ["bpm", "key_signature"] {
            let mut missing = serde_json::to_value(&advanced).expect("advanced controls JSON");
            missing
                .as_object_mut()
                .expect("advanced controls object")
                .remove(field);
            assert!(
                serde_json::from_value::<AdvancedControls>(missing).is_err(),
                "missing advanced_controls.{field} must be rejected"
            );
        }
        assert!(
            serde_json::from_value::<RenderTarget>(serde_json::json!({
                "section_id": "intro"
            }))
            .is_err()
        );

        let compiled = ArrangementCompiler::default()
            .compile(&request(StyleProfileId::FolkBalancedV1))
            .expect("compiled intent");
        for field in ["render_target", "intentional_minimal_reason"] {
            let mut missing =
                serde_json::to_value(&compiled.arrangement_intent).expect("intent JSON");
            missing
                .as_object_mut()
                .expect("intent object")
                .remove(field);
            assert!(
                serde_json::from_value::<ArrangementIntentV1>(missing).is_err(),
                "missing intent.{field} must be rejected"
            );
        }

        let identity = LocalAttemptIdentity {
            attempt_id: "music-attempt-0123456789abcdef".to_owned(),
            attempt_number: 1,
            candidate_id: "music-candidate-fedcba9876543210".to_owned(),
            seed: 42,
        };
        let disposition =
            MusicQualityDispositionV1::planned(&identity, compiled.arrangement_intent_sha256, None);
        for field in ["candidate_sha256", "reviewer", "source_quality_review"] {
            let mut missing = serde_json::to_value(&disposition).expect("disposition JSON");
            missing
                .as_object_mut()
                .expect("disposition object")
                .remove(field);
            assert!(
                serde_json::from_value::<RawMusicQualityDispositionV1>(missing).is_err(),
                "missing disposition.{field} must be rejected"
            );
        }
        for field in [
            "parent_candidate_sha256",
            "supersedes_candidate_sha256",
            "analyzer_version",
        ] {
            let mut missing = serde_json::to_value(&disposition).expect("disposition JSON");
            let object = missing.as_object_mut().expect("disposition object");
            let nested = if field == "analyzer_version" {
                object
                    .get_mut("proxy")
                    .and_then(Value::as_object_mut)
                    .expect("proxy object")
            } else {
                object
                    .get_mut("candidate_lineage")
                    .and_then(Value::as_object_mut)
                    .expect("lineage object")
            };
            nested.remove(field);
            assert!(
                serde_json::from_value::<RawMusicQualityDispositionV1>(missing).is_err(),
                "missing disposition.{field} must be rejected"
            );
        }
    }

    #[test]
    fn legacy_versions_wrong_enum_casing_and_missing_contract_fields_fail_closed() {
        let source =
            serde_json::to_value(request(StyleProfileId::RockBalancedV1)).expect("request JSON");

        let mut wrong_case = source.clone();
        wrong_case["product_mode"] = Value::String("Expert".to_owned());
        assert!(serde_json::from_value::<MusicGenerationRequestV2>(wrong_case).is_err());

        let mut unknown_profile = source.clone();
        unknown_profile["style_profile_id"] = Value::String("jazz-balanced-v1".to_owned());
        assert!(serde_json::from_value::<MusicGenerationRequestV2>(unknown_profile).is_err());

        let mut missing_contract = source.clone();
        missing_contract
            .as_object_mut()
            .expect("request object")
            .remove("arrangement_contract_version");
        assert!(serde_json::from_value::<MusicGenerationRequestV2>(missing_contract).is_err());

        let mut legacy = source;
        legacy["schema_version"] = Value::String("1.0.0".to_owned());
        let legacy = serde_json::from_value::<MusicGenerationRequestV2>(legacy)
            .expect("schema string can be parsed before semantic contract validation");
        let error = legacy
            .validate()
            .expect_err("legacy request version must be rejected");
        assert_eq!(
            error.stable_code(),
            "ARRANGEMENT_CONTRACT_VERSION_UNSUPPORTED"
        );
    }

    #[test]
    fn canonical_hash_changes_when_semantic_controls_change() {
        let compiler = ArrangementCompiler::default();
        let baseline = request(StyleProfileId::MainstreamPopBalancedV1);
        let baseline_hash = compiler
            .compile(&baseline)
            .expect("baseline")
            .canonical_plan_sha256;
        let mut changed = baseline;
        changed.product_mode = ProductMode::Advanced;
        changed.quality_policy = QualityPolicy::ArrangementGuarded;
        changed.advanced_controls = Some(AdvancedControls {
            steps: 64,
            guidance_milli: 8_001,
            bpm: None,
            key_signature: None,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            lm_thinking: true,
        });
        assert_ne!(
            baseline_hash,
            compiler
                .compile(&changed)
                .expect("changed controls")
                .canonical_plan_sha256
        );
    }

    #[test]
    fn compiler_is_deterministic_and_seven_profiles_are_not_copies() {
        let compiler = ArrangementCompiler::default();
        let profiles = [
            StyleProfileId::RockBalancedV1,
            StyleProfileId::RnbBalancedV1,
            StyleProfileId::FolkBalancedV1,
            StyleProfileId::RapBalancedV1,
            StyleProfileId::EdmBalancedV1,
            StyleProfileId::MainstreamPopBalancedV1,
            StyleProfileId::PopBalladBalancedV1,
        ];
        let mut sections = Vec::new();
        let mut hashes = Vec::new();
        for profile in profiles {
            let value = request(profile);
            let first = compiler.compile(&value).expect("compile profile");
            for _ in 0..100 {
                assert_eq!(compiler.compile(&value).expect("compile again"), first);
            }
            sections.push(
                first
                    .section_arrangement_plan
                    .sections
                    .iter()
                    .map(|section| {
                        (
                            section.section_function,
                            section.density_band,
                            section.roles.clone(),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            hashes.push(first.canonical_plan_sha256);
        }
        assert_eq!(hashes.len(), 7);
        let golden_hashes = [
            "ffc7d4b1ea76abb81fbd872ff541843ed7963f87e92619f13f57389a9b1247eb",
            "4851da63e38bd1b4933df513473feb61d32afc307a0c2c19f928e6df8106069e",
            "fb83878aa7aa914f3cae235c9223ad84d3ebf72b32cef3b491ccc9387f342294",
            "d0763c3edc61d778631c922603a7b4b466406fcd113eecafd454fb277041d446",
            "63ce02bdc7453fb5fa49c134eb2c07281d753bcf45c185c129fbd111edafb8a0",
            "4d7079ebd3d8d6352658bc0638657f5fc4405fdf6530d0ea824d426c2cb0ef79",
            "5fda30938031925d05aa8ac70a999ba661847791b15a67f6ad1d7bad216e4c50",
        ];
        assert_eq!(
            hashes,
            golden_hashes
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            hashes
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            7
        );
        assert!(sections.iter().enumerate().all(|(index, signature)| {
            sections
                .iter()
                .skip(index + 1)
                .all(|other| signature != other)
        }));
    }

    #[test]
    fn frame_allocation_closes_exactly_across_profile_and_remainder_boundaries() {
        let compiler = ArrangementCompiler::default();
        for profile in [
            StyleProfileId::RockBalancedV1,
            StyleProfileId::RnbBalancedV1,
            StyleProfileId::FolkBalancedV1,
            StyleProfileId::RapBalancedV1,
            StyleProfileId::EdmBalancedV1,
            StyleProfileId::MainstreamPopBalancedV1,
            StyleProfileId::PopBalladBalancedV1,
        ] {
            for duration_frames in [64_u64, 480_001_u64, MAX_SAFE_FRAME] {
                let mut value = request(profile);
                value.duration_frames = duration_frames;
                let compiled = compiler.compile(&value).expect("exact frame allocation");
                let sections = &compiled.section_arrangement_plan.sections;
                assert_eq!(sections.first().expect("section").start_frame, 0);
                assert_eq!(sections.last().expect("section").end_frame, duration_frames);
                assert!(
                    sections
                        .windows(2)
                        .all(|pair| pair[0].end_frame == pair[1].start_frame)
                );
            }
        }
    }

    #[test]
    fn restrained_vocal_and_full_arrangement_is_not_sparse_conflict() {
        let compiled = ArrangementCompiler::default()
            .compile(&request(StyleProfileId::MainstreamPopBalancedV1))
            .expect("restrained but full must compile");
        assert_eq!(
            compiled.arrangement_intent.density_profile_id,
            DensityProfileId::BalancedV1
        );
        assert!(
            compiled
                .section_arrangement_plan
                .sections
                .iter()
                .any(|section| section.section_function == SectionFunction::FinalChorus)
        );
    }

    #[test]
    fn simple_sparse_instruction_has_stable_typed_conflict() {
        let mut value = request(StyleProfileId::MainstreamPopBalancedV1);
        value.product_mode = ProductMode::Simple;
        value.quality_policy = QualityPolicy::ArrangementGuarded;
        value.description = "restrained vocal, sparse arrangement".to_owned();
        let error = ArrangementCompiler::default()
            .compile(&value)
            .expect_err("sparse simple instruction must be rejected");
        assert_eq!(error.stable_code(), "ARRANGEMENT_INTENT_CONFLICT");
        assert_eq!(error.metadata.field, "description");
    }

    #[test]
    fn explicit_negated_sparse_instruction_is_not_misclassified() {
        let mut value = request(StyleProfileId::PopBalladBalancedV1);
        value.product_mode = ProductMode::Simple;
        value.quality_policy = QualityPolicy::ArrangementGuarded;
        value.description = "restrained vocal, not sparse arrangement, full arrangement".to_owned();
        ArrangementCompiler::default()
            .compile(&value)
            .expect("explicit negation must remain legal");
    }

    #[test]
    fn advanced_projection_is_exact_and_mismatch_is_rejected() {
        let mut value = request(StyleProfileId::RockBalancedV1);
        value.product_mode = ProductMode::Advanced;
        value.quality_policy = QualityPolicy::ArrangementGuarded;
        value.advanced_controls = Some(AdvancedControls {
            steps: 200,
            guidance_milli: 30_000,
            bpm: Some(200),
            key_signature: Some(KeySignature {
                tonic: Tonic::DSharp,
                mode: KeyMode::Major,
            }),
            time_signature: TimeSignature {
                numerator: 7,
                denominator: 16,
            },
            lm_thinking: true,
        });
        let compiled = ArrangementCompiler::default()
            .compile(&value)
            .expect("advanced compile");
        assert_eq!(compiled.musical_form.bpm_start, 200);
        assert_eq!(compiled.musical_form.bpm_end, 200);
        assert_eq!(compiled.musical_form.key_center, "D# major");
        assert_eq!(compiled.musical_form.time_signature, "7/16");
        let identity = LocalAttemptIdentity {
            attempt_id: "music-attempt-0123456789abcdef".to_owned(),
            attempt_number: 1,
            candidate_id: "music-candidate-fedcba9876543210".to_owned(),
            seed: 42,
        };
        let mut aggregate = aggregate_from_compiled(&value, &compiled, &identity);
        aggregate.musical_form.instrumental = true;
        let error = aggregate
            .validate_semantics()
            .expect_err("mismatch must fail closed");
        assert_eq!(error.stable_code(), "ARRANGEMENT_PLAN_INVALID");
        assert_eq!(error.metadata.field, "musical_form");

        let mut no_vocal_lm = value;
        no_vocal_lm
            .advanced_controls
            .as_mut()
            .expect("advanced controls")
            .lm_thinking = false;
        let error = ArrangementCompiler::default()
            .compile(&no_vocal_lm)
            .expect_err("advanced vocal requests require lm_thinking");
        assert_eq!(error.metadata.field, "advanced_controls.lm_thinking");
    }

    #[test]
    fn intentional_minimal_is_expert_only_but_retains_development() {
        let mut value = request(StyleProfileId::FolkBalancedV1);
        value.density_profile_id = DensityProfileId::IntentionalMinimalV1;
        value.intentional_minimal_reason = Some("leave space for an exposed lyric".to_owned());
        let compiled = ArrangementCompiler::default()
            .compile(&value)
            .expect("minimal expert");
        assert!(
            compiled
                .section_arrangement_plan
                .sections
                .windows(2)
                .any(|pair| pair[0].roles != pair[1].roles)
        );
        value.product_mode = ProductMode::Advanced;
        value.quality_policy = QualityPolicy::ArrangementGuarded;
        value.advanced_controls = Some(default_advanced_controls(
            value.style_profile_id,
            &value.vocal_performance,
        ));
        let error = ArrangementCompiler::default()
            .compile(&value)
            .expect_err("minimal advanced must fail");
        assert_eq!(error.stable_code(), "ARRANGEMENT_POLICY_NOT_ALLOWED");
    }

    #[test]
    fn product_mode_permission_matrix_is_enforced_by_the_compiler() {
        let compiler = ArrangementCompiler::default();
        let mut simple = request(StyleProfileId::RockBalancedV1);
        simple.product_mode = ProductMode::Simple;
        simple.quality_policy = QualityPolicy::ArrangementGuarded;
        simple.advanced_controls = None;
        compiler.compile(&simple).expect("simple canonical policy");

        let mut advanced = simple.clone();
        advanced.product_mode = ProductMode::Advanced;
        advanced.advanced_controls = Some(default_advanced_controls(
            advanced.style_profile_id,
            &advanced.vocal_performance,
        ));
        compiler
            .compile(&advanced)
            .expect("advanced canonical policy");

        for base in [simple, advanced] {
            let mut candidate_only = base.clone();
            candidate_only.quality_policy = QualityPolicy::CandidateOnly;
            assert!(compiler.compile(&candidate_only).is_err());

            let mut section = base.clone();
            section.render_scope = RenderScope::Section;
            section.render_target = Some(RenderTarget {
                section_id: "intro".to_owned(),
                role: None,
            });
            assert!(compiler.compile(&section).is_err());

            let mut layer = base.clone();
            layer.render_scope = RenderScope::Layer;
            layer.render_target = Some(RenderTarget {
                section_id: "intro".to_owned(),
                role: Some(ArrangementRole::Rhythm),
            });
            assert!(compiler.compile(&layer).is_err());

            let mut minimal = base;
            minimal.density_profile_id = DensityProfileId::IntentionalMinimalV1;
            minimal.intentional_minimal_reason = Some("explicit expert-only sparseness".to_owned());
            assert!(compiler.compile(&minimal).is_err());
        }

        let mut expert_section = request(StyleProfileId::RapBalancedV1);
        expert_section.render_scope = RenderScope::Section;
        expert_section.render_target = Some(RenderTarget {
            section_id: "intro".to_owned(),
            role: None,
        });
        compiler
            .compile(&expert_section)
            .expect("expert candidate-only section is permitted");

        let mut expert_layer = expert_section.clone();
        expert_layer.render_scope = RenderScope::Layer;
        expert_layer.render_target = Some(RenderTarget {
            section_id: "intro".to_owned(),
            role: Some(ArrangementRole::Rhythm),
        });
        compiler
            .compile(&expert_layer)
            .expect("expert candidate-only layer is permitted");

        let mut guarded_section = expert_section.clone();
        guarded_section.quality_policy = QualityPolicy::ArrangementGuarded;
        assert!(compiler.compile(&guarded_section).is_err());

        let mut expert_minimal = request(StyleProfileId::PopBalladBalancedV1);
        expert_minimal.density_profile_id = DensityProfileId::IntentionalMinimalV1;
        expert_minimal.intentional_minimal_reason = Some("exposed lyric opening".to_owned());
        compiler
            .compile(&expert_minimal)
            .expect("expert intentional-minimal is permitted");
    }

    #[test]
    fn unavailable_source_quality_resolver_fails_closed() {
        let resolver = UnavailableSourceQuality90Resolver;
        let error = resolver
            .resolve(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                &valid_source_quality_review_reference(),
            )
            .expect_err("unavailable seam must reject");
        assert_eq!(error, SourceQuality90ResolverError::Unavailable);
    }

    #[test]
    fn persisted_source_quality_90_cannot_be_self_reported_before_trusted_transition_exists() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store.clone(), dispatcher);
        let request = request(StyleProfileId::RnbBalancedV1);
        use_case
            .prepare_and_submit(&request)
            .expect("first planned record");

        let mut document = store.load().expect("document").into_document();
        let mut extension = decode_arrangement_extension(&document, &request).expect("extension");
        let record = extension
            .records
            .get_mut(&request.request_id)
            .expect("planned record");
        record.current_quality_disposition.status = MusicQualityStatus::SourceQuality90Candidate;
        record.current_quality_disposition.candidate_sha256 = Some("a".repeat(64));
        record.current_quality_disposition.proxy = ProxyDisposition {
            status: ProxyStatus::Passed,
            analyzer_version: Some("future-trusted-proxy".to_owned()),
            warning_codes: Vec::new(),
        };
        record.current_quality_disposition.reviewer = Some(HumanReviewer {
            kind: HumanReviewerKind::Human,
            reviewer_id: "reviewer-1".to_owned(),
            display_name: "Reviewer One".to_owned(),
        });
        record.current_quality_disposition.listened_complete = true;
        record.current_quality_disposition.source_quality_review =
            Some(valid_source_quality_review_reference());
        document
            .set_extension(
                MUSIC_ARRANGEMENT_EXTENSION_KEY,
                extension_to_value(&extension, &request).expect("extension value"),
                "2026-08-10T00:00:00.000Z",
            )
            .expect("set extension");

        let error = ValidatedProjectDocument::new(document)
            .expect_err("Batch 1 token must reject a caller-created source-quality transition");
        assert!(
            error.to_string().contains("known project extension"),
            "raw source-quality-90 cannot be persisted through the validated token: {error}"
        );
    }

    #[test]
    fn validated_token_and_reserved_extension_reject_the_same_sensitive_negative_matrix() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let request = request(StyleProfileId::MainstreamPopBalancedV1);
        submitter(store.clone(), dispatcher)
            .prepare_and_submit(&request)
            .expect("valid accepted aggregate");
        let baseline = store.load().expect("accepted document").into_document();
        assert!(
            ValidatedProjectDocument::new(baseline.clone()).is_ok(),
            "a normal accepted outbox is a valid token"
        );

        let replace_extension = |document: &mut ProjectDocument, value: Value| {
            document
                .set_extension(
                    MUSIC_ARRANGEMENT_EXTENSION_KEY,
                    serde_json::from_value::<ExtensionValue>(value).expect("extension value"),
                    "2026-08-10T00:00:01.000Z",
                )
                .expect("replace raw extension")
        };
        let extension_value = || {
            serde_json::to_value(
                baseline
                    .extensions()
                    .get(MUSIC_ARRANGEMENT_EXTENSION_KEY)
                    .expect("arrangement extension"),
            )
            .expect("extension JSON")
        };

        let mut unknown = baseline.clone();
        let mut unknown_value = extension_value();
        unknown_value["unexpected"] = serde_json::json!(true);
        replace_extension(&mut unknown, unknown_value);
        assert!(ValidatedProjectDocument::new(unknown).is_err());

        let mut human = baseline.clone();
        let mut human_value = extension_value();
        human_value["records"][request.request_id.as_str()]["current_quality_disposition"]["status"] =
            serde_json::json!("human_accepted_for_project");
        replace_extension(&mut human, human_value);
        assert!(ValidatedProjectDocument::new(human).is_err());

        let mut embedded_source90 = baseline.clone();
        let mut embedded_source90_value = extension_value();
        embedded_source90_value["records"][request.request_id.as_str()]["music_design_plan"]["initial_quality_disposition"]
            ["status"] = serde_json::json!("source_quality_90_candidate");
        replace_extension(&mut embedded_source90, embedded_source90_value);
        assert!(ValidatedProjectDocument::new(embedded_source90).is_err());

        let mut dispatch_mismatch = baseline.clone();
        let mut dispatch_value = extension_value();
        dispatch_value["records"][request.request_id.as_str()]["dispatch"] =
            serde_json::json!({"status":"accepted","receipt":null});
        replace_extension(&mut dispatch_mismatch, dispatch_value);
        assert!(ValidatedProjectDocument::new(dispatch_mismatch).is_err());

        let mut tampered = baseline.clone();
        let mut tampered_value = extension_value();
        tampered_value["records"][request.request_id.as_str()]["persistent_fingerprint_sha256"] =
            serde_json::json!("a".repeat(64));
        replace_extension(&mut tampered, tampered_value);
        assert!(ValidatedProjectDocument::new(tampered).is_err());

        let pending_store = Arc::new(TestProjectStore::new());
        let pending_dispatcher = Arc::new(TestDispatcher::default());
        pending_dispatcher
            .fail_next
            .store(true, std::sync::atomic::Ordering::SeqCst);
        submitter(pending_store.clone(), pending_dispatcher)
            .prepare_and_submit(&request)
            .expect_err("construct pending aggregate without dispatch acceptance");
        assert!(
            ValidatedProjectDocument::new(
                pending_store
                    .load()
                    .expect("pending document")
                    .into_document(),
            )
            .is_ok(),
            "a normal pending outbox is a valid token"
        );
    }

    fn valid_source_quality_review_reference() -> SourceQualityReviewReference {
        SourceQualityReviewReference {
            review_aggregate_schema_id:
                "https://schemas.local.timbre.dev/music/music-quality-review-aggregate/v1.json"
                    .to_owned(),
            review_aggregate_schema_version: "1.0.0".to_owned(),
            review_pack_sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                .to_owned(),
            review_aggregate_sha256:
                "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".to_owned(),
            candidate_blind_label: "MQ-90".to_owned(),
            review_record_schema_id:
                "https://schemas.local.timbre.dev/music/music-quality-review-record/v1.json"
                    .to_owned(),
            review_record_schema_version: "1.0.0".to_owned(),
            review_record_sha256s: vec![
                "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".to_owned(),
                "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_owned(),
            ],
        }
    }

    fn aggregate_from_compiled(
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
        identity: &LocalAttemptIdentity,
    ) -> MusicDesignPlanV2 {
        MusicDesignPlanV2 {
            schema_version: "2.0.0".to_owned(),
            plan_id: format!(
                "music-design-v2-{}",
                suffix_from_hash(&compiled.canonical_plan_sha256)
            ),
            project_id: request.project_id.clone(),
            title: format!("{} arrangement", request.style_profile_id.title()),
            summary: "Deterministic local arrangement plan awaiting execution routing.".to_owned(),
            musical_form: compiled.musical_form.clone(),
            plan_sha256: compiled.canonical_plan_sha256.clone(),
            arrangement_intent: compiled.arrangement_intent.clone(),
            section_arrangement_plan: compiled.section_arrangement_plan.clone(),
            generation_request: request.clone(),
            initial_quality_disposition: MusicQualityDispositionV1::planned(
                identity,
                compiled.arrangement_intent_sha256.clone(),
                request.parent_candidate_sha256.clone(),
            ),
        }
    }

    struct TestDispatcher {
        calls: std::sync::atomic::AtomicUsize,
        ensure_calls: std::sync::atomic::AtomicUsize,
        retry_calls: std::sync::atomic::AtomicUsize,
        retry_pre_spawn: std::sync::atomic::AtomicBool,
        fail_next: std::sync::atomic::AtomicBool,
        accepted: std::sync::Mutex<BTreeMap<String, (String, MusicArrangementDispatchReceiptV1)>>,
    }

    impl Default for TestDispatcher {
        fn default() -> Self {
            Self {
                calls: std::sync::atomic::AtomicUsize::new(0),
                ensure_calls: std::sync::atomic::AtomicUsize::new(0),
                retry_calls: std::sync::atomic::AtomicUsize::new(0),
                retry_pre_spawn: std::sync::atomic::AtomicBool::new(false),
                fail_next: std::sync::atomic::AtomicBool::new(false),
                accepted: std::sync::Mutex::new(BTreeMap::new()),
            }
        }
    }

    impl MusicArrangementDispatcherPort for TestDispatcher {
        fn ensure_enqueued(
            &self,
            submission: &InternalMusicSubmissionV1,
            submission_fingerprint_sha256: &str,
        ) -> Result<MusicArrangementDispatchReceiptV1, MusicArrangementDispatchError> {
            self.ensure_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if self
                .fail_next
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Err(MusicArrangementDispatchError::new(
                    "injected dispatcher failure",
                ));
            }
            let mut accepted = self
                .accepted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((fingerprint, receipt)) = accepted.get(submission.submission_id()) {
                if fingerprint != submission_fingerprint_sha256 {
                    return Err(
                        MusicArrangementDispatchError::identity_fingerprint_conflict(
                            "submission id already belongs to a different payload",
                        ),
                    );
                }
                return Ok(receipt.clone());
            }
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let receipt = MusicArrangementDispatchReceiptV1::new(
                submission.submission_id(),
                submission_fingerprint_sha256,
                format!("music-job-{}", submission.submission_id()),
            )?;
            accepted.insert(
                submission.submission_id().to_owned(),
                (submission_fingerprint_sha256.to_owned(), receipt.clone()),
            );
            Ok(receipt)
        }

        fn retry_pre_spawn_failure(
            &self,
            submission: &InternalMusicSubmissionV1,
            submission_fingerprint_sha256: &str,
        ) -> Result<Option<MusicArrangementDispatchReceiptV1>, MusicArrangementDispatchError>
        {
            self.retry_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if !self
                .retry_pre_spawn
                .load(std::sync::atomic::Ordering::SeqCst)
            {
                return Ok(None);
            }
            let accepted = self
                .accepted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some((fingerprint, receipt)) = accepted.get(submission.submission_id()) else {
                return Err(MusicArrangementDispatchError::new(
                    "retry cannot find the durable accepted receipt",
                ));
            };
            if fingerprint != submission_fingerprint_sha256 {
                return Err(
                    MusicArrangementDispatchError::identity_fingerprint_conflict(
                        "retry fingerprint does not match the durable accepted receipt",
                    ),
                );
            }
            Ok(Some(receipt.clone()))
        }
    }

    struct TestIdentitySource {
        sequence: std::sync::atomic::AtomicU64,
    }

    impl Default for TestIdentitySource {
        fn default() -> Self {
            Self {
                sequence: std::sync::atomic::AtomicU64::new(1),
            }
        }
    }

    impl LocalAttemptIdentityPort for TestIdentitySource {
        fn allocate(
            &self,
            _request: &MusicGenerationRequestV2,
            attempt_number: u64,
        ) -> Result<LocalAttemptIdentity, MusicArrangementError> {
            let sequence = self
                .sequence
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(LocalAttemptIdentity {
                attempt_id: format!("music-attempt-{sequence:016x}"),
                attempt_number,
                candidate_id: format!("music-candidate-{sequence:016x}"),
                seed: sequence,
            })
        }
    }

    struct FixedClock;

    impl MusicArrangementClockPort for FixedClock {
        fn now_rfc3339(&self) -> String {
            "2026-08-10T00:00:00.000Z".to_owned()
        }
    }

    struct TestProjectStore {
        document: std::sync::Mutex<ProjectDocument>,
        fail_next_cas: std::sync::atomic::AtomicBool,
        cas_calls: std::sync::atomic::AtomicUsize,
        fail_on_cas_call: std::sync::atomic::AtomicUsize,
        inject_generation_conflict: std::sync::atomic::AtomicBool,
    }

    impl TestProjectStore {
        fn new() -> Self {
            Self {
                document: std::sync::Mutex::new(
                    ProjectDocument::empty(
                        ProjectId::parse("550e8400-e29b-41d4-a716-446655440000")
                            .expect("test project id"),
                        "Arrangement Tests",
                        "2026-08-10T00:00:00.000Z",
                    )
                    .expect("test project"),
                ),
                fail_next_cas: std::sync::atomic::AtomicBool::new(false),
                cas_calls: std::sync::atomic::AtomicUsize::new(0),
                fail_on_cas_call: std::sync::atomic::AtomicUsize::new(0),
                inject_generation_conflict: std::sync::atomic::AtomicBool::new(false),
            }
        }
    }

    impl ProjectDocumentStorePort for TestProjectStore {
        fn load(&self) -> Result<ValidatedProjectDocument, crate::ProjectDocumentStoreError> {
            ValidatedProjectDocument::new(
                self.document
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
            )
        }

        fn compare_and_swap(
            &self,
            expected_revision: timbre_domain::ProjectRevision,
            document: &ValidatedProjectDocument,
        ) -> Result<ProjectDocumentStoreCasOutcome, crate::ProjectDocumentStoreError> {
            let cas_call = self
                .cas_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                + 1;
            if self
                .fail_next_cas
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Err(crate::ProjectDocumentStoreError::new(
                    "injected write failure",
                ));
            }
            if self
                .fail_on_cas_call
                .load(std::sync::atomic::Ordering::SeqCst)
                == cas_call
            {
                return Err(crate::ProjectDocumentStoreError::new(
                    "injected write failure at deterministic CAS call",
                ));
            }
            let mut current = self
                .document
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if self
                .inject_generation_conflict
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                let generation_value =
                    serde_json::from_value::<ExtensionValue>(serde_json::json!({
                        "jobs": {}
                    }))
                    .expect("generation extension");
                current
                    .set_extension(
                        "timbre.generation",
                        generation_value,
                        "2026-08-10T00:00:01.000Z",
                    )
                    .expect("inject generation extension");
                return Ok(ProjectDocumentStoreCasOutcome::Conflict {
                    current: ValidatedProjectDocument::new(current.clone())?,
                });
            }
            if current.revision() != expected_revision {
                return Ok(ProjectDocumentStoreCasOutcome::Conflict {
                    current: ValidatedProjectDocument::new(current.clone())?,
                });
            }
            if document.revision() <= expected_revision {
                return Err(crate::ProjectDocumentStoreError::new(
                    "revision must advance",
                ));
            }
            *current = document.document().clone();
            Ok(ProjectDocumentStoreCasOutcome::Applied {
                document: ValidatedProjectDocument::new(current.clone())?,
            })
        }
    }

    fn submitter(
        store: Arc<TestProjectStore>,
        dispatcher: Arc<TestDispatcher>,
    ) -> PrepareAndSubmitMusicGeneration {
        PrepareAndSubmitMusicGeneration::new(
            store,
            ArrangementCompiler::default(),
            Arc::new(TestIdentitySource::default()),
            Arc::new(FixedClock),
            test_execution_admission(),
            dispatcher,
        )
    }

    /// Test-only composition authority for Batch 1/2 persistence and outbox coverage. It uses
    /// the production application validator and an explicit complete component snapshot; it is
    /// never selected by desktop/MCP production composition and does not infer evidence from a
    /// path, fixture name, or global switch.
    struct TestRouteResolver;

    impl crate::ArrangementRouteResolverPort for TestRouteResolver {
        fn resolve_current(
            &self,
            request: &crate::ArrangementRouteRequestV1,
        ) -> Result<crate::ArrangementRouteAssessmentV1, crate::ModelRuntimeError> {
            // This is explicit test-only verified evidence. The production ModelPack adapter
            // never creates `AceLm17B` evidence without trustworthy component metadata.
            let dependencies = crate::ArrangementRouteDependencySnapshotV1::new(
                "test-arrangement-pack",
                "1.0.0",
                "a".repeat(64),
                [
                    crate::ArrangementRouteComponentV1::AceSingleMixRuntime,
                    crate::ArrangementRouteComponentV1::AceLm17B,
                ],
            )
            .expect("test route dependency closure");
            Ok(crate::resolve_arrangement_route_v1(request, &dependencies))
        }
    }

    /// Explicit mutable test-only evidence used to prove that pre-spawn does not trust the
    /// private initial snapshot. Production composition never imports this resolver.
    struct MutableTestRouteResolver {
        lm_verified: std::sync::atomic::AtomicBool,
        runtime_fingerprint_changed: std::sync::atomic::AtomicBool,
    }

    impl crate::ArrangementRouteResolverPort for MutableTestRouteResolver {
        fn resolve_current(
            &self,
            request: &crate::ArrangementRouteRequestV1,
        ) -> Result<crate::ArrangementRouteAssessmentV1, crate::ModelRuntimeError> {
            let mut components = vec![crate::ArrangementRouteComponentV1::AceSingleMixRuntime];
            if self.lm_verified.load(std::sync::atomic::Ordering::SeqCst) {
                components.push(crate::ArrangementRouteComponentV1::AceLm17B);
            }
            let dependencies = crate::ArrangementRouteDependencySnapshotV1::new(
                "mutable-test-arrangement-pack",
                "1.0.0",
                if self
                    .runtime_fingerprint_changed
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    "e".repeat(64)
                } else {
                    "d".repeat(64)
                },
                components,
            )
            .expect("mutable test dependency closure");
            Ok(crate::resolve_arrangement_route_v1(request, &dependencies))
        }
    }

    /// Deliberately malformed trusted-port output used only to prove admission rejects it before
    /// media inspection or persistence. This is a negative test fixture, not a future route or
    /// a test-only authorization path.
    struct MalformedReadyRouteResolver;

    impl crate::ArrangementRouteResolverPort for MalformedReadyRouteResolver {
        fn resolve_current(
            &self,
            request: &crate::ArrangementRouteRequestV1,
        ) -> Result<crate::ArrangementRouteAssessmentV1, crate::ModelRuntimeError> {
            let dependencies = crate::ArrangementRouteDependencySnapshotV1::new(
                "malformed-test-arrangement-pack",
                "1.0.0",
                "e".repeat(64),
                [
                    crate::ArrangementRouteComponentV1::AceSingleMixRuntime,
                    crate::ArrangementRouteComponentV1::AceLm17B,
                ],
            )
            .expect("complete test dependency closure");
            let mut assessment = crate::resolve_arrangement_route_v1(request, &dependencies);
            assessment.status = crate::ArrangementRouteStatus::Ready;
            assessment.blockers.clear();
            assessment.supported_reference_scopes = vec![ReferenceScope::TimbreOnly];
            assessment.dependency_fingerprint_sha256 = "f".repeat(64);
            Ok(assessment)
        }
    }

    struct TestReferenceUsePolicy;

    impl crate::ReferenceUsePolicyPort for TestReferenceUsePolicy {
        fn admit_rights_and_review(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            scope: ReferenceScope,
        ) -> Result<crate::ReferenceRightsReviewV1, crate::ReferencePolicyFailure> {
            if scope != ReferenceScope::TimbreOnly {
                return Err(crate::ReferencePolicyFailure::new(
                    crate::ReferencePolicyFailureCode::ScopeNotApproved,
                    "reference_use.scope",
                    "the test reference authority permits only timbre_only",
                ));
            }
            crate::ReferenceRightsReviewV1::new("c".repeat(64)).map_err(|_| {
                crate::ReferencePolicyFailure::new(
                    crate::ReferencePolicyFailureCode::ScopeNotApproved,
                    "reference_use.review",
                    "the test reference review closure is invalid",
                )
            })
        }

        fn verify_path_and_hash(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            scope: ReferenceScope,
            review: &crate::ReferenceRightsReviewV1,
        ) -> Result<(), crate::ReferencePolicyFailure> {
            if scope == ReferenceScope::TimbreOnly && review.validate().is_ok() {
                return Ok(());
            }
            Err(crate::ReferencePolicyFailure::new(
                crate::ReferencePolicyFailureCode::IntegrityMismatch,
                "reference_use",
                "the test reference identity does not close",
            ))
        }
    }

    /// A none-scope request must form its canonical snapshot without asking a rights authority
    /// to resolve a path, read bytes, or synthesize review evidence.
    struct ReferenceNoneMustNotTouchPolicy;

    impl crate::ReferenceUsePolicyPort for ReferenceNoneMustNotTouchPolicy {
        fn admit_rights_and_review(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            _scope: ReferenceScope,
        ) -> Result<crate::ReferenceRightsReviewV1, crate::ReferencePolicyFailure> {
            panic!("reference_scope=none must not request rights/review admission")
        }

        fn verify_path_and_hash(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            _scope: ReferenceScope,
            _review: &crate::ReferenceRightsReviewV1,
        ) -> Result<(), crate::ReferencePolicyFailure> {
            panic!("reference_scope=none must not resolve or read a reference path")
        }
    }

    /// Route admission follows trusted rights/review, but it must still stop before the media
    /// path/hash phase when the route cannot honor the requested scope.
    struct RouteBlockedMustNotTouchMediaPolicy;

    impl crate::ReferenceUsePolicyPort for RouteBlockedMustNotTouchMediaPolicy {
        fn admit_rights_and_review(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            scope: ReferenceScope,
        ) -> Result<crate::ReferenceRightsReviewV1, crate::ReferencePolicyFailure> {
            if scope == ReferenceScope::TimbreOnly {
                return crate::ReferenceRightsReviewV1::new("c".repeat(64)).map_err(|_| {
                    crate::ReferencePolicyFailure::new(
                        crate::ReferencePolicyFailureCode::ScopeNotApproved,
                        "reference_use.review",
                        "test rights/review closure is invalid",
                    )
                });
            }
            Err(crate::ReferencePolicyFailure::new(
                crate::ReferencePolicyFailureCode::ScopeNotApproved,
                "reference_use.scope",
                "test rights authority permits only timbre_only",
            ))
        }

        fn verify_path_and_hash(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            _scope: ReferenceScope,
            _review: &crate::ReferenceRightsReviewV1,
        ) -> Result<(), crate::ReferencePolicyFailure> {
            panic!("a route-blocked request must not resolve or read a reference path")
        }
    }

    #[derive(Default)]
    struct CountingReferencePolicy {
        rights_calls: std::sync::atomic::AtomicUsize,
        media_calls: std::sync::atomic::AtomicUsize,
    }

    impl crate::ReferenceUsePolicyPort for CountingReferencePolicy {
        fn admit_rights_and_review(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            scope: ReferenceScope,
        ) -> Result<crate::ReferenceRightsReviewV1, crate::ReferencePolicyFailure> {
            self.rights_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if scope == ReferenceScope::TimbreOnly {
                return crate::ReferenceRightsReviewV1::new("c".repeat(64)).map_err(|_| {
                    crate::ReferencePolicyFailure::new(
                        crate::ReferencePolicyFailureCode::ScopeNotApproved,
                        "reference_use.review",
                        "test rights/review closure is invalid",
                    )
                });
            }
            Err(crate::ReferencePolicyFailure::new(
                crate::ReferencePolicyFailureCode::ScopeNotApproved,
                "reference_use.scope",
                "test rights authority permits only timbre_only",
            ))
        }

        fn verify_path_and_hash(
            &self,
            _asset: &crate::ReferenceAssetFactsV1,
            _scope: ReferenceScope,
            _review: &crate::ReferenceRightsReviewV1,
        ) -> Result<(), crate::ReferencePolicyFailure> {
            self.media_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }

    fn test_execution_admission() -> Arc<dyn MusicExecutionAdmissionPort> {
        Arc::new(crate::MusicExecutionAdmissionService::new(
            Arc::new(TestRouteResolver),
            Arc::new(TestReferenceUsePolicy),
        ))
    }

    fn insert_reference_asset(store: &TestProjectStore) -> String {
        let asset_id = AssetId::parse("650e8400-e29b-41d4-a716-446655440000").expect("asset id");
        let rights_id =
            timbre_domain::RightsRecordId::parse("750e8400-e29b-41d4-a716-446655440000")
                .expect("rights id");
        let asset = timbre_domain::ProjectAsset::new(
            asset_id.clone(),
            timbre_domain::ProjectAssetKind::Source,
            "sources/reference.wav",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            rights_id,
            2,
            48_000,
        )
        .expect("reference asset");
        store
            .document
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .upsert_asset(asset, "2026-08-10T00:00:00.000Z")
            .expect("insert reference asset");
        asset_id.as_str().to_owned()
    }

    #[test]
    fn external_request_rejects_seed_attempt_candidate_worker_and_path_controls() {
        for forbidden in [
            "seed",
            "attempt_id",
            "candidate_id",
            "worker",
            "path",
            "output_path",
            "command",
            "model_path",
            "sfz_path",
            "instrument_id",
            "instrument_layer",
            "prompt",
            "status",
            "quality_disposition",
            "source_quality_review",
            "execution_admission",
            "executionAdmission",
            "route_assessment",
            "ready",
            "dependency_fingerprint_sha256",
            "reference_snapshot",
            "authority",
        ] {
            let mut value = serde_json::to_value(request(StyleProfileId::RockBalancedV1))
                .expect("request JSON");
            value
                .as_object_mut()
                .expect("object")
                .insert(forbidden.to_owned(), serde_json::json!("external-control"));
            assert!(
                serde_json::from_value::<MusicGenerationRequestV2>(value).is_err(),
                "{forbidden} must be rejected as an unknown external control"
            );
        }
    }

    #[test]
    fn use_case_validates_actual_target_section_and_reference_admission() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store.clone(), dispatcher.clone());
        let mut missing_section = request(StyleProfileId::RockBalancedV1);
        missing_section.render_scope = RenderScope::Section;
        missing_section.render_target = Some(RenderTarget {
            section_id: "missing_section".to_owned(),
            role: None,
        });
        let target_error = use_case
            .prepare_and_submit(&missing_section)
            .expect_err("schema-safe but absent section must fail semantic validation");
        assert_eq!(target_error.stable_code(), "ARRANGEMENT_SCOPE_NOT_ALLOWED");
        assert_eq!(target_error.metadata.field, "render_target.section_id");

        let mut missing_asset = request(StyleProfileId::FolkBalancedV1);
        missing_asset.reference_use = ReferenceUse {
            asset_id: Some("650e8400-e29b-41d4-a716-446655440000".to_owned()),
            scope: ReferenceScope::TimbreOnly,
        };
        let asset_error = use_case
            .prepare_and_submit(&missing_asset)
            .expect_err("reference asset must exist in ProjectDocument");
        assert_eq!(asset_error.metadata.field, "reference_use.asset_id");

        let asset_id = insert_reference_asset(&store);
        missing_asset.request_id = "music-request-v2-fedcba9876543210".to_owned();
        missing_asset.reference_use.asset_id = Some(asset_id);
        let route_error = use_case
            .prepare_and_submit(&missing_asset)
            .expect_err("no test authority may fabricate a current non-none reference route");
        assert_eq!(route_error.stable_code(), "REFERENCE_ROUTE_UNSUPPORTED");
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "a non-none route rejection must precede candidate persistence and dispatch"
        );
    }

    #[test]
    fn reference_none_creates_a_canonical_snapshot_without_touching_a_reference_policy() {
        let store = Arc::new(TestProjectStore::new());
        let document = store.load().expect("test project document");
        let value = request(StyleProfileId::RockBalancedV1);
        let compiled = ArrangementCompiler::default()
            .compile(&value)
            .expect("valid none-scope test arrangement");
        let admission = crate::MusicExecutionAdmissionService::new(
            Arc::new(TestRouteResolver),
            Arc::new(ReferenceNoneMustNotTouchPolicy),
        )
        .admit_pre_submit(document.document(), &value, &compiled)
        .expect("none-scope admission is path-free");

        assert_eq!(admission.reference_snapshot.scope, ReferenceScope::None);
        assert_eq!(admission.reference_snapshot.asset_id, None);
        assert_eq!(admission.reference_snapshot.rights_record_id, None);
        assert_eq!(admission.reference_snapshot.media_sha256, None);
        assert_eq!(admission.reference_snapshot.review_fingerprint_sha256, None);
    }

    #[test]
    fn blocked_live_route_does_not_touch_reference_media_policy() {
        let store = Arc::new(TestProjectStore::new());
        let asset_id = insert_reference_asset(&store);
        let document = store.load().expect("test project document");
        let mut value = request(StyleProfileId::RockBalancedV1);
        value.reference_use = ReferenceUse {
            asset_id: Some(asset_id),
            scope: ReferenceScope::TimbreOnly,
        };
        let compiled = ArrangementCompiler::default()
            .compile(&value)
            .expect("valid non-none test arrangement");
        let admission = crate::MusicExecutionAdmissionService::new(
            Arc::new(TestRouteResolver),
            Arc::new(RouteBlockedMustNotTouchMediaPolicy),
        );

        let error = admission
            .admit_pre_submit(document.document(), &value, &compiled)
            .expect_err("the current non-none reference route must block before media access");
        assert_eq!(error.stable_code(), "REFERENCE_ROUTE_UNSUPPORTED");
    }

    #[test]
    fn malformed_ready_resolver_is_rejected_before_media_persistence_or_dispatch() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let asset_id = insert_reference_asset(&store);
        let revision_before = store
            .load()
            .expect("project with authoritative reference asset")
            .revision();
        let policy = Arc::new(CountingReferencePolicy::default());
        let use_case = PrepareAndSubmitMusicGeneration::new(
            store.clone(),
            ArrangementCompiler::default(),
            Arc::new(TestIdentitySource::default()),
            Arc::new(FixedClock),
            Arc::new(crate::MusicExecutionAdmissionService::new(
                Arc::new(MalformedReadyRouteResolver),
                policy.clone(),
            )),
            dispatcher.clone(),
        );
        let mut value = request(StyleProfileId::RockBalancedV1);
        value.reference_use = ReferenceUse {
            asset_id: Some(asset_id),
            scope: ReferenceScope::TimbreOnly,
        };

        let error = use_case
            .prepare_and_submit(&value)
            .expect_err("an invalid resolver assessment must fail closed");
        assert_eq!(error.stable_code(), "ARRANGEMENT_ROUTE_UNAVAILABLE");
        assert_eq!(
            policy
                .rights_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "strict ordering still completes rights/review before route assessment"
        );
        assert_eq!(
            policy.media_calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "malformed readiness must be rejected before a path/hash/media read"
        );
        assert_eq!(
            store.load().expect("unchanged project document").revision(),
            revision_before,
            "malformed readiness must not create a durable candidate"
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "malformed readiness must not dispatch a worker job"
        );
    }

    #[test]
    fn pre_spawn_rejects_live_dependency_fingerprint_mutation_without_new_dispatch() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let resolver = Arc::new(MutableTestRouteResolver {
            lm_verified: std::sync::atomic::AtomicBool::new(true),
            runtime_fingerprint_changed: std::sync::atomic::AtomicBool::new(false),
        });
        let use_case = PrepareAndSubmitMusicGeneration::new(
            store,
            ArrangementCompiler::default(),
            Arc::new(TestIdentitySource::default()),
            Arc::new(FixedClock),
            Arc::new(crate::MusicExecutionAdmissionService::new(
                resolver.clone(),
                Arc::new(TestReferenceUsePolicy),
            )),
            dispatcher.clone(),
        );
        let value = request(StyleProfileId::FolkBalancedV1);
        let prepared = use_case
            .prepare_and_submit(&value)
            .expect("initial validator-closed dependency snapshot admits one durable candidate");

        resolver
            .runtime_fingerprint_changed
            .store(true, std::sync::atomic::Ordering::SeqCst);

        let error = use_case
            .revalidate_before_worker_start(
                prepared.record().internal_submission.submission_id(),
                &prepared.record().submission_fingerprint_sha256,
            )
            .expect_err("live ModelPack dependency fingerprint mutation must block pre-spawn");
        assert_eq!(error.code(), "ARRANGEMENT_ROUTE_UNAVAILABLE");
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "pre-spawn revalidation must not create a second dispatch"
        );
        assert_eq!(
            dispatcher
                .ensure_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "pre-spawn revalidation must not use outbox acceptance as an authorization bypass"
        );
    }

    #[test]
    fn pre_spawn_re_resolves_live_model_components_instead_of_trusting_the_private_snapshot() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let resolver = Arc::new(MutableTestRouteResolver {
            lm_verified: std::sync::atomic::AtomicBool::new(true),
            runtime_fingerprint_changed: std::sync::atomic::AtomicBool::new(false),
        });
        let use_case = PrepareAndSubmitMusicGeneration::new(
            store,
            ArrangementCompiler::default(),
            Arc::new(TestIdentitySource::default()),
            Arc::new(FixedClock),
            Arc::new(crate::MusicExecutionAdmissionService::new(
                resolver.clone(),
                Arc::new(TestReferenceUsePolicy),
            )),
            dispatcher,
        );
        let value = request(StyleProfileId::RockBalancedV1);
        let prepared = use_case
            .prepare_and_submit(&value)
            .expect("explicit initial LM evidence admits the durable candidate");
        assert!(
            prepared
                .record()
                .internal_submission
                .execution_admission
                .route_assessment
                .is_ready(),
            "the test begins with a real persisted initial assessment"
        );

        resolver
            .lm_verified
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let error = use_case
            .revalidate_before_worker_start(
                prepared.record().internal_submission.submission_id(),
                &prepared.record().submission_fingerprint_sha256,
            )
            .expect_err("lost live LM component must block before worker start");
        assert_eq!(error.code(), "ARRANGEMENT_ROUTE_UNAVAILABLE");
        assert!(
            error.guidance().contains("current arrangement route"),
            "the typed pre-spawn failure must not expose paths or reuse the old ready snapshot"
        );
    }

    #[test]
    fn accepted_replay_uses_only_the_trusted_same_identity_pre_spawn_retry_port() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store, dispatcher.clone());
        let value = request(StyleProfileId::FolkBalancedV1);
        let first = use_case
            .prepare_and_submit(&value)
            .expect("initial accepted arrangement record");
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(
            dispatcher
                .ensure_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );

        dispatcher
            .retry_pre_spawn
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let replay = use_case
            .prepare_and_submit(&value)
            .expect("accepted replay can ask the trusted dispatcher to retry the same job");
        assert!(replay.is_idempotent_replay());
        assert_eq!(
            replay.record().internal_submission.submission_id(),
            first.record().internal_submission.submission_id(),
            "recovery retains the exact durable submission identity"
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(
            dispatcher
                .ensure_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "accepted records do not re-enqueue a second logical job"
        );
        assert_eq!(
            dispatcher
                .retry_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "only the trusted dispatcher sees the durable retry request"
        );
    }

    #[test]
    fn reroll_assigns_new_identity_and_retains_parent_candidate_lineage() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store.clone(), dispatcher);
        let first_request = request(StyleProfileId::EdmBalancedV1);
        let first = use_case
            .prepare_and_submit(&first_request)
            .expect("first candidate");
        let mut reroll = first_request.clone();
        reroll.request_id = "music-request-v2-fedcba9876543210".to_owned();
        let second = use_case.prepare_and_submit(&reroll).expect("reroll");
        assert_ne!(
            first.record.local_attempt_identity.attempt_id,
            second.record.local_attempt_identity.attempt_id
        );
        assert_ne!(
            first.record.local_attempt_identity.candidate_id,
            second.record.local_attempt_identity.candidate_id
        );
        assert_ne!(
            first.record.local_attempt_identity.seed,
            second.record.local_attempt_identity.seed
        );
        assert_eq!(second.record.local_attempt_identity.attempt_number, 2);
        let extension = decode_arrangement_extension(&store.load().expect("document"), &reroll)
            .expect("extension");
        assert!(extension.records.contains_key(&first_request.request_id));
        assert!(extension.records.contains_key(&reroll.request_id));
        assert_eq!(
            extension
                .record(&first_request.request_id)
                .expect("first candidate remains addressable")
                .local_attempt_identity()
                .candidate_id,
            first.record.local_attempt_identity.candidate_id
        );
    }

    #[test]
    fn use_case_persists_before_dispatch_and_replay_is_idempotent() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store.clone(), dispatcher.clone());
        let value = request(StyleProfileId::MainstreamPopBalancedV1);

        let first = use_case.prepare_and_submit(&value).expect("first submit");
        assert!(!first.idempotent_replay);
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        let stored = store.load().expect("stored document");
        let extension = decode_arrangement_extension(&stored, &value).expect("extension");
        assert_eq!(extension.records.len(), 1);
        assert_eq!(
            extension.records[&value.request_id].persistent_fingerprint_sha256,
            first.record.persistent_fingerprint_sha256
        );

        let replay = use_case
            .prepare_and_submit(&value)
            .expect("idempotent replay");
        assert!(replay.idempotent_replay);
        assert_eq!(replay.record, first.record);
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn persistence_failure_does_not_dispatch_or_advance_document() {
        let store = Arc::new(TestProjectStore::new());
        store
            .fail_next_cas
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store.clone(), dispatcher.clone());
        let value = request(StyleProfileId::MainstreamPopBalancedV1);

        let error = use_case
            .prepare_and_submit(&value)
            .expect_err("storage failure must fail before queueing");
        assert_eq!(error.stable_code(), "PROJECT_DOCUMENT_PERSISTENCE_FAILED");
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            0
        );
        let stored = store.load().expect("document after failure");
        assert_eq!(stored.revision().get(), 0);
        assert!(
            !stored
                .extensions()
                .contains_key(MUSIC_ARRANGEMENT_EXTENSION_KEY)
        );
    }

    #[test]
    fn dispatcher_failure_leaves_a_durable_pending_outbox_that_restart_replays() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        dispatcher
            .fail_next
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let value = request(StyleProfileId::MainstreamPopBalancedV1);
        let first_use_case = submitter(store.clone(), dispatcher.clone());
        let error = first_use_case
            .prepare_and_submit(&value)
            .expect_err("first dispatcher failure must retain a retryable pending outbox");
        assert_eq!(error.stable_code(), "ARRANGEMENT_DISPATCH_PENDING");
        let pending =
            decode_arrangement_extension(&store.load().expect("pending document"), &value)
                .expect("pending extension")
                .record(&value.request_id)
                .expect("pending record")
                .clone();
        assert_eq!(
            pending.dispatch_status(),
            MusicArrangementDispatchStatusV1::Pending
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            0
        );

        let restarted_use_case = submitter(store.clone(), dispatcher.clone());
        let recovered = restarted_use_case
            .prepare_and_submit(&value)
            .expect("restart replay must recover the exact pending submission");
        assert!(recovered.is_idempotent_replay());
        assert_eq!(
            recovered.record().local_attempt_identity(),
            pending.local_attempt_identity()
        );
        assert_eq!(
            recovered.record().dispatch_status(),
            MusicArrangementDispatchStatusV1::Accepted
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn expert_pending_replay_reuses_the_persisted_provider_and_conflicts_before_dispatch_on_change()
    {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        dispatcher
            .fail_next
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let mut draft = request(StyleProfileId::MainstreamPopBalancedV1);
        draft.lyrics = None;
        let mut final_request = draft.clone();
        final_request.description = "durable Prompt Writer text".to_owned();
        final_request.lyrics = Some("A real durable lyric".to_owned());
        let draft_fingerprint = canonical_expert_draft_fingerprint(&draft, "writer-a", None)
            .expect("canonical expert origin");

        let first_use_case = submitter(store.clone(), dispatcher.clone());
        let error = first_use_case
            .prepare_and_submit_with_context_and_expert_draft(
                &final_request,
                None,
                Some(draft_fingerprint),
                Some("writer-a".to_owned()),
            )
            .expect_err("first dispatch failure leaves the expert record pending");
        assert_eq!(error.stable_code(), "ARRANGEMENT_DISPATCH_PENDING");
        assert_eq!(
            dispatcher
                .ensure_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );

        let restarted_use_case = submitter(store, dispatcher.clone());
        let changed_provider = restarted_use_case
            .replay_expert_if_present(&draft, Some("writer-b"), None)
            .expect_err("explicit provider changes must conflict before recovery dispatch");
        assert_eq!(
            changed_provider.stable_code(),
            "ARRANGEMENT_DISPATCH_CONFLICT"
        );
        assert_eq!(
            dispatcher
                .ensure_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "changed provider must not call the durable dispatcher"
        );

        let recovered = restarted_use_case
            .replay_expert_if_present(&draft, None, None)
            .expect("caller None must use the persisted provider identity")
            .expect("pending expert record must be found");
        assert!(recovered.is_idempotent_replay());
        assert_eq!(
            recovered
                .record()
                .internal_submission
                .execution_projection()
                .resolved_prompt_provider_id
                .as_deref(),
            Some("writer-a")
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn accepted_dispatch_before_ack_survives_crash_window_without_a_second_job() {
        let store = Arc::new(TestProjectStore::new());
        // First CAS stores pending; the second is the acknowledgement after the durable
        // dispatcher has accepted the submission. Simulate a process crash at that boundary.
        store
            .fail_on_cas_call
            .store(2, std::sync::atomic::Ordering::SeqCst);
        let dispatcher = Arc::new(TestDispatcher::default());
        let value = request(StyleProfileId::RockBalancedV1);
        let first_use_case = submitter(store.clone(), dispatcher.clone());
        let error = first_use_case
            .prepare_and_submit(&value)
            .expect_err("ack storage failure leaves pending state after dispatcher acceptance");
        assert_eq!(error.stable_code(), "PROJECT_DOCUMENT_PERSISTENCE_FAILED");
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        let pending =
            decode_arrangement_extension(&store.load().expect("pending document"), &value)
                .expect("pending extension")
                .record(&value.request_id)
                .expect("pending record")
                .clone();
        assert_eq!(
            pending.dispatch_status(),
            MusicArrangementDispatchStatusV1::Pending
        );

        store
            .fail_on_cas_call
            .store(0, std::sync::atomic::Ordering::SeqCst);
        let restarted_use_case = submitter(store.clone(), dispatcher.clone());
        let recovered = restarted_use_case
            .prepare_and_submit(&value)
            .expect("same durable submission must be acknowledged after restart");
        assert_eq!(
            recovered.record().dispatch_status(),
            MusicArrangementDispatchStatusV1::Accepted
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(
            recovered
                .record()
                .dispatch_receipt()
                .expect("receipt")
                .job_reference(),
            format!("music-job-{}", pending.internal_submission.submission_id())
        );
    }

    #[test]
    fn one_hundred_concurrent_pending_recoveries_share_one_logical_job_and_receipt() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        dispatcher
            .fail_next
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let value = request(StyleProfileId::RnbBalancedV1);
        submitter(store.clone(), dispatcher.clone())
            .prepare_and_submit(&value)
            .expect_err("seed a durable pending outbox");

        let use_case = Arc::new(submitter(store, dispatcher.clone()));
        let mut handles = Vec::new();
        for _ in 0..100 {
            let use_case = use_case.clone();
            let request = value.clone();
            handles.push(std::thread::spawn(move || {
                use_case.prepare_and_submit(&request)
            }));
        }
        let mut receipts = Vec::new();
        for handle in handles {
            let prepared = handle
                .join()
                .expect("recovery thread must not panic")
                .expect("bounded recovery must converge");
            receipts.push(
                prepared
                    .record()
                    .dispatch_receipt()
                    .expect("each recovery returns accepted receipt")
                    .clone(),
            );
        }
        assert!(receipts.windows(2).all(|window| window[0] == window[1]));
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn dispatcher_rejects_same_submission_id_with_a_different_fingerprint() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let value = request(StyleProfileId::FolkBalancedV1);
        let prepared = submitter(store, dispatcher.clone())
            .prepare_and_submit(&value)
            .expect("accepted arrangement");
        let mut altered = prepared.record().internal_submission.clone();
        altered.prompt.push_str(" altered");
        let conflict = dispatcher
            .ensure_enqueued(&altered, &canonical_sha256(&altered).expect("fingerprint"))
            .expect_err("same submission id with a different payload is a stable conflict");
        assert_eq!(
            conflict.kind(),
            MusicArrangementDispatchErrorKind::IdentityFingerprintConflict
        );
    }

    #[test]
    fn vocal_execution_without_usable_lyrics_is_rejected_before_persistence_or_dispatch() {
        for lyrics in [
            None,
            Some("".to_owned()),
            Some("   \t\n".to_owned()),
            Some("[Instrumental]".to_owned()),
        ] {
            let store = Arc::new(TestProjectStore::new());
            let dispatcher = Arc::new(TestDispatcher::default());
            let mut value = request(StyleProfileId::RockBalancedV1);
            value.lyrics = lyrics;

            let error = submitter(store.clone(), dispatcher.clone())
                .prepare_and_submit(&value)
                .expect_err(
                    "vocal execution without usable lyrics must not create an outbox record",
                );
            assert_eq!(error.stable_code(), "ARRANGEMENT_PLAN_INVALID");
            assert_eq!(error.metadata.field, "lyrics");
            assert_eq!(
                dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
                0,
                "invalid vocal lyrics must not reach the dispatcher"
            );
            assert_eq!(
                store.load().expect("unchanged document").revision().get(),
                0
            );
        }
    }

    #[test]
    fn legacy_instrumental_sentinel_is_never_persisted_but_null_instrumental_lyrics_are() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let mut sentinel = request(StyleProfileId::RockBalancedV1);
        sentinel.vocal_performance = VocalPerformance {
            presence: VocalPresence::Instrumental,
            delivery: None,
            foreground_priority: VocalForegroundPriority::None,
        };
        sentinel.lyrics = Some("[Instrumental]".to_owned());
        let error = submitter(store.clone(), dispatcher.clone())
            .prepare_and_submit(&sentinel)
            .expect_err("adapter-only sentinel must not enter the durable execution record");
        assert_eq!(error.stable_code(), "ARRANGEMENT_PLAN_INVALID");
        assert_eq!(error.metadata.field, "lyrics");
        assert_eq!(
            store.load().expect("unchanged document").revision().get(),
            0
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            0
        );

        sentinel.lyrics = None;
        let prepared = submitter(store, dispatcher)
            .prepare_and_submit(&sentinel)
            .expect("real instrumental requests keep null lyrics durably");
        let projection = prepared.record().internal_submission.execution_projection();
        assert!(projection.instrumental);
        assert_eq!(projection.lyrics, None);
    }

    #[test]
    fn raw_arrangement_extension_rejects_record_limits_and_legacy_internal_records_during_decode() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let request = request(StyleProfileId::FolkBalancedV1);
        let prepared = submitter(store, dispatcher)
            .prepare_and_submit(&request)
            .expect("valid record template");
        let record = serde_json::to_value(prepared.record()).expect("record JSON");
        let mut records = serde_json::Map::new();
        for index in 0..MAX_PERSISTED_ARRANGEMENT_RECORDS {
            records.insert(format!("music-request-v2-{index:016x}"), record.clone());
        }
        let at_limit = serde_json::json!({
            "schema_version": "1.0.0",
            "records": records,
        });
        assert!(
            serde_json::from_value::<RawMusicArrangementExtensionV1>(at_limit.clone()).is_ok(),
            "the raw bounded decoder must accept exactly the frozen record limit"
        );
        let mut too_many = at_limit;
        too_many["records"][format!(
            "music-request-v2-{:016x}",
            MAX_PERSISTED_ARRANGEMENT_RECORDS
        )] = record.clone();
        let extension: ExtensionValue =
            serde_json::from_value(too_many).expect("raw extension JSON");
        let error = decode_arrangement_extension_value(&extension, Some(&request))
            .expect_err("max+1 records must fail during raw extension decode");
        assert_eq!(error.stable_code(), "PROJECT_DOCUMENT_PERSISTENCE_FAILED");

        // Batch 1 persisted records cannot be partially default-upgraded: Batch 2's private
        // execution/context facts are required at strict load time, before replay or dispatch.
        for field in [
            "prompt",
            "duration_frames",
            "product_mode",
            "orchestration_context",
            "expert_draft_fingerprint_sha256",
            "resolved_prompt_provider_id",
            "execution_admission",
        ] {
            let mut legacy_record = record.clone();
            legacy_record["internal_submission"]
                .as_object_mut()
                .expect("internal submission object")
                .remove(field);
            let mut legacy_records = serde_json::Map::new();
            legacy_records.insert(request.request_id.clone(), legacy_record);
            let mut legacy_extension = serde_json::Map::new();
            legacy_extension.insert(
                "schema_version".to_owned(),
                Value::String("1.0.0".to_owned()),
            );
            legacy_extension.insert("records".to_owned(), Value::Object(legacy_records));
            let extension: ExtensionValue = serde_json::from_value(Value::Object(legacy_extension))
                .expect("legacy-shaped extension JSON");
            let error = decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("legacy internal submission missing {field} must fail closed");
            assert_eq!(error.stable_code(), "PROJECT_DOCUMENT_PERSISTENCE_FAILED");
            assert_eq!(
                error.metadata.field, "project_document.extensions.timbre.music-arrangement",
                "missing legacy internal field {field} must report the stable load boundary"
            );
        }

        let mut old_component_axis_record = record.clone();
        old_component_axis_record["internal_submission"]["execution_admission"]["route_assessment"]
            ["dependency_snapshot"]["component_evidence"]
            .as_array_mut()
            .expect("current component evidence array")
            .retain(|entry| entry["component"] != "ace_turbo");
        let extension: ExtensionValue = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "records": { request.request_id.clone(): old_component_axis_record },
        }))
        .expect("old five-axis execution admission JSON");
        assert_eq!(
            decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("old component-axis persistence must fail closed")
                .stable_code(),
            "PROJECT_DOCUMENT_PERSISTENCE_FAILED"
        );

        for lyrics in [
            Value::Null,
            Value::String(String::new()),
            Value::String("  \t\n".to_owned()),
            Value::String("[Instrumental]".to_owned()),
        ] {
            let mut poisoned_record = record.clone();
            poisoned_record["internal_submission"]["lyrics"] = lyrics;
            let mut poisoned_records = serde_json::Map::new();
            poisoned_records.insert(request.request_id.clone(), poisoned_record);
            let extension: ExtensionValue = serde_json::from_value(serde_json::json!({
                "schema_version": "1.0.0",
                "records": poisoned_records,
            }))
            .expect("poisoned extension JSON");
            let error = decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("poisoned vocal execution record must fail closed during raw load");
            assert_eq!(error.stable_code(), "PROJECT_DOCUMENT_PERSISTENCE_FAILED");
        }

        let mut unpaired_provider_record = record.clone();
        unpaired_provider_record["internal_submission"]["resolved_prompt_provider_id"] =
            Value::String("writer-a".to_owned());
        let mut records = serde_json::Map::new();
        records.insert(request.request_id.clone(), unpaired_provider_record);
        let extension: ExtensionValue = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "records": records,
        }))
        .expect("unpaired provider extension JSON");
        assert_eq!(
            decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("unpaired provider provenance must fail closed")
                .stable_code(),
            "PROJECT_DOCUMENT_PERSISTENCE_FAILED"
        );

        let mut unpaired_hash_record = record.clone();
        unpaired_hash_record["internal_submission"]["expert_draft_fingerprint_sha256"] =
            Value::String("f".repeat(64));
        let mut records = serde_json::Map::new();
        records.insert(request.request_id.clone(), unpaired_hash_record);
        let extension: ExtensionValue = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "records": records,
        }))
        .expect("unpaired hash extension JSON");
        assert_eq!(
            decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("unpaired expert hash provenance must fail closed")
                .stable_code(),
            "PROJECT_DOCUMENT_PERSISTENCE_FAILED"
        );

        let mut unknown_provenance_record = record.clone();
        unknown_provenance_record["internal_submission"]["resolved_prompt_provider_extra"] =
            Value::String("writer-a".to_owned());
        let mut records = serde_json::Map::new();
        records.insert(request.request_id.clone(), unknown_provenance_record);
        let extension: ExtensionValue = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "records": records,
        }))
        .expect("unknown provenance extension JSON");
        assert_eq!(
            decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("unknown provider provenance field must fail closed")
                .stable_code(),
            "PROJECT_DOCUMENT_PERSISTENCE_FAILED"
        );

        let mut malformed_provider_record = record.clone();
        malformed_provider_record["internal_submission"]["expert_draft_fingerprint_sha256"] =
            Value::String("f".repeat(64));
        malformed_provider_record["internal_submission"]["resolved_prompt_provider_id"] =
            Value::String(" writer-a ".to_owned());
        let mut records = serde_json::Map::new();
        records.insert(request.request_id.clone(), malformed_provider_record);
        let extension: ExtensionValue = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "records": records,
        }))
        .expect("malformed provider extension JSON");
        assert_eq!(
            decode_arrangement_extension_value(&extension, Some(&request))
                .expect_err("noncanonical provider provenance must fail closed")
                .stable_code(),
            "PROJECT_DOCUMENT_PERSISTENCE_FAILED"
        );
    }

    #[test]
    fn real_rust_execution_admission_record_crosses_ajv_and_raw_rehydrate_boundaries() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let value = request(StyleProfileId::MainstreamPopBalancedV1);
        let prepared = submitter(store.clone(), dispatcher)
            .prepare_and_submit(&value)
            .expect("validator-closed private execution admission record");
        let document = store.load().expect("persisted ProjectDocument");
        let extension = document
            .document()
            .extensions()
            .get(MUSIC_ARRANGEMENT_EXTENSION_KEY)
            .expect("durable arrangement extension");

        let serialized_submission = serde_json::to_value(&prepared.record().internal_submission)
            .expect("private submission JSON");
        let mut actual_keys = serialized_submission
            .as_object()
            .expect("private submission object")
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        actual_keys.sort();
        let mut fixture_keys = vec![
            "schema_version",
            "submission_id",
            "request_id",
            "candidate_id",
            "seed",
            "prompt",
            "lyrics",
            "instrumental",
            "duration_frames",
            "product_mode",
            "style_profile_id",
            "quality_policy",
            "render_scope",
            "render_target",
            "density_profile_id",
            "vocal_performance",
            "advanced_controls",
            "resolved_render_controls",
            "section_arrangement_plan",
            "arrangement_plan_sha256",
            "expert_draft_fingerprint_sha256",
            "resolved_prompt_provider_id",
            "orchestration_context",
            "execution_admission",
        ];
        fixture_keys.sort();
        assert_eq!(actual_keys, fixture_keys);

        let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let document_path = std::env::temp_dir().join(format!(
            "timbre-batch3-rust-ajv-{}-{}-{}.json",
            std::process::id(),
            document.document().revision().get(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock after Unix epoch")
                .as_nanos(),
        ));
        let document_json = serde_json::to_vec(document.document()).expect("ProjectDocument JSON");
        std::fs::write(&document_path, document_json).expect("write isolated Ajv fixture");
        let output = std::process::Command::new("node")
            .arg("tools/schema/validate-project-document.mjs")
            .arg("schemas/project/project-document.v1.schema.json")
            .arg(&document_path)
            .current_dir(&workspace)
            .output()
            .expect("invoke local offline Node/Ajv validator");
        let cleanup = std::fs::remove_file(&document_path);
        assert!(cleanup.is_ok(), "remove owned temporary Ajv fixture");
        assert!(
            output.status.success(),
            "real Rust serializer output must pass ProjectDocument Ajv: {}",
            String::from_utf8_lossy(&output.stderr),
        );
        assert!(
            decode_arrangement_extension_value(extension, Some(&value)).is_ok(),
            "the Ajv-valid Rust serializer output must rehydrate through the strict raw record"
        );
    }

    #[test]
    fn cas_conflict_retries_from_current_snapshot_and_preserves_generation_extension() {
        let store = Arc::new(TestProjectStore::new());
        store
            .inject_generation_conflict
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = submitter(store.clone(), dispatcher.clone());
        let value = request(StyleProfileId::RockBalancedV1);

        use_case
            .prepare_and_submit(&value)
            .expect("retry after one compare-and-swap conflict");
        let stored = store.load().expect("stored after retry");
        assert!(stored.extensions().contains_key("timbre.generation"));
        assert!(
            stored
                .extensions()
                .contains_key(MUSIC_ARRANGEMENT_EXTENSION_KEY)
        );
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn concurrent_same_request_has_one_dispatch_and_one_persisted_attempt() {
        let store = Arc::new(TestProjectStore::new());
        let dispatcher = Arc::new(TestDispatcher::default());
        let use_case = Arc::new(submitter(store.clone(), dispatcher.clone()));
        let value = request(StyleProfileId::RnbBalancedV1);
        std::thread::scope(|scope| {
            let left = use_case.clone();
            let right = use_case.clone();
            let left_request = value.clone();
            let right_request = value.clone();
            let left_handle = scope.spawn(move || left.prepare_and_submit(&left_request));
            let right_handle = scope.spawn(move || right.prepare_and_submit(&right_request));
            left_handle
                .join()
                .expect("left thread")
                .expect("left result");
            right_handle
                .join()
                .expect("right thread")
                .expect("right result");
        });
        let stored = store.load().expect("stored document");
        let extension = decode_arrangement_extension(&stored, &value).expect("extension");
        assert_eq!(extension.records.len(), 1);
        assert_eq!(
            dispatcher.calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn explicit_v1_projection_is_idempotent_and_never_claims_v2_quality() {
        let source = valid_v1_plan();
        let first = project_v1_unverified(source.clone()).expect("project v1");
        let second = project_v1_unverified(source.clone()).expect("project v1 again");
        assert_eq!(first, second);
        assert_eq!(
            first.quality_status,
            V1UnverifiedQualityStatus::V1Unverified
        );
        assert_eq!(first.source_plan, source);
        let mut unknown = valid_v1_plan();
        unknown["opaque_v1_field"] = serde_json::json!(true);
        assert!(project_v1_unverified(unknown).is_err());
        assert!(project_v1_unverified(serde_json::json!({"schema_version":"1.0.0"})).is_err());
        assert!(project_v1_unverified(serde_json::json!({"schema_version":"2.0.0"})).is_err());
    }

    #[test]
    fn px084_v1_decimal_plan_is_strictly_accepted_with_the_node_canonical_hash() {
        let source: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/music/music-design-plan-px084.v1.json"
        ))
        .expect("PX-084 fixture JSON");
        let before = source.clone();
        let projection = project_v1_unverified(source).expect("strict PX-084 v1 projection");
        assert_eq!(projection.source_plan, before, "v1 projection is read-only");
        assert_eq!(
            projection.source_canonical_sha256,
            "6994c168d3f4cbc57c5687358c7b8d018be70cd27b1df5b427eee6b9079a84fd",
            "the decimal-capable v1 canonicalizer matches Node's sorted JSON hash"
        );
    }

    #[test]
    fn v1_canonical_uses_ecmascript_fixed_notation_at_one_micro() {
        let value = serde_json::json!({"intensity": 0.000001});
        let canonical = canonical_v1_json(&value).expect("canonical v1 JSON");
        assert_eq!(canonical, r#"{"intensity":0.000001}"#);
        assert_eq!(
            sha256_hex(canonical.as_bytes()),
            "e5c52af031de0d194d367c9603f2cd241570d0a3665a80a704edd3cd82205819"
        );
    }

    #[test]
    fn v1_jcs_number_formatter_covers_ecmascript_boundaries() {
        let vectors = [
            (0.0, "0"),
            (-0.0, "0"),
            (0.000001, "0.000001"),
            (0.0000001, "1e-7"),
            (999_999.999_999, "999999.999999"),
            (100_000_000_000_000_000_000.0, "100000000000000000000"),
            (1e21, "1e+21"),
            (-1e21, "-1e+21"),
            (f64::from_bits(1), "5e-324"),
            (f64::MAX, "1.7976931348623157e+308"),
            (333_333_333.333_333_29, "333333333.3333333"),
        ];
        for (value, expected) in vectors {
            assert_eq!(
                ecmascript_number_to_string(value).expect("finite JCS number"),
                expected,
                "IEEE-754 bits {:016x}",
                value.to_bits()
            );
        }
        assert!(ecmascript_number_to_string(f64::NAN).is_err());
        assert!(ecmascript_number_to_string(f64::INFINITY).is_err());

        for (left, right, expected) in [
            ("1e-6", "0.000001", "0.000001"),
            ("1e-7", "0.0000001", "1e-7"),
            ("1e+03", "1000.0", "1000"),
            ("-0", "-0.0", "0"),
        ] {
            let left: Value = serde_json::from_str(left).expect("left JSON number");
            let right: Value = serde_json::from_str(right).expect("right JSON number");
            assert_eq!(canonical_v1_json(&left).expect("left canonical"), expected);
            assert_eq!(
                canonical_v1_json(&right).expect("right canonical"),
                expected
            );
        }
    }

    #[test]
    fn v1_jcs_number_formatter_matches_rfc8785_appendix_b_vectors() {
        // RFC 8785 Appendix B records the source IEEE-754 bits, not decimal Rust literals. Keeping
        // the bits here also locks the same-length/tie and fixed/scientific transition cases.
        let vectors = [
            (0x0000_0000_0000_0000, "0"),
            (0x8000_0000_0000_0000, "0"),
            (0x0000_0000_0000_0001, "5e-324"),
            (0x8000_0000_0000_0001, "-5e-324"),
            (0x7fef_ffff_ffff_ffff, "1.7976931348623157e+308"),
            (0xffef_ffff_ffff_ffff, "-1.7976931348623157e+308"),
            (0x4340_0000_0000_0000, "9007199254740992"),
            (0xc340_0000_0000_0000, "-9007199254740992"),
            (0x4430_0000_0000_0000, "295147905179352830000"),
            (0x44b5_2d02_c7e1_4af5, "9.999999999999997e+22"),
            (0x44b5_2d02_c7e1_4af6, "1e+23"),
            (0x44b5_2d02_c7e1_4af7, "1.0000000000000001e+23"),
            (0x444b_1ae4_d6e2_ef4e, "999999999999999700000"),
            (0x444b_1ae4_d6e2_ef4f, "999999999999999900000"),
            (0x444b_1ae4_d6e2_ef50, "1e+21"),
            (0x444b_1ae4_d6e2_ef51, "1.0000000000000001e+21"),
            (0x444b_1ae4_d6e2_ef52, "1.0000000000000003e+21"),
            (0x3eb0_c6f7_a0b5_ed8c, "9.999999999999997e-7"),
            (0x3eb0_c6f7_a0b5_ed8d, "0.000001"),
            (0x3eb0_c6f7_a0b5_ed8e, "0.0000010000000000000002"),
            (0xbecb_f647_612f_3696, "-0.0000033333333333333333"),
            (0x4314_3ff3_c1cb_0959, "1424953923781206.2"),
            // A shortest-decimal tie regression found by the differential below: Rust Display
            // selects the adjacent ...271.3 string, while ECMAScript requires ...271.2.
            (0xc30f_83bb_b0f4_cb3a, "-1108820803623271.2"),
        ];
        for (bits, expected) in vectors {
            let value = f64::from_bits(bits);
            assert_eq!(
                ecmascript_number_to_string(value).expect("RFC 8785 finite number"),
                expected,
                "RFC 8785 bits {bits:016x}"
            );
        }
        for bits in [
            0x7ff0_0000_0000_0000,
            0xfff0_0000_0000_0000,
            0x7ff8_0000_0000_0000,
        ] {
            assert!(
                ecmascript_number_to_string(f64::from_bits(bits)).is_err(),
                "non-finite RFC 8785 bits {bits:016x} must fail closed"
            );
        }
    }

    #[test]
    fn v1_jcs_number_formatter_matches_node_for_one_million_ieee754_patterns() {
        const NODE_NUMBER_REFERENCE: &str = r#"
let source = "";
for await (const chunk of process.stdin) source += chunk;
const bits = JSON.parse(source);
const buffer = Buffer.allocUnsafe(8);
const values = bits.map((hex) => {
  buffer.writeBigUInt64BE(BigInt(`0x${hex}`));
  return JSON.stringify(buffer.readDoubleBE(0));
});
process.stdout.write(JSON.stringify(values));
"#;

        let mut state = 0x6a09_e667_f3bc_c909_u64;
        let mut values = Vec::new();
        let mut bit_strings = Vec::new();
        while values.len() < 1_000_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let value = f64::from_bits(state);
            if value.is_finite() {
                values.push(value);
                bit_strings.push(format!("{state:016x}"));
            }
        }

        let mut child = std::process::Command::new("node")
            .args(["--input-type=module", "--eval", NODE_NUMBER_REFERENCE])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn independent Node number reference");
        {
            use std::io::Write as _;
            child
                .stdin
                .as_mut()
                .expect("Node stdin")
                .write_all(&serde_json::to_vec(&bit_strings).expect("bit strings JSON"))
                .expect("write number reference input");
        }
        let output = child
            .wait_with_output()
            .expect("wait for Node number reference");
        assert!(
            output.status.success(),
            "Node number reference failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let expected: Vec<String> =
            serde_json::from_slice(&output.stdout).expect("Node number outputs");
        assert_eq!(values.len(), expected.len());
        for (value, expected) in values.into_iter().zip(expected) {
            assert_eq!(
                ecmascript_number_to_string(value).expect("finite JCS number"),
                expected,
                "IEEE-754 bits {:016x}",
                value.to_bits()
            );
        }
    }

    #[test]
    fn v1_jcs_uses_utf16_key_order_and_json_string_escaping() {
        let mut object = serde_json::Map::new();
        object.insert("\u{e000}".to_owned(), Value::String("private".to_owned()));
        object.insert("😀".to_owned(), Value::String("astral".to_owned()));
        object.insert("中".to_owned(), Value::String("chinese".to_owned()));
        object.insert("é".to_owned(), Value::String("precomposed".to_owned()));
        object.insert("e\u{301}".to_owned(), Value::String("combining".to_owned()));
        object.insert("a".to_owned(), Value::String("ascii".to_owned()));
        let canonical = canonical_v1_json(&Value::Object(object)).expect("UTF-16 JCS object");
        assert!(
            "\u{e000}" < "😀",
            "Rust scalar ordering puts BMP private-use before the astral key"
        );
        assert_eq!(
            canonical,
            "{\"a\":\"ascii\",\"e\u{301}\":\"combining\",\"é\":\"precomposed\",\"中\":\"chinese\",\"😀\":\"astral\",\"\u{e000}\":\"private\"}"
        );
        assert!(
            canonical.find("\"😀\"").expect("astral JCS key")
                < canonical
                    .find("\"\u{e000}\"")
                    .expect("BMP private-use JCS key"),
            "UTF-16 ordering deliberately reverses Rust scalar order for BMP versus astral"
        );
        assert_eq!(
            canonical_v1_json(&Value::String(
                "quote\" slash/ backslash\\ tab\t newline\n control\u{f} 中文😀".to_owned()
            ))
            .expect("JCS string"),
            "\"quote\\\" slash/ backslash\\\\ tab\\t newline\\n control\\u000f 中文😀\""
        );

        let left = serde_json::json!(["first", "second"]);
        let right = serde_json::json!(["second", "first"]);
        assert_ne!(
            canonical_v1_sha256(&left).expect("left array hash"),
            canonical_v1_sha256(&right).expect("right array hash")
        );
    }

    #[test]
    fn schema_valid_v1_canonical_bytes_and_hash_match_an_independent_node_process() {
        const NODE_JCS_REFERENCE: &str = r#"
import { createHash } from "node:crypto";
let source = "";
for await (const chunk of process.stdin) source += chunk;
const value = JSON.parse(source);
function canonicalize(item) {
  if (item === null || typeof item !== "object") return JSON.stringify(item);
  if (Array.isArray(item)) return `[${item.map(canonicalize).join(",")}]`;
  return `{${Object.keys(item).sort().map((key) =>
    `${JSON.stringify(key)}:${canonicalize(item[key])}`
  ).join(",")}}`;
}
const canonical = canonicalize(value);
const hash = createHash("sha256").update(Buffer.from(canonical, "utf8")).digest("hex");
process.stdout.write(`${hash}\n${canonical}`);
"#;

        let mut source: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/music/music-design-plan-px084.v1.json"
        ))
        .expect("PX-084 fixture JSON");
        source["title"] = serde_json::json!("中文 e\u{301} 😀 quote\" slash/ newline\n");
        source["sections"][0]["start_seconds"] =
            Value::Number(serde_json::Number::from_f64(-0.0).expect("negative zero number"));
        source["sections"][0]["intensity"] = serde_json::json!(0.000001);
        source["generation_strategy"]["seed_base"] = serde_json::json!(MAX_SAFE_FRAME);
        project_v1_unverified(source.clone()).expect("schema-valid JCS boundary plan");

        let rust_canonical = canonical_v1_json(&source).expect("Rust production JCS");
        let rust_hash = sha256_hex(rust_canonical.as_bytes());
        assert_eq!(
            rust_hash,
            "a43a6303c72ede043203f257ff288576a2570dc18a8fae027fe079927d8c7459"
        );
        let mut child = std::process::Command::new("node")
            .args(["--input-type=module", "--eval", NODE_JCS_REFERENCE])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn independent Node JCS reference");
        {
            use std::io::Write as _;
            child
                .stdin
                .as_mut()
                .expect("Node stdin")
                .write_all(&serde_json::to_vec(&source).expect("source JSON bytes"))
                .expect("write Node JCS input");
        }
        let output = child
            .wait_with_output()
            .expect("wait for Node JCS reference");
        assert!(
            output.status.success(),
            "Node JCS reference failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let node_output = String::from_utf8(output.stdout).expect("Node UTF-8 output");
        let (node_hash, node_canonical) = node_output
            .split_once('\n')
            .expect("Node hash and canonical bytes");
        assert_eq!(rust_canonical.as_bytes(), node_canonical.as_bytes());
        assert_eq!(rust_hash, node_hash);
    }

    #[test]
    fn v1_seed_base_is_bounded_to_the_cross_language_safe_integer() {
        let mut at_max = valid_v1_plan();
        at_max["generation_strategy"]["seed_base"] = serde_json::json!(MAX_SAFE_FRAME);
        assert!(project_v1_unverified(at_max).is_ok());

        let mut above_max = valid_v1_plan();
        above_max["generation_strategy"]["seed_base"] = serde_json::json!(MAX_SAFE_FRAME + 1);
        assert!(project_v1_unverified(above_max).is_err());

        let mut mathematical_integers = valid_v1_plan();
        mathematical_integers["musical_form"]["section_count"] =
            serde_json::from_str("2.0").expect("JSON mathematical integer");
        mathematical_integers["generation_strategy"]["candidates_per_section"] =
            serde_json::from_str("1e0").expect("exponent JSON mathematical integer");
        mathematical_integers["generation_strategy"]["seed_base"] =
            serde_json::from_str("1.0").expect("seed JSON mathematical integer");
        assert!(
            project_v1_unverified(mathematical_integers).is_ok(),
            "Rust integer DTO follows JSON Schema's mathematical integer semantics"
        );

        let mut fractional_integer = valid_v1_plan();
        fractional_integer["generation_strategy"]["seed_base"] = serde_json::json!(1.5);
        assert!(project_v1_unverified(fractional_integer).is_err());
    }

    fn valid_v1_plan() -> Value {
        serde_json::json!({
            "schema_version": "1.0.0",
            "plan_id": "music-design-0123456789abcdef",
            "title": "Decimal legacy plan",
            "source": {
                "user_prompt": "a compact legacy arrangement",
                "rough_duration_seconds": 30.5,
                "strict_duration": false,
                "instrumental": true,
                "lyrics_language": null,
                "design_pack_refs": ["legacy-pack"]
            },
            "intent": {
                "use_case": "legacy test",
                "summary": "A legal v1 decimal fixture.",
                "mood_arc": ["calm", "release"],
                "negative_constraints": ["no silence", "no clipping", "no noise"]
            },
            "musical_form": {
                "natural_duration_seconds": 30.5,
                "duration_reason": "two compact sections",
                "bpm_start": 90.5,
                "bpm_end": 91.5,
                "key_center": "D minor",
                "time_signature": "4/4",
                "section_count": 2
            },
            "sections": [
                {
                    "section_id": "intro", "role": "intro", "start_seconds": 0.0, "end_seconds": 12.5,
                    "intensity": 0.2, "tension": 0.3, "emotion": "calm", "arrangement_goal": "begin clearly",
                    "lead_motifs": ["motif-a"], "required_layers": ["bass", "drums"], "ace_caption": "clear intro", "lyrics_text": null
                },
                {
                    "section_id": "release", "role": "release", "start_seconds": 12.5, "end_seconds": 30.5,
                    "intensity": 0.6, "tension": 0.5, "emotion": "release", "arrangement_goal": "finish clearly",
                    "lead_motifs": ["motif-a"], "required_layers": ["bass", "harmony"], "ace_caption": "clear release", "lyrics_text": null
                }
            ],
            "tracks": [
                {"track_id":"bass", "role":"bass", "timbre":"warm bass", "register":"low", "stereo_position":"center", "appears_in_sections":["intro", "release"], "function":"foundation"},
                {"track_id":"drums", "role":"drums", "timbre":"dry kit", "register":"mid", "stereo_position":"wide", "appears_in_sections":["intro"], "function":"pulse"},
                {"track_id":"harmony", "role":"harmony", "timbre":"soft keys", "register":"mid", "stereo_position":"wide", "appears_in_sections":["release"], "function":"colour"}
            ],
            "generation_strategy": {
                "primary_route":"segmented_text2music", "ace_step_model":"acestep-v15-turbo", "lm_required":false, "lm_model":null,
                "allow_model_duration_override":false, "candidates_per_section":1, "seed_base":1,
                "assembly":{"route":"bar_aligned_section_assembly", "handle_seconds":0.5, "crossfade_seconds":0.5, "target_loudness_lufs":-16.0, "preserve_section_markers":true},
                "repair_pass":{"enabled":false, "task_type":"none", "repair_windows_from_quality_report":false, "max_window_seconds":10.5}
            },
            "acceptance_focus": ["clear pulse", "clear form", "clear ending"]
        })
    }
}
