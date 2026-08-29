//! Read-only, truthful projection of the current music route matrix.
//!
//! This is intentionally separate from the coarse ModelPack runtime overview. A verified generic
//! music runtime may be visible here as an internal substrate while every legal public Expert
//! request remains blocked by an independently unverified LM component.

use std::sync::Arc;

use serde::Serialize;

use crate::{
    ARRANGEMENT_ROUTE_CONTRACT_VERSION_V1, ARRANGEMENT_ROUTE_RESOLVER_VERSION_V1, AdvancedControls,
    ArrangementRouteAssessmentV1, ArrangementRouteBlockerCode, ArrangementRouteBlockerV1,
    ArrangementRouteComponentEvidenceV1, ArrangementRouteComponentV1, ArrangementRouteId,
    ArrangementRouteLimitationV1, ArrangementRouteRequestV1, ArrangementRouteResolverPort,
    ArrangementRouteStatus, DensityProfileId, ProductMode, QualityPolicy, ReferenceScope,
    RenderScope, RenderTarget, StyleProfileId, VocalPerformance,
    arrangement_route_id_for_request_v1,
};

pub const MUSIC_ROUTE_OVERVIEW_SCHEMA_VERSION_V1: &str = "1.0.0";

/// A read-only local route overview provider. It does not accept an external request, ready bit,
/// component list, path, worker identity, or dependency fingerprint.
pub trait MusicRouteOverviewPort: Send + Sync {
    fn get_music_route_overview(&self) -> MusicRouteOverviewV1;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicRouteOverviewVisibilityV1 {
    /// A pure/internal future branch used to show that generic ACE runtime closure is narrower
    /// than public callable readiness.
    InternalOnly,
    /// A current legal public request projection.
    Public,
}

/// A small, safe projection of one concrete route request. It carries no local paths, commands,
/// credentials, provider response, or media content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicRouteOverviewEntryV1 {
    pub visibility: MusicRouteOverviewVisibilityV1,
    pub route_id: ArrangementRouteId,
    pub contract_version: String,
    pub resolver_version: String,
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
    pub status: ArrangementRouteStatus,
    pub required_components: Vec<ArrangementRouteComponentV1>,
    pub optional_components: Vec<ArrangementRouteComponentV1>,
    pub supported_reference_scopes: Vec<ReferenceScope>,
    pub candidate_only: bool,
    pub guarded_verified: bool,
    pub component_evidence: Vec<ArrangementRouteComponentEvidenceV1>,
    pub blockers: Vec<ArrangementRouteBlockerV1>,
    pub limitations: Vec<ArrangementRouteLimitationV1>,
    pub dependency_fingerprint_sha256: Option<String>,
}

impl MusicRouteOverviewEntryV1 {
    fn from_assessment(
        visibility: MusicRouteOverviewVisibilityV1,
        assessment: ArrangementRouteAssessmentV1,
    ) -> Self {
        let component_evidence = assessment.component_evidence().to_vec();
        Self {
            visibility,
            route_id: assessment.route_id,
            contract_version: assessment.contract_version,
            resolver_version: assessment.resolver_version,
            profile_id: assessment.profile_id,
            product_mode: assessment.product_mode,
            quality_policy: assessment.quality_policy,
            render_scope: assessment.render_scope,
            render_target: assessment.render_target,
            density_profile_id: assessment.density_profile_id,
            vocal_performance: assessment.vocal_performance,
            advanced_controls: assessment.advanced_controls,
            lm_thinking: assessment.lm_thinking,
            reference_scope: assessment.reference_scope,
            status: assessment.status,
            required_components: assessment.required_components,
            optional_components: assessment.optional_components,
            supported_reference_scopes: assessment.supported_reference_scopes,
            candidate_only: assessment.candidate_only,
            guarded_verified: assessment.guarded_verified,
            component_evidence,
            blockers: assessment.blockers,
            limitations: assessment.limitations,
            dependency_fingerprint_sha256: Some(assessment.dependency_fingerprint_sha256),
        }
    }

