import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import {
  acceptsModelRuntimeOverviewResponse,
  beginModelRuntimeOverviewRequest,
  getModelRuntimeCapabilityGate,
  parseModelRuntimeOverview,
} from "../../apps/desktop/src/ipc/model-runtime.ts";
import {
  acceptsMusicRouteOverviewResponse,
  beginMusicRouteOverviewRequest,
  parseMusicRouteOverview,
} from "../../apps/desktop/src/ipc/route-overview.ts";
import { normalizeCommandError } from "../../apps/desktop/src/ipc/generation.ts";

const APP_PATH = new URL("../../apps/desktop/src/App.tsx", import.meta.url);
const IPC_PATH = new URL("../../apps/desktop/src/ipc/model-runtime.ts", import.meta.url);
const STATUS_PANEL_PATH = new URL("../../apps/desktop/src/components/ModelRuntimeOverviewPanel.tsx", import.meta.url);
const SIMPLE_PANEL_PATH = new URL("../../apps/desktop/src/components/SimpleMusicPanel.tsx", import.meta.url);
const EXPERT_PANEL_PATH = new URL("../../apps/desktop/src/components/ExpertMusicPanel.tsx", import.meta.url);
const ADVANCED_PANEL_PATH = new URL("../../apps/desktop/src/components/AdvancedMusicPanelV2.tsx", import.meta.url);
const ROUTE_IPC_PATH = new URL("../../apps/desktop/src/ipc/route-overview.ts", import.meta.url);
const ROUTE_PANEL_PATH = new URL("../../apps/desktop/src/components/MusicRouteOverviewPanel.tsx", import.meta.url);

const ROUTE_COMPONENTS = [
  "ace_single_mix_runtime",
  "ace_turbo",
  "ace_lm_1_7b",
  "ace_base",
  "stem_separation",
  "support_layer_v1",
];
const ROUTE_PROFILES = [
  "rock-balanced-v1",
  "rnb-balanced-v1",
  "folk-balanced-v1",
  "rap-balanced-v1",
  "edm-balanced-v1",
  "mainstream-pop-balanced-v1",
  "pop-ballad-balanced-v1",
];
const COMPLETE_NESTED_CAMEL_GOLDEN = {
  renderTarget: { sectionId: "chorus_1", role: "harmony" },
  vocalPerformance: { presence: "lead_vocal", delivery: "clear", foregroundPriority: "high" },
  advancedControls: {
    steps: 64,
    guidanceMilli: 8000,
    bpm: 112,
    keySignature: { tonic: "D", mode: "minor" },
    timeSignature: { numerator: 4, denominator: 4 },
    lmThinking: true,
  },
};

function overview({ musicStatus = "installed", soundEffectsStatus = "installed" } = {}) {
  return {
    mode: "portable",
    modelPackDirectory: "C:/Timbre/modelpacks",
    musicReady: musicStatus === "installed",
    soundEffectsReady: soundEffectsStatus === "installed",
    packs: [
      {
        packId: "acestep-1.5-music",
        displayName: "ACE-Step 1.5 音乐",
        capability: "music",
        status: musicStatus,
        version: musicStatus === "installed" ? "1.5.0" : null,
        expectedDirectory: "C:/Timbre/modelpacks/acestep-1.5-music",
        detail: musicStatus === "installed" ? null : "请使用后端返回的目录和兼容版本放置该 ModelPack。",
      },
      {
        packId: "stable-audio-3-small-sfx",
        displayName: "Stable Audio 3 Small 音效",
        capability: "soundEffects",
        status: soundEffectsStatus,
        version: soundEffectsStatus === "installed" ? "3.0.0" : null,
        expectedDirectory: "C:/Timbre/modelpacks/stable-audio-3-small-sfx",
        detail: soundEffectsStatus === "installed" ? null : "请使用后端返回的目录和兼容版本放置该 ModelPack。",
      },
    ],
  };
}

