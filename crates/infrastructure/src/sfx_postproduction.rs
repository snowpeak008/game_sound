use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use timbre_application::{
    SfxCompositionRenderInputV1, SfxCompositionRendererPort, SfxManagedArtifactRefV1,
    SfxMasteredArtifactRefV1, SfxMasteringMetricsFixedV1, SfxMasteringProcessorPort,
    SfxMasteringProfile, SfxMasteringVariantInputV1, SfxMasteringVariantSourceV1,
    SfxPostproductionProcessorFailure, SfxRenderedArtifactV1, SfxReviewArtifactClosureV1,
    SfxReviewArtifactReadFailure, SfxReviewArtifactReaderPort,
};

use crate::model_runtime::ModelRuntimeResolver;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const MAX_WAV_BYTES: usize = 128 * 1024 * 1024;
const MAX_TOTAL_INPUT_BYTES: usize = 256 * 1024 * 1024;
const MAX_OUTPUT_FRAMES: usize = 5_760_000;
const PCM24_SCALE: f64 = 8_388_608.0;
const SAFETY_PEAK: f64 = 0.95;
const MAX_AUDIT_BYTES: usize = 256 * 1024;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct SfxPostproductionArtifactReader {
    managed_root: PathBuf,
}

impl SfxPostproductionArtifactReader {
    /// Creates a reader for immutable artifacts anywhere below one canonical managed root.
    ///
    /// # Errors
    ///
    /// Returns a configuration failure when the root is relative, missing, or not a directory.
    pub fn new(
        managed_root: impl Into<PathBuf>,
    ) -> Result<Self, SfxPostproductionProcessorFailure> {
        Ok(Self {
            managed_root: canonical_directory(managed_root.into(), "managed artifact root")?,
        })
    }
}

impl SfxReviewArtifactReaderPort for SfxPostproductionArtifactReader {
    fn read_verified(
        &self,
        artifact: &SfxManagedArtifactRefV1,
        maximum_bytes: u64,
    ) -> Result<Vec<u8>, SfxReviewArtifactReadFailure> {
        if maximum_bytes == 0 || maximum_bytes > 64 * 1024 * 1024 {
            return Err(artifact_read_failure(
                "SFX_POSTPRODUCTION_ARTIFACT_SIZE_INVALID",
                "artifact read budget is invalid",
            ));
        }
        if artifact.relative_path.is_empty()
            || artifact.relative_path.len() > 240
            || artifact.relative_path.contains('\\')
            || artifact.relative_path.starts_with('/')
            || artifact
                .relative_path
                .split('/')
                .any(|segment| segment.is_empty() || segment == "." || segment == "..")
            || !artifact.relative_path.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/')
            })
        {
            return Err(artifact_read_failure(
                "SFX_POSTPRODUCTION_ARTIFACT_PATH_INVALID",
                "artifact path is not a safe managed relative path",
            ));
        }
        let lexical = self.managed_root.join(&artifact.relative_path);
        let metadata = fs::symlink_metadata(&lexical).map_err(|error| {
            artifact_read_failure("SFX_POSTPRODUCTION_ARTIFACT_IO", error.to_string())
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(artifact_read_failure(
                "SFX_POSTPRODUCTION_ARTIFACT_PATH_INVALID",
                "artifact must be a regular non-symlink file",
            ));
        }
        let canonical = fs::canonicalize(&lexical).map_err(|error| {
            artifact_read_failure("SFX_POSTPRODUCTION_ARTIFACT_IO", error.to_string())
        })?;
        if !canonical.starts_with(&self.managed_root) || canonical != lexical {
            return Err(artifact_read_failure(
                "SFX_POSTPRODUCTION_ARTIFACT_PATH_INVALID",
                "artifact escaped or aliased its exact managed identity",
            ));
        }
        if metadata.len() > maximum_bytes {
            return Err(artifact_read_failure(
                "SFX_POSTPRODUCTION_ARTIFACT_TOO_LARGE",
                "artifact exceeds the bounded IPC playback budget",
            ));
        }
        let bytes = fs::read(canonical).map_err(|error| {
            artifact_read_failure("SFX_POSTPRODUCTION_ARTIFACT_IO", error.to_string())
        })?;
        if sha256_bytes(&bytes) != artifact.sha256 {
            return Err(artifact_read_failure(
                "SFX_POSTPRODUCTION_ARTIFACT_HASH_MISMATCH",
                "artifact bytes changed after the mastering variant was persisted",
            ));
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone)]
pub struct OfflineSfxCompositionRenderer {
    managed_root: PathBuf,
    output_root: PathBuf,
}

impl OfflineSfxCompositionRenderer {
    /// Creates a renderer whose output directory is contained by the managed artifact root.
    ///
    /// # Errors
    ///
    /// Returns an error when roots are relative, missing, non-directories, or the output escapes
    /// the managed root through a symlink/reparse point.
    pub fn new(
        managed_root: impl Into<PathBuf>,
        output_root: impl Into<PathBuf>,
    ) -> Result<Self, SfxPostproductionProcessorFailure> {
        let managed_root = canonical_directory(managed_root.into(), "managed root")?;
        let output_root_input = output_root.into();
        if !output_root_input.is_absolute() {
            return Err(failure(
                "SFX_COMPOSITION_ROOT_INVALID",
                "composition output root must be absolute",
            ));
        }
        fs::create_dir_all(&output_root_input).map_err(|error| {
            failure(
                "SFX_COMPOSITION_IO",
                format!("create composition output root: {error}"),
            )
        })?;
        let output_root = canonical_directory(output_root_input, "output root")?;
        if !output_root.starts_with(&managed_root) {
            return Err(failure(
                "SFX_COMPOSITION_ROOT_INVALID",
                "composition output root must remain inside the managed artifact root",
            ));
        }
        Ok(Self {
            managed_root,
            output_root,
        })
    }
}

