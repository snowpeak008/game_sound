use std::{collections::HashSet, fmt};

use serde::{Deserialize, Serialize};

use crate::{
    SystemInteractionActionEvidenceV1, SystemInteractionActionOntologyPolicyV1,
    SystemInteractionActionOntologyRecordV1, SystemInteractionEventScoreV1,
    SystemInteractionPhaseEntryBehavior, audit_causal_audibility,
    audit_system_interaction_score_architecture, causal_audibility_contract_for_score,
    compare_system_interaction_event_scores, system_interaction_action_ontology_identity_required,
    system_interaction_standalone_action_identity_forbidden,
    validate_action_ontology_candidate_score, validate_action_ontology_evidence_closure,
};

pub const SYSTEM_INTERACTION_CANDIDATE_PREFLIGHT_CONTRACT: &str =
    "timbre_system_interaction_candidate_preflight_v1";
pub const SYSTEM_INTERACTION_ROOT_ANCHOR_PREFLIGHT_CONTRACT: &str =
    "timbre_system_interaction_root_anchor_preflight_v1";
const SAMPLE_RATE_HZ: u32 = 48_000;
const CHANNELS: u16 = 2;
const SAMPLE_WIDTH_BITS: u16 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionEnginePhaseAuditV1 {
    pub phase_id: String,
    pub render_functions: Vec<String>,
    pub observed_noise_weight_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionScoreDrivenRenderV1 {
    /// Exact source bytes used to construct the trusted renderer implementation.
    ///
    /// The application hashes these bytes itself. A renderer-reported digest is deliberately not
    /// accepted as evidence because it could drift independently from the executed source.
    pub engine_source_bytes: Vec<u8>,
    pub phase_audits: Vec<SystemInteractionEnginePhaseAuditV1>,
    pub wav_bytes: Vec<u8>,
}

pub trait SystemInteractionScoreDrivenRendererPort: Send + Sync {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionCandidatePreflightReceiptV1 {
    pub contract: String,
    pub theme_id: String,
    pub anchor_event_id: String,
    pub candidate_event_id: String,
    pub anchor_score_sha256: String,
    pub candidate_score_sha256: String,
    pub engine_source_sha256: Option<String>,
    pub candidate_wav_sha256: Option<String>,
    pub causal_audibility_registry_sha256: Option<String>,
    pub causal_phase_legibility_passed: bool,
    pub causal_radiation_passed: bool,
    pub detected_onset_times_ms: Vec<u32>,
    pub passed: bool,
    pub review_pack_allowed: bool,
    pub error_codes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionRootAnchorPreflightReceiptV1 {
    pub contract: String,
    pub theme_id: String,
    pub event_id: String,
    pub score_sha256: String,
    pub engine_source_sha256: Option<String>,
    pub wav_sha256: Option<String>,
    pub causal_audibility_registry_sha256: Option<String>,
    pub causal_phase_legibility_passed: bool,
    pub causal_radiation_passed: bool,
    pub detected_onset_times_ms: Vec<u32>,
    pub passed: bool,
    pub review_pack_allowed: bool,
    pub error_codes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionCandidatePipelineError {
    message: String,
}

impl SystemInteractionCandidatePipelineError {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SystemInteractionCandidatePipelineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SystemInteractionCandidatePipelineError {}

#[derive(Debug)]
pub struct SystemInteractionCandidatePipeline<R> {
    renderer: R,
}

impl<R> SystemInteractionCandidatePipeline<R>
where
    R: SystemInteractionScoreDrivenRendererPort,
{
    #[must_use]
    pub const fn new(renderer: R) -> Self {
        Self { renderer }
    }

    /// Executes machine preflight for the first root anchor of a new theme.
    ///
    /// Unlike an expansion, a root anchor has no accepted audio comparator. Its score binds to
    /// itself and declares no topology-change dimensions. This path proves only technical and
    /// causal-audibility facts; it cannot declare semantic or commercial quality.
    pub fn execute_root_anchor(
        &self,
        candidate: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionRootAnchorOutcomeV1, SystemInteractionCandidatePipelineError> {
        candidate
            .validate()
            .map_err(|error| SystemInteractionCandidatePipelineError::new(error.to_string()))?;
        let score_sha256 = crate::canonical_sha256(candidate).map_err(|error| {
            SystemInteractionCandidatePipelineError::new(format!(
                "canonicalize root anchor event score: {error}"
            ))
        })?;
        let mut root_errors = Vec::new();
        if candidate.anchor_event_id != candidate.event_id {
            root_errors.push("root_anchor_self_binding_required".to_owned());
        }
        if !candidate.declared_topology_change_dimensions.is_empty() {
            root_errors.push("root_anchor_declares_comparator_change".to_owned());
        }
        if system_interaction_standalone_action_identity_forbidden(
            &candidate.theme_id,
            &candidate.event_id,
        ) {
            root_errors.push("action_ontology_forbidden_internal_phase".to_owned());
        }
        root_errors.extend(
            audit_system_interaction_score_architecture(candidate)
                .map_err(|error| SystemInteractionCandidatePipelineError::new(error.to_string()))?
                .into_iter()
                .map(str::to_owned),
        );
        if !root_errors.is_empty() {
            return Ok(blocked_root_anchor_outcome(
                candidate,
                score_sha256,
                root_errors,
            ));
        }
        let causal_audibility_contract = match causal_audibility_contract_for_score(candidate) {
            Ok(contract) => contract,
            Err(code) => {
                return Ok(blocked_root_anchor_outcome(
                    candidate,
                    score_sha256,
                    vec![code.to_owned()],
                ));
            }
        };
        let rendered = match self.renderer.render_score(candidate) {
            Ok(rendered) => rendered,
            Err(_) => {
                return Ok(blocked_root_anchor_outcome(
                    candidate,
                    score_sha256,
                    vec!["score_driven_renderer_failed".to_owned()],
                ));
            }
        };
        let mut errors = validate_phase_audits(candidate, &rendered.phase_audits);
        let actual_engine_source_sha256 =
            crate::music_arrangement::sha256_hex(&rendered.engine_source_bytes);
        if actual_engine_source_sha256 != candidate.engine_source_sha256 {
            errors.push("engine_source_sha256_mismatch".to_owned());
        }
        let audio_audit = audit_pcm24_score_audio(candidate, &rendered.wav_bytes);
        errors.extend(audio_audit.error_codes.clone());
        let (causal_errors, radiation_errors) = decode_pcm24_stereo(&rendered.wav_bytes)
            .map_or_else(
                |_| {
                    (
                        vec!["causal_phase_legibility_unavailable".to_owned()],
                        vec!["causal_radiation_unavailable".to_owned()],
                    )
                },
                |samples| {
                    let audit =
                        audit_causal_audibility(candidate, &samples, &causal_audibility_contract);
                    (audit.phase_errors, audit.radiation_errors)
                },
            );
        let causal_phase_legibility_passed = causal_errors.is_empty();
        let causal_radiation_passed = radiation_errors.is_empty();
        errors.extend(causal_errors);
        errors.extend(radiation_errors);
        errors.sort();
        errors.dedup();
        let passed = errors.is_empty();
        Ok(SystemInteractionRootAnchorOutcomeV1 {
            receipt: SystemInteractionRootAnchorPreflightReceiptV1 {
                contract: SYSTEM_INTERACTION_ROOT_ANCHOR_PREFLIGHT_CONTRACT.to_owned(),
                theme_id: candidate.theme_id.clone(),
                event_id: candidate.event_id.clone(),
                score_sha256,
                engine_source_sha256: Some(actual_engine_source_sha256),
                wav_sha256: Some(crate::music_arrangement::sha256_hex(&rendered.wav_bytes)),
                causal_audibility_registry_sha256: Some(causal_audibility_contract.registry_sha256),
                causal_phase_legibility_passed,
                causal_radiation_passed,
                detected_onset_times_ms: audio_audit.detected_onset_times_ms,
                passed,
                review_pack_allowed: passed,
                error_codes: errors,
            },
            review_wav_bytes: passed.then_some(rendered.wav_bytes),
            review_score: passed.then(|| candidate.clone()),
        })
    }

    pub fn execute(
        &self,
        anchor: &SystemInteractionEventScoreV1,
        candidate: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionCandidateOutcomeV1, SystemInteractionCandidatePipelineError> {
        self.execute_internal(anchor, candidate, false)
    }

    pub fn execute_with_action_ontology(
        &self,
        anchor: &SystemInteractionEventScoreV1,
        candidate: &SystemInteractionEventScoreV1,
        ontology: &SystemInteractionActionOntologyRecordV1,
        policy: &SystemInteractionActionOntologyPolicyV1,
        evidence: &[SystemInteractionActionEvidenceV1],
    ) -> Result<SystemInteractionCandidateOutcomeV1, SystemInteractionCandidatePipelineError> {
        validate_action_ontology_evidence_closure(ontology, policy, evidence).map_err(|error| {
            SystemInteractionCandidatePipelineError::new(format!(
                "action ontology evidence closure failed: {error}"
            ))
        })?;
        validate_action_ontology_candidate_score(
            ontology,
            policy,
            candidate,
            std::slice::from_ref(anchor),
        )
        .map_err(|error| {
            SystemInteractionCandidatePipelineError::new(format!(
                "action ontology score gate failed: {error}"
            ))
        })?;
        self.execute_internal(anchor, candidate, true)
    }

    fn execute_internal(
        &self,
        anchor: &SystemInteractionEventScoreV1,
        candidate: &SystemInteractionEventScoreV1,
        ontology_context_validated: bool,
    ) -> Result<SystemInteractionCandidateOutcomeV1, SystemInteractionCandidatePipelineError> {
        anchor
            .validate()
            .map_err(|error| SystemInteractionCandidatePipelineError::new(error.to_string()))?;
        candidate
            .validate()
            .map_err(|error| SystemInteractionCandidatePipelineError::new(error.to_string()))?;
        let anchor_score_sha256 = crate::canonical_sha256(anchor).map_err(|error| {
            SystemInteractionCandidatePipelineError::new(format!(
                "canonicalize anchor event score: {error}"
            ))
        })?;
        let candidate_score_sha256 = crate::canonical_sha256(candidate).map_err(|error| {
            SystemInteractionCandidatePipelineError::new(format!(
                "canonicalize candidate event score: {error}"
            ))
        })?;
        if system_interaction_standalone_action_identity_forbidden(
            &candidate.theme_id,
            &candidate.event_id,
        ) {
            return Ok(blocked_outcome(
                candidate,
                anchor_score_sha256,
                candidate_score_sha256,
                vec!["action_ontology_forbidden_internal_phase".to_owned()],
            ));
        }
        if system_interaction_action_ontology_identity_required(
            &candidate.theme_id,
            &candidate.event_id,
        ) && !ontology_context_validated
        {
            return Ok(blocked_outcome(
                candidate,
                anchor_score_sha256,
                candidate_score_sha256,
                vec!["action_ontology_context_required".to_owned()],
            ));
        }
        let comparison = compare_system_interaction_event_scores(anchor, candidate)
            .map_err(|error| SystemInteractionCandidatePipelineError::new(error.to_string()))?;
        if !comparison.passed {
            return Ok(blocked_outcome(
                candidate,
                anchor_score_sha256,
                candidate_score_sha256,
                comparison
                    .error_codes
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            ));
        }
        let causal_audibility_contract = match causal_audibility_contract_for_score(candidate) {
            Ok(contract) => contract,
            Err(code) => {
                return Ok(blocked_outcome(
                    candidate,
                    anchor_score_sha256,
                    candidate_score_sha256,
                    vec![code.to_owned()],
                ));
            }
        };

        let rendered = match self.renderer.render_score(candidate) {
            Ok(rendered) => rendered,
            Err(_) => {
                return Ok(blocked_outcome(
                    candidate,
                    anchor_score_sha256,
                    candidate_score_sha256,
                    vec!["score_driven_renderer_failed".to_owned()],
                ));
            }
        };
        let mut errors = Vec::new();
        let actual_engine_source_sha256 =
            crate::music_arrangement::sha256_hex(&rendered.engine_source_bytes);
        if actual_engine_source_sha256 != candidate.engine_source_sha256 {
            errors.push("engine_source_sha256_mismatch".to_owned());
        }
        errors.extend(validate_phase_audits(candidate, &rendered.phase_audits));
        let audio_audit = audit_pcm24_score_audio(candidate, &rendered.wav_bytes);
        errors.extend(audio_audit.error_codes.clone());
        let (causal_errors, radiation_errors) = decode_pcm24_stereo(&rendered.wav_bytes)
            .map_or_else(
                |_| {
                    (
                        vec!["causal_phase_legibility_unavailable".to_owned()],
                        vec!["causal_radiation_unavailable".to_owned()],
                    )
                },
                |samples| {
                    let audit =
                        audit_causal_audibility(candidate, &samples, &causal_audibility_contract);
                    (audit.phase_errors, audit.radiation_errors)
                },
            );
        let causal_phase_legibility_passed = causal_errors.is_empty();
        let causal_radiation_passed = radiation_errors.is_empty();
        errors.extend(causal_errors);
        errors.extend(radiation_errors);
        errors.sort();
        errors.dedup();
        let passed = errors.is_empty();
        let receipt = SystemInteractionCandidatePreflightReceiptV1 {
            contract: SYSTEM_INTERACTION_CANDIDATE_PREFLIGHT_CONTRACT.to_owned(),
            theme_id: candidate.theme_id.clone(),
            anchor_event_id: anchor.event_id.clone(),
            candidate_event_id: candidate.event_id.clone(),
            anchor_score_sha256,
            candidate_score_sha256,
            engine_source_sha256: Some(actual_engine_source_sha256),
            candidate_wav_sha256: Some(crate::music_arrangement::sha256_hex(&rendered.wav_bytes)),
            causal_audibility_registry_sha256: Some(causal_audibility_contract.registry_sha256),
            causal_phase_legibility_passed,
            causal_radiation_passed,
            detected_onset_times_ms: audio_audit.detected_onset_times_ms,
            passed,
            review_pack_allowed: passed,
            error_codes: errors,
        };
        Ok(SystemInteractionCandidateOutcomeV1 {
            receipt,
            review_wav_bytes: passed.then_some(rendered.wav_bytes),
            review_anchor_score: passed.then(|| anchor.clone()),
            review_candidate_score: passed.then(|| candidate.clone()),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionCandidateOutcomeV1 {
    receipt: SystemInteractionCandidatePreflightReceiptV1,
    review_wav_bytes: Option<Vec<u8>>,
    review_anchor_score: Option<SystemInteractionEventScoreV1>,
    review_candidate_score: Option<SystemInteractionEventScoreV1>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionRootAnchorOutcomeV1 {
    receipt: SystemInteractionRootAnchorPreflightReceiptV1,
    review_wav_bytes: Option<Vec<u8>>,
    review_score: Option<SystemInteractionEventScoreV1>,
}

impl SystemInteractionRootAnchorOutcomeV1 {
    #[must_use]
    pub const fn receipt(&self) -> &SystemInteractionRootAnchorPreflightReceiptV1 {
        &self.receipt
    }

    pub fn into_review_candidate(
        self,
    ) -> Result<SystemInteractionMachineApprovedRootAnchorV1, SystemInteractionCandidatePipelineError>
    {
        if !self.receipt.passed || !self.receipt.review_pack_allowed {
            return Err(SystemInteractionCandidatePipelineError::new(
                "machine-blocked root anchor cannot enter a listening pack",
            ));
        }
        Ok(SystemInteractionMachineApprovedRootAnchorV1 {
            receipt: self.receipt,
            wav_bytes: self.review_wav_bytes.ok_or_else(|| {
                SystemInteractionCandidatePipelineError::new(
                    "approved root anchor has no bound review WAV",
                )
            })?,
            score: self.review_score.ok_or_else(|| {
                SystemInteractionCandidatePipelineError::new(
                    "approved root anchor has no bound event score",
                )
            })?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionMachineApprovedRootAnchorV1 {
    receipt: SystemInteractionRootAnchorPreflightReceiptV1,
    wav_bytes: Vec<u8>,
    score: SystemInteractionEventScoreV1,
}

impl SystemInteractionMachineApprovedRootAnchorV1 {
    pub(crate) fn into_parts(
        self,
    ) -> (
        SystemInteractionRootAnchorPreflightReceiptV1,
        Vec<u8>,
        SystemInteractionEventScoreV1,
    ) {
        (self.receipt, self.wav_bytes, self.score)
    }
}

impl SystemInteractionCandidateOutcomeV1 {
    #[must_use]
    pub const fn receipt(&self) -> &SystemInteractionCandidatePreflightReceiptV1 {
        &self.receipt
    }

    pub fn into_review_candidate(
        self,
    ) -> Result<
        SystemInteractionMachineApprovedReviewCandidateV1,
        SystemInteractionCandidatePipelineError,
    > {
        if !self.receipt.passed || !self.receipt.review_pack_allowed {
            return Err(SystemInteractionCandidatePipelineError::new(
                "machine-blocked system interaction candidate cannot enter a listening pack",
            ));
        }
        let wav_bytes = self.review_wav_bytes.ok_or_else(|| {
            SystemInteractionCandidatePipelineError::new(
                "approved system interaction candidate has no bound review WAV",
            )
        })?;
        let anchor_score = self.review_anchor_score.ok_or_else(|| {
            SystemInteractionCandidatePipelineError::new(
                "approved system interaction candidate has no bound anchor score",
            )
        })?;
        let candidate_score = self.review_candidate_score.ok_or_else(|| {
            SystemInteractionCandidatePipelineError::new(
                "approved system interaction candidate has no bound candidate score",
            )
        })?;
        Ok(SystemInteractionMachineApprovedReviewCandidateV1 {
            receipt: self.receipt,
            wav_bytes,
            anchor_score,
            candidate_score,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionMachineApprovedReviewCandidateV1 {
    receipt: SystemInteractionCandidatePreflightReceiptV1,
    wav_bytes: Vec<u8>,
    anchor_score: SystemInteractionEventScoreV1,
    candidate_score: SystemInteractionEventScoreV1,
}

impl SystemInteractionMachineApprovedReviewCandidateV1 {
    #[must_use]
    pub const fn receipt(&self) -> &SystemInteractionCandidatePreflightReceiptV1 {
        &self.receipt
    }

    #[must_use]
    pub fn wav_bytes(&self) -> &[u8] {
        &self.wav_bytes
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        SystemInteractionCandidatePreflightReceiptV1,
        Vec<u8>,
        SystemInteractionEventScoreV1,
        SystemInteractionEventScoreV1,
    ) {
        (
            self.receipt,
            self.wav_bytes,
            self.anchor_score,
            self.candidate_score,
        )
    }
}

fn blocked_outcome(
    candidate: &SystemInteractionEventScoreV1,
    anchor_score_sha256: String,
    candidate_score_sha256: String,
    mut error_codes: Vec<String>,
) -> SystemInteractionCandidateOutcomeV1 {
    error_codes.sort();
    error_codes.dedup();
    SystemInteractionCandidateOutcomeV1 {
        receipt: SystemInteractionCandidatePreflightReceiptV1 {
            contract: SYSTEM_INTERACTION_CANDIDATE_PREFLIGHT_CONTRACT.to_owned(),
            theme_id: candidate.theme_id.clone(),
            anchor_event_id: candidate.anchor_event_id.clone(),
            candidate_event_id: candidate.event_id.clone(),
            anchor_score_sha256,
            candidate_score_sha256,
            engine_source_sha256: None,
            candidate_wav_sha256: None,
            causal_audibility_registry_sha256: None,
            causal_phase_legibility_passed: false,
            causal_radiation_passed: false,
            detected_onset_times_ms: Vec::new(),
            passed: false,
            review_pack_allowed: false,
            error_codes,
        },
        review_wav_bytes: None,
        review_anchor_score: None,
        review_candidate_score: None,
    }
}

fn blocked_root_anchor_outcome(
    candidate: &SystemInteractionEventScoreV1,
    score_sha256: String,
    mut error_codes: Vec<String>,
) -> SystemInteractionRootAnchorOutcomeV1 {
    error_codes.sort();
    error_codes.dedup();
    SystemInteractionRootAnchorOutcomeV1 {
        receipt: SystemInteractionRootAnchorPreflightReceiptV1 {
            contract: SYSTEM_INTERACTION_ROOT_ANCHOR_PREFLIGHT_CONTRACT.to_owned(),
            theme_id: candidate.theme_id.clone(),
            event_id: candidate.event_id.clone(),
            score_sha256,
            engine_source_sha256: None,
            wav_sha256: None,
            causal_audibility_registry_sha256: None,
            causal_phase_legibility_passed: false,
            causal_radiation_passed: false,
            detected_onset_times_ms: Vec::new(),
            passed: false,
            review_pack_allowed: false,
            error_codes,
        },
        review_wav_bytes: None,
        review_score: None,
    }
}

fn validate_phase_audits(
    score: &SystemInteractionEventScoreV1,
    audits: &[SystemInteractionEnginePhaseAuditV1],
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut identities = HashSet::new();
    if audits.len() != score.phases.len() {
        errors.push("phase_audit_coverage_mismatch".to_owned());
    }
    for audit in audits {
        if !identities.insert(audit.phase_id.as_str()) {
            errors.push("phase_audit_identity_duplicated".to_owned());
            continue;
        }
        let Some(phase) = score
            .phases
            .iter()
            .find(|phase| phase.phase_id == audit.phase_id)
        else {
            errors.push("phase_audit_unknown_phase".to_owned());
            continue;
        };
        let expected_functions = phase
            .render_functions
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        let actual_functions = audit
            .render_functions
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        if audit.render_functions.len() != actual_functions.len()
            || actual_functions != expected_functions
        {
            errors.push("phase_render_function_mismatch".to_owned());
        }
        if audit.observed_noise_weight_milli != phase.noise_weight_milli {
            errors.push("phase_noise_weight_not_truthful".to_owned());
        }
    }
    errors
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScoreAudioAudit {
    detected_onset_times_ms: Vec<u32>,
    error_codes: Vec<String>,
}

fn audit_pcm24_score_audio(score: &SystemInteractionEventScoreV1, bytes: &[u8]) -> ScoreAudioAudit {
    match decode_pcm24_stereo(bytes) {
        Ok(samples) => {
            let duration_ms = u32::try_from(samples.len())
                .unwrap_or(u32::MAX)
                .saturating_mul(1_000)
                / SAMPLE_RATE_HZ;
            let detected = detect_onsets_ms(&samples);
            let mut errors = Vec::new();
            if score.phases.iter().any(|phase| {
                phase.start_ms.saturating_add(phase.duration_ms) > duration_ms.saturating_add(25)
            }) {
                errors.push("score_phase_outside_audio".to_owned());
            }
            errors.extend(audit_detected_onsets(score, &detected));
            errors.extend(audit_declared_phase_activity(score, &samples));
            ScoreAudioAudit {
                detected_onset_times_ms: detected,
                error_codes: errors,
            }
        }
        Err(code) => ScoreAudioAudit {
            detected_onset_times_ms: Vec::new(),
            error_codes: vec![code.to_owned()],
        },
    }
}

fn audit_detected_onsets(score: &SystemInteractionEventScoreV1, detected: &[u32]) -> Vec<String> {
    let expected = score
        .phases
        .iter()
        .filter(|phase| phase.entry_behavior == SystemInteractionPhaseEntryBehavior::Onset)
        .map(|phase| phase.start_ms)
        .collect::<Vec<_>>();
    if score.phase_topology == crate::SystemInteractionPhaseTopology::ContinuousStateTransition {
        let Some(first_phase) = score.phases.first() else {
            return vec!["undeclared_or_missing_audio_onset".to_owned()];
        };
        let last_phase_end = score
            .phases
            .last()
            .map(|phase| phase.start_ms.saturating_add(phase.duration_ms))
            .unwrap_or(first_phase.start_ms);
        if detected.is_empty()
            || detected.iter().any(|onset| {
                *onset < first_phase.start_ms.saturating_sub(35)
                    || *onset > last_phase_end.saturating_add(35)
            })
        {
            return vec!["undeclared_or_missing_audio_onset".to_owned()];
        }
        if detected[0].abs_diff(first_phase.start_ms) > 35 {
            return vec!["phase_onset_timing_mismatch".to_owned()];
        }
        return Vec::new();
    }
    if detected.len() != expected.len() {
        return vec!["undeclared_or_missing_audio_onset".to_owned()];
    }
    if detected
        .iter()
        .zip(&expected)
        .any(|(actual, expected)| actual.abs_diff(*expected) > 35)
    {
        return vec!["phase_onset_timing_mismatch".to_owned()];
    }
    Vec::new()
}

fn audit_declared_phase_activity(
    score: &SystemInteractionEventScoreV1,
    samples: &[f64],
) -> Vec<String> {
    const WINDOW: usize = 240;
    // Keep phase-activity containment aligned with the onset detector's documented ±35 ms
    // window. A tighter, unrelated 25 ms boundary incorrectly rejected sub-threshold physical
    // state preloads whose first detected acoustic onset was still contract-valid.
    const BOUNDARY_TOLERANCE_MS: u32 = 35;
    let envelope = rms_envelope(samples, WINDOW);
    let peak = envelope.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return vec!["declared_phase_inaudible".to_owned()];
    }
    let active_threshold = (peak * 0.025).max(1.0e-5);
    let mut errors = Vec::new();
    for phase in &score.phases {
        let phase_start = phase.start_ms.saturating_sub(BOUNDARY_TOLERANCE_MS);
        let phase_end = phase
            .start_ms
            .saturating_add(phase.duration_ms)
            .saturating_add(BOUNDARY_TOLERANCE_MS);
        let has_activity = envelope.iter().enumerate().any(|(index, value)| {
            let time_ms = u32::try_from(index).unwrap_or(u32::MAX).saturating_mul(5);
            time_ms >= phase_start && time_ms <= phase_end && *value >= active_threshold
        });
        if !has_activity {
            errors.push("declared_phase_inaudible".to_owned());
        }
    }
    if envelope.iter().enumerate().any(|(index, value)| {
        if *value < active_threshold {
            return false;
        }
        let time_ms = u32::try_from(index).unwrap_or(u32::MAX).saturating_mul(5);
        !score.phases.iter().any(|phase| {
            time_ms >= phase.start_ms.saturating_sub(BOUNDARY_TOLERANCE_MS)
                && time_ms
                    <= phase
                        .start_ms
                        .saturating_add(phase.duration_ms)
                        .saturating_add(BOUNDARY_TOLERANCE_MS)
        })
    }) {
        errors.push("audio_activity_outside_declared_phases".to_owned());
    }
    errors
}

fn decode_pcm24_stereo(bytes: &[u8]) -> Result<Vec<f64>, &'static str> {
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("audio_contract_invalid");
    }
    let riff_size = u32::from_le_bytes(
        bytes[4..8]
            .try_into()
            .map_err(|_| "audio_contract_invalid")?,
    ) as usize;
    if riff_size.checked_add(8) != Some(bytes.len()) {
        return Err("audio_contract_invalid");
    }
    let mut offset = 12_usize;
    let mut saw_format = false;
    let mut data = None;
    while offset < bytes.len() {
        let header_end = offset.checked_add(8).ok_or("audio_contract_invalid")?;
        if header_end > bytes.len() {
            return Err("audio_contract_invalid");
        }
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(
            bytes[offset + 4..header_end]
                .try_into()
                .map_err(|_| "audio_contract_invalid")?,
        ) as usize;
        let payload_end = header_end
            .checked_add(size)
            .ok_or("audio_contract_invalid")?;
        if payload_end > bytes.len() {
            return Err("audio_contract_invalid");
        }
        if id == b"fmt " {
            if saw_format || size != 16 {
                return Err("audio_contract_invalid");
            }
            let payload = &bytes[header_end..payload_end];
            let format = u16::from_le_bytes(
                payload[0..2]
                    .try_into()
                    .map_err(|_| "audio_contract_invalid")?,
            );
            let channels = u16::from_le_bytes(
                payload[2..4]
                    .try_into()
                    .map_err(|_| "audio_contract_invalid")?,
            );
            let sample_rate = u32::from_le_bytes(
                payload[4..8]
                    .try_into()
                    .map_err(|_| "audio_contract_invalid")?,
            );
            let byte_rate = u32::from_le_bytes(
                payload[8..12]
                    .try_into()
                    .map_err(|_| "audio_contract_invalid")?,
            );
            let block_align = u16::from_le_bytes(
                payload[12..14]
                    .try_into()
                    .map_err(|_| "audio_contract_invalid")?,
            );
            let bits = u16::from_le_bytes(
                payload[14..16]
                    .try_into()
                    .map_err(|_| "audio_contract_invalid")?,
            );
            if format != 1
                || channels != CHANNELS
                || sample_rate != SAMPLE_RATE_HZ
                || byte_rate != SAMPLE_RATE_HZ * 6
                || block_align != 6
                || bits != SAMPLE_WIDTH_BITS
            {
                return Err("audio_contract_invalid");
            }
            saw_format = true;
        } else if id == b"data" {
            if data.is_some() || size == 0 || size % 6 != 0 {
                return Err("audio_contract_invalid");
            }
            data = Some(&bytes[header_end..payload_end]);
        }
        let padded_end = payload_end
            .checked_add(size & 1)
            .ok_or("audio_contract_invalid")?;
        if padded_end > bytes.len() || (size & 1 == 1 && bytes[payload_end] != 0) {
            return Err("audio_contract_invalid");
        }
        offset = padded_end;
    }
    if !saw_format || offset != bytes.len() {
        return Err("audio_contract_invalid");
    }
    let data = data.ok_or("audio_contract_invalid")?;
    let mut mono = Vec::with_capacity(data.len() / 6);
    for frame in data.chunks_exact(6) {
        let left = decode_i24(&frame[..3]);
        let right = decode_i24(&frame[3..]);
        mono.push((left + right) * 0.5 / 8_388_608.0);
    }
    Ok(mono)
}

fn decode_i24(bytes: &[u8]) -> f64 {
    let raw = i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
    f64::from(if raw & 0x80_0000 == 0 {
        raw
    } else {
        raw - 0x100_0000
    })
}

fn detect_onsets_ms(samples: &[f64]) -> Vec<u32> {
    const WINDOW: usize = 240;
    let envelope = rms_envelope(samples, WINDOW);
    let peak = envelope.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return Vec::new();
    }
    let threshold = peak * 0.18;
    let mut active = false;
    let mut last_onset = None;
    let mut onsets = Vec::new();
    for (index, value) in envelope.into_iter().enumerate() {
        let now_active = value >= threshold;
        let time_ms = u32::try_from(index).unwrap_or(u32::MAX).saturating_mul(5);
        if now_active
            && !active
            && last_onset.is_none_or(|previous: u32| time_ms.saturating_sub(previous) >= 45)
        {
            onsets.push(time_ms);
            last_onset = Some(time_ms);
        }
        active = now_active;
    }
    onsets
}

fn rms_envelope(samples: &[f64], window: usize) -> Vec<f64> {
    samples
        .chunks_exact(window)
        .map(|chunk| {
            (chunk.iter().map(|sample| sample * sample).sum::<f64>() / window as f64).sqrt()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    fn score(path: &str) -> SystemInteractionEventScoreV1 {
        let json = match path {
            "anchor" => include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
            ),
            "candidate" => include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
            ),
            _ => unreachable!(),
        };
        SystemInteractionEventScoreV1::parse_json(json).expect("score fixture")
    }

    fn pcm24_wav(onsets_ms: &[u32], duration_ms: u32) -> Vec<u8> {
        let frames = usize::try_from(duration_ms * 48).expect("frames");
        let mut data = Vec::with_capacity(frames * 6);
        for frame in 0..frames {
            let time_ms = u32::try_from(frame).unwrap_or(u32::MAX) / 48;
            let onset_active = onsets_ms
                .iter()
                .any(|onset| time_ms >= *onset && time_ms < onset.saturating_add(35));
            let declared_body_active = !onsets_ms.is_empty() && time_ms < duration_ms;
            let sample = if onset_active || declared_body_active {
                let local = frame % 1_680;
                let phase = local as f64 / 48_000.0 * 440.0 * std::f64::consts::TAU;
                let amplitude = if onset_active { 0.25 } else { 0.035 };
                (phase.sin() * amplitude * 8_388_607.0).round() as i32
            } else {
                0
            };
            let encoded = sample.to_le_bytes();
            data.extend_from_slice(&encoded[..3]);
            data.extend_from_slice(&encoded[..3]);
        }
        let mut wav = Vec::with_capacity(44 + data.len());
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36_u32 + u32::try_from(data.len()).unwrap()).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        wav.extend_from_slice(&48_000_u32.to_le_bytes());
        wav.extend_from_slice(&288_000_u32.to_le_bytes());
        wav.extend_from_slice(&6_u16.to_le_bytes());
        wav.extend_from_slice(&24_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        wav.extend_from_slice(&data);
        wav
    }

    #[derive(Clone)]
    struct FakeRenderer {
        calls: Arc<AtomicUsize>,
        onsets_ms: Vec<u32>,
        engine_source_bytes: Vec<u8>,
        truthful_phase: bool,
    }

    impl SystemInteractionScoreDrivenRendererPort for FakeRenderer {
        fn render_score(
            &self,
            score: &SystemInteractionEventScoreV1,
        ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError>
        {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let phase = &score.phases[0];
            Ok(SystemInteractionScoreDrivenRenderV1 {
                engine_source_bytes: self.engine_source_bytes.clone(),
                phase_audits: vec![SystemInteractionEnginePhaseAuditV1 {
                    phase_id: phase.phase_id.clone(),
                    render_functions: if self.truthful_phase {
                        phase.render_functions.clone()
                    } else {
                        vec!["_undeclared_body".to_owned()]
                    },
                    observed_noise_weight_milli: phase.noise_weight_milli,
                }],
                wav_bytes: pcm24_wav(&self.onsets_ms, 500),
            })
        }
    }

    fn renderer(onsets_ms: Vec<u32>) -> FakeRenderer {
        FakeRenderer {
            calls: Arc::new(AtomicUsize::new(0)),
            onsets_ms,
            engine_source_bytes: include_bytes!("system_interaction_candidate_renderer.rs")
                .to_vec(),
            truthful_phase: true,
        }
    }

    #[test]
    fn valid_score_driven_candidate_is_the_only_path_to_review_wav() {
        let pipeline = SystemInteractionCandidatePipeline::new(renderer(vec![0]));
        let outcome = pipeline
            .execute(&score("anchor"), &score("candidate"))
            .expect("pipeline");
        assert!(outcome.receipt().passed);
        assert!(outcome.receipt().review_pack_allowed);
        let approved = outcome
            .into_review_candidate()
            .expect("approved review candidate");
        assert!(!approved.wav_bytes().is_empty());
        assert_eq!(approved.receipt().candidate_event_id, "verified_state_lock");
    }

    #[test]
    fn checked_in_verified_renderer_consumes_the_score_and_passes_the_same_pipeline() {
        let outcome = SystemInteractionCandidatePipeline::new(
            crate::VerifiedSystemInteractionCandidateRenderer,
        )
        .execute(&score("anchor"), &score("candidate"))
        .expect("verified renderer pipeline");
        assert!(outcome.receipt().passed, "{:?}", outcome.receipt());
        assert_eq!(
            outcome.receipt().engine_source_sha256.as_deref(),
            Some(crate::VerifiedSystemInteractionCandidateRenderer::source_sha256().as_str())
        );
        assert_eq!(
            outcome.receipt().candidate_score_sha256,
            "f8fae392070a61035bdea516cf1d7f260859e84143eb9acd11fb9c3caa246f4e"
        );
        assert!(outcome.into_review_candidate().is_ok());

        let mut unsupported = score("candidate");
        unsupported.event_id = "future_unregistered_event".to_owned();
        let blocked = SystemInteractionCandidatePipeline::new(
            crate::VerifiedSystemInteractionCandidateRenderer,
        )
        .execute(&score("anchor"), &unsupported)
        .expect("unsupported renderer outcome");
        assert_eq!(
            blocked.receipt().error_codes,
            ["causal_audibility_contract_missing"]
        );
        assert!(blocked.into_review_candidate().is_err());
    }

    #[test]
    fn invalid_topology_stops_before_renderer_and_never_exposes_review_audio() {
        let renderer = renderer(vec![0]);
        let calls = Arc::clone(&renderer.calls);
        let pipeline = SystemInteractionCandidatePipeline::new(renderer);
        let anchor = score("anchor");
        let mut reused = anchor.clone();
        reused.event_id = "credential_verified".to_owned();
        reused.anchor_event_id = anchor.event_id.clone();
        reused.declared_topology_change_dimensions =
            vec![crate::SystemInteractionTopologyChangeDimension::SourceMechanism];
        let outcome = pipeline.execute(&anchor, &reused).expect("blocked outcome");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert!(!outcome.receipt().review_pack_allowed);
        assert!(outcome.into_review_candidate().is_err());
    }

    #[test]
    fn undeclared_onset_engine_or_phase_drift_blocks_review_audio() {
        for changed in [
            FakeRenderer {
                onsets_ms: vec![0, 200],
                ..renderer(vec![])
            },
            FakeRenderer {
                engine_source_bytes: b"different-engine-source".to_vec(),
                ..renderer(vec![0])
            },
            FakeRenderer {
                truthful_phase: false,
                ..renderer(vec![0])
            },
        ] {
            let outcome = SystemInteractionCandidatePipeline::new(changed)
                .execute(&score("anchor"), &score("candidate"))
                .expect("blocked outcome");
            assert!(!outcome.receipt().passed);
            assert!(outcome.into_review_candidate().is_err());
        }
    }

    #[test]
    fn malformed_wav_and_shifted_onset_fail_closed() {
        let audit = audit_pcm24_score_audio(&score("candidate"), b"not a wav");
        assert_eq!(audit.error_codes, ["audio_contract_invalid"]);
        let pipeline = SystemInteractionCandidatePipeline::new(renderer(vec![200]));
        let outcome = pipeline
            .execute(&score("anchor"), &score("candidate"))
            .expect("blocked timing outcome");
        assert!(
            outcome
                .receipt()
                .error_codes
                .contains(&"phase_onset_timing_mismatch".to_owned())
        );
        assert!(outcome.into_review_candidate().is_err());
    }

    #[test]
    fn audio_outside_declared_phase_and_silent_declared_phase_fail_closed() {
        let mut short_score = score("candidate");
        short_score.phases[0].duration_ms = 100;
        let outside = audit_pcm24_score_audio(&short_score, &pcm24_wav(&[0], 500));
        assert!(
            outside
                .error_codes
                .contains(&"audio_activity_outside_declared_phases".to_owned())
        );

        let silent = audit_pcm24_score_audio(&score("candidate"), &pcm24_wav(&[], 500));
        assert!(
            silent
                .error_codes
                .contains(&"declared_phase_inaudible".to_owned())
        );
        assert!(
            silent
                .error_codes
                .contains(&"undeclared_or_missing_audio_onset".to_owned())
        );
    }

    #[test]
    fn continuous_state_allows_internal_acoustic_transients_but_not_out_of_score_hits() {
        let score = SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.dry-toggle-over-center-candidate.v1.json"
        ))
        .expect("continuous-state score");
        assert!(audit_detected_onsets(&score, &[40, 85, 190]).is_empty());
        assert_eq!(
            audit_detected_onsets(&score, &[40, 310]),
            ["undeclared_or_missing_audio_onset"]
        );
        assert_eq!(
            audit_detected_onsets(&score, &[]),
            ["undeclared_or_missing_audio_onset"]
        );
    }
}
