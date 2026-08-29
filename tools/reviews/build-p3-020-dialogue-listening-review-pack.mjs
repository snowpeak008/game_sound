import { copyFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { dirname, join, relative, resolve } from "node:path";

import { loadDialogueBankSchema } from "../dialogue/dialogue-bank-builder.mjs";
import { loadDialogueBankIndexSchema } from "../dialogue/dialogue-bank-indexer.mjs";
import { loadDialogueConsistencyReportSchema } from "../dialogue/dialogue-consistency-check.mjs";
import { loadDialogueCorpusSchema } from "../dialogue/dialogue-corpus.mjs";
import { FAKE_TTS_PROVIDER_ID } from "../dialogue/tts-provider.mjs";
import { runPhase3DialogueBankE2E, loadPhase3DialogueBankE2EReportSchema } from "../e2e/phase3-dialogue-bank-e2e.mjs";
import { probeWavFile } from "../project-document/peak-cache.mjs";
import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const P3_020_REVIEW_ERROR = Object.freeze({
  AI_APPROVAL_BLOCKED: "P3_020_REVIEW_AI_APPROVAL_BLOCKED",
  AUDIO_MISSING: "P3_020_REVIEW_AUDIO_MISSING",
  INVALID_ARGUMENT: "P3_020_REVIEW_INVALID_ARGUMENT",
  INVALID_DECISION: "P3_020_REVIEW_INVALID_DECISION",
  INVALID_SCORE: "P3_020_REVIEW_INVALID_SCORE",
  MISSING_FAILURE_REASON: "P3_020_REVIEW_MISSING_FAILURE_REASON",
  MISSING_RESTRICTION: "P3_020_REVIEW_MISSING_RESTRICTION",
  UNKNOWN_ITEM: "P3_020_REVIEW_UNKNOWN_ITEM"
});

export const P3_020_REVIEW_ITEM_IDS = Object.freeze([
  "p3-020-guide-zh-cn-representative",
  "p3-020-guide-en-us-representative"
]);

const TASK_ID = "P3-020";
const MANUAL_GATE_ID = "MG-003";
const CHARACTER_ID = "22222222-2222-4222-8222-222222222222";
const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const VOICE_ZH = "voice.zh-cn.guide.clear.v1";
const VOICE_EN = "voice.en-us.guide.clear.v1";
const SCORE_FIELDS = Object.freeze([
  "intelligibility_1_to_5",
  "naturalness_1_to_5",
  "artifact_noise_1_to_5",
  "timing_1_to_5",
  "character_fit_1_to_5"
]);
const RESTRICTION_CODES = Object.freeze([
  "limited_to_short_lines",
  "requires_dialogue_postprocess",
  "exclude_emotional_lines",
  "locale_specific_only",
  "needs_followup_sample"
]);
const FAILURE_REASON_CODES = Object.freeze([
  "low_intelligibility",
  "unnatural_prosody",
  "audible_artifacts",
  "timing_or_silence_bad",
  "character_mismatch",
  "identity_or_rights_risk",
  "wrong_locale_or_text",
  "other"
]);

export class P3020DialogueListeningReviewError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "P3020DialogueListeningReviewError";
    this.code = code;
    this.details = details;
  }
}

