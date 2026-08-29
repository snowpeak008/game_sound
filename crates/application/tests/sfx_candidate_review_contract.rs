use timbre_application::{
    SfxBlindReviewPackageV1, SfxHumanReviewSubmissionV1, SfxTechnicalQaPolicyV1,
    ValidatedProjectDocument,
};
use timbre_domain::{ExtensionValue, ProjectDocument, ProjectId};

const POLICY: &str = include_str!("../../../tests/fixtures/sfx/sfx-technical-qa-policy.v1.json");
const EXTENSION: &str =
    include_str!("../../../tests/fixtures/sfx/sfx-candidate-review-extension.v1.json");
const BLIND_PACKAGE: &str =
    include_str!("../../../tests/fixtures/sfx/sfx-blind-review-package.v1.json");
const HUMAN_SUBMISSION: &str =
    include_str!("../../../tests/fixtures/sfx/sfx-human-review-submission.v1.json");

#[test]
fn batch3_canonical_fixtures_decode_strictly_and_policy_hash_matches_node_oracle() {
    let policy: SfxTechnicalQaPolicyV1 = serde_json::from_str(POLICY).expect("policy fixture");
    policy.validate().expect("policy validator");
    assert_eq!(
        policy.sha256().expect("policy hash"),
        "9c79700e8942642f8685d6af5868faf6165c14ff377c8776d79eb32cf75bc815"
    );
    serde_json::from_str::<SfxBlindReviewPackageV1>(BLIND_PACKAGE).expect("blind package fixture");
    serde_json::from_str::<SfxHumanReviewSubmissionV1>(HUMAN_SUBMISSION)
        .expect("human submission fixture");

    let mut document = ProjectDocument::empty(
        ProjectId::parse("550e8400-e29b-41d4-a716-446655440002").expect("project id"),
        "Batch 3 fixture validation",
        "2026-08-15T00:00:00Z",
    )
    .expect("project");
    let extension: ExtensionValue = serde_json::from_str(EXTENSION).expect("extension fixture");
    document
        .set_extension("timbre.sfx-review", extension, "2026-08-15T00:00:01Z")
        .expect("extension");
    ValidatedProjectDocument::new(document).expect("known extension validator");
}

#[test]
fn future_unknown_and_legacy_payloads_do_not_cross_the_rust_boundary() {
    let mut future: serde_json::Value = serde_json::from_str(EXTENSION).expect("extension");
    future["schemaVersion"] = serde_json::json!("2.0.0");
    assert_project_extension_rejected(future);

    let mut unknown: serde_json::Value = serde_json::from_str(EXTENSION).expect("extension");
    unknown["injected"] = serde_json::json!(true);
    assert_project_extension_rejected(unknown);

    let legacy: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/sfx/sfx-production-request.valid.v1.json"
    ))
    .expect("legacy request");
    assert_project_extension_rejected(legacy);
}

fn assert_project_extension_rejected(value: serde_json::Value) {
    let mut document = ProjectDocument::empty(
        ProjectId::parse("550e8400-e29b-41d4-a716-446655440003").expect("project id"),
        "Batch 3 rejection fixture",
        "2026-08-15T00:00:00Z",
    )
    .expect("project");
    document
        .set_extension(
            "timbre.sfx-review",
            serde_json::from_value(value).expect("domain extension value"),
            "2026-08-15T00:00:01Z",
        )
        .expect("raw extension");
    assert!(ValidatedProjectDocument::new(document).is_err());
}
