//! FFmpeg render runner with staging, validation and optional two-pass loudness.

use std::{
    ffi::OsString,
    fmt::{Display, Formatter},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::audio_render::{RenderPlan, compile_ffmpeg_args};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderRunPhase {
    Preparing,
    Render,
    LoudnessAnalyze,
    LoudnessApply,
    Ffprobe,
    Promote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfmpegRenderErrorKind {
    InvalidRequest,
    Io,
    DiskFull,
    Cancelled,
    ProcessFailed,
    FfprobeValidation,
    Parse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfmpegRenderError {
    pub kind: FfmpegRenderErrorKind,
    pub phase: RenderRunPhase,
    pub message: String,
}

impl FfmpegRenderError {
    #[must_use]
    pub fn new(
        kind: FfmpegRenderErrorKind,
        phase: RenderRunPhase,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            phase,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn from_io(phase: RenderRunPhase, operation: &str, error: io::Error) -> Self {
        let kind = if is_disk_full(&error) {
            FfmpegRenderErrorKind::DiskFull
        } else {
            FfmpegRenderErrorKind::Io
        };
        Self::new(kind, phase, format!("{operation}: {error}"))
    }

    #[must_use]
    pub fn cancelled(phase: RenderRunPhase) -> Self {
        Self::new(FfmpegRenderErrorKind::Cancelled, phase, "render cancelled")
    }
}

impl Display for FfmpegRenderError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:?} during {:?}: {}",
            self.kind, self.phase, self.message
        )
    }
}

impl std::error::Error for FfmpegRenderError {}

#[derive(Debug, Clone, Default)]
pub struct RenderCancelToken {
    cancelled: Arc<AtomicBool>,
}

