import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

const rootKeys = new Set([
  "schema_version",
  "project_id",
  "revision",
  "display_name",
  "saved_at",
  "audio_settings",
  "assets",
  "timelines",
  "characters",
  "character_voice_assignments",
  "extensions",
]);

const schemaRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../..", "schemas");
const projectSchemaDependencies = Object.freeze([
  "music/arrangement-intent.v1.schema.json",
  "music/section-arrangement-plan.v1.schema.json",
  "music/music-quality-disposition.v1.schema.json",
  "music/music-generation-request.v2.schema.json",
  "music/music-design-plan.v2.schema.json",
  "project/timbre-music-arrangement-extension.v1.schema.json",
  "sfx/system-interaction-production-cell-target.v1.schema.json",
  "sfx/system-interaction-event-score.v1.schema.json",
  "sfx/system-interaction-candidate-preflight-receipt.v1.schema.json",
  "sfx/system-interaction-candidate-review-pack.v1.schema.json",
  "sfx/system-interaction-candidate-human-review.v1.schema.json",
  "project/system-interaction-reviewed-candidate-lineage.v1.schema.json",
  "project/system-interaction-reviewed-assets-extension.v1.schema.json",
]);

export function compileProjectDocument(schema) {
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  for (const relativePath of projectSchemaDependencies) {
    ajv.addSchema(JSON.parse(readFileSync(resolve(schemaRoot, relativePath), "utf8")));
  }
  const validateSchema = ajv.compile(schema);

  return (document) => {
    const errors = [];
    if (!validateSchema(document)) {
      errors.push(...(validateSchema.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`));
      return { valid: false, errors };
    }

    if (Object.keys(document).some((key) => !rootKeys.has(key))) errors.push("/ contains unknown core state");
    if (Number(document.schema_version.split(".")[0]) !== 1) errors.push("/schema_version unsupported major version");

    const assetIds = new Set(Object.keys(document.assets));
    for (const [assetId, asset] of Object.entries(document.assets)) {
      if (asset.asset_id !== assetId) errors.push(`/assets/${assetId} asset_id does not match its registry key`);
      if (!isCanonicalRelativePath(asset.relative_path)) errors.push(`/assets/${assetId}/relative_path is not canonical and project-relative`);
    }

    const reviewedAssets = document.extensions["timbre.system-interaction-reviewed-assets"]?.assets ?? {};
    for (const [assetId, lineage] of Object.entries(reviewedAssets)) {
      const asset = document.assets[assetId];
      if (!asset) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} references a missing asset`);
      if (lineage.assetId !== assetId) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} assetId does not match its registry key`);
      if (asset && lineage.mediaSha256 !== asset.media_sha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} mediaSha256 does not match its asset`);
      if (lineage.anchorScore?.theme_id !== lineage.themeId || lineage.anchorScore?.event_id !== lineage.anchorEventId) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} anchorScore identity does not match lineage`);
      if (lineage.candidateScore?.theme_id !== lineage.themeId || lineage.candidateScore?.event_id !== lineage.candidateEventId || lineage.candidateScore?.anchor_event_id !== lineage.anchorEventId || lineage.candidateScore?.engine_source_sha256 !== lineage.engineSourceSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} candidateScore identity does not match lineage`);
      if (lineage.preflightReceipt?.theme_id !== lineage.themeId || lineage.preflightReceipt?.anchor_event_id !== lineage.anchorEventId || lineage.preflightReceipt?.candidate_event_id !== lineage.candidateEventId || lineage.preflightReceipt?.anchor_score_sha256 !== lineage.anchorScoreSha256 || lineage.preflightReceipt?.candidate_score_sha256 !== lineage.candidateScoreSha256 || lineage.preflightReceipt?.engine_source_sha256 !== lineage.engineSourceSha256 || lineage.preflightReceipt?.candidate_wav_sha256 !== lineage.mediaSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} preflightReceipt identity does not match lineage`);
      if (lineage.reviewPackManifest?.productionTarget?.eventId !== lineage.productionTarget?.eventId || lineage.reviewPackManifest?.productionTarget?.styleId !== lineage.productionTarget?.styleId) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} reviewPackManifest target does not match lineage`);
      if (lineage.humanReview?.productionTarget?.eventId !== lineage.productionTarget?.eventId || lineage.humanReview?.productionTarget?.styleId !== lineage.productionTarget?.styleId) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} humanReview target does not match lineage`);
      if (sha256Canonical(lineage.anchorScore) !== lineage.anchorScoreSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} anchorScore hash does not match lineage`);
      if (sha256Canonical(lineage.candidateScore) !== lineage.candidateScoreSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} candidateScore hash does not match lineage`);
      if (sha256Canonical(lineage.preflightReceipt) !== lineage.preflightReceiptSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} preflightReceipt hash does not match lineage`);
      const manifest = lineage.reviewPackManifest;
      const manifestContent = {
        contract: manifest.contract,
        themeId: manifest.themeId,
        anchorEventId: manifest.anchorEventId,
        productionTarget: manifest.productionTarget,
        productionReachable: manifest.productionReachable,
        items: manifest.items,
      };
      const expectedPackageSha256 = sha256Canonical(manifestContent);
      if (manifest.packageSha256 !== expectedPackageSha256 || manifest.packageId !== `system_review_${expectedPackageSha256.slice(0, 16)}` || lineage.reviewPackSha256 !== expectedPackageSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} reviewPackManifest hash does not match lineage`);
      const review = lineage.humanReview;
      const reviewedItem = manifest.items.find((item) => item.slotId === review.slotId);
      if (!reviewedItem || review.packageId !== manifest.packageId || review.packageSha256 !== manifest.packageSha256 || review.candidateScoreSha256 !== lineage.candidateScoreSha256 || review.candidateWavSha256 !== lineage.mediaSha256 || review.preflightReceiptSha256 !== lineage.preflightReceiptSha256 || reviewedItem.candidateEventId !== lineage.candidateEventId || reviewedItem.candidateScoreSha256 !== lineage.candidateScoreSha256 || reviewedItem.candidateWavSha256 !== lineage.mediaSha256 || reviewedItem.preflightReceiptSha256 !== lineage.preflightReceiptSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} humanReview binding does not match lineage`);
      if (sha256Canonical(review) !== lineage.humanReviewSha256) errors.push(`/extensions/timbre.system-interaction-reviewed-assets/assets/${assetId} humanReview hash does not match lineage`);
    }

    const trackIds = new Set();
    const clipIds = new Set();
    for (const track of document.timelines) {
      if (trackIds.has(track.track_id)) errors.push(`/timelines duplicate track_id ${track.track_id}`);
      trackIds.add(track.track_id);
      for (const clip of track.clips) {
        if (clipIds.has(clip.clip_id)) errors.push(`/timelines duplicate clip_id ${clip.clip_id}`);
        clipIds.add(clip.clip_id);
        const asset = document.assets[clip.asset_id];
        if (!assetIds.has(clip.asset_id) || !asset) {
          errors.push(`/timelines clip ${clip.clip_id} references a missing asset`);
          continue;
        }
        if (clip.source_end_frame <= clip.source_start_frame) errors.push(`/timelines clip ${clip.clip_id} has an empty source range`);
        if (clip.source_end_frame > asset.frame_count) errors.push(`/timelines clip ${clip.clip_id} exceeds the asset frame count`);
      }
    }

    const characterIds = new Set(Object.keys(document.characters));
    for (const [characterId, character] of Object.entries(document.characters)) {
      if (character.character_id !== characterId) errors.push(`/characters/${characterId} character_id does not match its registry key`);
    }
    const assignmentKeys = new Set();
    for (const assignment of document.character_voice_assignments) {
      if (!characterIds.has(assignment.character_id)) errors.push("/character_voice_assignments references a missing character");
      const key = `${assignment.character_id}\u0000${assignment.locale}`;
      if (assignmentKeys.has(key)) errors.push("/character_voice_assignments duplicates character+locale");
      assignmentKeys.add(key);
    }

    return { valid: errors.length === 0, errors };
  };
}

function sha256Canonical(value) {
  return createHash("sha256").update(canonicalJson(value), "utf8").digest("hex");
}

function canonicalJson(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
}

export function isCanonicalRelativePath(value) {
  if (typeof value !== "string" || value.length === 0 || value.startsWith("/") || value.includes("\\")) return false;
  if (/^[A-Za-z]:/u.test(value) || /[<>:"|?*\u0000-\u001f]/u.test(value)) return false;
  const segments = value.split("/");
  return segments.every(
    (segment) => segment.length > 0 && segment !== "." && segment !== ".." && !segment.endsWith(".") && !segment.endsWith(" "),
  );
}

async function main() {
  const [schemaPath, documentPath] = process.argv.slice(2);
  if (!schemaPath || !documentPath) throw new Error("Usage: validate-project-document <schema> <document>");
  const schema = JSON.parse(await readFile(schemaPath, "utf8"));
  const document = JSON.parse(await readFile(documentPath, "utf8"));
  const result = compileProjectDocument(schema)(document);
  if (!result.valid) {
    for (const error of result.errors) console.error(error);
    process.exitCode = 1;
    return;
  }
  console.log(`VALID ${documentPath} revision=${document.revision}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main();
}
