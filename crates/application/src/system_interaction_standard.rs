use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    fmt,
};

use serde::{Deserialize, Serialize};

pub const SYSTEM_INTERACTION_SLOT_CATALOG_CONTRACT: &str =
    "timbre_system_interaction_slot_catalog_v1";
pub const SYSTEM_INTERACTION_REQUIRED_PROFILE_CONTRACT: &str =
    "timbre_system_interaction_required_profile_v1";
pub const SYSTEM_INTERACTION_DERIVATION_GRAPH_CONTRACT: &str =
    "timbre_system_interaction_theme_derivation_graph_v1";
pub const SYSTEM_INTERACTION_ACTION_ONTOLOGY_POLICY_CONTRACT: &str =
    "timbre_system_interaction_action_ontology_policy_v1";
pub const SYSTEM_INTERACTION_ACTION_ONTOLOGY_RECORD_CONTRACT: &str =
    "timbre_system_interaction_action_ontology_record_v1";
pub const SYSTEM_INTERACTION_ACTION_EVIDENCE_CONTRACT: &str =
    "timbre_system_interaction_action_evidence_v1";
pub const SYSTEM_INTERACTION_CATALOG_VERSION: &str = "1.0.0";
pub const SYSTEM_INTERACTION_FLAGSHIP_PROFILE_ID: &str = "flagship_general_system_v1";
pub const SYSTEM_INTERACTION_FROZEN_SLOTS_SHA256: &str =
    "e3b5182c0be22a69ea032adbccb1b5474a9e99c79e265b724aef986da7167cd9";

#[must_use]
pub fn system_interaction_standalone_action_identity_forbidden(
    theme_id: &str,
    action_id: &str,
) -> bool {
    matches!(
        (theme_id, action_id),
        ("clean_digital", "data_register")
            | ("clean_digital", "checksum_settle")
            | ("dry_tactile", "muted_contact")
            | ("dry_tactile", "latch_commit")
    )
}

#[must_use]
pub fn system_interaction_action_ontology_identity_required(
    theme_id: &str,
    action_id: &str,
) -> bool {
    theme_id == "clean_digital" && action_id == "service_link_established"
}

const REQUIRED_SLOTS: [&str; 20] = [
    "confirm_light",
    "action_commit",
    "toggle_on",
    "toggle_off",
    "notify",
    "warning",
    "error_blocked",
    "complete",
    "select",
    "deselect",
    "drag_pickup",
    "drag_drop",
    "dismiss",
    "delete_commit",
    "cancel_abort",
    "notify_priority",
    "message_sent",
    "message_received",
    "connect",
    "disconnect",
];

