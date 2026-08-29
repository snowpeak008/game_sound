import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  sha256Canonical,
  validateRootAnchorBinding,
  validateRootComparisonHumanReview,
  validateRootComparisonReviewPack,
} from "../../tools/sfx/system-interaction-standard-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const json = (path) => JSON.parse(readFileSync(resolve(root, path), "utf8"));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const authoritySpecs = [
  {
    reviewItemId: "style_a",
    slug: "polymer-dimple",
    displayName: "柔毡陷扣",
    audioFile: "01-polymer-dimple.wav",
    mechanismSummary: "聚合物凹点越过中心后短促回稳",
    causalSummary: "手指施力、越过阻力边界、选择成立",
  },
  {
    reviewItemId: "style_b",
    slug: "porcelain-point",
    displayName: "瓷点轻触",
    audioFile: "02-porcelain-point.wav",
    mechanismSummary: "瓷质点触与受控微共振快速收束",
    causalSummary: "点触发生、焦点被确认、余振立即阻尼",
  },
  {
    reviewItemId: "style_c",
    slug: "raster-logic",
    displayName: "栅格逻辑",
    audioFile: "03-raster-logic.wav",
    mechanismSummary: "栅格状态边沿与单次逻辑锁定",
    causalSummary: "离散边沿出现、菜单状态翻转、逻辑落定",
  },
];

function rootAuthority(spec) {
  return {
    binding: json(`schemas/sfx/qualification/system-interaction-root-anchor-binding.${spec.slug}-menu-item-selected.v1.json`),
    brief: json(`schemas/sfx/qualification/system-interaction-root-anchor-brief.${spec.slug}-menu-item-selected.v1.json`),
    score: json(`schemas/sfx/qualification/system-interaction-event-score.${spec.slug}-menu-item-selected-root.v1.json`),
  };
}

function rootTarget(binding) {
  return {
    contract: "timbre_system_interaction_root_anchor_review_target_v1",
    bindingId: binding.bindingId,
    bindingSha256: sha256Canonical(binding),
    approvalManifestId: binding.approvalManifestId,
    catalogId: binding.catalogId,
    catalogVersion: binding.catalogVersion,
    requiredProfileId: binding.requiredProfileId,
    slotId: binding.slotId,
    themeId: binding.themeId,
    eventId: binding.eventId,
    scoreSha256: binding.scoreSha256,
    briefId: binding.briefId,
    briefSha256: binding.briefSha256,
    styleId: binding.styleId,
  };
}

function rehashRootPack(rootPack) {
  const packageSha256 = sha256Canonical({
    contract: rootPack.contract,
    rootTarget: rootPack.rootTarget,
    productionReachable: rootPack.productionReachable,
    item: rootPack.item,
  });
  rootPack.packageSha256 = packageSha256;
  rootPack.packageId = `system_root_review_${packageSha256.slice(0, 16)}`;
}

function rehashComparisonPack(pack) {
  const packageSha256 = sha256Canonical({
    contract: pack.contract,
    eventId: pack.eventId,
    catalogSlotId: pack.catalogSlotId,
    productionReachable: pack.productionReachable,
    items: pack.items,
  });
  pack.packageSha256 = packageSha256;
  pack.packageId = `system_root_comparison_${packageSha256.slice(0, 16)}`;
}