impl RenderCancelToken {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLoudnessTarget {
    pub integrated_lufs: f64,
    pub true_peak_db: f64,
    pub loudness_range: f64,
}

impl RenderLoudnessTarget {
    #[must_use]
    pub const fn broadcast_default() -> Self {
        Self {
            integrated_lufs: -23.0,
            true_peak_db: -1.0,
            loudness_range: 7.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FfmpegRenderRequest {
    pub plan: RenderPlan,
    pub ffmpeg_path: PathBuf,
    pub ffprobe_path: PathBuf,
    pub staging_root: PathBuf,
    pub job_id: String,
    pub loudness: Option<RenderLoudnessTarget>,
    pub cancel_token: RenderCancelToken,
    pub replace_output: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMeasurement {
    pub input_i: f64,
    pub input_tp: f64,
    pub input_lra: f64,
    pub input_thresh: f64,
    pub target_offset: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioProbeReport {
    pub codec_name: String,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub duration_frames: u64,
    pub time_base: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FfmpegRenderReport {
    pub output_path: PathBuf,
    pub output_sha256: String,
    pub probe: AudioProbeReport,
    pub loudness: Option<LoudnessMeasurement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderCommandSpec {
    pub phase: RenderRunPhase,
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderCommandOutput {
    pub stdout: String,
    pub stderr: String,
}

pub trait RenderCommandExecutor {
    fn run(
        &mut self,
        command: &RenderCommandSpec,
        cancel_token: &RenderCancelToken,
    ) -> Result<RenderCommandOutput, FfmpegRenderError>;
}

pub struct SystemRenderCommandExecutor;

impl RenderCommandExecutor for SystemRenderCommandExecutor {
    fn run(
        &mut self,
        command: &RenderCommandSpec,
        cancel_token: &RenderCancelToken,
    ) -> Result<RenderCommandOutput, FfmpegRenderError> {
        if cancel_token.is_cancelled() {
            return Err(FfmpegRenderError::cancelled(command.phase));
        }
        let mut child = Command::new(&command.program)
            .args(&command.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                FfmpegRenderError::from_io(command.phase, "spawn render command", error)
            })?;

        loop {
            if cancel_token.is_cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(FfmpegRenderError::cancelled(command.phase));
            }
            if let Some(status) = child.try_wait().map_err(|error| {
                FfmpegRenderError::from_io(command.phase, "poll render command", error)
            })? {
                let stdout = read_child_pipe(child.stdout.take(), command.phase, "stdout")?;
                let stderr = read_child_pipe(child.stderr.take(), command.phase, "stderr")?;
                if !status.success() {
                    return Err(FfmpegRenderError::new(
                        FfmpegRenderErrorKind::ProcessFailed,
                        command.phase,
                        format!("process exited with {status}: {stderr}"),
                    ));
                }
                return Ok(RenderCommandOutput { stdout, stderr });
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}

pub fn run_ffmpeg_render(
    request: FfmpegRenderRequest,
) -> Result<FfmpegRenderReport, FfmpegRenderError> {
    let mut executor = SystemRenderCommandExecutor;
    run_ffmpeg_render_with_executor(request, &mut executor)
}

pub fn run_ffmpeg_render_with_executor<E: RenderCommandExecutor>(
    request: FfmpegRenderRequest,
    executor: &mut E,
) -> Result<FfmpegRenderReport, FfmpegRenderError> {
    validate_request(&request)?;
    let final_output = request.plan.output.path.clone();
    let stage_dir = create_staging_dir(&request.staging_root, &request.job_id)?;
    let result = run_staged_render(request, executor, &stage_dir, &final_output);
    let _ = fs::remove_dir_all(&stage_dir);
    result
}

fn run_staged_render<E: RenderCommandExecutor>(
    request: FfmpegRenderRequest,
    executor: &mut E,
    stage_dir: &Path,
    final_output: &Path,
) -> Result<FfmpegRenderReport, FfmpegRenderError> {
    let raw_output = stage_dir.join("render-raw.wav");
    let loudness_output = stage_dir.join("render-loudness.wav");
    let mut stage_plan = request.plan.clone();
    stage_plan.output.path.clone_from(&raw_output);
    let compiled = compile_ffmpeg_args(&stage_plan).map_err(|error| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Preparing,
            error.to_string(),
        )
    })?;

    let mut render_args = vec![OsString::from("-nostdin")];
    render_args.extend(compiled.args.clone());
    run_checked_command(
        executor,
        RenderCommandSpec {
            phase: RenderRunPhase::Render,
            program: request.ffmpeg_path.clone(),
            args: render_args,
        },
        &request.cancel_token,
    )?;

    let (validated_output, loudness) = if let Some(target) = &request.loudness {
        let analysis = run_loudness_analysis(
            executor,
            &request.ffmpeg_path,
            &raw_output,
            target,
            &request.cancel_token,
        )?;
        run_loudness_apply(
            executor,
            &request.ffmpeg_path,
            &raw_output,
            &loudness_output,
            target,
            &analysis,
            &stage_plan,
            &request.cancel_token,
        )?;
        (loudness_output, Some(analysis))
    } else {
        (raw_output, None)
    };

    let probe = run_ffprobe(
        executor,
        &request.ffprobe_path,
        &validated_output,
        &request.cancel_token,
    )?;
    validate_probe(&probe, &stage_plan, compiled.output_frames)?;
    let staged_hash = sha256_file(&validated_output, RenderRunPhase::Ffprobe)?;
    promote_validated_output(
        &validated_output,
        final_output,
        request.replace_output,
        &request.cancel_token,
    )?;
    let output_sha256 = sha256_file(final_output, RenderRunPhase::Promote)?;
    if output_sha256 != staged_hash {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Promote,
            "promoted output hash differs from validated staging output",
        ));
    }
    Ok(FfmpegRenderReport {
        output_path: final_output.to_owned(),
        output_sha256,
        probe,
        loudness,
    })
}

fn run_loudness_analysis<E: RenderCommandExecutor>(
    executor: &mut E,
    ffmpeg_path: &Path,
    input: &Path,
    target: &RenderLoudnessTarget,
    cancel_token: &RenderCancelToken,
) -> Result<LoudnessMeasurement, FfmpegRenderError> {
    let output = run_checked_command(
        executor,
        RenderCommandSpec {
            phase: RenderRunPhase::LoudnessAnalyze,
            program: ffmpeg_path.to_owned(),
            args: vec![
                OsString::from("-nostdin"),
                OsString::from("-hide_banner"),
                OsString::from("-i"),
                input.as_os_str().to_owned(),
                OsString::from("-af"),
                OsString::from(loudnorm_filter(target, None)),
                OsString::from("-f"),
                OsString::from("null"),
                OsString::from(null_device()),
            ],
        },
        cancel_token,
    )?;
    parse_loudness_measurement(&format!("{}\n{}", output.stdout, output.stderr))
}

#[allow(clippy::too_many_arguments)]
fn run_loudness_apply<E: RenderCommandExecutor>(
    executor: &mut E,
    ffmpeg_path: &Path,
    input: &Path,
    output: &Path,
    target: &RenderLoudnessTarget,
    measurement: &LoudnessMeasurement,
    plan: &RenderPlan,
    cancel_token: &RenderCancelToken,
) -> Result<(), FfmpegRenderError> {
    run_checked_command(
        executor,
        RenderCommandSpec {
            phase: RenderRunPhase::LoudnessApply,
            program: ffmpeg_path.to_owned(),
            args: vec![
                OsString::from("-nostdin"),
                OsString::from("-hide_banner"),
                OsString::from("-loglevel"),
                OsString::from("error"),
                OsString::from("-i"),
                input.as_os_str().to_owned(),
                OsString::from("-af"),
                OsString::from(loudnorm_filter(target, Some(measurement))),
                OsString::from("-c:a"),
                OsString::from(&plan.output.codec),
                OsString::from("-ar"),
                OsString::from(plan.sample_rate_hz.to_string()),
                OsString::from("-ac"),
                OsString::from(plan.channels.to_string()),
                OsString::from("-y"),
                output.as_os_str().to_owned(),
            ],
        },
        cancel_token,
    )?;
    Ok(())
}

fn run_ffprobe<E: RenderCommandExecutor>(
    executor: &mut E,
    ffprobe_path: &Path,
    input: &Path,
    cancel_token: &RenderCancelToken,
) -> Result<AudioProbeReport, FfmpegRenderError> {
    let output = run_checked_command(
        executor,
        RenderCommandSpec {
            phase: RenderRunPhase::Ffprobe,
            program: ffprobe_path.to_owned(),
            args: vec![
                OsString::from("-v"),
                OsString::from("error"),
                OsString::from("-select_streams"),
                OsString::from("a:0"),
                OsString::from("-show_entries"),
                OsString::from("stream=codec_name,sample_rate,channels,duration_ts,time_base"),
                OsString::from("-of"),
                OsString::from("json"),
                input.as_os_str().to_owned(),
            ],
        },
        cancel_token,
    )?;
    parse_probe_report(&output.stdout)
}

fn run_checked_command<E: RenderCommandExecutor>(
    executor: &mut E,
    command: RenderCommandSpec,
    cancel_token: &RenderCancelToken,
) -> Result<RenderCommandOutput, FfmpegRenderError> {
    if cancel_token.is_cancelled() {
        return Err(FfmpegRenderError::cancelled(command.phase));
    }
    let output = executor.run(&command, cancel_token)?;
    if cancel_token.is_cancelled() {
        return Err(FfmpegRenderError::cancelled(command.phase));
    }
    Ok(output)
}

fn validate_request(request: &FfmpegRenderRequest) -> Result<(), FfmpegRenderError> {
    if request.ffmpeg_path.as_os_str().is_empty() {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Preparing,
            "ffmpeg path is empty",
        ));
    }
    if request.ffprobe_path.as_os_str().is_empty() {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Preparing,
            "ffprobe path is empty",
        ));
    }
    if request.staging_root.as_os_str().is_empty() {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Preparing,
            "staging root is empty",
        ));
    }
    if request.job_id.trim().is_empty() {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Preparing,
            "job id is empty",
        ));
    }
    if request.plan.output.path.as_os_str().is_empty() {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Preparing,
            "output path is empty",
        ));
    }
    Ok(())
}