    fn unavailable(
        visibility: MusicRouteOverviewVisibilityV1,
        request: ArrangementRouteRequestV1,
    ) -> Self {
        let route_id = arrangement_route_id_for_request_v1(&request);
        Self {
            visibility,
            route_id,
            contract_version: ARRANGEMENT_ROUTE_CONTRACT_VERSION_V1.to_owned(),
            resolver_version: ARRANGEMENT_ROUTE_RESOLVER_VERSION_V1.to_owned(),
            profile_id: request.profile_id,
            product_mode: request.product_mode,
            quality_policy: request.quality_policy,
            render_scope: request.render_scope,
            render_target: request.render_target,
            density_profile_id: request.density_profile_id,
            vocal_performance: request.vocal_performance,
            advanced_controls: request.advanced_controls,
            lm_thinking: request.lm_thinking,
            reference_scope: request.reference_scope,
            status: ArrangementRouteStatus::Blocked,
            required_components: Vec::new(),
            optional_components: Vec::new(),
            supported_reference_scopes: Vec::new(),
            candidate_only: matches!(
                route_id,
                ArrangementRouteId::AceSingleMixCandidateV1
                    | ArrangementRouteId::AceSectionCandidateV1
                    | ArrangementRouteId::AceLayerCandidateV1
            ),
            guarded_verified: false,
            component_evidence: Vec::new(),
            blockers: vec![ArrangementRouteBlockerV1 {
                code: ArrangementRouteBlockerCode::ModelPackUnavailable,
                guidance: "the current local ModelPack route evidence is unavailable".to_owned(),
            }],
            limitations: Vec::new(),
            dependency_fingerprint_sha256: None,
        }
    }
}

/// The current route matrix. `generic_ace_single_mix_substrate` intentionally cannot be read as
/// a public ready route: only `public_expert_candidate_profiles` describes present public Expert
/// request projections, and they are currently blocked by unverified LM evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicRouteOverviewV1 {
    pub schema_version: String,
    pub generic_ace_single_mix_substrate: MusicRouteOverviewEntryV1,
    pub public_expert_candidate_profiles: Vec<MusicRouteOverviewEntryV1>,
    pub guarded_full_song_routes: Vec<MusicRouteOverviewEntryV1>,
    pub section_candidate_route: MusicRouteOverviewEntryV1,
    pub layer_candidate_route: MusicRouteOverviewEntryV1,
}

/// Uses the same live resolver as execution admission. Every entry is resolved independently so
/// one ModelPack I/O failure turns only that entry fail-closed rather than falsely reusing a
/// cached ready fact for another route.
#[derive(Clone)]
pub struct MusicRouteOverviewService {
    resolver: Arc<dyn ArrangementRouteResolverPort>,
}

impl std::fmt::Debug for MusicRouteOverviewService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MusicRouteOverviewService")
            .finish_non_exhaustive()
    }
}

impl MusicRouteOverviewService {
    #[must_use]
    pub fn new(resolver: Arc<dyn ArrangementRouteResolverPort>) -> Self {
        Self { resolver }
    }

    fn resolve(
        &self,
        visibility: MusicRouteOverviewVisibilityV1,
        request: ArrangementRouteRequestV1,
    ) -> MusicRouteOverviewEntryV1 {
        match self.resolver.resolve_current(&request) {
            Ok(assessment) if assessment.validate_against_request(&request).is_ok() => {
                MusicRouteOverviewEntryV1::from_assessment(visibility, assessment)
            }
            Ok(_) | Err(_) => MusicRouteOverviewEntryV1::unavailable(visibility, request),
        }
    }
}

