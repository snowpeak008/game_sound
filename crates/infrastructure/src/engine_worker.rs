//! Supervised adapters for the offline music and sound-effect Python workers.

use std::{
    fmt::{Display, Formatter},
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use timbre_application::{SfxMasteringMetrics, SfxMasteringProfile, SfxMasteringReport};

use crate::worker_protocol::{MAX_FRAME_BYTES, WorkerMessage};

#[cfg(windows)]
use crate::process_supervisor::WindowsJobSupervisor;

pub const ENGINE_WORKER_JOB_SCHEMA_VERSION: &str = "1.0.0";
const STDERR_TAIL_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonWorkerLaunch {
    pub python_executable: PathBuf,
    pub worker_script: PathBuf,
    pub working_directory: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct EngineWorkerRequest {
    pub launch: PythonWorkerLaunch,
    pub job: EngineWorkerJob,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "engine", deny_unknown_fields)]
pub enum EngineWorkerJob {
    #[serde(rename = "acestep")]
    AceStep {
        schema_version: String,
        job_id: String,
        output_path: PathBuf,
        runtime: AceStepRuntime,
        parameters: AceStepParameters,
    },
    #[serde(rename = "instrument_layer")]
    InstrumentLayer {
        schema_version: String,
        job_id: String,
        output_path: PathBuf,
        runtime: InstrumentLayerRuntime,
        parameters: InstrumentLayerParameters,
    },
    #[serde(rename = "stable_audio_3")]
    StableAudio3 {
        schema_version: String,
        job_id: String,
        output_path: PathBuf,
        runtime: StableAudio3Runtime,
        parameters: StableAudio3Parameters,
    },
    /// Provider-neutral sound-effect invocation used by verified replacement packs.
    /// Provider-private controls stay inside the strict tagged `settings` enum.
    #[serde(rename = "sfx_provider")]
    SfxProvider {
        schema_version: String,
        job_id: String,
        output_path: PathBuf,
        runtime: SfxProviderRuntime,
        parameters: SfxProviderParameters,
        settings: SfxProviderSettings,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AceStepRuntime {
    pub source_path: PathBuf,
    pub checkpoints_path: PathBuf,
    pub dit_config_path: String,
    pub quantization: AceStepQuantization,
    #[serde(default)]
    pub vae_device: AceStepVaeDevice,
    pub offload_to_cpu: bool,
    pub offload_dit_to_cpu: bool,
    pub lm_model_path: String,
    pub lm_backend: AceStepLmBackend,
    pub lm_device: AceStepLmDevice,
    pub lm_offload_to_cpu: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceStepQuantization {
    None,
    Int8WeightOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceStepVaeDevice {
    Cpu,
    Gpu,
}

impl Default for AceStepVaeDevice {
    fn default() -> Self {
        Self::Gpu
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceStepLmBackend {
    Pt,
    Vllm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceStepLmDevice {
    Auto,
    Cuda,
    Cpu,
    Mps,
    Xpu,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AceStepParameters {
    pub prompt: String,
    pub lyrics: String,
    pub duration_seconds: f64,
    pub seed: u64,
    pub steps: u32,
    pub guidance: f64,
    pub thinking: bool,
    pub instrumental: bool,
    pub bpm: Option<u16>,
    pub key: String,
    pub time_signature: String,
    pub use_cot_metas: bool,
    pub use_cot_caption: bool,
    pub use_cot_lyrics: bool,
    pub use_cot_language: bool,
    pub use_constrained_decoding: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentLayerRuntime {
    pub underlay_wav_path: PathBuf,
    pub layer_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentLayerParameters {
    pub style_preset: String,
    pub key: String,
    pub bpm: Option<u16>,
    pub duration_seconds: f64,
    pub structure: String,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StableAudio3Runtime {
    pub model_root: PathBuf,
    pub verify_model_hashes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StableAudio3Parameters {
    pub prompt: String,
    pub negative_prompt: String,
    pub duration_seconds: f64,
    pub seed: u32,
    pub steps: u32,
    pub cfg_scale: f64,
    pub mastering_profile: SfxMasteringProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderRuntime {
    pub model_root: PathBuf,
    pub verify_model_hashes: bool,
    pub verified_pack_manifest_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderParameters {
    pub prompt: String,
    pub negative_prompt: String,
    pub duration_seconds: f64,
    pub seed: u64,
    pub mastering_profile: SfxMasteringProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "provider_engine", deny_unknown_fields)]
pub enum SfxProviderSettings {
    #[serde(rename = "stable-audio-3")]
    StableAudio3 {
        model_variant: StableAudio3ModelVariant,
        steps: u32,
        cfg_milli: u32,
    },
    #[serde(rename = "moss-soundeffect-v2")]
    MossSoundEffectV2 {
        steps: u32,
        cfg_milli: u32,
        sigma_shift_milli: u32,
        cpu_offload: bool,
        max_inference_ms: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StableAudio3ModelVariant {
    SmallSfx,
    Medium,
}

impl EngineWorkerJob {
    #[must_use]
    pub fn job_id(&self) -> &str {
        match self {
            Self::AceStep { job_id, .. }
            | Self::InstrumentLayer { job_id, .. }
            | Self::StableAudio3 { job_id, .. }
            | Self::SfxProvider { job_id, .. } => job_id,
        }
    }

    #[must_use]
    pub fn output_path(&self) -> &Path {
        match self {
            Self::AceStep { output_path, .. }
            | Self::InstrumentLayer { output_path, .. }
            | Self::StableAudio3 { output_path, .. }
            | Self::SfxProvider { output_path, .. } => output_path,
        }
    }

    fn schema_version(&self) -> &str {
        match self {
            Self::AceStep { schema_version, .. }
            | Self::InstrumentLayer { schema_version, .. }
            | Self::StableAudio3 { schema_version, .. }
            | Self::SfxProvider { schema_version, .. } => schema_version,
        }
    }

    fn engine_name(&self) -> &'static str {
        match self {
            Self::AceStep { .. } => "acestep",
            Self::InstrumentLayer { .. } => "instrument_layer",
            Self::StableAudio3 { .. } => "stable_audio_3",
            Self::SfxProvider { .. } => "sfx_provider",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EngineWorkerResult {
    pub engine: String,
    pub output_path: PathBuf,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
    pub frames: u64,
    pub bytes: u64,
    pub sha256: String,
    pub elapsed_seconds: f64,
    pub initialize_seconds: f64,
    pub generation_seconds: f64,
    pub gpu_peak_allocated_bytes: u64,
    pub gpu_peak_reserved_bytes: u64,
    pub gpu_name: String,
    pub runtime_revision: String,
    pub model_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastering: Option<SfxMasteringReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t5_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_hashes_verified: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineWorkerProgress {
    pub job_id: String,
    pub fraction: f64,
    pub stage: String,
}

#[derive(Debug, Clone, Default)]
pub struct EngineWorkerCancelToken(Arc<AtomicBool>);

impl EngineWorkerCancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub trait EngineWorkerPort: Send + Sync {
    /// Runs one worker and reports monotonic progress on the caller's thread.
    ///
    /// # Errors
    ///
    /// Returns a classified error for invalid launch input, worker protocol
    /// violations, cancellation, timeout, out-of-memory, invalid output, or a
    /// non-zero worker exit.
    fn run(
        &self,
        request: EngineWorkerRequest,
        progress: &mut dyn FnMut(EngineWorkerProgress),
        cancel_token: &EngineWorkerCancelToken,
    ) -> Result<EngineWorkerResult, EngineWorkerError>;
}

#[derive(Debug, Default)]
pub struct PythonEngineWorkerAdapter;

impl EngineWorkerPort for PythonEngineWorkerAdapter {
    fn run(
        &self,
        request: EngineWorkerRequest,
        progress: &mut dyn FnMut(EngineWorkerProgress),
        cancel_token: &EngineWorkerCancelToken,
    ) -> Result<EngineWorkerResult, EngineWorkerError> {
        run_python_worker(request, progress, cancel_token)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineWorkerErrorKind {
    InvalidRequest,
    Io,
    Protocol,
    WorkerReported,
    ProcessExit,
    Cancelled,
    Timeout,
    OutOfMemory,
    InvalidOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineWorkerError {
    pub kind: EngineWorkerErrorKind,
    pub message: String,
    pub exit_code: Option<i32>,
}

impl EngineWorkerError {
    fn new(kind: EngineWorkerErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            exit_code: None,
        }
    }

    fn with_exit_code(mut self, exit_code: Option<i32>) -> Self {
        self.exit_code = exit_code;
        self
    }
}

impl Display for EngineWorkerError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for EngineWorkerError {}

fn run_python_worker(
    request: EngineWorkerRequest,
    progress: &mut dyn FnMut(EngineWorkerProgress),
    cancel_token: &EngineWorkerCancelToken,
) -> Result<EngineWorkerResult, EngineWorkerError> {
    validate_request(&request)?;
    let job_file = JobFile::create(&request.job)?;
    let mut containment = WorkerContainment::new()?;
    let mut command = Command::new(&request.launch.python_executable);
    command
        .arg(&request.launch.worker_script)
        .arg("--job")
        .arg(job_file.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .env("HF_DATASETS_OFFLINE", "1")
        .env("HF_HUB_DISABLE_TELEMETRY", "1")
        .env("DO_NOT_TRACK", "1");
    if let Some(working_directory) = &request.launch.working_directory {
        command.current_dir(working_directory);
    }
    let mut child = command.spawn().map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::Io,
            format!("spawn Python engine worker: {error}"),
        )
    })?;
    if let Err(error) = containment.assign(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::Io,
            format!("assign Python worker to process containment: {error}"),
        ));
    }

    let stdout = child.stdout.take().ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::Io,
            "worker stdout pipe is unavailable",
        )
    })?;
    let stderr = child.stderr.take().ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::Io,
            "worker stderr pipe is unavailable",
        )
    })?;
    let (sender, receiver) = mpsc::channel();
    let stdout_thread = thread::spawn(move || read_worker_stdout(stdout, &sender));
    let stderr_tail = Arc::new(Mutex::new(Vec::new()));
    let stderr_target = Arc::clone(&stderr_tail);
    let stderr_thread = thread::spawn(move || read_stderr_tail(stderr, &stderr_target));

    let started = Instant::now();
    let mut result = None;
    let mut reported_error = None;
    let mut protocol_error = None;
    let status = loop {
        drain_messages(
            &receiver,
            request.job.job_id(),
            progress,
            &mut result,
            &mut reported_error,
            &mut protocol_error,
        );
        if protocol_error.is_some() {
            let exit_status = terminate_and_wait(&mut child, &mut containment)?;
            break exit_status;
        }
        if cancel_token.is_cancelled() {
            let _ = terminate_and_wait(&mut child, &mut containment)?;
            join_reader_threads(stdout_thread, stderr_thread);
            return Err(EngineWorkerError::new(
                EngineWorkerErrorKind::Cancelled,
                format!("engine worker {} was cancelled", request.job.job_id()),
            ));
        }
        if started.elapsed() >= request.timeout {
            let _ = terminate_and_wait(&mut child, &mut containment)?;
            join_reader_threads(stdout_thread, stderr_thread);
            return Err(EngineWorkerError::new(
                EngineWorkerErrorKind::Timeout,
                format!(
                    "engine worker {} exceeded {:.3} seconds",
                    request.job.job_id(),
                    request.timeout.as_secs_f64()
                ),
            ));
        }
        match child.try_wait().map_err(|error| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::Io,
                format!("poll Python engine worker: {error}"),
            )
        })? {
            Some(status) => break status,
            None => thread::sleep(Duration::from_millis(20)),
        }
    };

    let _ = stdout_thread.join();
    drain_messages(
        &receiver,
        request.job.job_id(),
        progress,
        &mut result,
        &mut reported_error,
        &mut protocol_error,
    );
    let _ = stderr_thread.join();
    let stderr = stderr_text(&stderr_tail);

    if let Some(message) = protocol_error {
        return Err(
            EngineWorkerError::new(EngineWorkerErrorKind::Protocol, message)
                .with_exit_code(status.code()),
        );
    }
    if status.code() == Some(42)
        || reported_error
            .as_ref()
            .is_some_and(|(code, _)| code == "GPU_OOM")
    {
        let message = reported_error.map_or_else(
            || "Python worker exited with CUDA out-of-memory".to_owned(),
            |(_, message)| message,
        );
        return Err(
            EngineWorkerError::new(EngineWorkerErrorKind::OutOfMemory, message)
                .with_exit_code(status.code()),
        );
    }
    if status.code() == Some(130) {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::Cancelled,
            reported_error.map_or_else(
                || "Python worker was interrupted".to_owned(),
                |(_, message)| message,
            ),
        )
        .with_exit_code(status.code()));
    }
    if !status.success() {
        if let Some((code, message)) = reported_error {
            return Err(EngineWorkerError::new(
                EngineWorkerErrorKind::WorkerReported,
                format!("Python worker reported {code}: {message}"),
            )
            .with_exit_code(status.code()));
        }
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::ProcessExit,
            format!(
                "Python worker exited with {:?}; stderr tail: {}",
                status.code(),
                compact_stderr(&stderr)
            ),
        )
        .with_exit_code(status.code()));
    }
    if let Some((code, message)) = reported_error {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::WorkerReported,
            format!("Python worker reported {code}: {message}"),
        ));
    }
    let result = result.ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::Protocol,
            format!(
                "successful Python worker emitted no result; stderr tail: {}",
                compact_stderr(&stderr)
            ),
        )
    })?;
    validate_worker_output(&result, &request.job)?;
    Ok(result)
}

