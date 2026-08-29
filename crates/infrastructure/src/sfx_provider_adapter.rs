//! Stable Audio 3 Small-SFX provider planning adapter.
//!
//! Planning is deliberately read-only: every call re-resolves the external ModelPack, projects
//! only path-free verified identities, and deterministically compiles provider plans. Model launch,
//! job persistence, audio output, network access, and qualification authority remain elsewhere.

use std::{collections::HashSet, fmt, sync::Arc};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use timbre_application::{
    ModelRuntimeCapability, SFX_NATIVE_DURATION_POLICY_VERSION, SFX_NATIVE_PROMPT_COMPILER_VERSION,
    SFX_NATIVE_PROMPT_SCHEMA_VERSION, SFX_PRODUCTION_MAX_CANDIDATES, SFX_PRODUCTION_MIN_CANDIDATES,
    SfxCapabilityTranslationKind, SfxCapabilityTranslationStatus, SfxCapabilityTranslationV1,
    SfxCategory, SfxIntentLocale, SfxLayerRole, SfxMusicPolicy, SfxNativeCaptionProfileV1,
    SfxNativeDurationClassV1, SfxNativeDurationPolicyV1, SfxNativePromptCandidateV1,
    SfxProductionCategoryReadinessV1, SfxProductionIntentV1, SfxProductionProviderAvailabilityV1,
    SfxProductionRouteOverviewV1, SfxPromptNegativePlanV1, SfxPromptNegativeStatus,
    SfxPromptPlanV1, SfxPromptRuntimeBindingV1, SfxPromptSegmentsV1, SfxPromptStrategy,
    SfxProviderArtifactIdentityV1, SfxProviderBatchDraftV1, SfxProviderCandidateDraftV1,
    SfxProviderCapabilityV1, SfxProviderCategoryRouteStatus, SfxProviderCategoryRouteV1,
    SfxProviderDeterministicSeedCapability, SfxProviderDurationControl, SfxProviderLocality,
    SfxProviderNegativePromptCapability, SfxProviderPlanningFailure, SfxProviderPlanningPort,
    SfxProviderPromptCapabilitiesV1, SfxProviderRuntimeIdentityV1, SfxProviderRuntimeSettingsV1,
    SfxSpeechPolicy, SfxUseCase, canonical_sha256,
};

use crate::model_runtime::{
    ModelRuntimeResolution, ModelRuntimeResolutionSource, ModelRuntimeResolver,
};

const PROFILE_JSON: &str =
    include_str!("../../../schemas/sfx/profiles/stable-audio-3-small-sfx-planning-profile.v1.json");
const PROFILE_SCHEMA_VERSION: &str = "1.0.0";
const PROVIDER_ID: &str = "sfx.candidate.stable_audio_3_small_sfx";
const PACK_ID: &str = "stable-audio-3-small-sfx";
const MODEL_REVISION: &str = "ae12755283df9d62ca39a9b050a39a0b607b8c20";
const MODEL_ARTIFACT_SHA256: &str =
    "ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515";
const RUNTIME_REVISION: &str = "9ae61a0ae72fb22c80caf00378c61882fff25921";
const PROMPT_ADAPTER_ID: &str = "stable-audio-3-small-sfx-px097-v1";
const MAX_SEED: u32 = 2_147_483_647;
const MAX_SEED_COLLISION_ATTEMPTS: u8 = 32;

/// Production planning adapter for the first replaceable local SFX provider.
pub struct StableAudio3SfxPlanningAdapter {
    resolver: Arc<dyn ModelRuntimeResolver>,
    profile: StableAudio3PlanningProfileV1,
    profile_sha256: String,
}

/// Selects the provider planning implementation from the same verified ModelPack engine binding
/// used later by the generation engine. Public callers keep one provider-neutral port while an
/// installed but not yet qualified provider remains fail-closed.
pub struct VerifiedSfxProviderPlanningAdapter {
    resolver: Arc<dyn ModelRuntimeResolver>,
    stable_audio_3: StableAudio3SfxPlanningAdapter,
}

impl fmt::Debug for VerifiedSfxProviderPlanningAdapter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedSfxProviderPlanningAdapter")
            .finish_non_exhaustive()
    }
}

impl VerifiedSfxProviderPlanningAdapter {
    /// Builds the provider selector without resolving or launching a model.
    ///
    /// # Errors
    ///
    /// Returns a stable failure only when a checked-in provider profile is invalid.
    pub fn new(
        resolver: Arc<dyn ModelRuntimeResolver>,
    ) -> Result<Self, SfxProviderPlanningFailure> {
        let stable_audio_3 = StableAudio3SfxPlanningAdapter::new(resolver.clone())?;
        Ok(Self {
            resolver,
            stable_audio_3,
        })
    }

    fn unapproved_overview() -> SfxProductionRouteOverviewV1 {
        SfxProductionRouteOverviewV1 {
            schema_version: PROFILE_SCHEMA_VERSION.to_owned(),
            availability: SfxProductionProviderAvailabilityV1::AvailableUnapproved,
            blocker_code: Some("SFX_PROVIDER_MANIFEST_UNAPPROVED".to_owned()),
            categories: [
                SfxCategory::Ui,
                SfxCategory::Action,
                SfxCategory::Skill,
                SfxCategory::Weapon,
                SfxCategory::Impact,
                SfxCategory::Foley,
                SfxCategory::Ambience,
            ]
            .into_iter()
            .map(|category| SfxProductionCategoryReadinessV1 {
                category,
                status: SfxProviderCategoryRouteStatus::DiagnosticOnly,
                qualification_report_id: None,
                qualification_report_sha256: None,
                qualification_granted: false,
            })
            .collect(),
            human_review_required: true,
            qualification_granted: false,
        }
    }

    fn unavailable_overview() -> SfxProductionRouteOverviewV1 {
        let mut overview = Self::unapproved_overview();
        overview.availability = SfxProductionProviderAvailabilityV1::Unavailable;
        overview.blocker_code = Some("SFX_PROVIDER_UNAVAILABLE".to_owned());
        overview
    }
}

impl SfxProviderPlanningPort for VerifiedSfxProviderPlanningAdapter {
    fn route_overview(&self) -> Result<SfxProductionRouteOverviewV1, SfxProviderPlanningFailure> {
        match self.resolver.resolve_sound_effects() {
            Ok(resolution)
                if resolution.engine == "stable-audio-3"
                    && resolution.model_variant.as_deref() == Some("small-sfx") =>
            {
                self.stable_audio_3.route_overview()
            }
            Ok(resolution)
                if resolution.engine == "moss-soundeffect-v2"
                    || (resolution.engine == "stable-audio-3"
                        && resolution.model_variant.as_deref() == Some("medium")) =>
            {
                Ok(Self::unapproved_overview())
            }
            Ok(_) | Err(_) => Ok(Self::unavailable_overview()),
        }
    }

    fn plan_candidates(
        &self,
        intent: &SfxProductionIntentV1,
        candidate_count: u8,
    ) -> Result<SfxProviderBatchDraftV1, SfxProviderPlanningFailure> {
        let resolution = self.resolver.resolve_sound_effects().map_err(|error| {
            SfxProviderPlanningFailure::new(
                "SFX_PROVIDER_UNAVAILABLE",
                format!(
                    "verified local SoundEffects ModelPack is unavailable ({})",
                    error.stable_code()
                ),
            )
        })?;
        match resolution.engine.as_str() {
            "stable-audio-3" if resolution.model_variant.as_deref() == Some("small-sfx") => {
                self.stable_audio_3.plan_candidates(intent, candidate_count)
            }
            "stable-audio-3" if resolution.model_variant.as_deref() == Some("medium") => {
                Err(SfxProviderPlanningFailure::new(
                    "SFX_PROVIDER_MANIFEST_UNAPPROVED",
                    "Stable Audio 3 Medium is installed for bounded qualification only and has no approved production profile",
                ))
            }
            "moss-soundeffect-v2" => Err(SfxProviderPlanningFailure::new(
                "SFX_PROVIDER_MANIFEST_UNAPPROVED",
                "MOSS-SoundEffect v2 is installed for bounded qualification only and has no approved production profile",
            )),
            _ => Err(SfxProviderPlanningFailure::new(
                "SFX_PROVIDER_UNAVAILABLE",
                "verified SFX ModelPack selected an unsupported provider engine",
            )),
        }
    }
}

impl fmt::Debug for StableAudio3SfxPlanningAdapter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StableAudio3SfxPlanningAdapter")
            .field("profile_id", &self.profile.profile_id)
            .field("profile_sha256", &self.profile_sha256)
            .finish_non_exhaustive()
    }
}

impl StableAudio3SfxPlanningAdapter {
    /// Builds the production adapter from the compile-time frozen, strict provider profile.
    ///
    /// # Errors
    ///
    /// Returns a stable failure if the checked-in profile cannot be strictly decoded, validated,
    /// or canonically fingerprinted. The resolver is not called until candidate planning.
    pub fn new(
        resolver: Arc<dyn ModelRuntimeResolver>,
    ) -> Result<Self, SfxProviderPlanningFailure> {
        Self::from_profile_json(resolver, PROFILE_JSON)
    }

