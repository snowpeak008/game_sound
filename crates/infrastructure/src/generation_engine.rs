//! Application generation-port adapter backed by the supervised Python workers.

use std::{
    fmt::{Debug, Formatter},
    fs,
    io::ErrorKind as IoErrorKind,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use timbre_application::{
    EngineGenerationInput, EngineProgress, GenerationCancelToken, GenerationEngineError,
    GenerationEngineErrorKind, GenerationEnginePort, GenerationEngineRequest,
    GenerationEngineResult,
};

use crate::engine_worker::{
    AceStepLmBackend, AceStepLmDevice, AceStepParameters, AceStepQuantization, AceStepRuntime,
    AceStepVaeDevice, ENGINE_WORKER_JOB_SCHEMA_VERSION, EngineWorkerCancelToken, EngineWorkerError,
    EngineWorkerErrorKind, EngineWorkerJob, EngineWorkerPort, EngineWorkerRequest,
    EngineWorkerResult, InstrumentLayerParameters, InstrumentLayerRuntime,
    PythonEngineWorkerAdapter, PythonWorkerLaunch, SfxProviderParameters, SfxProviderRuntime,
    SfxProviderSettings, StableAudio3ModelVariant, StableAudio3Parameters, StableAudio3Runtime,
};
use crate::model_runtime::ModelRuntimeResolver;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonGenerationEngineConfig {
    pub instrument_layer_python: PathBuf,
    pub instrument_layer_worker_script: PathBuf,
    pub music_timeout: Duration,
    pub sfx_timeout: Duration,
    pub instrument_layer_timeout: Duration,
}

impl PythonGenerationEngineConfig {
    /// Resolves software-owned worker support from the movable runtime directory.
    /// Model-specific Python, worker, source, and weight paths always come from
    /// a per-job [`ModelRuntimeResolver`] result instead.
    #[must_use]
    pub fn from_runtime_directory(runtime_directory: impl AsRef<Path>) -> Self {
        let root = runtime_directory.as_ref();
        Self {
            instrument_layer_python: root.join("workers/instrument-layer/.venv/Scripts/python.exe"),
            instrument_layer_worker_script: root.join("workers/instrument-layer/worker.py"),
            music_timeout: Duration::from_secs(30 * 60),
            sfx_timeout: Duration::from_secs(5 * 60),
            instrument_layer_timeout: Duration::from_secs(5 * 60),
        }
    }
}

#[derive(Clone)]
pub struct PythonGenerationEngineAdapter {
    config: PythonGenerationEngineConfig,
    model_runtime: Arc<dyn ModelRuntimeResolver>,
    worker: Arc<dyn EngineWorkerPort>,
}

impl Debug for PythonGenerationEngineAdapter {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PythonGenerationEngineAdapter")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl PythonGenerationEngineAdapter {
    #[must_use]
    pub fn new(
        config: PythonGenerationEngineConfig,
        model_runtime: Arc<dyn ModelRuntimeResolver>,
    ) -> Self {
        Self {
            config,
            model_runtime,
            worker: Arc::new(PythonEngineWorkerAdapter),
        }
    }

    #[must_use]
    pub fn with_worker(
        config: PythonGenerationEngineConfig,
        model_runtime: Arc<dyn ModelRuntimeResolver>,
        worker: Arc<dyn EngineWorkerPort>,
    ) -> Self {
        Self {
            config,
            model_runtime,
            worker,
        }
    }
}

impl GenerationEnginePort for PythonGenerationEngineAdapter {
    fn run(
        &self,
        request: GenerationEngineRequest,
        progress: &mut dyn FnMut(EngineProgress),
        cancel_token: &GenerationCancelToken,
    ) -> Result<GenerationEngineResult, GenerationEngineError> {
        if matches!(
            &request.input,
            EngineGenerationInput::Music(params) if params.instrument_layer.is_some()
        ) {
            return self.run_layered_music(request, progress, cancel_token);
        }

        let (launch, job, timeout) = self.worker_request(request)?;
        let worker_cancel = EngineWorkerCancelToken::default();
        let worker_cancel_for_progress = worker_cancel.clone();
        let worker_cancel_for_monitor = worker_cancel.clone();
        let application_cancel = cancel_token.clone();
        let monitor_done = Arc::new(AtomicBool::new(false));
        let monitor_done_for_thread = Arc::clone(&monitor_done);
        let cancel_monitor = thread::spawn(move || {
            while !monitor_done_for_thread.load(Ordering::Acquire) {
                if application_cancel.is_cancelled() {
                    worker_cancel_for_monitor.cancel();
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
        let result = self.worker.run(
            EngineWorkerRequest {
                launch,
                job,
                timeout,
            },
            &mut |worker_progress| {
                if cancel_token.is_cancelled() {
                    worker_cancel_for_progress.cancel();
                }
                progress(EngineProgress {
                    fraction: worker_progress.fraction,
                    stage: worker_progress.stage,
                });
            },
            &worker_cancel,
        );
        monitor_done.store(true, Ordering::Release);
        let _ = cancel_monitor.join();
        match result {
            Ok(_) if cancel_token.is_cancelled() => Err(GenerationEngineError::new(
                GenerationEngineErrorKind::Cancelled,
                "generation was cancelled",
            )),
            Ok(result) => Ok(GenerationEngineResult {
                wav_path: result.output_path,
                sample_rate_hz: result.sample_rate_hz,
                channels: result.channels,
                sample_width_bits: result.sample_width_bits,
                frames: result.frames,
                bytes: result.bytes,
                sha256: result.sha256,
                engine: result.engine,
                elapsed_seconds: result.elapsed_seconds,
                generation_seconds: result.generation_seconds,
                gpu_peak_allocated_bytes: result.gpu_peak_allocated_bytes,
                gpu_peak_reserved_bytes: result.gpu_peak_reserved_bytes,
                gpu_name: result.gpu_name,
                runtime_revision: result.runtime_revision,
                model_revision: result.model_revision,
                mastering: result.mastering,
            }),
            Err(error) => Err(map_worker_error(error)),
        }
    }
}

impl PythonGenerationEngineAdapter {
    fn run_layered_music(
        &self,
        request: GenerationEngineRequest,
        progress: &mut dyn FnMut(EngineProgress),
        cancel_token: &GenerationCancelToken,
    ) -> Result<GenerationEngineResult, GenerationEngineError> {
        let params = match &request.input {
            EngineGenerationInput::Music(params) => params.clone(),
            EngineGenerationInput::Sfx(_) => unreachable!("layered generation is music-only"),
        };
        let layer = params
            .instrument_layer
            .as_ref()
            .expect("layered generation requires instrument_layer");
        let final_output_path = request.output_path.clone();
        if !final_output_path.is_absolute() {
            return Err(GenerationEngineError::new(
                GenerationEngineErrorKind::InvalidRequest,
                "layered music output path must be absolute",
            ));
        }
        let output_directory = final_output_path.parent().ok_or_else(|| {
            GenerationEngineError::new(
                GenerationEngineErrorKind::InvalidRequest,
                "layered music output path must have a parent directory",
            )
        })?;
        let staged_bed_path = output_directory.join(format!(".{}.bed.wav", request.job_id));

        let outcome = (|| {
            if cancel_token.is_cancelled() {
                return Err(GenerationEngineError::new(
                    GenerationEngineErrorKind::Cancelled,
                    "generation was cancelled",
                ));
            }

            let mut bed_request = request.clone();
            bed_request.output_path = staged_bed_path.clone();
            let (launch, job, timeout) = self.worker_request(bed_request)?;
            self.run_worker_stage(
                EngineWorkerRequest {
                    launch,
                    job,
                    timeout,
                },
                progress,
                cancel_token,
                0.0,
                0.7,
            )?;

            if cancel_token.is_cancelled() {
                return Err(GenerationEngineError::new(
                    GenerationEngineErrorKind::Cancelled,
                    "generation was cancelled",
                ));
            }

            let layer_job = EngineWorkerJob::InstrumentLayer {
                schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
                job_id: request.job_id.to_string(),
                output_path: final_output_path,
                runtime: InstrumentLayerRuntime {
                    underlay_wav_path: staged_bed_path.clone(),
                    layer_gain_db: layer.gain_db,
                },
                parameters: InstrumentLayerParameters {
                    style_preset: layer.preset.clone(),
                    key: params.key,
                    bpm: params.bpm,
                    duration_seconds: params.duration_seconds,
                    structure: params.structure,
                    seed: params.seed,
                },
            };
            let layer_result = self.run_worker_stage(
                EngineWorkerRequest {
                    launch: PythonWorkerLaunch {
                        python_executable: self.config.instrument_layer_python.clone(),
                        worker_script: self.config.instrument_layer_worker_script.clone(),
                        working_directory: self
                            .config
                            .instrument_layer_worker_script
                            .parent()
                            .map(Path::to_path_buf),
                    },
                    job: layer_job,
                    timeout: self.config.instrument_layer_timeout,
                },
                progress,
                cancel_token,
                0.7,
                0.3,
            )?;

            Ok(GenerationEngineResult {
                wav_path: layer_result.output_path,
                sample_rate_hz: layer_result.sample_rate_hz,
                channels: layer_result.channels,
                sample_width_bits: layer_result.sample_width_bits,
                frames: layer_result.frames,
                bytes: layer_result.bytes,
                sha256: layer_result.sha256,
                engine: "acestep+instrument_layer".to_owned(),
                elapsed_seconds: layer_result.elapsed_seconds,
                generation_seconds: layer_result.generation_seconds,
                gpu_peak_allocated_bytes: layer_result.gpu_peak_allocated_bytes,
                gpu_peak_reserved_bytes: layer_result.gpu_peak_reserved_bytes,
                gpu_name: layer_result.gpu_name,
                runtime_revision: layer_result.runtime_revision,
                model_revision: layer_result.model_revision,
                mastering: None,
            })
        })();

        let cleanup = remove_staged_bed(&staged_bed_path);
        match (outcome, cleanup) {
            (Ok(result), Ok(())) => Ok(result),
            (Err(error), Ok(())) => Err(error),
            (Ok(_), Err(cleanup_error)) => Err(cleanup_error),
            (Err(mut error), Err(cleanup_error)) => {
                error.message.push_str(&format!(
                    "; staged bed cleanup also failed: {}",
                    cleanup_error.message
                ));
                Err(error)
            }
        }
    }

    fn run_worker_stage(
        &self,
        request: EngineWorkerRequest,
        progress: &mut dyn FnMut(EngineProgress),
        cancel_token: &GenerationCancelToken,
        progress_start: f64,
        progress_span: f64,
    ) -> Result<EngineWorkerResult, GenerationEngineError> {
        let worker_cancel = EngineWorkerCancelToken::default();
        let worker_cancel_for_progress = worker_cancel.clone();
        let worker_cancel_for_monitor = worker_cancel.clone();
        let application_cancel = cancel_token.clone();
        let monitor_done = Arc::new(AtomicBool::new(false));
        let monitor_done_for_thread = Arc::clone(&monitor_done);
        let cancel_monitor = thread::spawn(move || {
            while !monitor_done_for_thread.load(Ordering::Acquire) {
                if application_cancel.is_cancelled() {
                    worker_cancel_for_monitor.cancel();
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
        let result = self.worker.run(
            request,
            &mut |worker_progress| {
                if cancel_token.is_cancelled() {
                    worker_cancel_for_progress.cancel();
                }
                progress(EngineProgress {
                    fraction: (progress_start + worker_progress.fraction * progress_span)
                        .clamp(progress_start, progress_start + progress_span),
                    stage: worker_progress.stage,
                });
            },
            &worker_cancel,
        );
        monitor_done.store(true, Ordering::Release);
        let _ = cancel_monitor.join();
        match result {
            Ok(_) if cancel_token.is_cancelled() => Err(GenerationEngineError::new(
                GenerationEngineErrorKind::Cancelled,
                "generation was cancelled",
            )),
            Ok(result) => Ok(result),
            Err(error) => Err(map_worker_error(error)),
        }
    }

    fn worker_request(
        &self,
        request: GenerationEngineRequest,
    ) -> Result<(PythonWorkerLaunch, EngineWorkerJob, Duration), GenerationEngineError> {
        let job_id = request.job_id.to_string();
        match request.input {
            EngineGenerationInput::Music(params) => {
                let resolution = self
                    .model_runtime
                    .resolve_music()
                    .map_err(GenerationEngineError::from)?;
                let music_source = resolution.source_root.ok_or_else(|| {
                    GenerationEngineError::new(
                        GenerationEngineErrorKind::ModelPackInvalid,
                        "verified music ModelPack resolution is missing source_root",
                    )
                })?;
                let instrumental = params.instrumental;
                let offload_dit_to_cpu = params.duration_seconds >= 90.0;
                Ok((
                    PythonWorkerLaunch {
                        python_executable: resolution.python_executable,
                        worker_script: resolution.worker_entrypoint,
                        working_directory: music_source.parent().map(Path::to_path_buf),
                    },
                    EngineWorkerJob::AceStep {
                        schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
                        job_id,
                        output_path: request.output_path,
                        runtime: AceStepRuntime {
                            source_path: music_source,
                            checkpoints_path: resolution.model_root,
                            dit_config_path: "acestep-v15-sft".to_owned(),
                            quantization: AceStepQuantization::None,
                            vae_device: AceStepVaeDevice::Gpu,
                            offload_to_cpu: true,
                            offload_dit_to_cpu,
                            lm_model_path: "acestep-5Hz-lm-1.7B".to_owned(),
                            lm_backend: AceStepLmBackend::Pt,
                            lm_device: AceStepLmDevice::Cuda,
                            lm_offload_to_cpu: false,
                        },
                        parameters: AceStepParameters {
                            prompt: params.prompt,
                            lyrics: params.lyrics,
                            duration_seconds: params.duration_seconds,
                            seed: params.seed,
                            steps: params.steps,
                            guidance: params.guidance,
                            thinking: params.lm_thinking,
                            instrumental,
                            bpm: params.bpm,
                            key: params.key,
                            time_signature: params.structure,
                            use_cot_metas: true,
                            use_cot_caption: true,
                            use_cot_lyrics: !instrumental,
                            use_cot_language: true,
                            use_constrained_decoding: true,
                        },
                    },
                    self.config.music_timeout,
                ))
            }
            EngineGenerationInput::Sfx(params) => {
                let resolution = self
                    .model_runtime
                    .resolve_sound_effects()
                    .map_err(GenerationEngineError::from)?;
                let launch = PythonWorkerLaunch {
                    python_executable: resolution.python_executable,
                    worker_script: resolution.worker_entrypoint.clone(),
                    working_directory: resolution.worker_entrypoint.parent().map(Path::to_path_buf),
                };
                match resolution.engine.as_str() {
                    "stable-audio-3"
                        if resolution.model_variant.as_deref() == Some("small-sfx") =>
                    {
                        let seed = u32::try_from(params.seed).map_err(|_| {
                            GenerationEngineError::new(
                                GenerationEngineErrorKind::InvalidRequest,
                                "sound-effect seed exceeds the Stable Audio 3 contract",
                            )
                        })?;
                        Ok((
                            launch,
                            EngineWorkerJob::StableAudio3 {
                                schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
                                job_id,
                                output_path: request.output_path,
                                runtime: StableAudio3Runtime {
                                    model_root: resolution.model_root,
                                    verify_model_hashes: true,
                                },
                                parameters: StableAudio3Parameters {
                                    prompt: params.prompt,
                                    negative_prompt: params.negative,
                                    duration_seconds: params.duration_seconds,
                                    seed,
                                    steps: params.steps,
                                    cfg_scale: params.cfg,
                                    mastering_profile: params.mastering_profile,
                                },
                            },
                            self.config.sfx_timeout,
                        ))
                    }
                    "stable-audio-3" if resolution.model_variant.as_deref() == Some("medium") => {
                        let cfg_milli = fixed_milli(params.cfg, "Stable Audio 3 cfg")?;
                        let verified_pack_manifest_sha256 = resolution
                            .verified_pack_manifest_sha256
                            .ok_or_else(|| {
                                GenerationEngineError::new(
                                    GenerationEngineErrorKind::ModelPackIncompatible,
                                    "Stable Audio 3 Medium requires a verified external ModelPack manifest",
                                )
                            })?;
                        Ok((
                            launch,
                            EngineWorkerJob::SfxProvider {
                                schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
                                job_id,
                                output_path: request.output_path,
                                runtime: SfxProviderRuntime {
                                    model_root: resolution.model_root,
                                    verify_model_hashes: true,
                                    verified_pack_manifest_sha256,
                                },
                                parameters: SfxProviderParameters {
                                    prompt: params.prompt,
                                    negative_prompt: params.negative,
                                    duration_seconds: params.duration_seconds,
                                    seed: params.seed,
                                    mastering_profile: params.mastering_profile,
                                },
                                settings: SfxProviderSettings::StableAudio3 {
                                    model_variant: StableAudio3ModelVariant::Medium,
                                    steps: params.steps,
                                    cfg_milli,
                                },
                            },
                            self.config.sfx_timeout,
                        ))
                    }
                    "moss-soundeffect-v2" => {
                        if params.seed > i64::MAX as u64 {
                            return Err(GenerationEngineError::new(
                                GenerationEngineErrorKind::InvalidRequest,
                                "sound-effect seed exceeds the MOSS v2 contract",
                            ));
                        }
                        if params.duration_seconds > 30.0 {
                            return Err(GenerationEngineError::new(
                                GenerationEngineErrorKind::InvalidRequest,
                                "MOSS v2 sound-effect duration exceeds 30 seconds",
                            ));
                        }
                        let cfg_milli = fixed_milli(params.cfg, "MOSS v2 cfg")?;
                        let max_inference_ms = (params.duration_seconds.ceil() * 1_000.0) as u32;
                        let verified_pack_manifest_sha256 =
                            resolution.verified_pack_manifest_sha256.ok_or_else(|| {
                                GenerationEngineError::new(
                                    GenerationEngineErrorKind::ModelPackIncompatible,
                                    "MOSS v2 requires a verified external ModelPack manifest",
                                )
                            })?;
                        Ok((
                            launch,
                            EngineWorkerJob::SfxProvider {
                                schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
                                job_id,
                                output_path: request.output_path,
                                runtime: SfxProviderRuntime {
                                    model_root: resolution.model_root,
                                    verify_model_hashes: true,
                                    verified_pack_manifest_sha256,
                                },
                                parameters: SfxProviderParameters {
                                    prompt: params.prompt,
                                    negative_prompt: params.negative,
                                    duration_seconds: params.duration_seconds,
                                    seed: params.seed,
                                    mastering_profile: params.mastering_profile,
                                },
                                settings: SfxProviderSettings::MossSoundEffectV2 {
                                    steps: params.steps,
                                    cfg_milli,
                                    sigma_shift_milli: 5_000,
                                    cpu_offload: true,
                                    max_inference_ms,
                                },
                            },
                            self.config.sfx_timeout,
                        ))
                    }
                    engine => Err(GenerationEngineError::new(
                        GenerationEngineErrorKind::ModelPackIncompatible,
                        format!(
                            "verified sound-effect provider engine {engine} has no production worker adapter"
                        ),
                    )),
                }
            }
        }
    }
}

fn fixed_milli(value: f64, field: &str) -> Result<u32, GenerationEngineError> {
    let scaled = value * 1_000.0;
    if !scaled.is_finite() || scaled < 0.0 || scaled > f64::from(u32::MAX) {
        return Err(GenerationEngineError::new(
            GenerationEngineErrorKind::InvalidRequest,
            format!("{field} is outside the fixed-point worker contract"),
        ));
    }
    Ok(scaled.round() as u32)
}

fn remove_staged_bed(path: &Path) -> Result<(), GenerationEngineError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == IoErrorKind::NotFound => Ok(()),
        Err(error) => Err(GenerationEngineError::new(
            GenerationEngineErrorKind::Io,
            format!(
                "failed to remove staged music bed {}: {error}",
                path.display()
            ),
        )),
    }
}

fn map_worker_error(error: EngineWorkerError) -> GenerationEngineError {
    let kind = match error.kind {
        EngineWorkerErrorKind::InvalidRequest => GenerationEngineErrorKind::InvalidRequest,
        EngineWorkerErrorKind::Io => GenerationEngineErrorKind::Io,
        EngineWorkerErrorKind::Protocol => GenerationEngineErrorKind::Protocol,
        EngineWorkerErrorKind::WorkerReported => GenerationEngineErrorKind::Worker,
        EngineWorkerErrorKind::ProcessExit => GenerationEngineErrorKind::ProcessExit,
        EngineWorkerErrorKind::Cancelled => GenerationEngineErrorKind::Cancelled,
        EngineWorkerErrorKind::Timeout => GenerationEngineErrorKind::Timeout,
        EngineWorkerErrorKind::OutOfMemory => GenerationEngineErrorKind::OutOfMemory,
        EngineWorkerErrorKind::InvalidOutput => GenerationEngineErrorKind::InvalidOutput,
    };
    GenerationEngineError::new(kind, error.message)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        fs,
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicU64, Ordering},
        },
        time::Duration,
    };

    use timbre_application::{
        EngineGenerationInput, EngineProgress, GenerationCancelToken, GenerationEngineErrorKind,
        GenerationEnginePort, GenerationEngineRequest, InstrumentLayer, JobId,
        ModelRuntimeCapability, ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode,
        MusicGenerationParams, SfxGenerationParams,
    };

    use super::{PythonGenerationEngineAdapter, PythonGenerationEngineConfig};
    use crate::engine_worker::{
        AceStepQuantization, AceStepVaeDevice, EngineWorkerCancelToken, EngineWorkerError,
        EngineWorkerErrorKind, EngineWorkerJob, EngineWorkerPort, EngineWorkerProgress,
        EngineWorkerRequest, EngineWorkerResult, SfxProviderSettings, StableAudio3ModelVariant,
    };
    use crate::model_runtime::{
        ModelRuntimeResolution, ModelRuntimeResolutionSource, ModelRuntimeResolver,
    };

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[derive(Debug, Clone, Copy)]
    enum MockOutcome {
        Success,
        Error(EngineWorkerErrorKind),
    }

    #[derive(Debug)]
    struct MockEngineWorker {
        calls: Mutex<Vec<EngineWorkerRequest>>,
        outcomes: Mutex<VecDeque<MockOutcome>>,
    }

    #[derive(Debug)]
    struct TestModelRuntimeResolver {
        root: PathBuf,
        sound_effects_engine: String,
        sound_effects_variant: Option<String>,
        music_error: Option<ModelRuntimeError>,
        sound_effects_error: Option<ModelRuntimeError>,
        calls: Mutex<Vec<ModelRuntimeCapability>>,
    }

    impl TestModelRuntimeResolver {
        fn ready(root: impl Into<PathBuf>) -> Self {
            Self {
                root: root.into(),
                sound_effects_engine: "stable-audio-3".to_owned(),
                sound_effects_variant: Some("small-sfx".to_owned()),
                music_error: None,
                sound_effects_error: None,
                calls: Mutex::new(Vec::new()),
            }
        }

        fn ready_moss(root: impl Into<PathBuf>) -> Self {
            Self {
                root: root.into(),
                sound_effects_engine: "moss-soundeffect-v2".to_owned(),
                sound_effects_variant: None,
                music_error: None,
                sound_effects_error: None,
                calls: Mutex::new(Vec::new()),
            }
        }

        fn ready_medium(root: impl Into<PathBuf>) -> Self {
            Self {
                root: root.into(),
                sound_effects_engine: "stable-audio-3".to_owned(),
                sound_effects_variant: Some("medium".to_owned()),
                music_error: None,
                sound_effects_error: None,
                calls: Mutex::new(Vec::new()),
            }
        }

        fn with_sound_effects_error(root: impl Into<PathBuf>, error: ModelRuntimeError) -> Self {
            Self {
                root: root.into(),
                sound_effects_engine: "stable-audio-3".to_owned(),
                sound_effects_variant: Some("small-sfx".to_owned()),
                music_error: None,
                sound_effects_error: Some(error),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<ModelRuntimeCapability> {
            self.calls.lock().expect("runtime calls lock").clone()
        }

        fn music_resolution(&self) -> ModelRuntimeResolution {
            ModelRuntimeResolution {
                pack_id: "acestep-1.5-music".to_owned(),
                version: "test".to_owned(),
                engine: "acestep-1.5".to_owned(),
                model_variant: None,
                verified_pack_manifest_sha256: Some("a".repeat(64)),
                capability: ModelRuntimeCapability::Music,
                mode: ModelRuntimeMode::Portable,
                source: ModelRuntimeResolutionSource::ExternalModelPack,
                python_executable: self.root.join("models/music/python.exe"),
                worker_entrypoint: self.root.join("models/music/worker.py"),
                source_root: Some(self.root.join("models/music/source")),
                model_root: self.root.join("models/music/weights"),
            }
        }

        fn sound_effects_resolution(&self) -> ModelRuntimeResolution {
            ModelRuntimeResolution {
                pack_id: "stable-audio-3-small-sfx".to_owned(),
                version: "test".to_owned(),
                engine: self.sound_effects_engine.clone(),
                model_variant: self.sound_effects_variant.clone(),
                verified_pack_manifest_sha256: Some("b".repeat(64)),
                capability: ModelRuntimeCapability::SoundEffects,
                mode: ModelRuntimeMode::Portable,
                source: ModelRuntimeResolutionSource::ExternalModelPack,
                python_executable: self.root.join("models/sfx/python.exe"),
                worker_entrypoint: self.root.join("models/sfx/worker.py"),
                source_root: None,
                model_root: self.root.join("models/sfx/weights"),
            }
        }
    }

    impl ModelRuntimeResolver for TestModelRuntimeResolver {
        fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
            self.calls
                .lock()
                .expect("runtime calls lock")
                .push(ModelRuntimeCapability::Music);
            self.music_error
                .clone()
                .map_or_else(|| Ok(self.music_resolution()), Err)
        }

        fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
            self.calls
                .lock()
                .expect("runtime calls lock")
                .push(ModelRuntimeCapability::SoundEffects);
            self.sound_effects_error
                .clone()
                .map_or_else(|| Ok(self.sound_effects_resolution()), Err)
        }
    }

    impl MockEngineWorker {
        fn new(outcomes: impl IntoIterator<Item = MockOutcome>) -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                outcomes: Mutex::new(outcomes.into_iter().collect()),
            }
        }

        fn calls(&self) -> Vec<EngineWorkerRequest> {
            self.calls.lock().expect("mock calls lock").clone()
        }
    }

    impl EngineWorkerPort for MockEngineWorker {
        fn run(
            &self,
            request: EngineWorkerRequest,
            progress: &mut dyn FnMut(EngineWorkerProgress),
            _cancel_token: &EngineWorkerCancelToken,
        ) -> Result<EngineWorkerResult, EngineWorkerError> {
            self.calls
                .lock()
                .expect("mock calls lock")
                .push(request.clone());
            let outcome = self
                .outcomes
                .lock()
                .expect("mock outcomes lock")
                .pop_front()
                .expect("mock outcome for worker call");
            let output_path = request.job.output_path().to_path_buf();
            fs::create_dir_all(output_path.parent().expect("mock output parent"))
                .expect("mock output directory");
            fs::write(&output_path, b"mock-wav").expect("mock output");
            progress(EngineWorkerProgress {
                job_id: request.job.job_id().to_owned(),
                fraction: 0.0,
                stage: "mock-start".to_owned(),
            });
            progress(EngineWorkerProgress {
                job_id: request.job.job_id().to_owned(),
                fraction: 1.0,
                stage: "mock-complete".to_owned(),
            });

            if let MockOutcome::Error(kind) = outcome {
                return Err(EngineWorkerError {
                    kind,
                    message: format!("mock {kind:?}"),
                    exit_code: None,
                });
            }

            let engine = match request.job {
                EngineWorkerJob::AceStep { .. } => "acestep",
                EngineWorkerJob::InstrumentLayer { .. } => "instrument_layer",
                EngineWorkerJob::StableAudio3 { .. } => "stable_audio_3",
                EngineWorkerJob::SfxProvider { .. } => "sfx_provider",
            };
            Ok(EngineWorkerResult {
                engine: engine.to_owned(),
                output_path,
                sample_rate_hz: 48_000,
                channels: 2,
                sample_width_bits: 24,
                frames: 576_000,
                bytes: 8,
                sha256: "mock-sha256".to_owned(),
                elapsed_seconds: 1.0,
                initialize_seconds: 0.25,
                generation_seconds: 0.75,
                gpu_peak_allocated_bytes: 10,
                gpu_peak_reserved_bytes: 20,
                gpu_name: "mock-gpu".to_owned(),
                runtime_revision: "mock-runtime".to_owned(),
                model_revision: "mock-model".to_owned(),
                mastering: None,
                model_sha256: None,
                t5_sha256: None,
                model_hashes_verified: None,
            })
        }
    }

    fn adapter() -> PythonGenerationEngineAdapter {
        let root = PathBuf::from("C:/timbre");
        PythonGenerationEngineAdapter::new(
            PythonGenerationEngineConfig::from_runtime_directory(&root),
            Arc::new(TestModelRuntimeResolver::ready(root)),
        )
    }

    fn orchestration_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "timbre-generation-orchestration-{name}-{}-{}",
            std::process::id(),
            TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("orchestration root");
        root
    }

    fn layered_music_request(root: &std::path::Path, job_id: &str) -> GenerationEngineRequest {
        GenerationEngineRequest {
            job_id: JobId::parse(job_id).expect("job id"),
            output_path: root.join("layered.wav"),
            input: EngineGenerationInput::Music(MusicGenerationParams {
                prompt: "warm cinematic underscore".to_owned(),
                lyrics: "[Instrumental]".to_owned(),
                instrumental: true,
                duration_seconds: 12.0,
                seed: 2026,
                steps: 12,
                guidance: 4.5,
                bpm: Some(96),
                key: "D minor".to_owned(),
                structure: "4".to_owned(),
                instrument_layer: Some(InstrumentLayer {
                    preset: "warm-underscore".to_owned(),
                    gain_db: -9.5,
                }),
                lm_thinking: false,
            }),
        }
    }

    fn mock_adapter(
        root: &std::path::Path,
        outcomes: impl IntoIterator<Item = MockOutcome>,
    ) -> (PythonGenerationEngineAdapter, Arc<MockEngineWorker>) {
        let worker = Arc::new(MockEngineWorker::new(outcomes));
        let adapter = PythonGenerationEngineAdapter::with_worker(
            PythonGenerationEngineConfig::from_runtime_directory(root),
            Arc::new(TestModelRuntimeResolver::ready(root)),
            worker.clone(),
        );
        (adapter, worker)
    }

    #[test]
    fn music_mapping_keeps_gpu_vae_and_fixed_acestep_provider() {
        let request = GenerationEngineRequest {
            job_id: JobId::parse("music-job").expect("job id"),
            output_path: PathBuf::from("C:/output/music.wav"),
            input: EngineGenerationInput::Music(MusicGenerationParams {
                prompt: "ambient music".to_owned(),
                ..MusicGenerationParams::default()
            }),
        };
        let (_, job, _) = adapter().worker_request(request).expect("worker request");

        let EngineWorkerJob::AceStep {
            runtime,
            parameters,
            ..
        } = job
        else {
            panic!("expected ACE-Step worker job");
        };
        assert_eq!(runtime.dit_config_path, "acestep-v15-sft");
        assert_eq!(runtime.quantization, AceStepQuantization::None);
        assert_eq!(runtime.vae_device, AceStepVaeDevice::Gpu);
        assert!(runtime.offload_to_cpu);
        assert!(!runtime.offload_dit_to_cpu);
        assert!(parameters.instrumental);
        assert!(!parameters.use_cot_lyrics);
    }

    #[test]
    fn music_mapping_uses_explicit_instrumental_field() {
        let vocal_request = GenerationEngineRequest {
            job_id: JobId::parse("vocal-job").expect("job id"),
            output_path: PathBuf::from("C:/output/vocal.wav"),
            input: EngineGenerationInput::Music(MusicGenerationParams {
                prompt: "wordless choir".to_owned(),
                lyrics: "[Instrumental]".to_owned(),
                instrumental: false,
                ..MusicGenerationParams::default()
            }),
        };
        let (_, vocal_job, _) = adapter()
            .worker_request(vocal_request)
            .expect("worker request");
        let EngineWorkerJob::AceStep {
            parameters: vocal_parameters,
            ..
        } = vocal_job
        else {
            panic!("expected ACE-Step worker job");
        };
        assert!(!vocal_parameters.instrumental);
        assert!(vocal_parameters.use_cot_lyrics);

        let instrumental_request = GenerationEngineRequest {
            job_id: JobId::parse("instrumental-job").expect("job id"),
            output_path: PathBuf::from("C:/output/instrumental.wav"),
            input: EngineGenerationInput::Music(MusicGenerationParams {
                prompt: "orchestral score".to_owned(),
                lyrics: "Sing these English words".to_owned(),
                instrumental: true,
                ..MusicGenerationParams::default()
            }),
        };
        let (_, instrumental_job, _) = adapter()
            .worker_request(instrumental_request)
            .expect("worker request");
        let EngineWorkerJob::AceStep {
            parameters: instrumental_parameters,
            ..
        } = instrumental_job
        else {
            panic!("expected ACE-Step worker job");
        };
        assert!(instrumental_parameters.instrumental);
        assert!(!instrumental_parameters.use_cot_lyrics);
    }

    #[test]
    fn music_mapping_enables_dit_offload_at_ninety_seconds() {
        for (duration_seconds, expected_offload) in [(89.999, false), (90.0, true), (180.0, true)] {
            let request = GenerationEngineRequest {
                job_id: JobId::parse(format!("music-{duration_seconds}")).expect("job id"),
                output_path: PathBuf::from("C:/output/music.wav"),
                input: EngineGenerationInput::Music(MusicGenerationParams {
                    prompt: "long-form score".to_owned(),
                    duration_seconds,
                    ..MusicGenerationParams::default()
                }),
            };
            let (_, job, _) = adapter().worker_request(request).expect("worker request");
            let EngineWorkerJob::AceStep { runtime, .. } = job else {
                panic!("expected ACE-Step worker job");
            };
            assert!(runtime.offload_to_cpu);
            assert_eq!(runtime.offload_dit_to_cpu, expected_offload);
        }
    }

    #[test]
    fn sfx_mapping_uses_fixed_stable_audio_provider() {
        let request = GenerationEngineRequest {
            job_id: JobId::parse("sfx-job").expect("job id"),
            output_path: PathBuf::from("C:/output/sfx.wav"),
            input: EngineGenerationInput::Sfx(SfxGenerationParams {
                prompt: "short chime".to_owned(),
                mastering_profile: timbre_application::SfxMasteringProfile::MaterialBright,
                ..SfxGenerationParams::default()
            }),
        };
        let (_, job, _) = adapter().worker_request(request).expect("worker request");

        let EngineWorkerJob::StableAudio3 { parameters, .. } = job else {
            panic!("expected Stable Audio 3 job");
        };
        assert_eq!(
            parameters.mastering_profile,
            timbre_application::SfxMasteringProfile::MaterialBright
        );
    }

    #[test]
    fn sfx_mapping_selects_moss_from_the_same_verified_resolution_as_the_worker() {
        let root = PathBuf::from("C:/timbre");
        let adapter = PythonGenerationEngineAdapter::new(
            PythonGenerationEngineConfig::from_runtime_directory(&root),
            Arc::new(TestModelRuntimeResolver::ready_moss(&root)),
        );
        let request = GenerationEngineRequest {
            job_id: JobId::parse("moss-sfx-job").expect("job id"),
            output_path: PathBuf::from("C:/output/sfx.wav"),
            input: EngineGenerationInput::Sfx(SfxGenerationParams {
                prompt: "one dry wooden impact".to_owned(),
                negative: "music, voice".to_owned(),
                duration_seconds: 2.2,
                seed: 2_026_081_501,
                steps: 30,
                cfg: 4.0,
                mastering_profile: timbre_application::SfxMasteringProfile::ImpactHeavy,
            }),
        };

        let (launch, job, _) = adapter
            .worker_request(request)
            .expect("MOSS worker request");
        assert_eq!(launch.worker_script, root.join("models/sfx/worker.py"));
        let EngineWorkerJob::SfxProvider {
            runtime,
            parameters,
            settings,
            ..
        } = job
        else {
            panic!("expected provider-neutral SFX job");
        };
        assert_eq!(runtime.verified_pack_manifest_sha256, "b".repeat(64));
        assert_eq!(runtime.model_root, root.join("models/sfx/weights"));
        assert_eq!(parameters.seed, 2_026_081_501);
        assert_eq!(parameters.duration_seconds, 2.2);
        assert_eq!(
            settings,
            SfxProviderSettings::MossSoundEffectV2 {
                steps: 30,
                cfg_milli: 4_000,
                sigma_shift_milli: 5_000,
                cpu_offload: true,
                max_inference_ms: 3_000,
            }
        );
    }

    #[test]
    fn sfx_mapping_selects_medium_with_a_manifest_bound_provider_envelope() {
        let root = PathBuf::from("C:/timbre");
        let adapter = PythonGenerationEngineAdapter::new(
            PythonGenerationEngineConfig::from_runtime_directory(&root),
            Arc::new(TestModelRuntimeResolver::ready_medium(&root)),
        );
        let request = GenerationEngineRequest {
            job_id: JobId::parse("medium-sfx-job").expect("job id"),
            output_path: PathBuf::from("C:/output/medium.wav"),
            input: EngineGenerationInput::Sfx(SfxGenerationParams {
                prompt: "single science-fiction energy skill".to_owned(),
                negative: "music, voice".to_owned(),
                duration_seconds: 3.0,
                seed: 2_026_081_602,
                steps: 30,
                cfg: 4.5,
                mastering_profile: timbre_application::SfxMasteringProfile::MagicEnergy,
            }),
        };

        let (_, job, _) = adapter
            .worker_request(request)
            .expect("Medium worker request");
        let EngineWorkerJob::SfxProvider {
            runtime,
            parameters,
            settings,
            ..
        } = job
        else {
            panic!("expected provider-neutral Medium job");
        };
        assert_eq!(runtime.verified_pack_manifest_sha256, "b".repeat(64));
        assert_eq!(parameters.seed, 2_026_081_602);
        assert_eq!(
            settings,
            SfxProviderSettings::StableAudio3 {
                model_variant: StableAudio3ModelVariant::Medium,
                steps: 30,
                cfg_milli: 4_500,
            }
        );
    }

    #[test]
    fn layered_music_runs_acestep_then_instrument_layer_with_exact_contract() {
        let root = orchestration_root("success");
        let request = layered_music_request(&root, "layered-success");
        let final_output = request.output_path.clone();
        let expected_bed = root.join(".layered-success.bed.wav");
        let (adapter, worker) = mock_adapter(&root, [MockOutcome::Success, MockOutcome::Success]);
        let mut progress_events = Vec::<EngineProgress>::new();

        let result = adapter
            .run(
                request,
                &mut |event| progress_events.push(event),
                &GenerationCancelToken::default(),
            )
            .expect("layered generation");

        let calls = worker.calls();
        assert_eq!(calls.len(), 2);
        let EngineWorkerJob::AceStep {
            output_path: bed_output,
            runtime: acestep_runtime,
            ..
        } = &calls[0].job
        else {
            panic!("stage one must use ACE-Step");
        };
        assert_eq!(bed_output, &expected_bed);
        assert!(bed_output.is_absolute());
        assert_eq!(acestep_runtime.dit_config_path, "acestep-v15-sft");
        assert_eq!(acestep_runtime.quantization, AceStepQuantization::None);
        assert_eq!(acestep_runtime.vae_device, AceStepVaeDevice::Gpu);
        assert!(acestep_runtime.offload_to_cpu);
        assert!(!acestep_runtime.offload_dit_to_cpu);

        let EngineWorkerJob::InstrumentLayer {
            output_path,
            runtime,
            parameters,
            ..
        } = &calls[1].job
        else {
            panic!("stage two must use instrument layer worker");
        };
        assert_eq!(output_path, &final_output);
        assert_eq!(runtime.underlay_wav_path, expected_bed);
        assert_eq!(runtime.layer_gain_db, -9.5);
        assert_eq!(parameters.style_preset, "warm-underscore");
        assert_eq!(parameters.key, "D minor");
        assert_eq!(parameters.bpm, Some(96));
        assert_eq!(parameters.duration_seconds, 12.0);
        assert_eq!(parameters.structure, "4");
        assert_eq!(parameters.seed, 2026);
        assert_eq!(
            calls[1].launch.python_executable,
            root.join("workers/instrument-layer/.venv/Scripts/python.exe")
        );
        assert_eq!(
            calls[1].launch.worker_script,
            root.join("workers/instrument-layer/worker.py")
        );
        assert_eq!(
            calls[1].launch.working_directory,
            Some(root.join("workers/instrument-layer"))
        );
        assert_eq!(calls[1].timeout, Duration::from_secs(5 * 60));

        assert_eq!(result.engine, "acestep+instrument_layer");
        assert_eq!(result.wav_path, final_output);
        assert!(!expected_bed.exists());
        assert_eq!(
            progress_events
                .last()
                .expect("final progress event")
                .fraction,
            1.0
        );
        assert!(
            progress_events
                .windows(2)
                .all(|events| events[0].fraction <= events[1].fraction)
        );

        fs::remove_dir_all(root).expect("remove orchestration root");
    }

    #[test]
    fn music_without_layer_keeps_single_acestep_stage_and_final_path() {
        let root = orchestration_root("single-stage");
        let mut request = layered_music_request(&root, "single-stage");
        let EngineGenerationInput::Music(params) = &mut request.input else {
            unreachable!();
        };
        params.instrument_layer = None;
        let final_output = request.output_path.clone();
        let (adapter, worker) = mock_adapter(&root, [MockOutcome::Success]);

        let result = adapter
            .run(request, &mut |_| {}, &GenerationCancelToken::default())
            .expect("single-stage generation");

        let calls = worker.calls();
        assert_eq!(calls.len(), 1);
        assert!(matches!(calls[0].job, EngineWorkerJob::AceStep { .. }));
        assert_eq!(calls[0].job.output_path(), final_output);
        assert_eq!(result.engine, "acestep");
        assert_eq!(result.wav_path, final_output);
        fs::remove_dir_all(root).expect("remove orchestration root");
    }

    #[test]
    fn layered_music_stage_one_failure_skips_stage_two_and_cleans_bed() {
        let root = orchestration_root("stage-one-failure");
        let request = layered_music_request(&root, "stage-one-failure");
        let bed = root.join(".stage-one-failure.bed.wav");
        let (adapter, worker) = mock_adapter(
            &root,
            [MockOutcome::Error(EngineWorkerErrorKind::WorkerReported)],
        );

        let error = adapter
            .run(request, &mut |_| {}, &GenerationCancelToken::default())
            .expect_err("stage one should fail");

        assert_eq!(error.kind, GenerationEngineErrorKind::Worker);
        assert_eq!(worker.calls().len(), 1);
        assert!(!bed.exists());
        fs::remove_dir_all(root).expect("remove orchestration root");
    }

    #[test]
    fn layered_music_cancellation_between_stages_cleans_bed() {
        let root = orchestration_root("between-stage-cancel");
        let request = layered_music_request(&root, "between-stage-cancel");
        let bed = root.join(".between-stage-cancel.bed.wav");
        let (adapter, worker) = mock_adapter(&root, [MockOutcome::Success]);
        let cancel = GenerationCancelToken::default();
        let cancel_from_progress = cancel.clone();

        let error = adapter
            .run(
                request,
                &mut |event| {
                    if event.fraction >= 0.7 {
                        cancel_from_progress.cancel();
                    }
                },
                &cancel,
            )
            .expect_err("generation should cancel between stages");

        assert_eq!(error.kind, GenerationEngineErrorKind::Cancelled);
        assert_eq!(worker.calls().len(), 1);
        assert!(!bed.exists());
        fs::remove_dir_all(root).expect("remove orchestration root");
    }

    #[test]
    fn layered_music_stage_two_timeout_cleans_bed() {
        let root = orchestration_root("stage-two-timeout");
        let request = layered_music_request(&root, "stage-two-timeout");
        let bed = root.join(".stage-two-timeout.bed.wav");
        let (adapter, worker) = mock_adapter(
            &root,
            [
                MockOutcome::Success,
                MockOutcome::Error(EngineWorkerErrorKind::Timeout),
            ],
        );

        let error = adapter
            .run(request, &mut |_| {}, &GenerationCancelToken::default())
            .expect_err("stage two should time out");

        assert_eq!(error.kind, GenerationEngineErrorKind::Timeout);
        assert_eq!(worker.calls().len(), 2);
        assert!(!bed.exists());
        fs::remove_dir_all(root).expect("remove orchestration root");
    }

    #[test]
    fn runtime_revalidation_preserves_modelpack_error_and_skips_worker_launch() {
        let root = orchestration_root("runtime-revalidation");
        let worker = Arc::new(MockEngineWorker::new([]));
        let resolver = Arc::new(TestModelRuntimeResolver::with_sound_effects_error(
            &root,
            ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackInvalid,
                "stable-audio-3-small-sfx",
                ModelRuntimeCapability::SoundEffects,
                "fixture ModelPack changed after admission",
            ),
        ));
        let adapter = PythonGenerationEngineAdapter::with_worker(
            PythonGenerationEngineConfig::from_runtime_directory(&root),
            resolver.clone(),
            worker.clone(),
        );
        let request = GenerationEngineRequest {
            job_id: JobId::parse("runtime-revalidation").expect("job id"),
            output_path: root.join("sfx.wav"),
            input: EngineGenerationInput::Sfx(SfxGenerationParams {
                prompt: "short clean chime".to_owned(),
                ..SfxGenerationParams::default()
            }),
        };

        let error = adapter
            .run(request, &mut |_| {}, &GenerationCancelToken::default())
            .expect_err("changed ModelPack must block worker launch");

        assert_eq!(error.kind, GenerationEngineErrorKind::ModelPackInvalid);
        assert_eq!(error.stable_code(), "MODELPACK_INVALID");
        assert_eq!(resolver.calls(), vec![ModelRuntimeCapability::SoundEffects]);
        assert!(
            worker.calls().is_empty(),
            "resolver failure must not launch a worker"
        );

        fs::remove_dir_all(root).expect("remove orchestration root");
    }
}