function routeEntry({
  visibility = "public",
  routeId = "ace_single_mix_candidate_v1",
  profileId = "rock-balanced-v1",
  productMode = "expert",
  qualityPolicy = "candidate_only",
  renderScope = "full_song",
  lmThinking = true,
  status = "blocked",
  blockers = [{ code: "ROUTE_COMPONENT_MISSING", guidance: "The selected route requires verified LM component evidence." }],
} = {}) {
  return {
    visibility,
    routeId,
    contractVersion: "1.0.0",
    resolverVersion: "arrangement-route-resolver-v1",
    profileId,
    productMode,
    qualityPolicy,
    renderScope,
    renderTarget: null,
    densityProfileId: "balanced-v1",
    vocalPerformance: { presence: "instrumental", delivery: null, foregroundPriority: "none" },
    advancedControls: null,
    lmThinking,
    referenceScope: "none",
    status,
    requiredComponents: routeId === "ace_single_mix_candidate_v1"
      ? lmThinking ? ["ace_single_mix_runtime", "ace_lm_1_7b"] : ["ace_single_mix_runtime"]
      : [],
    optionalComponents: routeId === "ace_single_mix_candidate_v1" ? ["ace_lm_1_7b"] : [],
    supportedReferenceScopes: routeId === "ace_single_mix_candidate_v1" ? ["none"] : [],
    candidateOnly: routeId !== "popular_music_arranger_guarded_full_song_v1",
    guardedVerified: false,
    componentEvidence: ROUTE_COMPONENTS.map((component) => ({
      component,
      state: component === "ace_single_mix_runtime" ? "verified" : "unverified",
    })),
    blockers,
    limitations: [{ code: "MODEL_VARIANT_EVIDENCE_UNVERIFIED", guidance: "Generic ACE evidence does not prove named variants or isolated routes." }],
    dependencyFingerprintSha256: "a".repeat(64),
  };
}

function routeOverview() {
  return {
    schemaVersion: "1.0.0",
    genericAceSingleMixSubstrate: routeEntry({
      visibility: "internal_only",
      profileId: "mainstream-pop-balanced-v1",
      lmThinking: false,
      status: "ready",
      blockers: [],
    }),
    publicExpertCandidateProfiles: ROUTE_PROFILES.map((profileId) => routeEntry({ profileId })),
    guardedFullSongRoutes: ["simple", "advanced", "expert"].map((productMode) => routeEntry({
      routeId: "popular_music_arranger_guarded_full_song_v1",
      productMode,
      qualityPolicy: "arrangement_guarded",
      blockers: [{ code: "ARRANGEMENT_EXECUTOR_UNAVAILABLE", guidance: "No observable guarded arrangement executor is verified." }],
    })),
    sectionCandidateRoute: routeEntry({
      routeId: "ace_section_candidate_v1",
      renderScope: "section",
      blockers: [{ code: "SECTION_EXECUTOR_UNAVAILABLE", guidance: "No section execution closure is verified." }],
    }),
    layerCandidateRoute: routeEntry({
      routeId: "ace_layer_candidate_v1",
      renderScope: "layer",
      blockers: [{ code: "LAYER_EXECUTOR_UNAVAILABLE", guidance: "No layer execution closure is verified." }],
    }),
  };
}

function routeOverviewWithCompleteNestedCamelWire() {
  const current = routeOverview();
  return {
    ...current,
    publicExpertCandidateProfiles: current.publicExpertCandidateProfiles.map((entry, index) => index === 0
      ? { ...entry, vocalPerformance: COMPLETE_NESTED_CAMEL_GOLDEN.vocalPerformance }
      : entry),
    guardedFullSongRoutes: current.guardedFullSongRoutes.map((entry) => entry.productMode === "advanced"
      ? {
          ...entry,
          vocalPerformance: COMPLETE_NESTED_CAMEL_GOLDEN.vocalPerformance,
          advancedControls: COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls,
        }
      : entry),
    sectionCandidateRoute: {
      ...current.sectionCandidateRoute,
      renderTarget: { sectionId: "chorus_1", role: null },
    },
    layerCandidateRoute: {
      ...current.layerCandidateRoute,
      renderTarget: COMPLETE_NESTED_CAMEL_GOLDEN.renderTarget,
      vocalPerformance: COMPLETE_NESTED_CAMEL_GOLDEN.vocalPerformance,
    },
  };
}