impl SfxCompositionRendererPort for OfflineSfxCompositionRenderer {
    fn render_composition(
        &self,
        input: &SfxCompositionRenderInputV1,
    ) -> Result<SfxRenderedArtifactV1, SfxPostproductionProcessorFailure> {
        if input.layers.is_empty() || input.layers.len() > 16 || input.revision == 0 {
            return Err(failure(
                "SFX_COMPOSITION_INPUT_INVALID",
                "composition must contain 1..=16 layers and a positive revision",
            ));
        }
        if !is_safe_id(&input.composition_id) || !is_sha256(&input.lineage_sha256) {
            return Err(failure(
                "SFX_COMPOSITION_INPUT_INVALID",
                "composition identity or lineage SHA-256 is invalid",
            ));
        }
        let mut decoded = Vec::with_capacity(input.layers.len());
        let mut total_bytes = 0usize;
        let mut target_channels = 1usize;
        let mut output_frames = 0usize;
        for layer in &input.layers {
            let path =
                resolve_managed_file(&self.managed_root, &layer.source_artifact.relative_path)?;
            let bytes = fs::read(&path).map_err(|error| {
                failure(
                    "SFX_COMPOSITION_IO",
                    format!("read layer {}: {error}", layer.layer_id),
                )
            })?;
            if bytes.len() > MAX_WAV_BYTES {
                return Err(failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "composition layer exceeds the bounded WAV size",
                ));
            }
            if sha256_bytes(&bytes) != layer.source_artifact.sha256
                || layer.source.artifact_sha256 != layer.source_artifact.sha256
            {
                return Err(failure(
                    "SFX_COMPOSITION_SOURCE_TAMPER",
                    "layer bytes do not match the immutable reviewed artifact binding",
                ));
            }
            total_bytes = total_bytes.checked_add(bytes.len()).ok_or_else(|| {
                failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "composition input byte budget overflowed",
                )
            })?;
            if total_bytes > MAX_TOTAL_INPUT_BYTES {
                return Err(failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "composition exceeds the total input byte budget",
                ));
            }
            let wav = decode_pcm24_wav(&bytes)?;
            let trim_start = usize::try_from(layer.trim_start_frames).map_err(|_| {
                failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "trim start exceeds platform bounds",
                )
            })?;
            let trim_end = usize::try_from(layer.trim_end_frames).map_err(|_| {
                failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "trim end exceeds platform bounds",
                )
            })?;
            if trim_start
                .checked_add(trim_end)
                .is_none_or(|trimmed| trimmed >= wav.frames)
            {
                return Err(failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "layer trim removes the complete source artifact",
                ));
            }
            let retained_frames = wav.frames - trim_start - trim_end;
            let offset = usize::try_from(layer.offset_frames).map_err(|_| {
                failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "layer offset exceeds platform bounds",
                )
            })?;
            let end = offset.checked_add(retained_frames).ok_or_else(|| {
                failure("SFX_COMPOSITION_INPUT_INVALID", "layer timeline overflowed")
            })?;
            if end > MAX_OUTPUT_FRAMES {
                return Err(failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "composition output exceeds the bounded 120 second duration",
                ));
            }
            target_channels = target_channels.max(wav.channels);
            output_frames = output_frames.max(end);
            decoded.push((layer, wav, trim_start, retained_frames, offset));
        }
        let sample_count = output_frames.checked_mul(target_channels).ok_or_else(|| {
            failure(
                "SFX_COMPOSITION_INPUT_INVALID",
                "output sample budget overflowed",
            )
        })?;
        let mut mixed = vec![0.0_f64; sample_count];
        for (layer, wav, trim_start, retained_frames, offset) in decoded {
            let gain = 10.0_f64.powf(f64::from(layer.gain_db_milli) / 20_000.0);
            if !gain.is_finite() || gain <= 0.0 || gain > 4.0 {
                return Err(failure(
                    "SFX_COMPOSITION_INPUT_INVALID",
                    "layer gain is outside the finite attenuation/boost contract",
                ));
            }
            for frame in 0..retained_frames {
                let source_frame = trim_start + frame;
                for channel in 0..target_channels {
                    let source_channel = if wav.channels == 1 { 0 } else { channel };
                    let source_index = source_frame * wav.channels + source_channel;
                    let target_index = (offset + frame) * target_channels + channel;
                    mixed[target_index] += wav.samples[source_index] * gain;
                }
            }
        }
        let peak = mixed
            .iter()
            .fold(0.0_f64, |current, value| current.max(value.abs()));
        if !peak.is_finite() {
            return Err(failure(
                "SFX_COMPOSITION_OUTPUT_INVALID",
                "composition mix contains a non-finite sample",
            ));
        }
        let attenuation = if peak > SAFETY_PEAK {
            SAFETY_PEAK / peak
        } else {
            1.0
        };
        let wav_bytes = encode_pcm24_wav(&mixed, target_channels, attenuation)?;
        let file_name = format!(
            "{}.r{}.{}.wav",
            input.composition_id,
            input.revision,
            &input.lineage_sha256[..16]
        );
        let output_path = self.output_root.join(&file_name);
        publish_immutable(&output_path, &wav_bytes)?;
        let relative_path = output_path
            .strip_prefix(&self.managed_root)
            .map_err(|_| {
                failure(
                    "SFX_COMPOSITION_ROOT_INVALID",
                    "output escaped managed root",
                )
            })?
            .to_string_lossy()
            .replace('\\', "/");
        Ok(SfxRenderedArtifactV1 {
            relative_path,
            sha256: sha256_bytes(&wav_bytes),
            bytes: u64::try_from(wav_bytes.len()).unwrap_or(u64::MAX),
            frames: u64::try_from(output_frames).unwrap_or(u64::MAX),
            sample_rate_hz: 48_000,
            channels: u16::try_from(target_channels).unwrap_or(u16::MAX),
            sample_width_bits: 24,
        })
    }
}

#[derive(Debug, Clone)]
pub struct OfflineSfxMasteringProcessor {
    python_executable: PathBuf,
    script_path: PathBuf,
    managed_root: PathBuf,
    output_root: PathBuf,
    timeout: Duration,
}

impl OfflineSfxMasteringProcessor {
    /// Creates a CPU/offline mastering adapter. Construction never imports torch or loads a model.
    pub fn new(
        python_executable: impl Into<PathBuf>,
        script_path: impl Into<PathBuf>,
        managed_root: impl Into<PathBuf>,
        output_root: impl Into<PathBuf>,
        timeout: Duration,
    ) -> Result<Self, SfxPostproductionProcessorFailure> {
        let python_executable = canonical_file(python_executable.into(), "Python executable")?;
        let script_path = canonical_file(script_path.into(), "offline mastering script")?;
        let managed_root = canonical_directory(managed_root.into(), "managed root")?;
        let output_root_input = output_root.into();
        if timeout < Duration::from_secs(1) || timeout > Duration::from_secs(600) {
            return Err(failure(
                "SFX_POSTPROCESS_CONFIG_INVALID",
                "offline mastering timeout must be between 1 and 600 seconds",
            ));
        }
        fs::create_dir_all(&output_root_input).map_err(|error| {
            failure(
                "SFX_POSTPROCESS_IO",
                format!("create mastering output root: {error}"),
            )
        })?;
        let output_root = canonical_directory(output_root_input, "mastering output root")?;
        if !output_root.starts_with(&managed_root) {
            return Err(failure(
                "SFX_POSTPROCESS_CONFIG_INVALID",
                "mastering output root must remain inside the managed artifact root",
            ));
        }
        Ok(Self {
            python_executable,
            script_path,
            managed_root,
            output_root,
            timeout,
        })
    }
}

