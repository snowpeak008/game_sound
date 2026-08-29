use std::{
    fs,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use timbre_application::{
    SfxCandidateReviewError, SfxManagedArtifactRefV1, SfxMasteredArtifactRefV1,
    SfxMasteringMetrics, SfxMasteringMetricsFixedV1, SfxReviewArtifactClosureV1,
    SfxReviewArtifactReadFailure, SfxReviewArtifactReaderPort, SfxTechnicalCheckStatus,
    SfxTechnicalCheckV1, SfxTechnicalFailureCode, SfxTechnicalQaAssessmentV1,
    SfxTechnicalQaFailure, SfxTechnicalQaInputV1, SfxTechnicalQaMetricsV1, SfxTechnicalQaPolicyV1,
    SfxTechnicalQaPort, finalize_sfx_technical_assessment,
};

const POLICY_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../schemas/sfx/profiles/sfx-technical-qa-policy.v1.json"
));

const CHECK_IDS: [&str; 15] = [
    "artifact_closure",
    "format",
    "sample_rate",
    "sample_width",
    "channels",
    "duration",
    "silence",
    "clipping",
    "peak",
    "loudness",
    "finite_metrics",
    "duplicate",
    "tail",
    "loop_boundary",
    "loop_energy",
];

#[derive(Debug, Clone)]
pub struct SfxOfflineTechnicalQaAdapter {
    output_root: PathBuf,
    policy: SfxTechnicalQaPolicyV1,
    policy_sha256: String,
}

impl SfxOfflineTechnicalQaAdapter {
    /// Creates a read-only offline analyzer rooted at the managed generation directory.
    ///
    /// # Errors
    ///
    /// Returns a stable configuration failure for a relative root or invalid policy.
    pub fn new(
        output_root: impl Into<PathBuf>,
        policy: SfxTechnicalQaPolicyV1,
    ) -> Result<Self, SfxTechnicalQaFailure> {
        let output_root = output_root.into();
        if !output_root.is_absolute() {
            return Err(SfxTechnicalQaFailure::new(
                "SFX_TECHNICAL_QA_CONFIG_INVALID",
                "managed output root must be absolute",
            ));
        }
        let policy_sha256 = policy.sha256().map_err(contract_failure)?;
        Ok(Self {
            output_root,
            policy,
            policy_sha256,
        })
    }

    /// Loads the checked-in strict production policy and creates its adapter.
    ///
    /// # Errors
    ///
    /// Returns a stable configuration failure when the checked-in profile is malformed.
    pub fn from_checked_in_profile(
        output_root: impl Into<PathBuf>,
    ) -> Result<(Self, SfxTechnicalQaPolicyV1), SfxTechnicalQaFailure> {
        let policy: SfxTechnicalQaPolicyV1 =
            serde_json::from_str(POLICY_JSON).map_err(|error| {
                SfxTechnicalQaFailure::new(
                    "SFX_TECHNICAL_QA_POLICY_INVALID",
                    format!("decode checked-in policy: {error}"),
                )
            })?;
        let adapter = Self::new(output_root, policy.clone())?;
        Ok((adapter, policy))
    }

