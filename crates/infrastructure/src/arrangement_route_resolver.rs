//! Live ModelPack-backed route evidence adapter.
//!
//! The ModelPack runtime binding proves a generic executable ACE single-mix closure, not a
//! named Turbo/Base/LM/stem/support variant.  This adapter keeps that distinction explicit and
//! constructs no component claim from a file name, directory name, engine label, or historical
//! successful run.

use std::sync::Arc;

use serde::Serialize;
use timbre_application::{
    ArrangementRouteAssessmentV1, ArrangementRouteComponentEvidenceStateV1,
    ArrangementRouteComponentEvidenceV1, ArrangementRouteComponentV1,
    ArrangementRouteDependencySnapshotV1, ArrangementRouteRequestV1, ArrangementRouteResolverPort,
    MUSIC_MODEL_PACK_ID, ModelRuntimeError, resolve_arrangement_route_v1,
};

use crate::model_runtime::{ModelRuntimeResolutionSource, ModelRuntimeResolver};

/// Re-inspects the shared local ModelPack on each route resolution.  It intentionally has no
/// cached readiness bit or path projection.
#[derive(Clone)]
pub struct ModelPackArrangementRouteResolver {
    runtime: Arc<dyn ModelRuntimeResolver>,
}

impl std::fmt::Debug for ModelPackArrangementRouteResolver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ModelPackArrangementRouteResolver")
            .finish_non_exhaustive()
    }
}

impl ModelPackArrangementRouteResolver {
    #[must_use]
    pub fn new(runtime: Arc<dyn ModelRuntimeResolver>) -> Self {
        Self { runtime }
    }
}

