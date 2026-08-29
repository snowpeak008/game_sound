use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};
use timbre_application::{
    JobResult, SfxMasteringMetrics, SfxMasteringProfile, SfxMasteringReport,
    SfxTechnicalFailureCode, SfxTechnicalQaInputV1, SfxTechnicalQaPort,
};
use timbre_infrastructure::sfx_technical_qa::SfxOfflineTechnicalQaAdapter;

struct Fixture {
    root: PathBuf,
    input: SfxTechnicalQaInputV1,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn offline_pcm24_one_shot_closes_artifacts_and_uses_not_applicable_loop_checks() {
    let fixture = fixture(false, 48_000, 24, 2, false);
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");

    let assessment = adapter.assess(&fixture.input).expect("assessment");

    assert!(assessment.passed, "{:?}", assessment.failure_codes);
    assert!(assessment.artifact_closure.is_some());
    assert!(assessment
        .checks
        .iter()
        .filter(|check| check.check_id.starts_with("loop_"))
        .all(|check| check.status == timbre_application::SfxTechnicalCheckStatus::NotApplicable));
    assert!(
        assessment
            .checks
            .iter()
            .find(|check| check.check_id == "tail")
            .is_some_and(
                |check| check.status == timbre_application::SfxTechnicalCheckStatus::Passed
            )
    );
}

#[test]
fn seamless_loop_runs_loop_checks_and_marks_tail_not_applicable() {
    let fixture = fixture(true, 48_000, 24, 2, false);
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");

    let assessment = adapter.assess(&fixture.input).expect("assessment");

    assert!(assessment.passed, "{:?}", assessment.failure_codes);
    assert!(
        assessment
            .checks
            .iter()
            .find(|check| check.check_id == "tail")
            .is_some_and(
                |check| check.status == timbre_application::SfxTechnicalCheckStatus::NotApplicable
            )
    );
    assert!(
        assessment
            .metrics
            .as_ref()
            .and_then(|metrics| metrics.loop_boundary_rms_dbfs_milli)
            .is_some()
    );
}

#[test]
fn duplicate_and_hash_tamper_are_fail_closed_without_modifying_audio() {
    let mut fixture = fixture(false, 48_000, 24, 2, false);
    let original = fs::read(&fixture.input.result.wav_path).expect("mastered bytes");
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");
    fixture.input.existing_mastered_sha256 = vec![fixture.input.result.sha256.clone()];

    let duplicate = adapter
        .assess(&fixture.input)
        .expect("duplicate assessment");
    assert!(!duplicate.passed);
    assert_eq!(
        duplicate.failure_codes,
        vec![SfxTechnicalFailureCode::DuplicateAudio]
    );
    assert_eq!(
        fs::read(&fixture.input.result.wav_path).expect("mastered after analysis"),
        original,
        "technical QA must remain read-only"
    );

    let mut tampered = original.clone();
    *tampered.last_mut().expect("sample byte") ^= 1;
    fs::write(&fixture.input.result.wav_path, tampered).expect("tamper fixture");
    let rejected = adapter.assess(&fixture.input).expect("tamper assessment");
    assert_eq!(
        rejected.failure_codes,
        vec![SfxTechnicalFailureCode::ArtifactHashMismatch]
    );
    assert!(rejected.artifact_closure.is_none());
}

#[test]
fn wrong_audio_contract_and_non_finite_mastering_metric_never_pass() {
    let wrong_rate_fixture = fixture(false, 44_100, 24, 2, false);
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&wrong_rate_fixture.root)
            .expect("adapter");
    let assessment = adapter
        .assess(&wrong_rate_fixture.input)
        .expect("rate assessment");
    assert!(
        assessment
            .failure_codes
            .contains(&SfxTechnicalFailureCode::SampleRateInvalid)
    );

