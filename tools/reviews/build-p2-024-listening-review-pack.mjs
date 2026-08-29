import { createHash } from "node:crypto";
import { copyFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";

import { runPhase2SfxBgmE2E } from "../e2e/phase2-sfx-bgm-e2e.mjs";
import { probeWavFile } from "../project-document/peak-cache.mjs";

export const P2_024_REVIEW_ERROR = Object.freeze({
  INVALID_ARGUMENT: "P2_024_REVIEW_INVALID_ARGUMENT",
  AI_APPROVAL_BLOCKED: "P2_024_REVIEW_AI_APPROVAL_BLOCKED",
  UNKNOWN_ITEM: "P2_024_REVIEW_UNKNOWN_ITEM",
  INVALID_DECISION: "P2_024_REVIEW_INVALID_DECISION"
});

const TASK_ID = "P2-024";
const MANUAL_GATE_ID = "MG-003";

export class P2024ListeningReviewError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "P2024ListeningReviewError";
    this.code = code;
    this.details = details;
  }
}

export async function buildP2024ListeningReviewPack({ root } = {}) {
  if (!root) {
    throw new P2024ListeningReviewError(P2_024_REVIEW_ERROR.INVALID_ARGUMENT, "root is required");
  }
  const packRoot = join(resolve(root), "p2-024-listening-review-pack");
  await rm(packRoot, { recursive: true, force: true });
  await mkdir(packRoot, { recursive: true });

  const sourceRoot = join(packRoot, "source-e2e");
  const sourceReport = await runPhase2SfxBgmE2E({ root: sourceRoot, keepTemp: true });
  const audioRoot = join(packRoot, "audio");
  await mkdir(audioRoot, { recursive: true });

  const sfxSource = join(sourceRoot, "sfx-project", "exports", "unity", "sfx", "ui-confirm.wav");
  const bgmSource = join(sourceRoot, "bgm-project", "audio", "bgm-loop.wav");
  const sfxTarget = join(audioRoot, "sfx-ui-confirm.wav");
  const bgmTarget = join(audioRoot, "bgm-crafting-loop.wav");
  await copyFile(sfxSource, sfxTarget);
  await copyFile(bgmSource, bgmTarget);

  const items = [
    await reviewItem({
      packRoot,
      itemId: "p2-024-sfx-ui-confirm",
      kind: "sfx",
      title: "UI confirm SFX",
      targetPath: sfxTarget,
      source: {
        e2e_batch_id: sourceReport.sfx.batch_id,
        unity_bundle_id: sourceReport.sfx.unity_bundle_id,
        rights_closure_status: sourceReport.sfx.rights_closure_status,
        provider_id: "sfx.internal_procedural_dsp",
        model_ref: "internal procedural DSP fixture",
        asset_or_bundle_ref: sourceReport.sfx.unity_bundle_id
      }
    }),
    await reviewItem({
      packRoot,
      itemId: "p2-024-bgm-crafting-loop",
      kind: "bgm",
      title: "Crafting loop BGM",
      targetPath: bgmTarget,
      source: {
        e2e_batch_id: sourceReport.bgm.batch_id,
        marker_session_id: sourceReport.bgm.marker_session_id,
        music_graph_bundle_id: sourceReport.bgm.music_graph_bundle_id,
        loop_metrics_classification: sourceReport.bgm.loop_metrics_classification,
        provider_id: "music.fake.descriptor_v1",
        model_ref: "fixture provider, not approved real model",
        asset_or_bundle_ref: sourceReport.bgm.music_graph_bundle_id
      }
    })
  ];

  const pack = {
    schema_version: 1,
    task_id: TASK_ID,
    status: "blocked_pending_mg003",
    generated_at: "2026-07-15T08:00:00.000Z",
    pack_root: packRoot,
    manual_gate: {
      id: MANUAL_GATE_ID,
      status: "pending",
      ai_may_approve: false,
      required_reviewer_kind: "human",
      pass_required_for_release: true
    },
    source_e2e: {
      status: sourceReport.status,
      offline_contract: sourceReport.offline_contract,
      sfx: sourceReport.sfx,
      bgm: sourceReport.bgm
    },
    items,
    remediation_policy: {
      fail_or_needs_remediation_blocks_release: true,
      fail_action: "do_not_publish_create_remediation_item",
      pass_list_must_link_asset_model_hash: true
    },
    release: {
      can_publish: false,
      reason: "MG-003 human listening review is pending."
    }
  };

  const jsonPath = join(packRoot, "p2-024-listening-review-pack.json");
  const markdownPath = join(packRoot, "P2-024_LISTENING_REVIEW.md");
  await writeJson(jsonPath, pack);
  await writeFile(markdownPath, buildMarkdown(pack), "utf8");
  return {
    status: pack.status,
    packRoot,
    jsonPath,
    markdownPath,
    pack
  };
}