fn create_staging_dir(staging_root: &Path, job_id: &str) -> Result<PathBuf, FfmpegRenderError> {
    fs::create_dir_all(staging_root).map_err(|error| {
        FfmpegRenderError::from_io(RenderRunPhase::Preparing, "create staging root", error)
    })?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let stage_dir = staging_root.join(format!(
        ".render-stage-{}-{}-{nonce}",
        sanitize_job_id(job_id),
        std::process::id()
    ));
    fs::create_dir(&stage_dir).map_err(|error| {
        FfmpegRenderError::from_io(
            RenderRunPhase::Preparing,
            "create render staging dir",
            error,
        )
    })?;
    Ok(stage_dir)
}

fn promote_validated_output(
    staged_output: &Path,
    final_output: &Path,
    replace_output: bool,
    cancel_token: &RenderCancelToken,
) -> Result<(), FfmpegRenderError> {
    if cancel_token.is_cancelled() {
        return Err(FfmpegRenderError::cancelled(RenderRunPhase::Promote));
    }
    let parent = final_output.parent().ok_or_else(|| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::InvalidRequest,
            RenderRunPhase::Promote,
            "output path has no parent directory",
        )
    })?;
    fs::create_dir_all(parent).map_err(|error| {
        FfmpegRenderError::from_io(RenderRunPhase::Promote, "create output parent", error)
    })?;
    let file_name = final_output
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            FfmpegRenderError::new(
                FfmpegRenderErrorKind::InvalidRequest,
                RenderRunPhase::Promote,
                "output path has no file name",
            )
        })?;
    let promote_tmp = parent.join(format!(".{file_name}.promote-{}.tmp", std::process::id()));
    let backup = parent.join(format!(".{file_name}.previous-{}.bak", std::process::id()));
    let _ = fs::remove_file(&promote_tmp);
    let _ = fs::remove_file(&backup);
    fs::copy(staged_output, &promote_tmp).map_err(|error| {
        FfmpegRenderError::from_io(RenderRunPhase::Promote, "copy staged output", error)
    })?;

    if final_output.exists() {
        if !replace_output {
            let _ = fs::remove_file(&promote_tmp);
            return Err(FfmpegRenderError::new(
                FfmpegRenderErrorKind::InvalidRequest,
                RenderRunPhase::Promote,
                "output already exists and replace_output is false",
            ));
        }
        fs::rename(final_output, &backup).map_err(|error| {
            FfmpegRenderError::from_io(RenderRunPhase::Promote, "backup existing output", error)
        })?;
        if let Err(error) = fs::rename(&promote_tmp, final_output) {
            let _ = fs::rename(&backup, final_output);
            return Err(FfmpegRenderError::from_io(
                RenderRunPhase::Promote,
                "promote staged output",
                error,
            ));
        }
        let _ = fs::remove_file(&backup);
    } else {
        fs::rename(&promote_tmp, final_output).map_err(|error| {
            FfmpegRenderError::from_io(RenderRunPhase::Promote, "promote staged output", error)
        })?;
    }
    Ok(())
}