fn validate_request(request: &EngineWorkerRequest) -> Result<(), EngineWorkerError> {
    if request.job.schema_version() != ENGINE_WORKER_JOB_SCHEMA_VERSION {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidRequest,
            "engine worker job schema_version must be 1.0.0",
        ));
    }
    let job_id = request.job.job_id();
    if job_id.is_empty()
        || job_id.len() > 128
        || !job_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidRequest,
            "engine worker job_id contains unsupported characters",
        ));
    }
    if !request.launch.python_executable.is_file() {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidRequest,
            format!(
                "Python executable is missing: {}",
                request.launch.python_executable.display()
            ),
        ));
    }
    if !request.launch.worker_script.is_file() {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidRequest,
            format!(
                "worker script is missing: {}",
                request.launch.worker_script.display()
            ),
        ));
    }
    if !request.job.output_path().is_absolute()
        || request
            .job
            .output_path()
            .extension()
            .is_none_or(|extension| !extension.eq_ignore_ascii_case("wav"))
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidRequest,
            "worker output path must be an absolute .wav path",
        ));
    }
    if request.timeout.is_zero() {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidRequest,
            "worker timeout must be greater than zero",
        ));
    }
    Ok(())
}

enum ReaderEvent {
    Message(WorkerMessage),
    Protocol(String),
}