    fn from_profile_json(
        resolver: Arc<dyn ModelRuntimeResolver>,
        profile_json: &str,
    ) -> Result<Self, SfxProviderPlanningFailure> {
        let profile: StableAudio3PlanningProfileV1 = serde_json::from_str(profile_json)
            .map_err(|_| profile_failure("provider planning profile could not be decoded"))?;
        profile.validate_production()?;
        Self::from_profile(resolver, profile)
    }

    fn from_profile(
        resolver: Arc<dyn ModelRuntimeResolver>,
        profile: StableAudio3PlanningProfileV1,
    ) -> Result<Self, SfxProviderPlanningFailure> {
        profile.validate_common()?;
        let profile_sha256 = canonical_sha256(&profile)
            .map_err(|_| profile_failure("provider planning profile could not be fingerprinted"))?;
        Ok(Self {
            resolver,
            profile,
            profile_sha256,
        })
    }

    fn verified_snapshot(&self) -> Result<ModelRuntimeResolution, SfxProviderPlanningFailure> {
        let resolution = self.resolver.resolve_sound_effects().map_err(|error| {
            SfxProviderPlanningFailure::new(
                "SFX_PROVIDER_UNAVAILABLE",
                format!(
                    "verified local SoundEffects ModelPack is unavailable ({})",
                    error.stable_code()
                ),
            )
        })?;
        let manifest_sha256 = resolution
            .verified_pack_manifest_sha256
            .as_deref()
            .filter(|value| valid_sha256(value))
            .ok_or_else(|| unavailable("external ModelPack closure identity is missing"))?;
        let approved_manifest_sha256 = self
            .profile
            .model
            .approved_manifest_sha256
            .as_deref()
            .ok_or_else(|| {
                unavailable("provider profile has no approved release ModelPack manifest identity")
            })?;
        if resolution.capability != ModelRuntimeCapability::SoundEffects
            || resolution.source != ModelRuntimeResolutionSource::ExternalModelPack
            || resolution.engine != "stable-audio-3"
            || resolution.model_variant.as_deref() != Some("small-sfx")
            || resolution.pack_id != self.profile.model.pack_id
            || resolution.version != self.profile.model.revision
            || manifest_sha256 != approved_manifest_sha256
        {
            return Err(unavailable(
                "external ModelPack identity does not match the frozen provider profile",
            ));
        }
        Ok(resolution)
    }

    fn capability(
        &self,
        resolution: &ModelRuntimeResolution,
    ) -> Result<SfxProviderCapabilityV1, SfxProviderPlanningFailure> {
        let capability = SfxProviderCapabilityV1 {
            schema_version: PROFILE_SCHEMA_VERSION.to_owned(),
            capability_id: self.profile.capability_id.clone(),
            provider_id: self.profile.provider_id.clone(),
            display_name: self.profile.display_name.clone(),
            adapter_id: self.profile.adapter_id.clone(),
            locality: SfxProviderLocality::LocalOffline,
            model: SfxProviderArtifactIdentityV1 {
                pack_id: resolution.pack_id.clone(),
                revision: resolution.version.clone(),
                // The artifact identity and the ModelPack manifest identity are deliberately
                // distinct. Admission above binds the approved manifest; this public projection
                // names the model payload committed by that manifest.
                sha256: self.profile.model.model_artifact_sha256.clone(),
            },
            runtime: SfxProviderRuntimeIdentityV1 {
                profile_id: self.profile.runtime.profile_id.clone(),
                revision: self.profile.runtime.revision.clone(),
                sha256: self.profile_sha256.clone(),
            },
            prompt: SfxProviderPromptCapabilitiesV1 {
                positive_prompt: "supported".to_owned(),
                negative_prompt: SfxProviderNegativePromptCapability::UnsupportedNoEffect,
                strategies: self.profile.prompt.strategies.clone(),
                duration_control: SfxProviderDurationControl::Approximate,
                deterministic_seed: SfxProviderDeterministicSeedCapability::SupportedInternalOnly,
            },
            runtime_control_owner: "verified_provider_profile".to_owned(),
            category_routes: self
                .profile
                .category_routes
                .iter()
                .map(|route| SfxProviderCategoryRouteV1 {
                    category: route.category,
                    status: route.status,
                    qualification_report_id: None,
                    qualification_report_sha256: None,
                })
                .collect(),
            network_audio_allowed: false,
            no_implicit_provider_fallback: true,
        };
        capability
            .validate()
            .map_err(|_| profile_failure("provider capability projection is invalid"))?;
        Ok(capability)
    }

    fn compile_candidate(
        &self,
        intent: &SfxProductionIntentV1,
        capability: &SfxProviderCapabilityV1,
        intent_sha256: &str,
        capability_sha256: &str,
        candidate_index: u8,
        seed: u32,
    ) -> Result<SfxProviderCandidateDraftV1, SfxProviderPlanningFailure> {
        let strategy = if intent.use_case == SfxUseCase::IsolatedLayer {
            SfxPromptStrategy::IsolatedLayer
        } else if candidate_index.is_multiple_of(2) {
            SfxPromptStrategy::OfficialCaptionShort
        } else {
            SfxPromptStrategy::StructuredPhysicalEvent
        };
        let segments = compile_segments(intent)?;
        let compiled_positive_text = compile_positive_text(intent, &segments, strategy)?;
        let plan = SfxPromptPlanV1 {
            schema_version: PROFILE_SCHEMA_VERSION.to_owned(),
            prompt_plan_id: format!(
                "{}-{}-{:02}",
                self.profile.prompt_adapter_id,
                &intent_sha256[..16],
                candidate_index + 1
            ),
            intent_id: intent.intent_id.clone(),
            intent_sha256: intent_sha256.to_owned(),
            capability_id: capability.capability_id.clone(),
            capability_sha256: capability_sha256.to_owned(),
            provider_id: capability.provider_id.clone(),
            category: intent.category,
            strategy,
            segments,
            compiled_positive_text,
            negative_prompt: SfxPromptNegativePlanV1 {
                status: SfxPromptNegativeStatus::OmittedUnsupportedNoEffect,
                text: None,
                source_constraints_preserved_in_review: true,
            },
            runtime_binding: SfxPromptRuntimeBindingV1 {
                seed,
                duration_ms: intent.design.temporal.target_ms,
                runtime_profile_id: capability.runtime.profile_id.clone(),
                runtime_profile_sha256: capability.runtime.sha256.clone(),
                controls_owned_by: "verified_provider_profile".to_owned(),
            },
            capability_translations: compile_translations(intent)?,
            no_implicit_provider_fallback: true,
            human_review_required: true,
        };
        Ok(SfxProviderCandidateDraftV1 {
            prompt_plan: plan,
            runtime_settings: SfxProviderRuntimeSettingsV1 {
                steps: self.profile.runtime.steps,
                cfg_milli: self.profile.runtime.cfg_milli,
            },
        })
    }
}

impl SfxProviderPlanningPort for StableAudio3SfxPlanningAdapter {
    fn route_overview(&self) -> Result<SfxProductionRouteOverviewV1, SfxProviderPlanningFailure> {
        let (availability, blocker_code) = match self.resolver.resolve_sound_effects() {
            Err(_) => (
                SfxProductionProviderAvailabilityV1::Unavailable,
                Some("SFX_PROVIDER_UNAVAILABLE".to_owned()),
            ),
            Ok(resolution)
                if resolution.engine != "stable-audio-3"
                    || resolution.model_variant.as_deref() != Some("small-sfx") =>
            {
                (
                    SfxProductionProviderAvailabilityV1::Unavailable,
                    Some("SFX_PROVIDER_UNAVAILABLE".to_owned()),
                )
            }
            Ok(resolution) => match self.profile.model.approved_manifest_sha256.as_deref() {
                None => (
                    SfxProductionProviderAvailabilityV1::AvailableUnapproved,
                    Some("SFX_PROVIDER_MANIFEST_UNAPPROVED".to_owned()),
                ),
                Some(approved)
                    if resolution.verified_pack_manifest_sha256.as_deref() == Some(approved) =>
                {
                    (SfxProductionProviderAvailabilityV1::Available, None)
                }
                Some(_) => (
                    SfxProductionProviderAvailabilityV1::AvailableUnapproved,
                    Some("SFX_PROVIDER_MANIFEST_MISMATCH".to_owned()),
                ),
            },
        };
        Ok(SfxProductionRouteOverviewV1 {
            schema_version: PROFILE_SCHEMA_VERSION.to_owned(),
            availability,
            blocker_code,
            categories: self
                .profile
                .category_routes
                .iter()
                .map(|route| SfxProductionCategoryReadinessV1 {
                    category: route.category,
                    status: route.status,
                    qualification_report_id: None,
                    qualification_report_sha256: None,
                    qualification_granted: false,
                })
                .collect(),
            human_review_required: true,
            qualification_granted: false,
        })
    }

