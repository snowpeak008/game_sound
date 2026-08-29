//! Versioned, request-scoped music execution route capability contracts.
//!
//! This module is deliberately filesystem-free. Infrastructure supplies a verified, current
//! ModelPack dependency snapshot; the pure resolver turns that snapshot and a validated
//! arrangement request projection into a truthful `ready | blocked` assessment.  It never
//! accepts a caller-provided route id, readiness flag, model path, worker id, or fingerprint.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    AdvancedControls, DensityProfileId, MusicGenerationRequestV2, ProductMode, QualityPolicy,
    ReferenceScope, RenderScope, RenderTarget, ResolvedRenderControlsV1, StyleProfileId,
    VocalPerformance, canonical_sha256,
};

pub const ARRANGEMENT_ROUTE_CONTRACT_VERSION_V1: &str = "1.0.0";
pub const ARRANGEMENT_ROUTE_RESOLVER_VERSION_V1: &str = "arrangement-route-resolver-v1";

/// Live infrastructure boundary for a request-scoped route assessment.  Implementations must
/// re-inspect trusted local ModelPack evidence; they never accept a route id, readiness flag,
/// path, command, or worker identity from desktop, MCP, or another caller.
pub trait ArrangementRouteResolverPort: Send + Sync {
    fn resolve_current(
        &self,
        request: &ArrangementRouteRequestV1,
    ) -> Result<ArrangementRouteAssessmentV1, crate::ModelRuntimeError>;
}

/// A finite execution identity.  Names describe an actual executable route, not a prompt or
/// profile preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangementRouteId {
    AceSingleMixCandidateV1,
    PopularMusicArrangerGuardedFullSongV1,
    AceSectionCandidateV1,
    AceLayerCandidateV1,
}

impl ArrangementRouteId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AceSingleMixCandidateV1 => "ace_single_mix_candidate_v1",
            Self::PopularMusicArrangerGuardedFullSongV1 => {
                "popular_music_arranger_guarded_full_song_v1"
            }
            Self::AceSectionCandidateV1 => "ace_section_candidate_v1",
            Self::AceLayerCandidateV1 => "ace_layer_candidate_v1",
        }
    }
}

/// A component is an independently verified capability axis.  Presence of one component never
/// implies the presence of any other component or an arranger/isolated-reference guarantee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangementRouteComponentV1 {
    /// A verified generic ACE single-mix worker/runtime/model-root closure. This is deliberately
    /// narrower than a named model variant: the current binding does not prove Turbo, Base, LM,
    /// stem, section, layer, or support-layer semantics.
    AceSingleMixRuntime,
    /// A named Turbo variant. It is independent from the generic single-mix runtime closure:
    /// a directory, engine label, or historical run cannot verify it.
    AceTurbo,
    #[serde(rename = "ace_lm_1_7b")]
    AceLm17B,
    AceBase,
    StemSeparation,
    SupportLayerV1,
}

impl ArrangementRouteComponentV1 {
    const ALL: [Self; 6] = [
        Self::AceSingleMixRuntime,
        Self::AceTurbo,
        Self::AceLm17B,
        Self::AceBase,
        Self::StemSeparation,
        Self::SupportLayerV1,
    ];

    /// Complete fixed evidence axis. Infrastructure must report every entry as independently
    /// verified, unverified, or unavailable; omitted axes are not silently treated as absent.
    pub const ALL_FOR_EVIDENCE: [Self; 6] = Self::ALL;

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AceSingleMixRuntime => "ace_single_mix_runtime",
            Self::AceTurbo => "ace_turbo",
            Self::AceLm17B => "ace_lm_1_7b",
            Self::AceBase => "ace_base",
            Self::StemSeparation => "stem_separation",
            Self::SupportLayerV1 => "support_layer_v1",
        }
    }
}