fn read_worker_stdout(stdout: impl Read, sender: &mpsc::Sender<ReaderEvent>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return,
            Ok(_) => {
                while matches!(line.last(), Some(b'\n' | b'\r')) {
                    line.pop();
                }
                if line.is_empty() {
                    let _ = sender.send(ReaderEvent::Protocol(
                        "worker stdout contained an empty line".to_owned(),
                    ));
                    return;
                }
                if line.len() > MAX_FRAME_BYTES {
                    let _ = sender.send(ReaderEvent::Protocol(format!(
                        "worker JSON line exceeds {MAX_FRAME_BYTES} bytes"
                    )));
                    return;
                }
                match serde_json::from_slice(&line) {
                    Ok(message) => {
                        if sender.send(ReaderEvent::Message(message)).is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(ReaderEvent::Protocol(format!(
                            "worker stdout contains invalid JSON: {error}"
                        )));
                        return;
                    }
                }
            }
            Err(error) => {
                let _ = sender.send(ReaderEvent::Protocol(format!(
                    "read worker stdout: {error}"
                )));
                return;
            }
        }
    }
}

fn drain_messages(
    receiver: &Receiver<ReaderEvent>,
    expected_job_id: &str,
    progress_callback: &mut dyn FnMut(EngineWorkerProgress),
    result: &mut Option<EngineWorkerResult>,
    reported_error: &mut Option<(String, String)>,
    protocol_error: &mut Option<String>,
) {
    for event in receiver.try_iter() {
        if protocol_error.is_some() {
            continue;
        }
        match event {
            ReaderEvent::Protocol(message) => *protocol_error = Some(message),
            ReaderEvent::Message(WorkerMessage::Started { job_id }) => {
                if job_id != expected_job_id {
                    *protocol_error = Some(format!(
                        "worker started unexpected job {job_id}; expected {expected_job_id}"
                    ));
                } else {
                    progress_callback(EngineWorkerProgress {
                        job_id,
                        fraction: 0.0,
                        stage: "started".to_owned(),
                    });
                }
            }
            ReaderEvent::Message(WorkerMessage::Progress {
                job_id,
                progress,
                stage,
            }) => {
                if job_id != expected_job_id
                    || !progress.is_finite()
                    || !(0.0..=1.0).contains(&progress)
                {
                    *protocol_error = Some("worker emitted invalid progress".to_owned());
                } else {
                    progress_callback(EngineWorkerProgress {
                        job_id,
                        fraction: progress,
                        stage,
                    });
                }
            }
            ReaderEvent::Message(WorkerMessage::Result { job_id, payload }) => {
                if job_id != expected_job_id {
                    *protocol_error = Some(format!(
                        "worker returned unexpected job {job_id}; expected {expected_job_id}"
                    ));
                } else if result.is_some() {
                    *protocol_error = Some("worker emitted more than one result".to_owned());
                } else {
                    match serde_json::from_str(&payload) {
                        Ok(parsed) => *result = Some(parsed),
                        Err(error) => {
                            *protocol_error =
                                Some(format!("worker result payload is invalid: {error}"));
                        }
                    }
                }
            }
            ReaderEvent::Message(WorkerMessage::Error { code, message }) => {
                *reported_error = Some((code, message));
            }
            ReaderEvent::Message(message) => {
                *protocol_error = Some(format!("unexpected worker message: {message:?}"));
            }
        }
    }
}

fn read_stderr_tail(mut stderr: impl Read, target: &Arc<Mutex<Vec<u8>>>) {
    let mut buffer = [0_u8; 8192];
    loop {
        match stderr.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(read) => {
                if let Ok(mut tail) = target.lock() {
                    tail.extend_from_slice(&buffer[..read]);
                    if tail.len() > STDERR_TAIL_BYTES {
                        let discard = tail.len() - STDERR_TAIL_BYTES;
                        tail.drain(..discard);
                    }
                }
            }
        }
    }
}

fn stderr_text(target: &Arc<Mutex<Vec<u8>>>) -> String {
    target.lock().map_or_else(
        |_| "<stderr tail unavailable>".to_owned(),
        |bytes| String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn compact_stderr(stderr: &str) -> String {
    let compact = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() > 2048 {
        compact
            .chars()
            .rev()
            .take(2048)
            .collect::<String>()
            .chars()
            .rev()
            .collect()
    } else {
        compact
    }
}

fn join_reader_threads(stdout: thread::JoinHandle<()>, stderr: thread::JoinHandle<()>) {
    let _ = stdout.join();
    let _ = stderr.join();
}

fn terminate_and_wait(
    child: &mut Child,
    containment: &mut WorkerContainment,
) -> Result<ExitStatus, EngineWorkerError> {
    containment.terminate(child);
    child.wait().map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::Io,
            format!("wait for terminated Python engine worker: {error}"),
        )
    })
}

struct WorkerContainment {
    #[cfg(windows)]
    supervisor: Option<WindowsJobSupervisor>,
}

impl WorkerContainment {
    fn new() -> Result<Self, EngineWorkerError> {
        #[cfg(windows)]
        {
            let supervisor = WindowsJobSupervisor::with_scheduling_class(5).map_err(|error| {
                EngineWorkerError::new(
                    EngineWorkerErrorKind::Io,
                    format!("create Windows worker Job Object: {error}"),
                )
            })?;
            Ok(Self {
                supervisor: Some(supervisor),
            })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {})
        }
    }

    fn assign(&self, child: &Child) -> std::io::Result<()> {
        #[cfg(windows)]
        {
            self.supervisor
                .as_ref()
                .expect("supervisor exists before termination")
                .assign_child(child)
        }
        #[cfg(not(windows))]
        {
            let _ = child;
            Ok(())
        }
    }

    fn terminate(&mut self, child: &mut Child) {
        #[cfg(windows)]
        {
            drop(self.supervisor.take());
        }
        let _ = child.kill();
    }
}

struct JobFile(PathBuf);

