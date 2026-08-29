//! Durable bridge from the Batch 1/2 arrangement outbox to the existing local generation queue.
//!
//! This adapter is intentionally the only place that projects the persisted v2 execution fact
//! set onto the older ACE engine parameter shape.  It never reads desktop/MCP state and uses the
//! persisted candidate submission identity plus fingerprint for GenerationService idempotency.

use std::sync::Arc;

use timbre_application::{
    ArtifactDeliveryRequest, GenerationError, GenerationService,
    MusicArrangementDeliveryAdmissionError, MusicArrangementDeliveryAdmissionPort,
    MusicArrangementDispatchError, MusicArrangementDispatchReceiptV1,
    MusicArrangementDispatcherPort, MusicArrangementExecutionProjectionV1,
    MusicArrangementOrchestrationContextV1, MusicGenerationParams, MusicJobSubmission, ProductMode,
    QualityPolicy, RenderScope,
};

use crate::artifact_delivery::FilesystemArtifactDelivery;

/// The durable dispatcher adapter used by desktop and MCP production composition.
#[derive(Debug, Clone)]
pub struct GenerationServiceMusicArrangementDispatcher {
    generation_service: GenerationService,
}

impl GenerationServiceMusicArrangementDispatcher {
    #[must_use]
    pub fn new(generation_service: GenerationService) -> Self {
        Self { generation_service }
    }
}

impl MusicArrangementDispatcherPort for GenerationServiceMusicArrangementDispatcher {
    fn ensure_enqueued(
        &self,
        submission: &timbre_application::InternalMusicSubmissionV1,
        submission_fingerprint_sha256: &str,
    ) -> Result<MusicArrangementDispatchReceiptV1, MusicArrangementDispatchError> {
        let projection = submission.execution_projection();
        let params = legacy_ace_params(&projection)?;
        let context = projection.orchestration_context.as_ref();
        let job_id = self
            .generation_service
            .submit_arranged_music(
                MusicJobSubmission {
                    // The candidate submission identity is durable and stable across restarts. The
                    // transport request_id remains separately embedded in the projection.
                    request_id: projection.submission_id.clone(),
                    payload_fingerprint: Some(submission_fingerprint_sha256.to_owned()),
                    workflow_id: context
                        .and_then(MusicArrangementOrchestrationContextV1::workflow_id)
                        .map(str::to_owned),
                    params,
                    delivery: context.and_then(
                        MusicArrangementOrchestrationContextV1::artifact_delivery_request,
                    ),
                },
                &projection.submission_id,
                submission_fingerprint_sha256,
            )
            .map_err(map_generation_error)?;
        MusicArrangementDispatchReceiptV1::new(
            projection.submission_id,
            submission_fingerprint_sha256,
            job_id.as_str(),
        )
    }

    fn retry_pre_spawn_failure(
        &self,
        submission: &timbre_application::InternalMusicSubmissionV1,
        submission_fingerprint_sha256: &str,
    ) -> Result<Option<MusicArrangementDispatchReceiptV1>, MusicArrangementDispatchError> {
        let projection = submission.execution_projection();
        let params = legacy_ace_params(&projection)?;
        let context = projection.orchestration_context.as_ref();
        let Some(job_id) = self
            .generation_service
            .retry_arranged_music(
                MusicJobSubmission {
                    request_id: projection.submission_id.clone(),
                    payload_fingerprint: Some(submission_fingerprint_sha256.to_owned()),
                    workflow_id: context
                        .and_then(MusicArrangementOrchestrationContextV1::workflow_id)
                        .map(str::to_owned),
                    params,
                    delivery: context.and_then(
                        MusicArrangementOrchestrationContextV1::artifact_delivery_request,
                    ),
                },
                &projection.submission_id,
                submission_fingerprint_sha256,
            )
            .map_err(map_generation_error)?
        else {
            return Ok(None);
        };
        MusicArrangementDispatchReceiptV1::new(
            projection.submission_id,
            submission_fingerprint_sha256,
            job_id.as_str(),
        )
        .map(Some)
    }
}

