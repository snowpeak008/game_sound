import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import {
  loadAudioBriefSchema,
  loadMusicBriefIntentSchema,
  parseMusicBrief,
  validateMusicBriefIntent
} from "../../tools/music/music-brief-parser.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readText = async (path) => readFile(resolve(root, path), "utf8");
const readJson = async (path) => JSON.parse(await readText(path));
const audioBriefSchema = await loadAudioBriefSchema();
const intentSchema = await loadMusicBriefIntentSchema();
const bgmBrief = await readJson("tests/fixtures/music/audio-brief-bgm.v1.json");
const sfxBrief = await readJson("tests/fixtures/music/non-music-audio-brief.v1.json");

test("P2-014 parses representative BGM mood, tempo, meter, structure and duration", () => {
  const result = parseMusicBrief(audioBriefSchema, bgmBrief, {
    declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"]
  });
  assert.equal(result.valid, true, result.errors.join("; "));
  assert.deepEqual(result.errors, []);

  const { intent } = result;
  const schemaCheck = validateMusicBriefIntent(intentSchema, intent);
  assert.equal(schemaCheck.valid, true, schemaCheck.errors.join("; "));
  assert.deepEqual(intent.mood.known_tags, ["focused", "mechanical", "clear rhythm"]);
  assert.deepEqual(intent.mood.unknown_tags, []);
  assert.equal(intent.mood.energy, "high");
  assert.equal(intent.tempo.target_bpm, 120);
  assert.equal(intent.tempo.frames_per_beat, 24000);
  assert.equal(intent.meter.time_signature, "4/4");
  assert.equal(intent.key.label, "D minor");
  assert.equal(intent.structure.kind, "intro_loop_outro");
  assert.deepEqual(intent.structure.segments.map((segment) => segment.role), ["intro", "loop", "outro"]);
  assert.equal(intent.duration.target_frames, 45000 * 48);
  assert.equal(intent.delivery.render_channels, 2);
});

test("P2-014 preserves unknown mood tags without nearest-category remapping", () => {
  const brief = structuredClone(bgmBrief);
  brief.content.bgm.mood_tags = ["crystalline bakery", "focused"];
  const result = parseMusicBrief(audioBriefSchema, brief, {
    declaredProviderCapabilities: ["intro_loop_outro", "loopable_music"]
  });

  assert.equal(result.valid, true, result.errors.join("; "));
  assert.deepEqual(result.intent.mood.known_tags, ["focused"]);
  assert.deepEqual(result.intent.mood.unknown_tags, ["crystalline bakery"]);
  assert.deepEqual(result.intent.extensions.unknown_mood_tags, ["crystalline bakery"]);
  assert.ok(result.warnings.some((warning) => warning.includes("no automatic nearest mood mapping")));
});

test("P2-014 rejects actionable BGM tempo, duration and structure conflicts", () => {
  const bpmConflict = structuredClone(bgmBrief);
  bpmConflict.content.bgm.bpm = { target: 100, min: 130, max: 110 };
  let result = parseMusicBrief(audioBriefSchema, bpmConflict);
  assert.equal(result.valid, false);
  assert.ok(result.errors.some((error) => error.includes("bpm min must be <= max")));
  assert.ok(result.errors.some((error) => error.includes("bpm target must be within")));

  const durationConflict = structuredClone(bgmBrief);
  durationConflict.duration = { target_ms: 20000, hard_min_ms: 30000, hard_max_ms: 15000 };
  result = parseMusicBrief(audioBriefSchema, durationConflict);
  assert.equal(result.valid, false);
  assert.ok(result.errors.some((error) => error.includes("hard_min_ms must be <= hard_max_ms")));
  assert.ok(result.errors.some((error) => error.includes("target_ms must be within")));

  const structureConflict = structuredClone(bgmBrief);
  structureConflict.loop = "none";
  structureConflict.content.bgm.structure = "loop";
  result = parseMusicBrief(audioBriefSchema, structureConflict);
  assert.equal(result.valid, false);
  assert.ok(result.errors.some((error) => error.includes("structure loop requires loop=seamless")));

  const tooShortIntroLoop = structuredClone(bgmBrief);
  tooShortIntroLoop.duration = { target_ms: 10000, hard_min_ms: 5000, hard_max_ms: 12000 };
  result = parseMusicBrief(audioBriefSchema, tooShortIntroLoop);
  assert.equal(result.valid, false);
  assert.ok(result.errors.some((error) => error.includes("intro_loop_outro BGM requires at least")));
});

test("P2-014 records provider capability requirements without guaranteeing undeclared support", () => {
  const brief = structuredClone(bgmBrief);
  brief.user_intent.prompt_text += " Export stems and adaptive layers for runtime mixing.";
  brief.extensions.requested_capabilities = ["bar markers"];
  const result = parseMusicBrief(audioBriefSchema, brief, {
    declaredProviderCapabilities: ["intro_loop_outro", "loopable_music", "stems"]
  });

  assert.equal(result.valid, true, result.errors.join("; "));
  assert.equal(result.intent.capability_requirements.provider_must_declare_support, true);
  assert.equal(result.intent.capability_requirements.guaranteed_by_parser, false);
  assert.ok(result.intent.capability_requirements.required_declared_capabilities.includes("stems"));
  assert.ok(result.intent.capability_requirements.required_declared_capabilities.includes("adaptive_layers"));
  assert.ok(result.intent.capability_requirements.required_declared_capabilities.includes("bar_markers"));
  assert.deepEqual(result.intent.capability_requirements.missing_declared_capabilities, ["bar_markers", "adaptive_layers"]);
  assert.ok(result.warnings.some((warning) => warning.includes("provider must declare support")));
});

test("P2-014 parser rejects non-BGM AudioBrief and stays free of workers or network", async () => {
  const rejected = parseMusicBrief(audioBriefSchema, sfxBrief);
  assert.equal(rejected.valid, false);
  assert.equal(rejected.intent, null);
  assert.ok(rejected.errors.some((error) => error.includes("kind=bgm")));

  const source = await readText("tools/music/music-brief-parser.mjs");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
});
