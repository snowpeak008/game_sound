import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = path.resolve(import.meta.dirname, "../..");
const schema = JSON.parse(
  await readFile(path.join(root, "schemas/export/export-profile.v1.schema.json"), "utf8"),
);
const modulePath = path.join(root, "tools/export/export-profile.mjs");
const source = await readFile(modulePath, "utf8");
const {
  compareExportProfiles,
  createDefaultExportProfile,
  fingerprintExportProfile,
  getBuiltInExportProfiles,
} = await import(`file://${modulePath.replaceAll("\\", "/")}`);

function compileSchema() {
  return new Ajv2020({ allErrors: true, strict: true }).compile(schema);
}

function validate(candidate) {
  const compiled = compileSchema();
  return { ok: compiled(candidate), errors: compiled.errors ?? [] };
}

test("P1-022 built-in SFX, BGM and Dialogue ExportProfiles validate", () => {
  const profiles = getBuiltInExportProfiles();
  assert.deepEqual(Object.keys(profiles).sort(), ["bgm", "dialogue", "sfx"]);
  for (const [kind, profile] of Object.entries(profiles)) {
    assert.equal(validate(profile).ok, true, kind);
    assert.equal(profile.schema_version, "1.0.0");
    assert.equal(profile.content_kind, kind);
    assert.equal(profile.target.engine, "unity");
    assert.equal(profile.audio.sample_rate_hz, 48_000);
    assert.equal(profile.audio.codec, "pcm_s24le");
  }
  assert.equal(profiles.sfx.unity_import.load_type, "decompress_on_load");
  assert.equal(profiles.bgm.unity_import.load_type, "streaming");
  assert.equal(profiles.dialogue.audio.channels, "mono");
});

test("P1-022 schema rejects future major versions and illegal export targets", () => {
  const future = createDefaultExportProfile("sfx", { schema_version: "2.0.0" });
  assert.equal(validate(future).ok, false);

  const wrongEngine = createDefaultExportProfile("sfx", { target: { engine: "web" } });
  assert.equal(validate(wrongEngine).ok, false);

  const absoluteTarget = createDefaultExportProfile("bgm", {
    target: { relative_root: "C:/game/Assets" },
  });
  assert.equal(validate(absoluteTarget).ok, false);

  const traversalTarget = createDefaultExportProfile("dialogue", {
    target: { relative_root: "../UnityProject/Assets" },
  });
  assert.equal(validate(traversalTarget).ok, false);
});

test("P1-022 profile fingerprints are deterministic and material changes trigger rerender", () => {
  const base = createDefaultExportProfile("bgm");
  const reordered = {
    unity_import: base.unity_import,
    render_invalidation: base.render_invalidation,
    loudness: base.loudness,
    audio: base.audio,
    target: base.target,
    content_kind: base.content_kind,
    display_name: base.display_name,
    profile_id: base.profile_id,
    schema_version: base.schema_version,
  };
  assert.equal(fingerprintExportProfile(base), fingerprintExportProfile(reordered));

  const displayOnly = createDefaultExportProfile("bgm", { display_name: "Music Profile" });
  assert.deepEqual(compareExportProfiles(base, displayOnly), {
    profileChanged: true,
    previousFingerprint: fingerprintExportProfile(base),
    nextFingerprint: fingerprintExportProfile(displayOnly),
    requiresRerender: false,
    requiresReexport: false,
    rerenderReasons: [],
  });

  const loudnessChanged = createDefaultExportProfile("bgm", {
    loudness: { integrated_lufs: -16 },
  });
  const loudnessDiff = compareExportProfiles(base, loudnessChanged);
  assert.equal(loudnessDiff.requiresRerender, true);
  assert.equal(loudnessDiff.requiresReexport, true);
  assert.deepEqual(loudnessDiff.rerenderReasons, ["loudness"]);
});

test("P1-022 Unity importer-only changes reexport without forcing audio rerender", () => {
  const base = createDefaultExportProfile("sfx");
  const importChanged = createDefaultExportProfile("sfx", {
    unity_import: { compression_format: "vorbis", quality: 0.8 },
  });
  assert.equal(validate(importChanged).ok, true);

  const diff = compareExportProfiles(base, importChanged);
  assert.equal(diff.profileChanged, true);
  assert.equal(diff.requiresRerender, false);
  assert.equal(diff.requiresReexport, true);
  assert.deepEqual(diff.rerenderReasons, []);
});

test("P1-022 ExportProfile helper stays free of persistent writes", () => {
  assert.doesNotMatch(source, /\bwriteFile\b|\bappendFile\b|\bmkdir\b|\brm\b|\brename\b/u);
});