impl SfxMasteringProcessorPort for OfflineSfxMasteringProcessor {
    fn master_variant(
        &self,
        input: &SfxMasteringVariantInputV1,
    ) -> Result<SfxReviewArtifactClosureV1, SfxPostproductionProcessorFailure> {
        if !is_safe_id(&input.operation_id) {
            return Err(failure(
                "SFX_POSTPROCESS_INPUT_INVALID",
                "mastering operation id is invalid",
            ));
        }
        let source_ref = match &input.source {
            SfxMasteringVariantSourceV1::Reviewed { artifact, .. } => artifact.clone(),
            SfxMasteringVariantSourceV1::Composition { artifact, .. } => SfxManagedArtifactRefV1 {
                relative_path: artifact.relative_path.clone(),
                sha256: artifact.sha256.clone(),
            },
        };
        let source_path = resolve_managed_file(&self.managed_root, &source_ref.relative_path)?;
        let source_bytes = fs::read(&source_path).map_err(|error| {
            failure(
                "SFX_POSTPROCESS_IO",
                format!("read mastering source: {error}"),
            )
        })?;
        if source_bytes.len() > MAX_WAV_BYTES || sha256_bytes(&source_bytes) != source_ref.sha256 {
            return Err(failure(
                "SFX_POSTPROCESS_SOURCE_TAMPER",
                "mastering source bytes do not match the immutable source hash",
            ));
        }
        decode_pcm24_wav(&source_bytes)?;
        let output_name = format!(
            "{}.{}.{}.wav",
            input.operation_id,
            input.profile.as_str(),
            &source_ref.sha256[..16]
        );
        let output_path = self.output_root.join(output_name);
        let raw_path = output_path.with_file_name(format!(
            "{}.raw.wav",
            output_path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("invalid")
        ));
        let audit_path = output_path.with_file_name(format!(
            "{}.mastering.json",
            output_path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("invalid")
        ));
        if output_path.exists() || raw_path.exists() || audit_path.exists() {
            return load_and_validate_mastering_output(
                &self.managed_root,
                &input.operation_id,
                &source_ref.sha256,
                input.profile,
                &output_path,
                &raw_path,
                &audit_path,
                None,
            );
        }
        let job = OfflineMasteringJob {
            schema_version: "1.0.0",
            operation_id: &input.operation_id,
            source_path: &source_path,
            output_path: &output_path,
            profile: input.profile,
        };
        let job_bytes = serde_json::to_vec(&job).map_err(|error| {
            failure(
                "SFX_POSTPROCESS_INPUT_INVALID",
                format!("encode mastering job: {error}"),
            )
        })?;
        let mut command = Command::new(&self.python_executable);
        command
            .arg(&self.script_path)
            .arg("--job")
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let mut child = command.spawn().map_err(|error| {
            failure(
                "SFX_POSTPROCESS_SPAWN_FAILED",
                format!("spawn offline mastering process: {error}"),
            )
        })?;
        child
            .stdin
            .take()
            .ok_or_else(|| failure("SFX_POSTPROCESS_IO", "mastering stdin is unavailable"))?
            .write_all(&job_bytes)
            .map_err(|error| {
                failure(
                    "SFX_POSTPROCESS_IO",
                    format!("write mastering job: {error}"),
                )
            })?;
        let started = Instant::now();
        loop {
            match child.try_wait().map_err(|error| {
                failure(
                    "SFX_POSTPROCESS_IO",
                    format!("poll mastering process: {error}"),
                )
            })? {
                Some(_) => break,
                None if started.elapsed() >= self.timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(failure(
                        "SFX_POSTPROCESS_TIMEOUT",
                        "offline mastering exceeded its bounded timeout",
                    ));
                }
                None => thread::sleep(Duration::from_millis(20)),
            }
        }
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        child
            .stdout
            .take()
            .ok_or_else(|| failure("SFX_POSTPROCESS_IO", "mastering stdout is unavailable"))?
            .take(512 * 1024)
            .read_to_end(&mut stdout)
            .map_err(|error| failure("SFX_POSTPROCESS_IO", format!("read stdout: {error}")))?;
        child
            .stderr
            .take()
            .ok_or_else(|| failure("SFX_POSTPROCESS_IO", "mastering stderr is unavailable"))?
            .take(512 * 1024)
            .read_to_end(&mut stderr)
            .map_err(|error| failure("SFX_POSTPROCESS_IO", format!("read stderr: {error}")))?;
        let status = child.wait().map_err(|error| {
            failure(
                "SFX_POSTPROCESS_IO",
                format!("reap mastering process: {error}"),
            )
        })?;
        if !status.success() {
            return Err(failure(
                "SFX_POSTPROCESS_FAILED",
                format!(
                    "offline mastering exited with {}: {}",
                    status
                        .code()
                        .map_or_else(|| "signal".to_owned(), |code| code.to_string()),
                    String::from_utf8_lossy(&stderr).trim()
                ),
            ));
        }
        let result: OfflineMasteringResult = serde_json::from_slice(&stdout).map_err(|error| {
            failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                format!("decode mastering result: {error}"),
            )
        })?;
        load_and_validate_mastering_output(
            &self.managed_root,
            &input.operation_id,
            &source_ref.sha256,
            input.profile,
            &output_path,
            &raw_path,
            &audit_path,
            Some(&result),
        )
    }
}

#[derive(Clone)]
pub struct ResolvingSfxMasteringProcessor {
    runtime_resolver: std::sync::Arc<dyn ModelRuntimeResolver>,
    script_path: PathBuf,
    managed_root: PathBuf,
    output_root: PathBuf,
    timeout: Duration,
}

impl std::fmt::Debug for ResolvingSfxMasteringProcessor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ResolvingSfxMasteringProcessor")
            .field("script_path", &self.script_path)
            .field("managed_root", &self.managed_root)
            .field("output_root", &self.output_root)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl ResolvingSfxMasteringProcessor {
    pub fn new(
        runtime_resolver: std::sync::Arc<dyn ModelRuntimeResolver>,
        script_path: impl Into<PathBuf>,
        managed_root: impl Into<PathBuf>,
        output_root: impl Into<PathBuf>,
        timeout: Duration,
    ) -> Result<Self, SfxPostproductionProcessorFailure> {
        let script_path = canonical_file(script_path.into(), "offline mastering script")?;
        let managed_root = canonical_directory(managed_root.into(), "managed root")?;
        let output_root_input = output_root.into();
        fs::create_dir_all(&output_root_input).map_err(|error| {
            failure(
                "SFX_POSTPROCESS_IO",
                format!("create mastering output root: {error}"),
            )
        })?;
        let output_root = canonical_directory(output_root_input, "mastering output root")?;
        if !output_root.starts_with(&managed_root)
            || timeout < Duration::from_secs(1)
            || timeout > Duration::from_secs(600)
        {
            return Err(failure(
                "SFX_POSTPROCESS_CONFIG_INVALID",
                "resolving mastering processor roots or timeout are invalid",
            ));
        }
        Ok(Self {
            runtime_resolver,
            script_path,
            managed_root,
            output_root,
            timeout,
        })
    }
}

impl SfxMasteringProcessorPort for ResolvingSfxMasteringProcessor {
    fn master_variant(
        &self,
        input: &SfxMasteringVariantInputV1,
    ) -> Result<SfxReviewArtifactClosureV1, SfxPostproductionProcessorFailure> {
        let resolution = self
            .runtime_resolver
            .resolve_sound_effects()
            .map_err(|error| {
                failure(
                    "SFX_POSTPROCESS_RUNTIME_UNAVAILABLE",
                    format!("{}: {error}", error.stable_code()),
                )
            })?;
        OfflineSfxMasteringProcessor::new(
            resolution.python_executable,
            &self.script_path,
            &self.managed_root,
            &self.output_root,
            self.timeout,
        )?
        .master_variant(input)
    }
}

#[derive(Serialize)]
struct OfflineMasteringJob<'a> {
    schema_version: &'static str,
    operation_id: &'a str,
    source_path: &'a Path,
    output_path: &'a Path,
    profile: SfxMasteringProfile,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OfflineMasteringResult {
    schema_version: String,
    raw_path: PathBuf,
    raw_sha256: String,
    mastered_path: PathBuf,
    mastered_sha256: String,
    mastered_bytes: u64,
    mastered_frames: u64,
    sample_rate_hz: u32,
    channels: u16,
    sample_width_bits: u16,
    audit_path: PathBuf,
    audit_sha256: String,
    policy_version: String,
    profile: SfxMasteringProfile,
    profile_fingerprint_sha256: String,
    raw_metrics: SfxMasteringMetricsFixedV1,
    final_metrics: SfxMasteringMetricsFixedV1,
    action_count: u32,
    passed: bool,
}

