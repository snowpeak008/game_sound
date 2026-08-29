use timbre_application::{
    ArrangementRouteAssessmentV1, ArrangementRouteComponentEvidenceStateV1,
    ArrangementRouteComponentV1, ArrangementRouteDependencySnapshotV1, ArrangementRouteId,
    ArrangementRouteRequestV1, ArrangementRouteStatus, DensityProfileId, ProductMode,
    QualityPolicy, ReferenceScope, RenderScope, StyleProfileId, VocalDelivery,
    VocalForegroundPriority, VocalPerformance, VocalPresence, canonical_sha256,
    resolve_arrangement_route_v1,
};

fn candidate_request() -> ArrangementRouteRequestV1 {
    ArrangementRouteRequestV1::new(
        ProductMode::Expert,
        StyleProfileId::MainstreamPopBalancedV1,
        QualityPolicy::CandidateOnly,
        RenderScope::FullSong,
        DensityProfileId::BalancedV1,
        false,
        ReferenceScope::None,
    )
    .expect("frozen Expert candidate request")
}

fn runtime(components: &[ArrangementRouteComponentV1]) -> ArrangementRouteDependencySnapshotV1 {
    ArrangementRouteDependencySnapshotV1::new(
        "acestep-1.5-music",
        "1.0.0",
        "a".repeat(64),
        components.iter().copied(),
    )
    .expect("bounded dependency snapshot")
}

#[test]
fn only_closed_expert_single_mix_candidate_is_ready() {
    let assessment = resolve_arrangement_route_v1(
        &candidate_request(),
        &runtime(&[ArrangementRouteComponentV1::AceSingleMixRuntime]),
    );

    assert_eq!(
        assessment.route_id,
        ArrangementRouteId::AceSingleMixCandidateV1
    );
    assert_eq!(assessment.status, ArrangementRouteStatus::Ready);
    assert!(assessment.candidate_only);
    assert!(!assessment.guarded_verified);
    assert_eq!(
        assessment.supported_reference_scopes,
        vec![ReferenceScope::None]
    );
    assert!(assessment.blockers.is_empty());
}

#[test]
fn lm_thinking_is_blocked_without_explicit_lm_component_evidence() {
    let mut request = candidate_request();
    request.lm_thinking = true;

    let blocked = resolve_arrangement_route_v1(
        &request,
        &runtime(&[ArrangementRouteComponentV1::AceSingleMixRuntime]),
    );
    assert_eq!(blocked.status, ArrangementRouteStatus::Blocked);
    assert_eq!(
        blocked.route_id,
        ArrangementRouteId::AceSingleMixCandidateV1
    );
    assert!(
        blocked
            .blockers
            .iter()
            .any(|blocker| blocker.code.as_str() == "ROUTE_COMPONENT_MISSING")
    );
}

#[test]
fn guarded_section_layer_and_non_none_reference_are_never_borrowed_from_single_mix() {
    let rich_runtime = runtime(&[
        ArrangementRouteComponentV1::AceSingleMixRuntime,
        ArrangementRouteComponentV1::AceTurbo,
        ArrangementRouteComponentV1::AceBase,
        ArrangementRouteComponentV1::StemSeparation,
        ArrangementRouteComponentV1::SupportLayerV1,
    ]);

    let mut guarded = candidate_request();
    guarded.quality_policy = QualityPolicy::ArrangementGuarded;
    let guarded = resolve_arrangement_route_v1(&guarded, &rich_runtime);
    assert_eq!(
        guarded.route_id,
        ArrangementRouteId::PopularMusicArrangerGuardedFullSongV1
    );
    assert_eq!(guarded.status, ArrangementRouteStatus::Blocked);
    assert!(!guarded.guarded_verified);

    let mut section = candidate_request();
    section.render_scope = RenderScope::Section;
    let section = resolve_arrangement_route_v1(&section, &rich_runtime);
    assert_eq!(section.route_id, ArrangementRouteId::AceSectionCandidateV1);
    assert_eq!(section.status, ArrangementRouteStatus::Blocked);

    let mut layer = candidate_request();
    layer.render_scope = RenderScope::Layer;
    let layer = resolve_arrangement_route_v1(&layer, &rich_runtime);
    assert_eq!(layer.route_id, ArrangementRouteId::AceLayerCandidateV1);
    assert_eq!(layer.status, ArrangementRouteStatus::Blocked);

    let mut timbre_reference = candidate_request();
    timbre_reference.reference_scope = ReferenceScope::TimbreOnly;
    let timbre_reference = resolve_arrangement_route_v1(&timbre_reference, &rich_runtime);
    assert_eq!(timbre_reference.status, ArrangementRouteStatus::Blocked);
    assert!(
        timbre_reference
            .blockers
            .iter()
            .any(|blocker| blocker.code.as_str() == "REFERENCE_ROUTE_UNSUPPORTED")
    );
}

