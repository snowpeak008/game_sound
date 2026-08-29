import { copyFile, mkdir, open, readFile, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DEFAULT_SCREENING_REPORT = ".project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json";
const DEFAULT_OUTPUT = ".project-evidence/tests/PX-048-vocal-listening-pack";
const TASK_ID = "PX-048";
const MANUAL_GATE_ID = "MG-003";

export const PX048_REVIEW_ERROR = Object.freeze({
  INVALID_ARGUMENT: "PX048_REVIEW_INVALID_ARGUMENT",
  UNSUPPORTED_AUDIO: "PX048_REVIEW_UNSUPPORTED_AUDIO",
  AI_APPROVAL_BLOCKED: "PX048_REVIEW_AI_APPROVAL_BLOCKED",
  UNKNOWN_ITEM: "PX048_REVIEW_UNKNOWN_ITEM",
  INVALID_DECISION: "PX048_REVIEW_INVALID_DECISION",
  INVALID_SCORE: "PX048_REVIEW_INVALID_SCORE",
  MISSING_NOTES: "PX048_REVIEW_MISSING_NOTES"
});

const SCORE_FIELDS = Object.freeze([
  "overall_music_quality_1_to_5",
  "vocal_clarity_1_to_5",
  "lyrics_intelligibility_1_to_5",
  "melody_memory_1_to_5",
  "rhythm_groove_1_to_5",
  "arrangement_timbre_1_to_5",
  "emotion_match_1_to_5"
]);

const DECISIONS = Object.freeze(["promote_for_next_iteration", "needs_remediation", "reject"]);

export class Px048VocalListeningReviewError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "Px048VocalListeningReviewError";
    this.code = code;
    this.details = details;
  }
}

export async function buildPx048VocalListeningPack({
  projectRoot = REPO_ROOT,
  screeningReportPath = DEFAULT_SCREENING_REPORT,
  outputDir = DEFAULT_OUTPUT,
  now = () => new Date()
} = {}) {
  const root = resolve(projectRoot);
  const reportPath = resolve(root, screeningReportPath);
  const outputRoot = resolve(root, outputDir);
  const audioRoot = join(outputRoot, "audio");
  await mkdir(audioRoot, { recursive: true });

  const screening = await readJson(reportPath);
  const items = [];
  for (const track of screening.tracks ?? []) {
    for (const candidate of track.selected_candidates ?? []) {
      items.push(await materializeCandidate({ root, outputRoot, audioRoot, track, candidate }));
    }
  }

  const pack = {
    schema_version: 1,
    task: TASK_ID,
    status: items.length > 0 ? "blocked_pending_human_listening_review" : "blocked_no_candidates",
    generated_at: now().toISOString(),
    source: {
      screening_report_path: toProjectPath(root, reportPath),
      screening_status: screening.status,
      screening_generated_at: screening.generated_at,
      expected_tracks: screening.tracks?.length ?? 0,
      selected_candidate_count: items.length
    },
    pack_root: toProjectPath(root, outputRoot),
    manual_gate: {
      id: MANUAL_GATE_ID,
      status: "pending",
      ai_may_approve: false,
      required_reviewer_kind: "human",
      pass_required_for_quality_claim: true
    },
    review_policy: {
      score_fields: [...SCORE_FIELDS],
      score_range: [1, 5],
      decisions: [...DECISIONS],
      notes_required: true,
      ai_decision_allowed: false,
      final_quality_claim_allowed_without_human_review: false
    },
    items,
    boundaries: {
      local_offline_source_development: true,
      model_generation_not_run_by_this_tool: true,
      final_quality_claim: false,
      can_replace_mg003: false,
      provider_green: false
    }
  };
  const reviewTemplate = buildReviewTemplate(pack);
  await writeJson(join(outputRoot, "manifest.json"), pack);
  await writeJson(join(outputRoot, "human-review-template.json"), reviewTemplate);
  await writeFile(join(outputRoot, "score-sheet.csv"), buildScoreSheet(pack), "utf8");
  await writeFile(join(outputRoot, "README.md"), buildReadme(pack), "utf8");
  return {
    status: pack.status,
    packRoot: outputRoot,
    manifestPath: join(outputRoot, "manifest.json"),
    reviewTemplatePath: join(outputRoot, "human-review-template.json"),
    scoreSheetPath: join(outputRoot, "score-sheet.csv"),
    readmePath: join(outputRoot, "README.md"),
    pack,
    reviewTemplate
  };
}