test("frozen ModelRuntime overview parser accepts only the exact camelCase product DTO", () => {
  const parsed = parseModelRuntimeOverview(overview({ soundEffectsStatus: "missing" }));

  assert.equal(parsed.mode, "portable");
  assert.equal(parsed.modelPackDirectory, "C:/Timbre/modelpacks");
  assert.equal(parsed.musicReady, true);
  assert.equal(parsed.soundEffectsReady, false);
  assert.equal(parsed.packs[0].packId, "acestep-1.5-music");
  assert.equal(parsed.packs[1].status, "missing");

  assert.throws(
    () => parseModelRuntimeOverview({ ...overview(), unexpected: true }),
    (error) => error?.code === "MODEL_RUNTIME_OVERVIEW_INVALID",
  );
  assert.throws(
    () => parseModelRuntimeOverview({ ...overview(), mode: "remote" }),
    (error) => error?.code === "MODEL_RUNTIME_OVERVIEW_INVALID",
  );
  assert.throws(
    () => parseModelRuntimeOverview({
      ...overview(),
      packs: [{ ...overview().packs[0], status: "futureStatus" }, overview().packs[1]],
    }),
    (error) => error?.code === "MODEL_RUNTIME_OVERVIEW_INVALID",
  );
  assert.throws(
    () => parseModelRuntimeOverview({ ...overview(), musicReady: false }),
    (error) => error?.code === "MODEL_RUNTIME_OVERVIEW_INVALID",
  );
});

test("music and sound-effect gates remain independent for installed, missing, invalid, and incompatible packs", () => {
  const musicReadySfxMissing = { status: "ready", overview: parseModelRuntimeOverview(overview({ soundEffectsStatus: "missing" })) };
  assert.equal(getModelRuntimeCapabilityGate(musicReadySfxMissing, "music").ready, true);
  const missingSfx = getModelRuntimeCapabilityGate(musicReadySfxMissing, "soundEffects");
  assert.equal(missingSfx.ready, false);
  assert.equal(missingSfx.error?.code, "MODELPACK_NOT_INSTALLED");

  for (const [status, code] of [["invalid", "MODELPACK_INVALID"], ["incompatible", "MODELPACK_INCOMPATIBLE"]]) {
    const state = { status: "ready", overview: parseModelRuntimeOverview(overview({ musicStatus: status })) };
    const music = getModelRuntimeCapabilityGate(state, "music");
    const sfx = getModelRuntimeCapabilityGate(state, "soundEffects");
    assert.equal(music.ready, false, `${status} music must be closed`);
    assert.equal(music.error?.code, code);
    assert.equal(sfx.ready, true, `${status} music must not block sound effects`);
  }
});

