import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-045 adds instrumental ACE-Step presets for non-vocal BGM route", async () => {
  const presets = await Promise.all([
    readJson("tools/music/instrumental_quality_presets/game-town-warm-loop-60s.zh.json"),
    readJson("tools/music/instrumental_quality_presets/sad-rain-memory-loop-60s.zh.json")
  ]);

  assert.deepEqual(
    presets.map((preset) => preset.id),
    ["instrumental-game-town-warm-loop-60s-zh", "instrumental-sad-rain-memory-loop-60s-zh"]
  );
  for (const preset of presets) {
    assert.equal(preset.duration_seconds, 60);
    assert.equal(preset.instrumental, true);
    assert.equal(preset.vocal_language, "instrumental");
    assert.equal(preset.lyrics, "[Instrumental]");
    assert.equal(preset.seed_candidates.length, 8);
    assert.equal(new Set(preset.seed_candidates).size, 8);
    assert.match(preset.caption, /No vocals, no lyrics, no choir/u);
    assert.match(preset.caption, /loop/u);
    assert.doesNotMatch(preset.caption, /lead vocal|Mandarin vocal/u);
  }
});

test("PX-045 batch runner derives vocal mode from preset instead of hard-coding vocals", async () => {
  const source = await readFile(resolve(root, "tools/music/run-vocal-quality-pack.mjs"), "utf8");
  assert.match(source, /preset\.instrumental === true/u);
  assert.match(source, /instrumental \? "--instrumental" : "--no-instrumental"/u);
  assert.match(source, /preset\.vocal_language \?\? \(instrumental \? "instrumental" : "zh"\)/u);
});

async function readJson(relativePath) {
  return JSON.parse(await readFile(resolve(root, relativePath), "utf8"));
}
