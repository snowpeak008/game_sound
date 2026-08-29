use serde::{Deserialize, Serialize};

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEventScoreV1,
    SystemInteractionMachineApprovedRootAnchorV1, SystemInteractionRequiredProfileV1,
    SystemInteractionRootAnchorPreflightReceiptV1, SystemInteractionSlotCatalogV1,
};

const ROOT_BINDING_CONTRACT: &str = "timbre_system_interaction_root_anchor_binding_v1";
const ROOT_TARGET_CONTRACT: &str = "timbre_system_interaction_root_anchor_review_target_v1";
const ROOT_PACK_CONTRACT: &str = "timbre_system_interaction_root_anchor_review_pack_v1";
const ROOT_HUMAN_REVIEW_CONTRACT: &str = "timbre_system_interaction_root_anchor_human_review_v1";
const CHIP_RETRO_ROOT_BINDING_ID: &str = "chip_retro_menu_item_selected_root_to_select_v1";
const SLOT_CATALOG_JSON: &str =
    include_str!("../../../schemas/sfx/qualification/system-interaction-slot-catalog.v1.json");
const REQUIRED_PROFILE_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json"
);

#[derive(Clone, Copy)]
struct RegisteredRootAnchorDefinition {
    binding_id: &'static str,
    binding_json: &'static str,
    brief_json: &'static str,
    score_json: &'static str,
}