/// Converts only a fully persisted execution projection.  The route is checked again as a
/// defense-in-depth boundary; normal product requests are rejected by the entry facade before
/// the pending arrangement CAS and therefore never reach this function when unsupported.
fn legacy_ace_params(
    projection: &MusicArrangementExecutionProjectionV1,
) -> Result<MusicGenerationParams, MusicArrangementDispatchError> {
    if projection.product_mode != ProductMode::Expert
        || projection.quality_policy != QualityPolicy::CandidateOnly
        || projection.render_scope != RenderScope::FullSong
    {
        return Err(MusicArrangementDispatchError::new(
            "legacy ACE adapter refuses every route except Expert candidate_only full_song",
        ));
    }
    let frames_per_second = 48_000_u64;
    if projection.duration_frames == 0
        || projection.duration_frames % frames_per_second != 0
        || projection.duration_frames / frames_per_second > 600
    {
        return Err(MusicArrangementDispatchError::new(
            "legacy ACE adapter requires an integral 1..=600 second 48 kHz duration",
        ));
    }

    let controls = &projection.resolved_render_controls;
    // ACE's old public shape has only a numerator `structure`. The complete time signature,
    // advanced controls, vocal intent, section projection and plan hash remain in `projection`
    // and in the durable arrangement fingerprint; they are intentionally not erased or inferred.
    let lyrics = match (&projection.lyrics, projection.instrumental) {
        (Some(lyrics), _) if !lyrics.trim().is_empty() => lyrics.clone(),
        // The legacy ACE parameter validator requires a non-empty lyrics field even for an
        // instrumental render.  The durable v2 fact remains `None`; this sentinel exists only
        // in the one-way engine projection and must never be persisted back into the request.
        (_, true) => "[Instrumental]".to_owned(),
        // A vocal projection without actual lyric text is invalid durable state.  Do not turn
        // that corruption into an instrumental sentinel: a vocal worker must retain lyrics.
        _ => {
            return Err(MusicArrangementDispatchError::new(
                "legacy ACE adapter refuses a vocal projection without non-empty lyrics",
            ));
        }
    };

    Ok(MusicGenerationParams {
        prompt: projection.prompt.clone(),
        lyrics,
        instrumental: projection.instrumental,
        duration_seconds: (projection.duration_frames / frames_per_second) as f64,
        seed: projection.seed,
        steps: u32::from(controls.steps),
        guidance: f64::from(controls.guidance_milli) / 1_000.0,
        bpm: Some(controls.bpm),
        key: controls.key_signature.canonical_text(),
        structure: controls.time_signature.numerator.to_string(),
        instrument_layer: None,
        lm_thinking: controls.lm_thinking,
    })
}

fn map_generation_error(error: GenerationError) -> MusicArrangementDispatchError {
    match error {
        GenerationError::RequestConflict(request_id) => {
            MusicArrangementDispatchError::identity_fingerprint_conflict(format!(
                "generation ledger already binds candidate submission to another payload: {request_id}"
            ))
        }
        error => MusicArrangementDispatchError::new(error.to_string()),
    }
}

/// Delivery admission backed by the exact `FilesystemArtifactDelivery` instance installed in the
/// production GenerationService. It consults that instance on every admission rather than trusting
/// a caller-supplied root string or an unrelated cached map.
#[derive(Debug, Clone)]
pub struct RegisteredMusicArrangementDeliveryAdmission {
    delivery: Arc<FilesystemArtifactDelivery>,
}

impl RegisteredMusicArrangementDeliveryAdmission {
    #[must_use]
    pub fn new(delivery: Arc<FilesystemArtifactDelivery>) -> Self {
        Self { delivery }
    }
}