fn validate_probe(
    probe: &AudioProbeReport,
    plan: &RenderPlan,
    expected_frames: u64,
) -> Result<(), FfmpegRenderError> {
    if probe.codec_name != plan.output.codec {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Ffprobe,
            format!(
                "codec mismatch: expected {}, got {}",
                plan.output.codec, probe.codec_name
            ),
        ));
    }
    if probe.sample_rate_hz != plan.sample_rate_hz {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Ffprobe,
            format!(
                "sample rate mismatch: expected {}, got {}",
                plan.sample_rate_hz, probe.sample_rate_hz
            ),
        ));
    }
    if probe.channels != plan.channels {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Ffprobe,
            format!(
                "channel mismatch: expected {}, got {}",
                plan.channels, probe.channels
            ),
        ));
    }
    if probe.duration_frames != expected_frames {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Ffprobe,
            format!(
                "duration mismatch: expected {expected_frames}, got {}",
                probe.duration_frames
            ),
        ));
    }
    if probe.time_base != format!("1/{}", plan.sample_rate_hz) {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Ffprobe,
            format!("time_base mismatch: got {}", probe.time_base),
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
struct FfprobeEnvelope {
    streams: Vec<FfprobeStream>,
}

#[derive(Deserialize)]
struct FfprobeStream {
    codec_name: String,
    sample_rate: String,
    channels: u8,
    duration_ts: serde_json::Value,
    time_base: String,
}

fn parse_probe_report(source: &str) -> Result<AudioProbeReport, FfmpegRenderError> {
    let envelope: FfprobeEnvelope = serde_json::from_str(source).map_err(|error| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::Parse,
            RenderRunPhase::Ffprobe,
            format!("parse ffprobe JSON: {error}"),
        )
    })?;
    let stream = envelope.streams.into_iter().next().ok_or_else(|| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::FfprobeValidation,
            RenderRunPhase::Ffprobe,
            "ffprobe returned no audio streams",
        )
    })?;
    Ok(AudioProbeReport {
        codec_name: stream.codec_name,
        sample_rate_hz: stream.sample_rate.parse().map_err(|error| {
            FfmpegRenderError::new(
                FfmpegRenderErrorKind::Parse,
                RenderRunPhase::Ffprobe,
                format!("parse sample rate: {error}"),
            )
        })?,
        channels: stream.channels,
        duration_frames: parse_u64_json(&stream.duration_ts)?,
        time_base: stream.time_base,
    })
}