export function applyPx048VocalListeningReview({ pack, reviewer, decisions } = {}) {
  if (!pack || !Array.isArray(pack.items)) {
    throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.INVALID_ARGUMENT, "pack with items is required");
  }
  if (!reviewer || reviewer.kind !== "human") {
    throw new Px048VocalListeningReviewError(
      PX048_REVIEW_ERROR.AI_APPROVAL_BLOCKED,
      "PX-048 vocal listening review requires a human reviewer",
      { reviewer_kind: reviewer?.kind ?? null }
    );
  }

  const itemById = new Map(pack.items.map((item) => [item.item_id, item]));
  const next = structuredClone(pack);
  const nextItemById = new Map(next.items.map((item) => [item.item_id, item]));
  for (const decision of decisions ?? []) {
    const original = itemById.get(decision.item_id);
    const item = nextItemById.get(decision.item_id);
    if (!original || !item) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNKNOWN_ITEM, `Unknown review item: ${decision.item_id}`);
    }
    validateDecision(decision);
    item.review = {
      reviewer,
      decision: decision.decision,
      scores: normalizeScores(decision.scores),
      notes: decision.notes,
      reviewed_at: decision.reviewed_at ?? "manual_timestamp_required",
      asset_model_hash_linked: original.sha256
    };
    item.review_state = decision.decision === "promote_for_next_iteration" ? "passed_human_source_review" : "failed_needs_iteration";
    item.can_claim_final_quality = false;
  }

  const promoted = next.items.filter((item) => item.review?.decision === "promote_for_next_iteration");
  const reviewed = next.items.filter((item) => item.review);
  const failed = next.items.filter((item) => item.review?.decision && item.review.decision !== "promote_for_next_iteration");
  next.status =
    reviewed.length === 0
      ? "blocked_pending_human_listening_review"
      : promoted.length > 0
        ? "human_source_review_recorded"
        : "all_reviewed_candidates_need_remediation";
  next.manual_gate.status = "pending";
  next.review_summary = {
    reviewed_count: reviewed.length,
    promoted_for_next_iteration_count: promoted.length,
    failed_or_rejected_count: failed.length,
    final_quality_claim: false,
    provider_green: false
  };
  return next;
}

async function materializeCandidate({ root, outputRoot, audioRoot, track, candidate }) {
  const itemId = `${safeId(track.track_id)}-rank-${String(candidate.rank).padStart(2, "0")}`;
  const targetName = `${itemId}-${safeId(candidate.focus)}-seed-${candidate.seed}.wav`;
  const targetPath = join(audioRoot, targetName);
  const sourcePath = resolveAudioPath(root, candidate.normalized_audio?.path);
  await copyFile(sourcePath, targetPath);
  const bytes = await readFile(targetPath);
  const wav = await probeListeningWavFile(targetPath);
  return {
    item_id: itemId,
    track_id: track.track_id,
    title: track.title,
    rank: candidate.rank,
    preset_id: candidate.preset_id,
    focus: candidate.focus,
    seed: candidate.seed,
    machine_score: candidate.score,
    relative_path: toProjectPath(outputRoot, targetPath),
    source_audio_path: candidate.normalized_audio?.path ?? null,
    sha256: sha256Bytes(bytes),
    bytes: bytes.byteLength,
    audio: {
      sample_rate_hz: wav.sample_rate_hz,
      channels: wav.channels,
      frame_count: wav.frame_count,
      duration_seconds: Math.round((wav.frame_count / wav.sample_rate_hz) * 1000) / 1000,
      codec: wav.codec
    },
    machine_qa: candidate.qa ?? null,
    review_state: "pending_human_review",
    human_review_required: true,
    final_quality_claim: false,
    can_claim_final_quality: false,
    required_review_fields: [
      "reviewer.kind=human",
      `decision=${DECISIONS.join("|")}`,
      ...SCORE_FIELDS,
      "notes",
      "reviewed_at",
      "asset/model/hash link"
    ]
  };
}

