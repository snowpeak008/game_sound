import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path));
const text = async (path) => (await read(path)).toString("utf8");
const json = async (path) => JSON.parse(await text(path));
const sha = async (path) => createHash("sha256").update(await read(path)).digest("hex");

test("Batch 55 routes theme expansion through the current vocabulary and executable preflight", async () => {
  const [skill, routing, eventScore, renderer] = await Promise.all([
    text(".codex/skills/timbre-system-sound-design/SKILL.md"),
    text(".codex/skills/timbre-system-sound-design/references/engine-routing.md"),
    text(".codex/skills/timbre-system-sound-design/references/event-score-contract.md"),
    text(".codex/skills/timbre-system-sound-design/scripts/render_theme_native_expansion.py"),
  ]);
  assert.match(skill, /theme-vocabularies\.v2\.json/);
  assert.match(skill, /theme-vocabulary-review-status\.v3\.json/);
  assert.doesNotMatch(skill, /theme-vocabularies\.v1\.json/);
  assert.match(skill, /preflight_native_expansion\.py/);
  assert.match(routing, /common event is an optional diagnostic only/);
  assert.match(eventScore, /Only Rust pipeline `passed: true` together with `review_pack_allowed: true` permits creation of a human listening pack/);
  const preflightIndex = renderer.indexOf("architectural preflight failed");
  const reviewIndex = renderer.indexOf('(output / "review.html").write_text');
  assert.ok(preflightIndex > 0 && reviewIndex > preflightIndex);
});

test("Batch 55 freezes both Batch 54 mistakes as machine-blocked reports", async () => {
  const [clean, dry] = await Promise.all([
    json("outputs/sfx-batch55/skill-preflight-regression-v1/clean-digital-report.json"),
    json("outputs/sfx-batch55/skill-preflight-regression-v1/dry-tactile-report.json"),
  ]);
  assert.equal(clean.contract, "timbre_system_sound_native_expansion_preflight_v1");
  assert.equal(clean.passed, false);
  assert.deepEqual(
    clean.errors.map(({ code }) => code),
    ["declared_topology_change_not_real", "candidate_reuses_anchor_audible_topology"],
  );
  assert.equal(dry.passed, false);
  assert.deepEqual(
    dry.errors.map(({ code }) => code),
    [
      "sustained_primary_causal_body_uses_noise",
      "filtered_noise_masquerades_as_material",
      "mechanical_energy_disconnected",
    ],
  );
  assert.equal(
    clean.diagnostics.engine_source.engine_source_sha256,
    await sha(".codex/skills/timbre-system-sound-design/scripts/theme_engines_v3/clean_digital_credential.py"),
  );
  assert.equal(
    dry.diagnostics.engine_source.engine_source_sha256,
    await sha(".codex/skills/timbre-system-sound-design/scripts/theme_engines_v3/dry_tactile_toggle.py"),
  );
  assert.deepEqual(dry.diagnostics.engine_source.observed_noise_weight_milli_by_helper, {
    _detent: 1000,
    _polymer_flex: 700,
  });
});

test("Batch 55 CLI fails closed before a listening pack can be created", async () => {
  const temporary = await mkdtemp(join(tmpdir(), "timbre-sfx-preflight-"));
  try {
    const report = join(temporary, "report.json");
    const result = spawnSync(
      "python",
      [
        ".codex/skills/timbre-system-sound-design/scripts/preflight_native_expansion.py",
        "--anchor-score",
        ".codex/skills/timbre-system-sound-design/references/event-scores/clean-digital-data-sync-completed.anchor.v1.json",
        "--candidate-score",
        ".codex/skills/timbre-system-sound-design/references/event-scores/clean-digital-credential-verified.rejected.v1.json",
        "--anchor-wav",
        "outputs/sfx-batch54/theme-native-expansion-v1/anchor-clean-digital-data-sync-completed.wav",
        "--candidate-wav",
        "outputs/sfx-batch54/theme-native-expansion-v1/01-clean_digital-credential_verified.wav",
        "--engine-source",
        ".codex/skills/timbre-system-sound-design/scripts/theme_engines_v3/clean_digital_credential.py",
        "--report",
        report,
      ],
      { cwd: root, encoding: "utf8" },
    );
    assert.equal(result.status, 2, result.stderr);
    const output = JSON.parse(result.stdout.trim());
    assert.equal(output.passed, false);
    assert.ok(output.error_codes.includes("candidate_reuses_anchor_audible_topology"));
    const written = JSON.parse(await readFile(report, "utf8"));
    assert.equal(written.passed, false);
  } finally {
    await rm(temporary, { recursive: true, force: true });
  }
});