test("loading, refresh, malformed-query error, and recovery all fail closed until a current ready overview arrives", () => {
  const ready = { status: "ready", overview: parseModelRuntimeOverview(overview()) };
  const loadingGate = getModelRuntimeCapabilityGate({ status: "loading" }, "music");
  assert.equal(loadingGate.ready, false);
  assert.equal(loadingGate.error?.code, "MODEL_RUNTIME_STATUS_LOADING");

  const refreshing = beginModelRuntimeOverviewRequest(ready, true);
  assert.equal(refreshing.status, "refreshing");
  assert.equal(getModelRuntimeCapabilityGate(refreshing, "music").ready, false, "old installed data cannot enable generation while refreshing");
  assert.equal(getModelRuntimeCapabilityGate(refreshing, "music").error?.code, "MODEL_RUNTIME_STATUS_REFRESHING");

  const failed = {
    status: "error",
    error: { code: "MODEL_RUNTIME_OVERVIEW_INVALID", message: "模型运行状态响应包含未知枚举。" },
    previousOverview: ready.overview,
  };
  const failedGate = getModelRuntimeCapabilityGate(failed, "music");
  assert.equal(failedGate.ready, false);
  assert.equal(failedGate.error?.code, "MODEL_RUNTIME_OVERVIEW_INVALID");

  const recovered = { status: "ready", overview: parseModelRuntimeOverview(overview()) };
  assert.equal(getModelRuntimeCapabilityGate(recovered, "music").ready, true);
  assert.equal(acceptsModelRuntimeOverviewResponse(true, 4, 3), false, "an old refresh response must be ignored");
  assert.equal(acceptsModelRuntimeOverviewResponse(true, 4, 4), true);
  assert.equal(acceptsModelRuntimeOverviewResponse(false, 4, 4), false, "an unmounted component must not receive a state write");
});

