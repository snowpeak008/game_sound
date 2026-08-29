use std::{collections::HashSet, fmt};

use serde::{Deserialize, Serialize};

pub const SYSTEM_INTERACTION_EVENT_SCORE_CONTRACT: &str = "timbre_system_sound_event_score_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionPhaseTopology {
    SingleContinuousAction,
    SeparatedMarkThenSettle,
    ContactThenLatch,
    ContinuousStateTransition,
    RequestThenAcknowledgement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionScoreSourceKind {
    FmOperatorGraph,
    ModalResonator,
    MassSpringState,
    FilteredNoiseBody,
    ImpulseExcitation,
    BandLimitedHarmonic,
    SwitchedCircuitState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionScoreSourceRole {
    PrimaryCausalBody,
    SubordinateTexture,
    Closure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionPhaseEntryBehavior {
    Onset,
    ContinuousTransfer,
    SubordinateTexture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionEnergyRelation {
    ContinuousTransfer,
    IndependentReexcitation,
    SettledThenNewAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionTopologyChangeDimension {
    PhaseCount,
    PhaseTopology,
    SourceMechanism,
    EnergyTransfer,
    MaterialMotion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionEventScorePhaseV1 {
    pub phase_id: String,
    pub causal_role: String,
    pub source_kind: SystemInteractionScoreSourceKind,
    pub source_role: SystemInteractionScoreSourceRole,
    pub entry_behavior: SystemInteractionPhaseEntryBehavior,
    pub material_motion: String,
    pub state_model_id: Option<String>,
    pub start_ms: u32,
    pub duration_ms: u32,
    pub noise_weight_milli: u16,
    pub render_functions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionEventScoreTransitionV1 {
    pub from: String,
    pub to: String,
    pub energy_relation: SystemInteractionEnergyRelation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionEventScoreV1 {
    pub contract: String,
    pub theme_id: String,
    pub event_id: String,
    pub anchor_event_id: String,
    pub engine_render_function: String,
    pub engine_source_sha256: String,
    pub phase_topology: SystemInteractionPhaseTopology,
    pub phases: Vec<SystemInteractionEventScorePhaseV1>,
    pub transitions: Vec<SystemInteractionEventScoreTransitionV1>,
    pub declared_topology_change_dimensions: Vec<SystemInteractionTopologyChangeDimension>,
    pub frozen_noise_seed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionEventScoreError {
    message: String,
}

impl SystemInteractionEventScoreError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SystemInteractionEventScoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SystemInteractionEventScoreError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionEventScoreComparison {
    pub passed: bool,
    pub actual_change_dimensions: Vec<SystemInteractionTopologyChangeDimension>,
    pub error_codes: Vec<&'static str>,
}

impl SystemInteractionEventScoreV1 {
    /// Strictly decodes and validates one internal system-sound event score.
    ///
    /// # Errors
    ///
    /// Returns an error for unknown fields, noncanonical identifiers, invalid ranges,
    /// disconnected transitions, duplicate declarations, or dishonest noise seed state.
    pub fn parse_json(json: &str) -> Result<Self, SystemInteractionEventScoreError> {
        let score: Self = serde_json::from_str(json).map_err(|error| {
            SystemInteractionEventScoreError::new(format!("event score JSON is invalid: {error}"))
        })?;
        score.validate()?;
        Ok(score)
    }

    /// # Errors
    ///
    /// Returns an error when the score violates the executable V1 contract.
    pub fn validate(&self) -> Result<(), SystemInteractionEventScoreError> {
        if self.contract != SYSTEM_INTERACTION_EVENT_SCORE_CONTRACT {
            return Err(SystemInteractionEventScoreError::new(
                "event score contract is not V1",
            ));
        }
        for (label, value) in [
            ("theme_id", self.theme_id.as_str()),
            ("event_id", self.event_id.as_str()),
            ("anchor_event_id", self.anchor_event_id.as_str()),
        ] {
            if !valid_token(value) {
                return Err(SystemInteractionEventScoreError::new(format!(
                    "{label} is not a canonical snake_case token"
                )));
            }
        }
        if !valid_function_token(&self.engine_render_function) {
            return Err(SystemInteractionEventScoreError::new(
                "engine_render_function is not canonical",
            ));
        }
        if !valid_sha256(&self.engine_source_sha256) {
            return Err(SystemInteractionEventScoreError::new(
                "engine_source_sha256 is not lowercase SHA-256",
            ));
        }
        if !(1..=3).contains(&self.phases.len()) {
            return Err(SystemInteractionEventScoreError::new(
                "event score must contain one to three phases",
            ));
        }
        let mut phase_ids = HashSet::new();
        let mut previous_start = None;
        let mut has_noise = false;
        for (index, phase) in self.phases.iter().enumerate() {
            if !valid_token(&phase.phase_id)
                || !valid_token(&phase.causal_role)
                || !valid_token(&phase.material_motion)
                || phase
                    .state_model_id
                    .as_deref()
                    .is_some_and(|value| !valid_token(value))
                || !phase_ids.insert(phase.phase_id.as_str())
                || phase.duration_ms == 0
                || phase.duration_ms > 5_000
                || phase.start_ms > 5_000
                || phase.noise_weight_milli > 1_000
                || phase.render_functions.is_empty()
                || phase.render_functions.len() > 16
                || (index == 0
                    && phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset)
                || (phase.entry_behavior == SystemInteractionPhaseEntryBehavior::SubordinateTexture
                    && phase.source_role != SystemInteractionScoreSourceRole::SubordinateTexture)
            {
                return Err(SystemInteractionEventScoreError::new(
                    "event score phase identity, range, or cardinality is invalid",
                ));
            }
            if previous_start.is_some_and(|start| phase.start_ms < start) {
                return Err(SystemInteractionEventScoreError::new(
                    "event score phases are not ordered by start_ms",
                ));
            }
            previous_start = Some(phase.start_ms);
            let mut functions = HashSet::new();
            if phase
                .render_functions
                .iter()
                .any(|function| !valid_function_token(function) || !functions.insert(function))
            {
                return Err(SystemInteractionEventScoreError::new(
                    "phase render_functions are invalid or duplicated",
                ));
            }
            has_noise |= phase.noise_weight_milli > 0;
        }
        if self.transitions.len() != self.phases.len() - 1 {
            return Err(SystemInteractionEventScoreError::new(
                "transition count does not close the phase sequence",
            ));
        }
        for (index, transition) in self.transitions.iter().enumerate() {
            if transition.from != self.phases[index].phase_id
                || transition.to != self.phases[index + 1].phase_id
            {
                return Err(SystemInteractionEventScoreError::new(
                    "transitions must connect adjacent phases in order",
                ));
            }
            let next_entry = self.phases[index + 1].entry_behavior;
            if (transition.energy_relation == SystemInteractionEnergyRelation::ContinuousTransfer)
                != (next_entry == SystemInteractionPhaseEntryBehavior::ContinuousTransfer)
            {
                return Err(SystemInteractionEventScoreError::new(
                    "continuous energy transfer and phase entry behavior do not agree",
                ));
            }
        }
        let mut dimensions = HashSet::new();
        if self
            .declared_topology_change_dimensions
            .iter()
            .any(|dimension| !dimensions.insert(*dimension))
        {
            return Err(SystemInteractionEventScoreError::new(
                "topology change dimensions are duplicated",
            ));
        }
        if has_noise != self.frozen_noise_seed.is_some() {
            return Err(SystemInteractionEventScoreError::new(
                "noise participation and frozen_noise_seed do not agree",
            ));
        }
        Ok(())
    }
}

/// Compares a candidate against its exact accepted anchor and applies architecture rules.
///
/// # Errors
///
/// Returns an error if either input is structurally invalid.
pub fn compare_system_interaction_event_scores(
    anchor: &SystemInteractionEventScoreV1,
    candidate: &SystemInteractionEventScoreV1,
) -> Result<SystemInteractionEventScoreComparison, SystemInteractionEventScoreError> {
    anchor.validate()?;
    candidate.validate()?;
    let mut errors = Vec::new();
    if anchor.theme_id != candidate.theme_id {
        errors.push("anchor_theme_mismatch");
    }
    if candidate.anchor_event_id != anchor.event_id {
        errors.push("anchor_event_binding_mismatch");
    }
    let changes = [
        (
            SystemInteractionTopologyChangeDimension::PhaseCount,
            anchor.phases.len() != candidate.phases.len(),
        ),
        (
            SystemInteractionTopologyChangeDimension::PhaseTopology,
            anchor.phase_topology != candidate.phase_topology,
        ),
        (
            SystemInteractionTopologyChangeDimension::SourceMechanism,
            anchor
                .phases
                .iter()
                .map(|phase| phase.source_kind)
                .ne(candidate.phases.iter().map(|phase| phase.source_kind)),
        ),
        (
            SystemInteractionTopologyChangeDimension::EnergyTransfer,
            anchor
                .transitions
                .iter()
                .map(|transition| transition.energy_relation)
                .ne(candidate
                    .transitions
                    .iter()
                    .map(|transition| transition.energy_relation)),
        ),
        (
            SystemInteractionTopologyChangeDimension::MaterialMotion,
            anchor
                .phases
                .iter()
                .map(|phase| phase.material_motion.as_str())
                .ne(candidate
                    .phases
                    .iter()
                    .map(|phase| phase.material_motion.as_str())),
        ),
    ];
    let actual_change_dimensions = changes
        .iter()
        .filter_map(|(dimension, changed)| changed.then_some(*dimension))
        .collect::<Vec<_>>();
    let declared = candidate
        .declared_topology_change_dimensions
        .iter()
        .copied()
        .collect::<HashSet<_>>();
    if declared.is_empty() {
        errors.push("candidate_declares_no_topology_change");
    }
    if changes
        .iter()
        .any(|(dimension, changed)| declared.contains(dimension) && !changed)
    {
        errors.push("declared_topology_change_not_real");
    }
    if changes
        .iter()
        .any(|(dimension, changed)| *changed && !declared.contains(dimension))
    {
        errors.push("actual_topology_change_not_declared");
    }
    if actual_change_dimensions.is_empty() {
        errors.push("candidate_reuses_anchor_audible_topology");
    }
    errors.extend(audit_system_interaction_score_architecture(candidate)?);
    errors.dedup();
    Ok(SystemInteractionEventScoreComparison {
        passed: errors.is_empty(),
        actual_change_dimensions,
        error_codes: errors,
    })
}

/// Applies architecture truthfulness rules that are independent of an accepted comparator.
///
/// Root anchors and later expansions both use this audit so a first theme artifact cannot bypass
/// the continuous-state and noise-source rules merely because it has no accepted anchor yet.
///
/// # Errors
/// Returns an error when the score itself is structurally invalid.
pub fn audit_system_interaction_score_architecture(
    score: &SystemInteractionEventScoreV1,
) -> Result<Vec<&'static str>, SystemInteractionEventScoreError> {
    score.validate()?;
    let mut errors = Vec::new();
    for phase in &score.phases {
        if phase.source_role == SystemInteractionScoreSourceRole::PrimaryCausalBody
            && phase.duration_ms > 40
            && phase.noise_weight_milli > 350
        {
            errors.push("sustained_primary_causal_body_uses_noise");
        }
        if phase.source_kind == SystemInteractionScoreSourceKind::FilteredNoiseBody
            && phase.source_role != SystemInteractionScoreSourceRole::SubordinateTexture
        {
            errors.push("filtered_noise_masquerades_as_material");
        }
    }
    for (index, transition) in score.transitions.iter().enumerate() {
        if transition.energy_relation == SystemInteractionEnergyRelation::ContinuousTransfer
            && (score.phases[index].state_model_id.is_none()
                || score.phases[index].state_model_id != score.phases[index + 1].state_model_id)
        {
            errors.push("continuous_energy_state_mismatch");
        }
    }
    if score.phase_topology == SystemInteractionPhaseTopology::ContinuousStateTransition {
        let state_models = score
            .phases
            .iter()
            .map(|phase| phase.state_model_id.as_deref())
            .collect::<HashSet<_>>();
        let continuous = score.transitions.iter().all(|transition| {
            transition.energy_relation == SystemInteractionEnergyRelation::ContinuousTransfer
        });
        if state_models.len() != 1 || state_models.contains(&None) || !continuous {
            errors.push("mechanical_energy_disconnected");
        }
    }
    errors.dedup();
    Ok(errors)
}

fn valid_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn valid_function_token(value: &str) -> bool {
    let stripped = value.strip_prefix('_').unwrap_or(value);
    valid_token(stripped)
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::{SystemInteractionEventScoreV1, compare_system_interaction_event_scores};

    fn anchor() -> SystemInteractionEventScoreV1 {
        SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
        ))
        .expect("canonical anchor")
    }

    fn candidate() -> SystemInteractionEventScoreV1 {
        SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
        ))
        .expect("canonical candidate")
    }

    #[test]
    fn strict_score_and_distinct_candidate_pass() {
        let comparison = compare_system_interaction_event_scores(&anchor(), &candidate())
            .expect("compare scores");
        assert!(comparison.passed);
        assert_eq!(comparison.actual_change_dimensions.len(), 5);
        assert!(comparison.error_codes.is_empty());
    }

    #[test]
    fn topology_reuse_noise_and_mechanical_disconnect_fail_closed() {
        let anchor = anchor();
        let mut reused = anchor.clone();
        reused.event_id = "credential_verified".to_owned();
        reused.anchor_event_id = anchor.event_id.clone();
        reused.declared_topology_change_dimensions =
            vec![super::SystemInteractionTopologyChangeDimension::SourceMechanism];
        let comparison = compare_system_interaction_event_scores(&anchor, &reused)
            .expect("compare reused topology");
        assert!(
            comparison
                .error_codes
                .contains(&"candidate_reuses_anchor_audible_topology")
        );
        assert!(
            comparison
                .error_codes
                .contains(&"declared_topology_change_not_real")
        );

        let mut disconnected = anchor.clone();
        disconnected.event_id = "toggle_engaged".to_owned();
        disconnected.anchor_event_id = anchor.event_id.clone();
        disconnected.phase_topology =
            super::SystemInteractionPhaseTopology::ContinuousStateTransition;
        disconnected.phases[0].source_kind =
            super::SystemInteractionScoreSourceKind::FilteredNoiseBody;
        disconnected.phases[0].source_role =
            super::SystemInteractionScoreSourceRole::PrimaryCausalBody;
        disconnected.phases[0].duration_ms = 158;
        disconnected.phases[0].noise_weight_milli = 700;
        disconnected.frozen_noise_seed = Some(7);
        disconnected.declared_topology_change_dimensions = vec![
            super::SystemInteractionTopologyChangeDimension::PhaseTopology,
            super::SystemInteractionTopologyChangeDimension::SourceMechanism,
        ];
        let comparison = compare_system_interaction_event_scores(&anchor, &disconnected)
            .expect("compare disconnected mechanics");
        assert!(
            comparison
                .error_codes
                .contains(&"sustained_primary_causal_body_uses_noise")
        );
        assert!(
            comparison
                .error_codes
                .contains(&"filtered_noise_masquerades_as_material")
        );
        assert!(
            comparison
                .error_codes
                .contains(&"mechanical_energy_disconnected")
        );
    }

    #[test]
    fn unknown_fields_and_noise_seed_drift_fail_closed() {
        let mut value: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
        ))
        .expect("fixture JSON");
        value["future"] = serde_json::json!(true);
        assert!(SystemInteractionEventScoreV1::parse_json(&value.to_string()).is_err());

        let mut value: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
        ))
        .expect("fixture JSON");
        value["frozen_noise_seed"] = serde_json::json!(9);
        assert!(SystemInteractionEventScoreV1::parse_json(&value.to_string()).is_err());
    }
}
