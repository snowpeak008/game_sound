import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path), "utf8");

const standard = {
  schemaVersion: "1.0.0",
  requestId: "system-template-001",
  mode: "standard",
  standard: { eventId: "confirm", styleId: "crystal_tech--balanced" },
  custom: null,
};

const custom = {
  schemaVersion: "1.0.0",
  requestId: "system-template-002",
  mode: "custom",
  standard: null,
  custom: { description: "生成一个机械触感、克制明确的系统警告音", locale: "zh-cn" },
};

test("Batch 17 request schema freezes strict standard/custom tagged modes", async () => {
  const schema = JSON.parse(await read("schemas/sfx/system-interaction-template-request.v1.schema.json"));
  const validate = new Ajv2020({ strict: true, allErrors: true }).compile(schema);
  assert.equal(validate(standard), true, JSON.stringify(validate.errors));
  assert.equal(validate(custom), true, JSON.stringify(validate.errors));
  for (const changed of [
    { ...standard, future: true },
    { ...standard, custom: custom.custom },
    { ...custom, standard: standard.standard },
    { ...standard, standard: { ...standard.standard, styleId: "crystal_tech--spacious" } },
    { ...standard, standard: { ...standard.standard, eventId: "Confirm" } },
    { ...custom, custom: { ...custom.custom, description: " /etc/passwd" } },
    { ...custom, custom: { ...custom.custom, description: "https://example.invalid/audio" } },
    { ...custom, custom: { ...custom.custom, description: "\t" } },
  ]) assert.equal(validate(changed), false, JSON.stringify(changed));
});

test("Batch 17 resolution freezes qualification hashes and never exposes DSP controls", async () => {
  const schema = JSON.parse(await read("schemas/sfx/system-interaction-template-resolution.v1.schema.json"));
  const validate = new Ajv2020({ strict: true, allErrors: true }).compile(schema);
  const resolution = {
    schemaVersion: "1.0.0",
    requestId: "system-template-001",
    mode: "standard",
    eventId: "confirm",
    styleId: "crystal_tech--balanced",
    resolutionEngine: "standard_selection",
    registryPayloadSha256: "dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774",
    qualificationPayloadSha256: "b99ba13ec1d6cdec0d63cf9f450742aedd74e79ea8bca6c904ee7d7a60f959e1",
    eventQualificationPayloadSha256: "9a585c4194808f7d75ee6c216c459d1f84b7f569d00a2bed0933d0f6ba2c59b0",
    eventStyleOverridePayloadSha256: "d7ef910bfa296f237fd92b1abca9f703cc07f548044494a60d1fb92aec2ffa2a",
    eventStyleExpansionPayloadSha256: "5c96937183554b3db1a8fc5d273f66444814531d0e82cf6d77c17a80d0ba4749",
    reviewedAnchorExpansionPayloadSha256: "addef019a02a524c28d8f44ba74328ca1301bc583e87c50f2afb88a28567b804",
    crossStyleSemanticScopePayloadSha256: "7032638759346ab0d09d68043cae60a1c14e4d38e9f67e059b5f1f9a1541e43e",
    soundExpressionAuthorityPayloadSha256: "d2e9fbfa3b65b46622c7690ff9b21c70e2bd1ce091ccaf5fa52d4c115158e3fb",
    sonicFamilyAuthorityPayloadSha256: "013f4c8469c8ac7dec056f70167fec6ac42f8fd43243369d62ade02a5b5b4379",
    productionReady: true,
    suiteStyleStandardGranted: false,
    rawDspControlsExposed: false,
  };
  assert.equal(validate(resolution), true, JSON.stringify(validate.errors));
  assert.equal(validate({ ...resolution, productionReady: false }), false);
  assert.equal(validate({ ...resolution, suiteStyleStandardGranted: true }), false);
  assert.equal(validate({ ...resolution, rawDspControlsExposed: true }), false);
  assert.equal(validate({ ...resolution, seed: 42 }), false);
});

test("Batch 17 Desktop exposes two templates and keeps WAV preview in-app", async () => {
  const [panel, contracts, ipc, composition, build] = await Promise.all([
    read("apps/desktop/src/sfx-production/SfxProductionPanel.tsx"),
    read("apps/desktop/src/sfx-production/system-interaction-templates.ts"),
    read("apps/desktop/src/sfx-production/ipc.ts"),
    read("apps/desktop/src-tauri/src/lib.rs"),
    read("apps/desktop/src-tauri/build.rs"),
  ]);
  assert.match(panel, /标准模板/u);
  assert.match(panel, /自定义模板/u);
  assert.match(panel, /直接生成 WAV/u);
  assert.match(panel, /<audio controls/u);
  assert.match(panel, /保存到项目资产/u);
  assert.match(panel, /new Blob\(\[bytes\], \{ type: "audio\/wav" \}\)/u);
  assert.doesNotMatch(panel, /<a[^>]+download=/u);
  assert.match(contracts, /SYSTEM_INTERACTION_STYLES/u);
  assert.match(contracts, /rawDspControlsExposed: false/u);
  assert.match(ipc, /resolve_system_interaction_template/u);
  assert.match(ipc, /render_system_interaction_template_audio/u);
  for (const command of ["resolve_system_interaction_template", "render_system_interaction_template_audio", "save_system_interaction_template_asset"]) {
    assert.match(composition, new RegExp(`commands::${command}`, "u"));
    assert.match(build, new RegExp(`"${command}"`, "u"));
  }
  for (const forbidden of ["seed", "steps", "cfg", "modelPath", "providerId"]) {
    assert.doesNotMatch(contracts, new RegExp(`readonly ${forbidden}(?:\\W|$)`, "u"));
  }
});
