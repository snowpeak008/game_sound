import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { evaluateGenerationAdmission } from "./music-quality-planning.mjs";
import { loadMusicQualitySchema, validateMusicQualityContract } from "./music-quality-contracts.mjs";
import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const humanOnlyObservations = ["localized_electronic_artifact_requires_human_timestamp", "vocal_timbre_requires_human_listening", "emotion_scene_match_requires_human_listening"];

export function buildCandidateBudget({ themeId, selectedLyricCandidateId, humanRemediationSelections = [] } = {}) {
  if (!themeId || !selectedLyricCandidateId) throw new Error("themeId and selectedLyricCandidateId are required for the candidate budget.");
  const round0 = ["direction-intimate-vocal", "direction-rhythmic-space"].flatMap((directionId) => [1, 2, 3].map((seed) => ({ round: 0, direction_id: directionId, seed, parent_attempt_id: null })));
  const round1 = humanRemediationSelections.slice(0, 2).flatMap((selection, index) => [1, 2].map((variant) => ({ round: 1, direction_id: `human-remediation-${index + 1}`, seed: variant, parent_attempt_id: selection.attempt_id ?? null })));
  const round2 = humanRemediationSelections.slice(0, 1).flatMap((selection) => [1, 2].map((variant) => ({ round: 2, direction_id: "human-remediation-final", seed: variant, parent_attempt_id: selection.attempt_id ?? null })));
  const queue = [...round0, ...round1, ...round2].slice(0, 12).map((item, index) => ({ candidate_slot: index + 1, ...item }));
  return { schema_version: 1, theme_id: themeId, selected_lyric_candidate_id: selectedLyricCandidateId, maximum_candidates: 12, round_limits: { round_0: 6, round_1: 4, round_2: 2 }, queue, remaining_slots: 12 - queue.length, status: queue.length >= 12 ? "candidate_budget_exhausted" : "candidate_budget_dry_run_ready" };
}

export function appendAttemptEvent({ ledger, attempt }) {
  const base = ledger ? structuredClone(ledger) : { schema_version: "1.0.0", ledger_id: `music-ledger-${sha256Canonical({ created: "dry-run" }).slice(0, 16)}`, attempts: [] };
  if (base.attempts.some((item) => item.attempt_id === attempt.attempt_id)) throw new Error(`Attempt ledger is append-only; duplicate attempt_id: ${attempt.attempt_id}`);
  validateAttemptSemantic(attempt);
  return { ...base, attempts: [...base.attempts, structuredClone(attempt)] };
}