    fn plan_candidates(
        &self,
        intent: &SfxProductionIntentV1,
        candidate_count: u8,
    ) -> Result<SfxProviderBatchDraftV1, SfxProviderPlanningFailure> {
        intent.validate().map_err(|_| {
            SfxProviderPlanningFailure::new(
                "SFX_PROVIDER_REQUEST_INVALID",
                "provider planning requires a validated SFX production intent",
            )
        })?;
        if !(SFX_PRODUCTION_MIN_CANDIDATES..=SFX_PRODUCTION_MAX_CANDIDATES)
            .contains(&candidate_count)
        {
            return Err(SfxProviderPlanningFailure::new(
                "SFX_PROVIDER_REQUEST_INVALID",
                "candidate count is outside the bounded planning budget",
            ));
        }
        let resolution = self.verified_snapshot()?;
        let capability = self.capability(&resolution)?;
        let intent_sha256 = canonical_sha256(intent)
            .map_err(|_| profile_failure("intent could not be canonically fingerprinted"))?;
        let capability_sha256 = canonical_sha256(&capability)
            .map_err(|_| profile_failure("capability could not be canonically fingerprinted"))?;
        let seeds = derive_unique_seeds(
            &self.profile.planning_policy_version,
            &intent_sha256,
            &capability_sha256,
            candidate_count,
        )?;
        let candidates = seeds
            .into_iter()
            .enumerate()
            .map(|(index, seed)| {
                self.compile_candidate(
                    intent,
                    &capability,
                    &intent_sha256,
                    &capability_sha256,
                    u8::try_from(index).expect("candidate budget fits u8"),
                    seed,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SfxProviderBatchDraftV1 {
            capability,
            candidates,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StableAudio3PlanningProfileV1 {
    schema_version: String,
    profile_id: String,
    capability_id: String,
    provider_id: String,
    display_name: String,
    adapter_id: String,
    planning_policy_version: String,
    prompt_adapter_id: String,
    model: ProfileModelIdentity,
    runtime: ProfileRuntime,
    output: ProfileOutput,
    prompt: ProfilePrompt,
    category_routes: Vec<ProfileCategoryRoute>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileModelIdentity {
    pack_id: String,
    revision: String,
    model_artifact_sha256: String,
    approved_manifest_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileRuntime {
    profile_id: String,
    revision: String,
    code_revision: String,
    steps: u32,
    cfg_milli: u32,
    precision: String,
    batch_size: u32,
    chunked_decode: bool,
    device: String,
    network: String,
    implicit_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileOutput {
    native_sample_rate_hz: u32,
    native_channels: u8,
    native_sample_format: String,
    delivery_sample_rate_hz: u32,
    delivery_sample_format: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfilePrompt {
    strategies: Vec<SfxPromptStrategy>,
    negative_prompt: String,
    duration_control: String,
    deterministic_seed: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileCategoryRoute {
    category: SfxCategory,
    status: SfxProviderCategoryRouteStatus,
}

impl StableAudio3PlanningProfileV1 {
    fn validate_common(&self) -> Result<(), SfxProviderPlanningFailure> {
        let expected_categories = [
            SfxCategory::Ui,
            SfxCategory::Action,
            SfxCategory::Skill,
            SfxCategory::Weapon,
            SfxCategory::Impact,
            SfxCategory::Foley,
            SfxCategory::Ambience,
        ];
        let expected_strategies = [
            SfxPromptStrategy::OfficialCaptionShort,
            SfxPromptStrategy::StructuredPhysicalEvent,
            SfxPromptStrategy::IsolatedLayer,
        ];
        let constants_valid = self.schema_version == PROFILE_SCHEMA_VERSION
            && self.provider_id == PROVIDER_ID
            && self.prompt_adapter_id == PROMPT_ADAPTER_ID
            && self.model.pack_id == PACK_ID
            && self.model.revision == MODEL_REVISION
            && self.runtime.revision == RUNTIME_REVISION
            && self.runtime.code_revision == RUNTIME_REVISION
            && self.runtime.steps == 8
            && self.runtime.cfg_milli == 1000
            && self.runtime.precision == "fp16"
            && self.runtime.batch_size == 1
            && self.runtime.chunked_decode
            && self.runtime.device == "cuda"
            && self.runtime.network == "disabled"
            && !self.runtime.implicit_fallback
            && self.output.native_sample_rate_hz == 44_100
            && self.output.native_channels == 2
            && self.output.native_sample_format == "float32"
            && self.output.delivery_sample_rate_hz == 48_000
            && self.output.delivery_sample_format == "pcm_s24le"
            && self.prompt.negative_prompt == "unsupported_no_effect"
            && self.prompt.duration_control == "approximate"
            && self.prompt.deterministic_seed == "supported_internal_only"
            && self.prompt.strategies == expected_strategies
            && self.category_routes.len() == expected_categories.len()
            && self
                .category_routes
                .iter()
                .zip(expected_categories)
                .all(|(route, category)| {
                    route.category == category
                        && matches!(
                            route.status,
                            SfxProviderCategoryRouteStatus::DiagnosticOnly
                                | SfxProviderCategoryRouteStatus::Unqualified
                        )
                });
        if !constants_valid
            || ![
                &self.profile_id,
                &self.capability_id,
                &self.provider_id,
                &self.adapter_id,
                &self.planning_policy_version,
                &self.prompt_adapter_id,
                &self.model.pack_id,
                &self.runtime.profile_id,
            ]
            .into_iter()
            .all(|value| valid_id(value))
            || !safe_text(&self.display_name, 240)
            || !valid_sha256(&self.model.model_artifact_sha256)
            || self
                .model
                .approved_manifest_sha256
                .as_deref()
                .is_some_and(|value| !valid_sha256(value))
        {
            return Err(profile_failure("provider planning profile is invalid"));
        }
        Ok(())
    }

    fn validate_production(&self) -> Result<(), SfxProviderPlanningFailure> {
        self.validate_common()?;
        if self.model.model_artifact_sha256 != MODEL_ARTIFACT_SHA256
            || self.model.approved_manifest_sha256.is_some()
        {
            return Err(profile_failure(
                "production provider profile must pin the known model artifact and must not invent an unapproved release manifest",
            ));
        }
        Ok(())
    }
}

fn compile_segments(
    intent: &SfxProductionIntentV1,
) -> Result<SfxPromptSegmentsV1, SfxProviderPlanningFailure> {
    let material_or_energy = match &intent.design.energy_character {
        Some(energy) => format!("{}, {}", intent.design.materials.join(", "), energy),
        None => intent.design.materials.join(", "),
    };
    let temporal_shape = format!(
        "onset {}, body {}, tail {}, target {} milliseconds",
        intent.design.temporal.onset,
        intent.design.temporal.body,
        intent.design.temporal.tail,
        intent.design.temporal.target_ms
    );
    let recording_character = format!(
        "{}, recognizable by {}",
        intent.design.desired_timbre.join(", "),
        intent.design.recognition_cues.join(", ")
    );
    let segments = SfxPromptSegmentsV1 {
        core_source: intent.design.source.clone(),
        action: format!(
            "{} involving {}",
            intent.design.action, intent.design.object
        ),
        material_or_energy,
        temporal_shape,
        perspective: intent.design.perspective.clone(),
        space: intent.design.space.clone(),
        recording_character,
    };
    for value in [
        &segments.core_source,
        &segments.action,
        &segments.material_or_energy,
        &segments.temporal_shape,
        &segments.perspective,
        &segments.space,
        &segments.recording_character,
    ] {
        if !safe_text(value, 320) {
            return Err(plan_failure(
                "validated intent cannot be represented within the provider segment budget",
            ));
        }
    }
    Ok(segments)
}

fn compile_positive_text(
    intent: &SfxProductionIntentV1,
    segments: &SfxPromptSegmentsV1,
    strategy: SfxPromptStrategy,
) -> Result<String, SfxProviderPlanningFailure> {
    let continuity = if intent.design.temporal.r#loop {
        "designed as a continuous seamless loop"
    } else {
        "designed as one bounded non-loop event"
    };
    let text = match strategy {
        SfxPromptStrategy::OfficialCaptionShort => format!(
            "{} {}, {}, {}, {}, {}, in {}, {}, {}",
            segments.core_source,
            segments.action,
            segments.material_or_energy,
            intent.design.temporal.onset,
            intent.design.temporal.tail,
            segments.perspective,
            segments.space,
            continuity,
            segments.recording_character
        ),
        SfxPromptStrategy::StructuredPhysicalEvent => format!(
            "{} {}, using {}, beginning with {}, developing as {}, ending with {}, heard {}, in {}, {}, recorded as {}",
            segments.core_source,
            segments.action,
            segments.material_or_energy,
            intent.design.temporal.onset,
            intent.design.temporal.body,
            intent.design.temporal.tail,
            segments.perspective,
            segments.space,
            continuity,
            segments.recording_character
        ),
        SfxPromptStrategy::IsolatedLayer => {
            let role = intent.layer_roles.first().ok_or_else(|| {
                plan_failure("isolated layer planning requires exactly one explicit layer role")
            })?;
            format!(
                "isolated {} layer, {} {}, using {}, {}, heard {}, in {}, {}, recorded as {}, not a finished effect",
                layer_role(*role),
                segments.core_source,
                segments.action,
                segments.material_or_energy,
                segments.temporal_shape,
                segments.perspective,
                segments.space,
                continuity,
                segments.recording_character
            )
        }
    };
    if !safe_text(&text, 1_200) {
        return Err(plan_failure(
            "validated intent cannot be represented within the provider prompt budget",
        ));
    }
    Ok(text)
}

/// Compiles one of the two frozen Batch 6 Stage A diagnostic prompt strategies without resolving
/// a model, starting a worker, or granting provider/category qualification.
///
/// This is an internal qualification harness boundary, not a public product request surface.
///
/// # Errors
///
/// Returns a stable planning failure when the intent is invalid, the strategy is outside the
/// Stage A pair, or the provider-facing caption cannot satisfy the frozen text budget.
pub fn compile_sfx_stage_a_diagnostic_prompt(
    intent: &SfxProductionIntentV1,
    strategy: SfxPromptStrategy,
) -> Result<String, SfxProviderPlanningFailure> {
    intent
        .validate()
        .map_err(|_| plan_failure("invalid Stage A intent for diagnostic prompt compilation"))?;
    if !matches!(
        strategy,
        SfxPromptStrategy::OfficialCaptionShort | SfxPromptStrategy::StructuredPhysicalEvent
    ) {
        return Err(plan_failure(
            "Stage A supports only the two frozen diagnostic prompt strategies",
        ));
    }
    let segments = compile_segments(intent)?;
    compile_positive_text(intent, &segments, strategy)
}

/// Frozen provider-private caption projection for the MOSS-SoundEffect v2 intake.
///
/// The projection is deterministic and derives every acoustic claim from the validated intent;
/// it does not tune prompts after observing generated audio and does not grant qualification.
///
/// # Errors
///
/// Returns a stable planning failure when the intent is invalid, an isolated-layer request does
/// not contain exactly one layer role, or the provider caption exceeds the frozen text budget.
pub fn compile_moss_v2_diagnostic_prompt(
    intent: &SfxProductionIntentV1,
) -> Result<String, SfxProviderPlanningFailure> {
    intent
        .validate()
        .map_err(|_| plan_failure("invalid intent for MOSS v2 diagnostic prompt compilation"))?;
    let segments = compile_segments(intent)?;
    let continuity = if intent.design.temporal.r#loop {
        "The texture continues as a stable seamless loop."
    } else {
        "It is one bounded event that happens once."
    };
    let acoustic_event = format!(
        "A {} sound-effect recording of {}. The event is: {}, involving {} and using {}. It begins with {}, develops as {}, and ends with {}. Heard from {}, in {}. Recognizable by {}. {} No music or speech is audible.",
        intent.design.desired_timbre.join(", "),
        segments.core_source,
        sentence_fragment(&intent.design.action),
        sentence_fragment(&intent.design.object),
        segments.material_or_energy,
        sentence_fragment(&intent.design.temporal.onset),
        sentence_fragment(&intent.design.temporal.body),
        sentence_fragment(&intent.design.temporal.tail),
        segments.perspective,
        segments.space,
        intent.design.recognition_cues.join(" and "),
        continuity,
    );
    let text = if matches!(intent.use_case, SfxUseCase::IsolatedLayer) {
        let role = intent.layer_roles.first().ok_or_else(|| {
            plan_failure("MOSS isolated layer planning requires exactly one explicit layer role")
        })?;
        format!(
            "An isolated {} sound layer, not a finished composite effect. {}",
            layer_role(*role),
            acoustic_event
        )
    } else {
        acoustic_event
    };
    if !safe_text(&text, 1_200) {
        return Err(plan_failure(
            "validated intent cannot be represented within the MOSS v2 prompt budget",
        ));
    }
    Ok(text)
}

/// Compiles the three frozen Batch 6C model-native diagnostic captions. This function is private
/// qualification infrastructure: it does not resolve a model, expose provider controls, start a
/// worker, write evidence, or grant route/qualification authority.
///
/// Actual 24–64 token enforcement belongs to the hash-pinned local T5 tokenizer in the evaluator
/// runtime. The compiler keeps `local_tokenizer_validation_required=true` and therefore cannot mark
/// a candidate passed by itself.
///
/// # Errors
///
/// Returns a stable planning failure when the intent is outside the frozen English Stage A scope,
/// a caption contains instruction-style forbidden wording, or a deterministic hash cannot close.
pub fn compile_sfx_native_caption_candidates(
    intent: &SfxProductionIntentV1,
) -> Result<Vec<SfxNativePromptCandidateV1>, SfxProviderPlanningFailure> {
    intent
        .validate()
        .map_err(|_| plan_failure("invalid intent for native caption compilation"))?;
    if intent.locale != SfxIntentLocale::EnUs
        || !matches!(
            intent.category,
            SfxCategory::Ui | SfxCategory::Impact | SfxCategory::Foley | SfxCategory::Ambience
        )
    {
        return Err(plan_failure(
            "native caption qualification is frozen to English Stage A categories",
        ));
    }

    let intent_sha256 = canonical_sha256(intent)
        .map_err(|_| plan_failure("native caption intent could not be fingerprinted"))?;
    let action = normalized_native_action(&intent.design.action)?;
    let continuity = if intent.design.temporal.r#loop {
        "A continuous seamless loop."
    } else {
        "Single event, once."
    };
    let cue = sentence_fragment(
        intent
            .design
            .recognition_cues
            .first()
            .ok_or_else(|| plan_failure("native caption requires a recognition cue"))?,
    );
    let acoustic_shape = format!(
        "{}, {}, and {}, with {}",
        sentence_fragment(&intent.design.temporal.onset),
        sentence_fragment(&intent.design.temporal.body),
        sentence_fragment(&intent.design.temporal.tail),
        cue
    );
    let materials = intent
        .design
        .materials
        .iter()
        .take(2)
        .map(|value| sentence_fragment(value))
        .collect::<Vec<_>>()
        .join(", ");
    let energy = intent
        .design
        .energy_character
        .as_deref()
        .map(sentence_fragment)
        .unwrap_or_else(|| sentence_fragment(&intent.design.desired_timbre[0]));
    let production_character = intent
        .design
        .desired_timbre
        .iter()
        .take(2)
        .map(|value| sentence_fragment(value))
        .collect::<Vec<_>>()
        .join(", ");

    let evaluation_action_mode = if intent.design.temporal.r#loop {
        "continuously as a steady loop"
    } else {
        "once as a single event"
    };
    let evaluation_positive_caption = format!(
        "A recording of {} performing this action {}: {}. Audible cues are {}. Heard {} in {}.",
        sentence_fragment(&intent.design.source),
        evaluation_action_mode,
        action,
        intent
            .design
            .recognition_cues
            .iter()
            .take(2)
            .map(|value| sentence_fragment(value))
            .collect::<Vec<_>>()
            .join(" and "),
        sentence_fragment(&intent.design.perspective),
        sentence_fragment(&intent.design.space)
    );
    let confuser_captions = native_confusers(intent);
    let duration_policy = native_duration_policy(intent)?;

    SfxNativeCaptionProfileV1::ALL
        .into_iter()
        .map(|profile| {
            let generation_caption = match profile {
                SfxNativeCaptionProfileV1::MetadataSfxTagged => format!(
                    "TrackType: SFX, {}. {}. {}. Recorded {} in {}. {}",
                    sentence_fragment(&intent.design.source),
                    action,
                    acoustic_shape,
                    sentence_fragment(&intent.design.perspective),
                    sentence_fragment(&intent.design.space),
                    continuity
                ),
                SfxNativeCaptionProfileV1::NaturalSfxCaption => format!(
                    "A {} recording of {}. {}. The sound has {}. Heard {} in {}. {}",
                    production_character,
                    sentence_fragment(&intent.design.source),
                    action,
                    acoustic_shape,
                    sentence_fragment(&intent.design.perspective),
                    sentence_fragment(&intent.design.space),
                    continuity
                ),
                SfxNativeCaptionProfileV1::ConciseEventCaption => format!(
                    "{}, {}, {}, {}, {}, heard {}, in {}. {}",
                    sentence_fragment(&intent.design.source),
                    action,
                    materials,
                    energy,
                    acoustic_shape,
                    sentence_fragment(&intent.design.perspective),
                    sentence_fragment(&intent.design.space),
                    continuity
                ),
            };
            validate_native_generation_caption(&generation_caption)?;
            let generation_caption_sha256 =
                canonical_sha256(&generation_caption).map_err(|_| {
                    plan_failure("native generation caption could not be fingerprinted")
                })?;
            Ok(SfxNativePromptCandidateV1 {
                schema_version: SFX_NATIVE_PROMPT_SCHEMA_VERSION.to_owned(),
                compiler_version: SFX_NATIVE_PROMPT_COMPILER_VERSION.to_owned(),
                profile,
                intent_sha256: intent_sha256.clone(),
                generation_caption,
                generation_caption_sha256,
                evaluation_positive_caption: evaluation_positive_caption.clone(),
                confuser_captions: confuser_captions.clone(),
                duration_policy: duration_policy.clone(),
                local_tokenizer_validation_required: true,
                diagnostic_candidate_passed: false,
                qualification_granted: false,
            })
        })
        .collect()
}

fn native_duration_policy(
    intent: &SfxProductionIntentV1,
) -> Result<SfxNativeDurationPolicyV1, SfxProviderPlanningFailure> {
    let is_ambience_loop = intent.category == SfxCategory::Ambience
        && intent.use_case == SfxUseCase::Loop
        && intent.design.temporal.r#loop;
    if is_ambience_loop {
        if intent.design.temporal.target_ms != 10_000 {
            return Err(plan_failure(
                "native ambience qualification requires the frozen 10000ms render window",
            ));
        }
        return Ok(SfxNativeDurationPolicyV1 {
            schema_version: SFX_NATIVE_PROMPT_SCHEMA_VERSION.to_owned(),
            policy_version: SFX_NATIVE_DURATION_POLICY_VERSION.to_owned(),
            class: SfxNativeDurationClassV1::AmbienceLoop,
            target_ms: 10_000,
            render_windows_ms: vec![10_000],
            event_crop_analysis_required: false,
            stationarity_analysis_required: true,
            dominant_event_analysis_required: true,
            loop_seam_analysis_required: true,
        });
    }
    if intent.use_case != SfxUseCase::OneShot
        || intent.design.temporal.r#loop
        || intent.design.temporal.target_ms > 1_500
    {
        return Err(plan_failure(
            "native event qualification requires a non-loop one-shot target no longer than 1500ms",
        ));
    }
    Ok(SfxNativeDurationPolicyV1 {
        schema_version: SFX_NATIVE_PROMPT_SCHEMA_VERSION.to_owned(),
        policy_version: SFX_NATIVE_DURATION_POLICY_VERSION.to_owned(),
        class: SfxNativeDurationClassV1::EventWindowSearch,
        target_ms: intent.design.temporal.target_ms,
        render_windows_ms: vec![intent.design.temporal.target_ms, 1_500, 3_000],
        event_crop_analysis_required: true,
        stationarity_analysis_required: false,
        dominant_event_analysis_required: false,
        loop_seam_analysis_required: false,
    })
}

fn native_confusers(intent: &SfxProductionIntentV1) -> Vec<String> {
    let mut values = intent
        .constraints
        .forbidden_artifacts
        .iter()
        .map(|value| format!("A recording dominated by {}.", sentence_fragment(value)))
        .chain([
            "A recording dominated by chainsaw noise.".to_owned(),
            "White noise only with no recognizable event.".to_owned(),
            "Repetitive high-frequency tapping.".to_owned(),
            "Clearly intelligible speech.".to_owned(),
            "A musical phrase or music bed.".to_owned(),
        ])
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    values.retain(|value| seen.insert(value.to_ascii_lowercase()));
    values
}

fn normalized_native_action(value: &str) -> Result<String, SfxProviderPlanningFailure> {
    let fragment = sentence_fragment(value);
    let without_play = fragment
        .strip_prefix("Play ")
        .or_else(|| fragment.strip_prefix("play "))
        .unwrap_or(&fragment);
    if without_play.is_empty() {
        return Err(plan_failure(
            "native caption action is empty after normalization",
        ));
    }
    Ok(without_play.to_owned())
}

fn sentence_fragment(value: &str) -> String {
    value
        .trim()
        .trim_end_matches(['.', ',', ';', ':', '!', '?'])
        .to_owned()
}

fn validate_native_generation_caption(value: &str) -> Result<(), SfxProviderPlanningFailure> {
    let lowercase = value.to_ascii_lowercase();
    let has_play_word = lowercase
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|word| word == "play");
    let forbidden_phrase = [
        "designed as",
        "recognizable by",
        "involving",
        "forbidden",
        "must not",
    ]
    .iter()
    .any(|phrase| lowercase.contains(phrase));
    let word_count = value.split_whitespace().count();
    if !safe_text(value, 900)
        || has_play_word
        || forbidden_phrase
        || !(24..=72).contains(&word_count)
    {
        return Err(plan_failure(
            "native generation caption violates the frozen language or pre-tokenizer budget",
        ));
    }
    Ok(())
}

fn compile_translations(
    intent: &SfxProductionIntentV1,
) -> Result<Vec<SfxCapabilityTranslationV1>, SfxProviderPlanningFailure> {
    let layer_source = intent
        .layer_roles
        .iter()
        .map(|role| layer_role(*role))
        .collect::<Vec<_>>()
        .join(", ");
    let (layer_provider, layer_status) = if intent.use_case == SfxUseCase::IsolatedLayer {
        (
            format!("isolated {} layer only", layer_source),
            SfxCapabilityTranslationStatus::TranslatedExplicitly,
        )
    } else {
        (
            "full event retained without implicit layer reduction".to_owned(),
            SfxCapabilityTranslationStatus::Preserved,
        )
    };
    let translations = vec![
        SfxCapabilityTranslationV1 {
            capability: SfxCapabilityTranslationKind::NegativePrompt,
            source_value: format!(
                "{} forbidden artifact constraints with speech {} and music {} retained for review",
                intent.constraints.forbidden_artifacts.len(),
                speech_policy(intent.constraints.speech),
                music_policy(intent.constraints.music)
            ),
            provider_value: "negative prompt omitted because this provider reports no effect"
                .to_owned(),
            status: SfxCapabilityTranslationStatus::OmittedUnsupported,
        },
        SfxCapabilityTranslationV1 {
            capability: SfxCapabilityTranslationKind::Duration,
            source_value: format!("target {} milliseconds", intent.design.temporal.target_ms),
            provider_value: format!(
                "approximate duration request of {} milliseconds",
                intent.design.temporal.target_ms
            ),
            status: SfxCapabilityTranslationStatus::TranslatedExplicitly,
        },
        SfxCapabilityTranslationV1 {
            capability: SfxCapabilityTranslationKind::SpatialDelivery,
            source_value: format!("{}, {}", intent.design.perspective, intent.design.space),
            provider_value:
                "perspective and space explicitly carried in the provider-facing positive caption"
                    .to_owned(),
            status: SfxCapabilityTranslationStatus::Preserved,
        },
        SfxCapabilityTranslationV1 {
            capability: SfxCapabilityTranslationKind::LoopContinuity,
            source_value: if intent.design.temporal.r#loop {
                "continuous loop requested".to_owned()
            } else {
                "non-loop event requested".to_owned()
            },
            provider_value: if intent.design.temporal.r#loop {
                "continuous seamless loop semantics explicitly carried in the provider-facing positive caption"
                    .to_owned()
            } else {
                "bounded non-loop event semantics explicitly carried in the provider-facing positive caption"
                    .to_owned()
            },
            status: SfxCapabilityTranslationStatus::TranslatedExplicitly,
        },
        SfxCapabilityTranslationV1 {
            capability: SfxCapabilityTranslationKind::LayerRole,
            source_value: layer_source,
            provider_value: layer_provider,
            status: layer_status,
        },
    ];
    if translations
        .iter()
        .flat_map(|translation| [&translation.source_value, &translation.provider_value])
        .any(|value| !safe_text(value, 320))
    {
        return Err(plan_failure(
            "validated intent cannot be represented within the capability translation budget",
        ));
    }
    Ok(translations)
}

fn derive_unique_seeds(
    policy_version: &str,
    intent_sha256: &str,
    capability_sha256: &str,
    candidate_count: u8,
) -> Result<Vec<u32>, SfxProviderPlanningFailure> {
    let mut seeds = Vec::with_capacity(usize::from(candidate_count));
    let mut seen = HashSet::with_capacity(usize::from(candidate_count));
    for candidate_index in 0..candidate_count {
        let mut chosen = None;
        for collision_attempt in 0..=MAX_SEED_COLLISION_ATTEMPTS {
            let mut digest = Sha256::new();
            digest.update(policy_version.as_bytes());
            digest.update([0]);
            digest.update(intent_sha256.as_bytes());
            digest.update([0]);
            digest.update(capability_sha256.as_bytes());
            digest.update([0]);
            digest.update([candidate_index]);
            digest.update([collision_attempt]);
            let bytes: [u8; 8] = digest.finalize()[..8]
                .try_into()
                .expect("SHA-256 prefix has eight bytes");
            let seed = (u64::from_be_bytes(bytes) % u64::from(MAX_SEED)) as u32 + 1;
            if seen.insert(seed) {
                chosen = Some(seed);
                break;
            }
        }
        seeds.push(chosen.ok_or_else(|| {
            plan_failure("bounded deterministic seed collision resolution was exhausted")
        })?);
    }
    Ok(seeds)
}

const fn layer_role(role: SfxLayerRole) -> &'static str {
    match role {
        SfxLayerRole::Transient => "transient",
        SfxLayerRole::Body => "body",
        SfxLayerRole::Detail => "detail",
        SfxLayerRole::Tail => "tail",
        SfxLayerRole::Bed => "bed",
        SfxLayerRole::Motion => "motion",
        SfxLayerRole::Mechanism => "mechanism",
        SfxLayerRole::Debris => "debris",
    }
}

const fn speech_policy(policy: SfxSpeechPolicy) -> &'static str {
    match policy {
        SfxSpeechPolicy::Forbidden => "forbidden",
        SfxSpeechPolicy::NonverbalOnly => "nonverbal only",
        SfxSpeechPolicy::Allowed => "allowed",
    }
}

const fn music_policy(policy: SfxMusicPolicy) -> &'static str {
    match policy {
        SfxMusicPolicy::Forbidden => "forbidden",
        SfxMusicPolicy::Allowed => "allowed",
    }
}

fn safe_text(value: &str, maximum: usize) -> bool {
    let trimmed = value.trim();
    let lowercase = value.to_ascii_lowercase();
    !trimmed.is_empty()
        && value.chars().count() <= maximum
        && !value.chars().any(char::is_control)
        && !value.starts_with('/')
        && !value.starts_with("\\\\")
        && !(value.len() >= 3
            && value.as_bytes()[0].is_ascii_alphabetic()
            && value.as_bytes()[1] == b':')
        && !lowercase.contains("http://")
        && !lowercase.contains("https://")
        && !value.contains([';', '&', '|', '`', '$', '<', '>'])
        && !value.contains("../")
        && !value.contains("..\\")
}

fn valid_id(value: &str) -> bool {
    let mut chars = value.chars();
    value.len() <= 128
        && chars
            .next()
            .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
        && chars.all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '.' | '_' | '-')
        })
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn profile_failure(message: &'static str) -> SfxProviderPlanningFailure {
    SfxProviderPlanningFailure::new("SFX_PROVIDER_PROFILE_INVALID", message)
}