    fn analyze(
        &self,
        input: &SfxTechnicalQaInputV1,
    ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure> {
        if !is_lower_sha256(&input.candidate_fingerprint_sha256)
            || input.job_id.is_empty()
            || input.job_id.len() > 128
            || !input
                .job_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(SfxTechnicalQaFailure::new(
                "SFX_TECHNICAL_QA_INPUT_INVALID",
                "candidate fingerprint or job identity is invalid",
            ));
        }
        let Some(mastering) = &input.result.mastering else {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::ArtifactMissing,
                "succeeded SFX job is missing mandatory mastering metadata",
            );
        };
        let root = match canonical_directory(&self.output_root) {
            Ok(root) => root,
            Err(detail) => {
                return self.structural_rejection(
                    input,
                    SfxTechnicalFailureCode::ArtifactMissing,
                    detail,
                );
            }
        };
        let expected_mastered = self.output_root.join(format!("{}.wav", input.job_id));
        let expected_raw = self.output_root.join(format!("{}.raw.wav", input.job_id));
        let expected_audit = self
            .output_root
            .join(format!("{}.mastering.json", input.job_id));
        let mastered = match canonical_managed_file(&root, &expected_mastered) {
            Ok(path) => path,
            Err((code, detail)) => return self.structural_rejection(input, code, detail),
        };
        let raw = match canonical_managed_file(&root, &expected_raw) {
            Ok(path) => path,
            Err((code, detail)) => return self.structural_rejection(input, code, detail),
        };
        let audit = match canonical_managed_file(&root, &expected_audit) {
            Ok(path) => path,
            Err((code, detail)) => return self.structural_rejection(input, code, detail),
        };
        let result_path = match canonical_managed_file(&root, &input.result.wav_path) {
            Ok(path) => path,
            Err((code, detail)) => return self.structural_rejection(input, code, detail),
        };
        let report_raw = match canonical_managed_file(&root, &mastering.raw_wav_path) {
            Ok(path) => path,
            Err((code, detail)) => return self.structural_rejection(input, code, detail),
        };
        let report_audit = match canonical_managed_file(&root, &mastering.audit_json_path) {
            Ok(path) => path,
            Err((code, detail)) => return self.structural_rejection(input, code, detail),
        };
        if mastered != result_path || raw != report_raw || audit != report_audit {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::ArtifactPathInvalid,
                "mastered, raw, or audit path is not the exact managed job sibling",
            );
        }
        let mastered_bytes = match fs::read(&mastered) {
            Ok(bytes) => bytes,
            Err(error) => {
                return self.structural_rejection(
                    input,
                    SfxTechnicalFailureCode::ArtifactMissing,
                    format!("read mastered WAV: {error}"),
                );
            }
        };
        let raw_bytes = match fs::read(&raw) {
            Ok(bytes) => bytes,
            Err(error) => {
                return self.structural_rejection(
                    input,
                    SfxTechnicalFailureCode::ArtifactMissing,
                    format!("read raw WAV: {error}"),
                );
            }
        };
        let audit_bytes = match fs::read(&audit) {
            Ok(bytes) if !bytes.is_empty() && bytes.len() <= 256 * 1024 => bytes,
            Ok(_) => {
                return self.structural_rejection(
                    input,
                    SfxTechnicalFailureCode::MasteringAuditMismatch,
                    "mastering audit size is outside the bounded contract",
                );
            }
            Err(error) => {
                return self.structural_rejection(
                    input,
                    SfxTechnicalFailureCode::ArtifactMissing,
                    format!("read mastering audit: {error}"),
                );
            }
        };
        let mastered_sha256 = sha256(&mastered_bytes);
        let raw_sha256 = sha256(&raw_bytes);
        let audit_sha256 = sha256(&audit_bytes);
        if mastered_sha256 != input.result.sha256
            || mastered_sha256 != mastering.mastered_sha256
            || raw_sha256 != mastering.raw_sha256
            || audit_sha256 != mastering.audit_sha256
            || u64::try_from(mastered_bytes.len()).ok() != Some(input.result.bytes)
        {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::ArtifactHashMismatch,
                "artifact bytes, sizes, or hashes do not match the generation ledger",
            );
        }
        if mastered_sha256 == raw_sha256 {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::ArtifactHashMismatch,
                "raw and mastered artifacts must have independent byte identities",
            );
        }
        if !mastering_metrics_finite(input) {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::NonFiniteMetric,
                "generation and mastering metrics must be finite",
            );
        }
        let audit_json: serde_json::Value = match serde_json::from_slice(&audit_bytes) {
            Ok(value) => value,
            Err(error) => {
                return self.structural_rejection(
                    input,
                    SfxTechnicalFailureCode::MasteringAuditMismatch,
                    format!("parse mastering audit: {error}"),
                );
            }
        };
        if !audit_matches(&audit_json, input) {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::MasteringAuditMismatch,
                "mastering audit content does not close with the generation result",
            );
        }
        if mastering.policy_version != "timbre-sfx-mastering-v1"
            || !is_lower_sha256(&mastering.profile_fingerprint)
            || mastering.action_count == 0
            || !mastering.passed
        {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::MasteringAuditMismatch,
                "mastering policy, profile fingerprint, action count, or pass fact is invalid",
            );
        }
        let mastered_wav = match decode_pcm24_wav(&mastered_bytes) {
            Ok(value) => value,
            Err((code, error)) => {
                return self.structural_rejection(input, code, error);
            }
        };
        let raw_wav = match decode_pcm24_wav(&raw_bytes) {
            Ok(value) => value,
            Err((code, error)) => {
                return self.structural_rejection(input, code, format!("raw WAV: {error}"));
            }
        };
        if mastered_wav.frames != input.result.frames {
            return self.structural_rejection(
                input,
                SfxTechnicalFailureCode::ArtifactHashMismatch,
                "decoded mastered frame count does not match the generation ledger",
            );
        }
        let raw_relative = relative_managed_path(&root, &raw).map_err(path_failure)?;
        let mastered_relative = relative_managed_path(&root, &mastered).map_err(path_failure)?;
        let audit_relative = relative_managed_path(&root, &audit).map_err(path_failure)?;
        let closure = SfxReviewArtifactClosureV1 {
            raw: SfxManagedArtifactRefV1 {
                relative_path: raw_relative,
                sha256: raw_sha256,
            },
            mastered: SfxMasteredArtifactRefV1 {
                relative_path: mastered_relative,
                sha256: mastered_sha256.clone(),
                bytes: input.result.bytes,
                frames: input.result.frames,
                sample_rate_hz: input.result.sample_rate_hz,
                channels: input.result.channels,
                sample_width_bits: input.result.sample_width_bits,
            },
            audit: SfxManagedArtifactRefV1 {
                relative_path: audit_relative,
                sha256: audit_sha256,
            },
            mastering_policy_version: mastering.policy_version.clone(),
            mastering_profile: mastering.profile,
            mastering_profile_fingerprint_sha256: mastering.profile_fingerprint.clone(),
            raw_metrics: fixed_mastering_metrics(&mastering.raw_metrics),
            final_metrics: fixed_mastering_metrics(&mastering.final_metrics),
            action_count: mastering.action_count,
            passed: mastering.passed,
        };

        let mono = mastered_wav.downmix_mono();
        let duration_ms = duration_ms(mastered_wav.frames, mastered_wav.sample_rate_hz);
        let signal = signal_metrics(
            &mono,
            mastered_wav.sample_rate_hz,
            usize::from(self.policy.duplicate_fingerprint_blocks),
        );
        let mut checks = Vec::with_capacity(CHECK_IDS.len());
        checks.push(pass(
            "artifact_closure",
            "raw/mastered/audit hash closure verified",
        ));
        checks.push(pass("format", "RIFF PCM audio decoded"));
        checks.push(check(
            "sample_rate",
            mastered_wav.sample_rate_hz == self.policy.sample_rate_hz
                && raw_wav.sample_rate_hz == self.policy.sample_rate_hz
                && input.result.sample_rate_hz == self.policy.sample_rate_hz,
            SfxTechnicalFailureCode::SampleRateInvalid,
            "raw and mastered sample rate must be 48000 Hz",
        ));
        checks.push(check(
            "sample_width",
            mastered_wav.sample_width_bits == self.policy.sample_width_bits
                && raw_wav.sample_width_bits == self.policy.sample_width_bits
                && input.result.sample_width_bits == self.policy.sample_width_bits,
            SfxTechnicalFailureCode::SampleWidthInvalid,
            "raw and mastered sample width must be PCM24",
        ));
        checks.push(check(
            "channels",
            self.policy
                .allowed_channels
                .contains(&mastered_wav.channels)
                && self.policy.allowed_channels.contains(&raw_wav.channels)
                && mastered_wav.channels == input.result.channels,
            SfxTechnicalFailureCode::ChannelInvalid,
            "channel count must be one or two and match the ledger",
        ));
        checks.push(check(
            "duration",
            duration_ms.abs_diff(input.target_duration_ms) <= self.policy.duration_tolerance_ms,
            SfxTechnicalFailureCode::DurationOutOfTolerance,
            "mastered duration must remain inside the intent tolerance",
        ));
        checks.push(check(
            "silence",
            signal.rms_dbfs * 1_000.0 > f64::from(self.policy.near_silence_rms_dbfs_milli),
            SfxTechnicalFailureCode::SilentOrNearSilent,
            "integrated RMS must exceed the near-silence floor",
        ));
        checks.push(check(
            "clipping",
            signal.clipped_ratio * 1_000_000.0
                <= f64::from(self.policy.maximum_clipped_sample_ratio_ppm),
            SfxTechnicalFailureCode::ClippingDetected,
            "full-scale sample ratio must remain below the clipping budget",
        ));
        checks.push(check(
            "peak",
            signal.peak_dbfs * 1_000.0 >= f64::from(self.policy.minimum_peak_dbfs_milli)
                && signal.peak_dbfs * 1_000.0 <= f64::from(self.policy.maximum_peak_dbfs_milli),
            SfxTechnicalFailureCode::PeakOutOfRange,
            "peak must remain inside the frozen policy range",
        ));
        checks.push(check(
            "loudness",
            signal.rms_dbfs * 1_000.0 >= f64::from(self.policy.minimum_loudness_dbfs_milli)
                && signal.rms_dbfs * 1_000.0 <= f64::from(self.policy.maximum_loudness_dbfs_milli),
            SfxTechnicalFailureCode::LoudnessOutOfRange,
            "RMS must remain inside the frozen policy range",
        ));
        checks.push(check(
            "finite_metrics",
            mastering_metrics_finite(input),
            SfxTechnicalFailureCode::NonFiniteMetric,
            "generation and mastering metrics must be finite",
        ));
        checks.push(check(
            "duplicate",
            !input.existing_mastered_sha256.contains(&mastered_sha256)
                && !input
                    .existing_perceptual_fingerprint_sha256
                    .contains(&signal.perceptual_fingerprint_sha256),
            SfxTechnicalFailureCode::DuplicateAudio,
            "candidate must not duplicate an earlier exact or bounded perceptual identity",
        ));
        if input.loop_expected {
            checks.push(not_applicable(
                "tail",
                "one-shot tail check does not apply to loops",
            ));
            checks.push(check(
                "loop_boundary",
                signal.loop_boundary_rms_dbfs * 1_000.0
                    <= f64::from(self.policy.loop_boundary_rms_dbfs_milli),
                SfxTechnicalFailureCode::LoopBoundaryDiscontinuity,
                "loop boundary discontinuity must remain below the frozen threshold",
            ));
            checks.push(check(
                "loop_energy",
                signal.loop_energy_drift_db.abs() * 1_000.0
                    <= f64::from(self.policy.loop_energy_drift_db_milli),
                SfxTechnicalFailureCode::LoopEnergyDrift,
                "loop head/tail energy drift must remain below the frozen threshold",
            ));
        } else {
            checks.push(check(
                "tail",
                signal.tail_rms_dbfs * 1_000.0
                    <= f64::from(self.policy.one_shot_tail_rms_dbfs_milli),
                SfxTechnicalFailureCode::TailDiscontinuity,
                "one-shot tail must decay below the frozen threshold",
            ));
            checks.push(not_applicable(
                "loop_boundary",
                "loop boundary check does not apply to a bounded one-shot",
            ));
            checks.push(not_applicable(
                "loop_energy",
                "loop energy check does not apply to a bounded one-shot",
            ));
        }
        let failure_codes = checks
            .iter()
            .filter_map(|check| check.failure_code)
            .collect::<Vec<_>>();
        let passed = failure_codes.is_empty();
        let audio_contract_valid = mastered_wav.sample_rate_hz == self.policy.sample_rate_hz
            && raw_wav.sample_rate_hz == self.policy.sample_rate_hz
            && mastered_wav.sample_width_bits == self.policy.sample_width_bits
            && raw_wav.sample_width_bits == self.policy.sample_width_bits
            && self
                .policy
                .allowed_channels
                .contains(&mastered_wav.channels)
            && self.policy.allowed_channels.contains(&raw_wav.channels)
            && mastered_wav.channels == input.result.channels;
        finalize_sfx_technical_assessment(SfxTechnicalQaAssessmentV1 {
            schema_version: "1.0.0".to_owned(),
            policy_id: self.policy.policy_id.clone(),
            policy_sha256: self.policy_sha256.clone(),
            candidate_fingerprint_sha256: input.candidate_fingerprint_sha256.clone(),
            checks,
            failure_codes,
            passed,
            metrics: Some(SfxTechnicalQaMetricsV1 {
                duration_ms,
                peak_dbfs_milli: db_milli(signal.peak_dbfs),
                rms_dbfs_milli: db_milli(signal.rms_dbfs),
                clipped_sample_ratio_ppm: ratio_ppm(signal.clipped_ratio),
                tail_rms_dbfs_milli: db_milli(signal.tail_rms_dbfs),
                loop_boundary_rms_dbfs_milli: input
                    .loop_expected
                    .then_some(db_milli(signal.loop_boundary_rms_dbfs)),
                loop_energy_drift_db_milli: input
                    .loop_expected
                    .then_some(db_milli(signal.loop_energy_drift_db)),
                perceptual_fingerprint_sha256: signal.perceptual_fingerprint_sha256,
            }),
            artifact_closure: audio_contract_valid.then_some(closure),
            assessment_sha256: String::new(),
        })
        .map_err(contract_failure)
    }

    fn structural_rejection(
        &self,
        input: &SfxTechnicalQaInputV1,
        code: SfxTechnicalFailureCode,
        detail: impl Into<String>,
    ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure> {
        let detail = detail.into();
        let failed_id = match code {
            SfxTechnicalFailureCode::ArtifactMissing
            | SfxTechnicalFailureCode::ArtifactPathInvalid
            | SfxTechnicalFailureCode::ArtifactHashMismatch => "artifact_closure",
            SfxTechnicalFailureCode::MasteringAuditMismatch => "artifact_closure",
            SfxTechnicalFailureCode::FormatInvalid => "format",
            SfxTechnicalFailureCode::SampleWidthInvalid => "sample_width",
            SfxTechnicalFailureCode::ChannelInvalid => "channels",
            SfxTechnicalFailureCode::NonFiniteMetric => "finite_metrics",
            _ => "artifact_closure",
        };
        let checks = CHECK_IDS
            .into_iter()
            .map(|id| {
                if id == failed_id {
                    SfxTechnicalCheckV1 {
                        check_id: id.to_owned(),
                        status: SfxTechnicalCheckStatus::Failed,
                        failure_code: Some(code),
                        detail: detail.clone(),
                    }
                } else {
                    not_applicable(id, "not evaluated after fail-closed structural rejection")
                }
            })
            .collect();
        finalize_sfx_technical_assessment(SfxTechnicalQaAssessmentV1 {
            schema_version: "1.0.0".to_owned(),
            policy_id: self.policy.policy_id.clone(),
            policy_sha256: self.policy_sha256.clone(),
            candidate_fingerprint_sha256: input.candidate_fingerprint_sha256.clone(),
            checks,
            failure_codes: vec![code],
            passed: false,
            metrics: None,
            artifact_closure: None,
            assessment_sha256: String::new(),
        })
        .map_err(contract_failure)
    }
}

