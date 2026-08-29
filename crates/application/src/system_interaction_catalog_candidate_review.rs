use serde::{Deserialize, Serialize};

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionCandidateReviewPackItemV1,
    SystemInteractionEventScoreV1, SystemInteractionMachineApprovedReviewCandidateV1,
    SystemInteractionRequiredProfileV1, SystemInteractionSlotCatalogV1,
};

const CATALOG_REVIEW_TARGET_CONTRACT: &str = "timbre_system_interaction_catalog_review_target_v1";
const CATALOG_REVIEW_PACK_CONTRACT: &str =
    "timbre_system_interaction_catalog_candidate_review_pack_v1";
const CATALOG_HUMAN_REVIEW_CONTRACT: &str =
    "timbre_system_interaction_catalog_candidate_human_review_v1";
const REVIEW_BINDING_CONTRACT: &str = "timbre_system_interaction_event_slot_review_binding_v1";
const SERVICE_LINK_BINDING_ID: &str = "clean_digital_service_link_established_to_connect_v1";
const SERVICE_LINK_BINDING_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-slot-review-binding.clean-digital-service-link-established.v1.json"
);
const SLOT_CATALOG_JSON: &str =
    include_str!("../../../schemas/sfx/qualification/system-interaction-slot-catalog.v1.json");
const REQUIRED_PROFILE_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json"
);
const SERVICE_LINK_ONTOLOGY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-action-ontology.clean-digital-service-link-established.v1.json"
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SystemInteractionEventSlotReviewBindingV1 {
    contract: String,
    binding_id: String,
    approval_manifest_id: String,
    catalog_id: String,
    catalog_version: String,
    required_profile_id: String,
    slot_id: String,
    theme_id: String,
    candidate_event_id: String,
    candidate_score_sha256: String,
    action_ontology_id: String,
    action_ontology_sha256: String,
    mapping_status: String,
    production_reachable: bool,
}

