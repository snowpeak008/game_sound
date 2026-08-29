use timbre_application::{
    SystemInteractionAtomicActionCandidateRenderer, SystemInteractionCandidatePipeline,
    SystemInteractionEventScoreV1, SystemInteractionScoreDrivenRendererPort,
};

fn clean_anchor() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
    ))
    .expect("accepted clean-digital anchor score")
}

fn dry_anchor() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-anchor.v1.json"
    ))
    .expect("accepted dry-tactile anchor score")
}

fn candidate(name: &str) -> SystemInteractionEventScoreV1 {
    let json = match name {
        "data_register" => include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-data-register.v1.json"
        ),
        "checksum_settle" => include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-checksum-settle.v1.json"
        ),
        "muted_contact" => include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-muted-contact.v1.json"
        ),
        "latch_commit" => include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-latch-commit.v1.json"
        ),
        _ => unreachable!(),
    };
    SystemInteractionEventScoreV1::parse_json(json).expect("atomic action candidate score")
}

#[test]
fn batch66_render_regression_is_byte_stable_but_current_ontology_blocks_review() {
    let renderer = SystemInteractionAtomicActionCandidateRenderer;
    for (name, anchor) in [
        ("data_register", clean_anchor()),
        ("checksum_settle", clean_anchor()),
        ("muted_contact", dry_anchor()),
        ("latch_commit", dry_anchor()),
    ] {
        let score = candidate(name);
        let outcome = SystemInteractionCandidatePipeline::new(renderer)
            .execute(&anchor, &score)
            .expect("current ontology-blocked atomic action pipeline");
        assert!(!outcome.receipt().passed);
        assert!(!outcome.receipt().review_pack_allowed);
        assert!(
            outcome
                .receipt()
                .error_codes
                .iter()
                .any(|code| { code == "action_ontology_forbidden_internal_phase" })
        );
        assert!(outcome.into_review_candidate().is_err());

        let first = renderer
            .render_score(&score)
            .expect("historical regression render one");
        let second = renderer
            .render_score(&score)
            .expect("historical regression render two");
        assert_eq!(
            first.wav_bytes, second.wav_bytes,
            "{name} regression drifted"
        );
    }
}

#[test]
fn exact_renderer_rejects_phase_slicing_and_relabelled_scores() {
    let renderer = SystemInteractionAtomicActionCandidateRenderer;

    let mut sliced = candidate("muted_contact");
    sliced.phases[0].duration_ms = 14;
    assert!(renderer.render_score(&sliced).is_err());

    let mut relabelled = candidate("data_register");
    relabelled.event_id = "checksum_settle".to_owned();
    assert!(renderer.render_score(&relabelled).is_err());

    let mut compound = candidate("latch_commit");
    compound.phases.push(compound.phases[0].clone());
    assert!(renderer.render_score(&compound).is_err());
}