export async function buildP3020DialogueListeningReviewPack({ root, audioInputs = {}, now = fixedNow } = {}) {
  if (!root) {
    throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.INVALID_ARGUMENT, "root is required");
  }
  const packRoot = join(resolve(root), "p3-020-dialogue-listening-review-pack");
  await rm(packRoot, { recursive: true, force: true });
  await mkdir(packRoot, { recursive: true });

  const schemas = await loadSchemas();
  const corpus = baseCorpus();
  const voicePresetRegistry = baseVoicePresetRegistry();
  const assignments = baseAssignments();
  const sourceE2E = runPhase3DialogueBankE2E({
    reportSchema: schemas.e2eReportSchema,
    corpusSchema: schemas.corpusSchema,
    consistencyReportSchema: schemas.consistencyReportSchema,
    bankSchema: schemas.bankSchema,
    indexSchema: schemas.indexSchema,
    corpus,
    voicePresetRegistry,
    character_voice_assignments: assignments,
    bank_version: 6,
    expected_bank_version: 6,
    real_voice_required: false,
    now
  });

  const audioRoot = join(packRoot, "audio");
  await mkdir(audioRoot, { recursive: true });
  const plannedItems = representativeItems({ corpus, assignments });
  const materialized = [];
  const answerKey = [];

  for (let index = 0; index < plannedItems.length; index += 1) {
    const planned = plannedItems[index];
    const blindedId = `P3-020-${String(index + 1).padStart(3, "0")}`;
    const audioInput = normalizeAudioInput(audioInputs, planned.item_id);
    const materializedItem = await materializeReviewItem({
      packRoot,
      audioRoot,
      planned,
      blindedId,
      audioInput
    });
    materialized.push(materializedItem.reviewerItem);
    answerKey.push({
      blinded_id: blindedId,
      item_id: planned.item_id,
      locale: planned.locale,
      line_id: planned.line_id,
      character_id: planned.character_id,
      character_stable_key: planned.character_stable_key,
      voice_preset_id: planned.voice_preset_id,
      provider_id: planned.provider_id,
      modelpack_id: planned.modelpack_id,
      take_id: planned.take_id,
      asset_id: planned.asset_id,
      text_sha256: planned.text_sha256,
      source_e2e_id: sourceE2E.e2e_id,
      rights_record: sourceE2E.rights_closure.records.find((record) => record.voice_preset_id === planned.voice_preset_id) ?? null,
      audio_sha256: materializedItem.reviewerItem.sha256
    });
  }

  const answerKeyPayload = {
    schema_version: 1,
    task_id: TASK_ID,
    generated_at: now().toISOString(),
    items: answerKey
  };
  const answerKeySha256 = sha256Canonical(answerKeyPayload);
  const missingAudioCount = materialized.filter((item) => item.review_state === "blocked_missing_audio").length;
  const pack = {
    schema_version: 1,
    task_id: TASK_ID,
    status: missingAudioCount > 0 ? "blocked_missing_audio_assets" : "blocked_pending_mg003",
    generated_at: now().toISOString(),
    pack_root: packRoot,
    manual_gate: {
      id: MANUAL_GATE_ID,
      status: "pending",
      ai_may_approve: false,
      required_reviewer_kind: "human",
      pass_required_for_release: true
    },
    blinding: {
      reviewer_pack_excludes_voice_preset_ids: true,
      answer_key_file: "answer-key.json",
      answer_key_sha256: answerKeySha256
    },
    source_e2e: {
      status: sourceE2E.status,
      e2e_id: sourceE2E.e2e_id,
      corpus_id: sourceE2E.corpus_id,
      fixed_assignments: sourceE2E.fixed_assignments,
      rights_closure_status: sourceE2E.rights_closure.status,
      artifacts: sourceE2E.artifacts
    },
    review_policy: {
      score_fields: [...SCORE_FIELDS],
      score_range: [1, 5],
      decisions: ["pass_preset", "pass_with_restrictions", "fail"],
      restriction_codes: [...RESTRICTION_CODES],
      failure_reason_codes: [...FAILURE_REASON_CODES],
      failure_reason_required_for_fail: true,
      restriction_required_for_limited_pass: true,
      ai_decision_allowed: false
    },
    items: materialized,
    preset_decisions: {
      passed: [],
      restricted: [],
      failed: []
    },
    release: {
      can_publish: false,
      can_use_with_restrictions: false,
      reason: missingAudioCount > 0
        ? `${missingAudioCount}/${materialized.length} representative dialogue audio files are missing.`
        : "MG-003 human dialogue listening review is pending."
    }
  };

  const jsonPath = join(packRoot, "p3-020-dialogue-listening-review-pack.json");
  const answerKeyPath = join(packRoot, "answer-key.json");
  const scoreSheetPath = join(packRoot, "score-sheet.csv");
  const markdownPath = join(packRoot, "P3-020_DIALOGUE_LISTENING_REVIEW.md");
  await writeJson(jsonPath, pack);
  await writeJson(answerKeyPath, answerKeyPayload);
  await writeFile(scoreSheetPath, buildScoreSheet(pack), "utf8");
  await writeFile(markdownPath, buildMarkdown(pack), "utf8");

  return {
    status: pack.status,
    packRoot,
    jsonPath,
    answerKeyPath,
    scoreSheetPath,
    markdownPath,
    pack,
    answerKey: answerKeyPayload
  };
}