impl MusicRouteOverviewPort for MusicRouteOverviewService {
    fn get_music_route_overview(&self) -> MusicRouteOverviewV1 {
        let generic = route_request(
            ProductMode::Expert,
            StyleProfileId::MainstreamPopBalancedV1,
            QualityPolicy::CandidateOnly,
            RenderScope::FullSong,
            false,
        );
        let public_expert_candidate_profiles = StyleProfileId::ALL
            .into_iter()
            .map(|profile_id| {
                self.resolve(
                    MusicRouteOverviewVisibilityV1::Public,
                    route_request(
                        ProductMode::Expert,
                        profile_id,
                        QualityPolicy::CandidateOnly,
                        RenderScope::FullSong,
                        true,
                    ),
                )
            })
            .collect();
        let guarded_full_song_routes = [
            ProductMode::Simple,
            ProductMode::Advanced,
            ProductMode::Expert,
        ]
        .into_iter()
        .map(|product_mode| {
            self.resolve(
                MusicRouteOverviewVisibilityV1::Public,
                route_request(
                    product_mode,
                    StyleProfileId::RockBalancedV1,
                    QualityPolicy::ArrangementGuarded,
                    RenderScope::FullSong,
                    true,
                ),
            )
        })
        .collect();
        MusicRouteOverviewV1 {
            schema_version: MUSIC_ROUTE_OVERVIEW_SCHEMA_VERSION_V1.to_owned(),
            generic_ace_single_mix_substrate: self
                .resolve(MusicRouteOverviewVisibilityV1::InternalOnly, generic),
            public_expert_candidate_profiles,
            guarded_full_song_routes,
            section_candidate_route: self.resolve(
                MusicRouteOverviewVisibilityV1::Public,
                route_request(
                    ProductMode::Expert,
                    StyleProfileId::RockBalancedV1,
                    QualityPolicy::CandidateOnly,
                    RenderScope::Section,
                    true,
                ),
            ),
            layer_candidate_route: self.resolve(
                MusicRouteOverviewVisibilityV1::Public,
                route_request(
                    ProductMode::Expert,
                    StyleProfileId::RockBalancedV1,
                    QualityPolicy::CandidateOnly,
                    RenderScope::Layer,
                    true,
                ),
            ),
        }
    }
}

/// Conservative fallback used only by adapters constructed without the music composition. It
/// still returns a complete all-blocked matrix and cannot advertise an unverified public route.
#[derive(Debug, Default)]
pub struct UnavailableMusicRouteOverview;

impl MusicRouteOverviewPort for UnavailableMusicRouteOverview {
    fn get_music_route_overview(&self) -> MusicRouteOverviewV1 {
        let generic = route_request(
            ProductMode::Expert,
            StyleProfileId::MainstreamPopBalancedV1,
            QualityPolicy::CandidateOnly,
            RenderScope::FullSong,
            false,
        );
        let unavailable =
            |visibility, request| MusicRouteOverviewEntryV1::unavailable(visibility, request);
        MusicRouteOverviewV1 {
            schema_version: MUSIC_ROUTE_OVERVIEW_SCHEMA_VERSION_V1.to_owned(),
            generic_ace_single_mix_substrate: unavailable(
                MusicRouteOverviewVisibilityV1::InternalOnly,
                generic,
            ),
            public_expert_candidate_profiles: StyleProfileId::ALL
                .into_iter()
                .map(|profile_id| {
                    unavailable(
                        MusicRouteOverviewVisibilityV1::Public,
                        route_request(
                            ProductMode::Expert,
                            profile_id,
                            QualityPolicy::CandidateOnly,
                            RenderScope::FullSong,
                            true,
                        ),
                    )
                })
                .collect(),
            guarded_full_song_routes: [
                ProductMode::Simple,
                ProductMode::Advanced,
                ProductMode::Expert,
            ]
            .into_iter()
            .map(|product_mode| {
                unavailable(
                    MusicRouteOverviewVisibilityV1::Public,
                    route_request(
                        product_mode,
                        StyleProfileId::RockBalancedV1,
                        QualityPolicy::ArrangementGuarded,
                        RenderScope::FullSong,
                        true,
                    ),
                )
            })
            .collect(),
            section_candidate_route: unavailable(
                MusicRouteOverviewVisibilityV1::Public,
                route_request(
                    ProductMode::Expert,
                    StyleProfileId::RockBalancedV1,
                    QualityPolicy::CandidateOnly,
                    RenderScope::Section,
                    true,
                ),
            ),
            layer_candidate_route: unavailable(
                MusicRouteOverviewVisibilityV1::Public,
                route_request(
                    ProductMode::Expert,
                    StyleProfileId::RockBalancedV1,
                    QualityPolicy::CandidateOnly,
                    RenderScope::Layer,
                    true,
                ),
            ),
        }
    }
}