function buildReviewTemplate(pack) {
  return {
    schema_version: 1,
    task: TASK_ID,
    source_manifest: "manifest.json",
    reviewer: {
      kind: "human",
      id: "manual-reviewer",
      display_name: "",
      reviewed_at: "manual_timestamp_required"
    },
    decisions: pack.items.map((item) => ({
      item_id: item.item_id,
      decision: "needs_remediation",
      scores: Object.fromEntries(SCORE_FIELDS.map((field) => [field, null])),
      notes: "",
      reviewed_at: "manual_timestamp_required"
    })),
    boundary: {
      ai_may_approve: false,
      final_quality_claim: false,
      provider_green: false
    }
  };
}

function validateDecision(decision) {
  if (!DECISIONS.includes(decision.decision)) {
    throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.INVALID_DECISION, `Invalid PX-048 decision: ${decision.decision}`, {
      item_id: decision.item_id
    });
  }
  if (typeof decision.notes !== "string" || decision.notes.trim().length === 0) {
    throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.MISSING_NOTES, "PX-048 review notes are required", {
      item_id: decision.item_id
    });
  }
  normalizeScores(decision.scores);
}

function normalizeScores(scores = {}) {
  const normalized = {};
  for (const field of SCORE_FIELDS) {
    const value = Number(scores[field]);
    if (!Number.isInteger(value) || value < 1 || value > 5) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.INVALID_SCORE, `Invalid PX-048 score for ${field}`, {
        field,
        value: scores[field]
      });
    }
    normalized[field] = value;
  }
  return normalized;
}

function buildScoreSheet(pack) {
  const header = ["item_id", "title", "rank", "focus", "seed", "decision", ...SCORE_FIELDS, "notes", "reviewed_at"];
  const rows = pack.items.map((item) =>
    [
      item.item_id,
      item.title,
      item.rank,
      item.focus,
      item.seed,
      "",
      ...SCORE_FIELDS.map(() => ""),
      "",
      ""
    ]
      .map(csvCell)
      .join(",")
  );
  return `${header.join(",")}\n${rows.join("\n")}\n`;
}

function buildReadme(pack) {
  const rows = pack.items
    .map(
      (item) =>
        `| ${item.item_id} | ${item.title} | ${item.rank} | ${item.focus} | ${item.seed} | ${item.relative_path} | ${item.sha256} |`
    )
    .join("\n");
  return `# PX-048 Vocal Listening Pack

Status: \`${pack.status}\`

Manual gate: \`${pack.manual_gate.id}\` / \`${pack.manual_gate.status}\`

AI cannot approve this review. These files are top technical candidates from
PX-047, but musical quality still requires human listening.

| Item | Title | Rank | Focus | Seed | File | SHA-256 |
|---|---|---:|---|---:|---|---|
${rows}

Use \`score-sheet.csv\` or \`human-review-template.json\` to record human
listening decisions. Passing here means source-development promotion only, not
final quality, MG-003 release approval or provider green.
`;
}