export function applyP3020DialogueListeningReviewDecisions({ pack, answerKey, reviewer, decisions } = {}) {
  if (!pack || !Array.isArray(pack.items) || !answerKey || !Array.isArray(answerKey.items)) {
    throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.INVALID_ARGUMENT, "pack and answerKey are required");
  }
  if (!reviewer || reviewer.kind !== "human") {
    throw new P3020DialogueListeningReviewError(
      P3_020_REVIEW_ERROR.AI_APPROVAL_BLOCKED,
      "MG-003 dialogue listening review requires a human reviewer",
      { reviewer_kind: reviewer?.kind ?? null }
    );
  }

  const next = structuredClone(pack);
  const answerByBlindId = new Map(answerKey.items.map((item) => [item.blinded_id, item]));
  const itemByBlindId = new Map(next.items.map((item) => [item.blinded_id, item]));
  const decisionList = Array.isArray(decisions) ? decisions : [];
  for (const decision of decisionList) {
    const item = itemByBlindId.get(decision.blinded_id);
    const answer = answerByBlindId.get(decision.blinded_id);
    if (!item || !answer) {
      throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.UNKNOWN_ITEM, `Unknown blinded item: ${decision.blinded_id}`, {
        blinded_id: decision.blinded_id
      });
    }
    if (item.review_state === "blocked_missing_audio") {
      throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.AUDIO_MISSING, "Cannot review an item without representative audio", {
        blinded_id: decision.blinded_id
      });
    }
    assertDecisionShape(decision);
    item.review = {
      reviewer,
      decision: decision.decision,
      scores: normalizeScores(decision.scores),
      restrictions: decision.decision === "pass_with_restrictions" ? [...new Set(decision.restrictions)] : [],
      failure_reasons: decision.decision === "fail" ? [...new Set(decision.failure_reasons)] : [],
      notes: String(decision.notes ?? ""),
      reviewed_at: decision.reviewed_at ?? "manual_timestamp_required",
      asset_model_hash_linked: item.sha256,
      answer_key_sha256: pack.blinding.answer_key_sha256
    };
    item.review_state = decision.decision === "pass_preset"
      ? "passed_human_review"
      : decision.decision === "pass_with_restrictions"
        ? "passed_with_restrictions"
        : "failed_needs_remediation";
    item.can_publish = decision.decision === "pass_preset";
    item.can_use_with_restrictions = decision.decision === "pass_with_restrictions";
  }

  const reviewed = next.items.filter((item) => ["passed_human_review", "passed_with_restrictions", "failed_needs_remediation"].includes(item.review_state));
  const failed = next.items.filter((item) => item.review_state === "failed_needs_remediation");
  const restricted = next.items.filter((item) => item.review_state === "passed_with_restrictions");
  const allReviewable = next.items.length > 0 && next.items.every((item) => item.review_state !== "blocked_missing_audio");
  const allReviewed = allReviewable && reviewed.length === next.items.length;

  next.preset_decisions = buildPresetDecisions({ items: next.items, answerByBlindId });
  next.status = !allReviewable
    ? "blocked_missing_audio_assets"
    : failed.length > 0
      ? "failed_needs_remediation"
      : allReviewed
        ? restricted.length > 0
          ? "passed_with_restrictions"
          : "passed_human_review"
        : "blocked_pending_mg003";
  next.manual_gate.status = allReviewed && failed.length === 0 ? "passed" : "pending";
  next.release.can_publish = allReviewed && failed.length === 0 && restricted.length === 0;
  next.release.can_use_with_restrictions = allReviewed && failed.length === 0 && restricted.length > 0;
  next.release.reason = releaseReason(next, { allReviewable, allReviewed, failedCount: failed.length, restrictedCount: restricted.length });
  return next;
}

async function loadSchemas() {
  const [e2eReportSchema, corpusSchema, consistencyReportSchema, bankSchema, indexSchema] = await Promise.all([
    loadPhase3DialogueBankE2EReportSchema(),
    loadDialogueCorpusSchema(),
    loadDialogueConsistencyReportSchema(),
    loadDialogueBankSchema(),
    loadDialogueBankIndexSchema()
  ]);
  return { e2eReportSchema, corpusSchema, consistencyReportSchema, bankSchema, indexSchema };
}