export function applyP2024ListeningReviewDecisions({ pack, reviewer, decisions } = {}) {
  if (!pack || !Array.isArray(pack.items)) {
    throw new P2024ListeningReviewError(P2_024_REVIEW_ERROR.INVALID_ARGUMENT, "pack with items is required");
  }
  if (!reviewer || reviewer.kind !== "human") {
    throw new P2024ListeningReviewError(
      P2_024_REVIEW_ERROR.AI_APPROVAL_BLOCKED,
      "MG-003 listening review requires a human reviewer",
      { reviewer_kind: reviewer?.kind ?? null }
    );
  }
  const decisionByItem = new Map((decisions ?? []).map((decision) => [decision.item_id, decision]));
  const next = structuredClone(pack);
  for (const item of next.items) {
    const decision = decisionByItem.get(item.item_id);
    if (!decision) continue;
    if (!["pass", "fail", "needs_remediation"].includes(decision.decision)) {
      throw new P2024ListeningReviewError(P2_024_REVIEW_ERROR.INVALID_DECISION, `Invalid listening review decision: ${decision.decision}`, {
        item_id: item.item_id
      });
    }
    item.review = {
      reviewer,
      decision: decision.decision,
      notes: decision.notes ?? "",
      reviewed_at: decision.reviewed_at ?? "manual_timestamp_required",
      asset_model_hash_linked: item.sha256
    };
    item.review_state = decision.decision === "pass" ? "passed_human_review" : "failed_needs_remediation";
    item.can_publish = decision.decision === "pass";
  }
  const reviewedItems = next.items.filter((item) => item.review_state !== "pending_human_review");
  const failedItems = next.items.filter((item) => item.review_state === "failed_needs_remediation");
  const allPassed = next.items.length > 0 && next.items.every((item) => item.review_state === "passed_human_review");
  next.status = allPassed ? "passed_human_review" : failedItems.length > 0 ? "failed_needs_remediation" : "blocked_pending_mg003";
  next.manual_gate.status = allPassed ? "passed" : "pending";
  next.release.can_publish = allPassed;
  next.release.reason = allPassed
    ? "All P2-024 items passed human MG-003 listening review."
    : failedItems.length > 0
      ? "At least one P2-024 item needs remediation."
      : `${reviewedItems.length}/${next.items.length} P2-024 items reviewed; MG-003 remains pending.`;
  return next;
}

async function reviewItem({ packRoot, itemId, kind, title, targetPath, source }) {
  const bytes = await readFile(targetPath);
  const wav = await probeWavFile(targetPath);
  return {
    item_id: itemId,
    kind,
    title,
    relative_path: normalizeSlash(relative(packRoot, targetPath)),
    sha256: sha256Bytes(bytes),
    bytes: bytes.byteLength,
    audio: {
      sample_rate_hz: wav.sample_rate_hz,
      channels: wav.channels,
      frame_count: wav.frame_count,
      duration_seconds: Math.round((wav.frame_count / wav.sample_rate_hz) * 1000) / 1000,
      codec: wav.codec
    },
    source,
    review_state: "pending_human_review",
    mg003_required: true,
    can_publish: false,
    required_review_fields: [
      "reviewer.kind=human",
      "decision=pass|fail|needs_remediation",
      "notes",
      "reviewed_at",
      "asset/model/hash link"
    ]
  };
}

function buildMarkdown(pack) {
  const rows = pack.items
    .map((item) => `| ${item.item_id} | ${item.kind} | ${item.relative_path} | ${item.sha256} | ${item.review_state} |`)
    .join("\n");
  return `# P2-024 Listening Review Pack

Status: \`${pack.status}\`

Manual gate: \`${pack.manual_gate.id}\` / \`${pack.manual_gate.status}\`

AI cannot approve this gate. A human reviewer must record pass/fail/remediation
for every item before any SFX/BGM representative asset is publishable.

| Item | Kind | File | SHA-256 | Review state |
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

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function normalizeSlash(path) {
  return path.replace(/\\/gu, "/");
}