export function makeDryRunAttempt({ queueItem, event = "planned", now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  if (!queueItem) throw new Error("queueItem is required");
  return {
    attempt_id: `music-attempt-${sha256Canonical({ queueItem, event }).slice(0, 16)}`,
    event,
    occurred_at: now().toISOString(),
    input: { lyric_candidate_sha256: "0".repeat(64), generation_plan_sha256: "0".repeat(64), modelpack_revision: "not-invoked-dry-run", runner_version: "not-invoked-dry-run", seed: queueItem.seed, argv: ["generation-not-invoked", "--dry-run"] },
    output: { kind: "none", path: null, sha256: null, bytes: 0, duration_frames: 0, parent_sha256s: [] },
    disposition: event === "cancelled" ? "cancelled" : event === "quarantined" ? "quarantined" : event === "superseded" ? "superseded" : event === "planned" ? "blocked" : "failed"
  };
}

export function createAudioDerivative({ kind, parentSha256s, outputSha256, tool }) {
  if (!Array.isArray(parentSha256s) || parentSha256s.length === 0 || parentSha256s.some((value) => !/^[a-f0-9]{64}$/u.test(value))) throw new Error("Derived audio requires one or more parent SHA-256 values.");
  if (!/^[a-f0-9]{64}$/u.test(outputSha256)) throw new Error("Derived audio output SHA-256 is required.");
  if (parentSha256s.includes(outputSha256)) throw new Error("A derived artifact must not overwrite or reuse its raw parent hash.");
  return { schema_version: "1.0.0", derivative_id: `music-derivative-${sha256Canonical({ kind, parentSha256s, outputSha256, tool }).slice(0, 16)}`, kind, parent_sha256s: [...parentSha256s], output_sha256: outputSha256, tool: structuredClone(tool), raw_audio_overwritten: false };
}

export function verifyBoundAudioInput({ expectedSha256, wavBytes }) {
  const actualSha256 = sha256Bytes(wavBytes);
  if (expectedSha256 !== actualSha256) throw new Error("Input audio hash changed; quarantine the attempt instead of replacing the original audio.");
  return { expected_sha256: expectedSha256, actual_sha256: actualSha256, matched: true };
}

export function analyzeMusicTechnicalQuality({ wavBytes, sourceKind = "raw_provider_output" } = {}) {
  const audio = parseWav(wavBytes);
  const inputSha256 = sha256Bytes(wavBytes);
  const metrics = audio ? calculateMetrics(audio) : { sample_rate_hz: 0, channels: 0, true_peak_dbfs: 0, clipped: false, max_short_term_loudness_jump_db: 0, max_near_silence_span_seconds: 0, channel_balance_db: 0, transition_anomaly: false };
  const issues = [];
  if (!audio || audio.sampleRate !== 48000 || audio.channels !== 2) issues.push("invalid_audio_contract");
  if (audio && metrics.clipped) issues.push("true_peak_clipping");
  if (audio && metrics.max_short_term_loudness_jump_db > 6) issues.push("short_term_loudness_jump");
  if (audio && metrics.max_near_silence_span_seconds > 3) issues.push("long_near_silence");
  if (audio && metrics.channel_balance_db > 3) issues.push("channel_imbalance");
  if (audio && metrics.transition_anomaly) issues.push("transition_anomaly");
  return {
    schema_version: "1.0.0",
    input_sha256: inputSha256,
    source_kind: sourceKind,
    machine_passed: issues.length === 0,
    metrics: {
      sample_rate_hz: audio?.sampleRate ?? 0,
      channels: audio?.channels ?? 0,
      true_peak_dbfs: metrics.true_peak_dbfs,
      clipped: metrics.clipped,
      max_short_term_loudness_jump_db: metrics.max_short_term_loudness_jump_db,
      max_near_silence_span_seconds: metrics.max_near_silence_span_seconds,
      channel_balance_db: metrics.channel_balance_db,
      transition_anomaly: metrics.transition_anomaly
    },
    issues,
    human_only_observations: humanOnlyObservations
  };
}

export function buildRepairProposal({ issue, repaintAdmission, localizedRange = null, parentSha256 } = {}) {
  if (!parentSha256 || !/^[a-f0-9]{64}$/u.test(parentSha256)) throw new Error("A repair proposal requires the immutable parent audio SHA-256.");
  if (!localizedRange || !Number.isSafeInteger(localizedRange.start_frame) || !Number.isSafeInteger(localizedRange.end_frame) || localizedRange.end_frame <= localizedRange.start_frame) {
    return { status: "recommend_regeneration_unlocalized_issue", parent_sha256: parentSha256, issue, repaint_invoked: false, reason: "Repair requires an exact safe input range; no DSP substitute is permitted." };
  }
  if (repaintAdmission?.status !== "admitted_source_development_only") {
    return { status: "recommend_regeneration_repaint_unavailable", parent_sha256: parentSha256, issue, repaint_invoked: false, reason: "Turbo repaint has not independently passed generation_admission." };
  }
  return { status: "repaint_dry_run_only_pending_runtime_unlock", parent_sha256: parentSha256, issue, repaint_window: localizedRange, repaint_invoked: false, reason: "This is a proposal only; no model or audio transform ran." };
}

export async function buildPx091MusicGenerationDryRun({ projectRoot = root, outputDir, now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-091-music-generation-dry-run");
  const ledgerSchema = await loadMusicQualitySchema("music_generation_attempt_ledger", { projectRoot });
  const budget = buildCandidateBudget({ themeId: "party-reunion-60s-zh", selectedLyricCandidateId: "human-selection-required" });
  const admission = await evaluateGenerationAdmission({ projectRoot, modelPack: "turbo", route: "turbo_text2music" });
  let ledger = null;
  for (const item of budget.queue.slice(0, 6)) ledger = appendAttemptEvent({ ledger, attempt: makeDryRunAttempt({ queueItem: item, now }) });
  assertValid(ledgerSchema, ledger, "MusicGenerationAttemptLedger");
  const manifest = {
    schema_version: 1,
    task: "PX-091",
    status: "px091_music_generation_dry_run_blocked_generation_admission",
    generated_at: now().toISOString(),
    generation_admission_status: admission.status,
    candidate_budget: { maximum_candidates: budget.maximum_candidates, queued_dry_run_attempts: ledger.attempts.length, remaining_slots: budget.remaining_slots },
    ledger_path: "attempt-ledger.json",
    next_action: "Await human lyric selection and a fresh per-invocation generation_admission; this dry-run never invokes a model.",
    boundaries: { model_inference_run: false, raw_audio_written: false, raw_audio_overwritten: false, derivative_audio_written: false, ffmpeg_invoked: false, human_scores_written: false, project_document_written: false, provider_green: false, can_replace_mg003: false }
  };
  await writeJson(resolve(outputRoot, "candidate-budget.json"), budget);
  await writeJson(resolve(outputRoot, "attempt-ledger.json"), ledger);
  await writeJson(resolve(outputRoot, "manifest.json"), manifest);
  return { outputRoot, manifest, budget, ledger, admission };
}

function validateAttemptSemantic(attempt) {
  if (!attempt || !["planned", "failed", "timeout", "oom", "cancelled", "quarantined", "superseded"].includes(attempt.event)) throw new Error("Attempt event is invalid.");
  if (attempt.output?.kind === "none" && (attempt.output.sha256 !== null || attempt.output.bytes !== 0 || attempt.output.parent_sha256s.length !== 0)) throw new Error("No-output attempt must not invent audio provenance.");
  if (attempt.output?.kind === "derived_audio" && attempt.output.parent_sha256s.length === 0) throw new Error("Derived audio attempt requires parent hashes.");
}

function parseWav(value) {
  const buffer = Buffer.isBuffer(value) ? value : Buffer.from(value ?? []);
  if (buffer.length < 44 || buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE" || buffer.toString("ascii", 12, 16) !== "fmt " || buffer.toString("ascii", 36, 40) !== "data") return null;
  const format = buffer.readUInt16LE(20);
  const channels = buffer.readUInt16LE(22);
  const sampleRate = buffer.readUInt32LE(24);
  const bits = buffer.readUInt16LE(34);
  const dataBytes = buffer.readUInt32LE(40);
  if (format !== 1 || ![16, 24].includes(bits) || channels < 1 || 44 + dataBytes > buffer.length) return null;
  const bytesPerSample = bits / 8;
  const frameCount = Math.floor(dataBytes / (channels * bytesPerSample));
  const samples = Array.from({ length: channels }, () => new Float64Array(frameCount));
  for (let frame = 0; frame < frameCount; frame += 1) for (let channel = 0; channel < channels; channel += 1) {
    const offset = 44 + (frame * channels + channel) * bytesPerSample;
    const integer = bits === 16 ? buffer.readInt16LE(offset) : buffer.readIntLE(offset, 3);
    samples[channel][frame] = integer / (bits === 16 ? 32768 : 8388608);
  }
  return { sampleRate, channels, frameCount, samples };
}

function calculateMetrics(audio) {
  const channelRms = audio.samples.map((values) => rms(values));
  let peak = 0;
  for (const channel of audio.samples) for (const value of channel) peak = Math.max(peak, Math.abs(value));
  const duration = audio.frameCount / audio.sampleRate;
  const window = Math.max(1, audio.sampleRate);
  const windows = [];
  for (let start = 0; start < audio.frameCount; start += window) windows.push(audio.samples.map((channel) => rms(channel.subarray(start, Math.min(audio.frameCount, start + window)))).reduce((left, right) => left + right, 0) / audio.channels);
  let maxJump = 0;
  for (let index = 1; index < windows.length; index += 1) maxJump = Math.max(maxJump, Math.abs(db(windows[index]) - db(windows[index - 1])));
  let maxSilence = 0;
  let activeSilence = 0;
  for (let frame = 0; frame < audio.frameCount; frame += 1) {
    const level = audio.samples.reduce((total, channel) => total + Math.abs(channel[frame]), 0) / audio.channels;
    if (level < 0.001) { activeSilence += 1; maxSilence = Math.max(maxSilence, activeSilence); } else activeSilence = 0;
  }
  const transitionAnomaly = windows.some((value) => value > 0.001) && maxJump > 12;
  return { true_peak_dbfs: db(peak), clipped: peak >= 0.999, max_short_term_loudness_jump_db: finite(maxJump), max_near_silence_span_seconds: maxSilence / audio.sampleRate, channel_balance_db: finite(Math.abs(db(channelRms[0]) - db(channelRms[1]))), transition_anomaly: transitionAnomaly };
}

function rms(values) { return values.length === 0 ? 0 : Math.sqrt(Array.from(values, (value) => value * value).reduce((left, right) => left + right, 0) / values.length); }
function db(value) { return value <= 1e-12 ? -200 : 20 * Math.log10(value); }
function finite(value) { return Number.isFinite(value) ? value : 200; }
function sha256Bytes(value) { return createHash("sha256").update(value).digest("hex"); }
function assertValid(schema, value, label) { const result = validateMusicQualityContract(schema, value); if (!result.valid) throw new Error(`${label} failed validation: ${result.errors.join("; ")}`); }
async function writeJson(path, value) { await mkdir(dirname(path), { recursive: true }); await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8"); }

async function main() { const result = await buildPx091MusicGenerationDryRun(); console.log(JSON.stringify({ status: result.manifest.status, manifest_path: `${result.outputRoot.replaceAll("\\", "/")}/manifest.json` }, null, 2)); }
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(error); process.exitCode = 1; });