async function materializeReviewItem({ packRoot, audioRoot, planned, blindedId, audioInput }) {
  const base = {
    blinded_id: blindedId,
    item_id: planned.item_id,
    locale: planned.locale,
    line_id: planned.line_id,
    character_stable_key: planned.character_stable_key,
    prompt_label: planned.prompt_label,
    text_hash: planned.text_sha256,
    relative_path: null,
    sha256: null,
    bytes: 0,
    audio: null,
    review_state: "blocked_missing_audio",
    missing_reason: "representative_dialogue_audio_not_supplied",
    can_review: false,
    can_publish: false,
    can_use_with_restrictions: false,
    mg003_required: true,
    review: null,
    required_review_fields: [
      "reviewer.kind=human",
      "scores.intelligibility_1_to_5",
      "scores.naturalness_1_to_5",
      "scores.artifact_noise_1_to_5",
      "scores.timing_1_to_5",
      "scores.character_fit_1_to_5",
      "decision=pass_preset|pass_with_restrictions|fail",
      "restrictions when decision=pass_with_restrictions",
      "failure_reasons when decision=fail",
      "asset/model/hash link"
    ]
  };
  if (!audioInput) return { reviewerItem: base };

  const targetPath = join(audioRoot, `${blindedId}.wav`);
  await copyFile(resolve(audioInput), targetPath);
  const bytes = await readFile(targetPath);
  const wav = await probeWavFile(targetPath);
  if (wav.sample_rate_hz !== 48000 || wav.channels !== 1) {
    throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.INVALID_ARGUMENT, "Dialogue listening item must be mono 48 kHz WAV", {
      item_id: planned.item_id,
      audioInput
    });
  }
  return {
    reviewerItem: {
      ...base,
      relative_path: normalizeSlash(relative(packRoot, targetPath)),
      sha256: sha256Bytes(bytes),
      bytes: bytes.byteLength,
      audio: {
        sample_rate_hz: wav.sample_rate_hz,
        channels: wav.channels,
        frame_count: wav.frame_count,
        duration_seconds: Number((wav.frame_count / wav.sample_rate_hz).toFixed(3)),
        codec: wav.codec
      },
      review_state: "pending_human_review",
      missing_reason: null,
      can_review: true
    }
  };
}

function representativeItems({ corpus, assignments }) {
  const line = corpus.lines[0];
  const assignmentByLocale = new Map(assignments.map((assignment) => [assignment.locale, assignment]));
  const presetById = new Map(baseVoicePresetRegistry().presets.map((preset) => [preset.voice_preset_id, preset]));
  return line.entries.map((entry) => {
    const take = corpus.takes.find((candidate) => candidate.line_id === line.line_id && candidate.locale === entry.locale);
    const assignment = assignmentByLocale.get(entry.locale);
    const preset = presetById.get(assignment.voice_preset_id);
    return {
      item_id: entry.locale === "zh-CN" ? P3_020_REVIEW_ITEM_IDS[0] : P3_020_REVIEW_ITEM_IDS[1],
      locale: entry.locale,
      line_id: line.line_id,
      character_id: line.character_id,
      character_stable_key: corpus.characters[line.character_id].stable_key,
      prompt_label: entry.locale === "zh-CN" ? "short status line" : "short status line",
      text_sha256: take.provenance.text_sha256,
      voice_preset_id: assignment.voice_preset_id,
      provider_id: preset.provider_id,
      modelpack_id: preset.modelpack_id,
      take_id: take.take_id,
      asset_id: take.asset_id
    };
  });
}

function normalizeAudioInput(audioInputs, itemId) {
  if (!audioInputs) return null;
  if (audioInputs instanceof Map) return audioInputs.get(itemId) ?? null;
  return audioInputs[itemId] ?? null;
}

function assertDecisionShape(decision) {
  if (!["pass_preset", "pass_with_restrictions", "fail"].includes(decision.decision)) {
    throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.INVALID_DECISION, `Invalid P3-020 decision: ${decision.decision}`, {
      blinded_id: decision.blinded_id
    });
  }
  normalizeScores(decision.scores);
  if (decision.decision === "pass_with_restrictions") {
    const restrictions = normalizeStringArray(decision.restrictions);
    if (restrictions.length === 0) {
      throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.MISSING_RESTRICTION, "Restricted pass requires at least one restriction", {
        blinded_id: decision.blinded_id
      });
    }
    assertKnownCodes("restrictions", restrictions, RESTRICTION_CODES, decision.blinded_id);
  }
  if (decision.decision === "fail") {
    const failureReasons = normalizeStringArray(decision.failure_reasons);
    if (failureReasons.length === 0) {
      throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.MISSING_FAILURE_REASON, "Fail decision requires at least one failure reason", {
        blinded_id: decision.blinded_id
      });
    }
    assertKnownCodes("failure_reasons", failureReasons, FAILURE_REASON_CODES, decision.blinded_id);
  }
}