impl MusicArrangementDeliveryAdmissionPort for RegisteredMusicArrangementDeliveryAdmission {
    fn admit(
        &self,
        context: Option<&MusicArrangementOrchestrationContextV1>,
    ) -> Result<(), MusicArrangementDeliveryAdmissionError> {
        let Some(delivery) = context.and_then(MusicArrangementOrchestrationContextV1::delivery)
        else {
            return Ok(());
        };
        // The context constructor/entry facade validates the safe relative WAV shape. Repeat the
        // conversion's legacy validator here so a malformed manually created context cannot be
        // admitted merely because its root happens to exist.
        let request: ArtifactDeliveryRequest = delivery.artifact_delivery_request();
        request.validate().map_err(|error| {
            MusicArrangementDeliveryAdmissionError::InvalidContext(error.to_string())
        })?;
        if self
            .delivery
            .root_ids()
            .iter()
            .any(|root_id| root_id == delivery.root_id())
        {
            Ok(())
        } else {
            Err(MusicArrangementDeliveryAdmissionError::RootNotRegistered(
                delivery.root_id().to_owned(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::Arc,
        sync::atomic::{AtomicU64, Ordering},
    };

    use serde_json::json;
    use timbre_application::{
        ArrangementIntentRef, ArrangementRouteComponentV1, ArrangementRouteDependencySnapshotV1,
        ArrangementRouteRequestV1, DensityProfileId, KeyMode, KeySignature,
        MusicArrangementDeliveryAdmissionPort, MusicArrangementDeliveryConflictPolicyV1,
        MusicArrangementDeliveryV1, MusicArrangementExecutionProjectionV1,
        MusicArrangementOrchestrationContextV1, MusicExecutionAdmissionV1, ProductMode,
        QualityPolicy, ReferenceScope, ReferenceUseSnapshotV1, ResolvedRenderControlsV1,
        SectionArrangementPlanV1, StyleProfileId, TimeSignature, Tonic, VocalForegroundPriority,
        VocalPerformance, VocalPresence, resolve_arrangement_route_v1,
    };

    use super::{RegisteredMusicArrangementDeliveryAdmission, legacy_ace_params};
    use crate::artifact_delivery::FilesystemArtifactDelivery;

    static DELIVERY_ADMISSION_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    /// This adapter test needs a full, validator-closed private snapshot because the public
    /// projection is intentionally no longer constructible without one. It is not production
    /// evidence and never reaches desktop/MCP composition.
    fn test_execution_admission(instrumental: bool) -> MusicExecutionAdmissionV1 {
        let request = ArrangementRouteRequestV1::new(
            ProductMode::Expert,
            StyleProfileId::RockBalancedV1,
            QualityPolicy::CandidateOnly,
            timbre_application::RenderScope::FullSong,
            DensityProfileId::BalancedV1,
            !instrumental,
            ReferenceScope::None,
        )
        .expect("test route request");
        let dependencies = ArrangementRouteDependencySnapshotV1::new(
            "test-arrangement-pack",
            "1.0.0",
            "a".repeat(64),
            [
                ArrangementRouteComponentV1::AceSingleMixRuntime,
                ArrangementRouteComponentV1::AceLm17B,
            ],
        )
        .expect("test route dependencies");
        let admission = MusicExecutionAdmissionV1 {
            schema_version: "1.0.0".to_owned(),
            route_assessment: resolve_arrangement_route_v1(&request, &dependencies),
            reference_snapshot: ReferenceUseSnapshotV1 {
                schema_version: "1.0.0".to_owned(),
                scope: ReferenceScope::None,
                asset_id: None,
                rights_record_id: None,
                media_sha256: None,
                review_fingerprint_sha256: None,
                project_mapping_fingerprint_sha256: "b".repeat(64),
                project_revision: 1,
            },
        };
        admission
            .validate_against(&request)
            .expect("validator-closed test execution admission");
        admission
    }

    fn projection(
        instrumental: bool,
        lyrics: Option<&str>,
    ) -> MusicArrangementExecutionProjectionV1 {
        MusicArrangementExecutionProjectionV1 {
            schema_version: "1.0.0".to_owned(),
            submission_id: "music-candidate-0123456789abcdef".to_owned(),
            request_id: "music-request-v2-0123456789abcdef".to_owned(),
            candidate_id: "music-candidate-0123456789abcdef".to_owned(),
            seed: 7,
            prompt: "instrumental test arrangement".to_owned(),
            lyrics: lyrics.map(str::to_owned),
            instrumental,
            duration_frames: 480_000,
            product_mode: ProductMode::Expert,
            style_profile_id: StyleProfileId::RockBalancedV1,
            quality_policy: QualityPolicy::CandidateOnly,
            render_scope: timbre_application::RenderScope::FullSong,
            render_target: None,
            density_profile_id: DensityProfileId::BalancedV1,
            vocal_performance: VocalPerformance {
                presence: if instrumental {
                    VocalPresence::Instrumental
                } else {
                    VocalPresence::LeadVocal
                },
                delivery: None,
                foreground_priority: if instrumental {
                    VocalForegroundPriority::None
                } else {
                    VocalForegroundPriority::High
                },
            },
            advanced_controls: None,
            resolved_render_controls: ResolvedRenderControlsV1 {
                schema_version: "1.0.0".to_owned(),
                steps: 64,
                guidance_milli: 8_000,
                bpm: 112,
                key_signature: KeySignature {
                    tonic: Tonic::C,
                    mode: KeyMode::Major,
                },
                time_signature: TimeSignature {
                    numerator: 4,
                    denominator: 4,
                },
                lm_thinking: !instrumental,
                instrumental,
            },
            section_arrangement_plan: SectionArrangementPlanV1 {
                schema_version: "1.0.0".to_owned(),
                plan_id: "section-arrangement-0123456789abcdef".to_owned(),
                arrangement_intent_ref: ArrangementIntentRef {
                    intent_id: "arrangement-intent-0123456789abcdef".to_owned(),
                    canonical_sha256: "a".repeat(64),
                },
                compiler_version: "popular-music-arranger-v1".to_owned(),
                sample_rate_hz: 48_000,
                sections: Vec::new(),
            },
            arrangement_plan_sha256: "b".repeat(64),
            expert_draft_fingerprint_sha256: None,
            resolved_prompt_provider_id: None,
            orchestration_context: None,
            execution_admission: test_execution_admission(instrumental),
        }
    }

    #[test]
    fn instrumental_null_lyrics_use_a_legacy_only_sentinel_without_mutating_v2_projection() {
        let projection = projection(true, None);
        let persisted_before = serde_json::to_value(&projection).expect("projection JSON");

        let params = legacy_ace_params(&projection).expect("instrumental legacy projection");

        assert!(params.instrumental);
        assert_eq!(params.lyrics, "[Instrumental]");
        // The engine derives use_cot_lyrics from this explicit instrumental flag.  The v2
        // envelope/fingerprint input remains null before and after legacy projection.
        assert_eq!(persisted_before["lyrics"], json!(null));
        assert_eq!(
            serde_json::to_value(&projection).expect("projection remains immutable"),
            persisted_before
        );
    }

    #[test]
    fn legacy_instrumental_sentinel_is_never_substituted_for_a_vocal_projection() {
        let missing_vocal_lyrics = projection(false, None);
        assert!(legacy_ace_params(&missing_vocal_lyrics).is_err());

        let vocal = projection(false, Some("[Verse] actual vocal line"));
        let params = legacy_ace_params(&vocal).expect("vocal legacy projection");
        assert!(!params.instrumental);
        assert_eq!(params.lyrics, "[Verse] actual vocal line");
        assert_ne!(params.lyrics, "[Instrumental]");
    }

    #[test]
    fn delivery_admission_queries_the_same_registered_root_authority_as_generation() {
        let root = std::env::temp_dir().join(format!(
            "timbre-arrangement-delivery-admission-{}-{}",
            std::process::id(),
            DELIVERY_ADMISSION_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        ));
        let filesystem_delivery = Arc::new(
            FilesystemArtifactDelivery::single("registered-root", &root)
                .expect("create exact generation delivery authority"),
        );
        let admission = RegisteredMusicArrangementDeliveryAdmission::new(filesystem_delivery);
        let registered = MusicArrangementOrchestrationContextV1::new(
            Some("workflow-001".to_owned()),
            Some(
                MusicArrangementDeliveryV1::new(
                    "registered-root",
                    "candidates/rock.wav",
                    MusicArrangementDeliveryConflictPolicyV1::Fail,
                )
                .expect("strict registered delivery context"),
            ),
        )
        .expect("strict orchestration context");
        admission
            .admit(Some(&registered))
            .expect("same registered FilesystemArtifactDelivery root is admitted");

        let unknown = MusicArrangementOrchestrationContextV1::new(
            Some("workflow-001".to_owned()),
            Some(
                MusicArrangementDeliveryV1::new(
                    "lexically-valid-but-unregistered",
                    "candidates/rock.wav",
                    MusicArrangementDeliveryConflictPolicyV1::Fail,
                )
                .expect("strict but unknown context"),
            ),
        )
        .expect("strict orchestration context");
        assert_eq!(
            admission
                .admit(Some(&unknown))
                .expect_err("a valid root string alone cannot grant delivery authority")
                .stable_code(),
            "ARTIFACT_DELIVERY_ROOT_UNKNOWN"
        );

        fs::remove_dir_all(root).expect("remove owned delivery-admission test root");
    }
}
