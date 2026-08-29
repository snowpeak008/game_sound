use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::SystemInteractionEventScoreV1;

pub const SYSTEM_INTERACTION_CAUSAL_AUDIBILITY_REGISTRY_CONTRACT: &str =
    "timbre_system_interaction_causal_audibility_registry_v1";
const REGISTRY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json"
);
const BATCH72_REGISTRY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-causal-audibility-registry.batch72.v1.json"
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CausalAudibilityRegistryV1 {
    contract: String,
    records: Vec<CausalAudibilityRecordV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CausalAudibilityRecordV1 {
    theme_id: String,
    event_id: String,
    engine_render_function: String,
    active_duration_ms: InclusiveRangeU32,
    phases: Vec<CausalAudibilityPhaseV1>,
    transitions: Vec<CausalAudibilityTransitionV1>,
    #[serde(default)]
    radiation: Option<CausalAudibilityRadiationV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InclusiveRangeU32 {
    minimum: u32,
    maximum: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CausalAudibilityPhaseV1 {
    phase_id: String,
    minimum_energy_share_milli: u16,
    minimum_active_duration_ms: u32,
    minimum_peak_rms_relative_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CausalAudibilityTransitionV1 {
    from: String,
    to: String,
    rms_contrast_millidb: InclusiveRangeU32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CausalAudibilityRadiationV1 {
    minimum_highpass_300_energy_share_milli: u16,
    minimum_crest_millidb: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundCausalAudibilityContractV1 {
    pub registry_sha256: String,
    pub record: CausalAudibilityRecordV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CausalAudibilityAuditV1 {
    pub phase_errors: Vec<String>,
    pub radiation_errors: Vec<String>,
}

#[must_use]
pub fn system_interaction_causal_audibility_registry_sha256() -> String {
    crate::music_arrangement::sha256_hex(REGISTRY_JSON.as_bytes())
}

#[must_use]
pub fn system_interaction_batch72_causal_audibility_registry_sha256() -> String {
    crate::music_arrangement::sha256_hex(BATCH72_REGISTRY_JSON.as_bytes())
}

pub(crate) fn causal_audibility_contract_for_score(
    score: &SystemInteractionEventScoreV1,
) -> Result<BoundCausalAudibilityContractV1, &'static str> {
    let mut matches = Vec::new();
    for registry_json in [REGISTRY_JSON, BATCH72_REGISTRY_JSON] {
        let registry: CausalAudibilityRegistryV1 = serde_json::from_str(registry_json)
            .map_err(|_| "causal_audibility_registry_invalid")?;
        validate_registry(&registry)?;
        for record in registry.records.into_iter().filter(|record| {
            record.theme_id == score.theme_id
                && record.event_id == score.event_id
                && record.engine_render_function == score.engine_render_function
        }) {
            matches.push((registry_json, record));
        }
    }
    if matches.len() > 1 {
        return Err("causal_audibility_contract_ambiguous");
    }
    let (registry_json, record) = matches.pop().ok_or("causal_audibility_contract_missing")?;
    if record
        .phases
        .iter()
        .map(|phase| phase.phase_id.as_str())
        .ne(score.phases.iter().map(|phase| phase.phase_id.as_str()))
        || record
            .transitions
            .iter()
            .map(|transition| (transition.from.as_str(), transition.to.as_str()))
            .ne(score
                .transitions
                .iter()
                .map(|transition| (transition.from.as_str(), transition.to.as_str())))
    {
        return Err("causal_audibility_score_binding_mismatch");
    }
    Ok(BoundCausalAudibilityContractV1 {
        registry_sha256: crate::music_arrangement::sha256_hex(registry_json.as_bytes()),
        record,
    })
}

pub(crate) fn audit_causal_audibility(
    score: &SystemInteractionEventScoreV1,
    samples: &[f64],
    contract: &BoundCausalAudibilityContractV1,
) -> CausalAudibilityAuditV1 {
    const WINDOW: usize = 240;
    let envelope = rms_envelope(samples, WINDOW);
    let global_peak_rms = envelope.iter().copied().fold(0.0_f64, f64::max);
    if global_peak_rms <= 0.0 {
        return CausalAudibilityAuditV1 {
            phase_errors: vec!["causal_phase_inaudible".to_owned()],
            radiation_errors: contract.record.radiation.map_or_else(Vec::new, |_| {
                vec!["causal_radiation_unavailable".to_owned()]
            }),
        };
    }
    let active_threshold = (global_peak_rms * 0.025).max(1.0e-5);
    let active_indices = envelope
        .iter()
        .enumerate()
        .filter_map(|(index, value)| (*value >= active_threshold).then_some(index))
        .collect::<Vec<_>>();
    let active_duration_ms =
        active_indices
            .first()
            .zip(active_indices.last())
            .map_or(0, |(first, last)| {
                u32::try_from(last.saturating_sub(*first).saturating_add(1))
                    .unwrap_or(u32::MAX)
                    .saturating_mul(5)
            });
    let mut errors = Vec::new();
    if active_duration_ms < contract.record.active_duration_ms.minimum
        || active_duration_ms > contract.record.active_duration_ms.maximum
    {
        errors.push("causal_active_duration_outside_contract".to_owned());
    }

    let total_energy = samples.iter().map(|sample| sample * sample).sum::<f64>();
    let mut phase_rms = Vec::with_capacity(score.phases.len());
    for (phase, requirement) in score.phases.iter().zip(&contract.record.phases) {
        let start = usize::try_from(phase.start_ms.saturating_mul(48)).unwrap_or(usize::MAX);
        let end = usize::try_from(
            phase
                .start_ms
                .saturating_add(phase.duration_ms)
                .saturating_mul(48),
        )
        .unwrap_or(usize::MAX)
        .min(samples.len());
        if start >= end || start >= samples.len() {
            errors.push("causal_phase_inaudible".to_owned());
            phase_rms.push(0.0);
            continue;
        }
        let phase_samples = &samples[start..end];
        let energy = phase_samples
            .iter()
            .map(|sample| sample * sample)
            .sum::<f64>();
        let energy_share_milli = if total_energy > 0.0 {
            (energy / total_energy * 1_000.0).round() as u16
        } else {
            0
        };
        let phase_window_values = envelope
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                let time_ms = u32::try_from(index).unwrap_or(u32::MAX).saturating_mul(5);
                (time_ms >= phase.start_ms
                    && time_ms < phase.start_ms.saturating_add(phase.duration_ms))
                .then_some(*value)
            })
            .collect::<Vec<_>>();
        let active_duration_ms = u32::try_from(
            phase_window_values
                .iter()
                .filter(|value| **value >= active_threshold)
                .count(),
        )
        .unwrap_or(u32::MAX)
        .saturating_mul(5);
        let peak_relative_milli = (phase_window_values.iter().copied().fold(0.0_f64, f64::max)
            / global_peak_rms
            * 1_000.0)
            .round() as u16;
        let rms = (energy / phase_samples.len().max(1) as f64).sqrt();
        phase_rms.push(rms);
        if energy_share_milli < requirement.minimum_energy_share_milli {
            errors.push("causal_phase_energy_share_below_contract".to_owned());
        }
        if active_duration_ms < requirement.minimum_active_duration_ms {
            errors.push("causal_phase_active_duration_below_contract".to_owned());
        }
        if peak_relative_milli < requirement.minimum_peak_rms_relative_milli {
            errors.push("causal_phase_peak_below_contract".to_owned());
        }
    }
    for (index, requirement) in contract.record.transitions.iter().enumerate() {
        let left = phase_rms.get(index).copied().unwrap_or(0.0);
        let right = phase_rms.get(index + 1).copied().unwrap_or(0.0);
        let contrast_millidb = (20.0 * (left.max(1.0e-12) / right.max(1.0e-12)).log10())
            .abs()
            .mul_add(1_000.0, 0.0)
            .round() as u32;
        if contrast_millidb < requirement.rms_contrast_millidb.minimum
            || contrast_millidb > requirement.rms_contrast_millidb.maximum
        {
            errors.push("causal_transition_contrast_outside_contract".to_owned());
        }
    }
    errors.sort();
    errors.dedup();
    let mut radiation_errors = audit_radiation(samples, contract.record.radiation);
    radiation_errors.sort();
    radiation_errors.dedup();
    CausalAudibilityAuditV1 {
        phase_errors: errors,
        radiation_errors,
    }
}

fn audit_radiation(
    samples: &[f64],
    requirement: Option<CausalAudibilityRadiationV1>,
) -> Vec<String> {
    let Some(requirement) = requirement else {
        return Vec::new();
    };
    let total_energy = samples.iter().map(|sample| sample * sample).sum::<f64>();
    if total_energy <= 0.0 {
        return vec!["causal_radiation_unavailable".to_owned()];
    }

    // A deterministic one-pole 300 Hz high-pass approximates the amount of radiated material
    // detail without requiring an FFT dependency. It specifically rejects modal displacement or
    // slow control envelopes accidentally serialized as audio.
    let cutoff_hz = 300.0_f64;
    let time_step = 1.0 / 48_000.0_f64;
    let rc = 1.0 / (std::f64::consts::TAU * cutoff_hz);
    let alpha = rc / (rc + time_step);
    let mut previous_input = 0.0_f64;
    let mut previous_output = 0.0_f64;
    let mut highpass_energy = 0.0_f64;
    let mut peak = 0.0_f64;
    for sample in samples {
        let output = alpha * (previous_output + *sample - previous_input);
        previous_input = *sample;
        previous_output = output;
        highpass_energy += output * output;
        peak = peak.max(sample.abs());
    }
    let highpass_share_milli = (highpass_energy / total_energy * 1_000.0)
        .round()
        .clamp(0.0, 1_000.0) as u16;
    let rms = (total_energy / samples.len().max(1) as f64).sqrt();
    let crest_millidb = if peak > 0.0 && rms > 0.0 {
        (20.0 * (peak / rms).log10() * 1_000.0)
            .round()
            .clamp(0.0, 120_000.0) as u32
    } else {
        0
    };

    let mut errors = Vec::new();
    if highpass_share_milli < requirement.minimum_highpass_300_energy_share_milli {
        errors.push("causal_radiation_highpass_energy_below_contract".to_owned());
    }
    if crest_millidb < requirement.minimum_crest_millidb {
        errors.push("causal_radiation_crest_below_contract".to_owned());
    }
    errors
}

fn validate_registry(registry: &CausalAudibilityRegistryV1) -> Result<(), &'static str> {
    if registry.contract != SYSTEM_INTERACTION_CAUSAL_AUDIBILITY_REGISTRY_CONTRACT
        || registry.records.is_empty()
        || registry.records.len() > 128
    {
        return Err("causal_audibility_registry_invalid");
    }
    let mut identities = HashSet::new();
    for record in &registry.records {
        if !valid_token(&record.theme_id)
            || !valid_token(&record.event_id)
            || !valid_function_token(&record.engine_render_function)
            || !identities.insert((
                record.theme_id.as_str(),
                record.event_id.as_str(),
                record.engine_render_function.as_str(),
            ))
            || record.active_duration_ms.minimum < 5
            || record.active_duration_ms.maximum > 5_000
            || record.active_duration_ms.minimum > record.active_duration_ms.maximum
            || record.phases.is_empty()
            || record.phases.len() > 3
            || record.transitions.len() != record.phases.len().saturating_sub(1)
            || record.radiation.is_some_and(|radiation| {
                radiation.minimum_highpass_300_energy_share_milli == 0
                    || radiation.minimum_highpass_300_energy_share_milli > 1_000
                    || !(1_000..=60_000).contains(&radiation.minimum_crest_millidb)
            })
        {
            return Err("causal_audibility_registry_invalid");
        }
        let mut phase_ids = HashSet::new();
        for phase in &record.phases {
            if !valid_token(&phase.phase_id)
                || !phase_ids.insert(phase.phase_id.as_str())
                || phase.minimum_energy_share_milli == 0
                || phase.minimum_energy_share_milli > 1_000
                || !(5..=5_000).contains(&phase.minimum_active_duration_ms)
                || phase.minimum_peak_rms_relative_milli == 0
                || phase.minimum_peak_rms_relative_milli > 1_000
            {
                return Err("causal_audibility_registry_invalid");
            }
        }
        for (index, transition) in record.transitions.iter().enumerate() {
            if transition.from != record.phases[index].phase_id
                || transition.to != record.phases[index + 1].phase_id
                || transition.rms_contrast_millidb.maximum > 120_000
                || transition.rms_contrast_millidb.minimum > transition.rms_contrast_millidb.maximum
            {
                return Err("causal_audibility_registry_invalid");
            }
        }
    }
    Ok(())
}

fn rms_envelope(samples: &[f64], window: usize) -> Vec<f64> {
    samples
        .chunks_exact(window)
        .map(|chunk| {
            (chunk.iter().map(|sample| sample * sample).sum::<f64>() / window as f64).sqrt()
        })
        .collect()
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
    valid_token(value.strip_prefix('_').unwrap_or(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_in_registry_is_valid_and_identity_unique() {
        let registry: CausalAudibilityRegistryV1 =
            serde_json::from_str(REGISTRY_JSON).expect("checked-in registry must decode");
        validate_registry(&registry).expect("checked-in registry must be semantically valid");
        assert_eq!(registry.records.len(), 12);
        assert_eq!(
            system_interaction_causal_audibility_registry_sha256(),
            "bf65d1aa86b272314c919c6daf1564294c5ea8c8be2a0238905d775e2d096a8d"
        );
    }

    #[test]
    fn batch72_registry_is_separate_from_frozen_historical_receipts() {
        let registry: CausalAudibilityRegistryV1 =
            serde_json::from_str(BATCH72_REGISTRY_JSON).expect("Batch 72 registry must decode");
        validate_registry(&registry).expect("Batch 72 registry must be semantically valid");
        assert_eq!(registry.records.len(), 3);
        assert_eq!(
            system_interaction_batch72_causal_audibility_registry_sha256(),
            "7940bcb33ff58fa3aa9079ab25d6e3ecc42f689722ded1085476b09d851cd134"
        );
        let historical: CausalAudibilityRegistryV1 =
            serde_json::from_str(REGISTRY_JSON).expect("historical registry must decode");
        let mut identities = std::collections::HashSet::new();
        for record in historical.records.iter().chain(&registry.records) {
            assert!(identities.insert((
                record.theme_id.clone(),
                record.event_id.clone(),
                record.engine_render_function.clone(),
            )));
        }
    }

    #[test]
    fn registry_rejects_duplicate_score_identity() {
        let mut registry: CausalAudibilityRegistryV1 =
            serde_json::from_str(REGISTRY_JSON).expect("checked-in registry must decode");
        registry.records.push(registry.records[0].clone());
        assert_eq!(
            validate_registry(&registry),
            Err("causal_audibility_registry_invalid")
        );
    }

    #[test]
    fn registry_rejects_non_adjacent_transition_binding() {
        let mut registry: CausalAudibilityRegistryV1 =
            serde_json::from_str(REGISTRY_JSON).expect("checked-in registry must decode");
        registry.records[1].transitions[0].to = "control_press".to_owned();
        assert_eq!(
            validate_registry(&registry),
            Err("causal_audibility_registry_invalid")
        );
    }

    #[test]
    fn registry_rejects_thresholds_outside_the_ajv_contract() {
        let mut registry: CausalAudibilityRegistryV1 =
            serde_json::from_str(REGISTRY_JSON).expect("checked-in registry must decode");
        registry.records[0].active_duration_ms.minimum = 0;
        registry.records[0].phases[0].minimum_active_duration_ms = 5_001;
        registry.records[1].transitions[0]
            .rms_contrast_millidb
            .maximum = 120_001;
        registry.records[4]
            .radiation
            .as_mut()
            .expect("over-center radiation contract")
            .minimum_highpass_300_energy_share_milli = 0;
        assert_eq!(
            validate_registry(&registry),
            Err("causal_audibility_registry_invalid")
        );
    }
}