fn load_and_validate_mastering_output(
    managed_root: &Path,
    operation_id: &str,
    source_sha256: &str,
    profile: SfxMasteringProfile,
    output_path: &Path,
    raw_path: &Path,
    audit_path: &Path,
    reported: Option<&OfflineMasteringResult>,
) -> Result<SfxReviewArtifactClosureV1, SfxPostproductionProcessorFailure> {
    let canonical_output = canonical_exact_file(output_path, "mastered output")?;
    let canonical_raw = canonical_exact_file(raw_path, "raw sidecar")?;
    let canonical_audit = canonical_exact_file(audit_path, "mastering audit")?;
    for path in [&canonical_output, &canonical_raw, &canonical_audit] {
        if !path.starts_with(managed_root) {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "mastering output escaped the managed root",
            ));
        }
    }
    let raw_bytes = fs::read(&canonical_raw)
        .map_err(|error| failure("SFX_POSTPROCESS_IO", format!("read raw sidecar: {error}")))?;
    let mastered_bytes = fs::read(&canonical_output).map_err(|error| {
        failure(
            "SFX_POSTPROCESS_IO",
            format!("read mastered output: {error}"),
        )
    })?;
    let audit_bytes = fs::read(&canonical_audit).map_err(|error| {
        failure(
            "SFX_POSTPROCESS_IO",
            format!("read mastering audit: {error}"),
        )
    })?;
    if audit_bytes.is_empty() || audit_bytes.len() > MAX_AUDIT_BYTES {
        return Err(failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "mastering audit exceeds its bounded byte contract",
        ));
    }
    let raw_sha256 = sha256_bytes(&raw_bytes);
    let mastered_sha256 = sha256_bytes(&mastered_bytes);
    let audit_sha256 = sha256_bytes(&audit_bytes);
    if raw_sha256 != source_sha256 {
        return Err(failure(
            "SFX_POSTPROCESS_SOURCE_TAMPER",
            "raw sidecar is not byte-identical to the immutable source",
        ));
    }
    let decoded_raw = decode_pcm24_wav(&raw_bytes)?;
    let decoded_mastered = decode_pcm24_wav(&mastered_bytes)?;
    let audit: serde_json::Value = serde_json::from_slice(&audit_bytes).map_err(|error| {
        failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            format!("decode mastering audit: {error}"),
        )
    })?;
    let object = audit.as_object().ok_or_else(|| {
        failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "mastering audit root must be an object",
        )
    })?;
    let expected_keys = [
        "schema_version",
        "policy_version",
        "profile",
        "profile_fingerprint",
        "engine",
        "runtime_revision",
        "model_revision",
        "request_fingerprint",
        "raw_file_name",
        "raw_sha256",
        "raw_audio",
        "mastered_file_name",
        "mastered_sha256",
        "mastered_audio",
        "raw_metrics",
        "final_metrics",
        "actions",
        "passed",
        "failure_reasons",
    ];
    let raw_name = canonical_raw.file_name().and_then(|value| value.to_str());
    let mastered_name = canonical_output
        .file_name()
        .and_then(|value| value.to_str());
    let request_json = format!(
        "{{\"operation_id\":{},\"profile\":{},\"source_sha256\":{}}}",
        serde_json::to_string(operation_id).unwrap_or_default(),
        serde_json::to_string(profile.as_str()).unwrap_or_default(),
        serde_json::to_string(source_sha256).unwrap_or_default(),
    );
    let request_fingerprint = sha256_bytes(request_json.as_bytes());
    if object.len() != expected_keys.len()
        || expected_keys.iter().any(|key| !object.contains_key(*key))
        || audit["schema_version"] != "1.0.0"
        || audit["policy_version"] != "timbre-sfx-mastering-v1"
        || audit["profile"] != profile.as_str()
        || audit["engine"] != "timbre_offline_postprocess"
        || audit["runtime_revision"] != "timbre-sfx-offline-postprocess-v1"
        || audit["model_revision"] != "not_applicable"
        || audit["request_fingerprint"] != request_fingerprint
        || audit["raw_file_name"].as_str() != raw_name
        || audit["mastered_file_name"].as_str() != mastered_name
        || audit["raw_sha256"] != raw_sha256
        || audit["mastered_sha256"] != mastered_sha256
        || !audit_audio_matches(
            &audit["raw_audio"],
            &raw_sha256,
            raw_bytes.len(),
            &decoded_raw,
        )
        || !audit_audio_matches(
            &audit["mastered_audio"],
            &mastered_sha256,
            mastered_bytes.len(),
            &decoded_mastered,
        )
        || audit["passed"] != true
        || audit["failure_reasons"]
            .as_array()
            .is_none_or(|items| !items.is_empty())
    {
        return Err(failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "mastering audit identity or pass facts are invalid",
        ));
    }
    let actions = audit["actions"].as_array().ok_or_else(|| {
        failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "mastering actions must be an array",
        )
    })?;
    if actions.len() < 3
        || actions.len() > 64
        || actions.iter().any(|item| !valid_mastering_action(item))
    {
        return Err(failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "mastering actions are empty, oversized, or malformed",
        ));
    }
    let profile_fingerprint = audit["profile_fingerprint"]
        .as_str()
        .filter(|value| is_sha256(value))
        .ok_or_else(|| {
            failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "mastering profile fingerprint is invalid",
            )
        })?
        .to_owned();
    if profile_fingerprint != profile.fingerprint_sha256() {
        return Err(failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "mastering profile fingerprint does not match the frozen v1 profile registry",
        ));
    }
    let raw_metrics = fixed_metrics_from_audit(&audit["raw_metrics"])?;
    let final_metrics = fixed_metrics_from_audit(&audit["final_metrics"])?;
    if let Some(result) = reported {
        if result.schema_version != "1.0.0"
            || fs::canonicalize(&result.raw_path).ok().as_ref() != Some(&canonical_raw)
            || fs::canonicalize(&result.mastered_path).ok().as_ref() != Some(&canonical_output)
            || fs::canonicalize(&result.audit_path).ok().as_ref() != Some(&canonical_audit)
            || result.raw_sha256 != raw_sha256
            || result.mastered_sha256 != mastered_sha256
            || result.audit_sha256 != audit_sha256
            || result.profile != profile
            || result.policy_version != "timbre-sfx-mastering-v1"
            || result.profile_fingerprint_sha256 != profile_fingerprint
            || result.raw_metrics != raw_metrics
            || result.final_metrics != final_metrics
            || result.action_count != u32::try_from(actions.len()).unwrap_or(u32::MAX)
            || !result.passed
            || result.mastered_bytes != u64::try_from(mastered_bytes.len()).unwrap_or(u64::MAX)
            || result.mastered_frames != u64::try_from(decoded_mastered.frames).unwrap_or(u64::MAX)
            || result.sample_rate_hz != 48_000
            || usize::from(result.channels) != decoded_mastered.channels
            || result.sample_width_bits != 24
        {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "mastering process result contradicts the authoritative output files",
            ));
        }
    }
    let relative = |path: &Path| {
        path.strip_prefix(managed_root)
            .map(|value| value.to_string_lossy().replace('\\', "/"))
            .map_err(|_| {
                failure(
                    "SFX_POSTPROCESS_OUTPUT_INVALID",
                    "output escaped managed root",
                )
            })
    };
    Ok(SfxReviewArtifactClosureV1 {
        raw: SfxManagedArtifactRefV1 {
            relative_path: relative(&canonical_raw)?,
            sha256: raw_sha256,
        },
        mastered: SfxMasteredArtifactRefV1 {
            relative_path: relative(&canonical_output)?,
            sha256: mastered_sha256,
            bytes: u64::try_from(mastered_bytes.len()).unwrap_or(u64::MAX),
            frames: u64::try_from(decoded_mastered.frames).unwrap_or(u64::MAX),
            sample_rate_hz: 48_000,
            channels: u16::try_from(decoded_mastered.channels).unwrap_or(u16::MAX),
            sample_width_bits: 24,
        },
        audit: SfxManagedArtifactRefV1 {
            relative_path: relative(&canonical_audit)?,
            sha256: audit_sha256,
        },
        mastering_policy_version: "timbre-sfx-mastering-v1".to_owned(),
        mastering_profile: profile,
        mastering_profile_fingerprint_sha256: profile_fingerprint,
        raw_metrics,
        final_metrics,
        action_count: u32::try_from(actions.len()).unwrap_or(u32::MAX),
        passed: true,
    })
}

fn audit_audio_matches(
    value: &serde_json::Value,
    sha256: &str,
    bytes: usize,
    decoded: &DecodedPcm24,
) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let expected_keys = [
        "sample_rate_hz",
        "channels",
        "sample_width_bits",
        "frames",
        "bytes",
        "sha256",
    ];
    object.len() == expected_keys.len()
        && expected_keys.iter().all(|key| object.contains_key(*key))
        && value["sample_rate_hz"] == 48_000
        && value["channels"].as_u64() == u64::try_from(decoded.channels).ok()
        && value["sample_width_bits"] == 24
        && value["frames"].as_u64() == u64::try_from(decoded.frames).ok()
        && value["bytes"].as_u64() == u64::try_from(bytes).ok()
        && value["sha256"] == sha256
}

