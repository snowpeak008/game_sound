import assert from "node:assert/strict";
import { mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx043QualityIterationPlan, PX043_DEVELOPMENT_SEQUENCE } from "../../tools/music/music-quality-iteration.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T12:20:00.000+08:00");

test("PX-043 converts PX-042 human pass into a bounded quality iteration plan", async () => {
  const tempRoot = await mkdtempRoot("px-043-plan-");
  try {
    await writeFixture(tempRoot);
    const plan = await buildPx043QualityIterationPlan({
      projectRoot: tempRoot,
      manifestPath: ".project-evidence/tests/PX-042-vocal-quality-pack/manifest.json",
      reviewPath: "reviews/px-042-review.json",
      outputDir: ".project-evidence/tests/PX-043-quality-iteration",
      now: fixedNow
    });

    assert.equal(plan.task, "PX-043");
    assert.equal(plan.status, "px043_quality_iteration_ready");
    assert.equal(plan.human_quality_gate.decision, "source_development_pass_needs_optimization");
    assert.equal(plan.human_quality_gate.accepted_for_next_development, true);
    assert.equal(plan.human_quality_gate.final_quality_approved, false);
    assert.equal(plan.human_quality_gate.mg003_passed, false);
    assert.equal(plan.human_quality_gate.provider_green, false);
    assert.equal(plan.boundaries.release_line_deferred, true);
    assert.equal(plan.boundaries.final_quality_claim, false);
    assert.equal(plan.boundaries.can_replace_mg003, false);

    assert.equal(plan.next_batch_policy.seeds_per_track, 8);
    assert.equal(plan.next_batch_policy.prompt_variants_per_track, 3);
    assert.equal(plan.next_batch_policy.keep_best_per_track, 2);
    assert.deepEqual(
      plan.development_sequence.map((item) => item.order),
      Array.from({ length: 14 }, (_, index) => index + 2)
    );
    assert.equal(plan.development_sequence[0].status, "ready");
    assert.equal(plan.development_sequence.at(-1).status, "manual_later");

    const party = plan.track_plans.find((item) => item.preset_id === "party-reunion-60s-zh");
    const sad = plan.track_plans.find((item) => item.preset_id === "love-after-separation-60s-zh");
    assert.equal(party.human_status, "accepted_for_iteration_needs_optimization");
    assert.equal(sad.human_status, "accepted_for_iteration_needs_optimization");
    assert.equal(party.next_generation.prompt_variant_count, 3);
    assert.equal(sad.next_generation.recommended_seed_count, 8);
    assert.ok(party.next_generation.prompt_variants.some((variant) => variant.focus === "vocal_clarity"));
    assert.ok(sad.next_generation.prompt_variants.some((variant) => variant.focus === "emotional_vocal"));
    assert.equal(party.acceptance_rules.final_quality_claim, false);

    await stat(resolve(tempRoot, ".project-evidence/tests/PX-043-quality-iteration/quality-iteration-plan.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-043-quality-iteration/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-043 source remains local-only and does not run model generation", async () => {
  assert.equal(PX043_DEVELOPMENT_SEQUENCE.length, 14);
  assert.equal(PX043_DEVELOPMENT_SEQUENCE[0].order, 2);
  assert.equal(PX043_DEVELOPMENT_SEQUENCE[13].order, 15);

  const [source, review] = await Promise.all([
    readFile(resolve(root, "tools/music/music-quality-iteration.mjs"), "utf8"),
    readFile(resolve(root, "tools/music/vocal_quality_reviews/px-042-user-review.zh.json"), "utf8")
  ]);
  assert.match(review, /source_development_pass_needs_optimization/u);
  assert.match(review, /accepted_for_next_development/u);
  assert.match(source, /accepted_for_source_development_but_not_high_quality/u);
  assert.match(source, /can_replace_mg003: false/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /run_acestep_spike\.py/u);
});

async function writeFixture(tempRoot) {
  const packRoot = resolve(tempRoot, ".project-evidence/tests/PX-042-vocal-quality-pack");
  const partyRoot = join(packRoot, "party-reunion-60s-zh");
  const sadRoot = join(packRoot, "love-after-separation-60s-zh");
  await mkdir(partyRoot, { recursive: true });
  await mkdir(sadRoot, { recursive: true });
  await mkdir(resolve(tempRoot, "reviews"), { recursive: true });

  await writeFile(
    join(packRoot, "manifest.json"),
    JSON.stringify(
      {
        schema_version: 1,
        task: "PX-042",
        runs: [
          {
            preset_id: "party-reunion-60s-zh",
            manifest_path: join(partyRoot, "manifest.json"),
            selected_audio: { path: "party.wav", sha256: "a".repeat(64), bytes: 17280102 }
          },
          {
            preset_id: "love-after-separation-60s-zh",
            manifest_path: join(sadRoot, "manifest.json"),
            selected_audio: { path: "sad.wav", sha256: "b".repeat(64), bytes: 17280102 }
          }
        ]
      },
      null,
      2
    ),
    "utf8"
  );
  await writeFile(
    join(partyRoot, "manifest.json"),
    JSON.stringify(
      {
        id: "party-reunion-60s-zh",
        title: "今晚把灯点亮",
        selected_seed: 2026071903,
        selected_score: 99.248,
        request: { duration_seconds: 60, bpm: 124, keyscale: "G major", vocal_language: "zh" },
        selected_audio: { path: "party.wav", sha256: "a".repeat(64), bytes: 17280102 }
      },
      null,
      2
    ),
    "utf8"
  );
  await writeFile(
    join(sadRoot, "manifest.json"),
    JSON.stringify(
      {
        id: "love-after-separation-60s-zh",
        title: "你走以后雨没有停",
        selected_seed: 2026071912,
        selected_score: 99.399,
        request: { duration_seconds: 60, bpm: 76, keyscale: "A minor", vocal_language: "zh" },
        selected_audio: { path: "sad.wav", sha256: "b".repeat(64), bytes: 17280102 }
      },
      null,
      2
    ),
    "utf8"
  );
  await writeFile(
    resolve(tempRoot, "reviews/px-042-review.json"),
    JSON.stringify(
      {
        schema_version: 1,
        source_task: "PX-042",
        decision: "source_development_pass_needs_optimization",
        accepted_for_next_development: true,
        final_quality_approved: false,
        mg003_passed: false,
        provider_green: false,
        scope: {
          local_offline_source_development: true,
          release_line_deferred: true,
          signing_deferred: true,
          legal_commercial_review_deferred: true,
          firewall_deferred: true
        },
        tracks: [
          {
            preset_id: "party-reunion-60s-zh",
            title: "今晚把灯点亮",
            accepted_for_iteration: true,
            quality_confidence: "acceptable_but_needs_optimization",
            known_issues: ["needs polish"],
            optimization_targets: ["更清晰的主唱", "更强的副歌 hook"]
          },
          {
            preset_id: "love-after-separation-60s-zh",
            title: "你走以后雨没有停",
            accepted_for_iteration: true,
            quality_confidence: "acceptable_but_needs_optimization",
            known_issues: ["needs emotion"],
            optimization_targets: ["更有感情的主唱", "更完整的推进"]
          }
        ]
      },
      null,
      2
    ),
    "utf8"
  );
}

async function mkdtempRoot(prefix) {
  const { mkdtemp } = await import("node:fs/promises");
  return mkdtemp(join(tmpdir(), prefix));
}