function buildFixture(t) {
  const directory = mkdtempSync(join(tmpdir(), "timbre-batch72-node-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const rootPackManifestPaths = {};
  const items = authoritySpecs.map((spec, index) => {
    const { binding } = rootAuthority(spec);
    const rootPack = {
      contract: "timbre_system_interaction_root_anchor_review_pack_v1",
      packageId: "system_root_review_0000000000000000",
      packageSha256: "0".repeat(64),
      rootTarget: rootTarget(binding),
      productionReachable: false,
      item: {
        slotId: "candidate_01",
        eventId: "menu_item_selected",
        scoreSha256: binding.scoreSha256,
        wavSha256: String(index + 1).repeat(64),
        preflightReceiptSha256: String(index + 4).repeat(64),
      },
    };
    rehashRootPack(rootPack);
    const manifestBytes = Buffer.from(`${JSON.stringify(rootPack, null, 2)}\n`, "utf8");
    const manifestPath = join(directory, `${spec.reviewItemId}.root-pack.json`);
    writeFileSync(manifestPath, manifestBytes);
    rootPackManifestPaths[spec.reviewItemId] = manifestPath;
    return {
      reviewItemId: spec.reviewItemId,
      order: index + 1,
      displayName: spec.displayName,
      mechanismSummary: spec.mechanismSummary,
      causalSummary: spec.causalSummary,
      forbiddenInterpretations: ["通用电子提示音", "奖励铃声", "仅改变音高的同族变体"],
      audioFile: spec.audioFile,
      rootPackManifestSha256: sha256(manifestBytes),
      rootPack,
    };
  });
  const pack = {
    contract: "timbre_system_interaction_root_comparison_review_pack_v1",
    packageId: "system_root_comparison_0000000000000000",
    packageSha256: "0".repeat(64),
    eventId: "menu_item_selected",
    catalogSlotId: "select",
    productionReachable: false,
    items,
  };
  rehashComparisonPack(pack);
  const reviewedAtUtc = "2026-08-23T14:30:00.000Z";
  const reviews = items.map((item, index) => ({
    reviewItemId: item.reviewItemId,
    rootReview: {
      contract: "timbre_system_interaction_root_anchor_human_review_v1",
      reviewId: `root_review_${String(index + 1).padStart(2, "0")}`,
      reviewerId: "human_reviewer",
      reviewedAtUtc,
      packageId: item.rootPack.packageId,
      packageSha256: item.rootPack.packageSha256,
      slotId: item.rootPack.item.slotId,
      scoreSha256: item.rootPack.item.scoreSha256,
      wavSha256: item.rootPack.item.wavSha256,
      preflightReceiptSha256: item.rootPack.item.preflightReceiptSha256,
      rootTarget: item.rootPack.rootTarget,
      eventClarity: index > 0,
      causalCoherence: true,
      themeIdentityClear: index === 2,
      comfort: index > 0,
      repetitionSuitable: index > 0,
      productionUsable: index === 2,
      qualityTier: ["reject", "marginal", "solid"][index],
      decisionConfidence: "high",
      notes: index === 0 ? "  保留首尾空格的原始文字，  " : `候选 ${index + 1} 原始文字`,
      humanReviewComplete: true,
      productionQualificationGranted: false,
    },
  }));
  const ids = items.map(({ reviewItemId }) => reviewItemId);
  const response = {
    contract: "timbre_system_interaction_root_comparison_human_review_v1",
    reviewId: "root_comparison_review_01",
    reviewerId: "human_reviewer",
    reviewedAtUtc,
    packageId: pack.packageId,
    packageSha256: pack.packageSha256,
    reviews,
    sameFamilyPairs: [
      { left: ids[0], right: ids[1], relationship: "same_family_minor_variant", notes: "  AB 原样，  " },
      { left: ids[0], right: ids[2], relationship: "independent", notes: "AC 原样" },
      { left: ids[1], right: ids[2], relationship: "uncertain", notes: "BC 原样" },
    ],
    humanReviewComplete: true,
    productionQualificationGranted: false,
  };
  return { directory, pack, response, rootPackManifestPaths };
}

test("Batch 72 comparison validators close three root packs to raw manifest bytes and full human evidence", (t) => {
  const { pack, response, rootPackManifestPaths } = buildFixture(t);
  assert.deepEqual(validateRootComparisonReviewPack(pack, { rootPackManifestPaths }), []);
  assert.deepEqual(validateRootComparisonHumanReview(response, pack, { rootPackManifestPaths }), []);
  assert.equal(response.reviews[0].rootReview.notes, "  保留首尾空格的原始文字，  ");
  assert.equal(response.sameFamilyPairs[0].notes, "  AB 原样，  ");
  assert.deepEqual(response.sameFamilyPairs.map(({ relationship }) => relationship), [
    "same_family_minor_variant", "independent", "uncertain",
  ]);
});

test("root authority closes causal phase count and active span to the registered brief", () => {
  const { binding, brief, score } = rootAuthority(authoritySpecs[0]);
  assert.deepEqual(validateRootAnchorBinding(binding, brief, score), []);

  const phaseMismatch = structuredClone(brief);
  phaseMismatch.causalPhases.push("不应存在的第二因果阶段");
  assert.ok(validateRootAnchorBinding(binding, phaseMismatch, score)
    .some((error) => error.includes("causal phase denominator drifted")));

  const durationDrift = structuredClone(score);
  durationDrift.phases[0].duration_ms = brief.durationMs.maximum + 1;
  assert.ok(validateRootAnchorBinding(binding, brief, durationDrift)
    .some((error) => error.includes("active span falls outside brief duration range")));
});

test("Batch 72 comparison pack fails closed for byte drift, rebinding, duplicates, and order drift", (t) => {
  const { pack, rootPackManifestPaths } = buildFixture(t);
  const byteDrift = structuredClone(pack);
  const firstPath = rootPackManifestPaths.style_a;
  writeFileSync(firstPath, Buffer.concat([readFileSync(firstPath), Buffer.from(" ")]));
  assert.ok(validateRootComparisonReviewPack(byteDrift, { rootPackManifestPaths })
    .some((error) => error.includes("manifest byte hash drifted")));

  const rebound = structuredClone(pack);
  rebound.items[1].rootPack.item.wavSha256 = "f".repeat(64);
  rehashRootPack(rebound.items[1].rootPack);
  rehashComparisonPack(rebound);
  assert.notDeepEqual(validateRootComparisonReviewPack(rebound, { rootPackManifestPaths }), []);

  const duplicate = structuredClone(pack);
  duplicate.items[1].reviewItemId = duplicate.items[0].reviewItemId;
  rehashComparisonPack(duplicate);
  assert.notDeepEqual(validateRootComparisonReviewPack(duplicate, { verifyFiles: false }), []);

  const scoreDuplicate = structuredClone(pack);
  scoreDuplicate.items[1].rootPack.item.scoreSha256 = scoreDuplicate.items[0].rootPack.item.scoreSha256;
  scoreDuplicate.items[1].rootPack.rootTarget.scoreSha256 = scoreDuplicate.items[0].rootPack.item.scoreSha256;
  rehashRootPack(scoreDuplicate.items[1].rootPack);
  rehashComparisonPack(scoreDuplicate);
  assert.ok(validateRootComparisonReviewPack(scoreDuplicate, { verifyFiles: false })
    .some((error) => error.includes("root score identities are not unique")));

  const engineSourceDuplicate = structuredClone(pack);
  engineSourceDuplicate.items[1].rootPack = structuredClone(engineSourceDuplicate.items[0].rootPack);
  rehashComparisonPack(engineSourceDuplicate);
  assert.ok(validateRootComparisonReviewPack(engineSourceDuplicate, { verifyFiles: false })
    .some((error) => error.includes("engine source identities are not unique")));

  const reordered = structuredClone(pack);
  [reordered.items[0], reordered.items[1]] = [reordered.items[1], reordered.items[0]];
  rehashComparisonPack(reordered);
  assert.notDeepEqual(validateRootComparisonReviewPack(reordered, { verifyFiles: false }), []);
});

test("Batch 72 human review fails closed for nested hash, reviewer, relation, and pair-order drift", (t) => {
  const { pack, response, rootPackManifestPaths } = buildFixture(t);
  const rebound = structuredClone(response);
  rebound.reviews[1].rootReview.wavSha256 = "f".repeat(64);
  assert.notDeepEqual(validateRootComparisonHumanReview(rebound, pack, { rootPackManifestPaths }), []);

  const reviewerDrift = structuredClone(response);
  reviewerDrift.reviews[0].rootReview.reviewedAtUtc = "2026-08-23T14:31:00.000Z";
  assert.ok(validateRootComparisonHumanReview(reviewerDrift, pack, { rootPackManifestPaths })
    .some((error) => error.includes("nested reviewer/time drifted")));

  const relationDrift = structuredClone(response);
  relationDrift.sameFamilyPairs[0].relationship = "same_family";
  assert.notDeepEqual(validateRootComparisonHumanReview(relationDrift, pack, { rootPackManifestPaths }), []);

  const pairOrderDrift = structuredClone(response);
  [pairOrderDrift.sameFamilyPairs[0], pairOrderDrift.sameFamilyPairs[1]] = [
    pairOrderDrift.sameFamilyPairs[1], pairOrderDrift.sameFamilyPairs[0],
  ];
  assert.ok(validateRootComparisonHumanReview(pairOrderDrift, pack, { rootPackManifestPaths })
    .some((error) => error.includes("pair identity/order drifted")));
});

test("Batch 72 marks exactly three root themes pending human review while retaining Batch 69/71 history", () => {
  const status = json(".codex/skills/timbre-system-sound-design/references/theme-vocabulary-review-status.v3.json");
  assert.equal(status.human_review_required_now, true);
  const pendingIds = status.themes
    .filter(({ status: themeStatus }) => /batch72.*pending|pending.*batch72/u.test(themeStatus))
    .map(({ theme_id: themeId }) => themeId)
    .sort();
  assert.deepEqual(pendingIds, ["polymer_dimple", "porcelain_point", "raster_logic"]);
  assert.ok(status.themes.some(({ theme_id: themeId, status: themeStatus }) => (
    themeId === "clean_digital" && themeStatus.includes("batch69")
  )));
  assert.ok(status.themes.some(({ theme_id: themeId, status: themeStatus }) => (
    themeId === "chip_retro" && themeStatus.includes("batch71")
  )));
});

test("Batch 72 real comparison package closes when generated artifacts are present", (t) => {
  const outputRoot = resolve(root, "outputs/sfx-batch72");
  if (!existsSync(outputRoot)) {
    t.skip("Batch72 generated package is not present yet");
    return;
  }
  const files = walkFiles(outputRoot).filter((path) => path.endsWith(".json"));
  const decoded = files.flatMap((path) => {
    try {
      return [{ path, value: JSON.parse(readFileSync(path, "utf8")) }];
    } catch {
      return [];
    }
  });
  const found = decoded.find(({ value }) => (
    value.contract === "timbre_system_interaction_root_comparison_review_pack_v1"
    && Object.keys(value).length === 7
  ));
  if (!found) {
    t.skip("Batch72 comparison manifest has not been written yet");
    return;
  }
  const rootPackManifestPaths = {};
  for (const item of found.value.items) {
    const manifest = files.find((path) => sha256(readFileSync(path)) === item.rootPackManifestSha256);
    assert.ok(manifest, `raw root pack manifest missing: ${item.reviewItemId}`);
    rootPackManifestPaths[item.reviewItemId] = manifest;
  }
  assert.deepEqual(validateRootComparisonReviewPack(found.value, { rootPackManifestPaths }), []);
  const human = decoded.find(({ value }) => (
    value.contract === "timbre_system_interaction_root_comparison_human_review_v1"
  ));
  if (human) {
    assert.deepEqual(validateRootComparisonHumanReview(
      human.value,
      found.value,
      { rootPackManifestPaths },
    ), []);
  }
});

function walkFiles(directory) {
  return readdirSync(directory).flatMap((entry) => {
    const path = join(directory, entry);
    return statSync(path).isDirectory() ? walkFiles(path) : [path];
  });
}