fn valid_mastering_action(value: &serde_json::Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let Some(kind) = object.get("type").and_then(serde_json::Value::as_str) else {
        return false;
    };
    let fields: &[&str] = match kind {
        "dc_remove_and_highpass" | "adaptive_sub_bass_control" | "lowpass" => &["cutoff_hz"],
        "adaptive_resonance_cut" | "adaptive_presence_cut" => &["center_hz", "gain_db", "q"],
        "cosine_squared_fade" => &[
            "fade_in_frames",
            "fade_out_frames",
            "fade_in_ms",
            "fade_out_ms",
        ],
        "attenuation_only_peak_cap" => &["target_dbfs", "linear_gain"],
        _ => return false,
    };
    if object.len() != fields.len() + 1 || fields.iter().any(|field| !object.contains_key(*field)) {
        return false;
    }
    object.iter().all(|(key, value)| match key.as_str() {
        "type" => value.as_str() == Some(kind),
        "cutoff_hz" | "center_hz" | "fade_in_ms" | "fade_out_ms" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && (0.0..=24_000.0).contains(&number)),
        "gain_db" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && (-12.0..=0.0).contains(&number)),
        "q" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && number > 0.0 && number <= 20.0),
        "target_dbfs" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && (-12.0..=-1.0).contains(&number)),
        "linear_gain" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && number > 0.0 && number <= 1.0),
        "fade_in_frames" | "fade_out_frames" => value.as_u64().is_some(),
        _ => false,
    })
}

fn fixed_metrics_from_audit(
    value: &serde_json::Value,
) -> Result<SfxMasteringMetricsFixedV1, SfxPostproductionProcessorFailure> {
    let object = value.as_object().ok_or_else(|| {
        failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "audit metrics must be an object",
        )
    })?;
    const EXPECTED_KEYS: [&str; 9] = [
        "peak_dbfs",
        "rms_dbfs",
        "clip_sample_count",
        "sub_bass_ratio",
        "body_ratio",
        "presence_ratio",
        "harsh_band_ratio",
        "harsh_center_hz",
        "dominant_frequency_hz",
    ];
    if object.len() != EXPECTED_KEYS.len()
        || EXPECTED_KEYS.iter().any(|key| !object.contains_key(*key))
        || object
            .get("clip_sample_count")
            .and_then(serde_json::Value::as_u64)
            != Some(0)
    {
        return Err(failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            "audit metrics key set or passed clip count is invalid",
        ));
    }
    let number = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .filter(|number| number.is_finite())
            .ok_or_else(|| {
                failure(
                    "SFX_POSTPROCESS_OUTPUT_INVALID",
                    format!("audit metric {key} is invalid"),
                )
            })
    };
    for key in ["peak_dbfs", "rms_dbfs"] {
        if !(-120.0..=12.0).contains(&number(key)?) {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "audit dB metric is outside the strict v1 domain",
            ));
        }
    }
    for key in [
        "sub_bass_ratio",
        "body_ratio",
        "presence_ratio",
        "harsh_band_ratio",
    ] {
        if !(0.0..=1.0).contains(&number(key)?) {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "audit ratio metric is outside the strict v1 domain",
            ));
        }
    }
    for key in ["harsh_center_hz", "dominant_frequency_hz"] {
        if !(0.0..=24_000.0).contains(&number(key)?) {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "audit frequency metric is outside the strict v1 domain",
            ));
        }
    }
    let scaled_i32 = |key: &str, scale: f64| -> Result<i32, SfxPostproductionProcessorFailure> {
        let scaled = (number(key)? * scale).round();
        if scaled < f64::from(i32::MIN) || scaled > f64::from(i32::MAX) {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "audit metric exceeds i32",
            ));
        }
        Ok(scaled as i32)
    };
    let scaled_u32 = |key: &str, scale: f64| -> Result<u32, SfxPostproductionProcessorFailure> {
        let scaled = (number(key)? * scale).round();
        if scaled < 0.0 || scaled > f64::from(u32::MAX) {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "audit metric exceeds u32",
            ));
        }
        Ok(scaled as u32)
    };
    let scaled_u64 = |key: &str, scale: f64| -> Result<u64, SfxPostproductionProcessorFailure> {
        let scaled = (number(key)? * scale).round();
        if scaled < 0.0 || scaled > u64::MAX as f64 {
            return Err(failure(
                "SFX_POSTPROCESS_OUTPUT_INVALID",
                "audit metric exceeds u64",
            ));
        }
        Ok(scaled as u64)
    };
    Ok(SfxMasteringMetricsFixedV1 {
        peak_dbfs_milli: scaled_i32("peak_dbfs", 1_000.0)?,
        rms_dbfs_milli: scaled_i32("rms_dbfs", 1_000.0)?,
        sub_bass_ratio_ppm: scaled_u32("sub_bass_ratio", 1_000_000.0)?,
        body_ratio_ppm: scaled_u32("body_ratio", 1_000_000.0)?,
        presence_ratio_ppm: scaled_u32("presence_ratio", 1_000_000.0)?,
        harsh_band_ratio_ppm: scaled_u32("harsh_band_ratio", 1_000_000.0)?,
        harsh_center_hz_milli: scaled_u64("harsh_center_hz", 1_000.0)?,
        dominant_frequency_hz_milli: scaled_u64("dominant_frequency_hz", 1_000.0)?,
    })
}

#[derive(Debug)]
struct DecodedPcm24 {
    channels: usize,
    frames: usize,
    samples: Vec<f64>,
}

fn decode_pcm24_wav(bytes: &[u8]) -> Result<DecodedPcm24, SfxPostproductionProcessorFailure> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "invalid RIFF/WAVE header",
        ));
    }
    let riff_size = read_u32(bytes, 4)? as usize;
    if riff_size.checked_add(8) != Some(bytes.len()) {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "RIFF size does not match the exact file length",
        ));
    }
    let mut cursor = 12usize;
    let mut format = None;
    let mut data = None;
    while cursor < bytes.len() {
        if cursor.checked_add(8).is_none_or(|end| end > bytes.len()) {
            return Err(failure(
                "SFX_COMPOSITION_WAV_INVALID",
                "truncated WAV chunk header",
            ));
        }
        let id = &bytes[cursor..cursor + 4];
        let size = read_u32(bytes, cursor + 4)? as usize;
        let start = cursor + 8;
        let end = start
            .checked_add(size)
            .ok_or_else(|| failure("SFX_COMPOSITION_WAV_INVALID", "WAV chunk length overflowed"))?;
        if end > bytes.len() {
            return Err(failure(
                "SFX_COMPOSITION_WAV_INVALID",
                "truncated WAV chunk payload",
            ));
        }
        if id == b"fmt " {
            if format.replace((start, size)).is_some() {
                return Err(failure(
                    "SFX_COMPOSITION_WAV_INVALID",
                    "duplicate fmt chunk",
                ));
            }
        } else if id == b"data" && data.replace((start, size)).is_some() {
            return Err(failure(
                "SFX_COMPOSITION_WAV_INVALID",
                "duplicate data chunk",
            ));
        }
        cursor = end;
        if size % 2 == 1 {
            if cursor >= bytes.len() || bytes[cursor] != 0 {
                return Err(failure(
                    "SFX_COMPOSITION_WAV_INVALID",
                    "odd WAV chunk requires one canonical zero pad byte",
                ));
            }
            cursor += 1;
        }
    }
    if cursor != bytes.len() {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "WAV chunks do not close exactly",
        ));
    }
    let (fmt_start, fmt_size) = format.ok_or_else(|| {
        failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "WAV is missing the fmt chunk",
        )
    })?;
    if fmt_size != 16 {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "PCM WAV fmt chunk must be exactly 16 bytes",
        ));
    }
    let audio_format = read_u16(bytes, fmt_start)?;
    let channels = usize::from(read_u16(bytes, fmt_start + 2)?);
    let sample_rate = read_u32(bytes, fmt_start + 4)?;
    let byte_rate = read_u32(bytes, fmt_start + 8)?;
    let block_align = usize::from(read_u16(bytes, fmt_start + 12)?);
    let bits = read_u16(bytes, fmt_start + 14)?;
    let expected_align = channels.checked_mul(3).unwrap_or(usize::MAX);
    let expected_rate =
        u32::try_from(48_000usize.saturating_mul(expected_align)).unwrap_or(u32::MAX);
    if audio_format != 1
        || ![1, 2].contains(&channels)
        || sample_rate != 48_000
        || bits != 24
        || block_align != expected_align
        || byte_rate != expected_rate
    {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "WAV must be canonical PCM24/48 kHz mono or stereo",
        ));
    }
    let (data_start, data_size) = data.ok_or_else(|| {
        failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "WAV is missing the data chunk",
        )
    })?;
    if data_size == 0 || data_size % block_align != 0 {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "WAV data is empty or not frame aligned",
        ));
    }
    let frames = data_size / block_align;
    if frames > MAX_OUTPUT_FRAMES {
        return Err(failure(
            "SFX_COMPOSITION_WAV_INVALID",
            "WAV exceeds the bounded duration",
        ));
    }
    let mut samples = Vec::with_capacity(frames * channels);
    for chunk in bytes[data_start..data_start + data_size].chunks_exact(3) {
        let raw = i32::from(chunk[0]) | (i32::from(chunk[1]) << 8) | (i32::from(chunk[2]) << 16);
        let signed = if raw & 0x0080_0000 != 0 {
            raw | !0x00ff_ffff
        } else {
            raw
        };
        samples.push(f64::from(signed) / PCM24_SCALE);
    }
    Ok(DecodedPcm24 {
        channels,
        frames,
        samples,
    })
}