impl SfxTechnicalQaPort for SfxOfflineTechnicalQaAdapter {
    fn assess(
        &self,
        input: &SfxTechnicalQaInputV1,
    ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure> {
        self.analyze(input)
    }
}

impl SfxReviewArtifactReaderPort for SfxOfflineTechnicalQaAdapter {
    fn read_verified(
        &self,
        artifact: &SfxManagedArtifactRefV1,
        maximum_bytes: u64,
    ) -> Result<Vec<u8>, SfxReviewArtifactReadFailure> {
        if maximum_bytes == 0 || maximum_bytes > 64 * 1024 * 1024 {
            return Err(read_failure(
                "SFX_REVIEW_ARTIFACT_SIZE_INVALID",
                "artifact read budget is invalid",
            ));
        }
        let root = canonical_directory(&self.output_root)
            .map_err(|detail| read_failure("SFX_REVIEW_ARTIFACT_ROOT_INVALID", detail))?;
        let candidate = self.output_root.join(&artifact.relative_path);
        let path = canonical_managed_file(&root, &candidate)
            .map_err(|(_, detail)| read_failure("SFX_REVIEW_ARTIFACT_PATH_INVALID", detail))?;
        let metadata = fs::metadata(&path)
            .map_err(|error| read_failure("SFX_REVIEW_ARTIFACT_IO", error.to_string()))?;
        if metadata.len() > maximum_bytes {
            return Err(read_failure(
                "SFX_REVIEW_ARTIFACT_TOO_LARGE",
                "artifact exceeds the bounded IPC playback budget",
            ));
        }
        let bytes = fs::read(path)
            .map_err(|error| read_failure("SFX_REVIEW_ARTIFACT_IO", error.to_string()))?;
        if sha256(&bytes) != artifact.sha256 {
            return Err(read_failure(
                "SFX_REVIEW_ARTIFACT_HASH_MISMATCH",
                "artifact bytes changed after the blind package was built",
            ));
        }
        Ok(bytes)
    }
}

#[derive(Debug)]
struct DecodedPcm24 {
    sample_rate_hz: u32,
    channels: u16,
    sample_width_bits: u16,
    frames: u64,
    samples: Vec<f64>,
}

impl DecodedPcm24 {
    fn downmix_mono(&self) -> Vec<f64> {
        self.samples
            .chunks_exact(usize::from(self.channels))
            .map(|frame| frame.iter().sum::<f64>() / f64::from(self.channels))
            .collect()
    }
}

struct SignalMetrics {
    peak_dbfs: f64,
    rms_dbfs: f64,
    clipped_ratio: f64,
    tail_rms_dbfs: f64,
    loop_boundary_rms_dbfs: f64,
    loop_energy_drift_db: f64,
    perceptual_fingerprint_sha256: String,
}

fn decode_pcm24_wav(bytes: &[u8]) -> Result<DecodedPcm24, (SfxTechnicalFailureCode, String)> {
    let invalid = |message: &str| (SfxTechnicalFailureCode::FormatInvalid, message.to_owned());
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(invalid("WAV is truncated or lacks RIFF/WAVE identity"));
    }
    let declared_riff_size =
        usize::try_from(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]))
            .map_err(|_| invalid("WAV RIFF size overflow"))?;
    if declared_riff_size.checked_add(8) != Some(bytes.len()) {
        return Err(invalid("WAV RIFF size does not match the exact file bytes"));
    }
    let mut offset = 12_usize;
    let mut format = None;
    let mut data = None;
    while offset.checked_add(8).is_some_and(|end| end <= bytes.len()) {
        let id = &bytes[offset..offset + 4];
        let size = usize::try_from(u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]))
        .map_err(|_| invalid("WAV chunk size overflow"))?;
        let start = offset + 8;
        let end = start
            .checked_add(size)
            .ok_or_else(|| invalid("WAV chunk size overflow"))?;
        if end > bytes.len() {
            return Err(invalid("WAV chunk exceeds file bytes"));
        }
        if size % 2 == 1 && bytes.get(end) != Some(&0) {
            return Err(invalid(
                "WAV odd-sized chunk must end with one canonical zero pad byte",
            ));
        }
        if id == b"fmt " {
            if format.is_some() {
                return Err(invalid("WAV contains duplicate fmt chunks"));
            }
            if size != 16 {
                return Err(invalid("WAV PCM fmt chunk must be exactly 16 bytes"));
            }
            format = Some((
                u16::from_le_bytes([bytes[start], bytes[start + 1]]),
                u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]),
                u32::from_le_bytes([
                    bytes[start + 4],
                    bytes[start + 5],
                    bytes[start + 6],
                    bytes[start + 7],
                ]),
                u32::from_le_bytes([
                    bytes[start + 8],
                    bytes[start + 9],
                    bytes[start + 10],
                    bytes[start + 11],
                ]),
                u16::from_le_bytes([bytes[start + 12], bytes[start + 13]]),
                u16::from_le_bytes([bytes[start + 14], bytes[start + 15]]),
            ));
        } else if id == b"data" {
            if data.is_some() {
                return Err(invalid("WAV contains duplicate data chunks"));
            }
            data = Some(&bytes[start..end]);
        }
        offset = end
            .checked_add(size % 2)
            .filter(|next| *next <= bytes.len())
            .ok_or_else(|| invalid("WAV chunk padding exceeds file bytes"))?;
    }
    if offset != bytes.len() {
        return Err(invalid("WAV contains an incomplete trailing chunk header"));
    }
    let (audio_format, channels, sample_rate_hz, byte_rate, block_align, sample_width_bits) =
        format.ok_or_else(|| invalid("WAV fmt chunk is missing"))?;
    let data = data.ok_or_else(|| invalid("WAV data chunk is missing"))?;
    if audio_format != 1 {
        return Err(invalid("WAV must use integer PCM encoding"));
    }
    if sample_width_bits != 24 {
        return Err((
            SfxTechnicalFailureCode::SampleWidthInvalid,
            "WAV sample width must be PCM24".to_owned(),
        ));
    }
    if ![1, 2].contains(&channels) {
        return Err((
            SfxTechnicalFailureCode::ChannelInvalid,
            "WAV channel count must be one or two".to_owned(),
        ));
    }
    let expected_block_align = channels
        .checked_mul(3)
        .ok_or_else(|| invalid("WAV block alignment overflow"))?;
    let expected_byte_rate = sample_rate_hz
        .checked_mul(u32::from(expected_block_align))
        .ok_or_else(|| invalid("WAV byte rate overflow"))?;
    if block_align != expected_block_align || byte_rate != expected_byte_rate {
        return Err(invalid(
            "WAV byte rate or block alignment contradicts PCM24 format fields",
        ));
    }
    let frame_bytes = usize::from(expected_block_align);
    if data.is_empty() || data.len() % frame_bytes != 0 {
        return Err(invalid("WAV PCM24 data is empty or not frame-aligned"));
    }
    let mut samples = Vec::with_capacity(data.len() / 3);
    for chunk in data.chunks_exact(3) {
        let sign = if chunk[2] & 0x80 == 0 { 0 } else { 0xff };
        let value = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], sign]);
        samples.push(f64::from(value) / 8_388_608.0);
    }
    Ok(DecodedPcm24 {
        sample_rate_hz,
        channels,
        sample_width_bits,
        frames: u64::try_from(data.len() / frame_bytes).unwrap_or(u64::MAX),
        samples,
    })
}

