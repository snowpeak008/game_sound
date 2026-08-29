import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path), "utf8");

const receipt = {
  schemaVersion: "1.0.0",
  requestId: "select-neutral-asset-001",
  eventId: "select",
  styleId: "neutral_clear--balanced",
  assetId: "550e8400-e29b-51d4-a716-446655440000",
  mediaSha256: "81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f",
  bytes: 20000,
  frameCount: 3000,
  sampleRateHz: 48000,
  channels: 2,
  sampleWidthBits: 24,
  productionCellRegistrySha256: "29a04b78160837ba25928993271d3589285ea983e4144f1d3e07cd57affb33a0",
  productionBindingKind: "legacy_exact_human_audio",
  eventScoreSha256: null,
  projectRevision: 7,
  idempotentReplay: false,
};

test("Batch 41 asset receipt is strict, path-free, and freezes PCM24 project identity", async () => {
  const schema = JSON.parse(await read("schemas/sfx/system-interaction-template-asset-receipt.v1.schema.json"));
  const validate = new Ajv2020({ strict: true, allErrors: true }).compile(schema);
  assert.equal(validate(receipt), true, JSON.stringify(validate.errors));
  for (const changed of [
    { ...receipt, future: true },
    { ...receipt, relativePath: "generated/system-interaction/select.wav" },
    { ...receipt, mediaSha256: receipt.mediaSha256.toUpperCase() },
    { ...receipt, assetId: "550e8400-e29b-41d4-a716-446655440000" },
    { ...receipt, sampleRateHz: 44100 },
    { ...receipt, channels: 1 },
    { ...receipt, sampleWidthBits: 16 },
    { ...receipt, productionCellRegistrySha256: "0".repeat(64) },
    { ...receipt, productionBindingKind: "event_score_v1" },
    { ...receipt, eventScoreSha256: "a".repeat(64) },
    { ...receipt, projectRevision: 0 },
    { ...receipt, idempotentReplay: null },
  ]) assert.equal(validate(changed), false, JSON.stringify(changed));
});

test("Batch 41 Desktop saves through managed IPC and removes browser-download persistence", async () => {
  const [panel, ipc, contracts, composition, build, capability] = await Promise.all([
    read("apps/desktop/src/sfx-production/SfxProductionPanel.tsx"),
    read("apps/desktop/src/sfx-production/ipc.ts"),
    read("apps/desktop/src/sfx-production/system-interaction-templates.ts"),
    read("apps/desktop/src-tauri/src/lib.rs"),
    read("apps/desktop/src-tauri/build.rs"),
    read("apps/desktop/src-tauri/capabilities/default.json"),
  ]);
  assert.match(panel, /保存到项目资产/u);
  assert.match(panel, /saveSystemInteractionTemplateAsset\(templateRequest\)/u);
  assert.doesNotMatch(panel, /<a[^>]+download=/u);
  assert.match(ipc, /save_system_interaction_template_asset/u);
  assert.match(contracts, /SystemInteractionTemplateAssetReceiptV1/u);
  assert.match(composition, /FilesystemSystemInteractionAssetWriter/u);
  assert.match(composition, /with_system_interaction_template_asset_service/u);
  assert.match(build, /"save_system_interaction_template_asset"/u);
  assert.match(capability, /"allow-save-system-interaction-template-asset"/u);
  const contractStart = contracts.indexOf("export interface SystemInteractionTemplateAssetReceiptV1");
  const contractEnd = contracts.indexOf("\n}", contractStart);
  const receiptContract = contracts.slice(contractStart, contractEnd + 2);
  assert.ok(contractStart >= 0 && contractEnd > contractStart);
  for (const forbidden of ["relativePath", "providerId", "modelId", "seed", "dspControls"]) {
    assert.doesNotMatch(receiptContract, new RegExp(`readonly ${forbidden}(?:\\W|$)`, "u"));
  }
});