function normalizeScores(scores) {
  const normalized = {};
  for (const field of SCORE_FIELDS) {
    const value = Math.trunc(Number(scores?.[field]));
    if (!Number.isSafeInteger(value) || value < 1 || value > 5) {
      throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.INVALID_SCORE, `Invalid or missing score: ${field}`, { field });
    }
    normalized[field] = value;
  }
  return normalized;
}

function buildPresetDecisions({ items, answerByBlindId }) {
  const groups = { passed: [], restricted: [], failed: [] };
  for (const item of items) {
    if (!item.review) continue;
    const answer = answerByBlindId.get(item.blinded_id);
    const record = {
      blinded_id: item.blinded_id,
      voice_preset_id: answer.voice_preset_id,
      locale: answer.locale,
      line_id: answer.line_id,
      decision: item.review.decision,
      restrictions: item.review.restrictions,
      failure_reasons: item.review.failure_reasons,
      audio_sha256: item.sha256
    };
    if (item.review_state === "passed_human_review") groups.passed.push(record);
    else if (item.review_state === "passed_with_restrictions") groups.restricted.push(record);
    else if (item.review_state === "failed_needs_remediation") groups.failed.push(record);
  }
  return groups;
}

function releaseReason(pack, { allReviewable, allReviewed, failedCount, restrictedCount }) {
  if (!allReviewable) return "Representative dialogue audio is missing; MG-003 cannot be executed.";
  if (!allReviewed) return "MG-003 human dialogue listening review is pending.";
  if (failedCount > 0) return `${failedCount} P3-020 dialogue item(s) failed and require remediation.`;
  if (restrictedCount > 0) return "All items passed MG-003 with restrictions; unrestricted preset publication remains blocked.";
  return "All P3-020 dialogue items passed human MG-003 listening review without restrictions.";
}

function buildScoreSheet(pack) {
  const fields = [
    "blinded_id",
    "locale",
    "line_id",
    ...SCORE_FIELDS,
    "identity_risk_yes_no",
    "decision",
    "restriction_codes",
    "failure_reason_codes",
    "reviewer",
    "reviewed_at",
    "notes"
  ];
  const lines = [fields.map(csvCell).join(",")];
  for (const item of pack.items) {
    lines.push(
      fields.map((field) => csvCell({
        blinded_id: item.blinded_id,
        locale: item.locale,
        line_id: item.line_id
      }[field] ?? "")).join(",")
    );
  }
  return `${lines.join("\n")}\n`;
}

function buildMarkdown(pack) {
  const rows = pack.items
    .map((item) => `| ${item.blinded_id} | ${item.locale} | ${item.line_id} | ${item.relative_path ?? "missing"} | ${item.review_state} |`)
    .join("\n");
  return `# P3-020 Dialogue Listening Review Pack

Status: \`${pack.status}\`

Manual gate: \`${pack.manual_gate.id}\` / \`${pack.manual_gate.status}\`

AI cannot approve this gate. A human reviewer must score every reviewable item
and record pass, restricted pass or fail before dialogue presets can be marked
usable for release.

| Blinded item | Locale | Line | File | Review state |
|---|---|---|---|---|
${rows}

Release: \`${pack.release.can_publish ? "allowed" : "blocked"}\`

Reason: ${pack.release.reason}
`;
}

async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

