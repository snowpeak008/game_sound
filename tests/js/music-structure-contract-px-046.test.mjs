import assert from "node:assert/strict";
import { readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import { buildPx046StructureContract, parseLyricSections } from "../../tools/music/music-structure-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T13:00:00.000+08:00");

test("PX-046 parses vocal lyrics into long-structure sections", () => {
  const sections = parseLyricSections("[Intro]\n雨\n\n[Verse 1]\n你走以后\n\n[Pre-Chorus]\n想念\n\n[Chorus]\n如果爱\n\n[Outro]\n告别");
  assert.deepEqual(
    sections.map((section) => [section.role, section.lines.length]),
    [
      ["intro", 1],
      ["verse", 1],
      ["pre_chorus", 1],
      ["chorus", 1],
      ["outro", 1]
    ]
  );
});

test("PX-046 builds structure contract for vocal and instrumental presets", async () => {
  const tempRoot = await mkdtempRoot("px-046-structure-");
  try {
    const manifest = await buildPx046StructureContract({
      projectRoot: root,
      presets: [
        "tools/music/vocal_quality_presets/party-reunion-60s.zh.json",
        "tools/music/vocal_quality_presets/love-after-separation-60s.zh.json",
        "tools/music/instrumental_quality_presets/game-town-warm-loop-60s.zh.json",
        "tools/music/instrumental_quality_presets/sad-rain-memory-loop-60s.zh.json"
      ],
      outputDir: resolve(tempRoot, "PX-046"),
      now: fixedNow
    });

    assert.equal(manifest.task, "PX-046");
    assert.equal(manifest.status, "px046_structure_contract_ready");
    assert.equal(manifest.preset_count, 4);
    assert.equal(manifest.boundaries.model_generation_not_run, true);
    assert.equal(manifest.boundaries.final_quality_claim, false);
    assert.equal(manifest.boundaries.can_replace_mg003, false);

    const party = manifest.items.find((item) => item.preset_id === "party-reunion-60s-zh");
    const instrumental = manifest.items.find((item) => item.preset_id === "instrumental-game-town-warm-loop-60s-zh");
    assert.ok(party.segment_count >= 7);
    assert.equal(party.structure_quality.has_chorus, true);
    assert.equal(party.structure_quality.has_intro, true);
    assert.equal(party.structure_quality.has_outro, true);
    assert.equal(instrumental.instrumental, true);
    assert.deepEqual(instrumental.segments.map((segment) => segment.role), ["intro", "loop", "outro"]);
    assert.equal(instrumental.structure_quality.has_loop, true);

    for (const item of manifest.items) {
      assert.equal(item.duration_seconds, 60);
      assert.equal(item.segments[0].start_seconds, 0);
      assert.equal(item.segments.at(-1).end_seconds, 60);
      assert.equal(item.structure_quality.long_structure_ready, true);
      assert.equal(item.structure_quality.can_replace_listening_review, false);
    }

    await stat(resolve(tempRoot, "PX-046/manifest.json"));
    await stat(resolve(tempRoot, "PX-046/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-046 source is local-only and does not inspect or generate audio", async () => {
  const source = await readFile(resolve(root, "tools/music/music-structure-contract.mjs"), "utf8");
  assert.match(source, /parseLyricSections/u);
  assert.match(source, /instrumentalSections/u);
  assert.match(source, /can_replace_mg003: false/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /run_acestep_spike\.py/u);
});

async function mkdtempRoot(prefix) {
  const { mkdtemp } = await import("node:fs/promises");
  return mkdtemp(join(tmpdir(), prefix));
}