#[derive(Deserialize)]
struct LoudnormEnvelope {
    input_i: String,
    input_tp: String,
    input_lra: String,
    input_thresh: String,
    target_offset: String,
}

fn parse_loudness_measurement(source: &str) -> Result<LoudnessMeasurement, FfmpegRenderError> {
    let start = source.find('{').ok_or_else(|| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::Parse,
            RenderRunPhase::LoudnessAnalyze,
            "loudnorm output did not contain JSON",
        )
    })?;
    let end = source.rfind('}').ok_or_else(|| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::Parse,
            RenderRunPhase::LoudnessAnalyze,
            "loudnorm output did not contain a complete JSON object",
        )
    })?;
    let parsed: LoudnormEnvelope = serde_json::from_str(&source[start..=end]).map_err(|error| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::Parse,
            RenderRunPhase::LoudnessAnalyze,
            format!("parse loudnorm JSON: {error}"),
        )
    })?;
    Ok(LoudnessMeasurement {
        input_i: parse_loudness_value(&parsed.input_i, "input_i")?,
        input_tp: parse_loudness_value(&parsed.input_tp, "input_tp")?,
        input_lra: parse_loudness_value(&parsed.input_lra, "input_lra")?,
        input_thresh: parse_loudness_value(&parsed.input_thresh, "input_thresh")?,
        target_offset: parse_loudness_value(&parsed.target_offset, "target_offset")?,
    })
}

fn parse_loudness_value(value: &str, label: &str) -> Result<f64, FfmpegRenderError> {
    let parsed = value.parse::<f64>().map_err(|error| {
        FfmpegRenderError::new(
            FfmpegRenderErrorKind::Parse,
            RenderRunPhase::LoudnessAnalyze,
            format!("parse {label}: {error}"),
        )
    })?;
    if !parsed.is_finite() {
        return Err(FfmpegRenderError::new(
            FfmpegRenderErrorKind::Parse,
            RenderRunPhase::LoudnessAnalyze,
            format!("{label} is not finite"),
        ));
    }
    Ok(parsed)
}

fn parse_u64_json(value: &serde_json::Value) -> Result<u64, FfmpegRenderError> {
    if let Some(number) = value.as_u64() {
        return Ok(number);
    }
    if let Some(text) = value.as_str() {
        return text.parse().map_err(|error| {
            FfmpegRenderError::new(
                FfmpegRenderErrorKind::Parse,
                RenderRunPhase::Ffprobe,
                format!("parse duration_ts: {error}"),
            )
        });
    }
    Err(FfmpegRenderError::new(
        FfmpegRenderErrorKind::Parse,
        RenderRunPhase::Ffprobe,
        "duration_ts is neither integer nor string",
    ))
}

fn loudnorm_filter(
    target: &RenderLoudnessTarget,
    measurement: Option<&LoudnessMeasurement>,
) -> String {
    let mut filter = format!(
        "loudnorm=I={}:TP={}:LRA={}",
        target.integrated_lufs, target.true_peak_db, target.loudness_range
    );
    if let Some(measurement) = measurement {
        filter.push_str(&format!(
            ":measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:offset={}:linear=true",
            measurement.input_i,
            measurement.input_tp,
            measurement.input_lra,
            measurement.input_thresh,
            measurement.target_offset
        ));
    }
    filter.push_str(":print_format=json");
    filter
}