#[test]
fn generic_single_mix_runtime_does_not_infer_named_variants_or_isolation() {
    let generic = runtime(&[ArrangementRouteComponentV1::AceSingleMixRuntime]);
    let ready = resolve_arrangement_route_v1(&candidate_request(), &generic);
    assert_eq!(ready.status, ArrangementRouteStatus::Ready);
    assert!(ready.limitations.iter().any(|limitation| {
        limitation.code.as_str() == "MODEL_VARIANT_EVIDENCE_UNVERIFIED"
            && limitation.guidance.contains("Turbo, Base, LM")
    }));
    assert_eq!(
        ready
            .component_evidence()
            .iter()
            .find(|evidence| evidence.component == ArrangementRouteComponentV1::AceTurbo)
            .expect("explicit turbo evidence axis")
            .state,
        ArrangementRouteComponentEvidenceStateV1::Unverified,
        "a generic ACE runtime may not be reverse-inferred into a Turbo component"
    );

    // These independently declared axes still cannot manufacture an arranger, a scoped
    // reference route, or LM evidence. The production inspector never asserts them from a
    // directory name, model-root path, engine/task label, or historical successful run.
    let overdeclared = runtime(&[
        ArrangementRouteComponentV1::AceSingleMixRuntime,
        ArrangementRouteComponentV1::AceTurbo,
        ArrangementRouteComponentV1::AceBase,
        ArrangementRouteComponentV1::StemSeparation,
        ArrangementRouteComponentV1::SupportLayerV1,
    ]);
    let mut lm = candidate_request();
    lm.lm_thinking = true;
    assert_eq!(
        resolve_arrangement_route_v1(&lm, &overdeclared).status,
        ArrangementRouteStatus::Blocked
    );
    let mut reference = candidate_request();
    reference.reference_scope = ReferenceScope::TimbreOnly;
    assert_eq!(
        resolve_arrangement_route_v1(&reference, &overdeclared).status,
        ArrangementRouteStatus::Blocked
    );
}