fn plan_failure(message: &'static str) -> SfxProviderPlanningFailure {
    SfxProviderPlanningFailure::new("SFX_PROVIDER_PLAN_INVALID", message)
}

fn unavailable(message: &'static str) -> SfxProviderPlanningFailure {
    SfxProviderPlanningFailure::new("SFX_PROVIDER_UNAVAILABLE", message)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        path::PathBuf,
        sync::{
            Arc, Barrier,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
        time::{SystemTime, UNIX_EPOCH},
    };

    use serde_json::{Value, json};
    use timbre_application::{
        EngineProgress, GenerationCancelToken, GenerationEngineError, GenerationEnginePort,
        GenerationEngineRequest, GenerationEngineResult, GenerationService, ModelRuntimeCapability,
        ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode, SfxProductionEntryErrorCode,
        SfxProductionEntryService, SfxProductionRequestV1, SfxPromptNegativeStatus,
        SfxProviderCategoryRouteStatus, SfxUseCase,
    };

    use crate::{
        model_pack::ModelPackTrustCatalog, model_runtime::ModelRuntimeInspector,
        project_document_store::ProjectDocumentStore, runtime::RuntimePaths,
    };

    use super::*;

    const VALID_INTENT: &str =
        include_str!("../../../tests/fixtures/sfx/sfx-production-intent.valid.v1.json");
    const VALID_REQUEST: &str =
        include_str!("../../../tests/fixtures/sfx/sfx-production-request.valid.v1.json");

    #[test]
    fn stage_a_diagnostic_compiler_uses_only_the_two_frozen_real_prompt_paths() {
        let intent: SfxProductionIntentV1 =
            serde_json::from_str(VALID_INTENT).expect("valid SFX intent");
        let short =
            compile_sfx_stage_a_diagnostic_prompt(&intent, SfxPromptStrategy::OfficialCaptionShort)
                .expect("short Stage A prompt");
        let structured = compile_sfx_stage_a_diagnostic_prompt(
            &intent,
            SfxPromptStrategy::StructuredPhysicalEvent,
        )
        .expect("structured Stage A prompt");
        assert_ne!(short, structured);
        assert!(short.contains(&intent.design.perspective));
        assert!(structured.contains(&intent.design.space));
        let rejected =
            compile_sfx_stage_a_diagnostic_prompt(&intent, SfxPromptStrategy::IsolatedLayer)
                .expect_err("non-Stage-A prompt strategy must fail closed");
        assert_eq!(rejected.code, "SFX_PROVIDER_PLAN_INVALID");
    }

    #[test]
    fn moss_v2_compiler_is_deterministic_and_preserves_the_structured_acoustic_intent() {
        let service = timbre_application::SfxQualificationPreparationService::from_embedded_suite()
            .expect("embedded Stage A suite");
        for scenario in service
            .suite()
            .categories
            .iter()
            .flat_map(|group| &group.scenarios)
        {
            let first = compile_moss_v2_diagnostic_prompt(&scenario.intent)
                .expect("MOSS diagnostic prompt");
            let second = compile_moss_v2_diagnostic_prompt(&scenario.intent)
                .expect("deterministic MOSS diagnostic prompt");
            assert_eq!(first, second);
            for required in [
                &scenario.intent.design.source,
                &scenario.intent.design.action,
                &scenario.intent.design.object,
                &scenario.intent.design.temporal.onset,
                &scenario.intent.design.temporal.body,
                &scenario.intent.design.temporal.tail,
                &scenario.intent.design.perspective,
                &scenario.intent.design.space,
            ] {
                assert!(first.contains(required), "MOSS caption lost {required}");
            }
            assert!(first.contains("No music or speech is audible."));
            assert!(first.chars().count() <= 1_200);
        }

        let mut isolated: SfxProductionIntentV1 =
            serde_json::from_str(VALID_INTENT).expect("valid SFX intent");
        isolated.use_case = SfxUseCase::IsolatedLayer;
        isolated.layer_roles = vec![SfxLayerRole::Transient];
        let prompt =
            compile_moss_v2_diagnostic_prompt(&isolated).expect("isolated MOSS diagnostic prompt");
        assert!(prompt.starts_with("An isolated transient sound layer"));
        assert!(prompt.contains("not a finished composite effect"));
    }

    #[test]
    fn native_caption_compiler_freezes_three_safe_hash_bound_profiles_for_all_stage_a_intents() {
        let service = timbre_application::SfxQualificationPreparationService::from_embedded_suite()
            .expect("embedded Stage A suite");
        for scenario in service
            .suite()
            .categories
            .iter()
            .flat_map(|group| &group.scenarios)
        {
            let first = compile_sfx_native_caption_candidates(&scenario.intent)
                .expect("native caption candidates");
            let second = compile_sfx_native_caption_candidates(&scenario.intent)
                .expect("deterministic native caption candidates");
            assert_eq!(first, second);
            assert_eq!(first.len(), 3);
            assert_eq!(
                first
                    .iter()
                    .map(|candidate| candidate.profile)
                    .collect::<Vec<_>>(),
                SfxNativeCaptionProfileV1::ALL
            );
            for candidate in &first {
                let lowercase = candidate.generation_caption.to_ascii_lowercase();
                assert!(candidate.local_tokenizer_validation_required);
                assert!(!candidate.diagnostic_candidate_passed);
                assert!(!candidate.qualification_granted);
                assert_eq!(
                    candidate.intent_sha256,
                    canonical_sha256(&scenario.intent).unwrap()
                );
                assert_eq!(
                    candidate.generation_caption_sha256,
                    canonical_sha256(&candidate.generation_caption).unwrap()
                );
                assert!(
                    candidate
                        .generation_caption
                        .contains(&scenario.intent.design.source)
                );
                assert!(
                    candidate
                        .generation_caption
                        .contains(&scenario.intent.design.perspective)
                );
                assert!(
                    candidate
                        .generation_caption
                        .contains(&scenario.intent.design.space)
                );
                assert!(
                    candidate
                        .generation_caption
                        .contains(&scenario.intent.design.recognition_cues[0])
                );
                assert!(
                    !lowercase
                        .split(|character: char| !character.is_ascii_alphanumeric())
                        .any(|word| word == "play")
                );
                for phrase in [
                    "designed as",
                    "recognizable by",
                    "involving",
                    "forbidden",
                    "must not",
                ] {
                    assert!(
                        !lowercase.contains(phrase),
                        "{phrase}: {}",
                        candidate.generation_caption
                    );
                }
                assert!(candidate.confuser_captions.len() >= 5);
                if scenario.intent.design.temporal.r#loop {
                    assert!(lowercase.contains("continuous"));
                    assert_eq!(candidate.duration_policy.render_windows_ms, [10_000]);
                } else {
                    assert!(lowercase.contains("single"));
                    assert!(lowercase.contains("once"));
                    assert_eq!(
                        candidate.duration_policy.render_windows_ms[1..],
                        [1_500, 3_000]
                    );
                    assert!(candidate.duration_policy.event_crop_analysis_required);
                }
            }
        }
    }

    #[derive(Clone)]
    struct UnusedResolver;

    impl ModelRuntimeResolver for UnusedResolver {
        fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
            self.failure(ModelRuntimeCapability::Music)
        }

        fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
            Ok(ModelRuntimeResolution {
                pack_id: PACK_ID.to_owned(),
                version: MODEL_REVISION.to_owned(),
                engine: "stable-audio-3".to_owned(),
                model_variant: Some("small-sfx".to_owned()),
                verified_pack_manifest_sha256: Some(MODEL_ARTIFACT_SHA256.to_owned()),
                capability: ModelRuntimeCapability::SoundEffects,
                mode: ModelRuntimeMode::Portable,
                source: ModelRuntimeResolutionSource::ExternalModelPack,
                python_executable: PathBuf::from("private-python"),
                worker_entrypoint: PathBuf::from("private-worker"),
                source_root: None,
                model_root: PathBuf::from("private-model"),
            })
        }
    }

    impl UnusedResolver {
        fn failure<T>(&self, capability: ModelRuntimeCapability) -> Result<T, ModelRuntimeError> {
            Err(ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackNotInstalled,
                capability.pack_id(),
                capability,
                "not available",
            ))
        }
    }

    struct ModelPackFixture {
        root: PathBuf,
        portable_root: PathBuf,
        model_path: PathBuf,
        model_sha256: String,
        manifest_sha256: String,
        trust_catalog: ModelPackTrustCatalog,
    }

    impl ModelPackFixture {
        fn new() -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "timbre-sfx-adapter-modelpack-{}-{unique}",
                std::process::id()
            ));
            let source_root = root.join("source");
            let portable_root = root.join("portable");
            fs::create_dir_all(&source_root).expect("source root");
            for relative in ["runtime", "workers", "modelpacks"] {
                fs::create_dir_all(portable_root.join(relative)).expect("portable directory");
            }
            fs::write(portable_root.join("Timbre.exe"), b"fixture executable")
                .expect("portable executable");

            let pack_root = portable_root
                .join("modelpacks")
                .join(PACK_ID)
                .join(MODEL_REVISION);
            let binding = json!({
                "schema_version": 1,
                "pack_id": PACK_ID,
                "pack_version": MODEL_REVISION,
                "engine": "stable-audio-3",
                "model_variant": "small-sfx",
                "worker_protocol_version": 1,
                "runtime_version": RUNTIME_REVISION,
                "application_version": {
                    "minimum_inclusive": "1.0.0",
                    "maximum_exclusive": "2.0.0"
                },
                "python_executable": "runtime/python.exe",
                "worker_entrypoint": "workers/sfx_worker.py",
                "model_root": "models"
            });
            let binding_bytes = serde_json::to_vec(&binding).expect("binding JSON");
            let payloads = vec![
                (
                    "runtime/python.exe",
                    b"tiny python runtime".to_vec(),
                    "runtime",
                ),
                (
                    "workers/sfx_worker.py",
                    b"tiny sfx worker".to_vec(),
                    "worker-entrypoint",
                ),
                (
                    "models/model.safetensors",
                    b"tiny sfx model fixture".to_vec(),
                    "model",
                ),
                (
                    "licenses/code.txt",
                    b"approved fixture license".to_vec(),
                    "license",
                ),
                ("timbre-runtime.v1.json", binding_bytes, "runtime"),
            ];
            for (relative, bytes, _) in &payloads {
                let path = pack_root.join(relative);
                fs::create_dir_all(path.parent().expect("payload parent"))
                    .expect("payload parent directory");
                fs::write(path, bytes).expect("payload");
            }
            let license = json!({
                "identifier": "LicenseRef-Fixture",
                "status": "approved",
                "evidence_path": "licenses/code.txt"
            });
            let manifest = json!({
                "schema_version": 1,
                "pack_id": PACK_ID,
                "version": MODEL_REVISION,
                "tasks": ["sfx"],
                "languages": ["en"],
                "source": "fixture",
                "runtime": {
                    "kind": "python-3.11-worker",
                    "version": RUNTIME_REVISION,
                    "entrypoint": "workers/sfx_worker.py",
                    "protocol_version": 1
                },
                "licenses": {
                    "code": license,
                    "weights": license,
                    "voices": license,
                    "dependencies": license,
                    "outputs": license
                },
                "minimum_hardware": { "ram_mib": 1, "vram_mib": 0 },
                "files": payloads.iter().map(|(path, bytes, role)| json!({
                    "path": path,
                    "sha256": sha256(bytes),
                    "size_bytes": bytes.len(),
                    "role": role
                })).collect::<Vec<_>>(),
                "known_limitations": [],
                "security": {
                    "network": "none",
                    "install_scripts": "forbidden",
                    "write_scope": "job-staging-only"
                }
            });
            let manifest_bytes = serde_json::to_vec(&manifest).expect("manifest JSON");
            fs::write(pack_root.join("modelpack.json"), &manifest_bytes).expect("manifest");
            let manifest_sha256 = sha256(&manifest_bytes);
            let key_id = "fixture-stable-audio-3-small-sfx";
            fs::write(
                pack_root.join("modelpack.sig.json"),
                serde_json::to_vec(&json!({
                    "schema_version": 1,
                    "algorithm": "catalog-pinned-sha256-v1",
                    "key_id": key_id,
                    "signed_manifest_sha256": manifest_sha256
                }))
                .expect("signature JSON"),
            )
            .expect("signature");
            let model_path = pack_root.join("models/model.safetensors");
            let model_sha256 = sha256(&fs::read(&model_path).expect("model payload"));
            Self {
                root,
                portable_root,
                model_path,
                model_sha256,
                manifest_sha256: manifest_sha256.clone(),
                trust_catalog: BTreeMap::from([(key_id.to_owned(), manifest_sha256)]),
            }
        }

        fn runtime_paths(&self) -> RuntimePaths {
            RuntimePaths::resolve_with_explicit_inputs(
                &self.root.join("source"),
                Some(&self.portable_root.join("Timbre.exe")),
                None,
                None,
            )
            .expect("portable paths")
        }

        fn adapter(&self) -> StableAudio3SfxPlanningAdapter {
            let inspector = Arc::new(ModelRuntimeInspector::new(
                self.runtime_paths(),
                self.trust_catalog.clone(),
            ));
            let mut profile: StableAudio3PlanningProfileV1 =
                serde_json::from_str(PROFILE_JSON).expect("production profile shape");
            profile.model.model_artifact_sha256 = self.model_sha256.clone();
            profile.model.approved_manifest_sha256 = Some(self.manifest_sha256.clone());
            StableAudio3SfxPlanningAdapter::from_profile(inspector, profile)
                .expect("test-only manifest authority")
        }
    }

    impl Drop for ModelPackFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn valid_intent() -> SfxProductionIntentV1 {
        serde_json::from_str(VALID_INTENT).expect("valid production intent")
    }

    fn sha256(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn production_profile_separates_artifact_identity_and_has_no_invented_manifest_pin() {
        let adapter = StableAudio3SfxPlanningAdapter::new(Arc::new(UnusedResolver))
            .expect("frozen production profile");
        let overview = adapter.route_overview().expect("path-free route overview");
        assert_eq!(
            overview.availability,
            SfxProductionProviderAvailabilityV1::AvailableUnapproved
        );
        assert_eq!(
            overview.blocker_code.as_deref(),
            Some("SFX_PROVIDER_MANIFEST_UNAPPROVED")
        );
        assert_eq!(overview.categories.len(), 7);
        assert!(overview.categories.iter().all(|route| {
            route.status == SfxProviderCategoryRouteStatus::DiagnosticOnly
                && !route.qualification_granted
                && route.qualification_report_id.is_none()
                && route.qualification_report_sha256.is_none()
        }));
        let public = serde_json::to_string(&overview).expect("overview JSON");
        for private in [
            "private-python",
            "private-worker",
            "private-model",
            "steps",
            "cfg",
        ] {
            assert!(!public.contains(private), "{private}");
        }
        assert_eq!(
            adapter.profile_sha256,
            "04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2"
        );
        let error = adapter
            .plan_candidates(&valid_intent(), 2)
            .expect_err("unapproved release manifest must fail closed");
        assert_eq!(error.code, "SFX_PROVIDER_UNAVAILABLE");
        assert!(
            error
                .message
                .contains("no approved release ModelPack manifest")
        );

        let mut alias: Value = serde_json::from_str(PROFILE_JSON).expect("profile");
        alias["model"]["approved_manifest_sha256"] = json!(MODEL_ARTIFACT_SHA256);
        let error = StableAudio3SfxPlanningAdapter::from_profile_json(
            Arc::new(UnusedResolver),
            &serde_json::to_string(&alias).expect("JSON"),
        )
        .expect_err("model artifact hash must not be relabelled as a release manifest");
        assert_eq!(error.code, "SFX_PROVIDER_PROFILE_INVALID");
    }

    #[test]
    fn real_inspector_closes_manifest_payload_runtime_and_profile_identities() {
        let fixture = ModelPackFixture::new();
        assert_ne!(fixture.model_sha256, fixture.manifest_sha256);
        let adapter = fixture.adapter();
        let first = adapter
            .plan_candidates(&valid_intent(), 8)
            .expect("inspector-backed plan");
        let second = adapter
            .plan_candidates(&valid_intent(), 8)
            .expect("repeat inspector-backed plan");
        assert_eq!(first, second);
        assert_eq!(first.capability.model.sha256, fixture.model_sha256);
        assert_eq!(first.capability.model.revision, MODEL_REVISION);
        assert!(first.capability.category_routes.iter().all(|route| {
            route.status == SfxProviderCategoryRouteStatus::DiagnosticOnly
                && route.qualification_report_id.is_none()
                && route.qualification_report_sha256.is_none()
        }));
        let seeds = first
            .candidates
            .iter()
            .map(|candidate| {
                assert_eq!(candidate.runtime_settings.steps, 8);
                assert_eq!(candidate.runtime_settings.cfg_milli, 1000);
                assert_eq!(
                    candidate.prompt_plan.negative_prompt.status,
                    SfxPromptNegativeStatus::OmittedUnsupportedNoEffect
                );
                assert_eq!(candidate.prompt_plan.negative_prompt.text, None);
                candidate.prompt_plan.runtime_binding.seed
            })
            .collect::<HashSet<_>>();
        assert_eq!(seeds.len(), 8);

        fs::write(&fixture.model_path, b"tampered model").expect("tamper model fixture");
        let error = adapter
            .plan_candidates(&valid_intent(), 2)
            .expect_err("inspector must revalidate payload closure on every plan");
        assert_eq!(error.code, "SFX_PROVIDER_UNAVAILABLE");
    }

    #[test]
    fn worker_facing_prompts_truthfully_carry_space_and_loop_semantics() {
        let fixture = ModelPackFixture::new();
        let adapter = fixture.adapter();
        let non_loop = adapter
            .plan_candidates(&valid_intent(), 2)
            .expect("non-loop plan");
        for candidate in &non_loop.candidates {
            assert!(
                candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains("dry with only a very short refined room tail")
            );
            assert!(
                candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains("bounded non-loop event")
            );
        }

        let mut loop_intent = valid_intent();
        loop_intent.use_case = SfxUseCase::Loop;
        loop_intent.design.temporal.r#loop = true;
        loop_intent.validate().expect("loop intent");
        let loop_plan = adapter.plan_candidates(&loop_intent, 2).expect("loop plan");
        for candidate in &loop_plan.candidates {
            assert!(
                candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains("continuous seamless loop")
            );
            let translation = candidate
                .prompt_plan
                .capability_translations
                .iter()
                .find(|item| item.capability == SfxCapabilityTranslationKind::LoopContinuity)
                .expect("loop translation");
            assert!(
                translation
                    .provider_value
                    .contains("provider-facing positive caption")
            );
        }
        assert_ne!(
            non_loop.candidates[0].prompt_plan.compiled_positive_text,
            loop_plan.candidates[0].prompt_plan.compiled_positive_text
        );
    }

    #[test]
    fn all_categories_and_isolated_layer_remain_path_free_and_truthful() {
        let fixture = ModelPackFixture::new();
        let adapter = fixture.adapter();
        for (index, category) in [
            SfxCategory::Ui,
            SfxCategory::Action,
            SfxCategory::Skill,
            SfxCategory::Weapon,
            SfxCategory::Impact,
            SfxCategory::Foley,
            SfxCategory::Ambience,
        ]
        .into_iter()
        .enumerate()
        {
            let mut intent = valid_intent();
            intent.category = category;
            intent.intent_id = format!("sfx-intent-category-{index}");
            intent.event_key = format!("sfx.category.case-{index}");
            intent.design.source = format!("category {index} source");
            let draft = adapter.plan_candidates(&intent, 2).expect("category plan");
            assert!(draft.candidates.iter().all(|candidate| {
                candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains(&intent.design.source)
            }));
        }

        let mut layer = valid_intent();
        layer.use_case = SfxUseCase::IsolatedLayer;
        layer.layer_roles.truncate(1);
        layer.validate().expect("isolated layer intent");
        let layer_plan = adapter.plan_candidates(&layer, 2).expect("layer plan");
        assert!(layer_plan.candidates.iter().all(|candidate| {
            candidate.prompt_plan.strategy == SfxPromptStrategy::IsolatedLayer
                && candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains("not a finished effect")
                && candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains("close centered interface perspective")
                && candidate
                    .prompt_plan
                    .compiled_positive_text
                    .contains("dry with only a very short refined room tail")
        }));

        let wire = serde_json::to_string(&(
            &layer_plan.capability,
            layer_plan
                .candidates
                .iter()
                .map(|candidate| &candidate.prompt_plan)
                .collect::<Vec<_>>(),
        ))
        .expect("path-free projection");
        let fixture_root = fixture.root.to_string_lossy().to_string();
        for forbidden in [
            fixture_root.as_str(),
            "python.exe",
            "sfx_worker.py",
            "http://",
            "https://",
            "seed=",
            "steps=",
            "cfg=",
        ] {
            assert!(!wire.contains(forbidden), "projection leaked {forbidden}");
        }
    }

    struct NeverRunEngine {
        calls: AtomicUsize,
    }

    impl GenerationEnginePort for NeverRunEngine {
        fn run(
            &self,
            _request: GenerationEngineRequest,
            _progress: &mut dyn FnMut(EngineProgress),
            _cancel_token: &GenerationCancelToken,
        ) -> Result<GenerationEngineResult, GenerationEngineError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            panic!("diagnostic-only adapter must not dispatch")
        }
    }

    #[test]
    fn inspector_backed_adapter_is_route_unqualified_before_ledger_or_dispatch() {
        let fixture = ModelPackFixture::new();
        let document_path = fixture.root.join("project.json");
        let store = Arc::new(ProjectDocumentStore::new(&document_path));
        let engine = Arc::new(NeverRunEngine {
            calls: AtomicUsize::new(0),
        });
        let generation = GenerationService::new_for_tests_without_model_runtime_admission(
            engine.clone(),
            fixture.root.join("outputs"),
            store,
        )
        .expect("generation service");
        let entry = SfxProductionEntryService::new(generation, Arc::new(fixture.adapter()));
        let request: SfxProductionRequestV1 =
            serde_json::from_str(VALID_REQUEST).expect("production request");
        let error = entry
            .submit(request)
            .expect_err("truthful unqualified route");
        assert_eq!(error.code, SfxProductionEntryErrorCode::RouteUnqualified);
        assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
        let document = fs::read_to_string(&document_path).expect("project document");
        assert!(!document.contains("timbre.generation"));
    }

    #[test]
    fn fifty_inspector_backed_plans_are_byte_stable_and_side_effect_free() {
        let fixture = ModelPackFixture::new();
        let adapter = Arc::new(fixture.adapter());
        let barrier = Arc::new(Barrier::new(50));
        let threads = (0..50)
            .map(|_| {
                let adapter = Arc::clone(&adapter);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    let plan = adapter.plan_candidates(&valid_intent(), 8).expect("plan");
                    serde_json::to_vec(&(
                        &plan.capability,
                        plan.candidates
                            .iter()
                            .map(|candidate| (&candidate.prompt_plan, &candidate.runtime_settings))
                            .collect::<Vec<_>>(),
                    ))
                    .expect("stable observation")
                })
            })
            .collect::<Vec<_>>();
        let outputs = threads
            .into_iter()
            .map(|handle| handle.join().expect("thread"))
            .collect::<Vec<_>>();
        assert!(outputs.windows(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn strict_profile_decode_and_semantic_tamper_fail_closed() {
        StableAudio3SfxPlanningAdapter::new(Arc::new(UnusedResolver)).expect("frozen profile");

        for mutate in [
            |value: &mut Value| value["credential"] = json!("secret"),
            |value: &mut Value| {
                value["category_routes"][0]["status"] = json!("source_development_qualified")
            },
            |value: &mut Value| value["model"]["model_artifact_sha256"] = json!("f".repeat(64)),
        ] {
            let mut changed: Value = serde_json::from_str(PROFILE_JSON).expect("profile");
            mutate(&mut changed);
            let error = StableAudio3SfxPlanningAdapter::from_profile_json(
                Arc::new(UnusedResolver),
                &serde_json::to_string(&changed).expect("JSON"),
            )
            .expect_err("profile tamper");
            assert_eq!(error.code, "SFX_PROVIDER_PROFILE_INVALID");
        }
    }

    #[test]
    fn seed_schedule_binds_policy_intent_capability_and_index() {
        let base = derive_unique_seeds("policy-v1", &"a".repeat(64), &"b".repeat(64), 8)
            .expect("base seeds");
        assert_eq!(base.iter().copied().collect::<HashSet<_>>().len(), 8);
        assert_ne!(
            base,
            derive_unique_seeds("policy-v2", &"a".repeat(64), &"b".repeat(64), 8)
                .expect("policy seeds")
        );
        assert_ne!(
            base,
            derive_unique_seeds("policy-v1", &"c".repeat(64), &"b".repeat(64), 8)
                .expect("intent seeds")
        );
        assert_ne!(
            base,
            derive_unique_seeds("policy-v1", &"a".repeat(64), &"d".repeat(64), 8)
                .expect("capability seeds")
        );
    }
}