fn sha256_file(path: &Path, phase: RenderRunPhase) -> Result<String, FfmpegRenderError> {
    let mut file = File::open(path)
        .map_err(|error| FfmpegRenderError::from_io(phase, "open file for hash", error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| FfmpegRenderError::from_io(phase, "read file for hash", error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_digest(hasher.finalize()))
}

fn hex_digest(bytes: impl AsRef<[u8]>) -> String {
    let bytes = bytes.as_ref();
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(output, "{byte:02x}").expect("writing to a String cannot fail");
    }
    output
}

fn read_child_pipe<R: Read>(
    pipe: Option<R>,
    phase: RenderRunPhase,
    label: &str,
) -> Result<String, FfmpegRenderError> {
    let Some(mut pipe) = pipe else {
        return Ok(String::new());
    };
    let mut output = String::new();
    pipe.read_to_string(&mut output)
        .map_err(|error| FfmpegRenderError::from_io(phase, label, error))?;
    Ok(output)
}

fn sanitize_job_id(job_id: &str) -> String {
    let sanitized: String = job_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    sanitized.trim_matches('_').to_owned()
}

fn null_device() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

fn is_disk_full(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::WriteZero
    )
}

#[cfg(test)]
mod tests {
    use super::{
        FfmpegRenderError, FfmpegRenderErrorKind, FfmpegRenderRequest, RenderCancelToken,
        RenderCommandExecutor, RenderCommandOutput, RenderCommandSpec, RenderLoudnessTarget,
        RenderRunPhase, run_ffmpeg_render_with_executor,
    };
    use crate::audio_render::{RenderInput, RenderOutput, RenderPlan};
    use std::{
        ffi::OsStr,
        fs,
        io::{self, ErrorKind},
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    static TEST_NONCE: AtomicU64 = AtomicU64::new(0);

    struct FakeExecutor {
        commands: Vec<RenderCommandSpec>,
        cancel_after_render: bool,
        invalid_probe: bool,
        cancel_token: RenderCancelToken,
    }

    impl FakeExecutor {
        fn new(cancel_token: RenderCancelToken) -> Self {
            Self {
                commands: Vec::new(),
                cancel_after_render: false,
                invalid_probe: false,
                cancel_token,
            }
        }
    }

    impl RenderCommandExecutor for FakeExecutor {
        fn run(
            &mut self,
            command: &RenderCommandSpec,
            _cancel_token: &RenderCancelToken,
        ) -> Result<RenderCommandOutput, FfmpegRenderError> {
            self.commands.push(command.clone());
            match command.phase {
                RenderRunPhase::Render => {
                    write_output_arg(command, b"raw render bytes");
                    if self.cancel_after_render {
                        self.cancel_token.cancel();
                    }
                    Ok(RenderCommandOutput {
                        stdout: String::new(),
                        stderr: String::new(),
                    })
                }
                RenderRunPhase::LoudnessAnalyze => Ok(RenderCommandOutput {
                    stdout: String::new(),
                    stderr: r#"{
  "input_i" : "-24.89",
  "input_tp" : "-18.50",
  "input_lra" : "0.00",
  "input_thresh" : "-34.89",
  "target_offset" : "1.89"
}"#
                    .into(),
                }),
                RenderRunPhase::LoudnessApply => {
                    write_output_arg(command, b"loudness render bytes");
                    Ok(RenderCommandOutput {
                        stdout: String::new(),
                        stderr: String::new(),
                    })
                }
                RenderRunPhase::Ffprobe => Ok(RenderCommandOutput {
                    stdout: if self.invalid_probe {
                        probe_json("44100", 1, 96_000)
                    } else {
                        probe_json("48000", 1, 96_000)
                    },
                    stderr: String::new(),
                }),
                phase => Err(FfmpegRenderError::new(
                    FfmpegRenderErrorKind::ProcessFailed,
                    phase,
                    "unexpected fake phase",
                )),
            }
        }
    }

    fn plan(output: PathBuf, input: PathBuf) -> RenderPlan {
        RenderPlan {
            schema_version: 1,
            sample_rate_hz: 48_000,
            channels: 1,
            target_duration_frames: Some(96_000),
            inputs: vec![RenderInput {
                input_id: "clip-a".into(),
                path: input,
                timeline_start_frame: 0,
                source_start_frame: 0,
                source_end_frame: 96_000,
                fade_in_frames: 0,
                fade_out_frames: 0,
                gain_linear: 1.0,
            }],
            output: RenderOutput {
                path: output,
                codec: "pcm_s24le".into(),
            },
        }
    }