fn signal_metrics(samples: &[f64], sample_rate_hz: u32, block_count: usize) -> SignalMetrics {
    let mut peak = 0.0_f64;
    let mut sum_squares = 0.0_f64;
    let mut clipped = 0_usize;
    for sample in samples {
        let absolute = sample.abs();
        peak = peak.max(absolute);
        sum_squares += sample * sample;
        if absolute >= 0.999_999 {
            clipped += 1;
        }
    }
    let rms = (sum_squares / samples.len().max(1) as f64).sqrt();
    let tail_frames = samples
        .len()
        .min(usize::try_from(sample_rate_hz / 4).unwrap_or(usize::MAX))
        .max(1);
    let tail = &samples[samples.len().saturating_sub(tail_frames)..];
    let tail_rms = rms_of(tail);
    let boundary_frames = samples
        .len()
        .saturating_div(2)
        .min(usize::try_from(sample_rate_hz / 50).unwrap_or(usize::MAX))
        .max(1);
    let head = &samples[..boundary_frames.min(samples.len())];
    let tail_boundary = &samples[samples.len().saturating_sub(boundary_frames)..];
    let boundary_rms = head
        .iter()
        .zip(tail_boundary)
        .map(|(left, right)| (left - right).powi(2))
        .sum::<f64>()
        / head.len().max(1) as f64;
    let boundary_rms = boundary_rms.sqrt();
    let head_rms = rms_of(head);
    let tail_boundary_rms = rms_of(tail_boundary);
    let loop_energy_drift_db = linear_to_dbfs(head_rms) - linear_to_dbfs(tail_boundary_rms);
    let mut fingerprint = Sha256::new();
    for block in 0..block_count {
        let start = block * samples.len() / block_count;
        let end = ((block + 1) * samples.len() / block_count)
            .max(start + 1)
            .min(samples.len());
        let block_rms = rms_of(&samples[start.min(samples.len())..end]);
        let quantized = (linear_to_dbfs(block_rms).clamp(-120.0, 12.0) * 10.0).round() as i16;
        fingerprint.update(quantized.to_le_bytes());
    }
    SignalMetrics {
        peak_dbfs: linear_to_dbfs(peak),
        rms_dbfs: linear_to_dbfs(rms),
        clipped_ratio: clipped as f64 / samples.len().max(1) as f64,
        tail_rms_dbfs: linear_to_dbfs(tail_rms),
        loop_boundary_rms_dbfs: linear_to_dbfs(boundary_rms),
        loop_energy_drift_db,
        perceptual_fingerprint_sha256: hex_bytes(&fingerprint.finalize()),
    }
}

