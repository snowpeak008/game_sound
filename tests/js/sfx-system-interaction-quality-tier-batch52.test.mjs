import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const readText = (path) => readFile(resolve(root, path), "utf8");

test("post-review clarification separates usable floor from high quality", async () => {
  const [clarification, listeningGate, designContract] = await Promise.all([
    readText("plan/sfx-production-platform/BATCH51-clean-digital-post-review-quality-clarification.md"),
    readText(".codex/skills/timbre-system-sound-design/references/listening-gate.md"),
    readText(".codex/skills/timbre-system-sound-design/references/design-contract.md"),
  ]);
  assert.match(clarification, /marginal_pass_recorded_high_quality_not_granted/);
  assert.match(clarification, /usable floor \/ marginal \/ low confidence/);
  assert.match(clarification, /architecture_and_process_learned_quality_language_not_yet_mastered/);
  assert.match(listeningGate, /quality_tier/);
  assert.match(listeningGate, /decision_confidence/);
  assert.match(listeningGate, /marginal pass remains design evidence but blocks theme expansion/);
  assert.match(designContract, /Do not turn listener generosity into quality evidence/);
});

test("future listening is paused until offline theme vocabulary work is complete", async () => {
  const clarification = await readText("plan/sfx-production-platform/BATCH51-clean-digital-post-review-quality-clarification.md");
  assert.match(clarification, /现在不继续/);
  assert.match(clarification, /材质词汇、动作语法、包络\/空间规则、支持事件库存和污染禁区/);
  assert.match(clarification, /一次有界代表包/);
  assert.match(clarification, /`marginal` 即使 usable 也不能晋级/);
});