fn registered_root_anchor_definition(binding_id: &str) -> Option<RegisteredRootAnchorDefinition> {
    Some(match binding_id {
        CHIP_RETRO_ROOT_BINDING_ID => RegisteredRootAnchorDefinition {
            binding_id: CHIP_RETRO_ROOT_BINDING_ID,
            binding_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-binding.chip-retro-menu-item-selected.v1.json"
            ),
            brief_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.chip-retro-menu-item-selected.v1.json"
            ),
            score_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.chip-retro-menu-item-selected-root.v1.json"
            ),
        },
        "polymer_dimple_menu_item_selected_root_to_select_v1" => RegisteredRootAnchorDefinition {
            binding_id: "polymer_dimple_menu_item_selected_root_to_select_v1",
            binding_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-binding.polymer-dimple-menu-item-selected.v1.json"
            ),
            brief_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.polymer-dimple-menu-item-selected.v1.json"
            ),
            score_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.polymer-dimple-menu-item-selected-root.v1.json"
            ),
        },
        "porcelain_point_menu_item_selected_root_to_select_v1" => RegisteredRootAnchorDefinition {
            binding_id: "porcelain_point_menu_item_selected_root_to_select_v1",
            binding_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-binding.porcelain-point-menu-item-selected.v1.json"
            ),
            brief_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.porcelain-point-menu-item-selected.v1.json"
            ),
            score_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.porcelain-point-menu-item-selected-root.v1.json"
            ),
        },
        "raster_logic_menu_item_selected_root_to_select_v1" => RegisteredRootAnchorDefinition {
            binding_id: "raster_logic_menu_item_selected_root_to_select_v1",
            binding_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-binding.raster-logic-menu-item-selected.v1.json"
            ),
            brief_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.raster-logic-menu-item-selected.v1.json"
            ),
            score_json: include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.raster-logic-menu-item-selected-root.v1.json"
            ),
        },
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SystemInteractionRootAnchorBriefV1 {
    contract: String,
    brief_id: String,
    theme_id: String,
    event_id: String,
    slot_id: String,
    trigger: String,
    user_visible_outcome: String,
    causal_phases: Vec<String>,
    prominence: String,
    repetition_frequency: String,
    duration_ms: RootAnchorDurationRangeV1,
    forbidden_interpretations: Vec<String>,
    material_mechanism: String,
    eyes_closed_success_criteria: Vec<String>,
    reference_policy: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RootAnchorDurationRangeV1 {
    minimum: u32,
    target: u32,
    maximum: u32,
}

impl SystemInteractionRootAnchorBriefV1 {
    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        let valid_text = |value: &str| {
            (2..=240).contains(&value.chars().count()) && !value.chars().any(char::is_control)
        };
        let unique_texts = |values: &[String]| {
            values.iter().all(|value| valid_text(value))
                && values
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    == values.len()
        };
        if self.contract != "timbre_system_interaction_root_anchor_brief_v1"
            || !valid_token(&self.brief_id)
            || !valid_token(&self.theme_id)
            || self.event_id != "menu_item_selected"
            || self.slot_id != "select"
            || !valid_text(&self.trigger)
            || !valid_text(&self.user_visible_outcome)
            || !(1..=2).contains(&self.causal_phases.len())
            || !unique_texts(&self.causal_phases)
            || !matches!(
                self.prominence.as_str(),
                "background" | "low" | "medium" | "high"
            )
            || self.repetition_frequency != "frequent"
            || self.duration_ms.minimum < 30
            || self.duration_ms.maximum > 1_000
            || self.duration_ms.minimum > self.duration_ms.target
            || self.duration_ms.target > self.duration_ms.maximum
            || !(1..=12).contains(&self.forbidden_interpretations.len())
            || !unique_texts(&self.forbidden_interpretations)
            || !valid_text(&self.material_mechanism)
            || !(2..=8).contains(&self.eyes_closed_success_criteria.len())
            || !unique_texts(&self.eyes_closed_success_criteria)
            || self.reference_policy != "new_root_no_audio_anchor_no_rejected_reference"
        {
            return Err(error("root anchor brief contract is invalid"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SystemInteractionRootAnchorBindingV1 {
    contract: String,
    binding_id: String,
    approval_manifest_id: String,
    catalog_id: String,
    catalog_version: String,
    required_profile_id: String,
    slot_id: String,
    theme_id: String,
    event_id: String,
    score_sha256: String,
    brief_id: String,
    brief_sha256: String,
    style_id: String,
}

impl SystemInteractionRootAnchorBindingV1 {
    fn registered(binding_id: &str) -> Result<Self, SystemInteractionCandidatePipelineError> {
        let definition = registered_root_anchor_definition(binding_id)
            .ok_or_else(|| error("root anchor binding is not registered"))?;
        let value: Self = serde_json::from_str(definition.binding_json)
            .map_err(|source| error(format!("parse root anchor binding: {source}")))?;
        value.validate(definition)?;
        Ok(value)
    }

    fn validate(
        &self,
        definition: RegisteredRootAnchorDefinition,
    ) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != ROOT_BINDING_CONTRACT
            || self.binding_id != definition.binding_id
            || self.event_id != "menu_item_selected"
            || self.slot_id != "select"
            || !valid_sha256(&self.score_sha256)
            || !valid_sha256(&self.brief_sha256)
            || !crate::system_interaction_theme_style_target_allowed(&self.theme_id, &self.style_id)
        {
            return Err(error("root anchor binding identity is invalid"));
        }
        let catalog = SystemInteractionSlotCatalogV1::parse_json(SLOT_CATALOG_JSON)
            .map_err(|source| error(format!("parse slot catalog: {source}")))?;
        let profile = SystemInteractionRequiredProfileV1::parse_json(REQUIRED_PROFILE_JSON)
            .map_err(|source| error(format!("parse required profile: {source}")))?;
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
                "root anchor binding does not close to the approved catalog/profile",
            ));
        }
        let score = SystemInteractionEventScoreV1::parse_json(definition.score_json)
            .map_err(|source| error(format!("parse root anchor score: {source}")))?;
        let actual_score_sha256 = crate::canonical_sha256(&score)
            .map_err(|source| error(format!("hash root anchor score: {source}")))?;
        let brief: SystemInteractionRootAnchorBriefV1 = serde_json::from_str(definition.brief_json)
            .map_err(|source| error(format!("parse root anchor brief: {source}")))?;
        brief.validate()?;
        let actual_brief_sha256 =
            crate::music_arrangement::sha256_hex(definition.brief_json.as_bytes());
        let active_start_ms = score.phases.iter().map(|phase| phase.start_ms).min();
        let active_end_ms = score
            .phases
            .iter()
            .map(|phase| phase.start_ms.saturating_add(phase.duration_ms))
            .max();
        let active_span_ms = active_start_ms
            .zip(active_end_ms)
            .map(|(start, end)| end.saturating_sub(start));
        if self.score_sha256 != actual_score_sha256
            || self.brief_sha256 != actual_brief_sha256
            || brief.brief_id != self.brief_id
            || brief.theme_id != self.theme_id
            || brief.event_id != self.event_id
            || brief.slot_id != self.slot_id
            || score.theme_id != self.theme_id
            || score.event_id != self.event_id
            || score.anchor_event_id != score.event_id
            || !score.declared_topology_change_dimensions.is_empty()
            || score.phases.len() != brief.causal_phases.len()
            || active_span_ms.is_none_or(|duration| {
                duration < brief.duration_ms.minimum || duration > brief.duration_ms.maximum
            })
        {
            return Err(error("root anchor brief or score identity drifted"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootAnchorReviewTargetV1 {
    pub contract: String,
    pub binding_id: String,
    pub binding_sha256: String,
    pub approval_manifest_id: String,
    pub catalog_id: String,
    pub catalog_version: String,
    pub required_profile_id: String,
    pub slot_id: String,
    pub theme_id: String,
    pub event_id: String,
    pub score_sha256: String,
    pub brief_id: String,
    pub brief_sha256: String,
    pub style_id: String,
}

impl SystemInteractionRootAnchorReviewTargetV1 {
    /// Builds the only currently registered new-theme root target.
    ///
    /// # Errors
    /// Returns an error if the binding, Catalog, Profile, brief, score, or style drifts.
    pub fn registered() -> Result<Self, SystemInteractionCandidatePipelineError> {
        Self::registered_for(CHIP_RETRO_ROOT_BINDING_ID)
    }

    /// Builds one exact root target from the checked-in root-anchor registry.
    ///
    /// # Errors
    /// Returns an error if the requested binding is not registered or any bound asset drifts.
    pub fn registered_for(
        binding_id: &str,
    ) -> Result<Self, SystemInteractionCandidatePipelineError> {
        let binding = SystemInteractionRootAnchorBindingV1::registered(binding_id)?;
        let binding_sha256 = crate::canonical_sha256(&binding)
            .map_err(|source| error(format!("hash root anchor binding: {source}")))?;
        let target = Self {
            contract: ROOT_TARGET_CONTRACT.to_owned(),
            binding_id: binding.binding_id,
            binding_sha256,
            approval_manifest_id: binding.approval_manifest_id,
            catalog_id: binding.catalog_id,
            catalog_version: binding.catalog_version,
            required_profile_id: binding.required_profile_id,
            slot_id: binding.slot_id,
            theme_id: binding.theme_id,
            event_id: binding.event_id,
            score_sha256: binding.score_sha256,
            brief_id: binding.brief_id,
            brief_sha256: binding.brief_sha256,
            style_id: binding.style_id,
        };
        target.validate()?;
        Ok(target)
    }

    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        let binding = SystemInteractionRootAnchorBindingV1::registered(&self.binding_id)?;
        let binding_sha256 = crate::canonical_sha256(&binding)
            .map_err(|source| error(format!("hash root anchor binding: {source}")))?;
        if self.contract != ROOT_TARGET_CONTRACT
            || self.binding_sha256 != binding_sha256
            || self.approval_manifest_id != binding.approval_manifest_id
            || self.catalog_id != binding.catalog_id
            || self.catalog_version != binding.catalog_version
            || self.required_profile_id != binding.required_profile_id
            || self.slot_id != binding.slot_id
            || self.theme_id != binding.theme_id
            || self.event_id != binding.event_id
            || self.score_sha256 != binding.score_sha256
            || self.brief_id != binding.brief_id
            || self.brief_sha256 != binding.brief_sha256
            || self.style_id != binding.style_id
            || !crate::system_interaction_theme_style_target_allowed(&self.theme_id, &self.style_id)
        {
            return Err(error("root anchor review target is stale or rebound"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootAnchorReviewItemV1 {
    pub slot_id: String,
    pub event_id: String,
    pub score_sha256: String,
    pub wav_sha256: String,
    pub preflight_receipt_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootAnchorReviewPackManifestV1 {
    pub contract: String,
    pub package_id: String,
    pub package_sha256: String,
    pub root_target: SystemInteractionRootAnchorReviewTargetV1,
    pub production_reachable: bool,
    pub item: SystemInteractionRootAnchorReviewItemV1,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RootPackContent<'a> {
    contract: &'a str,
    root_target: &'a SystemInteractionRootAnchorReviewTargetV1,
    production_reachable: bool,
    item: &'a SystemInteractionRootAnchorReviewItemV1,
}

pub struct SystemInteractionRootAnchorReviewPackV1 {
    manifest: SystemInteractionRootAnchorReviewPackManifestV1,
    receipt: SystemInteractionRootAnchorPreflightReceiptV1,
    score: SystemInteractionEventScoreV1,
    wav_bytes: Vec<u8>,
}

impl SystemInteractionRootAnchorReviewPackV1 {
    /// Builds a one-item listening pack from an opaque machine-approved root anchor.
    ///
    /// # Errors
    /// Returns an error for any target, score, WAV, receipt, or brief rebinding.
    pub fn build(
        target: SystemInteractionRootAnchorReviewTargetV1,
        candidate: SystemInteractionMachineApprovedRootAnchorV1,
    ) -> Result<Self, SystemInteractionCandidatePipelineError> {
        target.validate()?;
        let (receipt, wav_bytes, score) = candidate.into_parts();
        let wav_sha256 = receipt
            .wav_sha256
            .clone()
            .ok_or_else(|| error("root anchor receipt has no WAV identity"))?;
        let preflight_receipt_sha256 = crate::canonical_sha256(&receipt)
            .map_err(|source| error(format!("hash root anchor receipt: {source}")))?;
        if !receipt.passed
            || !receipt.review_pack_allowed
            || receipt.theme_id != target.theme_id
            || receipt.event_id != target.event_id
            || receipt.score_sha256 != target.score_sha256
            || score.theme_id != target.theme_id
            || score.event_id != target.event_id
            || score.anchor_event_id != score.event_id
            || crate::canonical_sha256(&score)
                .map_err(|source| error(format!("hash root score: {source}")))?
                != target.score_sha256
        {
            return Err(error(
                "machine-approved root anchor does not close to its target",
            ));
        }
        let item = SystemInteractionRootAnchorReviewItemV1 {
            slot_id: "candidate_01".to_owned(),
            event_id: receipt.event_id.clone(),
            score_sha256: receipt.score_sha256.clone(),
            wav_sha256,
            preflight_receipt_sha256,
        };
        let content = RootPackContent {
            contract: ROOT_PACK_CONTRACT,
            root_target: &target,
            production_reachable: false,
            item: &item,
        };
        let package_sha256 = crate::canonical_sha256(&content)
            .map_err(|source| error(format!("hash root review pack: {source}")))?;
        Ok(Self {
            manifest: SystemInteractionRootAnchorReviewPackManifestV1 {
                contract: ROOT_PACK_CONTRACT.to_owned(),
                package_id: format!("system_root_review_{}", &package_sha256[..16]),
                package_sha256,
                root_target: target,
                production_reachable: false,
                item,
            },
            receipt,
            score,
            wav_bytes,
        })
    }

    #[must_use]
    pub const fn manifest(&self) -> &SystemInteractionRootAnchorReviewPackManifestV1 {
        &self.manifest
    }

    #[must_use]
    pub const fn receipt(&self) -> &SystemInteractionRootAnchorPreflightReceiptV1 {
        &self.receipt
    }

    #[must_use]
    pub const fn score(&self) -> &SystemInteractionEventScoreV1 {
        &self.score
    }

    pub fn read_audio(
        &self,
        package_sha256: &str,
        slot_id: &str,
    ) -> Result<&[u8], SystemInteractionCandidatePipelineError> {
        if package_sha256 != self.manifest.package_sha256 || slot_id != self.manifest.item.slot_id {
            return Err(error("root anchor audio request is stale or unbound"));
        }
        Ok(&self.wav_bytes)
    }

    pub fn validate_human_review(
        &self,
        submission: &SystemInteractionRootAnchorHumanReviewV1,
    ) -> Result<(), SystemInteractionCandidatePipelineError> {
        submission.validate()?;
        if submission.package_id != self.manifest.package_id
            || submission.package_sha256 != self.manifest.package_sha256
            || submission.slot_id != self.manifest.item.slot_id
            || submission.score_sha256 != self.manifest.item.score_sha256
            || submission.wav_sha256 != self.manifest.item.wav_sha256
            || submission.preflight_receipt_sha256 != self.manifest.item.preflight_receipt_sha256
            || submission.root_target != self.manifest.root_target
        {
            return Err(error(
                "root anchor human review is not bound to the package",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootAnchorHumanReviewV1 {
    pub contract: String,
    pub review_id: String,
    pub reviewer_id: String,
    pub reviewed_at_utc: String,
    pub package_id: String,
    pub package_sha256: String,
    pub slot_id: String,
    pub score_sha256: String,
    pub wav_sha256: String,
    pub preflight_receipt_sha256: String,
    pub root_target: SystemInteractionRootAnchorReviewTargetV1,
    pub event_clarity: bool,
    pub causal_coherence: bool,
    pub theme_identity_clear: bool,
    pub comfort: bool,
    pub repetition_suitable: bool,
    pub production_usable: bool,
    pub quality_tier: crate::SystemInteractionCandidateQualityTier,
    pub decision_confidence: crate::SystemInteractionCandidateDecisionConfidence,
    pub notes: String,
    pub human_review_complete: bool,
    pub production_qualification_granted: bool,
}

impl SystemInteractionRootAnchorHumanReviewV1 {
    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != ROOT_HUMAN_REVIEW_CONTRACT
            || !valid_token(&self.review_id)
            || !valid_token(&self.reviewer_id)
            || !valid_utc_timestamp(&self.reviewed_at_utc)
            || !valid_token(&self.package_id)
            || self.slot_id != "candidate_01"
            || ![
                &self.package_sha256,
                &self.score_sha256,
                &self.wav_sha256,
                &self.preflight_receipt_sha256,
            ]
            .into_iter()
            .all(|value| valid_sha256(value))
            || self.notes.chars().count() > 1_000
            || self.notes.chars().any(char::is_control)
            || !self.human_review_complete
            || self.production_qualification_granted
        {
            return Err(error("root anchor human review contract is invalid"));
        }
        self.root_target.validate()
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
    (bytes.len() == 20 || (22..=30).contains(&bytes.len()))
        && bytes.last() == Some(&b'Z')
        && bytes.get(4) == Some(&b'-')
        && bytes.get(7) == Some(&b'-')
        && bytes.get(10) == Some(&b'T')
        && bytes.get(13) == Some(&b':')
        && bytes.get(16) == Some(&b':')
        && [0..4, 5..7, 8..10, 11..13, 14..16, 17..19]
            .into_iter()
            .all(|range| bytes[range].iter().all(u8::is_ascii_digit))
        && (bytes.len() == 20
            || (bytes.get(19) == Some(&b'.')
                && bytes[20..bytes.len() - 1].iter().all(u8::is_ascii_digit)))
}

fn error(message: impl Into<String>) -> SystemInteractionCandidatePipelineError {
    SystemInteractionCandidatePipelineError::new(message)
}
