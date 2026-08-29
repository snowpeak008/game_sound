import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const TASK_ID = "PX-073";
const DEFAULT_VOCAL_SCREENING = ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json";
const DEFAULT_INSTRUMENTAL_SCREENING = ".project-evidence/tests/PX-051-instrumental-batch-screening/screening-report.json";
const DEFAULT_INSTRUMENTAL_REPAIR = ".project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json";
const DEFAULT_SFX_BATCH = ".project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json";
const DEFAULT_ENCODING_REPORT = ".project-evidence/tests/PX-071-acestep-lyrics-encoding/lyrics-encoding-report.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-073-music-representative-quality-pack";
const SCORE_FIELDS = Object.freeze([
  "overall_music_quality_1_to_5",
  "musical_idea_1_to_5",
  "rhythm_and_motion_1_to_5",
  "timbre_and_mix_1_to_5",
  "structure_development_1_to_5",
  "emotion_or_scene_match_1_to_5"
]);

export async function buildPx073MusicRepresentativeQualityPack({
  projectRoot = REPO_ROOT,
  vocalScreeningPath = DEFAULT_VOCAL_SCREENING,
  instrumentalScreeningPath = DEFAULT_INSTRUMENTAL_SCREENING,
  instrumentalRepairPath = DEFAULT_INSTRUMENTAL_REPAIR,
  sfxBatchPath = DEFAULT_SFX_BATCH,
  encodingReportPath = DEFAULT_ENCODING_REPORT,
  outputDir = DEFAULT_OUTPUT,
  targetVocalCount = 3,
  targetInstrumentalCount = 3,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const outputRoot = resolveInput(root, outputDir);
  await mkdir(outputRoot, { recursive: true });

  const vocalScreening = await readJsonWithHash(resolveInput(root, vocalScreeningPath));
  const instrumentalScreening = await readJsonWithHash(resolveInput(root, instrumentalScreeningPath));
  const instrumentalRepair = await readJsonWithHash(resolveInput(root, instrumentalRepairPath));
  const sfxBatch = await readOptionalJsonWithHash(resolveInput(root, sfxBatchPath));
  const encodingReport = await readOptionalJsonWithHash(resolveInput(root, encodingReportPath));

  const vocalCandidates = collectVocalCandidates(vocalScreening.json);
  const instrumentalCandidates = collectInstrumentalCandidates(instrumentalScreening.json);
  const repairedInstrumentalCandidates = collectRepairedInstrumentalCandidates(instrumentalRepair.json);

  const selectedVocal = selectDiverseVocalCandidates(vocalCandidates, targetVocalCount);
  const selectedInstrumental = selectDiverseInstrumentalCandidates(repairedInstrumentalCandidates, targetInstrumentalCount);
  const selected = [...selectedVocal, ...selectedInstrumental];
  const itemsWithEvidence = await Promise.all(selected.map((item) => attachAudioEvidence(root, item)));
  const blindItems = buildBlindItems(itemsWithEvidence);
  const answerKey = buildAnswerKey({ root, outputRoot, blindItems, selected: itemsWithEvidence });
  const sfxGap = buildSfxGap(sfxBatch?.json);
  const summary = summarize({
    vocalCandidates,
    instrumentalCandidates,
    repairedInstrumentalCandidates,
    blindItems,
    sfxGap,
    targetVocalCount,
    targetInstrumentalCount
  });

  const manifest = {
    schema_version: 1,
    task: TASK_ID,
    status: statusFor(summary),
    generated_at: now().toISOString(),
    source: {
      vocal_screening_path: toProjectPath(root, resolveInput(root, vocalScreeningPath)),
      vocal_screening_sha256: vocalScreening.sha256,
      instrumental_screening_path: toProjectPath(root, resolveInput(root, instrumentalScreeningPath)),
      instrumental_screening_sha256: instrumentalScreening.sha256,
      instrumental_repair_path: toProjectPath(root, resolveInput(root, instrumentalRepairPath)),
      instrumental_repair_sha256: instrumentalRepair.sha256,
      sfx_batch_path: sfxBatch ? toProjectPath(root, resolveInput(root, sfxBatchPath)) : null,
      sfx_batch_sha256: sfxBatch?.sha256 ?? null,
      encoding_report_path: encodingReport ? toProjectPath(root, resolveInput(root, encodingReportPath)) : null,
      encoding_report_sha256: encodingReport?.sha256 ?? null
    },
    candidate_inventory: {
      vocal_candidate_count: vocalCandidates.length,
      vocal_machine_pass_count: vocalCandidates.filter((candidate) => candidate.machine_pass).length,
      instrumental_candidate_count: instrumentalCandidates.length,
      repaired_instrumental_candidate_count: repairedInstrumentalCandidates.length,
      repaired_instrumental_ready_count: repairedInstrumentalCandidates.filter((candidate) => candidate.loop_repair_ready).length,
      sfx_generated_audio_count: sfxGap.generated_audio_count
    },
    selection_policy: {
      target_vocal_count: targetVocalCount,
      target_instrumental_count: targetInstrumentalCount,
      selected_order_is_blinded: true,
      source_audio_copied: false,
      source_audio_modified: false,
      ranking_inputs: [
        "existing machine QA",
        "existing normalized WAV metadata",
        "PX-059 loop repair evidence",
        "vocal track/focus diversity",
        "instrumental track diversity"
      ],
      human_listening_required_before_quality_claim: true,
      sfx_required_for_full_three_category_pack: true
    },
    blind_listening_index_path: "blind-listening-index.csv",
    answer_key_path: "answer-key.json",
    human_review_template_path: "human-review-template.json",
    blind_items: blindItems.map(stripAnswerFields),
    quality_report: buildQualityReport({ vocalCandidates, instrumentalCandidates, repairedInstrumentalCandidates, blindItems, encodingReport }),
    sfx_gap: sfxGap,
    summary,
    boundaries: {
      local_offline_source_development: true,
      active_model_inference_run_by_this_task: false,
      worker_spawned: false,
      ffmpeg_invoked: false,
      network_required: false,
      audio_files_copied: false,
      audio_files_modified: false,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false,
      release_line_deferred: true
    }
  };

  await writeJson(join(outputRoot, "manifest.json"), manifest);
  await writeJson(join(outputRoot, "answer-key.json"), answerKey);
  await writeJson(join(outputRoot, "human-review-template.json"), buildHumanReviewTemplate(manifest));
  await writeFile(join(outputRoot, "blind-listening-index.csv"), buildBlindIndexCsv(manifest.blind_items), "utf8");
  await writeFile(join(outputRoot, "README.md"), buildReadme(manifest), "utf8");
  return {
    status: manifest.status,
    outputRoot,
    manifestPath: join(outputRoot, "manifest.json"),
    manifest,
    answerKey
  };
}

function collectVocalCandidates(screening) {
  const candidates = [];
  for (const preset of screening.presets ?? []) {
    for (const candidate of preset.candidates ?? []) {
      candidates.push({
        category: "vocal_music",
        source_task: screening.task ?? "PX-047",
        track_id: candidate.track_id ?? preset.track_id,
        title: candidate.title ?? preset.title,
        preset_id: candidate.preset_id ?? preset.preset_id,
        focus: candidate.focus ?? preset.focus,
        seed: candidate.seed,
        candidate_index: candidate.candidate_index,
        generated_manifest_path: candidate.generated_manifest_path ?? preset.generated_manifest_path,
        machine_pass: candidate.machine_pass === true && (candidate.issues ?? []).length === 0,
        machine_score: finiteOrNull(candidate.score),
        normalized_audio: candidate.normalized_audio ?? null,
        qa: candidate.qa ?? null,
        issues: candidate.issues ?? [],
        listen_focus: ["song idea", "vocal clarity", "lyrics intelligibility", "groove", "emotion match"]
      });
    }
  }
  return candidates;
}

function collectInstrumentalCandidates(screening) {
  const candidates = [];
  for (const preset of screening.presets ?? []) {
    for (const candidate of preset.candidates ?? []) {
      candidates.push({
        category: "instrumental_music",
        source_task: screening.task ?? "PX-051",
        track_id: candidate.track_id ?? preset.track_id,
        title: candidate.title ?? preset.title,
        preset_id: candidate.preset_id ?? preset.preset_id,
        focus: candidate.focus ?? preset.focus,
        seed: candidate.seed,
        candidate_index: candidate.candidate_index,
        machine_pass: candidate.machine_pass === true && (candidate.issues ?? []).length === 0,
        machine_score: finiteOrNull(candidate.score),
        normalized_audio: candidate.normalized_audio ?? null,
        qa: candidate.qa ?? null,
        issues: candidate.issues ?? []
      });
    }
  }
  return candidates;
}

function collectRepairedInstrumentalCandidates(repair) {
  return (repair.items ?? []).map((item) => ({
    category: "instrumental_music",
    source_task: repair.task ?? "PX-059",
    track_id: item.track_id,
    title: item.title,
    preset_id: item.preset_id,
    focus: item.focus,
    seed: item.seed,
    source_rank: item.rank,
    machine_pass: item.quality_gate?.machine_loop_proxy_repaired === true && item.quality_gate?.wrapped_crossfade_boundary_ready === true,
    loop_repair_ready: item.quality_gate?.machine_loop_proxy_repaired === true && item.quality_gate?.wrapped_crossfade_boundary_ready === true,
    machine_score: scoreRepairedInstrumental(item),
    normalized_audio: {
      path: item.listening_audio_path,
      sha256: item.listening_sha256,
      bytes: item.listening_bytes
    },
    qa: {
      duration_seconds: item.listening_audio?.duration_seconds ?? null,
      sample_rate_hz: item.listening_audio?.sample_rate_hz ?? null,
      channels: item.listening_audio?.channels ?? null,
      peak_dbfs: item.wrapped_crossfade_metrics?.output_peak_dbfs ?? null,
      rms_dbfs: item.wrapped_crossfade_metrics?.output_rms_dbfs ?? null
    },
    loop_metrics: {
      source_classification: item.source_loop_metrics?.classification ?? null,
      repaired_classification: item.repaired_loop_metrics?.classification ?? null,
      wrapped_classification: item.wrapped_crossfade_metrics?.classification ?? null,
      boundary_frame_peak_delta: item.wrapped_crossfade_metrics?.boundary_frame_peak_delta ?? null,
      crossfade_exit_peak_delta: item.wrapped_crossfade_metrics?.crossfade_exit_peak_delta ?? null
    },
    issues: item.quality_gate?.machine_loop_proxy_repaired === true ? [] : ["loop_repair_not_ready"],
    listen_focus: ["loop seam", "musical repetition", "instrument timbre", "scene fit", "fatigue"]
  }));
}

function selectDiverseVocalCandidates(candidates, targetCount) {
  const eligible = candidates.filter((candidate) => candidate.machine_pass && candidate.normalized_audio?.path);
  const sorted = eligible.toSorted(compareCandidateScore);
  return diversifyByTrackAndFocus(sorted, targetCount).map((candidate, index) => ({
    ...candidate,
    selection_rank: index + 1,
    selection_reason: "top_vocal_machine_candidate_with_track_or_focus_diversity"
  }));
}

function selectDiverseInstrumentalCandidates(candidates, targetCount) {
  const eligible = candidates.filter((candidate) => candidate.loop_repair_ready && candidate.normalized_audio?.path);
  const sorted = eligible.toSorted(compareCandidateScore);
  return diversifyByTrackAndFocus(sorted, targetCount).map((candidate, index) => ({
    ...candidate,
    selection_rank: index + 1,
    selection_reason: "repaired_loop_candidate_with_track_diversity"
  }));
}

function diversifyByTrackAndFocus(sorted, targetCount) {
  const picked = [];
  const pickedKeys = new Set();
  const pick = (candidate) => {
    const key = candidateKey(candidate);
    if (pickedKeys.has(key) || picked.length >= targetCount) return false;
    picked.push(candidate);
    pickedKeys.add(key);
    return true;
  };
  const tracks = new Set();
  for (const candidate of sorted) {
    if (!tracks.has(candidate.track_id)) {
      if (pick(candidate)) tracks.add(candidate.track_id);
    }
  }
  const focuses = new Set(picked.map((candidate) => `${candidate.track_id}:${candidate.focus}`));
  for (const candidate of sorted) {
    const focusKey = `${candidate.track_id}:${candidate.focus}`;
    if (!focuses.has(focusKey)) {
      if (pick(candidate)) focuses.add(focusKey);
    }
  }
  for (const candidate of sorted) pick(candidate);
  return picked;
}

async function attachAudioEvidence(root, item) {
  const expectedSha = item.normalized_audio?.sha256 ?? null;
  const audioPath = resolveAudioPath(root, item.normalized_audio?.path);
  let exists = false;
  let bytes = item.normalized_audio?.bytes ?? null;
  let sha256 = expectedSha;
  try {
    const data = await readFile(audioPath);
    exists = true;
    bytes = data.byteLength;
    sha256 = sha256Bytes(data);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  return {
    ...item,
    audio_path: toProjectPath(root, audioPath),
    audio_exists: exists,
    audio_bytes: bytes,
    sha256,
    expected_sha256: expectedSha,
    sha256_match: expectedSha ? expectedSha === sha256 : exists,
    review_state: "pending_human_listening",
    human_review_required: true,
    final_quality_claim: false,
    provider_green: false
  };
}

function buildBlindItems(selected) {
  return selected
    .toSorted((left, right) => String(left.sha256).localeCompare(String(right.sha256)) || candidateKey(left).localeCompare(candidateKey(right)))
    .map((item, index) => ({
      ...item,
      blind_label: `MUSIC-${String(index + 1).padStart(2, "0")}`,
      blind_order: index + 1
    }));
}

function stripAnswerFields(item) {
  return {
    blind_label: item.blind_label,
    blind_order: item.blind_order,
    category: item.category,
    audio_path: item.audio_path,
    audio_exists: item.audio_exists,
    sha256: item.sha256,
    expected_sha256: item.expected_sha256,
    sha256_match: item.sha256_match,
    bytes: item.audio_bytes,
    audio: {
      sample_rate_hz: item.qa?.sample_rate_hz ?? null,
      channels: item.qa?.channels ?? null,
      duration_seconds: item.qa?.duration_seconds ?? null,
      peak_dbfs: item.qa?.peak_dbfs ?? null,
      rms_dbfs: item.qa?.rms_dbfs ?? null
    },
    listen_focus: item.listen_focus,
    review_state: item.review_state,
    human_review_required: true,
    final_quality_claim: false,
    provider_green: false
  };
}

function buildAnswerKey({ root, outputRoot, blindItems }) {
  return {
    schema_version: 1,
    task: TASK_ID,
    generated_for_manifest: toProjectPath(root, join(outputRoot, "manifest.json")),
    reviewer_note: "Use the blind labels for listening. This answer key exists only to trace source, seed and model evidence after review.",
    items: blindItems.map((item) => ({
      blind_label: item.blind_label,
      category: item.category,
      track_id: item.track_id,
      title: item.title,
      preset_id: item.preset_id,
      focus: item.focus,
      seed: item.seed,
      source_task: item.source_task,
      selection_rank: item.selection_rank,
      selection_reason: item.selection_reason,
      source_rank: item.source_rank ?? null,
      generated_manifest_path: item.generated_manifest_path ?? null,
      audio_path: item.audio_path,
      sha256: item.sha256,
      machine_score: item.machine_score,
      loop_metrics: item.loop_metrics ?? null
    })),
    boundaries: {
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
}

function buildQualityReport({ vocalCandidates, instrumentalCandidates, repairedInstrumentalCandidates, blindItems, encodingReport }) {
  return {
    vocal: {
      candidate_count: vocalCandidates.length,
      machine_pass_count: vocalCandidates.filter((candidate) => candidate.machine_pass).length,
      selected_count: blindItems.filter((item) => item.category === "vocal_music").length,
      selected_tracks: unique(blindItems.filter((item) => item.category === "vocal_music").map((item) => item.track_id)),
      lyrics_input_integrity: encodingReport?.json?.summary
        ? {
            input_integrity_pass_count: encodingReport.json.summary.input_integrity_pass_count ?? null,
            input_integrity_failure_count: encodingReport.json.summary.input_integrity_failure_count ?? null,
            legacy_log_encoding_warning_count: encodingReport.json.summary.legacy_log_encoding_warning_count ?? null
          }
        : null
    },
    instrumental: {
      candidate_count: instrumentalCandidates.length,
      machine_pass_count: instrumentalCandidates.filter((candidate) => candidate.machine_pass).length,
      repaired_candidate_count: repairedInstrumentalCandidates.length,
      repaired_ready_count: repairedInstrumentalCandidates.filter((candidate) => candidate.loop_repair_ready).length,
      selected_count: blindItems.filter((item) => item.category === "instrumental_music").length,
      selected_tracks: unique(blindItems.filter((item) => item.category === "instrumental_music").map((item) => item.track_id))
    },
    review_boundary: {
      human_listening_required: true,
      machine_scores_are_rank_hints_only: true,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function buildSfxGap(sfxBatch) {
  if (!sfxBatch) {
    return {
      status: "blocked_missing_sfx_batch_manifest",
      generated_audio_count: 0,
      selected_sfx_count: 0,
      required_for_full_three_category_pack: true,
      next_action: "restore_or_generate_px056_sfx_batch_manifest"
    };
  }
  const generated = Number(sfxBatch.summary?.generated_audio_count ?? 0);
  return {
    status: generated > 0 ? "sfx_audio_exists_needs_px064_px065_review" : "blocked_no_real_sfx_audio",
    generated_audio_count: generated,
    selected_sfx_count: 0,
    provider_ready: sfxBatch.provider_slot?.probe?.ready === true,
    provider_code: sfxBatch.provider_slot?.probe?.code ?? null,
    provider_reason: sfxBatch.provider_slot?.probe?.reason ?? null,
    required_for_full_three_category_pack: true,
    next_action:
      generated > 0
        ? "rerun_px064_px065_and_add_sfx_to_representative_pack"
        : "prepare_approved_local_sfx_modelpack_then_run_px063_px064_px065"
  };
}

function summarize({
  vocalCandidates,
  instrumentalCandidates,
  repairedInstrumentalCandidates,
  blindItems,
  sfxGap,
  targetVocalCount,
  targetInstrumentalCount
}) {
  const selectedVocalCount = blindItems.filter((item) => item.category === "vocal_music").length;
  const selectedInstrumentalCount = blindItems.filter((item) => item.category === "instrumental_music").length;
  const missingAudioCount = blindItems.filter((item) => !item.audio_exists || item.sha256_match === false).length;
  return {
    vocal_candidate_count: vocalCandidates.length,
    instrumental_candidate_count: instrumentalCandidates.length,
    repaired_instrumental_candidate_count: repairedInstrumentalCandidates.length,
    selected_vocal_count: selectedVocalCount,
    selected_instrumental_count: selectedInstrumentalCount,
    selected_music_count: blindItems.length,
    target_vocal_count: targetVocalCount,
    target_instrumental_count: targetInstrumentalCount,
    missing_or_mismatched_selected_audio_count: missingAudioCount,
    music_representative_pack_ready:
      selectedVocalCount >= targetVocalCount && selectedInstrumentalCount >= targetInstrumentalCount && missingAudioCount === 0,
    sfx_generated_audio_count: sfxGap.generated_audio_count,
    full_three_category_representative_pack_ready: false,
    final_quality_claim: false,
    provider_green: false
  };
}

function statusFor(summary) {
  if (summary.missing_or_mismatched_selected_audio_count > 0) {
    return "px073_music_representative_pack_blocked_missing_selected_audio";
  }
  if (!summary.music_representative_pack_ready) return "px073_music_representative_pack_incomplete";
  if (summary.sfx_generated_audio_count <= 0) return "px073_music_representative_quality_pack_ready_sfx_blocked";
  return "px073_music_representative_quality_pack_ready_sfx_pending_review";
}

function buildHumanReviewTemplate(manifest) {
  return {
    schema_version: 1,
    task: TASK_ID,
    source_manifest: "manifest.json",
    reviewer: {
      kind: "human",
      name: "manual_reviewer_required"
    },
    score_fields: SCORE_FIELDS,
    score_range: [1, 5],
    decisions: ["promote_for_next_iteration", "needs_remediation", "reject"],
    notes_required: true,
    items: manifest.blind_items.map((item) => ({
      blind_label: item.blind_label,
      category: item.category,
      sha256: item.sha256,
      decision: "pending",
      scores: Object.fromEntries(SCORE_FIELDS.map((field) => [field, null])),
      notes: ""
    })),
    boundaries: {
      ai_may_approve: false,
      source_development_review_only: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
}

function buildBlindIndexCsv(items) {
  const rows = [
    [
      "blind_label",
      "category",
      "audio_path",
      "sha256",
      "duration_seconds",
      "peak_dbfs",
      "rms_dbfs",
      "listen_focus",
      "human_review_required"
    ]
  ];
  for (const item of items) {
    rows.push([
      item.blind_label,
      item.category,
      item.audio_path,
      item.sha256,
      item.audio.duration_seconds,
      item.audio.peak_dbfs,
      item.audio.rms_dbfs,
      item.listen_focus.join("; "),
      "true"
    ]);
  }
  return rows.map((row) => row.map(csvCell).join(",")).join("\n") + "\n";
}

function buildReadme(manifest) {
  return `# PX-073 Music Representative Quality Pack

Status: ${manifest.status}

This pack selects representative ACE-Step music candidates for source-development listening:

- Vocal items: ${manifest.summary.selected_vocal_count}
- Instrumental loop items: ${manifest.summary.selected_instrumental_count}
- SFX items: ${manifest.sfx_gap.selected_sfx_count}

Use \`blind-listening-index.csv\` for listening order. Use \`answer-key.json\` only after review to trace track, preset and seed.

SFX is not included because the local SFX ModelPack has not generated real audio yet. Full three-category representative review remains blocked until SFX has real PX-063/PX-064/PX-065 evidence.

This tool does not copy or modify audio. It does not run ACE-Step, FFmpeg, workers or network calls. Machine scores are rank hints only and cannot approve final quality, MG-003 or provider green.
`;
}

function scoreRepairedInstrumental(item) {
  const rankPenalty = Number(item.rank ?? 99) * 0.25;
  const boundaryPenalty = Number(item.wrapped_crossfade_metrics?.boundary_frame_peak_delta ?? 1) * 10;
  const exitPenalty = Number(item.wrapped_crossfade_metrics?.crossfade_exit_peak_delta ?? 1) * 5;
  return round(100 - rankPenalty - boundaryPenalty - exitPenalty, 3);
}

function compareCandidateScore(left, right) {
  const scoreDelta = Number(right.machine_score ?? -999) - Number(left.machine_score ?? -999);
  if (scoreDelta !== 0) return scoreDelta;
  if (left.track_id !== right.track_id) return String(left.track_id).localeCompare(String(right.track_id));
  if (left.focus !== right.focus) return String(left.focus).localeCompare(String(right.focus));
  return Number(left.seed ?? 0) - Number(right.seed ?? 0);
}

function candidateKey(candidate) {
  return `${candidate.category}:${candidate.track_id}:${candidate.preset_id}:${candidate.seed}:${candidate.audio_path ?? ""}`;
}

function finiteOrNull(value) {
  const number = Number(value);
  return Number.isFinite(number) ? number : null;
}

function unique(values) {
  return [...new Set(values.filter(Boolean))].sort();
}

function csvCell(value) {
  const text = value == null ? "" : String(value);
  if (/[",\n\r]/u.test(text)) return `"${text.replaceAll('"', '""')}"`;
  return text;
}

function resolveInput(root, maybePath) {
  return isAbsolute(maybePath) ? maybePath : resolve(root, maybePath);
}

function resolveAudioPath(root, maybePath) {
  if (!maybePath) return resolve(root, "__missing_audio__");
  return isAbsolute(maybePath) ? maybePath : resolve(root, maybePath);
}

function toProjectPath(root, absolutePath) {
  const rel = relative(root, absolutePath);
  return rel && !rel.startsWith("..") && !isAbsolute(rel) ? rel.replaceAll("\\", "/") : absolutePath;
}

async function readJsonWithHash(path) {
  const bytes = await readFile(path);
  return {
    json: JSON.parse(bytes.toString("utf8")),
    sha256: sha256Bytes(bytes)
  };
}

async function readOptionalJsonWithHash(path) {
  try {
    return await readJsonWithHash(path);
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function round(value, digits = 3) {
  const factor = 10 ** digits;
  return Math.round(Number(value) * factor) / factor;
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--project-root") args.projectRoot = argv[++index];
    else if (arg === "--vocal-screening") args.vocalScreeningPath = argv[++index];
    else if (arg === "--instrumental-screening") args.instrumentalScreeningPath = argv[++index];
    else if (arg === "--instrumental-repair") args.instrumentalRepairPath = argv[++index];
    else if (arg === "--sfx-batch") args.sfxBatchPath = argv[++index];
    else if (arg === "--encoding-report") args.encodingReportPath = argv[++index];
    else if (arg === "--output-dir") args.outputDir = argv[++index];
    else if (arg === "--target-vocal-count") args.targetVocalCount = Number(argv[++index]);
    else if (arg === "--target-instrumental-count") args.targetInstrumentalCount = Number(argv[++index]);
  }
  return args;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  buildPx073MusicRepresentativeQualityPack(parseArgs(process.argv.slice(2)))
    .then((result) => {
      console.log(
        JSON.stringify(
          {
            status: result.status,
            manifest_path: result.manifestPath,
            summary: result.manifest.summary
          },
          null,
          2
        )
      );
    })
    .catch((error) => {
      console.error(error);
      process.exitCode = 1;
    });
}