const MINIMUM_AUDIBLE_SLOTS: [&str; 5] = [
    "confirm_light",
    "notify",
    "warning",
    "error_blocked",
    "complete",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionStandardError {
    message: String,
}

impl SystemInteractionStandardError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SystemInteractionStandardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SystemInteractionStandardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub enum SystemInteractionSlotTier {
    #[serde(rename = "T0_core")]
    T0Core,
    #[serde(rename = "T1_extended")]
    T1Extended,
    #[serde(rename = "T2_scenario")]
    T2Scenario,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionOutcomeClass {
    Acceptance,
    Commitment,
    StateFlip,
    Information,
    Caution,
    Refusal,
    Cessation,
    Completion,
    PresenceChange,
    Summons,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionDirectionAxis {
    Proximity,
    Aperture,
    Activation,
    Selection,
    Engagement,
    Connectivity,
    Transfer,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionDirectionPolarity {
    Positive,
    Negative,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionFinality {
    Ongoing,
    Settled,
    Suspended,
    Terminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionReversibility {
    Reversible,
    Irreversible,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionValence {
    Positive,
    Neutral,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionPlaybackLifecycle {
    OneShot,
    LoopWithLifecycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionWeight {
    W1Feather,
    W2Light,
    W3Committed,
    W4Heavy,
}

impl SystemInteractionWeight {
    fn rank(self) -> i8 {
        match self {
            Self::W1Feather => 1,
            Self::W2Light => 2,
            Self::W3Committed => 3,
            Self::W4Heavy => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionUrgency {
    U0Ambient,
    U1Informative,
    U2Attention,
    U3Immediate,
}

impl SystemInteractionUrgency {
    fn rank(self) -> i8 {
        match self {
            Self::U0Ambient => 0,
            Self::U1Informative => 1,
            Self::U2Attention => 2,
            Self::U3Immediate => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionTriggerFrequency {
    Rare,
    Occasional,
    Frequent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionProminence {
    Background,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionSlotAttributesV1 {
    pub direction_axis: SystemInteractionDirectionAxis,
    pub direction_polarity: SystemInteractionDirectionPolarity,
    pub finality: SystemInteractionFinality,
    pub reversibility: SystemInteractionReversibility,
    pub valence: SystemInteractionValence,
    pub playback_lifecycle: SystemInteractionPlaybackLifecycle,
    pub weight: SystemInteractionWeight,
    pub urgency: SystemInteractionUrgency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionSlotV1 {
    pub slot_id: String,
    pub tier: SystemInteractionSlotTier,
    pub plain_language_outcome: String,
    pub outcome_class: SystemInteractionOutcomeClass,
    pub attributes: SystemInteractionSlotAttributesV1,
    pub trigger_frequency: SystemInteractionTriggerFrequency,
    pub default_prominence: SystemInteractionProminence,
    pub accessibility_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionDirectionAxisDefinitionV1 {
    pub axis: SystemInteractionDirectionAxis,
    pub positive_meaning: String,
    pub negative_meaning: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionSlotCatalogV1 {
    pub contract: String,
    pub catalog_id: String,
    pub catalog_version: String,
    pub source_approval_manifest: String,
    pub frozen_slots_sha256: String,
    pub direction_axis_registry: Vec<SystemInteractionDirectionAxisDefinitionV1>,
    pub slots: Vec<SystemInteractionSlotV1>,
}

impl SystemInteractionSlotCatalogV1 {
    pub fn parse_json(json: &str) -> Result<Self, SystemInteractionStandardError> {
        let value: Self = strict_json(json, "slot catalog")?;
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), SystemInteractionStandardError> {
        if self.contract != SYSTEM_INTERACTION_SLOT_CATALOG_CONTRACT
            || self.catalog_id != "system_interaction_default_28"
            || self.catalog_version != SYSTEM_INTERACTION_CATALOG_VERSION
            || self.source_approval_manifest
                != "system-interaction-standard-stage0-approval-2026-08-23"
        {
            return fail("slot catalog identity is not the approved V1 identity");
        }
        if self.frozen_slots_sha256 != SYSTEM_INTERACTION_FROZEN_SLOTS_SHA256
            || crate::canonical_sha256(&self.slots).map_err(|error| {
                SystemInteractionStandardError::new(format!("could not hash frozen slots: {error}"))
            })? != self.frozen_slots_sha256
        {
            return fail("slot catalog frozen slot hash does not close");
        }
        if self.direction_axis_registry.len() != 8 || self.slots.len() != 28 {
            return fail("slot catalog cardinality is not 8 axes and 28 slots");
        }
        let axes = self
            .direction_axis_registry
            .iter()
            .map(|item| item.axis)
            .collect::<HashSet<_>>();
        if axes.len() != 8 {
            return fail("direction axis registry is duplicated or incomplete");
        }
        let expected_axes = [
            (
                SystemInteractionDirectionAxis::Proximity,
                "到达或抵达",
                "离开或远去",
            ),
            (
                SystemInteractionDirectionAxis::Aperture,
                "开启或展开",
                "关闭或收合",
            ),
            (
                SystemInteractionDirectionAxis::Activation,
                "置于开启态",
                "置于关闭态",
            ),
            (
                SystemInteractionDirectionAxis::Selection,
                "获得选中",
                "失去选中",
            ),
            (
                SystemInteractionDirectionAxis::Engagement,
                "拾起或接合",
                "放下或脱离",
            ),
            (SystemInteractionDirectionAxis::Connectivity, "接入", "断开"),
            (
                SystemInteractionDirectionAxis::Transfer,
                "移入或纳入",
                "移出或清除",
            ),
            (
                SystemInteractionDirectionAxis::None,
                "not_applicable",
                "not_applicable",
            ),
        ];
        if self
            .direction_axis_registry
            .iter()
            .zip(expected_axes)
            .any(|(actual, expected)| {
                (
                    actual.axis,
                    actual.positive_meaning.as_str(),
                    actual.negative_meaning.as_str(),
                ) != expected
            })
        {
            return fail("direction axis registry meanings or order drifted");
        }
        let mut slot_ids = HashSet::new();
        let mut tiers = BTreeMap::new();
        for slot in &self.slots {
            if !valid_token(&slot.slot_id)
                || !slot_ids.insert(slot.slot_id.as_str())
                || invalid_text(&slot.plain_language_outcome, 2, 160)
                || invalid_text(&slot.accessibility_notes, 1, 240)
            {
                return fail("slot identity or text is invalid or duplicated");
            }
            *tiers.entry(slot.tier).or_insert(0usize) += 1;
            let axis_none = slot.attributes.direction_axis == SystemInteractionDirectionAxis::None;
            let polarity_na = slot.attributes.direction_polarity
                == SystemInteractionDirectionPolarity::NotApplicable;
            if axis_none != polarity_na {
                return fail("direction axis and polarity do not agree");
            }
            if slot.attributes.playback_lifecycle
                == SystemInteractionPlaybackLifecycle::LoopWithLifecycle
                && slot.slot_id != "attention_loop"
            {
                return fail("only attention_loop may use loop_with_lifecycle in catalog V1");
            }
        }
        if tiers.get(&SystemInteractionSlotTier::T0Core) != Some(&8)
            || tiers.get(&SystemInteractionSlotTier::T1Extended) != Some(&12)
            || tiers.get(&SystemInteractionSlotTier::T2Scenario) != Some(&8)
        {
            return fail("slot tier cardinality does not match the approved 8/12/8 catalog");
        }
        Ok(())
    }

    fn slot(&self, id: &str) -> Option<&SystemInteractionSlotV1> {
        self.slots.iter().find(|slot| slot.slot_id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionClosureKind {
    Native,
    Reuse,
    Silent,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionSlotClosurePolicyV1 {
    pub required_explicit_closure: bool,
    pub allowed_by_slot: BTreeMap<String, Vec<SystemInteractionClosureKind>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionReuseTargetV1 {
    pub slot_id: String,
    pub allowed_target_slot_ids: Vec<String>,
    pub condition: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionClosureJustificationRuleV1 {
    pub required_for: Vec<SystemInteractionClosureKind>,
    pub minimum_characters: usize,
    pub budget_only_reason_forbidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCompletenessRuleV1 {
    pub all_required_slots_explicitly_closed: bool,
    pub minimum_audible_slot_count: usize,
    pub minimum_perceptual_role_count: usize,
    pub attention_slots_may_share_one_cell: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRequiredProfileV1 {
    pub contract: String,
    pub profile_id: String,
    pub catalog_version: String,
    pub source_approval_manifest: String,
    pub required_slots: Vec<String>,
    pub minimum_audible_slots: Vec<String>,
    pub slot_closure_policy: SystemInteractionSlotClosurePolicyV1,
    pub reuse_targets: Vec<SystemInteractionReuseTargetV1>,
    pub closure_justifications: SystemInteractionClosureJustificationRuleV1,
    pub completeness_rule: SystemInteractionCompletenessRuleV1,
}

impl SystemInteractionRequiredProfileV1 {
    pub fn parse_json(json: &str) -> Result<Self, SystemInteractionStandardError> {
        let value: Self = strict_json(json, "required profile")?;
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), SystemInteractionStandardError> {
        if self.contract != SYSTEM_INTERACTION_REQUIRED_PROFILE_CONTRACT
            || self.profile_id != SYSTEM_INTERACTION_FLAGSHIP_PROFILE_ID
            || self.catalog_version != SYSTEM_INTERACTION_CATALOG_VERSION
            || self.source_approval_manifest
                != "system-interaction-standard-stage0-approval-2026-08-23"
            || self
                .required_slots
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                != REQUIRED_SLOTS
            || self
                .minimum_audible_slots
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                != MINIMUM_AUDIBLE_SLOTS
        {
            return fail("required profile identity or frozen slot lists do not close");
        }
        if !self.slot_closure_policy.required_explicit_closure
            || self.slot_closure_policy.allowed_by_slot.len() != REQUIRED_SLOTS.len()
        {
            return fail("required profile closure policy is incomplete");
        }
        for slot in REQUIRED_SLOTS {
            let allowed = self
                .slot_closure_policy
                .allowed_by_slot
                .get(slot)
                .ok_or_else(|| {
                    SystemInteractionStandardError::new("required slot has no closure policy")
                })?;
            if allowed.is_empty() || has_duplicates(allowed) {
                return fail("closure policy is empty or duplicated");
            }
            let expected = if MINIMUM_AUDIBLE_SLOTS.contains(&slot) {
                vec![
                    SystemInteractionClosureKind::Native,
                    SystemInteractionClosureKind::Reuse,
                ]
            } else {
                vec![
                    SystemInteractionClosureKind::Native,
                    SystemInteractionClosureKind::Reuse,
                    SystemInteractionClosureKind::Silent,
                    SystemInteractionClosureKind::Unsupported,
                ]
            };
            if allowed != &expected {
                return fail("flagship closure-policy order or values drifted");
            }
            if MINIMUM_AUDIBLE_SLOTS.contains(&slot)
                && allowed.iter().any(|kind| {
                    matches!(
                        kind,
                        SystemInteractionClosureKind::Silent
                            | SystemInteractionClosureKind::Unsupported
                    )
                })
            {
                return fail("minimum audible slot permits silent or unsupported closure");
            }
        }
        if self.reuse_targets.len() != 1
            || self.reuse_targets[0].slot_id != "complete"
            || self.reuse_targets[0].allowed_target_slot_ids != ["confirm_light"]
            || self.closure_justifications.minimum_characters != 12
            || !self.closure_justifications.budget_only_reason_forbidden
            || !self.completeness_rule.all_required_slots_explicitly_closed
            || self.completeness_rule.minimum_audible_slot_count != 5
            || self.completeness_rule.minimum_perceptual_role_count != 4
            || self.completeness_rule.attention_slots_may_share_one_cell
        {
            return fail("flagship reuse, justification, or completeness rule drifted");
        }
        Ok(())
    }

    fn allows(&self, slot: &str, kind: SystemInteractionClosureKind) -> bool {
        self.slot_closure_policy
            .allowed_by_slot
            .get(slot)
            .is_some_and(|allowed| allowed.contains(&kind))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionNodeKind {
    Root,
    Derived,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionEvidenceRefsV1 {
    pub wav_sha256: Option<String>,
    pub machine_preflight_receipt_sha256: Option<String>,
    pub human_review_receipt_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionDerivationNodeV1 {
    pub slot_id: String,
    pub node_kind: SystemInteractionNodeKind,
    pub event_score_id: String,
    pub score_sha256: String,
    pub score_family_id: String,
    pub realization_id: String,
    pub evidence_refs: SystemInteractionEvidenceRefsV1,
    pub lifecycle_contract_sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemInteractionSemanticDimension {
    DirectionPolarity,
    Finality,
    Reversibility,
    Valence,
    PlaybackLifecycle,
    Weight,
    Urgency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionSemanticOperationV1 {
    pub dimension: SystemInteractionSemanticDimension,
    pub from_value: String,
    pub to_value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionRelationKind {
    Mirror,
    OrdinalScale,
    StateTransition,
    LifecycleTransition,
    Compound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionAudibleCue {
    PitchContourUp,
    PitchContourDown,
    SpatialApproach,
    SpatialRecede,
    ClosureSettled,
    ClosureSuspended,
    ClosureTerminated,
    TransientWeightIncrease,
    TransientWeightDecrease,
    BodyResonanceIncrease,
    BodyResonanceDecrease,
    RepetitionSingle,
    RepetitionPeriodic,
    RepetitionLoopLifecycle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCueBindingV1 {
    pub primary_cue: SystemInteractionAudibleCue,
    pub secondary_cue: Option<SystemInteractionAudibleCue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionToleranceRefV1 {
    pub contract_id: String,
    pub contract_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionDerivationEdgeV1 {
    pub edge_id: String,
    pub from_slot: String,
    pub to_slot: String,
    pub primary_relation_kind: SystemInteractionRelationKind,
    pub semantic_operations: Vec<SystemInteractionSemanticOperationV1>,
    pub transform_id: String,
    pub audible_cue_bindings:
        BTreeMap<SystemInteractionSemanticDimension, SystemInteractionCueBindingV1>,
    pub machine_tolerance_contract: SystemInteractionToleranceRefV1,
    pub required_human_question: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionSecondaryRelationV1 {
    pub from_slot: String,
    pub to_slot: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionReuseClosureV1 {
    pub slot_id: String,
    pub target_slot_id: String,
    pub justification: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionNonAudibleClosureV1 {
    pub slot_id: String,
    pub justification: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionThemeDerivationGraphV1 {
    pub contract: String,
    pub graph_id: String,
    pub theme_id: String,
    pub theme_spec_sha256: String,
    pub catalog_version: String,
    pub profile_id: String,
    pub nodes: Vec<SystemInteractionDerivationNodeV1>,
    pub primary_edges: Vec<SystemInteractionDerivationEdgeV1>,
    pub secondary_relations: Vec<SystemInteractionSecondaryRelationV1>,
    pub reuse_closures: Vec<SystemInteractionReuseClosureV1>,
    pub silent_closures: Vec<SystemInteractionNonAudibleClosureV1>,
    pub unsupported_closures: Vec<SystemInteractionNonAudibleClosureV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemInteractionEvidenceStage {
    Planned,
    Rendered,
    MachineEligible,
    HumanReviewed,
}

impl SystemInteractionDerivationNodeV1 {
    pub fn evidence_stage(&self) -> SystemInteractionEvidenceStage {
        match (
            self.evidence_refs.wav_sha256.is_some(),
            self.evidence_refs
                .machine_preflight_receipt_sha256
                .is_some(),
            self.evidence_refs.human_review_receipt_sha256.is_some(),
        ) {
            (false, false, false) => SystemInteractionEvidenceStage::Planned,
            (true, false, false) => SystemInteractionEvidenceStage::Rendered,
            (true, true, false) => SystemInteractionEvidenceStage::MachineEligible,
            (true, true, true) => SystemInteractionEvidenceStage::HumanReviewed,
            _ => SystemInteractionEvidenceStage::Planned,
        }
    }
}

impl SystemInteractionThemeDerivationGraphV1 {
    pub fn parse_json(json: &str) -> Result<Self, SystemInteractionStandardError> {
        strict_json(json, "theme derivation graph")
    }

    pub fn validate(
        &self,
        catalog: &SystemInteractionSlotCatalogV1,
        profile: &SystemInteractionRequiredProfileV1,
    ) -> Result<(), SystemInteractionStandardError> {
        catalog.validate()?;
        profile.validate()?;
        if self.contract != SYSTEM_INTERACTION_DERIVATION_GRAPH_CONTRACT
            || !valid_token(&self.graph_id)
            || !valid_token(&self.theme_id)
            || !valid_sha256(&self.theme_spec_sha256)
            || self.catalog_version != catalog.catalog_version
            || self.profile_id != profile.profile_id
        {
            return fail("theme graph identity or catalog/profile binding is invalid");
        }
        let required = profile
            .required_slots
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        let mut closures = HashSet::new();
        let mut node_by_slot = HashMap::new();
        let mut score_ids = HashSet::new();
        let mut score_hashes = HashSet::new();
        for node in &self.nodes {
            let slot = catalog.slot(&node.slot_id).ok_or_else(|| {
                SystemInteractionStandardError::new("node references unknown catalog slot")
            })?;
            if !required.contains(node.slot_id.as_str())
                || !closures.insert(node.slot_id.as_str())
                || node_by_slot.insert(node.slot_id.as_str(), node).is_some()
                || !valid_token(&node.event_score_id)
                || !score_ids.insert(node.event_score_id.as_str())
                || !valid_sha256(&node.score_sha256)
                || !score_hashes.insert(node.score_sha256.as_str())
                || !valid_token(&node.score_family_id)
                || !valid_token(&node.realization_id)
                || !profile.allows(&node.slot_id, SystemInteractionClosureKind::Native)
            {
                return fail(
                    "theme graph node identity, uniqueness, or required-slot binding is invalid",
                );
            }
            validate_evidence_refs(&node.evidence_refs)?;
            if slot.attributes.playback_lifecycle
                == SystemInteractionPlaybackLifecycle::LoopWithLifecycle
            {
                if node
                    .lifecycle_contract_sha256
                    .as_deref()
                    .is_none_or(|hash| !valid_sha256(hash))
                {
                    return fail("loop node has no valid lifecycle contract");
                }
            } else if node.lifecycle_contract_sha256.is_some() {
                return fail("one-shot node declares a lifecycle contract");
            }
            if node.slot_id == "delete_commit" && node.node_kind != SystemInteractionNodeKind::Root
            {
                return fail("delete_commit must be an independent root");
            }
        }
        validate_non_node_closures(self, profile, &required, &mut closures, &node_by_slot)?;
        if closures.len() != required.len() {
            return fail("theme graph does not explicitly close every required slot exactly once");
        }
        let mut incoming = HashMap::<&str, usize>::new();
        let mut adjacency = HashMap::<&str, Vec<&str>>::new();
        let mut edge_ids = HashSet::new();
        for edge in &self.primary_edges {
            if !valid_token(&edge.edge_id)
                || !edge_ids.insert(edge.edge_id.as_str())
                || edge.from_slot == edge.to_slot
            {
                return fail("primary edge identity is invalid or duplicated");
            }
            let parent_node = node_by_slot
                .get(edge.from_slot.as_str())
                .ok_or_else(|| SystemInteractionStandardError::new("edge parent is not a node"))?;
            let child_node = node_by_slot
                .get(edge.to_slot.as_str())
                .ok_or_else(|| SystemInteractionStandardError::new("edge child is not a node"))?;
            if parent_node.score_family_id != child_node.score_family_id {
                return fail("derived edge crosses score-family lineage");
            }
            *incoming.entry(edge.to_slot.as_str()).or_insert(0) += 1;
            adjacency
                .entry(edge.from_slot.as_str())
                .or_default()
                .push(edge.to_slot.as_str());
            validate_edge(
                edge,
                catalog.slot(&edge.from_slot).expect("node slot checked"),
                catalog.slot(&edge.to_slot).expect("node slot checked"),
                child_node,
            )?;
        }
        for node in &self.nodes {
            let count = incoming.get(node.slot_id.as_str()).copied().unwrap_or(0);
            if (node.node_kind == SystemInteractionNodeKind::Root && count != 0)
                || (node.node_kind == SystemInteractionNodeKind::Derived && count != 1)
            {
                return fail("root/derived node does not have the required incoming-edge count");
            }
        }
        ensure_acyclic(&self.nodes, &adjacency, &incoming)?;
        for relation in &self.secondary_relations {
            if !node_by_slot.contains_key(relation.from_slot.as_str())
                || !node_by_slot.contains_key(relation.to_slot.as_str())
                || relation.from_slot == relation.to_slot
                || invalid_text(&relation.note, 4, 240)
            {
                return fail("secondary relation is invalid");
            }
        }
        Ok(())
    }
}

fn validate_non_node_closures<'a>(
    graph: &'a SystemInteractionThemeDerivationGraphV1,
    profile: &SystemInteractionRequiredProfileV1,
    required: &HashSet<&'a str>,
    closures: &mut HashSet<&'a str>,
    nodes: &HashMap<&'a str, &'a SystemInteractionDerivationNodeV1>,
) -> Result<(), SystemInteractionStandardError> {
    for closure in &graph.reuse_closures {
        if !required.contains(closure.slot_id.as_str())
            || !closures.insert(closure.slot_id.as_str())
            || !nodes.contains_key(closure.target_slot_id.as_str())
            || !profile.allows(&closure.slot_id, SystemInteractionClosureKind::Reuse)
            || invalid_text(
                &closure.justification,
                profile.closure_justifications.minimum_characters,
                320,
            )
        {
            return fail("reuse closure is invalid, duplicated, or targets a non-node");
        }
        let allowed_target = profile.reuse_targets.iter().any(|rule| {
            rule.slot_id == closure.slot_id
                && rule
                    .allowed_target_slot_ids
                    .contains(&closure.target_slot_id)
        });
        if !allowed_target {
            return fail("reuse closure target is not approved by the profile");
        }
    }
    for closure in &graph.silent_closures {
        validate_non_audible_closure(
            closure,
            profile,
            required,
            closures,
            SystemInteractionClosureKind::Silent,
        )?;
    }
    for closure in &graph.unsupported_closures {
        validate_non_audible_closure(
            closure,
            profile,
            required,
            closures,
            SystemInteractionClosureKind::Unsupported,
        )?;
    }
    Ok(())
}

fn validate_non_audible_closure<'a>(
    closure: &'a SystemInteractionNonAudibleClosureV1,
    profile: &SystemInteractionRequiredProfileV1,
    required: &HashSet<&'a str>,
    closures: &mut HashSet<&'a str>,
    kind: SystemInteractionClosureKind,
) -> Result<(), SystemInteractionStandardError> {
    if !required.contains(closure.slot_id.as_str())
        || !closures.insert(closure.slot_id.as_str())
        || !profile.allows(&closure.slot_id, kind)
        || invalid_text(
            &closure.justification,
            profile.closure_justifications.minimum_characters,
            320,
        )
    {
        return fail("silent/unsupported closure is invalid or forbidden by the profile");
    }
    Ok(())
}

fn validate_edge(
    edge: &SystemInteractionDerivationEdgeV1,
    parent: &SystemInteractionSlotV1,
    child: &SystemInteractionSlotV1,
    child_node: &SystemInteractionDerivationNodeV1,
) -> Result<(), SystemInteractionStandardError> {
    if edge.semantic_operations.is_empty()
        || edge.semantic_operations.len() > 3
        || !valid_token(&edge.transform_id)
        || !valid_token(&edge.machine_tolerance_contract.contract_id)
        || !valid_sha256(&edge.machine_tolerance_contract.contract_sha256)
        || invalid_text(&edge.required_human_question, 8, 240)
    {
        return fail("edge cardinality, transform, tolerance, or human question is invalid");
    }
    let actual = semantic_differences(&parent.attributes, &child.attributes);
    let declared = edge
        .semantic_operations
        .iter()
        .map(|operation| operation.dimension)
        .collect::<BTreeSet<_>>();
    if declared.len() != edge.semantic_operations.len() || declared != actual {
        return fail(
            "edge semantic operations do not exactly equal the catalog attribute difference",
        );
    }
    for operation in &edge.semantic_operations {
        if operation.from_value == operation.to_value
            || semantic_value(&parent.attributes, operation.dimension) != operation.from_value
            || semantic_value(&child.attributes, operation.dimension) != operation.to_value
        {
            return fail("edge semantic operation from/to values do not bind the catalog");
        }
    }
    if edge
        .audible_cue_bindings
        .keys()
        .copied()
        .collect::<BTreeSet<_>>()
        != declared
    {
        return fail("audible cue bindings do not exactly cover changed dimensions");
    }
    if edge
        .audible_cue_bindings
        .values()
        .any(|binding| binding.secondary_cue == Some(binding.primary_cue))
    {
        return fail("audible cue primary and secondary values are duplicated");
    }
    let all_single_kind = edge
        .semantic_operations
        .iter()
        .map(|operation| operation_single_kind(operation, parent, child))
        .collect::<Result<Vec<_>, _>>()?;
    match edge.primary_relation_kind {
        SystemInteractionRelationKind::Mirror => {
            if all_single_kind != [SystemInteractionRelationKind::Mirror] {
                return fail("mirror edge does not have the exact polarity-only shape");
            }
        }
        SystemInteractionRelationKind::OrdinalScale => {
            if all_single_kind != [SystemInteractionRelationKind::OrdinalScale] {
                return fail("ordinal edge is not one adjacent weight/urgency operation");
            }
        }
        SystemInteractionRelationKind::StateTransition => {
            if all_single_kind != [SystemInteractionRelationKind::StateTransition] {
                return fail("state transition edge does not have the exact one-dimension shape");
            }
        }
        SystemInteractionRelationKind::LifecycleTransition => {
            if all_single_kind != [SystemInteractionRelationKind::LifecycleTransition]
                || (child.attributes.playback_lifecycle
                    == SystemInteractionPlaybackLifecycle::LoopWithLifecycle
                    && child_node.lifecycle_contract_sha256.is_none())
            {
                return fail("lifecycle transition shape or target lifecycle contract is invalid");
            }
        }
        SystemInteractionRelationKind::Compound => {
            if !(2..=3).contains(&all_single_kind.len())
                || all_single_kind
                    .iter()
                    .all(|kind| *kind == all_single_kind[0])
            {
                return fail(
                    "compound edge is reducible to one relation kind or has invalid cardinality",
                );
            }
        }
    }
    Ok(())
}

fn operation_single_kind(
    operation: &SystemInteractionSemanticOperationV1,
    parent: &SystemInteractionSlotV1,
    child: &SystemInteractionSlotV1,
) -> Result<SystemInteractionRelationKind, SystemInteractionStandardError> {
    match operation.dimension {
        SystemInteractionSemanticDimension::DirectionPolarity
            if parent.attributes.direction_axis == child.attributes.direction_axis
                && parent.attributes.direction_axis != SystemInteractionDirectionAxis::None
                && matches!(
                    parent.attributes.direction_polarity,
                    SystemInteractionDirectionPolarity::Positive
                        | SystemInteractionDirectionPolarity::Negative
                )
                && matches!(
                    child.attributes.direction_polarity,
                    SystemInteractionDirectionPolarity::Positive
                        | SystemInteractionDirectionPolarity::Negative
                ) =>
        {
            Ok(SystemInteractionRelationKind::Mirror)
        }
        SystemInteractionSemanticDimension::Weight
            if (parent.attributes.weight.rank() - child.attributes.weight.rank()).abs() == 1 =>
        {
            Ok(SystemInteractionRelationKind::OrdinalScale)
        }
        SystemInteractionSemanticDimension::Urgency
            if (parent.attributes.urgency.rank() - child.attributes.urgency.rank()).abs() == 1 =>
        {
            Ok(SystemInteractionRelationKind::OrdinalScale)
        }
        SystemInteractionSemanticDimension::Finality
        | SystemInteractionSemanticDimension::Reversibility
        | SystemInteractionSemanticDimension::Valence => {
            Ok(SystemInteractionRelationKind::StateTransition)
        }
        SystemInteractionSemanticDimension::PlaybackLifecycle => {
            Ok(SystemInteractionRelationKind::LifecycleTransition)
        }
        _ => fail("semantic operation does not fit any approved relation shape"),
    }
}

fn semantic_differences(
    parent: &SystemInteractionSlotAttributesV1,
    child: &SystemInteractionSlotAttributesV1,
) -> BTreeSet<SystemInteractionSemanticDimension> {
    let mut result = BTreeSet::new();
    for dimension in [
        SystemInteractionSemanticDimension::DirectionPolarity,
        SystemInteractionSemanticDimension::Finality,
        SystemInteractionSemanticDimension::Reversibility,
        SystemInteractionSemanticDimension::Valence,
        SystemInteractionSemanticDimension::PlaybackLifecycle,
        SystemInteractionSemanticDimension::Weight,
        SystemInteractionSemanticDimension::Urgency,
    ] {
        if semantic_value(parent, dimension) != semantic_value(child, dimension) {
            result.insert(dimension);
        }
    }
    if parent.direction_axis != child.direction_axis {
        // Axis changes are deliberately not representable as semantic operations.
        result.insert(SystemInteractionSemanticDimension::DirectionPolarity);
    }
    result
}

fn semantic_value(
    attributes: &SystemInteractionSlotAttributesV1,
    dimension: SystemInteractionSemanticDimension,
) -> String {
    let value = match dimension {
        SystemInteractionSemanticDimension::DirectionPolarity => {
            serde_json::to_value(attributes.direction_polarity)
        }
        SystemInteractionSemanticDimension::Finality => serde_json::to_value(attributes.finality),
        SystemInteractionSemanticDimension::Reversibility => {
            serde_json::to_value(attributes.reversibility)
        }
        SystemInteractionSemanticDimension::Valence => serde_json::to_value(attributes.valence),
        SystemInteractionSemanticDimension::PlaybackLifecycle => {
            serde_json::to_value(attributes.playback_lifecycle)
        }
        SystemInteractionSemanticDimension::Weight => serde_json::to_value(attributes.weight),
        SystemInteractionSemanticDimension::Urgency => serde_json::to_value(attributes.urgency),
    }
    .expect("enum serialization is infallible");
    value
        .as_str()
        .expect("enum serializes as string")
        .to_owned()
}

fn ensure_acyclic<'a>(
    nodes: &'a [SystemInteractionDerivationNodeV1],
    adjacency: &HashMap<&'a str, Vec<&'a str>>,
    incoming: &HashMap<&'a str, usize>,
) -> Result<(), SystemInteractionStandardError> {
    let mut indegrees = nodes
        .iter()
        .map(|node| {
            (
                node.slot_id.as_str(),
                incoming.get(node.slot_id.as_str()).copied().unwrap_or(0),
            )
        })
        .collect::<HashMap<_, _>>();
    let mut queue = indegrees
        .iter()
        .filter_map(|(slot, count)| (*count == 0).then_some(*slot))
        .collect::<VecDeque<_>>();
    let mut visited = 0;
    while let Some(slot) = queue.pop_front() {
        visited += 1;
        for child in adjacency.get(slot).into_iter().flatten() {
            let degree = indegrees.get_mut(child).expect("edge child is a node");
            *degree -= 1;
            if *degree == 0 {
                queue.push_back(child);
            }
        }
    }
    if visited != nodes.len() {
        return fail("theme derivation graph contains a cycle");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionOntologyEvidencePackageV1 {
    pub package_id: String,
    pub content_sha256: String,
    pub decision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionForbiddenStandaloneActionV1 {
    pub theme_id: String,
    pub action_id: String,
    pub source_event_id: String,
    pub source_phase_id: String,
    pub disposition: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionOntologyRequiredActionV1 {
    pub theme_id: String,
    pub action_id: String,
    pub ontology_id: String,
    pub ontology_record_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionOntologyPolicyV1 {
    pub contract: String,
    pub policy_id: String,
    pub policy_version: String,
    pub registered_theme_ids: Vec<String>,
    pub evidence_packages: Vec<SystemInteractionActionOntologyEvidencePackageV1>,
    pub forbidden_standalone_identities: Vec<SystemInteractionForbiddenStandaloneActionV1>,
    pub ontology_required_standalone_identities: Vec<SystemInteractionOntologyRequiredActionV1>,
}

impl SystemInteractionActionOntologyPolicyV1 {
    pub fn parse_json(json: &str) -> Result<Self, SystemInteractionStandardError> {
        let value: Self = strict_json(json, "action ontology policy")?;
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), SystemInteractionStandardError> {
        let expected_themes = [
            "soft_resonant",
            "clean_digital",
            "dry_tactile",
            "warm_analog",
        ];
        let expected_evidence = [
            (
                "system_interaction_atomic_action_review_batch65_v1",
                "b30ff79ec2dec69755b8de8c7734d119bc94c40bda473cc9f9fb91495a681bda",
                "mixed_human_adjudication_not_standalone_authority",
            ),
            (
                "system_interaction_atomic_candidate_6551739ffbaf1290",
                "6551739ffbaf1290c42209501db0e6a49d3e80ece9e486fa4dcea3ff9dcc47dd",
                "human_rejected_perceptual_nonindependence",
            ),
        ];
        let expected_forbidden = [
            (
                "clean_digital",
                "data_register",
                "data_sync_completed",
                "data_register",
            ),
            (
                "clean_digital",
                "checksum_settle",
                "data_sync_completed",
                "checksum_settle",
            ),
            (
                "dry_tactile",
                "muted_contact",
                "item_docked",
                "muted_contact",
            ),
            ("dry_tactile", "latch_commit", "item_docked", "latch_commit"),
        ];
        if self.contract != SYSTEM_INTERACTION_ACTION_ONTOLOGY_POLICY_CONTRACT
            || self.policy_id != "system_interaction_action_ontology_policy_v1"
            || self.policy_version != "1.0.0"
            || self
                .registered_theme_ids
                .iter()
                .map(String::as_str)
                .ne(expected_themes)
            || self.evidence_packages.len() != expected_evidence.len()
            || self.forbidden_standalone_identities.len() != expected_forbidden.len()
            || self.ontology_required_standalone_identities.len() != 1
        {
            return fail("action ontology policy identity or frozen cardinality is invalid");
        }
        for (actual, (package_id, content_sha256, decision)) in
            self.evidence_packages.iter().zip(expected_evidence)
        {
            if actual.package_id != package_id
                || actual.content_sha256 != content_sha256
                || actual.decision != decision
            {
                return fail("action ontology policy evidence binding drifted");
            }
        }
        for (actual, (theme_id, action_id, source_event_id, source_phase_id)) in self
            .forbidden_standalone_identities
            .iter()
            .zip(expected_forbidden)
        {
            if actual.theme_id != theme_id
                || actual.action_id != action_id
                || actual.source_event_id != source_event_id
                || actual.source_phase_id != source_phase_id
                || actual.disposition != "internal_event_phase_only"
                || invalid_text(&actual.reason, 8, 240)
            {
                return fail("forbidden standalone phase identity drifted");
            }
        }
        let required = &self.ontology_required_standalone_identities[0];
        if required.theme_id != "clean_digital"
            || required.action_id != "service_link_established"
            || required.ontology_id != "action_ontology_clean_digital_service_link_established_v1"
            || required.ontology_record_sha256
                != "ddd5ed9cc001ac18a2715df2d78748c994cab48d2ec4de46f2e0e152b9e60a24"
            || !system_interaction_action_ontology_identity_required(
                &required.theme_id,
                &required.action_id,
            )
        {
            return fail("ontology-required standalone identity drifted");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionActionSchedulerOwnerV1 {
    ApplicationEvent,
    InteractionStateMachine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionActionEvidenceKindV1 {
    ProductBehaviorReference,
    SchedulingIntegrationReference,
    MaterialReference,
    AccessibilityReference,
}

impl SystemInteractionActionEvidenceKindV1 {
    fn token(self) -> &'static str {
        match self {
            Self::ProductBehaviorReference => "product_behavior_reference",
            Self::SchedulingIntegrationReference => "scheduling_integration_reference",
            Self::MaterialReference => "material_reference",
            Self::AccessibilityReference => "accessibility_reference",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionActionEvidenceSourceTypeV1 {
    ProjectSource,
    OfficialDesignGuidance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionEvidenceSourceV1 {
    pub source_type: SystemInteractionActionEvidenceSourceTypeV1,
    pub locator: String,
    pub source_content_sha256: Option<String>,
    pub symbol: Option<String>,
    pub observations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionEvidenceV1 {
    pub contract: String,
    pub evidence_id: String,
    pub evidence_version: u8,
    pub kind: SystemInteractionActionEvidenceKindV1,
    pub theme_id: String,
    pub action_id: String,
    pub captured_date: String,
    pub sources: Vec<SystemInteractionActionEvidenceSourceV1>,
    pub conclusions: Vec<String>,
    pub limitations: Vec<String>,
}

impl SystemInteractionActionEvidenceV1 {
    pub fn parse_json(json: &str) -> Result<Self, SystemInteractionStandardError> {
        let value: Self = strict_json(json, "action evidence")?;
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), SystemInteractionStandardError> {
        let expected_id = format!(
            "action_evidence_{}_{}_{}_v1",
            self.theme_id,
            self.action_id,
            self.kind.token()
        );
        let date = self.captured_date.as_bytes();
        let date_shape_valid = date.len() == 10
            && date[0..4].iter().all(u8::is_ascii_digit)
            && date[4] == b'-'
            && date[5..7].iter().all(u8::is_ascii_digit)
            && date[7] == b'-'
            && date[8..10].iter().all(u8::is_ascii_digit);
        if self.contract != SYSTEM_INTERACTION_ACTION_EVIDENCE_CONTRACT
            || self.evidence_id != expected_id
            || self.evidence_version != 1
            || !valid_token(&self.theme_id)
            || !valid_token(&self.action_id)
            || !date_shape_valid
            || self.sources.is_empty()
            || self.sources.len() > 8
            || self.conclusions.is_empty()
            || self.conclusions.len() > 8
            || self.limitations.is_empty()
            || self.limitations.len() > 8
            || has_duplicates(&self.conclusions)
            || has_duplicates(&self.limitations)
            || self
                .conclusions
                .iter()
                .chain(&self.limitations)
                .any(|text| invalid_text(text, 8, 360))
        {
            return fail("action evidence identity or bounded content is invalid");
        }

        let mut source_identities = HashSet::new();
        for source in &self.sources {
            if invalid_text(&source.locator, 8, 512)
                || source
                    .symbol
                    .as_ref()
                    .is_some_and(|symbol| invalid_text(symbol, 8, 360))
                || source.observations.is_empty()
                || source.observations.len() > 8
                || has_duplicates(&source.observations)
                || source
                    .observations
                    .iter()
                    .any(|text| invalid_text(text, 8, 360))
                || !source_identities.insert((source.locator.as_str(), source.symbol.as_deref()))
            {
                return fail("action evidence source is invalid or duplicated");
            }
            match source.source_type {
                SystemInteractionActionEvidenceSourceTypeV1::ProjectSource => {
                    if !source
                        .source_content_sha256
                        .as_deref()
                        .is_some_and(valid_sha256)
                    {
                        return fail("project action evidence requires an exact source hash");
                    }
                }
                SystemInteractionActionEvidenceSourceTypeV1::OfficialDesignGuidance => {
                    if source.source_content_sha256.is_some() {
                        return fail(
                            "unarchived official guidance cannot claim a page-content hash",
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionSchedulingUseCaseV1 {
    pub event_id: String,
    pub trigger_moment: String,
    pub expected_result: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionSchedulingV1 {
    pub scheduler_owner: SystemInteractionActionSchedulerOwnerV1,
    pub coherent_without_parent_event: bool,
    pub use_cases: Vec<SystemInteractionActionSchedulingUseCaseV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionAudibleStructureV1 {
    pub onset_role: String,
    pub body_role: String,
    pub closure_role: String,
    pub complete_arc_without_parent_context: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionReuseScopeV1 {
    pub allowed_event_ids: Vec<String>,
    pub forbidden_event_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionAnchorContrastV1 {
    pub anchor_event_id: String,
    pub anchor_score_sha256: String,
    pub forbidden_phase_ids: Vec<String>,
    pub distinction_rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionLineageV1 {
    pub derived_from_event_phase: bool,
    pub copied_phase_parameters: bool,
    pub requires_parent_context: bool,
    pub source_event_id: Option<String>,
    pub source_phase_id: Option<String>,
    pub source_renderer_function: Option<String>,
    pub source_wav_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionEvidenceRefV1 {
    pub kind: SystemInteractionActionEvidenceKindV1,
    pub evidence_sha256: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionEvidenceRequirementsV1 {
    pub required_kinds: Vec<SystemInteractionActionEvidenceKindV1>,
    pub evidence_refs: Vec<SystemInteractionActionEvidenceRefV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionActionOntologyRecordV1 {
    pub contract: String,
    pub ontology_id: String,
    pub ontology_version: u8,
    pub theme_id: String,
    pub action_id: String,
    pub definition_source: String,
    pub observable_trigger: String,
    pub precondition: String,
    pub causal_state_transition: String,
    pub completed_outcome: String,
    pub standalone_meaning: String,
    pub scheduling: SystemInteractionActionSchedulingV1,
    pub audible_structure: SystemInteractionActionAudibleStructureV1,
    pub reuse_scope: SystemInteractionActionReuseScopeV1,
    pub anchor_contrasts: Vec<SystemInteractionActionAnchorContrastV1>,
    pub lineage: SystemInteractionActionLineageV1,
    pub evidence_requirements: SystemInteractionActionEvidenceRequirementsV1,
}

impl SystemInteractionActionOntologyRecordV1 {
    pub fn parse_json(
        json: &str,
        policy: &SystemInteractionActionOntologyPolicyV1,
    ) -> Result<Self, SystemInteractionStandardError> {
        let value: Self = strict_json(json, "action ontology record")?;
        value.validate(policy)?;
        Ok(value)
    }

    pub fn validate(
        &self,
        policy: &SystemInteractionActionOntologyPolicyV1,
    ) -> Result<(), SystemInteractionStandardError> {
        policy.validate()?;
        let expected_ontology_id =
            format!("action_ontology_{}_{}_v1", self.theme_id, self.action_id);
        if self.contract != SYSTEM_INTERACTION_ACTION_ONTOLOGY_RECORD_CONTRACT
            || self.ontology_id != expected_ontology_id
            || self.ontology_version != 1
            || !valid_token(&self.theme_id)
            || !valid_token(&self.action_id)
            || self.definition_source != "independent_product_outcome"
            || !policy.registered_theme_ids.contains(&self.theme_id)
            || !self.scheduling.coherent_without_parent_event
            || !self.audible_structure.complete_arc_without_parent_context
            || self.lineage.derived_from_event_phase
            || self.lineage.copied_phase_parameters
            || self.lineage.requires_parent_context
            || self.lineage.source_event_id.is_some()
            || self.lineage.source_phase_id.is_some()
            || self.lineage.source_renderer_function.is_some()
            || self.lineage.source_wav_sha256.is_some()
        {
            return fail("action ontology identity, independence, or lineage is invalid");
        }
        if policy
            .forbidden_standalone_identities
            .iter()
            .any(|identity| {
                identity.theme_id == self.theme_id && identity.action_id == self.action_id
            })
        {
            return fail("known internal event phase cannot become a standalone action");
        }

        let core_texts = [
            &self.observable_trigger,
            &self.precondition,
            &self.causal_state_transition,
            &self.completed_outcome,
            &self.standalone_meaning,
        ];
        if core_texts.iter().any(|text| invalid_text(text, 8, 240))
            || core_texts
                .iter()
                .map(|text| normalize_ontology_text(text))
                .collect::<HashSet<_>>()
                .len()
                != core_texts.len()
        {
            return fail("action ontology core meanings are invalid or duplicated");
        }
        let audible_roles = [
            &self.audible_structure.onset_role,
            &self.audible_structure.body_role,
            &self.audible_structure.closure_role,
        ];
        if audible_roles.iter().any(|text| invalid_text(text, 8, 240))
            || audible_roles
                .iter()
                .map(|text| normalize_ontology_text(text))
                .collect::<HashSet<_>>()
                .len()
                != audible_roles.len()
        {
            return fail("action ontology audible structure is invalid or duplicated");
        }

        if self.scheduling.use_cases.is_empty()
            || self.scheduling.use_cases.len() > 8
            || self.reuse_scope.allowed_event_ids.is_empty()
            || self.reuse_scope.allowed_event_ids.len() > 16
            || self.reuse_scope.forbidden_event_ids.is_empty()
            || self.reuse_scope.forbidden_event_ids.len() > 16
            || has_duplicates(&self.reuse_scope.allowed_event_ids)
            || has_duplicates(&self.reuse_scope.forbidden_event_ids)
        {
            return fail("action ontology scheduling or reuse cardinality is invalid");
        }
        let mut use_case_ids = HashSet::new();
        for use_case in &self.scheduling.use_cases {
            if !valid_token(&use_case.event_id)
                || !use_case_ids.insert(use_case.event_id.as_str())
                || invalid_text(&use_case.trigger_moment, 8, 240)
                || invalid_text(&use_case.expected_result, 8, 240)
                || !self
                    .reuse_scope
                    .allowed_event_ids
                    .contains(&use_case.event_id)
            {
                return fail("action ontology scheduling use case is invalid");
            }
        }
        if self
            .reuse_scope
            .allowed_event_ids
            .iter()
            .chain(&self.reuse_scope.forbidden_event_ids)
            .any(|event_id| !valid_token(event_id))
            || self
                .reuse_scope
                .allowed_event_ids
                .iter()
                .any(|event_id| self.reuse_scope.forbidden_event_ids.contains(event_id))
        {
            return fail("action ontology allowed and forbidden reuse scopes are invalid");
        }

        if self.anchor_contrasts.is_empty() || self.anchor_contrasts.len() > 8 {
            return fail("action ontology anchor contrast cardinality is invalid");
        }
        let mut anchor_ids = HashSet::new();
        for contrast in &self.anchor_contrasts {
            if !valid_token(&contrast.anchor_event_id)
                || !anchor_ids.insert(contrast.anchor_event_id.as_str())
                || !valid_sha256(&contrast.anchor_score_sha256)
                || contrast.forbidden_phase_ids.is_empty()
                || contrast.forbidden_phase_ids.len() > 3
                || has_duplicates(&contrast.forbidden_phase_ids)
                || contrast
                    .forbidden_phase_ids
                    .iter()
                    .any(|phase_id| !valid_token(phase_id))
                || contrast.forbidden_phase_ids.contains(&self.action_id)
                || !self
                    .reuse_scope
                    .forbidden_event_ids
                    .contains(&contrast.anchor_event_id)
                || invalid_text(&contrast.distinction_rationale, 8, 240)
            {
                return fail("action ontology anchor contrast is invalid");
            }
        }

        let required_kinds = &self.evidence_requirements.required_kinds;
        let evidence_refs = &self.evidence_requirements.evidence_refs;
        if required_kinds.is_empty()
            || required_kinds.len() > 4
            || has_duplicates(required_kinds)
            || required_kinds.len() != evidence_refs.len()
        {
            return fail("action ontology evidence requirement cardinality is invalid");
        }
        let mut evidence_kinds = HashSet::new();
        for evidence in evidence_refs {
            if !evidence_kinds.insert(evidence.kind)
                || !required_kinds.contains(&evidence.kind)
                || !valid_sha256(&evidence.evidence_sha256)
                || invalid_text(&evidence.description, 8, 240)
            {
                return fail("action ontology evidence binding is invalid");
            }
        }
        Ok(())
    }
}

/// Closes an action ontology's evidence references against strict, canonical evidence records.
///
/// # Errors
///
/// Returns an error when a record is missing, duplicated, rebound to another theme/action/kind, or
/// its canonical SHA-256 differs from the ontology reference.
pub fn validate_action_ontology_evidence_closure(
    ontology: &SystemInteractionActionOntologyRecordV1,
    policy: &SystemInteractionActionOntologyPolicyV1,
    evidence: &[SystemInteractionActionEvidenceV1],
) -> Result<(), SystemInteractionStandardError> {
    ontology.validate(policy)?;
    if evidence.len() != ontology.evidence_requirements.evidence_refs.len() {
        return fail("action evidence document count does not close ontology references");
    }
    let mut by_kind = HashMap::new();
    for item in evidence {
        item.validate()?;
        if item.theme_id != ontology.theme_id
            || item.action_id != ontology.action_id
            || by_kind.insert(item.kind, item).is_some()
        {
            return fail("action evidence theme, action, or kind binding is invalid");
        }
    }
    for reference in &ontology.evidence_requirements.evidence_refs {
        let item = by_kind.get(&reference.kind).ok_or_else(|| {
            SystemInteractionStandardError::new(format!(
                "action evidence is missing: {}",
                reference.kind.token()
            ))
        })?;
        let actual = crate::canonical_sha256(item).map_err(|error| {
            SystemInteractionStandardError::new(format!(
                "could not hash action evidence {}: {error}",
                reference.kind.token()
            ))
        })?;
        if actual != reference.evidence_sha256 {
            return fail(format!(
                "action evidence canonical hash binding drifted: {}",
                reference.kind.token()
            ));
        }
    }
    Ok(())
}

/// Validates that a score is bound to a pre-render ontology and does not merely rename or
/// near-recreate one of the parent anchor's prohibited internal phases.
///
/// # Errors
///
/// Returns an error when ontology/policy identity is invalid, an exact anchor is missing, or a
/// candidate phase remains materially and temporally equivalent to a forbidden parent phase.
pub fn validate_action_ontology_candidate_score(
    ontology: &SystemInteractionActionOntologyRecordV1,
    policy: &SystemInteractionActionOntologyPolicyV1,
    candidate: &crate::SystemInteractionEventScoreV1,
    anchors: &[crate::SystemInteractionEventScoreV1],
) -> Result<(), SystemInteractionStandardError> {
    ontology.validate(policy)?;
    candidate.validate().map_err(|error| {
        SystemInteractionStandardError::new(format!("candidate event score is invalid: {error}"))
    })?;
    if candidate.theme_id != ontology.theme_id || candidate.event_id != ontology.action_id {
        return fail("candidate score does not bind the ontology theme/action identity");
    }
    if !ontology
        .anchor_contrasts
        .iter()
        .any(|contrast| contrast.anchor_event_id == candidate.anchor_event_id)
    {
        return fail("candidate score anchor is outside the ontology contrast set");
    }

    for contrast in &ontology.anchor_contrasts {
        let mut exact_anchor = None;
        for anchor in anchors {
            anchor.validate().map_err(|error| {
                SystemInteractionStandardError::new(format!(
                    "anchor event score is invalid: {error}"
                ))
            })?;
            let hash = crate::canonical_sha256(anchor).map_err(|error| {
                SystemInteractionStandardError::new(format!(
                    "could not hash anchor event score: {error}"
                ))
            })?;
            if anchor.event_id == contrast.anchor_event_id && hash == contrast.anchor_score_sha256 {
                exact_anchor = Some(anchor);
                break;
            }
        }
        let anchor = exact_anchor.ok_or_else(|| {
            SystemInteractionStandardError::new(format!(
                "exact anchor score binding is missing: {}",
                contrast.anchor_event_id
            ))
        })?;
        if anchor.theme_id != ontology.theme_id {
            return fail("action ontology anchor theme binding drifted");
        }
        let forbidden = contrast
            .forbidden_phase_ids
            .iter()
            .map(|phase_id| {
                anchor
                    .phases
                    .iter()
                    .find(|phase| phase.phase_id == *phase_id)
                    .ok_or_else(|| {
                        SystemInteractionStandardError::new(format!(
                            "forbidden anchor phase binding is missing: {phase_id}"
                        ))
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if candidate.phases.iter().any(|candidate_phase| {
            forbidden
                .iter()
                .any(|anchor_phase| action_phase_is_near_parent(candidate_phase, anchor_phase))
        }) {
            return fail(format!(
                "candidate score near-recreates a forbidden parent phase: {}",
                contrast.anchor_event_id
            ));
        }
    }
    Ok(())
}

fn action_phase_is_near_parent(
    candidate: &crate::SystemInteractionEventScorePhaseV1,
    anchor: &crate::SystemInteractionEventScorePhaseV1,
) -> bool {
    let duration_tolerance = 20_u32.max(anchor.duration_ms.div_ceil(10));
    candidate.source_kind == anchor.source_kind
        && candidate.source_role == anchor.source_role
        && candidate.entry_behavior == anchor.entry_behavior
        && candidate.material_motion == anchor.material_motion
        && candidate.state_model_id == anchor.state_model_id
        && candidate.duration_ms.abs_diff(anchor.duration_ms) <= duration_tolerance
        && candidate
            .noise_weight_milli
            .abs_diff(anchor.noise_weight_milli)
            <= 50
}

fn validate_evidence_refs(
    refs: &SystemInteractionEvidenceRefsV1,
) -> Result<(), SystemInteractionStandardError> {
    for hash in [
        refs.wav_sha256.as_deref(),
        refs.machine_preflight_receipt_sha256.as_deref(),
        refs.human_review_receipt_sha256.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if !valid_sha256(hash) {
            return fail("node evidence reference is not lowercase SHA-256");
        }
    }
    if refs.machine_preflight_receipt_sha256.is_some() && refs.wav_sha256.is_none()
        || refs.human_review_receipt_sha256.is_some()
            && refs.machine_preflight_receipt_sha256.is_none()
    {
        return fail("node evidence references are not a closed render/preflight/human chain");
    }
    Ok(())
}

fn strict_json<T>(json: &str, label: &str) -> Result<T, SystemInteractionStandardError>
where
    T: for<'de> Deserialize<'de>,
{
    serde_json::from_str(json).map_err(|error| {
        SystemInteractionStandardError::new(format!("{label} JSON is invalid: {error}"))
    })
}

fn valid_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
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

fn invalid_text(value: &str, minimum: usize, maximum: usize) -> bool {
    let trimmed = value.trim();
    let count = trimmed.chars().count();
    count < minimum || count > maximum || trimmed.chars().any(char::is_control)
}

fn normalize_ontology_text(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has_duplicates<T>(values: &[T]) -> bool
where
    T: Eq + std::hash::Hash,
{
    let mut seen = HashSet::new();
    values.iter().any(|value| !seen.insert(value))
}

fn fail<T>(message: impl Into<String>) -> Result<T, SystemInteractionStandardError> {
    Err(SystemInteractionStandardError::new(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> SystemInteractionSlotCatalogV1 {
        SystemInteractionSlotCatalogV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-slot-catalog.v1.json"
        ))
        .expect("approved catalog")
    }

    fn profile() -> SystemInteractionRequiredProfileV1 {
        SystemInteractionRequiredProfileV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json"
        ))
        .expect("approved profile")
    }

    #[test]
    fn catalog_profile_and_action_ontology_are_strict() {
        assert_eq!(catalog().slots.len(), 28);
        assert_eq!(profile().required_slots.len(), 20);
        let policy = SystemInteractionActionOntologyPolicyV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-action-ontology-policy.v1.json"
        ))
        .expect("frozen action ontology policy");
        SystemInteractionActionOntologyRecordV1::parse_json(
            include_str!(
                "../../../tests/fixtures/sfx/system-interaction-action-ontology.fixture.v1.json"
            ),
            &policy,
        )
        .expect("strict pre-render action ontology fixture");
    }

    #[test]
    fn action_ontology_rejects_parent_phase_rebranding_and_self_claimed_status() {
        let policy = SystemInteractionActionOntologyPolicyV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-action-ontology-policy.v1.json"
        ))
        .expect("frozen action ontology policy");
        let fixture = include_str!(
            "../../../tests/fixtures/sfx/system-interaction-action-ontology.fixture.v1.json"
        );
        SystemInteractionActionOntologyRecordV1::parse_json(fixture, &policy)
            .expect("valid ontology fixture");

        let mut value: serde_json::Value =
            serde_json::from_str(fixture).expect("ontology fixture JSON");
        value["status"] = serde_json::json!("qualified");
        assert!(
            SystemInteractionActionOntologyRecordV1::parse_json(&value.to_string(), &policy)
                .is_err()
        );

        let mut value: serde_json::Value =
            serde_json::from_str(fixture).expect("ontology fixture JSON");
        value["lineage"]["derivedFromEventPhase"] = serde_json::json!(true);
        value["lineage"]["sourceEventId"] = serde_json::json!("data_sync_completed");
        value["lineage"]["sourcePhaseId"] = serde_json::json!("data_register");
        assert!(
            SystemInteractionActionOntologyRecordV1::parse_json(&value.to_string(), &policy)
                .is_err()
        );

        let mut value: serde_json::Value =
            serde_json::from_str(fixture).expect("ontology fixture JSON");
        value["actionId"] = serde_json::json!("data_register");
        value["ontologyId"] = serde_json::json!("action_ontology_clean_digital_data_register_v1");
        assert!(
            SystemInteractionActionOntologyRecordV1::parse_json(&value.to_string(), &policy)
                .is_err()
        );

        let mut value: serde_json::Value =
            serde_json::from_str(fixture).expect("ontology fixture JSON");
        value["actionId"] = serde_json::json!("renamed_parent_phase");
        value["ontologyId"] =
            serde_json::json!("action_ontology_clean_digital_renamed_parent_phase_v1");
        value["anchorContrasts"][0]["forbiddenPhaseIds"]
            .as_array_mut()
            .expect("forbidden phase fixture array")
            .push(serde_json::json!("renamed_parent_phase"));
        assert!(
            SystemInteractionActionOntologyRecordV1::parse_json(&value.to_string(), &policy)
                .is_err()
        );

        let ontology = SystemInteractionActionOntologyRecordV1::parse_json(fixture, &policy)
            .expect("valid ontology fixture");
        let anchor = crate::SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
        ))
        .expect("clean anchor score");
        let mut distinct = crate::SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
        ))
        .expect("distinct score fixture");
        distinct.event_id.clone_from(&ontology.action_id);
        validate_action_ontology_candidate_score(&ontology, &policy, &distinct, &[anchor.clone()])
            .expect("ontology-bound distinct score");

        let mut renamed_copy = crate::SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-data-register.v1.json"
        ))
        .expect("old phase score fixture");
        renamed_copy.event_id.clone_from(&ontology.action_id);
        renamed_copy.phases[0].phase_id = "renamed_registration_phase".to_owned();
        renamed_copy.phases[0].render_functions =
            vec!["_render_renamed_registration_phase".to_owned()];
        assert!(
            validate_action_ontology_candidate_score(&ontology, &policy, &renamed_copy, &[anchor],)
                .is_err()
        );
    }

    #[test]
    fn production_action_ontology_closes_exact_product_and_scheduling_evidence() {
        let policy = SystemInteractionActionOntologyPolicyV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-action-ontology-policy.v1.json"
        ))
        .expect("frozen action ontology policy");
        let ontology = SystemInteractionActionOntologyRecordV1::parse_json(
            include_str!(
                "../../../schemas/sfx/qualification/system-interaction-action-ontology.clean-digital-service-link-established.v1.json"
            ),
            &policy,
        )
        .expect("production service-link ontology");
        let product = SystemInteractionActionEvidenceV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.product-behavior.v1.json"
        ))
        .expect("product behavior evidence");
        let scheduling = SystemInteractionActionEvidenceV1::parse_json(include_str!(
            "../../../schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.scheduling-integration.v1.json"
        ))
        .expect("scheduling integration evidence");
        validate_action_ontology_evidence_closure(
            &ontology,
            &policy,
            &[product.clone(), scheduling.clone()],
        )
        .expect("exact evidence closure");

        let mut rebound = product;
        rebound.conclusions[0] =
            "A changed behavior conclusion must invalidate the frozen evidence binding.".to_owned();
        assert!(
            validate_action_ontology_evidence_closure(&ontology, &policy, &[rebound, scheduling])
                .is_err()
        );
    }

    #[test]
    fn catalog_hash_profile_minimum_and_unknown_status_fail_closed() {
        let mut value: serde_json::Value = serde_json::from_str(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-slot-catalog.v1.json"
        ))
        .expect("catalog json");
        value["slots"][0]["attributes"]["weight"] = serde_json::json!("w3_committed");
        assert!(SystemInteractionSlotCatalogV1::parse_json(&value.to_string()).is_err());

        let mut value: serde_json::Value = serde_json::from_str(include_str!(
            "../../../schemas/sfx/qualification/system-interaction-required-profile.flagship-general.v1.json"
        ))
        .expect("profile json");
        value["slotClosurePolicy"]["allowedBySlot"]["warning"] =
            serde_json::json!(["native", "silent"]);
        assert!(SystemInteractionRequiredProfileV1::parse_json(&value.to_string()).is_err());
    }

    #[test]
    fn fixture_graph_closes_profile_without_claiming_quality() {
        let graph = SystemInteractionThemeDerivationGraphV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-theme-derivation-graph.fixture.v1.json"
        ))
        .expect("strict graph JSON");
        graph
            .validate(&catalog(), &profile())
            .expect("valid fixture graph");
        assert!(
            graph
                .nodes
                .iter()
                .all(|node| node.evidence_stage() == SystemInteractionEvidenceStage::Planned)
        );
    }

    #[test]
    fn graph_rejects_status_axis_changes_and_reducible_compounds() {
        let raw = include_str!(
            "../../../tests/fixtures/sfx/system-interaction-theme-derivation-graph.fixture.v1.json"
        );
        let mut value: serde_json::Value = serde_json::from_str(raw).expect("graph json");
        value["nodes"][0]["status"] = serde_json::json!("qualified_A");
        assert!(SystemInteractionThemeDerivationGraphV1::parse_json(&value.to_string()).is_err());

        let mut graph = SystemInteractionThemeDerivationGraphV1::parse_json(raw).expect("graph");
        graph.nodes[1].node_kind = SystemInteractionNodeKind::Derived;
        graph.nodes[1].score_family_id = graph.nodes[0].score_family_id.clone();
        graph.primary_edges.push(SystemInteractionDerivationEdgeV1 {
            edge_id: "invalid_axis_change".into(),
            from_slot: "confirm_light".into(),
            to_slot: "notify".into(),
            primary_relation_kind: SystemInteractionRelationKind::Compound,
            semantic_operations: vec![
                SystemInteractionSemanticOperationV1 {
                    dimension: SystemInteractionSemanticDimension::Valence,
                    from_value: "positive".into(),
                    to_value: "neutral".into(),
                },
                SystemInteractionSemanticOperationV1 {
                    dimension: SystemInteractionSemanticDimension::Weight,
                    from_value: "w2_light".into(),
                    to_value: "w2_light".into(),
                },
            ],
            transform_id: "fixture_transform".into(),
            audible_cue_bindings: BTreeMap::from([
                (
                    SystemInteractionSemanticDimension::Valence,
                    SystemInteractionCueBindingV1 {
                        primary_cue: SystemInteractionAudibleCue::ClosureSettled,
                        secondary_cue: None,
                    },
                ),
                (
                    SystemInteractionSemanticDimension::Weight,
                    SystemInteractionCueBindingV1 {
                        primary_cue: SystemInteractionAudibleCue::TransientWeightIncrease,
                        secondary_cue: None,
                    },
                ),
            ]),
            machine_tolerance_contract: SystemInteractionToleranceRefV1 {
                contract_id: "fixture_tolerance".into(),
                contract_sha256: "1".repeat(64),
            },
            required_human_question: "能否听出两个结果的差异？".into(),
        });
        assert!(graph.validate(&catalog(), &profile()).is_err());
    }
}