fn rms_of(samples: &[f64]) -> f64 {
    (samples.iter().map(|value| value * value).sum::<f64>() / samples.len().max(1) as f64).sqrt()
}

fn linear_to_dbfs(value: f64) -> f64 {
    if value <= 0.0 {
        -120.0
    } else {
        (20.0 * value.log10()).max(-120.0)
    }
}

fn duration_ms(frames: u64, sample_rate_hz: u32) -> u32 {
    let value = u128::from(frames) * 1_000 / u128::from(sample_rate_hz.max(1));
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn db_milli(value: f64) -> i32 {
    (value * 1_000.0)
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

fn ratio_ppm(value: f64) -> u32 {
    (value * 1_000_000.0).round().clamp(0.0, 1_000_000.0) as u32
}

fn hz_milli(value: f64) -> u64 {
    (value * 1_000.0).round().clamp(0.0, u64::MAX as f64) as u64
}

fn fixed_mastering_metrics(metrics: &SfxMasteringMetrics) -> SfxMasteringMetricsFixedV1 {
    SfxMasteringMetricsFixedV1 {
        peak_dbfs_milli: db_milli(metrics.peak_dbfs),
        rms_dbfs_milli: db_milli(metrics.rms_dbfs),
        sub_bass_ratio_ppm: ratio_ppm(metrics.sub_bass_ratio),
        body_ratio_ppm: ratio_ppm(metrics.body_ratio),
        presence_ratio_ppm: ratio_ppm(metrics.presence_ratio),
        harsh_band_ratio_ppm: ratio_ppm(metrics.harsh_band_ratio),
        harsh_center_hz_milli: hz_milli(metrics.harsh_center_hz),
        dominant_frequency_hz_milli: hz_milli(metrics.dominant_frequency_hz),
    }
}

fn audit_matches(value: &serde_json::Value, input: &SfxTechnicalQaInputV1) -> bool {
    let Some(mastering) = &input.result.mastering else {
        return false;
    };
    value
        .get("schema_version")
        .and_then(serde_json::Value::as_str)
        == Some("1.0.0")
        && value
            .get("policy_version")
            .and_then(serde_json::Value::as_str)
            == Some(mastering.policy_version.as_str())
        && value.get("profile").and_then(serde_json::Value::as_str)
            == Some(mastering.profile.as_str())
        && value
            .get("profile_fingerprint")
            .and_then(serde_json::Value::as_str)
            == Some(mastering.profile_fingerprint.as_str())
        && value.get("raw_sha256").and_then(serde_json::Value::as_str)
            == Some(mastering.raw_sha256.as_str())
        && value
            .get("mastered_sha256")
            .and_then(serde_json::Value::as_str)
            == Some(input.result.sha256.as_str())
        && value.get("passed").and_then(serde_json::Value::as_bool) == Some(true)
        && value
            .get("failure_reasons")
            .and_then(serde_json::Value::as_array)
            .is_some_and(Vec::is_empty)
}

fn mastering_metrics_finite(input: &SfxTechnicalQaInputV1) -> bool {
    let Some(mastering) = &input.result.mastering else {
        return false;
    };
    [
        input.result.elapsed_seconds,
        input.result.generation_seconds,
        mastering.raw_metrics.peak_dbfs,
        mastering.raw_metrics.rms_dbfs,
        mastering.raw_metrics.sub_bass_ratio,
        mastering.raw_metrics.body_ratio,
        mastering.raw_metrics.presence_ratio,
        mastering.raw_metrics.harsh_band_ratio,
        mastering.raw_metrics.harsh_center_hz,
        mastering.raw_metrics.dominant_frequency_hz,
        mastering.final_metrics.peak_dbfs,
        mastering.final_metrics.rms_dbfs,
        mastering.final_metrics.sub_bass_ratio,
        mastering.final_metrics.body_ratio,
        mastering.final_metrics.presence_ratio,
        mastering.final_metrics.harsh_band_ratio,
        mastering.final_metrics.harsh_center_hz,
        mastering.final_metrics.dominant_frequency_hz,
    ]
    .into_iter()
    .all(f64::is_finite)
}

fn check(
    id: &str,
    passed: bool,
    code: SfxTechnicalFailureCode,
    detail: &str,
) -> SfxTechnicalCheckV1 {
    SfxTechnicalCheckV1 {
        check_id: id.to_owned(),
        status: if passed {
            SfxTechnicalCheckStatus::Passed
        } else {
            SfxTechnicalCheckStatus::Failed
        },
        failure_code: (!passed).then_some(code),
        detail: detail.to_owned(),
    }
}

fn pass(id: &str, detail: &str) -> SfxTechnicalCheckV1 {
    SfxTechnicalCheckV1 {
        check_id: id.to_owned(),
        status: SfxTechnicalCheckStatus::Passed,
        failure_code: None,
        detail: detail.to_owned(),
    }
}

fn not_applicable(id: &str, detail: &str) -> SfxTechnicalCheckV1 {
    SfxTechnicalCheckV1 {
        check_id: id.to_owned(),
        status: SfxTechnicalCheckStatus::NotApplicable,
        failure_code: None,
        detail: detail.to_owned(),
    }
}

fn canonical_directory(path: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|error| format!("canonicalize managed output root: {error}"))
}

fn canonical_managed_file(
    root: &Path,
    path: &Path,
) -> Result<PathBuf, (SfxTechnicalFailureCode, String)> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        (
            SfxTechnicalFailureCode::ArtifactMissing,
            format!("inspect managed artifact: {error}"),
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err((
            SfxTechnicalFailureCode::ArtifactPathInvalid,
            "managed artifact must be a regular non-symlink file".to_owned(),
        ));
    }
    let canonical = fs::canonicalize(path).map_err(|error| {
        (
            SfxTechnicalFailureCode::ArtifactPathInvalid,
            format!("canonicalize managed artifact: {error}"),
        )
    })?;
    if !canonical.starts_with(root) || canonical.parent() != Some(root) {
        return Err((
            SfxTechnicalFailureCode::ArtifactPathInvalid,
            "managed artifact escaped or used a sibling output directory".to_owned(),
        ));
    }
    Ok(canonical)
}

fn relative_managed_path(root: &Path, path: &Path) -> Result<String, String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "artifact is outside the managed output root".to_owned())?;
    let value = relative
        .to_str()
        .ok_or_else(|| "artifact path is not Unicode".to_owned())?
        .replace('\\', "/");
    if value.is_empty() || value.contains("..") || value.contains(':') || value.starts_with('/') {
        return Err("artifact relative path is unsafe".to_owned());
    }
    Ok(value)
}

fn sha256(bytes: &[u8]) -> String {
    hex_bytes(&Sha256::digest(bytes))
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn contract_failure(error: SfxCandidateReviewError) -> SfxTechnicalQaFailure {
    SfxTechnicalQaFailure::new(error.stable_code(), error.to_string())
}

fn path_failure(message: String) -> SfxTechnicalQaFailure {
    SfxTechnicalQaFailure::new("SFX_TECHNICAL_QA_PATH_INVALID", message)
}

fn read_failure(
    code: impl Into<String>,
    message: impl Into<String>,
) -> SfxReviewArtifactReadFailure {
    SfxReviewArtifactReadFailure {
        code: code.into(),
        message: message.into(),
    }
}