impl ArrangementRouteResolverPort for ModelPackArrangementRouteResolver {
    fn resolve_current(
        &self,
        request: &ArrangementRouteRequestV1,
    ) -> Result<ArrangementRouteAssessmentV1, ModelRuntimeError> {
        let resolution = self.runtime.resolve_music()?;
        let is_verified_external_music_pack = resolution.source
            == ModelRuntimeResolutionSource::ExternalModelPack
            && resolution.pack_id == MUSIC_MODEL_PACK_ID
            && resolution
                .verified_pack_manifest_sha256
                .as_deref()
                .is_some_and(is_lower_sha256);
        let fingerprint = resolution
            .verified_pack_manifest_sha256
            .clone()
            .filter(|value| is_lower_sha256(value))
            .unwrap_or_else(|| {
                // Source-development fallback is never eligible to make a portable component
                // verified. This bounded fingerprint merely preserves a deterministic blocked
                // dependency snapshot without leaking a local path.
                timbre_application::canonical_sha256(&BlockedRuntimeIdentity {
                    pack_id: &resolution.pack_id,
                    version: &resolution.version,
                    source: match resolution.source {
                        ModelRuntimeResolutionSource::ExternalModelPack => {
                            "external_without_verified_manifest"
                        }
                        ModelRuntimeResolutionSource::SourceDevelopmentLegacy => {
                            "source_development_legacy"
                        }
                    },
                })
                .expect("bounded blocked runtime facts are canonicalizable")
            });
        let evidence = ArrangementRouteComponentV1::ALL_FOR_EVIDENCE.map(|component| {
            ArrangementRouteComponentEvidenceV1 {
                component,
                state: if is_verified_external_music_pack
                    && component == ArrangementRouteComponentV1::AceSingleMixRuntime
                {
                    ArrangementRouteComponentEvidenceStateV1::Verified
                } else {
                    ArrangementRouteComponentEvidenceStateV1::Unverified
                },
            }
        });
        let dependencies = ArrangementRouteDependencySnapshotV1::from_component_evidence(
            resolution.pack_id,
            resolution.version,
            fingerprint,
            evidence,
        )
        // The ModelRuntime resolution already validates identity/version; this only protects the
        // application contract against an accidental future adapter regression.
        .map_err(|_| {
            ModelRuntimeError::new(
                timbre_application::ModelRuntimeErrorCode::ModelPackInvalid,
                MUSIC_MODEL_PACK_ID,
                timbre_application::ModelRuntimeCapability::Music,
                "verified ModelPack facts cannot form the route dependency closure",
            )
        })?;
        Ok(resolve_arrangement_route_v1(request, &dependencies))
    }
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct BlockedRuntimeIdentity<'a> {
    pack_id: &'a str,
    version: &'a str,
    source: &'static str,
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, sync::Arc};

    use timbre_application::{
        ArrangementRouteComponentEvidenceStateV1, ArrangementRouteComponentV1,
        ArrangementRouteRequestV1, DensityProfileId, ModelRuntimeCapability, ModelRuntimeError,
        ModelRuntimeMode, ProductMode, QualityPolicy, ReferenceScope, RenderScope, StyleProfileId,
    };

    use super::{ModelPackArrangementRouteResolver, ModelRuntimeResolutionSource};
    use crate::model_runtime::{ModelRuntimeResolution, ModelRuntimeResolver};

    #[derive(Clone)]
    struct StaticRuntime {
        resolution: ModelRuntimeResolution,
    }

    impl ModelRuntimeResolver for StaticRuntime {
        fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
            Ok(self.resolution.clone())
        }

        fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
            Ok(self.resolution.clone())
        }
    }

    fn request() -> ArrangementRouteRequestV1 {
        ArrangementRouteRequestV1::new(
            ProductMode::Expert,
            StyleProfileId::MainstreamPopBalancedV1,
            QualityPolicy::CandidateOnly,
            RenderScope::FullSong,
            DensityProfileId::BalancedV1,
            false,
            ReferenceScope::None,
        )
        .expect("candidate request")
    }

    fn resolution(
        source: ModelRuntimeResolutionSource,
        manifest: Option<&str>,
    ) -> ModelRuntimeResolution {
        ModelRuntimeResolution {
            pack_id: "acestep-1.5-music".to_owned(),
            version: "1.0.0".to_owned(),
            engine: "acestep-1.5".to_owned(),
            model_variant: None,
            verified_pack_manifest_sha256: manifest.map(str::to_owned),
            capability: ModelRuntimeCapability::Music,
            mode: ModelRuntimeMode::Portable,
            source,
            // The test paths intentionally contain suggestive variant strings. The resolver must
            // not inspect or derive capability semantics from any of them.
            python_executable: PathBuf::from("C:/fixture/turbo-base-1.7b/python.exe"),
            worker_entrypoint: PathBuf::from("C:/fixture/stem-support/worker.py"),
            source_root: Some(PathBuf::from("C:/fixture/lm/source")),
            model_root: PathBuf::from("C:/fixture/turbo-base-1.7b/models"),
        }
    }

    #[test]
    fn verified_generic_pack_runtime_does_not_infer_variant_from_paths() {
        let runtime = Arc::new(StaticRuntime {
            resolution: resolution(
                ModelRuntimeResolutionSource::ExternalModelPack,
                Some(&"a".repeat(64)),
            ),
        });
        let resolver = ModelPackArrangementRouteResolver::new(runtime);
        let assessment = timbre_application::ArrangementRouteResolverPort::resolve_current(
            &resolver,
            &request(),
        )
        .expect("generic verified runtime");
        assert!(assessment.is_ready());
        assert_eq!(assessment.dependency_fingerprint_sha256.len(), 64);
        assert_eq!(
            assessment
                .component_evidence()
                .iter()
                .find(|fact| fact.component == ArrangementRouteComponentV1::AceSingleMixRuntime)
                .expect("generic runtime fact")
                .state,
            ArrangementRouteComponentEvidenceStateV1::Verified
        );
        for component in [
            ArrangementRouteComponentV1::AceTurbo,
            ArrangementRouteComponentV1::AceLm17B,
            ArrangementRouteComponentV1::AceBase,
            ArrangementRouteComponentV1::StemSeparation,
            ArrangementRouteComponentV1::SupportLayerV1,
        ] {
            assert_eq!(
                assessment
                    .component_evidence()
                    .iter()
                    .find(|fact| fact.component == component)
                    .expect("unverified variant fact")
                    .state,
                ArrangementRouteComponentEvidenceStateV1::Unverified
            );
        }

        // The only verified component came from externally verified generic closure evidence;
        // neither the path text nor source root makes a variant or isolation component available.
        let snapshot = super::ModelPackArrangementRouteResolver::new(Arc::new(StaticRuntime {
            resolution: resolution(
                ModelRuntimeResolutionSource::ExternalModelPack,
                Some(&"a".repeat(64)),
            ),
        }));
        let repeat = timbre_application::ArrangementRouteResolverPort::resolve_current(
            &snapshot,
            &request(),
        )
        .expect("repeat");
        assert!(
            repeat
                .limitations
                .iter()
                .any(|value| value.code.as_str() == "MODEL_VARIANT_EVIDENCE_UNVERIFIED")
        );
    }

    #[test]
    fn source_development_legacy_cannot_make_portable_route_ready() {
        let resolver = ModelPackArrangementRouteResolver::new(Arc::new(StaticRuntime {
            resolution: resolution(ModelRuntimeResolutionSource::SourceDevelopmentLegacy, None),
        }));
        let assessment = timbre_application::ArrangementRouteResolverPort::resolve_current(
            &resolver,
            &request(),
        )
        .expect("blocked source-development snapshot");
        assert!(!assessment.is_ready());
        assert!(
            assessment
                .blockers
                .iter()
                .any(|blocker| blocker.code.as_str() == "ROUTE_COMPONENT_MISSING")
        );
    }
}