fn encode_pcm24_wav(
    samples: &[f64],
    channels: usize,
    attenuation: f64,
) -> Result<Vec<u8>, SfxPostproductionProcessorFailure> {
    let data_size = samples.len().checked_mul(3).ok_or_else(|| {
        failure(
            "SFX_COMPOSITION_OUTPUT_INVALID",
            "output byte length overflowed",
        )
    })?;
    let pad_size = data_size % 2;
    let riff_size = 36usize
        .checked_add(data_size)
        .and_then(|value| value.checked_add(pad_size))
        .ok_or_else(|| {
            failure(
                "SFX_COMPOSITION_OUTPUT_INVALID",
                "RIFF byte length overflowed",
            )
        })?;
    let mut bytes = Vec::with_capacity(riff_size + 8);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(
        &u32::try_from(riff_size)
            .map_err(|_| failure("SFX_COMPOSITION_OUTPUT_INVALID", "RIFF exceeds u32 size"))?
            .to_le_bytes(),
    );
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&u16::try_from(channels).unwrap_or(u16::MAX).to_le_bytes());
    bytes.extend_from_slice(&48_000u32.to_le_bytes());
    let block_align = u16::try_from(channels * 3).unwrap_or(u16::MAX);
    bytes.extend_from_slice(&(48_000u32 * u32::from(block_align)).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(
        &u32::try_from(data_size)
            .map_err(|_| {
                failure(
                    "SFX_COMPOSITION_OUTPUT_INVALID",
                    "PCM data exceeds u32 size",
                )
            })?
            .to_le_bytes(),
    );
    for sample in samples {
        let scaled = (sample * attenuation).clamp(-1.0, 1.0 - 1.0 / PCM24_SCALE);
        let integer = (scaled * PCM24_SCALE).round() as i32;
        bytes.push((integer & 0xff) as u8);
        bytes.push(((integer >> 8) & 0xff) as u8);
        bytes.push(((integer >> 16) & 0xff) as u8);
    }
    if pad_size == 1 {
        bytes.push(0);
    }
    Ok(bytes)
}

fn publish_immutable(
    output_path: &Path,
    bytes: &[u8],
) -> Result<(), SfxPostproductionProcessorFailure> {
    if output_path.exists() {
        let existing = fs::read(output_path).map_err(|error| {
            failure(
                "SFX_COMPOSITION_IO",
                format!("read existing output: {error}"),
            )
        })?;
        if existing == bytes {
            return Ok(());
        }
        return Err(failure(
            "SFX_COMPOSITION_OUTPUT_CONFLICT",
            "immutable composition output path already contains different bytes",
        ));
    }
    let file_name = output_path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| failure("SFX_COMPOSITION_ROOT_INVALID", "output filename is invalid"))?;
    let staged_path = output_path.with_file_name(format!(".{file_name}.stage"));
    let mut staged = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged_path)
        .map_err(|error| {
            failure(
                "SFX_COMPOSITION_IO",
                format!("create staged output: {error}"),
            )
        })?;
    if let Err(error) = (|| -> std::io::Result<()> {
        staged.write_all(bytes)?;
        staged.sync_all()?;
        drop(staged);
        fs::rename(&staged_path, output_path)?;
        Ok(())
    })() {
        let _ = fs::remove_file(&staged_path);
        return Err(failure(
            "SFX_COMPOSITION_IO",
            format!("publish immutable composition: {error}"),
        ));
    }
    Ok(())
}

fn resolve_managed_file(
    root: &Path,
    relative_path: &str,
) -> Result<PathBuf, SfxPostproductionProcessorFailure> {
    if relative_path.is_empty()
        || relative_path.len() > 240
        || relative_path.contains('\\')
        || relative_path.starts_with('/')
        || relative_path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        || !relative_path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/'))
    {
        return Err(failure(
            "SFX_COMPOSITION_PATH_INVALID",
            "layer path is not a safe managed relative path",
        ));
    }
    let candidate = fs::canonicalize(root.join(relative_path)).map_err(|error| {
        failure(
            "SFX_COMPOSITION_IO",
            format!("resolve managed layer artifact: {error}"),
        )
    })?;
    if !candidate.starts_with(root) || !candidate.is_file() {
        return Err(failure(
            "SFX_COMPOSITION_PATH_INVALID",
            "layer artifact escapes the managed root or is not a file",
        ));
    }
    Ok(candidate)
}

fn canonical_directory(
    path: PathBuf,
    label: &str,
) -> Result<PathBuf, SfxPostproductionProcessorFailure> {
    if !path.is_absolute() {
        return Err(failure(
            "SFX_COMPOSITION_ROOT_INVALID",
            format!("{label} must be absolute"),
        ));
    }
    let canonical = fs::canonicalize(&path).map_err(|error| {
        failure(
            "SFX_COMPOSITION_ROOT_INVALID",
            format!("canonicalize {label}: {error}"),
        )
    })?;
    if !canonical.is_dir() {
        return Err(failure(
            "SFX_COMPOSITION_ROOT_INVALID",
            format!("{label} must be a directory"),
        ));
    }
    Ok(canonical)
}

fn canonical_file(
    path: PathBuf,
    label: &str,
) -> Result<PathBuf, SfxPostproductionProcessorFailure> {
    if !path.is_absolute() {
        return Err(failure(
            "SFX_POSTPROCESS_CONFIG_INVALID",
            format!("{label} must be absolute"),
        ));
    }
    canonical_exact_file(&path, label)
}