/// Evidence state is intentionally distinct from physical absence.  Current binding metadata
/// leaves named variants and isolation components unverified; it must not reinterpret that gap
/// as a positive capability or infer it from a path, engine label, or historical run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangementRouteComponentEvidenceStateV1 {
    Verified,
    Unverified,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementRouteComponentEvidenceV1 {
    pub component: ArrangementRouteComponentV1,
    pub state: ArrangementRouteComponentEvidenceStateV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangementRouteStatus {
    Ready,
    Blocked,
}

impl ArrangementRouteStatus {
    #[must_use]
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArrangementRouteBlockerCode {
    RouteComponentMissing,
    ArrangementExecutorUnavailable,
    SectionExecutorUnavailable,
    LayerExecutorUnavailable,
    ReferenceRouteUnsupported,
    RouteDependencySnapshotInvalid,
    ModelPackUnavailable,
}

impl ArrangementRouteBlockerCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RouteComponentMissing => "ROUTE_COMPONENT_MISSING",
            Self::ArrangementExecutorUnavailable => "ARRANGEMENT_EXECUTOR_UNAVAILABLE",
            Self::SectionExecutorUnavailable => "SECTION_EXECUTOR_UNAVAILABLE",
            Self::LayerExecutorUnavailable => "LAYER_EXECUTOR_UNAVAILABLE",
            Self::ReferenceRouteUnsupported => "REFERENCE_ROUTE_UNSUPPORTED",
            Self::RouteDependencySnapshotInvalid => "ROUTE_DEPENDENCY_SNAPSHOT_INVALID",
            Self::ModelPackUnavailable => "ROUTE_MODELPACK_UNAVAILABLE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementRouteBlockerV1 {
    pub code: ArrangementRouteBlockerCode,
    pub guidance: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArrangementRouteLimitationCode {
    CandidateOnly,
    SingleMixRoleObservabilityUnavailable,
    ReferenceScopeNoneOnly,
    GuardedArrangementNotVerified,
    ModelVariantEvidenceUnverified,
}

impl ArrangementRouteLimitationCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CandidateOnly => "CANDIDATE_ONLY",
            Self::SingleMixRoleObservabilityUnavailable => {
                "SINGLE_MIX_ROLE_OBSERVABILITY_UNAVAILABLE"
            }
            Self::ReferenceScopeNoneOnly => "REFERENCE_SCOPE_NONE_ONLY",
            Self::GuardedArrangementNotVerified => "GUARDED_ARRANGEMENT_NOT_VERIFIED",
            Self::ModelVariantEvidenceUnverified => "MODEL_VARIANT_EVIDENCE_UNVERIFIED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementRouteLimitationV1 {
    pub code: ArrangementRouteLimitationCode,
    pub guidance: String,
}

/// A verified, current ModelPack dependency closure.  Infrastructure constructs it only after
/// inspecting the live ModelPack; it contains no paths, commands, credentials, or provider data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementRouteDependencySnapshotV1 {
    schema_version: String,
    music_pack_id: String,
    music_pack_version: String,
    runtime_fingerprint_sha256: String,
    component_evidence: Vec<ArrangementRouteComponentEvidenceV1>,
}

