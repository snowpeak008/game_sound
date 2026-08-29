import assert from "node:assert/strict";
import test from "node:test";

import {
  MUSIC_STYLE_PROFILES,
  SIMPLE_MUSIC_DURATION_OPTIONS,
  SIMPLE_MUSIC_MOOD_OPTIONS,
  SIMPLE_MUSIC_VOCAL_OPTIONS,
  buildSimpleMusicRequest,
  getMusicStyleProfile,
  getSimpleMusicVocalOption,
} from "../../apps/desktop/src/presets/music-presets.ts";

const REQUEST_ID = "music-request-v2-0123456789abcdef";
const PROJECT_ID = "550e8400-e29b-41d4-a716-446655440000";

test("simple UI exposes exactly the seven frozen Batch 2 style profiles", () => {
  assert.deepEqual(
    MUSIC_STYLE_PROFILES.map((profile) => profile.id),
    [
      "rock-balanced-v1",
      "rnb-balanced-v1",
      "folk-balanced-v1",
      "rap-balanced-v1",
      "edm-balanced-v1",
      "mainstream-pop-balanced-v1",
      "pop-ballad-balanced-v1",
    ],
  );
  assert.equal(MUSIC_STYLE_PROFILES.length, 7);
  assert.throws(() => getMusicStyleProfile("legacy-preset"), /Unknown frozen music style profile/u);
});

test("every bounded simple choice constructs only a guarded full-song public v2 request", () => {
  assert.deepEqual(SIMPLE_MUSIC_DURATION_OPTIONS.map((option) => option.seconds), [60, 120, 180]);
  assert.deepEqual(SIMPLE_MUSIC_VOCAL_OPTIONS.map((option) => option.id), [
    "instrumental",
    "restrained-lead",
    "clear-lead",
  ]);

  for (const profile of MUSIC_STYLE_PROFILES) {
    for (const mood of SIMPLE_MUSIC_MOOD_OPTIONS) {
      for (const duration of SIMPLE_MUSIC_DURATION_OPTIONS) {
        for (const vocal of SIMPLE_MUSIC_VOCAL_OPTIONS) {
          const request = buildSimpleMusicRequest({
            profileId: profile.id,
            moodId: mood.id,
            durationSeconds: duration.seconds,
            vocalMode: vocal.id,
          }, REQUEST_ID, PROJECT_ID);

          assert.equal(request.schemaVersion, "2.0.0");
          assert.equal(request.requestId, REQUEST_ID);
          assert.equal(request.projectId, PROJECT_ID);
          assert.equal(request.productMode, "simple");
          assert.equal(request.styleProfileId, profile.id);
          assert.equal(request.qualityPolicy, "arrangement_guarded");
          assert.equal(request.renderScope, "full_song");
          assert.equal(request.renderTarget, null);
          assert.equal(request.densityProfileId, "balanced-v1");
          assert.equal(request.intentionalMinimalReason, null);
          assert.deepEqual(request.vocalPerformance, vocal.vocalPerformance);
          assert.equal(request.durationFrames, duration.seconds * 48_000);
          assert.equal(request.lyrics, null);
          assert.deepEqual(request.referenceUse, { assetId: null, scope: "none" });
          assert.equal(request.parentCandidateSha256, null);
          assert.ok(request.description.includes(profile.label));
          assert.ok(request.description.includes(mood.phrase));
          assert.equal("seed" in request, false);
          assert.equal("instrumentLayer" in request, false);
          assert.equal("sectionPlan" in request, false);
        }
      }
    }
  }
});

test("simple mapping rejects unknown bounded selections and non-v2 request identities", () => {
  assert.throws(
    () => buildSimpleMusicRequest({
      profileId: "rock-balanced-v1",
      moodId: "missing",
      durationSeconds: 60,
      vocalMode: "instrumental",
    }, REQUEST_ID, PROJECT_ID),
    /Unknown simple mood/u,
  );
  assert.throws(
    () => buildSimpleMusicRequest({
      profileId: "rock-balanced-v1",
      moodId: "warm",
      durationSeconds: 61,
      vocalMode: "instrumental",
    }, REQUEST_ID, PROJECT_ID),
    /Unsupported simple duration/u,
  );
  assert.throws(
    () => buildSimpleMusicRequest({
      profileId: "rock-balanced-v1",
      moodId: "warm",
      durationSeconds: 60,
      vocalMode: "instrumental",
    }, "caller-selected-id", PROJECT_ID),
    /strict v2 request ID/u,
  );
  assert.throws(() => getSimpleMusicVocalOption("choir"), /Unknown simple vocal performance/u);
});