impl JobFile {
    fn create(job: &EngineWorkerJob) -> Result<Self, EngineWorkerError> {
        let output_parent = job.output_path().parent().ok_or_else(|| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::InvalidRequest,
                "worker output path has no parent",
            )
        })?;
        fs::create_dir_all(output_parent).map_err(|error| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::Io,
                format!("create worker output directory: {error}"),
            )
        })?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let path = output_parent.join(format!(
            ".timbre-worker-{}-{}-{nonce}.json",
            sanitize_job_id(job.job_id()),
            std::process::id()
        ));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|error| {
                EngineWorkerError::new(
                    EngineWorkerErrorKind::Io,
                    format!("create worker job file: {error}"),
                )
            })?;
        serde_json::to_writer(&mut file, job).map_err(|error| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::InvalidRequest,
                format!("serialize worker job: {error}"),
            )
        })?;
        file.write_all(b"\n").map_err(|error| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::Io,
                format!("write worker job file: {error}"),
            )
        })?;
        file.flush().map_err(|error| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::Io,
                format!("flush worker job file: {error}"),
            )
        })?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for JobFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn sanitize_job_id(job_id: &str) -> String {
    job_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn validate_worker_output(
    result: &EngineWorkerResult,
    job: &EngineWorkerJob,
) -> Result<(), EngineWorkerError> {
    let expected_output = job.output_path();
    let actual = fs::canonicalize(&result.output_path).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("canonicalize worker result path: {error}"),
        )
    })?;
    let expected = fs::canonicalize(expected_output).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("canonicalize expected worker output: {error}"),
        )
    })?;
    if actual != expected {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!(
                "worker returned {}, expected {}",
                actual.display(),
                expected.display()
            ),
        ));
    }
    let wav = inspect_wav(&actual)?;
    if wav.sample_rate_hz != 48_000
        || wav.channels != 2
        || wav.bits_per_sample != 24
        || wav.audio_format != 1
        || wav.data_bytes == 0
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!(
                "worker WAV contract mismatch: format={}, rate={}, channels={}, bits={}, data_bytes={}",
                wav.audio_format,
                wav.sample_rate_hz,
                wav.channels,
                wav.bits_per_sample,
                wav.data_bytes
            ),
        ));
    }
    let metadata = fs::metadata(&actual).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("inspect worker output: {error}"),
        )
    })?;
    let frames = u64::from(wav.data_bytes) / u64::from(wav.block_align);
    let actual_sha256 = sha256_file(&actual)?;
    if result.engine != job.engine_name()
        || result.sample_rate_hz != wav.sample_rate_hz
        || result.channels != wav.channels
        || result.sample_width_bits != wav.bits_per_sample
        || result.frames != frames
        || result.bytes != metadata.len()
        || !result.sha256.eq_ignore_ascii_case(&actual_sha256)
        || !result.elapsed_seconds.is_finite()
        || result.elapsed_seconds < 0.0
        || !result.initialize_seconds.is_finite()
        || result.initialize_seconds < 0.0
        || !result.generation_seconds.is_finite()
        || result.generation_seconds < 0.0
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "worker result metadata does not match the PCM24 WAV",
        ));
    }
    validate_sfx_mastering_output(result, job, &actual)?;
    Ok(())
}

fn validate_sfx_mastering_output(
    result: &EngineWorkerResult,
    job: &EngineWorkerJob,
    mastered_path: &Path,
) -> Result<(), EngineWorkerError> {
    let requested_profile = match job {
        EngineWorkerJob::StableAudio3 { parameters, .. } => &parameters.mastering_profile,
        EngineWorkerJob::SfxProvider { parameters, .. } => &parameters.mastering_profile,
        _ => {
            if result.mastering.is_some() {
                return Err(EngineWorkerError::new(
                    EngineWorkerErrorKind::InvalidOutput,
                    "non-SFX worker result must not contain SFX mastering metadata",
                ));
            }
            return Ok(());
        }
    };
    let report = result.mastering.as_ref().ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX provider result is missing mandatory mastering metadata",
        )
    })?;
    if report.policy_version != "timbre-sfx-mastering-v1"
        || report.profile != *requested_profile
        || !report.passed
        || report.mastered_sha256 != result.sha256
        || report.action_count < 3
        || report.action_count > 64
        || !is_sha256(&report.profile_fingerprint)
        || !is_sha256(&report.raw_sha256)
        || !is_sha256(&report.mastered_sha256)
        || !is_sha256(&report.audit_sha256)
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastering report does not match the requested profile or mastered WAV",
        ));
    }

    let stem = mastered_path
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or_else(|| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::InvalidOutput,
                "SFX mastered WAV has no safe UTF-8 file stem",
            )
        })?;
    let parent = mastered_path.parent().ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastered WAV has no parent directory",
        )
    })?;
    let expected_raw = parent.join(format!("{stem}.raw.wav"));
    let expected_audit = parent.join(format!("{stem}.mastering.json"));
    let actual_raw = fs::canonicalize(&report.raw_wav_path).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("canonicalize SFX raw WAV: {error}"),
        )
    })?;
    let actual_audit = fs::canonicalize(&report.audit_json_path).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("canonicalize SFX mastering audit: {error}"),
        )
    })?;
    let canonical_expected_raw = fs::canonicalize(&expected_raw).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("canonicalize expected SFX raw WAV: {error}"),
        )
    })?;
    let canonical_expected_audit = fs::canonicalize(&expected_audit).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("canonicalize expected SFX mastering audit: {error}"),
        )
    })?;
    if actual_raw != canonical_expected_raw || actual_audit != canonical_expected_audit {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastering sidecars are not exact siblings of the mastered WAV",
        ));
    }
    let raw_wav = inspect_wav(&actual_raw)?;
    if raw_wav.sample_rate_hz != 48_000
        || raw_wav.channels != 2
        || raw_wav.bits_per_sample != 24
        || raw_wav.audio_format != 1
        || raw_wav.data_bytes == 0
        || !sha256_file(&actual_raw)?.eq_ignore_ascii_case(&report.raw_sha256)
        || !sha256_file(&actual_audit)?.eq_ignore_ascii_case(&report.audit_sha256)
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastering sidecar bytes do not match the report",
        ));
    }
    let audit_metadata = fs::metadata(&actual_audit).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("inspect SFX mastering audit: {error}"),
        )
    })?;
    if audit_metadata.len() == 0 || audit_metadata.len() > 256 * 1024 {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastering audit exceeds the bounded size contract",
        ));
    }
    let audit_bytes = fs::read(&actual_audit).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("read SFX mastering audit: {error}"),
        )
    })?;
    let audit: serde_json::Value = serde_json::from_slice(&audit_bytes).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("parse SFX mastering audit: {error}"),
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
    let audit_object = audit.as_object().ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastering audit root must be an object",
        )
    })?;
    let mut actual_keys = audit_object.keys().map(String::as_str).collect::<Vec<_>>();
    actual_keys.sort_unstable();
    let mut sorted_expected = expected_keys;
    sorted_expected.sort_unstable();
    let actions = audit.get("actions").and_then(serde_json::Value::as_array);
    let failure_reasons = audit
        .get("failure_reasons")
        .and_then(serde_json::Value::as_array);
    if actual_keys != sorted_expected
        || audit
            .get("schema_version")
            .and_then(serde_json::Value::as_str)
            != Some("1.0.0")
        || audit
            .get("policy_version")
            .and_then(serde_json::Value::as_str)
            != Some(report.policy_version.as_str())
        || audit.get("profile").and_then(serde_json::Value::as_str) != Some(report.profile.as_str())
        || audit
            .get("profile_fingerprint")
            .and_then(serde_json::Value::as_str)
            != Some(report.profile_fingerprint.as_str())
        || audit.get("raw_sha256").and_then(serde_json::Value::as_str)
            != Some(report.raw_sha256.as_str())
        || audit
            .get("mastered_sha256")
            .and_then(serde_json::Value::as_str)
            != Some(report.mastered_sha256.as_str())
        || audit.get("engine").and_then(serde_json::Value::as_str) != Some(result.engine.as_str())
        || audit
            .get("runtime_revision")
            .and_then(serde_json::Value::as_str)
            != Some(result.runtime_revision.as_str())
        || audit
            .get("model_revision")
            .and_then(serde_json::Value::as_str)
            != Some(result.model_revision.as_str())
        || audit
            .get("request_fingerprint")
            .and_then(serde_json::Value::as_str)
            .is_none_or(|value| !is_sha256(value))
        || audit
            .get("raw_file_name")
            .and_then(serde_json::Value::as_str)
            != expected_raw.file_name().and_then(std::ffi::OsStr::to_str)
        || audit
            .get("mastered_file_name")
            .and_then(serde_json::Value::as_str)
            != mastered_path.file_name().and_then(std::ffi::OsStr::to_str)
        || !audit_audio_matches(
            audit.get("raw_audio"),
            &raw_wav,
            fs::metadata(&actual_raw)
                .map_err(|error| {
                    EngineWorkerError::new(
                        EngineWorkerErrorKind::InvalidOutput,
                        format!("inspect SFX raw WAV metadata: {error}"),
                    )
                })?
                .len(),
            &report.raw_sha256,
        )
        || !audit_audio_matches_result(audit.get("mastered_audio"), result)
        || !audit_metrics_match(audit.get("raw_metrics"), &report.raw_metrics)
        || !audit_metrics_match(audit.get("final_metrics"), &report.final_metrics)
        || audit.get("passed").and_then(serde_json::Value::as_bool) != Some(true)
        || actions.is_none_or(|items| items.len() != report.action_count as usize)
        || actions.is_none_or(|items| !items.iter().all(valid_mastering_action))
        || failure_reasons.is_none_or(|items| !items.is_empty())
    {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "SFX mastering audit content does not match the worker result",
        ));
    }
    Ok(())
}