    let mut non_finite = fixture(false, 48_000, 24, 2, false);
    non_finite
        .input
        .result
        .mastering
        .as_mut()
        .expect("mastering")
        .raw_metrics
        .rms_dbfs = f64::NAN;
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&non_finite.root).expect("adapter");
    let assessment = adapter
        .assess(&non_finite.input)
        .expect("finite assessment");
    assert!(
        assessment
            .failure_codes
            .contains(&SfxTechnicalFailureCode::NonFiniteMetric)
    );
}

#[test]
fn wrong_width_channels_and_truncated_riff_have_stable_failure_codes() {
    for (width, channels, expected) in [
        (16, 2, SfxTechnicalFailureCode::SampleWidthInvalid),
        (24, 3, SfxTechnicalFailureCode::ChannelInvalid),
    ] {
        let fixture = fixture(false, 48_000, width, channels, false);
        let (adapter, _) =
            SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");
        let assessment = adapter.assess(&fixture.input).expect("contract rejection");
        assert_eq!(assessment.failure_codes, vec![expected]);
        assert!(assessment.artifact_closure.is_none());
    }

    let mut truncated = fixture(false, 48_000, 24, 2, false);
    let bytes = fs::read(&truncated.input.result.wav_path).expect("mastered")[..30].to_vec();
    replace_mastered_bytes(&mut truncated, bytes);
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&truncated.root).expect("adapter");
    let assessment = adapter.assess(&truncated.input).expect("format rejection");
    assert_eq!(
        assessment.failure_codes,
        vec![SfxTechnicalFailureCode::FormatInvalid]
    );
}

#[test]
fn contradictory_riff_sizes_rates_alignment_and_duplicate_chunks_are_format_invalid() {
    let mutations: [fn(&mut Vec<u8>); 6] = [
        |bytes| bytes[4..8].copy_from_slice(&0_u32.to_le_bytes()),
        |bytes| bytes[16..20].copy_from_slice(&18_u32.to_le_bytes()),
        |bytes| bytes[28..32].copy_from_slice(&1_u32.to_le_bytes()),
        |bytes| bytes[32..34].copy_from_slice(&1_u16.to_le_bytes()),
        |bytes| {
            let duplicate_fmt = bytes[12..36].to_vec();
            bytes.splice(36..36, duplicate_fmt);
            let riff_size = u32::try_from(bytes.len() - 8).expect("RIFF size");
            bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
        },
        |bytes| {
            bytes.extend_from_slice(b"data");
            bytes.extend_from_slice(&0_u32.to_le_bytes());
            let riff_size = u32::try_from(bytes.len() - 8).expect("RIFF size");
            bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
        },
    ];
    for mutate in mutations {
        let mut fixture = fixture(false, 48_000, 24, 2, false);
        let mut bytes = fs::read(&fixture.input.result.wav_path).expect("mastered bytes");
        mutate(&mut bytes);
        replace_mastered_bytes(&mut fixture, bytes);
        let (adapter, _) =
            SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");
        let assessment = adapter.assess(&fixture.input).expect("format assessment");
        assert_eq!(
            assessment.failure_codes,
            vec![SfxTechnicalFailureCode::FormatInvalid]
        );
        assert!(assessment.artifact_closure.is_none());
    }
}