    fn request(root: &Path, cancel_token: RenderCancelToken) -> FfmpegRenderRequest {
        FfmpegRenderRequest {
            plan: plan(
                root.join("final").join("rendered.wav"),
                PathBuf::from("input;not-a-command.wav"),
            ),
            ffmpeg_path: PathBuf::from("ffmpeg.exe"),
            ffprobe_path: PathBuf::from("ffprobe.exe"),
            staging_root: root.join("staging"),
            job_id: "job;injection".into(),
            loudness: Some(RenderLoudnessTarget::broadcast_default()),
            cancel_token,
            replace_output: true,
        }
    }

    fn temp_root(name: &str) -> PathBuf {
        let nonce = TEST_NONCE.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "timbre-render-runner-{name}-{}-{nonce}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temp root");
        root
    }

    fn probe_json(sample_rate: &str, channels: u8, duration_frames: u64) -> String {
        format!(
            r#"{{
  "streams": [
    {{
      "codec_name": "pcm_s24le",
      "sample_rate": "{sample_rate}",
      "channels": {channels},
      "duration_ts": {duration_frames},
      "time_base": "1/48000"
    }}
  ]
}}"#
        )
    }

    fn write_output_arg(command: &RenderCommandSpec, bytes: &[u8]) {
        let output = command.args.last().expect("output arg");
        fs::write(PathBuf::from(output), bytes).expect("fake output");
    }

    #[test]
    fn runner_uses_staging_two_pass_loudness_ffprobe_and_promotes_after_validation() {
        let root = temp_root("promote");
        let cancel_token = RenderCancelToken::default();
        let mut executor = FakeExecutor::new(cancel_token.clone());

        let report = run_ffmpeg_render_with_executor(request(&root, cancel_token), &mut executor)
            .expect("render report");

        assert!(report.output_path.exists());
        assert_eq!(
            fs::read(&report.output_path).expect("output"),
            b"loudness render bytes"
        );
        assert!(report.loudness.is_some());
        assert_eq!(report.probe.duration_frames, 96_000);
        assert_eq!(
            executor
                .commands
                .iter()
                .map(|command| command.phase)
                .collect::<Vec<_>>(),
            vec![
                RenderRunPhase::Render,
                RenderRunPhase::LoudnessAnalyze,
                RenderRunPhase::LoudnessApply,
                RenderRunPhase::Ffprobe
            ]
        );
        let render_command = &executor.commands[0];
        assert!(
            render_command
                .args
                .iter()
                .any(|arg| arg == OsStr::new("-i"))
        );
        assert!(
            render_command
                .args
                .iter()
                .any(|arg| arg == OsStr::new("input;not-a-command.wav"))
        );
        assert!(
            render_command
                .args
                .iter()
                .all(|arg| !arg.to_string_lossy().contains("not-a-command;"))
        );
    }

    #[test]
    fn ffprobe_failure_never_promotes_staged_output() {
        let root = temp_root("invalid-probe");
        let cancel_token = RenderCancelToken::default();
        let mut executor = FakeExecutor::new(cancel_token.clone());
        executor.invalid_probe = true;
        let output = root.join("final").join("rendered.wav");

        let error = run_ffmpeg_render_with_executor(request(&root, cancel_token), &mut executor)
            .expect_err("ffprobe should fail");

        assert_eq!(error.kind, FfmpegRenderErrorKind::FfprobeValidation);
        assert_eq!(error.phase, RenderRunPhase::Ffprobe);
        assert!(!output.exists());
    }

    #[test]
    fn cancellation_before_validation_stops_and_does_not_promote() {
        let root = temp_root("cancel");
        let cancel_token = RenderCancelToken::default();
        let mut executor = FakeExecutor::new(cancel_token.clone());
        executor.cancel_after_render = true;
        let output = root.join("final").join("rendered.wav");

        let error = run_ffmpeg_render_with_executor(request(&root, cancel_token), &mut executor)
            .expect_err("render should cancel");

        assert_eq!(error.kind, FfmpegRenderErrorKind::Cancelled);
        assert_eq!(error.phase, RenderRunPhase::Render);
        assert!(!output.exists());
    }

    #[test]
    fn storage_full_errors_are_classified_as_disk_full() {
        let error = FfmpegRenderError::from_io(
            RenderRunPhase::Promote,
            "copy staged output",
            io::Error::from(ErrorKind::StorageFull),
        );
        assert_eq!(error.kind, FfmpegRenderErrorKind::DiskFull);
    }
}
