import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const readText = (path) => readFile(resolve(root, path), "utf8");

test("Batch 43 separates event usability from suite style qualification", async () => {
  const [schema, authority] = await Promise.all([
    readJson("schemas/sfx/qualification/system-interaction-sonic-family-authority.v1.schema.json"),
    readJson("schemas/sfx/qualification/system-interaction-sonic-family-authority.v1.json"),
  ]);
  const validate = new Ajv2020({ strict: true, allErrors: true }).compile(schema);
  assert.equal(validate(authority), true, JSON.stringify(validate.errors));
  assert.equal(authority.individual_event_semantics_granted, true);
  assert.equal(authority.suite_style_standard_granted, false);
  assert.equal(authority.machine_metrics_can_grant_suite_style, false);
  assert.equal(authority.anchor_selection_status, "human_selection_required");
  assert.deepEqual(authority.required_shared_dimensions, [
    "source_material_family", "transient_surface", "envelope_family", "spatial_depth", "tail_character",
  ]);
  assert.equal(authority.current_renderer_families.length, 15);
  assert.ok(new Set(authority.current_renderer_families.map(({ renderer_family_id }) => renderer_family_id)).size > 1,
    "authority must truthfully disclose the current mixed renderer families");

  const mutations = [];
  for (const [field, value] of [
    ["suite_style_standard_granted", true],
    ["machine_metrics_can_grant_suite_style", true],
    ["anchor_selection_status", "machine_selected"],
  ]) mutations.push({ ...structuredClone(authority), [field]: value });
  const missingDimension = structuredClone(authority);
  missingDimension.required_shared_dimensions.pop();
  mutations.push(missingDimension);
  const shortcut = structuredClone(authority);
  shortcut.prohibited_shortcuts[1] = "pitch_gain_eq_only_allowed";
  mutations.push(shortcut);
  const rendererDrift = structuredClone(authority);
  rendererDrift.current_renderer_families[7].renderer_family_id = "material-neutral-v1";
  mutations.push(rendererDrift);
  mutations.push({ ...structuredClone(authority), future: true });
  for (const mutation of mutations) assert.equal(validate(mutation), false, JSON.stringify(mutation));
});

test("Batch 43 exposes truthful suite status across schema, IPC, and Desktop", async () => {
  const [resolutionSchema, ipc, desktop, panel] = await Promise.all([
    readJson("schemas/sfx/system-interaction-template-resolution.v1.schema.json"),
    readText("crates/ipc/src/lib.rs"),
    readText("apps/desktop/src/sfx-production/system-interaction-templates.ts"),
    readText("apps/desktop/src/sfx-production/SfxProductionPanel.tsx"),
  ]);
  assert.equal(resolutionSchema.properties.suiteStyleStandardGranted.const, false);
  assert.equal(resolutionSchema.properties.sonicFamilyAuthorityPayloadSha256.const,
    "013f4c8469c8ac7dec056f70167fec6ac42f8fd43243369d62ade02a5b5b4379");
  assert.match(ipc, /suite_style_standard_granted/);
  assert.match(ipc, /sonic_family_authority_payload_sha256/);
  assert.match(desktop, /readonly suiteStyleStandardGranted: false/);
  assert.match(desktop, /readonly sonicFamilyAuthorityPayloadSha256: string/);
  assert.match(panel, /单事件已认证/);
  assert.match(panel, /套装风格待统一/);
  assert.doesNotMatch(panel, /production ready/);
});