fn route_request(
    product_mode: ProductMode,
    profile_id: StyleProfileId,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    lm_thinking: bool,
) -> ArrangementRouteRequestV1 {
    ArrangementRouteRequestV1::new(
        product_mode,
        profile_id,
        quality_policy,
        render_scope,
        DensityProfileId::BalancedV1,
        lm_thinking,
        ReferenceScope::None,
    )
    .expect("the fixed route overview matrix uses only frozen legal route requests")
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{
        ArrangementRouteComponentV1, ArrangementRouteDependencySnapshotV1,
        ArrangementRouteResolverPort, ModelRuntimeError, resolve_arrangement_route_v1,
    };

    use super::{MusicRouteOverviewPort, MusicRouteOverviewService};

    struct TestResolver;

    impl ArrangementRouteResolverPort for TestResolver {
        fn resolve_current(
            &self,
            request: &crate::ArrangementRouteRequestV1,
        ) -> Result<crate::ArrangementRouteAssessmentV1, ModelRuntimeError> {
            let dependencies = ArrangementRouteDependencySnapshotV1::new(
                "test-arrangement-pack",
                "1.0.0",
                "a".repeat(64),
                [ArrangementRouteComponentV1::AceSingleMixRuntime],
            )
            .expect("generic test dependency");
            Ok(resolve_arrangement_route_v1(request, &dependencies))
        }
    }

    struct MalformedResolver;

    impl ArrangementRouteResolverPort for MalformedResolver {
        fn resolve_current(
            &self,
            request: &crate::ArrangementRouteRequestV1,
        ) -> Result<crate::ArrangementRouteAssessmentV1, ModelRuntimeError> {
            let dependencies = ArrangementRouteDependencySnapshotV1::new(
                "test-arrangement-pack",
                "1.0.0",
                "a".repeat(64),
                [
                    ArrangementRouteComponentV1::AceSingleMixRuntime,
                    ArrangementRouteComponentV1::AceLm17B,
                ],
            )
            .expect("test dependency closure");
            let mut assessment = resolve_arrangement_route_v1(request, &dependencies);
            assessment.dependency_fingerprint_sha256 = "f".repeat(64);
            Ok(assessment)
        }
    }

    #[test]
    fn generic_substrate_is_distinct_from_all_public_expert_defaults() {
        let overview =
            MusicRouteOverviewService::new(Arc::new(TestResolver)).get_music_route_overview();
        assert!(overview.generic_ace_single_mix_substrate.status.is_ready());
        assert_eq!(overview.public_expert_candidate_profiles.len(), 7);
        assert!(
            overview
                .public_expert_candidate_profiles
                .iter()
                .all(|entry| !entry.status.is_ready() && entry.lm_thinking)
        );
        assert!(
            overview
                .public_expert_candidate_profiles
                .iter()
                .all(|entry| entry
                    .blockers
                    .iter()
                    .any(|blocker| blocker.code.as_str() == "ROUTE_COMPONENT_MISSING"))
        );
    }

    #[test]
    fn malformed_resolver_assessment_falls_back_to_the_existing_unavailable_matrix() {
        let overview =
            MusicRouteOverviewService::new(Arc::new(MalformedResolver)).get_music_route_overview();
        let generic = &overview.generic_ace_single_mix_substrate;
        assert!(!generic.status.is_ready());
        assert!(generic.component_evidence.is_empty());
        assert!(
            generic
                .blockers
                .iter()
                .any(|blocker| blocker.code.as_str() == "ROUTE_MODELPACK_UNAVAILABLE")
        );
        assert!(
            overview
                .public_expert_candidate_profiles
                .iter()
                .all(|entry| !entry.status.is_ready())
        );
    }
}
