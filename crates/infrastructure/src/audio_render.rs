//! Validated compilation from a tool-independent render plan to `FFmpeg` argv.

use std::{
    cmp::{max, min},
    collections::HashSet,
    ffi::OsString,
    fmt::{Display, Formatter, Write as _},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const RENDER_PLAN_SCHEMA_VERSION: u8 = 1;
pub const RENDER_PLAN_BUILDER_VERSION: u32 = 1;
pub const RENDER_NODE_CACHE_ALGORITHM_VERSION: u32 = 1;
pub const RENDER_SAMPLE_RATE_HZ: u32 = 48_000;
pub const MIN_GAIN_DB: f64 = -120.0;
pub const MAX_GAIN_DB: f64 = 24.0;
const MAX_GAIN_LINEAR: f64 = 15.848_931_924_611_133;

/// A minimal render contract used to contain the `FFmpeg` integration risk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderPlan {
    pub schema_version: u8,
    pub sample_rate_hz: u32,
    pub channels: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_duration_frames: Option<u64>,
    pub inputs: Vec<RenderInput>,
    pub output: RenderOutput,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderInput {
    pub input_id: String,
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub timeline_start_frame: u64,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderOutput {
    pub path: PathBuf,
    pub codec: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderToolFingerprint {
    pub ffmpeg_version: String,
    pub builder_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderTargetRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderClipSource {
    pub asset_id: String,
    pub track_id: String,
    pub clip_id: String,
    pub track_index: u32,
    pub clip_index: u32,
    pub path: PathBuf,
    pub media_sha256: String,
    pub timeline_start_frame: u64,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderPlanBuildRequest {
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub target: RenderTargetRange,
    pub clips: Vec<RenderClipSource>,
    pub output: RenderOutput,
    pub tool_fingerprint: RenderToolFingerprint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderNodeCacheKey {
    pub node_id: String,
    pub cache_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltRenderPlan {
    pub plan: RenderPlan,
    pub plan_cache_key: String,
    pub node_cache_keys: Vec<RenderNodeCacheKey>,
    pub tool_fingerprint: RenderToolFingerprint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledFfmpegArgs {
    pub args: Vec<OsString>,
    pub filter_graph: String,
    pub output_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderPlanError(String);

impl Display for RenderPlanError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RenderPlanError {}

impl RenderToolFingerprint {
    #[must_use]
    pub fn new(ffmpeg_version: impl Into<String>) -> Self {
        Self {
            ffmpeg_version: ffmpeg_version.into(),
            builder_version: RENDER_PLAN_BUILDER_VERSION,
        }
    }
}

impl RenderTargetRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, RenderPlanError> {
        let target = Self {
            start_frame,
            end_frame,
        };
        validate_target_range(&target)?;
        Ok(target)
    }

    #[must_use]
    pub const fn duration_frames(&self) -> u64 {
        self.end_frame - self.start_frame
    }
}

struct PreparedRenderClip {
    source: RenderClipSource,
    media_sha256: String,
    input: RenderInput,
    gain_milli_db: i64,
}

#[derive(Serialize)]
struct ClipNodeCacheShape<'a> {
    algorithm_version: u32,
    node_kind: &'static str,
    media_sha256: &'a str,
    source_start_frame: u64,
    source_end_frame: u64,
    fade_in_frames: u64,
    fade_out_frames: u64,
    gain_milli_db: i64,
    sample_rate_hz: u32,
    channels: u8,
    tool_fingerprint: &'a RenderToolFingerprint,
}

#[derive(Serialize)]
struct MixPlacementShape {
    track_index: u32,
    clip_index: u32,
    timeline_start_frame: u64,
    clip_node_key: String,
}

#[derive(Serialize)]
struct MixNodeCacheShape<'a> {
    algorithm_version: u32,
    node_kind: &'static str,
    target: &'a RenderTargetRange,
    sample_rate_hz: u32,
    channels: u8,
    output_codec: &'a str,
    placements: Vec<MixPlacementShape>,
    tool_fingerprint: &'a RenderToolFingerprint,
}

#[derive(Serialize)]
struct PlanCacheShape<'a> {
    algorithm_version: u32,
    node_kind: &'static str,
    plan: &'a RenderPlan,
    mix_node_key: &'a str,
    output_path: String,
    tool_fingerprint: &'a RenderToolFingerprint,
}

/// Builds a deterministic, tool-independent render plan and cache keys from timeline clips.
///
/// # Errors
///
/// Returns an error when the request violates the 48 kHz render contract, contains invalid
/// source hashes/ranges/fades/gains, has no clip overlap with the target, or compiles to an
/// invalid `RenderPlan`.
pub fn build_render_plan(
    request: RenderPlanBuildRequest,
) -> Result<BuiltRenderPlan, RenderPlanError> {
    validate_audio_contract(request.sample_rate_hz, request.channels)?;
    validate_target_range(&request.target)?;
    validate_tool_fingerprint(&request.tool_fingerprint)?;
    if request.clips.is_empty() {
        return Err(RenderPlanError("RenderPlan builder requires clips".into()));
    }

    let mut prepared = Vec::with_capacity(request.clips.len());
    for clip in request.clips {
        if let Some(prepared_clip) = prepare_clip_for_target(clip, &request.target)? {
            prepared.push(prepared_clip);
        }
    }
    if prepared.is_empty() {
        return Err(RenderPlanError(
            "no render clips overlap the target range".into(),
        ));
    }

    prepared.sort_by(|left, right| {
        (
            left.input.timeline_start_frame,
            left.source.track_index,
            left.source.clip_index,
            &left.source.track_id,
            &left.source.clip_id,
        )
            .cmp(&(
                right.input.timeline_start_frame,
                right.source.track_index,
                right.source.clip_index,
                &right.source.track_id,
                &right.source.clip_id,
            ))
    });

    let mut node_cache_keys = Vec::with_capacity(prepared.len() + 1);
    let mut placements = Vec::with_capacity(prepared.len());
    for clip in &prepared {
        let clip_key = hash_canonical(&ClipNodeCacheShape {
            algorithm_version: RENDER_NODE_CACHE_ALGORITHM_VERSION,
            node_kind: "clip",
            media_sha256: &clip.media_sha256,
            source_start_frame: clip.input.source_start_frame,
            source_end_frame: clip.input.source_end_frame,
            fade_in_frames: clip.input.fade_in_frames,
            fade_out_frames: clip.input.fade_out_frames,
            gain_milli_db: clip.gain_milli_db,
            sample_rate_hz: request.sample_rate_hz,
            channels: request.channels,
            tool_fingerprint: &request.tool_fingerprint,
        })?;
        node_cache_keys.push(RenderNodeCacheKey {
            node_id: format!("clip:{}", clip.source.clip_id),
            cache_key: clip_key.clone(),
        });
        placements.push(MixPlacementShape {
            track_index: clip.source.track_index,
            clip_index: clip.source.clip_index,
            timeline_start_frame: clip.input.timeline_start_frame,
            clip_node_key: clip_key,
        });
    }

    let mix_node_key = hash_canonical(&MixNodeCacheShape {
        algorithm_version: RENDER_NODE_CACHE_ALGORITHM_VERSION,
        node_kind: "mix",
        target: &request.target,
        sample_rate_hz: request.sample_rate_hz,
        channels: request.channels,
        output_codec: &request.output.codec,
        placements,
        tool_fingerprint: &request.tool_fingerprint,
    })?;
    node_cache_keys.push(RenderNodeCacheKey {
        node_id: "mix:target".into(),
        cache_key: mix_node_key.clone(),
    });

    let plan = RenderPlan {
        schema_version: RENDER_PLAN_SCHEMA_VERSION,
        sample_rate_hz: request.sample_rate_hz,
        channels: request.channels,
        target_duration_frames: Some(request.target.duration_frames()),
        inputs: prepared.into_iter().map(|clip| clip.input).collect(),
        output: request.output,
    };
    compile_ffmpeg_args(&plan)?;

    let plan_cache_key = hash_canonical(&PlanCacheShape {
        algorithm_version: RENDER_NODE_CACHE_ALGORITHM_VERSION,
        node_kind: "plan",
        output_path: plan.output.path.to_string_lossy().into_owned(),
        plan: &plan,
        mix_node_key: &mix_node_key,
        tool_fingerprint: &request.tool_fingerprint,
    })?;

    Ok(BuiltRenderPlan {
        plan,
        plan_cache_key,
        node_cache_keys,
        tool_fingerprint: request.tool_fingerprint,
    })
}

fn prepare_clip_for_target(
    source: RenderClipSource,
    target: &RenderTargetRange,
) -> Result<Option<PreparedRenderClip>, RenderPlanError> {
    validate_non_empty("asset_id", &source.asset_id)?;
    validate_non_empty("track_id", &source.track_id)?;
    validate_non_empty("clip_id", &source.clip_id)?;
    if source.source_end_frame <= source.source_start_frame {
        return Err(RenderPlanError(format!(
            "clip {} has an empty source range",
            source.clip_id
        )));
    }
    if !source.gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&source.gain_db) {
        return Err(RenderPlanError(format!(
            "clip {} gain is invalid",
            source.clip_id
        )));
    }

    let media_sha256 = normalize_sha256(&source.media_sha256)?;
    let source_duration = source.source_end_frame - source.source_start_frame;
    let clip_timeline_end = source
        .timeline_start_frame
        .checked_add(source_duration)
        .ok_or_else(|| {
            RenderPlanError(format!("clip {} timeline range overflows", source.clip_id))
        })?;
    let combined_fades = source
        .fade_in_frames
        .checked_add(source.fade_out_frames)
        .ok_or_else(|| RenderPlanError(format!("clip {} fades overflow", source.clip_id)))?;
    if combined_fades > source_duration {
        return Err(RenderPlanError(format!(
            "clip {} fades exceed its source range",
            source.clip_id
        )));
    }

    let overlap_start = max(target.start_frame, source.timeline_start_frame);
    let overlap_end = min(target.end_frame, clip_timeline_end);
    if overlap_start >= overlap_end {
        return Ok(None);
    }

    let leading_trim_frames = overlap_start - source.timeline_start_frame;
    let trailing_trim_frames = clip_timeline_end - overlap_end;
    let overlap_duration = overlap_end - overlap_start;
    let source_start_frame = source
        .source_start_frame
        .checked_add(leading_trim_frames)
        .ok_or_else(|| {
            RenderPlanError(format!("clip {} source range overflows", source.clip_id))
        })?;
    let source_end_frame = source_start_frame
        .checked_add(overlap_duration)
        .ok_or_else(|| {
            RenderPlanError(format!("clip {} source range overflows", source.clip_id))
        })?;
    let fade_in_frames = source
        .fade_in_frames
        .saturating_sub(leading_trim_frames)
        .min(overlap_duration);
    let fade_out_frames = source
        .fade_out_frames
        .saturating_sub(trailing_trim_frames)
        .min(overlap_duration - fade_in_frames);

    let input = RenderInput {
        input_id: render_input_id(&source),
        path: source.path.clone(),
        timeline_start_frame: overlap_start - target.start_frame,
        source_start_frame,
        source_end_frame,
        fade_in_frames,
        fade_out_frames,
        gain_linear: gain_db_to_linear(source.gain_db),
    };
    let gain_milli_db = (source.gain_db * 1_000.0).round() as i64;
    Ok(Some(PreparedRenderClip {
        source,
        media_sha256,
        input,
        gain_milli_db,
    }))
}

fn validate_audio_contract(sample_rate_hz: u32, channels: u8) -> Result<(), RenderPlanError> {
    if sample_rate_hz != RENDER_SAMPLE_RATE_HZ {
        return Err(RenderPlanError("sample rate must be 48000 Hz".into()));
    }
    if !matches!(channels, 1 | 2) {
        return Err(RenderPlanError("channels must be mono or stereo".into()));
    }
    Ok(())
}

fn validate_target_range(target: &RenderTargetRange) -> Result<(), RenderPlanError> {
    if target.end_frame <= target.start_frame {
        return Err(RenderPlanError(
            "target range must contain at least one frame".into(),
        ));
    }
    Ok(())
}

fn validate_tool_fingerprint(tool: &RenderToolFingerprint) -> Result<(), RenderPlanError> {
    if tool.ffmpeg_version.trim().is_empty() {
        return Err(RenderPlanError(
            "FFmpeg version fingerprint is empty".into(),
        ));
    }
    if tool.builder_version == 0 {
        return Err(RenderPlanError(
            "RenderPlan builder version must be non-zero".into(),
        ));
    }
    Ok(())
}

fn validate_non_empty(label: &str, value: &str) -> Result<(), RenderPlanError> {
    if value.trim().is_empty() {
        return Err(RenderPlanError(format!("{label} is empty")));
    }
    Ok(())
}

fn normalize_sha256(value: &str) -> Result<String, RenderPlanError> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.len() != 64
        || !normalized
            .as_bytes()
            .iter()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(RenderPlanError("media_sha256 must be 64 hex chars".into()));
    }
    Ok(normalized)
}

fn render_input_id(source: &RenderClipSource) -> String {
    format!(
        "track-{:04}-clip-{:04}-{}",
        source.track_index, source.clip_index, source.clip_id
    )
}

fn gain_db_to_linear(gain_db: f64) -> f64 {
    10_f64.powf(gain_db / 20.0)
}

fn hash_canonical<T: Serialize>(value: &T) -> Result<String, RenderPlanError> {
    let bytes = serde_json::to_vec(value).map_err(|error| {
        RenderPlanError(format!(
            "failed to serialize render cache key material: {error}"
        ))
    })?;
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(64);
    for byte in digest {
        write!(output, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Ok(output)
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// Compiles validated numeric operations and keeps user-controlled paths out of the filter graph.
///
/// # Errors
///
/// Returns an error when the schema, audio contract, source ranges, fades, gains, IDs or paths
/// violate the render contract.
pub fn compile_ffmpeg_args(plan: &RenderPlan) -> Result<CompiledFfmpegArgs, RenderPlanError> {
    validate_plan_header(plan)?;
    let mut ids = HashSet::new();
    let uses_timeline_offsets = plan
        .inputs
        .iter()
        .any(|input| input.timeline_start_frame > 0);
    let mut dynamic_output_frames = if uses_timeline_offsets { 0 } else { u64::MAX };
    let mut filter_parts = Vec::with_capacity(plan.inputs.len() + 1);
    let mut args = vec![
        OsString::from("-hide_banner"),
        OsString::from("-loglevel"),
        OsString::from("error"),
    ];

    for (index, input) in plan.inputs.iter().enumerate() {
        let (chain, length) = compile_input(index, input, &mut ids)?;
        let input_end_frame = input
            .timeline_start_frame
            .checked_add(length)
            .ok_or_else(|| {
                RenderPlanError(format!("input {} timeline range overflows", input.input_id))
            })?;
        if uses_timeline_offsets {
            dynamic_output_frames = dynamic_output_frames.max(input_end_frame);
        } else {
            dynamic_output_frames = dynamic_output_frames.min(length);
        }
        args.push(OsString::from("-i"));
        args.push(input.path.as_os_str().to_owned());
        filter_parts.push(chain);
    }
    filter_parts.push(compile_mix_filter(
        plan.inputs.len(),
        plan.sample_rate_hz,
        uses_timeline_offsets,
        plan.target_duration_frames,
    ));
    let filter_graph = filter_parts.join(";");
    args.extend(output_args(plan, &filter_graph));
    let output_frames = plan.target_duration_frames.unwrap_or(dynamic_output_frames);

    Ok(CompiledFfmpegArgs {
        args,
        filter_graph,
        output_frames,
    })
}

fn validate_plan_header(plan: &RenderPlan) -> Result<(), RenderPlanError> {
    if plan.schema_version != 1 {
        return Err(RenderPlanError(
            "unsupported RenderPlan schema version".into(),
        ));
    }
    validate_audio_contract(plan.sample_rate_hz, plan.channels)?;
    if plan.inputs.is_empty() || plan.inputs.len() > 32 {
        return Err(RenderPlanError("RenderPlan requires 1 to 32 inputs".into()));
    }
    if matches!(plan.target_duration_frames, Some(0)) {
        return Err(RenderPlanError(
            "target duration must contain at least one frame".into(),
        ));
    }
    if plan.output.codec != "pcm_s24le" {
        return Err(RenderPlanError(
            "render output codec must be pcm_s24le".into(),
        ));
    }
    if plan.output.path.as_os_str().is_empty() {
        return Err(RenderPlanError("output path is empty".into()));
    }
    Ok(())
}

fn compile_input(
    index: usize,
    input: &RenderInput,
    ids: &mut HashSet<String>,
) -> Result<(String, u64), RenderPlanError> {
    if input.input_id.is_empty() || !ids.insert(input.input_id.clone()) {
        return Err(RenderPlanError(
            "input IDs must be non-empty and unique".into(),
        ));
    }
    if input.path.as_os_str().is_empty() {
        return Err(RenderPlanError(format!(
            "input {} path is empty",
            input.input_id
        )));
    }
    if input.source_end_frame <= input.source_start_frame {
        return Err(RenderPlanError(format!(
            "input {} has an empty source range",
            input.input_id
        )));
    }
    if !input.gain_linear.is_finite() || !(0.0..=MAX_GAIN_LINEAR).contains(&input.gain_linear) {
        return Err(RenderPlanError(format!(
            "input {} gain is invalid",
            input.input_id
        )));
    }
    let length = input.source_end_frame - input.source_start_frame;
    let combined_fades = input
        .fade_in_frames
        .checked_add(input.fade_out_frames)
        .ok_or_else(|| RenderPlanError(format!("input {} fades overflow", input.input_id)))?;
    if combined_fades > length {
        return Err(RenderPlanError(format!(
            "input {} fades exceed its trimmed length",
            input.input_id
        )));
    }

    let mut chain = format!(
        "[{index}:a]atrim=start_sample={}:end_sample={},asetpts=PTS-STARTPTS",
        input.source_start_frame, input.source_end_frame
    );
    if input.fade_in_frames > 0 {
        write!(
            chain,
            ",afade=t=in:start_sample=0:nb_samples={}",
            input.fade_in_frames
        )
        .expect("writing to a String cannot fail");
    }
    if input.fade_out_frames > 0 {
        write!(
            chain,
            ",afade=t=out:start_sample={}:nb_samples={}",
            length - input.fade_out_frames,
            input.fade_out_frames
        )
        .expect("writing to a String cannot fail");
    }
    if input.timeline_start_frame > 0 {
        write!(chain, ",adelay={}S:all=1", input.timeline_start_frame)
            .expect("writing to a String cannot fail");
    }
    write!(chain, ",volume={:.12}[a{index}]", input.gain_linear)
        .expect("writing to a String cannot fail");
    Ok((chain, length))
}

fn compile_mix_filter(
    input_count: usize,
    sample_rate_hz: u32,
    uses_timeline_offsets: bool,
    target_duration_frames: Option<u64>,
) -> String {
    let labels = (0..input_count).fold(String::new(), |mut labels, index| {
        write!(labels, "[a{index}]").expect("writing to a String cannot fail");
        labels
    });
    let mut filter = if input_count == 1 {
        labels
    } else {
        let duration = if uses_timeline_offsets || target_duration_frames.is_some() {
            "longest"
        } else {
            "shortest"
        };
        format!("{labels}amix=inputs={input_count}:duration={duration}:normalize=0")
    };
    if let Some(target_duration_frames) = target_duration_frames {
        append_filter_stage(
            &mut filter,
            &format!("apad=whole_len={target_duration_frames}"),
        );
        append_filter_stage(
            &mut filter,
            &format!("atrim=start_sample=0:end_sample={target_duration_frames}"),
        );
        append_filter_stage(&mut filter, "asetpts=PTS-STARTPTS");
    }
    append_filter_stage(&mut filter, &format!("aresample={sample_rate_hz}[out]"));
    filter
}

fn append_filter_stage(filter: &mut String, stage: &str) {
    if !filter.ends_with(']') {
        filter.push(',');
    }
    filter.push_str(stage);
}

fn output_args(plan: &RenderPlan, filter_graph: &str) -> [OsString; 12] {
    [
        OsString::from("-filter_complex"),
        OsString::from(filter_graph),
        OsString::from("-map"),
        OsString::from("[out]"),
        OsString::from("-c:a"),
        OsString::from(&plan.output.codec),
        OsString::from("-ar"),
        OsString::from(plan.sample_rate_hz.to_string()),
        OsString::from("-ac"),
        OsString::from(plan.channels.to_string()),
        OsString::from("-y"),
        plan.output.path.as_os_str().to_owned(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{
        BuiltRenderPlan, RenderClipSource, RenderInput, RenderOutput, RenderPlan,
        RenderPlanBuildRequest, RenderTargetRange, RenderToolFingerprint, build_render_plan,
        compile_ffmpeg_args,
    };
    use std::path::PathBuf;

    fn plan() -> RenderPlan {
        RenderPlan {
            schema_version: 1,
            sample_rate_hz: 48_000,
            channels: 1,
            target_duration_frames: None,
            inputs: vec![RenderInput {
                input_id: "tone-a".into(),
                path: PathBuf::from("音频 source;not-a-command.wav"),
                timeline_start_frame: 0,
                source_start_frame: 4_800,
                source_end_frame: 43_200,
                fade_in_frames: 2_400,
                fade_out_frames: 2_400,
                gain_linear: 0.5,
            }],
            output: RenderOutput {
                path: PathBuf::from("rendered.wav"),
                codec: "pcm_s24le".into(),
            },
        }
    }

    fn render_clip(
        clip_id: &str,
        track_index: u32,
        clip_index: u32,
        timeline_start_frame: u64,
        media_sha256: &str,
    ) -> RenderClipSource {
        RenderClipSource {
            asset_id: format!("asset-{clip_id}"),
            track_id: format!("track-{track_index}"),
            clip_id: clip_id.into(),
            track_index,
            clip_index,
            path: PathBuf::from(format!("{clip_id}.wav")),
            media_sha256: media_sha256.into(),
            timeline_start_frame,
            source_start_frame: 0,
            source_end_frame: 48_000,
            fade_in_frames: 1_200,
            fade_out_frames: 1_200,
            gain_db: -6.0,
        }
    }

    fn build_request(clips: Vec<RenderClipSource>) -> RenderPlanBuildRequest {
        RenderPlanBuildRequest {
            sample_rate_hz: 48_000,
            channels: 1,
            target: RenderTargetRange::new(0, 96_000).expect("target"),
            clips,
            output: RenderOutput {
                path: PathBuf::from("rendered.wav"),
                codec: "pcm_s24le".into(),
            },
            tool_fingerprint: RenderToolFingerprint::new("ffmpeg n6.1-test"),
        }
    }

    fn build(clips: Vec<RenderClipSource>) -> BuiltRenderPlan {
        build_render_plan(build_request(clips)).expect("built render plan")
    }

    fn cache_key<'a>(built: &'a BuiltRenderPlan, node_id: &str) -> &'a str {
        built
            .node_cache_keys
            .iter()
            .find(|node| node.node_id == node_id)
            .expect("node key")
            .cache_key
            .as_str()
    }

    #[test]
    fn builder_is_deterministic_when_input_clip_order_changes() {
        let clip_a = render_clip(
            "clip-a",
            0,
            0,
            0,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        let clip_b = render_clip(
            "clip-b",
            1,
            0,
            24_000,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        );

        let first = build(vec![clip_b.clone(), clip_a.clone()]);
        let second = build(vec![clip_a, clip_b]);

        assert_eq!(first.plan, second.plan);
        assert_eq!(first.plan_cache_key, second.plan_cache_key);
        assert_eq!(first.node_cache_keys, second.node_cache_keys);
        assert_eq!(first.plan.inputs[0].input_id, "track-0000-clip-0000-clip-a");
        assert_eq!(first.plan.inputs[1].input_id, "track-0001-clip-0000-clip-b");
    }

    #[test]
    fn tool_or_builder_version_changes_invalidate_cache_keys() {
        let clip = render_clip(
            "clip-a",
            0,
            0,
            0,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        let mut request = build_request(vec![clip.clone()]);
        let base = build_render_plan(request.clone()).expect("base");

        request.tool_fingerprint.ffmpeg_version = "ffmpeg n7.0-test".into();
        let ffmpeg_changed = build_render_plan(request.clone()).expect("ffmpeg changed");
        assert_ne!(base.plan_cache_key, ffmpeg_changed.plan_cache_key);
        assert_ne!(
            cache_key(&base, "clip:clip-a"),
            cache_key(&ffmpeg_changed, "clip:clip-a")
        );
        assert_ne!(
            cache_key(&base, "mix:target"),
            cache_key(&ffmpeg_changed, "mix:target")
        );

        request.tool_fingerprint.ffmpeg_version = "ffmpeg n6.1-test".into();
        request.tool_fingerprint.builder_version += 1;
        let builder_changed = build_render_plan(request).expect("builder changed");
        assert_ne!(base.plan_cache_key, builder_changed.plan_cache_key);
        assert_ne!(
            cache_key(&base, "clip:clip-a"),
            cache_key(&builder_changed, "clip:clip-a")
        );
    }

    #[test]
    fn changing_one_clip_invalidates_only_that_clip_node_and_downstream_mix() {
        let clip_a = render_clip(
            "clip-a",
            0,
            0,
            0,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        let clip_b = render_clip(
            "clip-b",
            1,
            0,
            24_000,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        );
        let base = build(vec![clip_a.clone(), clip_b.clone()]);

        let mut changed_clip_b = clip_b;
        changed_clip_b.gain_db = -3.0;
        let changed = build(vec![clip_a, changed_clip_b]);

        assert_eq!(
            cache_key(&base, "clip:clip-a"),
            cache_key(&changed, "clip:clip-a")
        );
        assert_ne!(
            cache_key(&base, "clip:clip-b"),
            cache_key(&changed, "clip:clip-b")
        );
        assert_ne!(
            cache_key(&base, "mix:target"),
            cache_key(&changed, "mix:target")
        );
        assert_ne!(base.plan_cache_key, changed.plan_cache_key);
    }

    #[test]
    fn builder_crops_to_target_and_compiles_timeline_offsets() {
        let mut early_clip = render_clip(
            "clip-a",
            0,
            0,
            0,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        early_clip.source_start_frame = 1_000;
        early_clip.source_end_frame = 50_000;
        early_clip.fade_in_frames = 12_000;
        early_clip.fade_out_frames = 12_000;
        early_clip.gain_db = 24.0;

        let request = RenderPlanBuildRequest {
            target: RenderTargetRange::new(10_000, 40_000).expect("target"),
            ..build_request(vec![early_clip])
        };
        let built = build_render_plan(request).expect("cropped render plan");
        let input = &built.plan.inputs[0];
        assert_eq!(built.plan.target_duration_frames, Some(30_000));
        assert_eq!(input.timeline_start_frame, 0);
        assert_eq!(input.source_start_frame, 11_000);
        assert_eq!(input.source_end_frame, 41_000);
        assert_eq!(input.fade_in_frames, 2_000);
        assert_eq!(input.fade_out_frames, 3_000);
        assert!((input.gain_linear - 15.848_931_924_611_133).abs() < 0.000_000_000_001);

        let offset_clip = render_clip(
            "clip-b",
            0,
            1,
            20_000,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        );
        let offset_built = build(vec![offset_clip]);
        let compiled = compile_ffmpeg_args(&offset_built.plan).expect("compiled offset plan");
        assert_eq!(compiled.output_frames, 96_000);
        assert!(compiled.filter_graph.contains("adelay=20000S:all=1"));
        assert!(compiled.filter_graph.contains("apad=whole_len=96000"));
    }

    #[test]
    fn paths_are_argv_values_and_never_enter_the_filter_graph() {
        let compiled = compile_ffmpeg_args(&plan()).expect("valid plan");
        assert_eq!(compiled.output_frames, 38_400);
        assert!(!compiled.filter_graph.contains("音频"));
        assert!(!compiled.filter_graph.contains("not-a-command"));
        assert!(
            compiled
                .args
                .iter()
                .any(|arg| arg == "音频 source;not-a-command.wav")
        );
    }

    #[test]
    fn floating_or_overlapping_time_is_impossible_and_empty_ranges_fail() {
        let mut invalid = plan();
        invalid.inputs[0].source_end_frame = invalid.inputs[0].source_start_frame;
        assert!(compile_ffmpeg_args(&invalid).is_err());
    }

    #[test]
    fn fades_cannot_exceed_the_trimmed_range() {
        let mut invalid = plan();
        invalid.inputs[0].fade_in_frames = 30_000;
        invalid.inputs[0].fade_out_frames = 30_000;
        assert!(compile_ffmpeg_args(&invalid).is_err());
    }
}