test("music route overview accepts only the frozen current blocked public matrix", () => {
  const parsed = parseMusicRouteOverview(routeOverview());
  assert.equal(parsed.genericAceSingleMixSubstrate.status, "ready");
  assert.equal(parsed.genericAceSingleMixSubstrate.visibility, "internal_only");
  assert.equal(parsed.publicExpertCandidateProfiles.length, 7);
  assert.ok(parsed.publicExpertCandidateProfiles.every((entry) => entry.status === "blocked" && entry.lmThinking));
  assert.ok(parsed.guardedFullSongRoutes.every((entry) => entry.status === "blocked"));

  assert.throws(
    () => parseMusicRouteOverview({ ...routeOverview(), unexpected: true }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
  );
  assert.throws(
    () => parseMusicRouteOverview({
      ...routeOverview(),
      publicExpertCandidateProfiles: [...routeOverview().publicExpertCandidateProfiles, routeEntry({ profileId: "rock-balanced-v1" })],
    }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
  );
  assert.throws(
    () => parseMusicRouteOverview({
      ...routeOverview(),
      publicExpertCandidateProfiles: routeOverview().publicExpertCandidateProfiles.map((entry, index) => index === 0 ? { ...entry, status: "ready" } : entry),
    }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
  );
  assert.throws(
    () => parseMusicRouteOverview({
      ...routeOverview(),
      genericAceSingleMixSubstrate: {
        ...routeOverview().genericAceSingleMixSubstrate,
        componentEvidence: routeOverview().genericAceSingleMixSubstrate.componentEvidence
          .filter((entry) => entry.component !== "ace_turbo"),
      },
    }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
    "an old five-axis overview must not silently erase the explicit turbo evidence axis",
  );
  assert.throws(
    () => parseMusicRouteOverview({
      ...routeOverview(),
      genericAceSingleMixSubstrate: {
        ...routeOverview().genericAceSingleMixSubstrate,
        vocalPerformance: { presence: "instrumental", delivery: null, foreground_priority: "none" },
      },
    }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
    "nested snake_case vocal fields must not be accepted over the route overview wire",
  );
  assert.throws(
    () => parseMusicRouteOverview({
      ...routeOverview(),
      genericAceSingleMixSubstrate: {
        ...routeOverview().genericAceSingleMixSubstrate,
        renderTarget: { section_id: "chorus_1", role: null },
      },
    }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
    "nested snake_case render target injection must fail closed",
  );
  assert.throws(
    () => parseMusicRouteOverview({
      ...routeOverview(),
      genericAceSingleMixSubstrate: {
        ...routeOverview().genericAceSingleMixSubstrate,
        advancedControls: {
          steps: 64,
          guidance_milli: 8000,
          bpm: null,
          key_signature: null,
          time_signature: { numerator: 4, denominator: 4 },
          lm_thinking: false,
        },
      },
    }),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
    "nested snake_case advanced-control injection must fail closed",
  );

  const refreshing = beginMusicRouteOverviewRequest({ status: "ready", overview: parsed }, true);
  assert.equal(refreshing.status, "refreshing");
  assert.equal(acceptsMusicRouteOverviewResponse(true, 5, 4), false);
  assert.equal(acceptsMusicRouteOverviewResponse(true, 5, 5), true);
  assert.equal(acceptsMusicRouteOverviewResponse(false, 5, 5), false);
});

test("music route overview accepts the complete bounded camelCase nested golden while every public route stays blocked", () => {
  const parsed = parseMusicRouteOverview(routeOverviewWithCompleteNestedCamelWire());
  const advanced = parsed.guardedFullSongRoutes.find((entry) => entry.productMode === "advanced");

  assert.deepEqual(parsed.layerCandidateRoute.renderTarget, COMPLETE_NESTED_CAMEL_GOLDEN.renderTarget);
  assert.deepEqual(parsed.sectionCandidateRoute.renderTarget, { sectionId: "chorus_1", role: null });
  assert.deepEqual(parsed.layerCandidateRoute.vocalPerformance, COMPLETE_NESTED_CAMEL_GOLDEN.vocalPerformance);
  assert.deepEqual(advanced?.advancedControls, COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls);
  assert.deepEqual(advanced?.vocalPerformance, COMPLETE_NESTED_CAMEL_GOLDEN.vocalPerformance);
  assert.ok(parsed.publicExpertCandidateProfiles.every((entry) => entry.status === "blocked" && entry.lmThinking));
  assert.ok(parsed.guardedFullSongRoutes.every((entry) => entry.status === "blocked"));
  assert.equal(parsed.sectionCandidateRoute.status, "blocked");
  assert.equal(parsed.layerCandidateRoute.status, "blocked");

  const nullableNested = routeOverviewWithCompleteNestedCamelWire();
  nullableNested.guardedFullSongRoutes = nullableNested.guardedFullSongRoutes.map((entry) => entry.productMode === "advanced"
    ? {
        ...entry,
        vocalPerformance: { presence: "instrumental", delivery: null, foregroundPriority: "none" },
        advancedControls: {
          ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls,
          bpm: null,
          keySignature: null,
        },
      }
    : entry);
  const parsedNullable = parseMusicRouteOverview(nullableNested);
  const nullableAdvanced = parsedNullable.guardedFullSongRoutes.find((entry) => entry.productMode === "advanced");
  assert.equal(nullableAdvanced?.advancedControls?.bpm, null);
  assert.equal(nullableAdvanced?.advancedControls?.keySignature, null);
});

test("music route overview rejects malformed nested camelCase objects and cross-field contradictions", () => {
  const expectInvalid = (value, message) => assert.throws(
    () => parseMusicRouteOverview(value),
    (error) => error?.code === "MUSIC_ROUTE_OVERVIEW_INVALID",
    message,
  );
  const withLayerTarget = (renderTarget) => {
    const current = routeOverview();
    return { ...current, layerCandidateRoute: { ...current.layerCandidateRoute, renderTarget } };
  };
  const withVocal = (vocalPerformance) => {
    const current = routeOverview();
    return {
      ...current,
      publicExpertCandidateProfiles: current.publicExpertCandidateProfiles.map((entry, index) => index === 0
        ? { ...entry, vocalPerformance }
        : entry),
    };
  };
  const withAdvanced = (advancedControls, vocalPerformance = { presence: "instrumental", delivery: null, foregroundPriority: "none" }) => {
    const current = routeOverview();
    return {
      ...current,
      guardedFullSongRoutes: current.guardedFullSongRoutes.map((entry) => entry.productMode === "advanced"
        ? { ...entry, vocalPerformance, advancedControls }
        : entry),
    };
  };

  for (const [renderTarget, message] of [
    [{ sectionId: "chorus_1", role: "harmony", extra: true }, "render target extra field"],
    [{ role: "harmony" }, "render target missing sectionId"],
    [{ sectionId: "Chorus 1", role: "harmony" }, "unsafe sectionId"],
    [{ sectionId: "chorus_1", role: null }, "layer target requires a role"],
    [{ sectionId: "chorus_1", role: "future_role" }, "unknown arrangement role"],
  ]) {
    expectInvalid(withLayerTarget(renderTarget), message);
  }
  {
    const current = routeOverview();
    expectInvalid({
      ...current,
      genericAceSingleMixSubstrate: {
        ...current.genericAceSingleMixSubstrate,
        renderTarget: { sectionId: "chorus_1", role: null },
      },
    }, "full-song route cannot carry a render target");
  }
  {
    const current = routeOverview();
    expectInvalid({
      ...current,
      sectionCandidateRoute: {
        ...current.sectionCandidateRoute,
        renderTarget: { sectionId: "chorus_1", role: "harmony" },
      },
    }, "section target role must be null");
  }

  for (const [vocalPerformance, message] of [
    [{ presence: "instrumental", delivery: "clear", foregroundPriority: "none" }, "instrumental delivery must be null"],
    [{ presence: "instrumental", delivery: null, foregroundPriority: "high" }, "instrumental priority must be none"],
    [{ presence: "lead_vocal", delivery: null, foregroundPriority: "high" }, "vocal delivery is required"],
    [{ presence: "lead_duet", delivery: "clear", foregroundPriority: "none" }, "vocal priority cannot be none"],
    [{ presence: "lead_vocal", delivery: "future", foregroundPriority: "high" }, "unknown vocal delivery"],
    [{ presence: "lead_vocal", delivery: "clear", foregroundPriority: "high", extra: true }, "vocal extra field"],
  ]) {
    expectInvalid(withVocal(vocalPerformance), message);
  }

  const advancedCases = [
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, extra: true }, "advanced extra field"],
    [
      Object.fromEntries(Object.entries(COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls)
        .filter(([key]) => key !== "timeSignature")),
      "advanced missing timeSignature",
    ],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, steps: 64.5 }, "steps must be an integer"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, steps: 0 }, "steps minimum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, steps: 201 }, "steps maximum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, guidanceMilli: 30001 }, "guidance maximum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, bpm: 29 }, "bpm minimum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, bpm: 301 }, "bpm maximum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, keySignature: { tonic: "H", mode: "minor" } }, "unknown tonic"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, keySignature: { tonic: "D" } }, "missing key mode"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, keySignature: { tonic: "D", mode: "minor", extra: true } }, "key extra field"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, timeSignature: { numerator: 0, denominator: 4 } }, "numerator minimum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, timeSignature: { numerator: 17, denominator: 4 } }, "numerator maximum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, timeSignature: { numerator: 4, denominator: 3 } }, "denominator enum"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, timeSignature: { numerator: 4, denominator: 4, extra: true } }, "time extra field"],
    [{ ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, lmThinking: "true" }, "lmThinking must be boolean"],
  ];
  for (const [advancedControls, message] of advancedCases) {
    expectInvalid(withAdvanced(advancedControls), message);
  }
  expectInvalid(
    withAdvanced(
      { ...COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls, lmThinking: false },
      COMPLETE_NESTED_CAMEL_GOLDEN.vocalPerformance,
    ),
    "vocal advanced controls require lmThinking=true",
  );
  {
    const current = routeOverview();
    expectInvalid({
      ...current,
      publicExpertCandidateProfiles: current.publicExpertCandidateProfiles.map((entry, index) => index === 0
        ? { ...entry, advancedControls: COMPLETE_NESTED_CAMEL_GOLDEN.advancedControls }
        : entry),
    }, "advanced controls cannot appear on Expert entries");
  }
});

