import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  buildLyricDesignBrief,
  buildPx088MusicQualityContracts,
  buildRemediationTaxonomy,
  buildVocalPerformanceBrief,
  loadMusicQualitySchema,
  makeLyricCandidate,
  validateMusicQualityContract
} from "../../tools/music/music-quality-contracts.mjs";

const root = resolve(import.meta.dirname, "..", "..");

test("PX-088 creates two reproducible quality briefs, baselines, vocal briefs and remediation taxonomy", async () => {
  const output = await mkdtemp(join(tmpdir(), "px088-contracts-"));
  try {
    const result = await buildPx088MusicQualityContracts({ projectRoot: root, outputDir: output });
    assert.equal(result.manifest.status, "px088_music_quality_contracts_ready_phase_b_pending");
    assert.equal(result.manifest.themes.length, 2);
    assert.equal(result.contracts.remediation_taxonomy.categories.length, 8);
    for (const entry of result.contracts.themes) {
      assert.match(entry.baseline.preset_sha256, /^[a-f0-9]{64}$/u);
      assert.match(entry.baseline.lyrics_sha256, /^[a-f0-9]{64}$/u);
      assert.equal(entry.lyric_design_brief.source.allowed_use_status, "source_development_authorized");
      assert.equal(entry.vocal_performance_brief.capability_boundary, "requirement_only_not_a_model_control_guarantee");
    }
    const source = await readFile(resolve(root, "tools/music/music-quality-contracts.mjs"), "utf8");
    assert.doesNotMatch(source, /https?:|fetch\s*\(|node:child_process|from_pretrained/iu);
  } finally {
    await rm(output, { recursive: true, force: true });
  }
});

test("PX-088 rejects missing provenance, dangerous preset paths, score fields and hash-open lyric revisions", async () => {
  const [briefSchema, candidateSchema, vocalSchema, taxonomySchema] = await Promise.all([
    loadMusicQualitySchema("lyric_design_brief"),
    loadMusicQualitySchema("lyric_candidate"),
    loadMusicQualitySchema("vocal_performance_brief"),
    loadMusicQualitySchema("remediation_taxonomy")
  ]);
  const preset = { title: "Fixture", lyrics: "[Verse1]\n一行" };
  const brief = buildLyricDesignBrief({
    themeId: "party-reunion-60s-zh",
    preset,
    presetPath: "../unsafe.json",
    presetSha256: "a".repeat(64)
  });
  assert.equal(validateMusicQualityContract(briefSchema, brief).valid, false, "unsafe path must be rejected");
  const validBrief = buildLyricDesignBrief({
    themeId: "party-reunion-60s-zh",
    preset,
    presetPath: "tools/music/vocal_quality_presets/party-reunion-60s.zh.json",
    presetSha256: "a".repeat(64)
  });
  validBrief.source = undefined;
  assert.equal(validateMusicQualityContract(briefSchema, validBrief).valid, false);

  const candidate = makeLyricCandidate({
    brief: buildLyricDesignBrief({ themeId: "party-reunion-60s-zh", preset, presetPath: "tools/music/vocal_quality_presets/party-reunion-60s.zh.json", presetSha256: "a".repeat(64) }),
    revision: 1,
    contentSource: "human-authored-local-draft",
    sections: [{ section_id: "Verse1", lines: ["门一开你们都在"], narrative_progression: "进入相聚", core_imagery: ["门厅"], rhyme_hint: "ai", estimated_phrase_count: 1 }, { section_id: "Chorus", lines: ["今晚把灯点亮"], narrative_progression: "给出核心句", core_imagery: ["灯光"], rhyme_hint: "ang", estimated_phrase_count: 1 }, { section_id: "Outro", lines: ["笑声还在"], narrative_progression: "温暖收束", core_imagery: ["笑声"], rhyme_hint: "ai", estimated_phrase_count: 1 }]
  });
  assert.equal(validateMusicQualityContract(candidateSchema, candidate).valid, true);
  candidate.candidate_sha256 = "0".repeat(64);
  assert.equal(validateMusicQualityContract(candidateSchema, candidate).valid, false);
  candidate.human_score = 30;
  assert.equal(validateMusicQualityContract(candidateSchema, candidate).valid, false);
  assert.equal(validateMusicQualityContract(vocalSchema, buildVocalPerformanceBrief({ themeId: "party-reunion-60s-zh" })).valid, true);
  assert.equal(validateMusicQualityContract(taxonomySchema, buildRemediationTaxonomy()).valid, true);
});