function baseCorpus() {
  return {
    schema_version: "1.0.0",
    corpus_id: "dialogue.p3_020",
    project_id: PROJECT_ID,
    registered_locales: ["zh-CN", "en-US"],
    characters: {
      [CHARACTER_ID]: {
        character_id: CHARACTER_ID,
        stable_key: "guide",
        display_name: "Guide",
        localized_display_names: { "zh-CN": "向导", "en-US": "Guide" },
        extensions: {}
      }
    },
    lines: [
      {
        line_id: "dlg.review.001",
        character_id: CHARACTER_ID,
        entries: [
          { locale: "zh-CN", text: "准备行动。", text_revision: 1, status: "locked" },
          { locale: "en-US", text: "Ready to move.", text_revision: 1, status: "locked" }
        ],
        tags: ["representative", "p3-020"],
        extensions: {}
      }
    ],
    takes: [
      approvedTake("take.dlg.review.001.zh.001", "zh-CN", VOICE_ZH, "33333333-3333-4333-8333-333333333331", 48000),
      approvedTake("take.dlg.review.001.en.001", "en-US", VOICE_EN, "33333333-3333-4333-8333-333333333332", 72000)
    ],
    extensions: {}
  };
}

function approvedTake(takeId, locale, voicePresetId, assetId, frameCount) {
  return {
    take_id: takeId,
    line_id: "dlg.review.001",
    locale,
    take_index: locale === "zh-CN" ? 1 : 2,
    voice_preset_id: voicePresetId,
    text_revision: 1,
    source_kind: "generated",
    asset_id: assetId,
    audio_contract: { sample_rate_hz: 48000, channels: 1, frame_count: frameCount },
    approval: {
      status: "approved",
      human_approved: true,
      decided_at: "2026-07-15T10:00:00Z",
      decided_by: "audio-lead",
      reason: "approved fixture take for review pack wiring"
    },
    provenance: {
      text_sha256: locale === "zh-CN" ? "c".repeat(64) : "d".repeat(64),
      normalization_version: locale === "zh-CN" ? "zh-normalizer.v1" : "en-g2p.v1",
      provider_id: FAKE_TTS_PROVIDER_ID,
      modelpack_id: locale === "zh-CN" ? "kokoro-zh.local.v1" : "kokoro-en.local.v1",
      seed: locale === "zh-CN" ? 401 : 402
    },
    extensions: {}
  };
}

function baseVoicePresetRegistry() {
  return {
    schema_version: "1.0.0",
    registry_id: "dialogue.voice-presets.p3_020",
    generated_at: "2026-07-15T10:00:00Z",
    presets: [
      preset(VOICE_ZH, "zh-CN"),
      preset(VOICE_EN, "en-US")
    ],
    extensions: {}
  };
}

function preset(voicePresetId, locale) {
  return {
    voice_preset_id: voicePresetId,
    locale,
    display_name: voicePresetId,
    provider_id: locale === "zh-CN" ? "kokoro-zh.local" : "kokoro-en.local",
    modelpack_id: locale === "zh-CN" ? "kokoro-zh.local.v1" : "kokoro-en.local.v1",
    capabilities: ["select", "generate", "export"],
    rights: { license_status: "approved", commercial_use: "approved", evidence_sha256: "a".repeat(64) },
    approval: {
      status: "approved",
      gate_id: "MG-003",
      human_approved: true,
      review_pack_id: "mg003-dialogue-voice-pack-20260715",
      review_pack_sha256: "b".repeat(64),
      reviewed_by: "human-reviewer-001",
      reviewed_at: "2026-07-15T10:00:00Z",
      reason: "Approved fixture voice preset for review pack wiring."
    },
    extensions: {}
  };
}

function baseAssignments() {
  return [
    { character_id: CHARACTER_ID, locale: "zh-CN", voice_preset_id: VOICE_ZH },
    { character_id: CHARACTER_ID, locale: "en-US", voice_preset_id: VOICE_EN }
  ];
}

function normalizeStringArray(value) {
  return Array.isArray(value) ? value.map((item) => String(item)).filter(Boolean) : [];
}

function assertKnownCodes(field, values, allowed, blindedId) {
  const unknown = values.filter((value) => !allowed.includes(value));
  if (unknown.length > 0) {
    throw new P3020DialogueListeningReviewError(P3_020_REVIEW_ERROR.INVALID_DECISION, `Unknown ${field}: ${unknown.join(", ")}`, {
      blinded_id: blindedId,
      unknown
    });
  }
}

function csvCell(value) {
  const text = String(value ?? "");
  if (!/[",\n\r]/u.test(text)) return text;
  return `"${text.replace(/"/gu, '""')}"`;
}

function normalizeSlash(path) {
  return path.replace(/\\/gu, "/");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function fixedNow() {
  return new Date("2026-07-15T10:00:00.000Z");
}