#[test]
fn route_assessment_validator_rejects_a_forged_ready_component_closure() {
    let request = candidate_request();
    let assessment = resolve_arrangement_route_v1(
        &request,
        &runtime(&[ArrangementRouteComponentV1::AceSingleMixRuntime]),
    );
    assert_eq!(assessment.status, ArrangementRouteStatus::Ready);

    let encoded = serde_json::to_value(&assessment).expect("serializable assessment");
    let valid: ArrangementRouteAssessmentV1 =
        serde_json::from_value(encoded.clone()).expect("validator-closed assessment shape");
    valid
        .validate_against_request(&request)
        .expect("pure resolver output closes exactly");

    // The durable assessment must never treat its self-reported evidence or a hash-shaped
    // fingerprint as authority. The only mutable serialized source is the bounded dependency
    // snapshot; semantic validation must recompute the full projection from it.
    let mut evidence_downgraded = encoded.clone();
    let evidence = evidence_downgraded["dependency_snapshot"]["component_evidence"]
        .as_array_mut()
        .expect("complete component evidence");
    let required_axis = evidence
        .iter_mut()
        .find(|entry| entry["component"] == "ace_single_mix_runtime")
        .expect("required component axis");
    required_axis["state"] = serde_json::json!("unverified");
    evidence_downgraded["dependency_fingerprint_sha256"] =
        serde_json::Value::String("f".repeat(64));

    let forged: ArrangementRouteAssessmentV1 =
        serde_json::from_value(evidence_downgraded).expect("bounded forged assessment shape");
    assert!(
        forged.validate_against_request(&request).is_err(),
        "a ready assessment must be the exact pure projection of request plus dependency closure"
    );

    let mut coordinated = encoded.clone();
    coordinated["status"] = serde_json::json!("blocked");
    coordinated["candidate_only"] = serde_json::json!(false);
    coordinated["supported_reference_scopes"] = serde_json::json!([]);
    coordinated["limitations"] = serde_json::json!([]);
    coordinated["blockers"] = serde_json::json!([{
        "code": "REFERENCE_ROUTE_UNSUPPORTED",
        "guidance": "coordinated forged route facts",
    }]);
    let coordinated: ArrangementRouteAssessmentV1 =
        serde_json::from_value(coordinated).expect("well-shaped coordinated forgery");
    assert!(
        coordinated.validate_against_request(&request).is_err(),
        "status, scope, limitation, blocker, and candidate flags are derived rather than trusted"
    );

    let mut old_five_axis = encoded.clone();
    old_five_axis["dependency_snapshot"]["component_evidence"]
        .as_array_mut()
        .expect("six component axes")
        .retain(|entry| entry["component"] != "ace_turbo");
    let old_five_axis: ArrangementRouteAssessmentV1 =
        serde_json::from_value(old_five_axis).expect("legacy shape still reaches semantic guard");
    assert!(
        old_five_axis.validate_against_request(&request).is_err(),
        "a legacy five-axis dependency snapshot must fail closed"
    );

    let mut unknown_snapshot = encoded.clone();
    unknown_snapshot["dependency_snapshot"]["forged_authority"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<ArrangementRouteAssessmentV1>(unknown_snapshot).is_err(),
        "dependency snapshot must reject unknown authority fields"
    );
    let mut missing_snapshot = encoded;
    missing_snapshot
        .as_object_mut()
        .expect("assessment object")
        .remove("dependency_snapshot");
    assert!(
        serde_json::from_value::<ArrangementRouteAssessmentV1>(missing_snapshot).is_err(),
        "an assessment cannot silently default a missing dependency snapshot"
    );
}

#[test]
fn canonical_schema_fixture_fingerprint_is_the_real_rust_pure_projection() {
    let mut request = candidate_request();
    request.lm_thinking = true;
    request.vocal_performance = VocalPerformance {
        presence: VocalPresence::LeadVocal,
        delivery: Some(VocalDelivery::Restrained),
        foreground_priority: VocalForegroundPriority::High,
    };
    let dependencies = ArrangementRouteDependencySnapshotV1::new(
        "test-arrangement-pack",
        "1.0.0",
        "a".repeat(64),
        [
            ArrangementRouteComponentV1::AceSingleMixRuntime,
            ArrangementRouteComponentV1::AceLm17B,
        ],
    )
    .expect("fixture dependency closure");
    let assessment = resolve_arrangement_route_v1(&request, &dependencies);
    assessment
        .validate_against_request(&request)
        .expect("fixture must be an exact Rust pure projection");
    assert_eq!(
        assessment.dependency_fingerprint_sha256,
        "d9afb7af5523169fba4ef92a61c876adaf1cd6fa8b25630324db87a5f31b024a"
    );
}

#[test]
fn canonical_schema_fixture_none_reference_identity_matches_rust_hashing() {
    assert_eq!(
        canonical_sha256(&serde_json::json!({
            "project_id": "ac30e08e-dc91-41ec-a72c-b873b614f9d5",
            "scope": "none",
        }))
        .expect("canonical reference identity"),
        "5276b5ff17fa79da33d9374a5407ce9c7a13bb6fb70472f4d8da7bd9789e84ae"
    );
}