fn canonical_exact_file(
    path: &Path,
    label: &str,
) -> Result<PathBuf, SfxPostproductionProcessorFailure> {
    let canonical = fs::canonicalize(path).map_err(|error| {
        failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            format!("canonicalize {label}: {error}"),
        )
    })?;
    if !canonical.is_file() {
        return Err(failure(
            "SFX_POSTPROCESS_OUTPUT_INVALID",
            format!("{label} must be a file"),
        ));
    }
    Ok(canonical)
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, SfxPostproductionProcessorFailure> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| failure("SFX_COMPOSITION_WAV_INVALID", "truncated little-endian u16"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, SfxPostproductionProcessorFailure> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| failure("SFX_COMPOSITION_WAV_INVALID", "truncated little-endian u32"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_safe_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
}

fn failure(
    code: impl Into<String>,
    message: impl Into<String>,
) -> SfxPostproductionProcessorFailure {
    SfxPostproductionProcessorFailure {
        code: code.into(),
        message: message.into(),
    }
}

fn artifact_read_failure(
    code: impl Into<String>,
    message: impl Into<String>,
) -> SfxReviewArtifactReadFailure {
    SfxReviewArtifactReadFailure {
        code: code.into(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };

    use timbre_application::{
        SfxLayerRole, SfxManagedArtifactRefV1, SfxMasteringProfile, SfxMasteringVariantInputV1,
        SfxMasteringVariantSourceV1, SfxPostproductionSourceBindingV1,
        SfxResolvedCompositionLayerV1, SfxReviewedArtifactKind, SfxReviewedSourcePurpose,
    };

    use super::*;

    fn sha(character: char) -> String {
        character.to_string().repeat(64)
    }

    fn temp_root() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("timbre-sfx-composition-{nonce}"));
        fs::create_dir_all(root.join("postproduction")).expect("temp root");
        root
    }

    fn python() -> Option<PathBuf> {
        #[cfg(windows)]
        let lookup = Command::new("where.exe").arg("python.exe").output().ok()?;
        #[cfg(not(windows))]
        let lookup = Command::new("which").arg("python3").output().ok()?;
        if !lookup.status.success() {
            return None;
        }
        String::from_utf8_lossy(&lookup.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .find(|candidate| candidate.is_file())
    }

    fn source_binding(hash: &str) -> SfxPostproductionSourceBindingV1 {
        SfxPostproductionSourceBindingV1 {
            request_id: "request-01".to_owned(),
            request_fingerprint_sha256: sha('1'),
            intent_sha256: sha('2'),
            candidate_fingerprint_sha256: sha('3'),
            technical_assessment_sha256: sha('4'),
            human_review_sha256: sha('5'),
            purpose: SfxReviewedSourcePurpose::Layer,
            artifact_kind: SfxReviewedArtifactKind::Raw,
            artifact_sha256: hash.to_owned(),
        }
    }

    #[test]
    fn postproduction_audio_reader_accepts_exact_nested_artifact_and_rejects_escape_or_tamper() {
        let root = temp_root();
        let bytes = test_wav(&[0.1, -0.1, 0.05, -0.05], 1);
        let nested = root.join("postproduction").join("variant.wav");
        fs::write(&nested, &bytes).expect("nested artifact");
        let reader = SfxPostproductionArtifactReader::new(&root).expect("reader");
        let artifact = SfxManagedArtifactRefV1 {
            relative_path: "postproduction/variant.wav".to_owned(),
            sha256: sha256_bytes(&bytes),
        };
        assert_eq!(
            reader
                .read_verified(&artifact, 64 * 1024 * 1024)
                .expect("verified nested bytes"),
            bytes
        );
        let mut escaped = artifact.clone();
        escaped.relative_path = "../variant.wav".to_owned();
        assert!(reader.read_verified(&escaped, 64 * 1024 * 1024).is_err());
        for unsafe_path in [
            "postproduction//variant.wav",
            "postproduction/./variant.wav",
            "postproduction/../variant.wav",
            "postproduction/音效.wav",
        ] {
            let mut unsafe_artifact = artifact.clone();
            unsafe_artifact.relative_path = unsafe_path.to_owned();
            assert!(
                reader
                    .read_verified(&unsafe_artifact, 64 * 1024 * 1024)
                    .is_err(),
                "{unsafe_path}"
            );
        }
        let mut tampered = artifact;
        tampered.sha256 = sha('f');
        assert!(reader.read_verified(&tampered, 64 * 1024 * 1024).is_err());
        let _ = fs::remove_dir_all(root);
    }

    fn layer(
        path: &str,
        hash: &str,
        role: SfxLayerRole,
        offset: u64,
    ) -> SfxResolvedCompositionLayerV1 {
        SfxResolvedCompositionLayerV1 {
            layer_id: format!("layer-{}", role_name(role)),
            role,
            source: source_binding(hash),
            source_artifact: SfxManagedArtifactRefV1 {
                relative_path: path.to_owned(),
                sha256: hash.to_owned(),
            },
            gain_db_milli: 0,
            offset_frames: offset,
            trim_start_frames: 0,
            trim_end_frames: 0,
        }
    }

    fn role_name(role: SfxLayerRole) -> &'static str {
        match role {
            SfxLayerRole::Transient => "transient",
            SfxLayerRole::Body => "body",
            _ => "other",
        }
    }

    fn test_wav(samples: &[f64], channels: usize) -> Vec<u8> {
        encode_pcm24_wav(samples, channels, 1.0).expect("test WAV")
    }

    #[test]
    fn renderer_mixes_offsets_upmixes_mono_and_keeps_sources_immutable() {
        let root = temp_root();
        let first = test_wav(&[0.25, 0.25, 0.25, 0.25], 1);
        let second = test_wav(&[0.5, -0.5, 0.5, -0.5], 2);
        fs::write(root.join("first.wav"), &first).expect("first");
        fs::write(root.join("second.wav"), &second).expect("second");
        let renderer = OfflineSfxCompositionRenderer::new(&root, root.join("postproduction"))
            .expect("renderer");
        let input = SfxCompositionRenderInputV1 {
            composition_id: "composition-01".to_owned(),
            revision: 1,
            lineage_sha256: sha('2'),
            layers: vec![
                layer(
                    "first.wav",
                    &sha256_bytes(&first),
                    SfxLayerRole::Transient,
                    0,
                ),
                layer("second.wav", &sha256_bytes(&second), SfxLayerRole::Body, 1),
            ],
        };
        let output = renderer.render_composition(&input).expect("render");
        assert_eq!(output.channels, 2);
        assert_eq!(output.frames, 4);
        assert_eq!(fs::read(root.join("first.wav")).expect("source"), first);
        assert_eq!(fs::read(root.join("second.wav")).expect("source"), second);
        let replay = renderer
            .render_composition(&input)
            .expect("idempotent replay");
        assert_eq!(replay, output);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn decoder_rejects_riff_field_padding_and_duplicate_chunk_tampering() {
        let odd_canonical = test_wav(&[0.1, -0.1, 0.05], 1);
        assert_eq!(odd_canonical.last(), Some(&0));
        assert_eq!(
            decode_pcm24_wav(&odd_canonical)
                .expect("odd mono PCM24 roundtrip")
                .frames,
            3
        );
        let canonical = test_wav(&[0.1, -0.1], 1);
        let mut wrong_riff = canonical.clone();
        wrong_riff[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert!(decode_pcm24_wav(&wrong_riff).is_err());

        let mut wrong_rate = canonical.clone();
        wrong_rate[28..32].copy_from_slice(&1u32.to_le_bytes());
        assert!(decode_pcm24_wav(&wrong_rate).is_err());

        let mut duplicate = canonical.clone();
        let fmt = duplicate[12..36].to_vec();
        duplicate.splice(36..36, fmt);
        let size = u32::try_from(duplicate.len() - 8).expect("RIFF size");
        duplicate[4..8].copy_from_slice(&size.to_le_bytes());
        assert!(decode_pcm24_wav(&duplicate).is_err());

        let mut odd = Vec::new();
        odd.extend_from_slice(b"RIFF");
        odd.extend_from_slice(&0u32.to_le_bytes());
        odd.extend_from_slice(b"WAVEJUNK");
        odd.extend_from_slice(&1u32.to_le_bytes());
        odd.push(7);
        odd.push(9);
        odd.extend_from_slice(&canonical[12..]);
        let size = u32::try_from(odd.len() - 8).expect("RIFF size");
        odd[4..8].copy_from_slice(&size.to_le_bytes());
        assert!(decode_pcm24_wav(&odd).is_err(), "odd pad must be zero");
    }

    #[test]
    fn renderer_rejects_traversal_and_trim_that_removes_the_source() {
        let root = temp_root();
        let bytes = test_wav(&[0.1, 0.1], 1);
        fs::write(root.join("source.wav"), &bytes).expect("source");
        let renderer = OfflineSfxCompositionRenderer::new(&root, root.join("postproduction"))
            .expect("renderer");
        let mut invalid = layer("../escape.wav", &sha('a'), SfxLayerRole::Transient, 0);
        let input = SfxCompositionRenderInputV1 {
            composition_id: "composition-02".to_owned(),
            revision: 1,
            lineage_sha256: sha('2'),
            layers: vec![invalid.clone()],
        };
        assert!(renderer.render_composition(&input).is_err());
        invalid.source_artifact.relative_path = "source.wav".to_owned();
        invalid.source_artifact.sha256 = sha256_bytes(&bytes);
        invalid.source.artifact_sha256 = sha256_bytes(&bytes);
        invalid.trim_start_frames = 2;
        let input = SfxCompositionRenderInputV1 {
            layers: vec![invalid],
            ..input
        };
        assert!(renderer.render_composition(&input).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mastering_adapter_closes_source_output_audit_and_rejects_restart_tamper() {
        let Some(python) = python() else {
            eprintln!("skipping mastering adapter test: Python unavailable");
            return;
        };
        let root = temp_root();
        let source_bytes = test_wav(&[0.1, -0.1, 0.1, -0.1], 1);
        fs::write(root.join("source.wav"), &source_bytes).expect("source");
        let script = root.join("fake_postprocess.py");
        fs::write(&script, FAKE_POSTPROCESS).expect("fake script");
        let processor = OfflineSfxMasteringProcessor::new(
            python,
            &script,
            &root,
            root.join("postproduction"),
            Duration::from_secs(10),
        )
        .expect("processor");
        let source_sha256 = sha256_bytes(&source_bytes);
        let input = SfxMasteringVariantInputV1 {
            operation_id: "mastering-operation-01".to_owned(),
            source: SfxMasteringVariantSourceV1::Composition {
                composition_id: "composition-01".to_owned(),
                revision: 1,
                composition_sha256: sha('6'),
                lineage_sha256: sha('2'),
                artifact: SfxRenderedArtifactV1 {
                    relative_path: "source.wav".to_owned(),
                    sha256: source_sha256.clone(),
                    bytes: u64::try_from(source_bytes.len()).expect("bytes"),
                    frames: 4,
                    sample_rate_hz: 48_000,
                    channels: 1,
                    sample_width_bits: 24,
                },
            },
            profile: SfxMasteringProfile::ImpactHeavy,
        };
        let closure = processor.master_variant(&input).expect("mastering output");
        assert_eq!(closure.raw.sha256, source_sha256);
        assert_eq!(closure.mastering_profile, SfxMasteringProfile::ImpactHeavy);
        assert!(closure.passed);
        let replay = processor.master_variant(&input).expect("restart replay");
        assert_eq!(replay, closure);

        let audit = root.join(&closure.audit.relative_path);
        let valid_audit: serde_json::Value =
            serde_json::from_slice(&fs::read(&audit).expect("audit bytes")).expect("audit JSON");
        let mut missing_clip = valid_audit.clone();
        missing_clip["raw_metrics"]
            .as_object_mut()
            .expect("metrics")
            .remove("clip_sample_count");
        fs::write(
            &audit,
            serde_json::to_vec(&missing_clip).expect("missing clip JSON"),
        )
        .expect("tamper missing clip");
        assert!(processor.master_variant(&input).is_err());
        let mut out_of_domain = valid_audit.clone();
        out_of_domain["final_metrics"]["sub_bass_ratio"] = serde_json::json!(1.1);
        fs::write(
            &audit,
            serde_json::to_vec(&out_of_domain).expect("ratio JSON"),
        )
        .expect("tamper ratio");
        assert!(processor.master_variant(&input).is_err());
        let mut unknown_metric = valid_audit.clone();
        unknown_metric["raw_metrics"]["future_metric"] = serde_json::json!(0);
        fs::write(
            &audit,
            serde_json::to_vec(&unknown_metric).expect("unknown metric JSON"),
        )
        .expect("tamper metric key");
        assert!(processor.master_variant(&input).is_err());
        let mut wrong_action_shape = valid_audit;
        wrong_action_shape["actions"][1] = serde_json::json!({"type": "lowpass", "gain_db": 0.0});
        fs::write(
            &audit,
            serde_json::to_vec(&wrong_action_shape).expect("action JSON"),
        )
        .expect("tamper action shape");
        assert!(processor.master_variant(&input).is_err());
        let _ = fs::remove_dir_all(root);
    }

    const FAKE_POSTPROCESS: &str = r#"
import hashlib, json, os, pathlib, shutil, sys
j=json.loads(sys.stdin.buffer.read())
src=pathlib.Path(j['source_path']); out=pathlib.Path(j['output_path']); out.parent.mkdir(parents=True, exist_ok=True)
raw=out.with_name(out.stem+'.raw.wav'); audit=out.with_name(out.stem+'.mastering.json')
shutil.copyfile(src, raw); shutil.copyfile(src, out)
def sha(p): return hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()
profile=j['profile']; fingerprint='11d3295b97cad784bde6c5b5733098258437b0ef29afaf1d2e8cfd5edc8e34f9'
metrics={'peak_dbfs':-6.0,'rms_dbfs':-18.0,'clip_sample_count':0,'sub_bass_ratio':0.1,'body_ratio':0.2,'presence_ratio':0.3,'harsh_band_ratio':0.05,'harsh_center_hz':2000.0,'dominant_frequency_hz':440.0}
audio={'sample_rate_hz':48000,'channels':1,'sample_width_bits':24,'frames':4,'bytes':out.stat().st_size,'sha256':sha(out)}
request=hashlib.sha256(json.dumps({'operation_id':j['operation_id'],'source_sha256':sha(src),'profile':profile},sort_keys=True,separators=(',',':')).encode()).hexdigest()
a={'schema_version':'1.0.0','policy_version':'timbre-sfx-mastering-v1','profile':profile,'profile_fingerprint':fingerprint,'engine':'timbre_offline_postprocess','runtime_revision':'timbre-sfx-offline-postprocess-v1','model_revision':'not_applicable','request_fingerprint':request,'raw_file_name':raw.name,'raw_sha256':sha(raw),'raw_audio':dict(audio,sha256=sha(raw)),'mastered_file_name':out.name,'mastered_sha256':sha(out),'mastered_audio':audio,'raw_metrics':metrics,'final_metrics':metrics,'actions':[{'type':'dc_remove_and_highpass','cutoff_hz':20.0},{'type':'lowpass','cutoff_hz':20000.0},{'type':'cosine_squared_fade','fade_in_frames':0,'fade_out_frames':0,'fade_in_ms':0.0,'fade_out_ms':0.0}],'passed':True,'failure_reasons':[]}
audit.write_text(json.dumps(a,sort_keys=True)+'\n',encoding='utf-8')
fixed={'peakDbfsMilli':-6000,'rmsDbfsMilli':-18000,'subBassRatioPpm':100000,'bodyRatioPpm':200000,'presenceRatioPpm':300000,'harshBandRatioPpm':50000,'harshCenterHzMilli':2000000,'dominantFrequencyHzMilli':440000}
r={'schemaVersion':'1.0.0','rawPath':str(raw.resolve()),'rawSha256':sha(raw),'masteredPath':str(out.resolve()),'masteredSha256':sha(out),'masteredBytes':out.stat().st_size,'masteredFrames':4,'sampleRateHz':48000,'channels':1,'sampleWidthBits':24,'auditPath':str(audit.resolve()),'auditSha256':sha(audit),'policyVersion':'timbre-sfx-mastering-v1','profile':profile,'profileFingerprintSha256':fingerprint,'rawMetrics':fixed,'finalMetrics':fixed,'actionCount':3,'passed':True}
print(json.dumps(r,separators=(',',':')))
"#;
}