function csvCell(value) {
  const text = String(value ?? "");
  return /[",\n\r]/u.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

function safeId(value) {
  return String(value).toLowerCase().replace(/[^a-z0-9]+/gu, "-").replace(/^-|-$/gu, "");
}

function resolveAudioPath(root, value) {
  if (!value) {
    throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.INVALID_ARGUMENT, "candidate audio path is missing");
  }
  return isAbsolute(value) ? value : resolve(root, value);
}

async function probeListeningWavFile(sourcePath) {
  const file = await open(sourcePath, "r");
  try {
    const { size } = await file.stat();
    if (size < 44) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 WAV file is too small", { sourcePath });
    }
    const riff = await readExact(file, 0, 12);
    if (riff.toString("ascii", 0, 4) !== "RIFF" || riff.toString("ascii", 8, 12) !== "WAVE") {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 audio is not a RIFF/WAVE file", { sourcePath });
    }

    let offset = 12;
    let format = null;
    let data = null;
    while (offset + 8 <= size) {
      const chunkHeader = await readExact(file, offset, 8);
      const chunkId = chunkHeader.toString("ascii", 0, 4);
      const chunkSize = chunkHeader.readUInt32LE(4);
      const chunkStart = offset + 8;
      const chunkEnd = chunkStart + chunkSize;
      if (chunkEnd > size) {
        throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 WAV chunk exceeds file length", {
          sourcePath,
          chunkId,
          chunkSize
        });
      }

      if (chunkId === "fmt ") {
        if (chunkSize < 16) {
          throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 WAV fmt chunk is too small", { sourcePath });
        }
        const fmt = await readExact(file, chunkStart, Math.min(chunkSize, 40));
        format = {
          audio_format: fmt.readUInt16LE(0),
          channels: fmt.readUInt16LE(2),
          sample_rate_hz: fmt.readUInt32LE(4),
          byte_rate: fmt.readUInt32LE(8),
          block_align: fmt.readUInt16LE(12),
          bits_per_sample: fmt.readUInt16LE(14)
        };
      } else if (chunkId === "data") {
        data = {
          data_offset: chunkStart,
          data_bytes: chunkSize
        };
      }

      if (format && data) break;
      offset = chunkEnd + (chunkSize % 2);
    }

    if (!format || !data) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 WAV is missing fmt or data chunks", { sourcePath });
    }
    if (!isSupportedListeningWavFormat(format)) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 WAV format is unsupported", { sourcePath, format });
    }
    if (format.sample_rate_hz !== 48_000) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 review pack requires 48000 Hz WAV", { sourcePath, format });
    }
    if (data.data_bytes % format.block_align !== 0) {
      throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "PX-048 WAV data is not frame-aligned", {
        sourcePath,
        data_bytes: data.data_bytes,
        block_align: format.block_align
      });
    }

    return {
      fileSize: size,
      container: "wav",
      codec: format.audio_format === 3 ? "pcm_f32le" : `pcm_s${format.bits_per_sample}le`,
      audio_format: format.audio_format,
      sample_rate_hz: format.sample_rate_hz,
      channels: format.channels,
      bits_per_sample: format.bits_per_sample,
      block_align: format.block_align,
      frame_count: data.data_bytes / format.block_align,
      data_offset: data.data_offset,
      data_bytes: data.data_bytes
    };
  } finally {
    await file.close();
  }
}

async function readExact(file, position, length) {
  const buffer = Buffer.alloc(length);
  const { bytesRead } = await file.read(buffer, 0, length, position);
  if (bytesRead !== length) {
    throw new Px048VocalListeningReviewError(PX048_REVIEW_ERROR.UNSUPPORTED_AUDIO, "unexpected EOF while reading PX-048 WAV header");
  }
  return buffer;
}

function isSupportedListeningWavFormat(format) {
  if (!Number.isInteger(format.channels) || format.channels < 1 || format.channels > 2) return false;
  if (![16, 24, 32].includes(format.bits_per_sample)) return false;
  if (format.audio_format === 1) return true;
  if (format.audio_format === 3) return format.bits_per_sample === 32;
  return format.audio_format === 65534;
}

function toProjectPath(root, absolutePath) {
  return relative(root, absolutePath).replaceAll("\\", "/");
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function writeJson(path, value) {
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function parseArgs(argv) {
  const args = {
    screeningReportPath: DEFAULT_SCREENING_REPORT,
    outputDir: DEFAULT_OUTPUT
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--screening-report") args.screeningReportPath = argv[++index];
    else if (arg === "--output") args.outputDir = argv[++index];
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return args;
}

async function main() {
  const result = await buildPx048VocalListeningPack(parseArgs(process.argv.slice(2)));
  console.log(JSON.stringify({ status: result.status, packRoot: result.packRoot, item_count: result.pack.items.length }, null, 2));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