fn audit_audio_matches(
    value: Option<&serde_json::Value>,
    wav: &WavInfo,
    bytes: u64,
    sha256: &str,
) -> bool {
    let Some(object) = value.and_then(serde_json::Value::as_object) else {
        return false;
    };
    let mut actual_keys = object.keys().map(String::as_str).collect::<Vec<_>>();
    actual_keys.sort_unstable();
    let mut expected_keys = [
        "bytes",
        "channels",
        "frames",
        "sample_rate_hz",
        "sample_width_bits",
        "sha256",
    ];
    expected_keys.sort_unstable();
    actual_keys == expected_keys
        && object
            .get("sample_rate_hz")
            .and_then(serde_json::Value::as_u64)
            == Some(u64::from(wav.sample_rate_hz))
        && object.get("channels").and_then(serde_json::Value::as_u64)
            == Some(u64::from(wav.channels))
        && object
            .get("sample_width_bits")
            .and_then(serde_json::Value::as_u64)
            == Some(u64::from(wav.bits_per_sample))
        && object.get("frames").and_then(serde_json::Value::as_u64)
            == Some(u64::from(wav.data_bytes) / u64::from(wav.block_align))
        && object.get("bytes").and_then(serde_json::Value::as_u64) == Some(bytes)
        && object.get("sha256").and_then(serde_json::Value::as_str) == Some(sha256)
}

fn audit_audio_matches_result(
    value: Option<&serde_json::Value>,
    result: &EngineWorkerResult,
) -> bool {
    let Some(object) = value.and_then(serde_json::Value::as_object) else {
        return false;
    };
    let mut actual_keys = object.keys().map(String::as_str).collect::<Vec<_>>();
    actual_keys.sort_unstable();
    let mut expected_keys = [
        "bytes",
        "channels",
        "frames",
        "sample_rate_hz",
        "sample_width_bits",
        "sha256",
    ];
    expected_keys.sort_unstable();
    actual_keys == expected_keys
        && object
            .get("sample_rate_hz")
            .and_then(serde_json::Value::as_u64)
            == Some(u64::from(result.sample_rate_hz))
        && object.get("channels").and_then(serde_json::Value::as_u64)
            == Some(u64::from(result.channels))
        && object
            .get("sample_width_bits")
            .and_then(serde_json::Value::as_u64)
            == Some(u64::from(result.sample_width_bits))
        && object.get("frames").and_then(serde_json::Value::as_u64) == Some(result.frames)
        && object.get("bytes").and_then(serde_json::Value::as_u64) == Some(result.bytes)
        && object.get("sha256").and_then(serde_json::Value::as_str) == Some(result.sha256.as_str())
}

fn audit_metrics_match(value: Option<&serde_json::Value>, expected: &SfxMasteringMetrics) -> bool {
    let Some(object) = value.and_then(serde_json::Value::as_object) else {
        return false;
    };
    let mut actual_keys = object.keys().map(String::as_str).collect::<Vec<_>>();
    actual_keys.sort_unstable();
    let mut expected_keys = [
        "body_ratio",
        "clip_sample_count",
        "dominant_frequency_hz",
        "harsh_band_ratio",
        "harsh_center_hz",
        "peak_dbfs",
        "presence_ratio",
        "rms_dbfs",
        "sub_bass_ratio",
    ];
    expected_keys.sort_unstable();
    actual_keys == expected_keys
        && object.get("peak_dbfs").and_then(serde_json::Value::as_f64) == Some(expected.peak_dbfs)
        && object.get("rms_dbfs").and_then(serde_json::Value::as_f64) == Some(expected.rms_dbfs)
        && object
            .get("clip_sample_count")
            .and_then(serde_json::Value::as_u64)
            == Some(expected.clip_sample_count)
        && object
            .get("sub_bass_ratio")
            .and_then(serde_json::Value::as_f64)
            == Some(expected.sub_bass_ratio)
        && object.get("body_ratio").and_then(serde_json::Value::as_f64) == Some(expected.body_ratio)
        && object
            .get("presence_ratio")
            .and_then(serde_json::Value::as_f64)
            == Some(expected.presence_ratio)
        && object
            .get("harsh_band_ratio")
            .and_then(serde_json::Value::as_f64)
            == Some(expected.harsh_band_ratio)
        && object
            .get("harsh_center_hz")
            .and_then(serde_json::Value::as_f64)
            == Some(expected.harsh_center_hz)
        && object
            .get("dominant_frequency_hz")
            .and_then(serde_json::Value::as_f64)
            == Some(expected.dominant_frequency_hz)
}