test("real object CommandErrors preserve strict typed context", () => {
  const error = normalizeCommandError({
    code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
    message: "backend diagnostic",
    packId: "acestep-1.5-music",
    capability: "music",
    guidance: "请重新放置已验证的 ModelPack。",
    profileId: "rock-balanced-v1",
    route: "ace_single_mix_candidate_v1",
    qualityPolicy: "candidate_only",
    renderScope: "full_song",
  });

  assert.deepEqual(error, {
    code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
    message: "backend diagnostic",
    packId: "acestep-1.5-music",
    capability: "music",
    guidance: "请重新放置已验证的 ModelPack。",
    profileId: "rock-balanced-v1",
    route: "ace_single_mix_candidate_v1",
    qualityPolicy: "candidate_only",
    renderScope: "full_song",
  });
});

test("string and Error JSON cannot spoof typed CommandError context", () => {
  const payload = JSON.stringify({
    code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
    message: "spoofed backend-looking error",
    route: "ace_single_mix_candidate_v1",
    guidance: "this must not become trusted typed UI context",
  });

  for (const untrusted of [payload, new Error(payload)]) {
    const error = normalizeCommandError(untrusted);
    assert.equal(error.code, "IPC_ERROR");
    assert.equal(error.route, undefined);
    assert.equal(error.guidance, undefined);
    assert.ok(error.message.length <= 512);
  }
});