#[test]
fn odd_riff_chunk_padding_is_canonical_and_boundary_complete() {
    let insert_odd_junk = |bytes: &mut Vec<u8>, pad: Option<u8>| {
        let mut chunk = b"JUNK\x01\0\0\0\x7f".to_vec();
        if let Some(pad) = pad {
            chunk.push(pad);
        }
        bytes.splice(36..36, chunk);
        let riff_size = u32::try_from(bytes.len() - 8).expect("RIFF size");
        bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
    };

    let mut valid = fixture(false, 48_000, 24, 2, false);
    let mut valid_bytes = fs::read(&valid.input.result.wav_path).expect("mastered bytes");
    insert_odd_junk(&mut valid_bytes, Some(0));
    replace_mastered_bytes(&mut valid, valid_bytes);
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&valid.root).expect("adapter");
    let assessment = adapter.assess(&valid.input).expect("padded assessment");
    assert!(assessment.passed, "{:?}", assessment.failure_codes);

    let mutations: [fn(&mut Vec<u8>); 3] = [
        |bytes| {
            let mut chunk = b"JUNK\x01\0\0\0\x7f\x01".to_vec();
            bytes.splice(36..36, chunk.drain(..));
        },
        |bytes| {
            bytes.extend_from_slice(b"JUNK\x01\0\0\0\x7f");
        },
        |bytes| {
            bytes.extend_from_slice(b"PART");
        },
    ];
    for mutate in mutations {
        let mut invalid = fixture(false, 48_000, 24, 2, false);
        let mut bytes = fs::read(&invalid.input.result.wav_path).expect("mastered bytes");
        mutate(&mut bytes);
        let riff_size = u32::try_from(bytes.len() - 8).expect("RIFF size");
        bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
        replace_mastered_bytes(&mut invalid, bytes);
        let (adapter, _) =
            SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&invalid.root).expect("adapter");
        let assessment = adapter.assess(&invalid.input).expect("format assessment");
        assert_eq!(
            assessment.failure_codes,
            vec![SfxTechnicalFailureCode::FormatInvalid]
        );
    }
}

#[test]
fn signal_fault_matrix_rejects_silence_clipping_duration_tail_and_loop_discontinuity() {
    let mut silence = fixture(false, 48_000, 24, 2, false);
    let zeros = vec![0; 48_000 * 2];
    replace_mastered_samples(&mut silence, &zeros);
    assert_has_failure(&silence, SfxTechnicalFailureCode::SilentOrNearSilent);

    let mut clipping = fixture(false, 48_000, 24, 2, false);
    let mut clipped = samples(48_000, 48_000, 2, false, 0.45, false);
    clipped
        .iter_mut()
        .take(2_000)
        .for_each(|sample| *sample = 8_388_607);
    replace_mastered_samples(&mut clipping, &clipped);
    assert_has_failure(&clipping, SfxTechnicalFailureCode::ClippingDetected);

    let mut duration = fixture(false, 48_000, 24, 2, false);
    duration.input.target_duration_ms = 1_500;
    assert_has_failure(&duration, SfxTechnicalFailureCode::DurationOutOfTolerance);

    let mut tail = fixture(false, 48_000, 24, 2, false);
    let persistent = samples(48_000, 48_000, 2, true, 0.45, false);
    replace_mastered_samples(&mut tail, &persistent);
    assert_has_failure(&tail, SfxTechnicalFailureCode::TailDiscontinuity);

    let mut loop_fixture = fixture(true, 48_000, 24, 2, false);
    let mut broken_loop = samples(48_000, 48_000, 2, true, 0.45, false);
    let tail_samples = 4_800_usize * 2;
    let start = broken_loop.len() - tail_samples;
    broken_loop[start..].fill(0);
    replace_mastered_samples(&mut loop_fixture, &broken_loop);
    assert_has_failure(
        &loop_fixture,
        SfxTechnicalFailureCode::LoopBoundaryDiscontinuity,
    );
    assert_has_failure(&loop_fixture, SfxTechnicalFailureCode::LoopEnergyDrift);
}

#[test]
fn bounded_perceptual_duplicate_is_rejected_independently_of_exact_hash() {
    let mut fixture = fixture(false, 48_000, 24, 2, false);
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");
    let first = adapter.assess(&fixture.input).expect("first assessment");
    let fingerprint = first
        .metrics
        .expect("metrics")
        .perceptual_fingerprint_sha256;
    fixture.input.existing_perceptual_fingerprint_sha256 = vec![fingerprint];
    let duplicate = adapter
        .assess(&fixture.input)
        .expect("duplicate assessment");
    assert_eq!(
        duplicate.failure_codes,
        vec![SfxTechnicalFailureCode::DuplicateAudio]
    );
}

fn assert_has_failure(fixture: &Fixture, expected: SfxTechnicalFailureCode) {
    let (adapter, _) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&fixture.root).expect("adapter");
    let assessment = adapter.assess(&fixture.input).expect("assessment");
    assert!(!assessment.passed);
    assert!(
        assessment.failure_codes.contains(&expected),
        "{:?}",
        assessment.failure_codes
    );
}

