import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const IPC_PATH = new URL("../../apps/desktop/src/ipc/generation.ts", import.meta.url);
const APP_PATH = new URL("../../apps/desktop/src/App.tsx", import.meta.url);
const SIMPLE_PANEL_PATH = new URL("../../apps/desktop/src/components/SimpleMusicPanel.tsx", import.meta.url);
const ADVANCED_PANEL_PATH = new URL("../../apps/desktop/src/components/AdvancedMusicPanelV2.tsx", import.meta.url);
const EXPERT_PANEL_PATH = new URL("../../apps/desktop/src/components/ExpertMusicPanel.tsx", import.meta.url);
const CANDIDATE_LIST_PATH = new URL("../../apps/desktop/src/components/MusicCandidateList.tsx", import.meta.url);
const PROVIDER_SETTINGS_PATH = new URL("../../apps/desktop/src/components/ProviderSettings.tsx", import.meta.url);

test("desktop owns one v2 music surface and leaves legacy music commands unreachable", async () => {
  const [ipc, app, simplePanel, advancedPanel, expertPanel, candidateList, providerSettings] = await Promise.all([
    readFile(IPC_PATH, "utf8"),
    readFile(APP_PATH, "utf8"),
    readFile(SIMPLE_PANEL_PATH, "utf8"),
    readFile(ADVANCED_PANEL_PATH, "utf8"),
    readFile(EXPERT_PANEL_PATH, "utf8"),
    readFile(CANDIDATE_LIST_PATH, "utf8"),
    readFile(PROVIDER_SETTINGS_PATH, "utf8"),
  ]);

  for (const command of [
    "preview_music_arrangement_v2",
    "submit_music_v2",
    "submit_expert_music_v2",
    "list_music_candidates_v2",
    "list_ai_providers",
    "add_ai_provider",
    "update_ai_provider",
    "remove_ai_provider",
    "set_default_ai_provider",
    "test_prompt_provider",
  ]) {
    assert.ok(ipc.includes(`"${command}"`), `missing IPC wrapper for ${command}`);
  }
  for (const legacy of ["generate_music", "expert_generate_music", "submit_music_job", "submit_expert_music_job"]) {
    assert.equal(ipc.includes(`"${legacy}"`), false, `legacy wrapper leaked: ${legacy}`);
  }

  assert.match(app, /submitExpertMusicV2/u);
  assert.match(app, /MUSIC CANDIDATE — NOT FINAL/u);
  assert.match(app, /候选已生成（非最终成品）/u);
  assert.match(app, /<MusicCandidateList refreshToken=\{candidateRefresh\} \/>/u);
  assert.doesNotMatch(app, /generateMusic\(/u);
  assert.doesNotMatch(app, /expertGenerateMusic\(/u);

  assert.match(simplePanel, /ARRANGEMENT_ROUTE_UNAVAILABLE/u);
  assert.match(simplePanel, /const generationEnabled = false;/u);
  assert.doesNotMatch(simplePanel, /submitMusicV2/u);
  assert.doesNotMatch(simplePanel, /instrumentLayer/u);

  assert.match(advancedPanel, /ARRANGEMENT_ROUTE_UNAVAILABLE/u);
  assert.match(advancedPanel, /disabled=\{true\}/u);
  assert.doesNotMatch(advancedPanel, /onGenerate/u);
  assert.doesNotMatch(advancedPanel, /useState[^\n]*seed/u);
  assert.doesNotMatch(advancedPanel, /useState[^\n]*(?:worker|instrumentLayer|modelPath)/u);

  assert.match(expertPanel, /previewMusicArrangementV2/u);
  assert.match(expertPanel, /const submitEnabled =/u);
  assert.match(expertPanel, /if \(localRouteError\)/u);
  assert.match(expertPanel, /onGenerate\(submission\)/u);
  assert.match(expertPanel, /find\(\(provider\) => provider\.isDefault\)/u);
  assert.doesNotMatch(expertPanel, /expert_generate_music/u);

  assert.match(candidateList, /listMusicCandidatesV2/u);
  assert.match(candidateList, /NOT FINAL ACCEPTANCE/u);
  assert.match(candidateList, /never reconstructed from React submission state/u);

  assert.match(providerSettings, /AI_PROVIDER_PRESETS/u);
  assert.match(providerSettings, /await (?:add|update|remove|setDefault)AiProvider/u);
});