fn valid_mastering_action(value: &serde_json::Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    const ALLOWED_KEYS: [&str; 11] = [
        "type",
        "cutoff_hz",
        "center_hz",
        "gain_db",
        "q",
        "target_dbfs",
        "linear_gain",
        "fade_in_frames",
        "fade_out_frames",
        "fade_in_ms",
        "fade_out_ms",
    ];
    const ALLOWED_TYPES: [&str; 7] = [
        "dc_remove_and_highpass",
        "adaptive_sub_bass_control",
        "adaptive_resonance_cut",
        "adaptive_presence_cut",
        "lowpass",
        "cosine_squared_fade",
        "attenuation_only_peak_cap",
    ];
    if object.len() < 2
        || object.len() > 8
        || object
            .keys()
            .any(|key| !ALLOWED_KEYS.contains(&key.as_str()))
        || object
            .get("type")
            .and_then(serde_json::Value::as_str)
            .is_none_or(|kind| !ALLOWED_TYPES.contains(&kind))
    {
        return false;
    }
    object.iter().all(|(key, value)| match key.as_str() {
        "type" => value.is_string(),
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

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn sha256_file(path: &Path) -> Result<String, EngineWorkerError> {
    let mut file = File::open(path).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("open worker output for SHA-256: {error}"),
        )
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::InvalidOutput,
                format!("hash worker output: {error}"),
            )
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

struct WavInfo {
    audio_format: u16,
    channels: u16,
    sample_rate_hz: u32,
    block_align: u16,
    bits_per_sample: u16,
    data_bytes: u32,
}

fn inspect_wav(path: &Path) -> Result<WavInfo, EngineWorkerError> {
    let mut file = File::open(path).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("open worker WAV: {error}"),
        )
    })?;
    let mut header = [0_u8; 12];
    file.read_exact(&mut header).map_err(|error| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            format!("read worker WAV header: {error}"),
        )
    })?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Err(EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "worker output is not a RIFF/WAVE file",
        ));
    }
    let mut format = None;
    let mut data_bytes = None;
    loop {
        let mut chunk_header = [0_u8; 8];
        match file.read_exact(&mut chunk_header) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(error) => {
                return Err(EngineWorkerError::new(
                    EngineWorkerErrorKind::InvalidOutput,
                    format!("read worker WAV chunk: {error}"),
                ));
            }
        }
        let size = u32::from_le_bytes(chunk_header[4..8].try_into().expect("four bytes"));
        match &chunk_header[..4] {
            b"fmt " => {
                if size < 16 {
                    return Err(EngineWorkerError::new(
                        EngineWorkerErrorKind::InvalidOutput,
                        "worker WAV fmt chunk is truncated",
                    ));
                }
                let mut bytes = [0_u8; 16];
                file.read_exact(&mut bytes).map_err(|error| {
                    EngineWorkerError::new(
                        EngineWorkerErrorKind::InvalidOutput,
                        format!("read worker WAV fmt chunk: {error}"),
                    )
                })?;
                format = Some((
                    u16::from_le_bytes(bytes[0..2].try_into().expect("two bytes")),
                    u16::from_le_bytes(bytes[2..4].try_into().expect("two bytes")),
                    u32::from_le_bytes(bytes[4..8].try_into().expect("four bytes")),
                    u16::from_le_bytes(bytes[12..14].try_into().expect("two bytes")),
                    u16::from_le_bytes(bytes[14..16].try_into().expect("two bytes")),
                ));
                let remaining = u64::from(size - 16 + (size % 2));
                file.seek(SeekFrom::Current(i64::try_from(remaining).map_err(
                    |_| {
                        EngineWorkerError::new(
                            EngineWorkerErrorKind::InvalidOutput,
                            "worker WAV fmt chunk is too large",
                        )
                    },
                )?))
                .map_err(|error| {
                    EngineWorkerError::new(
                        EngineWorkerErrorKind::InvalidOutput,
                        format!("seek worker WAV fmt chunk: {error}"),
                    )
                })?;
            }
            b"data" => {
                data_bytes = Some(size);
                break;
            }
            _ => {
                let skip = u64::from(size + (size % 2));
                file.seek(SeekFrom::Current(i64::try_from(skip).map_err(|_| {
                    EngineWorkerError::new(
                        EngineWorkerErrorKind::InvalidOutput,
                        "worker WAV chunk is too large",
                    )
                })?))
                .map_err(|error| {
                    EngineWorkerError::new(
                        EngineWorkerErrorKind::InvalidOutput,
                        format!("seek worker WAV chunk: {error}"),
                    )
                })?;
            }
        }
    }
    let (audio_format, channels, sample_rate_hz, block_align, bits_per_sample) = format
        .ok_or_else(|| {
            EngineWorkerError::new(
                EngineWorkerErrorKind::InvalidOutput,
                "worker WAV has no fmt chunk",
            )
        })?;
    let data_bytes = data_bytes.ok_or_else(|| {
        EngineWorkerError::new(
            EngineWorkerErrorKind::InvalidOutput,
            "worker WAV has no data chunk",
        )
    })?;
    Ok(WavInfo {
        audio_format,
        channels,
        sample_rate_hz,
        block_align,
        bits_per_sample,
        data_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        ENGINE_WORKER_JOB_SCHEMA_VERSION, EngineWorkerCancelToken, EngineWorkerErrorKind,
        EngineWorkerJob, EngineWorkerPort, EngineWorkerRequest, InstrumentLayerParameters,
        InstrumentLayerRuntime, PythonEngineWorkerAdapter, PythonWorkerLaunch,
        SfxProviderParameters, SfxProviderRuntime, SfxProviderSettings, StableAudio3ModelVariant,
        StableAudio3Parameters, StableAudio3Runtime,
    };
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
        sync::atomic::{AtomicU64, Ordering},
        thread,
        time::{Duration, Instant},
    };

    static TEST_NONCE: AtomicU64 = AtomicU64::new(0);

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

    fn temp_root(name: &str) -> PathBuf {
        let nonce = TEST_NONCE.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "timbre-engine-worker-{name}-{}-{nonce}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create temp root");
        root
    }

    fn job(output_path: PathBuf) -> EngineWorkerJob {
        EngineWorkerJob::StableAudio3 {
            schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
            job_id: "adapter-test".to_owned(),
            output_path,
            runtime: StableAudio3Runtime {
                model_root: PathBuf::from("unused"),
                verify_model_hashes: false,
            },
            parameters: StableAudio3Parameters {
                prompt: "unused".to_owned(),
                negative_prompt: String::new(),
                duration_seconds: 0.1,
                seed: 1,
                steps: 1,
                cfg_scale: 1.0,
                mastering_profile: timbre_application::SfxMasteringProfile::UiTonalSoft,
            },
        }
    }

    fn request(
        python: PathBuf,
        script: &Path,
        output: PathBuf,
        timeout: Duration,
    ) -> EngineWorkerRequest {
        EngineWorkerRequest {
            launch: PythonWorkerLaunch {
                python_executable: python,
                worker_script: script.to_owned(),
                working_directory: None,
            },
            job: job(output),
            timeout,
        }
    }

    #[test]
    fn instrument_layer_job_serializes_the_product_worker_contract_strictly() {
        let job = EngineWorkerJob::InstrumentLayer {
            schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
            job_id: "layer-contract".to_owned(),
            output_path: PathBuf::from("C:/output/layered.wav"),
            runtime: InstrumentLayerRuntime {
                underlay_wav_path: PathBuf::from("C:/output/.layer-contract.bed.wav"),
                layer_gain_db: -8.0,
            },
            parameters: InstrumentLayerParameters {
                style_preset: "warm-underscore".to_owned(),
                key: "C minor".to_owned(),
                bpm: Some(92),
                duration_seconds: 12.0,
                structure: "4/4".to_owned(),
                seed: 42,
            },
        };

        let value = serde_json::to_value(&job).expect("serialize layer job");
        assert_eq!(value["engine"], "instrument_layer");
        assert_eq!(
            value["runtime"]["underlay_wav_path"],
            "C:/output/.layer-contract.bed.wav"
        );
        assert_eq!(value["runtime"]["layer_gain_db"], -8.0);
        assert_eq!(value["parameters"]["style_preset"], "warm-underscore");
        assert_eq!(value["parameters"]["bpm"], 92);

        let mut unknown_runtime = value;
        unknown_runtime["runtime"]["command"] = serde_json::json!("not-allowed");
        let error = serde_json::from_value::<EngineWorkerJob>(unknown_runtime)
            .expect_err("unknown layer runtime keys must be rejected");
        assert!(error.to_string().contains("unknown field"));
    }

    #[test]
    fn provider_neutral_sfx_job_freezes_moss_settings_and_rejects_future_fields() {
        let job = EngineWorkerJob::SfxProvider {
            schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
            job_id: "moss-contract".to_owned(),
            output_path: PathBuf::from("C:/output/moss.wav"),
            runtime: SfxProviderRuntime {
                model_root: PathBuf::from("C:/model/moss"),
                verify_model_hashes: true,
                verified_pack_manifest_sha256: "a".repeat(64),
            },
            parameters: SfxProviderParameters {
                prompt: "one dry wooden impact".to_owned(),
                negative_prompt: "music, voice".to_owned(),
                duration_seconds: 2.2,
                seed: 2_026_081_501,
                mastering_profile: timbre_application::SfxMasteringProfile::ImpactHeavy,
            },
            settings: SfxProviderSettings::MossSoundEffectV2 {
                steps: 30,
                cfg_milli: 4_000,
                sigma_shift_milli: 5_000,
                cpu_offload: true,
                max_inference_ms: 3_000,
            },
        };

        let value = serde_json::to_value(&job).expect("serialize provider job");
        assert_eq!(value["engine"], "sfx_provider");
        assert_eq!(value["settings"]["provider_engine"], "moss-soundeffect-v2");
        assert_eq!(value["settings"]["cfg_milli"], 4_000);
        assert_eq!(
            value["runtime"]["verified_pack_manifest_sha256"],
            "a".repeat(64)
        );

        let mut future = value;
        future["settings"]["future"] = serde_json::json!(true);
        let error = serde_json::from_value::<EngineWorkerJob>(future)
            .expect_err("unknown provider settings must be rejected");
        assert!(error.to_string().contains("unknown field"));
    }

    #[test]
    fn provider_neutral_sfx_job_freezes_the_medium_variant_discriminator() {
        let job = EngineWorkerJob::SfxProvider {
            schema_version: ENGINE_WORKER_JOB_SCHEMA_VERSION.to_owned(),
            job_id: "stable-audio-medium-contract".to_owned(),
            output_path: PathBuf::from("C:/output/medium.wav"),
            runtime: SfxProviderRuntime {
                model_root: PathBuf::from("C:/model/stable-audio-medium"),
                verify_model_hashes: true,
                verified_pack_manifest_sha256: "c".repeat(64),
            },
            parameters: SfxProviderParameters {
                prompt: "one isolated science-fiction energy skill".to_owned(),
                negative_prompt: "music, voice".to_owned(),
                duration_seconds: 3.0,
                seed: 42,
                mastering_profile: timbre_application::SfxMasteringProfile::MagicEnergy,
            },
            settings: SfxProviderSettings::StableAudio3 {
                model_variant: StableAudio3ModelVariant::Medium,
                steps: 30,
                cfg_milli: 4_500,
            },
        };

        let value = serde_json::to_value(&job).expect("serialize Medium provider job");
        assert_eq!(value["engine"], "sfx_provider");
        assert_eq!(value["settings"]["provider_engine"], "stable-audio-3");
        assert_eq!(value["settings"]["model_variant"], "medium");

        for invalid in ["Medium", "small_sfx", "large"] {
            let mut changed = value.clone();
            changed["settings"]["model_variant"] = serde_json::json!(invalid);
            serde_json::from_value::<EngineWorkerJob>(changed)
                .expect_err("unknown Stable Audio variant must be rejected");
        }
    }

    #[test]
    fn adapter_collects_progress_and_validates_pcm24_result() {
        let Some(python) = python() else {
            eprintln!("skipping adapter process test: Python is unavailable");
            return;
        };
        let root = temp_root("success");
        let script = root.join("mock.py");
        fs::write(&script, SUCCESS_WORKER).expect("write mock worker");
        let output = root.join("result.wav");
        let adapter = PythonEngineWorkerAdapter;
        let mut stages = Vec::new();
        let result = adapter
            .run(
                request(python, &script, output.clone(), Duration::from_secs(5)),
                &mut |event| stages.push(event.stage),
                &EngineWorkerCancelToken::default(),
            )
            .expect("adapter result");
        assert_eq!(result.output_path, output);
        assert_eq!(result.sample_rate_hz, 48_000);
        assert_eq!(result.sample_width_bits, 24);
        assert!(stages.iter().any(|stage| stage == "mock"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn adapter_rejects_sfx_mastering_profile_or_audit_hash_mismatch() {
        let Some(python) = python() else {
            eprintln!("skipping adapter mastering tamper test: Python is unavailable");
            return;
        };
        for (name, source) in [
            (
                "profile",
                SUCCESS_WORKER.replace(
                    "profile=j['parameters']['mastering_profile']",
                    "profile='magic_energy'",
                ),
            ),
            (
                "audit-hash",
                SUCCESS_WORKER.replace(
                    "audit_sha=hashlib.sha256(open(audit_path,'rb').read()).hexdigest()",
                    "audit_sha='0'*64",
                ),
            ),
            (
                "audit-metrics",
                SUCCESS_WORKER.replace(
                    "open(audit_path,'w',encoding='utf-8').write(json.dumps(audit,sort_keys=True)+'\\n')",
                    "audit['raw_metrics']['body_ratio']=0.5; open(audit_path,'w',encoding='utf-8').write(json.dumps(audit,sort_keys=True)+'\\n')",
                ),
            ),
            (
                "audit-amplification",
                SUCCESS_WORKER.replace(
                    "open(audit_path,'w',encoding='utf-8').write(json.dumps(audit,sort_keys=True)+'\\n')",
                    "audit['actions'][0]['gain_db']=1.0; open(audit_path,'w',encoding='utf-8').write(json.dumps(audit,sort_keys=True)+'\\n')",
                ),
            ),
        ] {
            let root = temp_root(name);
            let script = root.join("mock.py");
            fs::write(&script, source).expect("write tampered mock worker");
            let adapter = PythonEngineWorkerAdapter;
            let error = adapter
                .run(
                    request(
                        python.clone(),
                        &script,
                        root.join("result.wav"),
                        Duration::from_secs(5),
                    ),
                    &mut |_| {},
                    &EngineWorkerCancelToken::default(),
                )
                .expect_err("tampered mastering result must be rejected");
            assert_eq!(error.kind, EngineWorkerErrorKind::InvalidOutput);
            let _ = fs::remove_dir_all(root);
        }
    }

    #[test]
    fn adapter_times_out_running_worker() {
        let Some(python) = python() else {
            eprintln!("skipping adapter timeout test: Python is unavailable");
            return;
        };
        let root = temp_root("timeout");
        let script = root.join("mock.py");
        fs::write(&script, SLEEP_WORKER).expect("write mock worker");
        let adapter = PythonEngineWorkerAdapter;
        let error = adapter
            .run(
                request(
                    python,
                    &script,
                    root.join("result.wav"),
                    Duration::from_millis(100),
                ),
                &mut |_| {},
                &EngineWorkerCancelToken::default(),
            )
            .expect_err("worker should time out");
        assert_eq!(error.kind, EngineWorkerErrorKind::Timeout);
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(windows)]
    #[test]
    fn cancellation_terminates_the_worker_job_tree() {
        let Some(python) = python() else {
            eprintln!("skipping adapter cancellation test: Python is unavailable");
            return;
        };
        let root = temp_root("cancel");
        let script = root.join("mock.py");
        fs::write(&script, TREE_WORKER).expect("write mock worker");
        let output = root.join("result.wav");
        let cancel = EngineWorkerCancelToken::default();
        let trigger = cancel.clone();
        let cancel_thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(700));
            trigger.cancel();
        });
        let adapter = PythonEngineWorkerAdapter;
        let error = adapter
            .run(
                request(python, &script, output.clone(), Duration::from_secs(10)),
                &mut |_| {},
                &cancel,
            )
            .expect_err("worker should cancel");
        cancel_thread.join().expect("cancel thread");
        assert_eq!(error.kind, EngineWorkerErrorKind::Cancelled);

        let pid_path = output.with_extension("pid");
        let pid = fs::read_to_string(&pid_path)
            .expect("grandchild pid")
            .trim()
            .to_owned();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let tasklist = Command::new("tasklist.exe")
                .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
                .output()
                .expect("tasklist");
            let output = String::from_utf8_lossy(&tasklist.stdout);
            if !output.contains(&format!("\"{pid}\"")) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "grandchild {pid} survived Job Object cancellation"
            );
            thread::sleep(Duration::from_millis(50));
        }
        let _ = fs::remove_dir_all(root);
    }

    const SUCCESS_WORKER: &str = r#"