fn replace_mastered_samples(fixture: &mut Fixture, samples: &[i32]) {
    let result = &fixture.input.result;
    replace_mastered_bytes(
        fixture,
        pcm24_wav(
            result.sample_rate_hz,
            result.sample_width_bits,
            result.channels,
            samples,
        ),
    );
}

fn replace_mastered_bytes(fixture: &mut Fixture, bytes: Vec<u8>) {
    fs::write(&fixture.input.result.wav_path, &bytes).expect("replace mastered fixture");
    let mastered_sha256 = sha256(&bytes);
    fixture.input.result.bytes = u64::try_from(bytes.len()).expect("bytes");
    fixture.input.result.sha256 = mastered_sha256.clone();
    let mastering = fixture.input.result.mastering.as_mut().expect("mastering");
    mastering.mastered_sha256 = mastered_sha256.clone();
    let mut audit: serde_json::Value =
        serde_json::from_slice(&fs::read(&mastering.audit_json_path).expect("audit bytes"))
            .expect("audit JSON");
    audit["mastered_sha256"] = serde_json::Value::String(mastered_sha256);
    let audit_bytes = serde_json::to_vec(&audit).expect("audit encode");
    fs::write(&mastering.audit_json_path, &audit_bytes).expect("audit replace");
    mastering.audit_sha256 = sha256(&audit_bytes);
}

fn fixture(
    loop_expected: bool,
    sample_rate_hz: u32,
    sample_width_bits: u16,
    channels: u16,
    clipping: bool,
) -> Fixture {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("timbre-sfx-qa-{}-{unique}", std::process::id()));
    fs::create_dir_all(&root).expect("fixture root");
    let job_id = "review-job-01";
    let frames = sample_rate_hz;
    let raw_samples = samples(
        frames,
        sample_rate_hz,
        channels,
        loop_expected,
        0.65,
        clipping,
    );
    let mastered_samples = samples(
        frames,
        sample_rate_hz,
        channels,
        loop_expected,
        0.45,
        clipping,
    );
    let raw_bytes = pcm24_wav(sample_rate_hz, sample_width_bits, channels, &raw_samples);
    let mastered_bytes = pcm24_wav(
        sample_rate_hz,
        sample_width_bits,
        channels,
        &mastered_samples,
    );
    let raw_path = root.join(format!("{job_id}.raw.wav"));
    let mastered_path = root.join(format!("{job_id}.wav"));
    let audit_path = root.join(format!("{job_id}.mastering.json"));
    fs::write(&raw_path, &raw_bytes).expect("raw WAV");
    fs::write(&mastered_path, &mastered_bytes).expect("mastered WAV");
    let raw_sha256 = sha256(&raw_bytes);
    let mastered_sha256 = sha256(&mastered_bytes);
    let metrics = SfxMasteringMetrics {
        peak_dbfs: -6.0,
        rms_dbfs: -18.0,
        clip_sample_count: 0,
        sub_bass_ratio: 0.1,
        body_ratio: 0.4,
        presence_ratio: 0.2,
        harsh_band_ratio: 0.01,
        harsh_center_hz: 3_000.0,
        dominant_frequency_hz: 440.0,
    };
    let audit = serde_json::json!({
        "schema_version": "1.0.0",
        "policy_version": "timbre-sfx-mastering-v1",
        "profile": "general_transparent",
        "profile_fingerprint": "b".repeat(64),
        "engine": "fixture",
        "runtime_revision": "fixture-runtime",
        "model_revision": "fixture-model",
        "request_fingerprint": "c".repeat(64),
        "raw_file_name": raw_path.file_name().and_then(|value| value.to_str()).unwrap(),
        "raw_sha256": raw_sha256,
        "raw_audio": {},
        "mastered_file_name": mastered_path.file_name().and_then(|value| value.to_str()).unwrap(),
        "mastered_sha256": mastered_sha256,
        "mastered_audio": {},
        "raw_metrics": {},
        "final_metrics": {},
        "actions": [{"type":"dc_remove_and_highpass"}],
        "passed": true,
        "failure_reasons": []
    });
    let audit_bytes = serde_json::to_vec(&audit).expect("audit JSON");
    fs::write(&audit_path, &audit_bytes).expect("audit file");
    let report = SfxMasteringReport {
        policy_version: "timbre-sfx-mastering-v1".to_owned(),
        profile: SfxMasteringProfile::GeneralTransparent,
        profile_fingerprint: "b".repeat(64),
        raw_wav_path: raw_path,
        raw_sha256: sha256(&raw_bytes),
        mastered_sha256: sha256(&mastered_bytes),
        audit_json_path: audit_path,
        audit_sha256: sha256(&audit_bytes),
        raw_metrics: metrics.clone(),
        final_metrics: metrics,
        action_count: 1,
        passed: true,
    };
    let result = JobResult {
        wav_path: mastered_path,
        delivered_artifact: None,
        sample_rate_hz,
        channels,
        sample_width_bits,
        frames: u64::from(frames),
        bytes: u64::try_from(mastered_bytes.len()).expect("WAV size"),
        sha256: sha256(&mastered_bytes),
        engine: "fixture".to_owned(),
        elapsed_seconds: 0.01,
        generation_seconds: 0.01,
        gpu_peak_allocated_bytes: 0,
        gpu_peak_reserved_bytes: 0,
        gpu_name: "none".to_owned(),
        runtime_revision: "fixture-runtime".to_owned(),
        model_revision: "fixture-model".to_owned(),
        mastering: Some(report),
    };
    Fixture {
        root,
        input: SfxTechnicalQaInputV1 {
            candidate_fingerprint_sha256: "a".repeat(64),
            target_duration_ms: 1_000,
            loop_expected,
            job_id: job_id.to_owned(),
            result,
            existing_mastered_sha256: Vec::new(),
            existing_perceptual_fingerprint_sha256: Vec::new(),
        },
    }
}