impl SystemInteractionEventSlotReviewBindingV1 {
    fn registered(binding_id: &str) -> Result<Self, SystemInteractionCandidatePipelineError> {
        let json = match binding_id {
            SERVICE_LINK_BINDING_ID => SERVICE_LINK_BINDING_JSON,
            _ => return Err(error("catalog review binding is not registered")),
        };
        let value: Self = serde_json::from_str(json)
            .map_err(|source| error(format!("parse catalog review binding: {source}")))?;
        value.validate()?;
        Ok(value)
    }

    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != REVIEW_BINDING_CONTRACT
            || !valid_token(&self.binding_id)
            || !valid_token(&self.slot_id)
            || !valid_token(&self.theme_id)
            || !valid_token(&self.candidate_event_id)
            || !valid_token(&self.action_ontology_id)
            || !valid_sha256(&self.candidate_score_sha256)
            || !valid_sha256(&self.action_ontology_sha256)
            || self.mapping_status != "machine_approved_pending_human_review"
            || self.production_reachable
        {
            return Err(error("catalog review binding contract is invalid"));
        }
        let catalog = SystemInteractionSlotCatalogV1::parse_json(SLOT_CATALOG_JSON)
            .map_err(|source| error(format!("parse approved slot catalog: {source}")))?;
        let profile = SystemInteractionRequiredProfileV1::parse_json(REQUIRED_PROFILE_JSON)
            .map_err(|source| error(format!("parse approved required profile: {source}")))?;
        if self.catalog_id != catalog.catalog_id
            || self.catalog_version != catalog.catalog_version
            || self.approval_manifest_id != catalog.source_approval_manifest
            || self.required_profile_id != profile.profile_id
            || self.catalog_version != profile.catalog_version
            || self.approval_manifest_id != profile.source_approval_manifest
            || !catalog
                .slots
                .iter()
                .any(|slot| slot.slot_id == self.slot_id)
            || !profile
                .required_slots
                .iter()
                .any(|slot| slot == &self.slot_id)
        {
            return Err(error(
                "catalog review binding does not close to the approved catalog and profile",
            ));
        }
        let ontology: serde_json::Value = serde_json::from_str(SERVICE_LINK_ONTOLOGY_JSON)
            .map_err(|source| error(format!("parse registered action ontology: {source}")))?;
        let ontology_id = ontology
            .get("ontologyId")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| error("registered action ontology identity is missing"))?;
        let ontology_sha256 = crate::canonical_sha256(&ontology)
            .map_err(|source| error(format!("hash registered action ontology: {source}")))?;
        if self.action_ontology_id != ontology_id || self.action_ontology_sha256 != ontology_sha256
        {
            return Err(error("catalog review binding action ontology drifted"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCatalogReviewTargetV1 {
    pub contract: String,
    pub binding_id: String,
    pub binding_sha256: String,
    pub approval_manifest_id: String,
    pub catalog_id: String,
    pub catalog_version: String,
    pub required_profile_id: String,
    pub slot_id: String,
    pub theme_id: String,
    pub candidate_event_id: String,
    pub candidate_score_sha256: String,
    pub action_ontology_id: String,
    pub action_ontology_sha256: String,
    pub style_id: String,
}

impl SystemInteractionCatalogReviewTargetV1 {
    /// Builds a target only from an application-registered event-to-slot binding.
    ///
    /// # Errors
    ///
    /// Returns an error for an unregistered binding or a theme/style mismatch.
    pub fn registered(
        binding_id: &str,
        style_id: impl Into<String>,
    ) -> Result<Self, SystemInteractionCandidatePipelineError> {
        let binding = SystemInteractionEventSlotReviewBindingV1::registered(binding_id)?;
        let binding_sha256 = crate::canonical_sha256(&binding)
            .map_err(|source| error(format!("hash catalog review binding: {source}")))?;
        let target = Self {
            contract: CATALOG_REVIEW_TARGET_CONTRACT.to_owned(),
            binding_id: binding.binding_id,
            binding_sha256,
            approval_manifest_id: binding.approval_manifest_id,
            catalog_id: binding.catalog_id,
            catalog_version: binding.catalog_version,
            required_profile_id: binding.required_profile_id,
            slot_id: binding.slot_id,
            theme_id: binding.theme_id,
            candidate_event_id: binding.candidate_event_id,
            candidate_score_sha256: binding.candidate_score_sha256,
            action_ontology_id: binding.action_ontology_id,
            action_ontology_sha256: binding.action_ontology_sha256,
            style_id: style_id.into(),
        };
        target.validate()?;
        Ok(target)
    }

    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        let binding = SystemInteractionEventSlotReviewBindingV1::registered(&self.binding_id)?;
        let binding_sha256 = crate::canonical_sha256(&binding)
            .map_err(|source| error(format!("hash catalog review binding: {source}")))?;
        if self.contract != CATALOG_REVIEW_TARGET_CONTRACT
            || self.binding_sha256 != binding_sha256
            || self.approval_manifest_id != binding.approval_manifest_id
            || self.catalog_id != binding.catalog_id
            || self.catalog_version != binding.catalog_version
            || self.required_profile_id != binding.required_profile_id
            || self.slot_id != binding.slot_id
            || self.theme_id != binding.theme_id
            || self.candidate_event_id != binding.candidate_event_id
            || self.candidate_score_sha256 != binding.candidate_score_sha256
            || self.action_ontology_id != binding.action_ontology_id
            || self.action_ontology_sha256 != binding.action_ontology_sha256
            || !crate::system_interaction_theme_style_target_allowed(&self.theme_id, &self.style_id)
        {
            return Err(error(
                "catalog review target is stale, rebound, or unauthorized for the theme",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCatalogCandidateReviewPackManifestV1 {
    pub contract: String,
    pub package_id: String,
    pub package_sha256: String,
    pub theme_id: String,
    pub anchor_event_id: String,
    pub catalog_target: SystemInteractionCatalogReviewTargetV1,
    pub production_reachable: bool,
    pub items: Vec<SystemInteractionCandidateReviewPackItemV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemInteractionCatalogCandidateReviewPackContentV1 {
    contract: String,
    theme_id: String,
    anchor_event_id: String,
    catalog_target: SystemInteractionCatalogReviewTargetV1,
    production_reachable: bool,
    items: Vec<SystemInteractionCandidateReviewPackItemV1>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionCatalogCandidateReviewPackV1 {
    manifest: SystemInteractionCatalogCandidateReviewPackManifestV1,
    receipt: crate::SystemInteractionCandidatePreflightReceiptV1,
    anchor_score: SystemInteractionEventScoreV1,
    candidate_score: SystemInteractionEventScoreV1,
    wav_bytes: Vec<u8>,
}

impl SystemInteractionCatalogCandidateReviewPackV1 {
    /// Builds one catalog-cell listening package from one opaque machine-approved candidate.
    ///
    /// # Errors
    ///
    /// Returns an error when any catalog, profile, event, score, ontology, style, or receipt
    /// identity is absent, stale, or rebound.
    pub fn build(
        target: SystemInteractionCatalogReviewTargetV1,
        candidate: SystemInteractionMachineApprovedReviewCandidateV1,
    ) -> Result<Self, SystemInteractionCandidatePipelineError> {
        target.validate()?;
        let (receipt, wav_bytes, anchor_score, candidate_score) = candidate.into_parts();
        let wav_sha256 = receipt
            .candidate_wav_sha256
            .clone()
            .ok_or_else(|| error("machine-approved candidate is missing its WAV identity"))?;
        let preflight_receipt_sha256 = crate::canonical_sha256(&receipt)
            .map_err(|source| error(format!("hash preflight receipt: {source}")))?;
        if !receipt.passed
            || !receipt.review_pack_allowed
            || receipt.theme_id != target.theme_id
            || receipt.candidate_event_id != target.candidate_event_id
            || receipt.candidate_score_sha256 != target.candidate_score_sha256
            || candidate_score.theme_id != target.theme_id
            || candidate_score.event_id != target.candidate_event_id
            || crate::canonical_sha256(&candidate_score)
                .map_err(|source| error(format!("hash candidate score: {source}")))?
                != target.candidate_score_sha256
        {
            return Err(error(
                "machine-approved candidate does not close to the catalog review target",
            ));
        }
        let item = SystemInteractionCandidateReviewPackItemV1 {
            slot_id: "candidate_01".to_owned(),
            candidate_event_id: receipt.candidate_event_id.clone(),
            candidate_score_sha256: receipt.candidate_score_sha256.clone(),
            candidate_wav_sha256: wav_sha256,
            preflight_receipt_sha256,
        };
        let content = SystemInteractionCatalogCandidateReviewPackContentV1 {
            contract: CATALOG_REVIEW_PACK_CONTRACT.to_owned(),
            theme_id: receipt.theme_id.clone(),
            anchor_event_id: receipt.anchor_event_id.clone(),
            catalog_target: target.clone(),
            production_reachable: false,
            items: vec![item.clone()],
        };
        let package_sha256 = crate::canonical_sha256(&content)
            .map_err(|source| error(format!("hash catalog review package: {source}")))?;
        Ok(Self {
            manifest: SystemInteractionCatalogCandidateReviewPackManifestV1 {
                contract: CATALOG_REVIEW_PACK_CONTRACT.to_owned(),
                package_id: format!("system_catalog_review_{}", &package_sha256[..16]),
                package_sha256,
                theme_id: receipt.theme_id.clone(),
                anchor_event_id: receipt.anchor_event_id.clone(),
                catalog_target: target,
                production_reachable: false,
                items: vec![item],
            },
            receipt,
            anchor_score,
            candidate_score,
            wav_bytes,
        })
    }

    #[must_use]
    pub const fn manifest(&self) -> &SystemInteractionCatalogCandidateReviewPackManifestV1 {
        &self.manifest
    }

    #[must_use]
    pub const fn receipt(&self) -> &crate::SystemInteractionCandidatePreflightReceiptV1 {
        &self.receipt
    }

    #[must_use]
    pub const fn anchor_score(&self) -> &SystemInteractionEventScoreV1 {
        &self.anchor_score
    }

    #[must_use]
    pub const fn candidate_score(&self) -> &SystemInteractionEventScoreV1 {
        &self.candidate_score
    }

    /// Reads the candidate WAV only through the exact package and item identities.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale package hash or any slot other than `candidate_01`.
    pub fn read_audio(
        &self,
        package_sha256: &str,
        slot_id: &str,
    ) -> Result<&[u8], SystemInteractionCandidatePipelineError> {
        if package_sha256 != self.manifest.package_sha256
            || self
                .manifest
                .items
                .first()
                .map(|item| item.slot_id.as_str())
                != Some(slot_id)
        {
            return Err(error("catalog review audio request is stale or unbound"));
        }
        Ok(&self.wav_bytes)
    }

    /// Revalidates a human submission against the exact catalog package.
    ///
    /// This records evidence only; it does not grant production reachability.
    pub fn validate_human_review(
        &self,
        submission: &SystemInteractionCatalogCandidateHumanReviewV1,
    ) -> Result<(), SystemInteractionCandidatePipelineError> {
        submission.validate()?;
        let item = &self.manifest.items[0];
        if submission.package_id != self.manifest.package_id
            || submission.package_sha256 != self.manifest.package_sha256
            || submission.slot_id != item.slot_id
            || submission.candidate_score_sha256 != item.candidate_score_sha256
            || submission.candidate_wav_sha256 != item.candidate_wav_sha256
            || submission.preflight_receipt_sha256 != item.preflight_receipt_sha256
            || submission.catalog_target != self.manifest.catalog_target
        {
            return Err(error(
                "human review is not bound to the current catalog review package",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCatalogCandidateHumanReviewV1 {
    pub contract: String,
    pub review_id: String,
    pub reviewer_id: String,
    pub reviewed_at_utc: String,
    pub package_id: String,
    pub package_sha256: String,
    pub slot_id: String,
    pub candidate_score_sha256: String,
    pub candidate_wav_sha256: String,
    pub preflight_receipt_sha256: String,
    pub catalog_target: SystemInteractionCatalogReviewTargetV1,
    pub event_clarity: bool,
    pub causal_coherence: bool,
    pub comfort: bool,
    pub repetition_suitable: bool,
    pub production_usable: bool,
    pub theme_cohesive: bool,
    pub quality_tier: crate::SystemInteractionCandidateQualityTier,
    pub decision_confidence: crate::SystemInteractionCandidateDecisionConfidence,
    pub notes: String,
    pub human_review_complete: bool,
    pub production_qualification_granted: bool,
}

impl SystemInteractionCatalogCandidateHumanReviewV1 {
    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != CATALOG_HUMAN_REVIEW_CONTRACT
            || !valid_token(&self.review_id)
            || !valid_token(&self.reviewer_id)
            || !valid_utc_timestamp(&self.reviewed_at_utc)
            || !valid_token(&self.package_id)
            || !valid_token(&self.slot_id)
            || ![
                &self.package_sha256,
                &self.candidate_score_sha256,
                &self.candidate_wav_sha256,
                &self.preflight_receipt_sha256,
            ]
            .into_iter()
            .all(|value| valid_sha256(value))
            || self.notes.chars().count() > 1_000
            || self.notes.chars().any(char::is_control)
            || !self.human_review_complete
            || self.production_qualification_granted
        {
            return Err(error("catalog candidate human review contract is invalid"));
        }
        self.catalog_target.validate()
    }
}

fn valid_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=96).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn valid_utc_timestamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20 || bytes.last() != Some(&b'Z') {
        return false;
    }
    let body = &bytes[..bytes.len() - 1];
    let (whole, fractional) = match body.iter().position(|byte| *byte == b'.') {
        Some(index) => (&body[..index], Some(&body[index + 1..])),
        None => (body, None),
    };
    whole.len() == 19
        && [4, 7].into_iter().all(|index| whole[index] == b'-')
        && whole[10] == b'T'
        && [13, 16].into_iter().all(|index| whole[index] == b':')
        && whole
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 4 | 7 | 10 | 13 | 16) || byte.is_ascii_digit())
        && fractional.is_none_or(|digits| {
            (1..=9).contains(&digits.len()) && digits.iter().all(u8::is_ascii_digit)
        })
}

fn error(message: impl Into<String>) -> SystemInteractionCandidatePipelineError {
    SystemInteractionCandidatePipelineError::new(message)
}