import argparse, hashlib, json, os, shutil, wave
p=argparse.ArgumentParser(); p.add_argument('--job'); a=p.parse_args()
j=json.load(open(a.job, encoding='utf-8')); out=j['output_path']; os.makedirs(os.path.dirname(out), exist_ok=True)
print(json.dumps({'type':'started','job_id':j['job_id']}), flush=True)
print(json.dumps({'type':'progress','job_id':j['job_id'],'progress':0.5,'stage':'mock'}), flush=True)
with wave.open(out, 'wb') as w:
    w.setnchannels(2); w.setsampwidth(3); w.setframerate(48000); w.writeframes(b'\0' * 6 * 480)
stem=os.path.splitext(out)[0]; raw_path=stem+'.raw.wav'; audit_path=stem+'.mastering.json'; shutil.copyfile(out, raw_path)
raw=open(out,'rb').read()
sha=hashlib.sha256(raw).hexdigest(); profile=j['parameters']['mastering_profile']; fingerprint='b'*64
audio={'sample_rate_hz':48000,'channels':2,'sample_width_bits':24,'frames':480,'bytes':len(raw),'sha256':sha}
metrics={'peak_dbfs':-120.0,'rms_dbfs':-120.0,'clip_sample_count':0,'sub_bass_ratio':0.0,'body_ratio':0.0,'presence_ratio':0.0,'harsh_band_ratio':0.0,'harsh_center_hz':2000.0,'dominant_frequency_hz':0.0}
actions=[{'type':'dc_remove_and_highpass','cutoff_hz':25.0},{'type':'lowpass','cutoff_hz':19000.0},{'type':'cosine_squared_fade','fade_in_frames':0,'fade_out_frames':0,'fade_in_ms':0.0,'fade_out_ms':0.0}]
audit={'schema_version':'1.0.0','policy_version':'timbre-sfx-mastering-v1','profile':profile,'profile_fingerprint':fingerprint,'engine':'stable_audio_3','runtime_revision':'mock','model_revision':'mock','request_fingerprint':'c'*64,'raw_file_name':os.path.basename(raw_path),'raw_sha256':sha,'raw_audio':audio,'mastered_file_name':os.path.basename(out),'mastered_sha256':sha,'mastered_audio':audio,'raw_metrics':metrics,'final_metrics':metrics,'actions':actions,'passed':True,'failure_reasons':[]}
open(audit_path,'w',encoding='utf-8').write(json.dumps(audit,sort_keys=True)+'\n'); audit_sha=hashlib.sha256(open(audit_path,'rb').read()).hexdigest()
wire_metrics={'peakDbfs':-120.0,'rmsDbfs':-120.0,'clipSampleCount':0,'subBassRatio':0.0,'bodyRatio':0.0,'presenceRatio':0.0,'harshBandRatio':0.0,'harshCenterHz':2000.0,'dominantFrequencyHz':0.0}
mastering={'policyVersion':'timbre-sfx-mastering-v1','profile':profile,'profileFingerprint':fingerprint,'rawWavPath':raw_path,'rawSha256':sha,'masteredSha256':sha,'auditJsonPath':audit_path,'auditSha256':audit_sha,'rawMetrics':wire_metrics,'finalMetrics':wire_metrics,'actionCount':3,'passed':True}
payload={'engine':'stable_audio_3','output_path':out,'sample_rate_hz':48000,'channels':2,'sample_width_bits':24,'frames':480,'bytes':len(raw),'sha256':sha,'elapsed_seconds':0.01,'initialize_seconds':0.0,'generation_seconds':0.0,'gpu_peak_allocated_bytes':0,'gpu_peak_reserved_bytes':0,'gpu_name':'mock','runtime_revision':'mock','model_revision':'mock','mastering':mastering}
print(json.dumps({'type':'result','job_id':j['job_id'],'payload':json.dumps(payload,separators=(',',':'))}), flush=True)
"#;

    const SLEEP_WORKER: &str = r#"
import argparse, json, time
p=argparse.ArgumentParser(); p.add_argument('--job'); a=p.parse_args(); j=json.load(open(a.job, encoding='utf-8'))
print(json.dumps({'type':'started','job_id':j['job_id']}), flush=True)
time.sleep(60)
"#;

    const TREE_WORKER: &str = r#"
import argparse, json, pathlib, subprocess, sys, time
p=argparse.ArgumentParser(); p.add_argument('--job'); a=p.parse_args(); j=json.load(open(a.job, encoding='utf-8'))
print(json.dumps({'type':'started','job_id':j['job_id']}), flush=True)
time.sleep(0.2)
child=subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])
pathlib.Path(j['output_path']).with_suffix('.pid').write_text(str(child.pid), encoding='utf-8')
time.sleep(60)
"#;
}