impl ArrangementRouteDependencySnapshotV1 {
    pub fn new(
        music_pack_id: impl Into<String>,
        music_pack_version: impl Into<String>,
        runtime_fingerprint_sha256: impl Into<String>,
        components: impl IntoIterator<Item = ArrangementRouteComponentV1>,
    ) -> Result<Self, String> {
        let verified_components = components.into_iter().collect::<BTreeSet<_>>();
        let snapshot = Self {
            schema_version: "1.0.0".to_owned(),
            music_pack_id: music_pack_id.into(),
            music_pack_version: music_pack_version.into(),
            runtime_fingerprint_sha256: runtime_fingerprint_sha256.into(),
            component_evidence: ArrangementRouteComponentV1::ALL
                .into_iter()
                .map(|component| ArrangementRouteComponentEvidenceV1 {
                    component,
                    state: if verified_components.contains(&component) {
                        ArrangementRouteComponentEvidenceStateV1::Verified
                    } else {
                        ArrangementRouteComponentEvidenceStateV1::Unverified
                    },
                })
                .collect(),
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    /// Constructs a snapshot from explicit, independently verified component facts.  Production
    /// adapters must not use this to translate a directory name, a runtime path, or a successful
    /// historical run into a named model variant.
    pub fn from_component_evidence(
        music_pack_id: impl Into<String>,
        music_pack_version: impl Into<String>,
        runtime_fingerprint_sha256: impl Into<String>,
        component_evidence: impl IntoIterator<Item = ArrangementRouteComponentEvidenceV1>,
    ) -> Result<Self, String> {
        let snapshot = Self {
            schema_version: "1.0.0".to_owned(),
            music_pack_id: music_pack_id.into(),
            music_pack_version: music_pack_version.into(),
            runtime_fingerprint_sha256: runtime_fingerprint_sha256.into(),
            component_evidence: component_evidence.into_iter().collect(),
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != "1.0.0"
            || !safe_identifier(&self.music_pack_id, 64)
            || !safe_identifier(&self.music_pack_version, 64)
            || !is_lower_sha256(&self.runtime_fingerprint_sha256)
            || self.component_evidence.len() != ArrangementRouteComponentV1::ALL.len()
            || self
                .component_evidence
                .windows(2)
                .any(|window| window[0].component >= window[1].component)
            || self
                .component_evidence
                .iter()
                .map(|evidence| evidence.component)
                .ne(ArrangementRouteComponentV1::ALL)
        {
            return Err("route dependency snapshot is not a supported bounded closure".to_owned());
        }
        Ok(())
    }

    #[must_use]
    pub fn music_pack_id(&self) -> &str {
        &self.music_pack_id
    }

    #[must_use]
    pub fn music_pack_version(&self) -> &str {
        &self.music_pack_version
    }

    #[must_use]
    pub fn runtime_fingerprint_sha256(&self) -> &str {
        &self.runtime_fingerprint_sha256
    }

    #[must_use]
    pub fn component_evidence(&self) -> &[ArrangementRouteComponentEvidenceV1] {
        &self.component_evidence
    }

    #[must_use]
    pub fn has_component(&self, component: ArrangementRouteComponentV1) -> bool {
        self.component_state(component) == Some(ArrangementRouteComponentEvidenceStateV1::Verified)
    }

    #[must_use]
    pub fn component_state(
        &self,
        component: ArrangementRouteComponentV1,
    ) -> Option<ArrangementRouteComponentEvidenceStateV1> {
        self.component_evidence
            .binary_search_by_key(&component, |evidence| evidence.component)
            .ok()
            .map(|index| self.component_evidence[index].state)
    }
}

/// A trusted internal projection created from a validated v2 request plus locally resolved
/// controls.  It intentionally has no `Deserialize` implementation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementRouteRequestV1 {
    pub product_mode: ProductMode,
    pub profile_id: StyleProfileId,
    pub quality_policy: QualityPolicy,
    pub render_scope: RenderScope,
    pub render_target: Option<RenderTarget>,
    pub density_profile_id: DensityProfileId,
    pub vocal_performance: VocalPerformance,
    pub advanced_controls: Option<AdvancedControls>,
    pub lm_thinking: bool,
    pub reference_scope: ReferenceScope,
}

impl ArrangementRouteRequestV1 {
    pub fn new(
        product_mode: ProductMode,
        profile_id: StyleProfileId,
        quality_policy: QualityPolicy,
        render_scope: RenderScope,
        density_profile_id: DensityProfileId,
        lm_thinking: bool,
        reference_scope: ReferenceScope,
    ) -> Result<Self, String> {
        let request = Self {
            product_mode,
            profile_id,
            quality_policy,
            render_scope,
            render_target: None,
            density_profile_id,
            vocal_performance: VocalPerformance {
                presence: crate::VocalPresence::Instrumental,
                delivery: None,
                foreground_priority: crate::VocalForegroundPriority::None,
            },
            advanced_controls: None,
            lm_thinking,
            reference_scope,
        };
        request.validate()?;
        Ok(request)
    }

    /// Builds the resolver input exclusively from a validated internal request and its locally
    /// resolved controls.  This is the only constructor used by production admission paths.
    pub fn from_trusted_execution(
        request: &MusicGenerationRequestV2,
        controls: &ResolvedRenderControlsV1,
    ) -> Result<Self, String> {
        let route_request = Self {
            product_mode: request.product_mode,
            profile_id: request.style_profile_id,
            quality_policy: request.quality_policy,
            render_scope: request.render_scope,
            render_target: request.render_target.clone(),
            density_profile_id: request.density_profile_id,
            vocal_performance: request.vocal_performance.clone(),
            advanced_controls: request.advanced_controls.clone(),
            lm_thinking: controls.lm_thinking,
            reference_scope: request.reference_use.scope,
        };
        route_request.validate()?;
        Ok(route_request)
    }

    pub fn validate(&self) -> Result<(), String> {
        match (self.product_mode, self.quality_policy, self.render_scope) {
            (ProductMode::Expert, QualityPolicy::CandidateOnly, RenderScope::FullSong)
            | (ProductMode::Expert, QualityPolicy::CandidateOnly, RenderScope::Section)
            | (ProductMode::Expert, QualityPolicy::CandidateOnly, RenderScope::Layer)
            | (ProductMode::Expert, QualityPolicy::ArrangementGuarded, RenderScope::FullSong)
            | (ProductMode::Simple, QualityPolicy::ArrangementGuarded, RenderScope::FullSong)
            | (ProductMode::Advanced, QualityPolicy::ArrangementGuarded, RenderScope::FullSong) => {
            }
            _ => {
                return Err(
                    "route request does not match the frozen mode/policy/scope matrix".to_owned(),
                );
            }
        }
        Ok(())
    }
}

/// Read-only, serializable assessment.  `ready` is the only status that can be admitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangementRouteAssessmentV1 {
    pub route_id: ArrangementRouteId,
    pub contract_version: String,
    pub resolver_version: String,
    pub status: ArrangementRouteStatus,
    pub profile_id: StyleProfileId,
    pub product_mode: ProductMode,
    pub quality_policy: QualityPolicy,
    pub render_scope: RenderScope,
    pub render_target: Option<RenderTarget>,
    pub density_profile_id: DensityProfileId,
    pub vocal_performance: VocalPerformance,
    pub advanced_controls: Option<AdvancedControls>,
    pub lm_thinking: bool,
    pub reference_scope: ReferenceScope,
    /// The single bounded, versioned source of dependency facts. Every remaining assessment
    /// field is a pure projection of this closure and the request above; no duplicate evidence
    /// vector may be independently persisted or trusted.
    dependency_snapshot: ArrangementRouteDependencySnapshotV1,
    pub required_components: Vec<ArrangementRouteComponentV1>,
    pub optional_components: Vec<ArrangementRouteComponentV1>,
    pub supported_reference_scopes: Vec<ReferenceScope>,
    pub candidate_only: bool,
    pub guarded_verified: bool,
    pub limitations: Vec<ArrangementRouteLimitationV1>,
    pub blockers: Vec<ArrangementRouteBlockerV1>,
    pub dependency_fingerprint_sha256: String,
}

impl ArrangementRouteAssessmentV1 {
    pub fn validate_against_request(
        &self,
        request: &ArrangementRouteRequestV1,
    ) -> Result<(), String> {
        request.validate()?;
        self.dependency_snapshot.validate()?;
        let expected = resolve_arrangement_route_v1(request, &self.dependency_snapshot);
        if self != &expected {
            return Err(
                "persisted route assessment is not the exact request-plus-dependency projection"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// A read-only route-overview adapter may display the evidence from the sole dependency
    /// closure, but cannot receive a second mutable evidence authority.
    #[must_use]
    pub fn component_evidence(&self) -> &[ArrangementRouteComponentEvidenceV1] {
        self.dependency_snapshot.component_evidence()
    }

    /// Exposes the bounded durable dependency identity for exact pre-spawn comparison. The
    /// snapshot remains immutable to callers; only trusted ModelPack inspection creates it.
    #[must_use]
    pub fn dependency_snapshot(&self) -> &ArrangementRouteDependencySnapshotV1 {
        &self.dependency_snapshot
    }

    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.status == ArrangementRouteStatus::Ready
    }
}

/// Pure current-matrix resolver.  A future arranger must add a separately implemented route;
/// it cannot make a blocked route ready by merely adding a component to this snapshot.
#[must_use]
pub fn resolve_arrangement_route_v1(
    request: &ArrangementRouteRequestV1,
    dependencies: &ArrangementRouteDependencySnapshotV1,
) -> ArrangementRouteAssessmentV1 {
    let route_id = arrangement_route_id_for_request_v1(request);
    let mut required_components = Vec::new();
    let mut optional_components = Vec::new();
    let mut limitations = Vec::new();
    let mut blockers = Vec::new();
    let (candidate_only, guarded_verified, supported_reference_scopes) = match route_id {
        ArrangementRouteId::AceSingleMixCandidateV1 => {
            required_components.push(ArrangementRouteComponentV1::AceSingleMixRuntime);
            optional_components.push(ArrangementRouteComponentV1::AceLm17B);
            if request.lm_thinking {
                required_components.push(ArrangementRouteComponentV1::AceLm17B);
            }
            limitations.extend([
                limitation(
                    ArrangementRouteLimitationCode::CandidateOnly,
                    "the current route produces a candidate only; it is not project acceptance",
                ),
                limitation(
                    ArrangementRouteLimitationCode::SingleMixRoleObservabilityUnavailable,
                    "single-mix execution does not provide observable role or stem guarantees",
                ),
                limitation(
                    ArrangementRouteLimitationCode::ReferenceScopeNoneOnly,
                    "the current ACE reference input is global, so only reference_scope=none is admitted",
                ),
                limitation(
                    ArrangementRouteLimitationCode::ModelVariantEvidenceUnverified,
                    "the verified generic ACE runtime does not prove Turbo, Base, LM, stem, section, layer, or support-layer variants",
                ),
            ]);
            (true, false, vec![ReferenceScope::None])
        }
        ArrangementRouteId::PopularMusicArrangerGuardedFullSongV1 => {
            blockers.push(blocker(
                ArrangementRouteBlockerCode::ArrangementExecutorUnavailable,
                "guarded arrangement remains blocked because no observable popular-music arranger execution closure exists",
            ));
            limitations.push(limitation(
                ArrangementRouteLimitationCode::GuardedArrangementNotVerified,
                "no observable popular-music arranger execution closure is currently verified",
            ));
            (false, false, Vec::new())
        }
        ArrangementRouteId::AceSectionCandidateV1 => {
            blockers.push(blocker(
                ArrangementRouteBlockerCode::SectionExecutorUnavailable,
                "section candidate execution is not implemented by the current ACE single-mix route",
            ));
            (true, false, Vec::new())
        }
        ArrangementRouteId::AceLayerCandidateV1 => {
            blockers.push(blocker(
                ArrangementRouteBlockerCode::LayerExecutorUnavailable,
                "layer candidate execution is not implemented by the current ACE single-mix route",
            ));
            (true, false, Vec::new())
        }
    };

    if let Err(_) = dependencies.validate() {
        blockers.push(blocker(
            ArrangementRouteBlockerCode::RouteDependencySnapshotInvalid,
            "the current local ModelPack dependency snapshot is invalid",
        ));
    } else {
        for component in &required_components {
            if !dependencies.has_component(*component) {
                blockers.push(blocker(
                    ArrangementRouteBlockerCode::RouteComponentMissing,
                    format!(
                        "the selected route requires the verified {} component",
                        component.as_str()
                    ),
                ));
            }
        }
    }
    if !supported_reference_scopes.contains(&request.reference_scope) {
        blockers.push(blocker(
            ArrangementRouteBlockerCode::ReferenceRouteUnsupported,
            "the current ACE reference input is global and cannot safely satisfy this requested reference scope",
        ));
    }

    required_components.sort();
    required_components.dedup();
    optional_components.sort();
    optional_components.dedup();
    let dependency_fingerprint_sha256 = canonical_sha256(&RouteDependencyFingerprint {
        route_id,
        request,
        dependencies,
        required_components: &required_components,
    })
    .expect("route dependency fingerprint only serializes bounded local values");

    ArrangementRouteAssessmentV1 {
        route_id,
        contract_version: ARRANGEMENT_ROUTE_CONTRACT_VERSION_V1.to_owned(),
        resolver_version: ARRANGEMENT_ROUTE_RESOLVER_VERSION_V1.to_owned(),
        status: if blockers.is_empty() {
            ArrangementRouteStatus::Ready
        } else {
            ArrangementRouteStatus::Blocked
        },
        profile_id: request.profile_id,
        product_mode: request.product_mode,
        quality_policy: request.quality_policy,
        render_scope: request.render_scope,
        render_target: request.render_target.clone(),
        density_profile_id: request.density_profile_id,
        vocal_performance: request.vocal_performance.clone(),
        advanced_controls: request.advanced_controls.clone(),
        lm_thinking: request.lm_thinking,
        reference_scope: request.reference_scope,
        dependency_snapshot: dependencies.clone(),
        required_components,
        optional_components,
        supported_reference_scopes,
        candidate_only,
        guarded_verified,
        limitations,
        blockers,
        dependency_fingerprint_sha256,
    }
}

/// Returns the finite route identity associated with a validated request projection. Read-only
/// overview code uses this only to label a blocked resolver-I/O entry; it never substitutes for
/// live capability resolution.
#[must_use]
pub fn arrangement_route_id_for_request_v1(
    request: &ArrangementRouteRequestV1,
) -> ArrangementRouteId {
    match (request.quality_policy, request.render_scope) {
        (QualityPolicy::CandidateOnly, RenderScope::FullSong) => {
            ArrangementRouteId::AceSingleMixCandidateV1
        }
        (QualityPolicy::CandidateOnly, RenderScope::Section) => {
            ArrangementRouteId::AceSectionCandidateV1
        }
        (QualityPolicy::CandidateOnly, RenderScope::Layer) => {
            ArrangementRouteId::AceLayerCandidateV1
        }
        (QualityPolicy::ArrangementGuarded, RenderScope::FullSong) => {
            ArrangementRouteId::PopularMusicArrangerGuardedFullSongV1
        }
        // `ArrangementRouteRequestV1::validate` excludes these combinations.  This arm keeps
        // malformed persisted data fail-closed on a guarded, unimplemented identity.
        _ => ArrangementRouteId::PopularMusicArrangerGuardedFullSongV1,
    }
}

fn blocker(
    code: ArrangementRouteBlockerCode,
    guidance: impl Into<String>,
) -> ArrangementRouteBlockerV1 {
    ArrangementRouteBlockerV1 {
        code,
        guidance: guidance.into(),
    }
}

fn limitation(
    code: ArrangementRouteLimitationCode,
    guidance: impl Into<String>,
) -> ArrangementRouteLimitationV1 {
    ArrangementRouteLimitationV1 {
        code,
        guidance: guidance.into(),
    }
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct RouteDependencyFingerprint<'a> {
    route_id: ArrangementRouteId,
    request: &'a ArrangementRouteRequestV1,
    dependencies: &'a ArrangementRouteDependencySnapshotV1,
    required_components: &'a [ArrangementRouteComponentV1],
}

fn safe_identifier(value: &str, maximum_length: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum_length
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}