fn samples(
    frames: u32,
    sample_rate_hz: u32,
    channels: u16,
    loop_expected: bool,
    amplitude: f64,
    clipping: bool,
) -> Vec<i32> {
    let mut output = Vec::with_capacity(usize::try_from(frames).unwrap() * usize::from(channels));
    for frame in 0..frames {
        let time = f64::from(frame) / f64::from(sample_rate_hz);
        let envelope = if loop_expected {
            1.0
        } else if frame < frames / 2 {
            1.0 - f64::from(frame) / f64::from(frames / 2) * 0.8
        } else {
            0.0
        };
        let frequency_hz = if loop_expected { 400.0 } else { 440.0 };
        let value = if clipping && frame < frames / 100 {
            1.0
        } else {
            (time * frequency_hz * std::f64::consts::TAU).sin() * amplitude * envelope
        };
        let quantized = (value.clamp(-1.0, 0.999_999) * 8_388_607.0).round() as i32;
        for _ in 0..channels {
            output.push(quantized);
        }
    }
    output
}

fn pcm24_wav(
    sample_rate_hz: u32,
    sample_width_bits: u16,
    channels: u16,
    samples: &[i32],
) -> Vec<u8> {
    let bytes_per_sample = usize::from(sample_width_bits / 8);
    let mut data = Vec::with_capacity(samples.len() * bytes_per_sample);
    for value in samples {
        let bytes = value.to_le_bytes();
        data.extend_from_slice(&bytes[..bytes_per_sample.min(4)]);
    }
    let data_len = u32::try_from(data.len()).expect("fixture data length");
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate_hz.to_le_bytes());
    let block_align = channels * (sample_width_bits / 8);
    wav.extend_from_slice(&(sample_rate_hz * u32::from(block_align)).to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&sample_width_bits.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut output, "{byte:02x}").expect("hex");
    }
    output
}

#[allow(dead_code)]
fn _assert_managed(root: &Path, path: &Path) {
    assert!(path.starts_with(root));
}