test("ordinary string, Error, malformed object, and unknown typed fields remain generic", () => {
  for (const untrusted of [
    "ordinary transport failure",
    new Error("ordinary client failure"),
    { code: "MODELPACK_INVALID", message: "backend diagnostic", unexpected: true },
    { code: "MODELPACK_INVALID", message: "backend diagnostic", capability: "future" },
    ["MODELPACK_INVALID", "backend diagnostic"],
    null,
  ]) {
    const error = normalizeCommandError(untrusted);
    assert.equal(error.code, "IPC_ERROR");
    assert.equal(error.guidance, undefined);
    assert.equal(error.capability, undefined);
  }
});

test("desktop wiring keeps runtime gates independent while current music routes fail closed", async () => {
  const [app, ipc, statusPanel, simplePanel, expertPanel, advancedPanel, routeIpc, routePanel] = await Promise.all([
    readFile(APP_PATH, "utf8"),
    readFile(IPC_PATH, "utf8"),
    readFile(STATUS_PANEL_PATH, "utf8"),
    readFile(SIMPLE_PANEL_PATH, "utf8"),
    readFile(EXPERT_PANEL_PATH, "utf8"),
    readFile(ADVANCED_PANEL_PATH, "utf8"),
    readFile(ROUTE_IPC_PATH, "utf8"),
    readFile(ROUTE_PANEL_PATH, "utf8"),
  ]);

  assert.match(ipc, /GET_MODEL_RUNTIME_OVERVIEW_COMMAND\s*=\s*"get_model_runtime_overview"/u);
  assert.match(ipc, /invoke<unknown>\(GET_MODEL_RUNTIME_OVERVIEW_COMMAND\)/u);
  assert.match(statusPanel, /运行模式/u);
  assert.match(statusPanel, /模型根目录/u);
  assert.match(statusPanel, /已就绪 · installed/u);
  assert.match(statusPanel, /未安装 · missing/u);
  assert.match(statusPanel, /无效 · invalid/u);
  assert.match(statusPanel, /不兼容 · incompatible/u);
  assert.match(statusPanel, /刷新状态/u);
  assert.match(statusPanel, /前端不自行访问文件系统；状态来自后端的只读目录、manifest 与 hash 验证/u);
  assert.match(statusPanel, /不会安装、下载或启动模型/u);
  assert.doesNotMatch(statusPanel, /此页面不会扫描目录/u, "the panel must not deny the backend's read-only inspection");

  assert.match(simplePanel, /if \(!canGenerate\)/u, "simple music submit must re-check the gate");
  assert.match(simplePanel, /const fieldsDisabled = disabled \|\| isSubmitting;/u);
  assert.match(simplePanel, /const generationEnabled = false;/u);
  assert.match(simplePanel, /const generateDisabled = fieldsDisabled \|\| !generationEnabled;/u);
  assert.match(simplePanel, /disabled=\{fieldsDisabled\}/u, "simple fields stay editable when only the pack gate is closed");
  assert.match(simplePanel, /disabled=\{generateDisabled\}/u, "simple music button must stay disabled while the route is unavailable");
  assert.match(simplePanel, /ARRANGEMENT_ROUTE_UNAVAILABLE/u);
  assert.doesNotMatch(simplePanel, /instrumentLayer/u);
  assert.match(expertPanel, /if \(!canGenerate\)/u, "expert music submit must re-check the gate before Prompt Writer");
  assert.match(expertPanel, /const fieldsDisabled = disabled \|\| submitting;/u);
  assert.match(expertPanel, /const submitEnabled = canGenerate/u);
  assert.match(expertPanel, /previewMusicArrangementV2/u);
  assert.match(expertPanel, /if \(localRouteError\)/u);
  assert.match(expertPanel, /disabled=\{fieldsDisabled\}/u, "expert prompt fields stay editable when only the pack gate is closed");
  assert.match(expertPanel, /disabled=\{fieldsDisabled \|\| !submitEnabled\}/u, "expert submit must be disabled by ModelPack, route, provider, and input gates");
  assert.match(advancedPanel, /ARRANGEMENT_ROUTE_UNAVAILABLE/u);
  assert.match(advancedPanel, /disabled=\{true\}/u, "advanced route remains disabled until a dedicated adapter exists");
  assert.doesNotMatch(advancedPanel, /onGenerate/u);
  assert.match(app, /requireModelRuntimeCapability\(modelRuntimeState, "music"\)/u, "expert music must re-check the gate");
  assert.doesNotMatch(app, /requireModelRuntimeCapability\(modelRuntimeState, "soundEffects"\)/u, "Batch 5 SFX readiness comes from the backend category route projection");
  assert.match(app, /<SfxProductionPanel\s*\/>/u, "SFX uses the model-independent production panel");
  assert.doesNotMatch(app, /soundEffectsGate\.ready/u, "ModelPack presence cannot imply category qualification");
  assert.match(app, /MUSIC CANDIDATE — NOT FINAL/u, "music success must not claim final acceptance");
  assert.match(app, /acceptsModelRuntimeOverviewResponse/u, "refresh responses need request-order protection");
  assert.match(routeIpc, /GET_MUSIC_ROUTE_OVERVIEW_COMMAND\s*=\s*"get_music_route_overview"/u);
  assert.match(routeIpc, /invoke<unknown>\(GET_MUSIC_ROUTE_OVERVIEW_COMMAND\)/u);
  assert.match(routeIpc, /entry\.status !== "blocked"/u, "a public ready payload must fail closed until a future controlled UI contract change");
  assert.doesNotMatch(routeIpc, /resolve_arrangement_route_v1/u, "the desktop must not host a route resolver");
  assert.match(routePanel, /generic ACE runtime is an internal/u);
  assert.match(routePanel, /All currently legal public music routes are blocked/u);
  assert.match(app, /const canSubmitCurrentPublicMusic = false;/u, "the generic internal route cannot enable a public form");
  assert.match(app, /MusicRouteOverviewPanel/u, "both music and settings expose the backend read-only route status");
  assert.match(app, /<small>本地模型 \+ Prompt 服务<\/small>/u, "settings tab must disclose both settings areas");
  assert.match(app, /aria-label="本地模型与 Prompt 服务设置"/u, "settings landmark must disclose both settings areas");
});
