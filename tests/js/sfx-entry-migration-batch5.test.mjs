import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path), "utf8");

test("Batch 5 Desktop SFX entry contains design facts and no provider-native generation controls", async () => {
  const [app, panel, contracts, ipc] = await Promise.all([
    read("apps/desktop/src/App.tsx"),
    read("apps/desktop/src/sfx-production/SfxProductionPanel.tsx"),
    read("apps/desktop/src/sfx-production/contracts.ts"),
    read("apps/desktop/src/sfx-production/ipc.ts"),
  ]);
  assert.match(app, /<SfxProductionPanel\s*\/>/u);
  assert.doesNotMatch(app, /generateSfx|SfxGenerationParams|startSfx|SFX_DEFAULTS/u);
  for (const field of ["category", "useCase", "candidateCount", "source", "action", "object", "materials", "targetMs", "perspective", "space", "desiredTimbre", "recognitionCues", "forbiddenArtifacts", "layerRoles", "masteringProfile"]) {
    assert.match(contracts, new RegExp(`readonly ${field}`, "u"), field);
  }
  assert.match(contracts, /candidateCount < 2 \|\| candidateCount > 8/u);
  assert.match(contracts, /list\(form\.materials, "材料", 8\)/u);
  assert.match(contracts, /list\(form\.desiredTimbre, "音色", 12\)/u);
  assert.match(contracts, /list\(form\.recognitionCues, "识别线索", 8\)/u);
  assert.match(contracts, /form\.useCase === "isolated_layer" && form\.layerRoles\.length !== 1/u);
  assert.match(contracts, /form\.category === "ambience" && form\.useCase !== "loop"/u);
  assert.match(contracts, /unsafePath = trimmed\.startsWith\("\/"\)/u);
  assert.match(panel, /当前 provider\/category 尚未通过生产路由门禁/u);
  assert.match(panel, /qualification：未授予/u);
  assert.match(ipc, /submit_sfx_production/u);
  assert.match(ipc, /get_sfx_production_route_overview/u);
  for (const forbidden of ["prompt", "negative", "seed", "steps", "cfg", "modelPath"]) {
    assert.doesNotMatch(contracts, new RegExp(`readonly ${forbidden}(?:\\W|$)`, "u"), forbidden);
  }
});

test("Batch 5 Tauri and ACL remove legacy generate_sfx and expose the authoritative entry", async () => {
  const [composition, build, capability] = await Promise.all([
    read("apps/desktop/src-tauri/src/lib.rs"), read("apps/desktop/src-tauri/build.rs"), read("apps/desktop/src-tauri/capabilities/default.json"),
  ]);
  for (const command of ["submit_sfx_production", "get_sfx_production_route_overview"]) {
    assert.match(composition, new RegExp(`commands::${command}`, "u"));
    assert.match(build, new RegExp(`"${command}"`, "u"));
  }
  assert.doesNotMatch(composition, /commands::generate_sfx/u);
  assert.doesNotMatch(build, /"generate_sfx"/u);
  assert.doesNotMatch(capability, /allow-generate-sfx/u);
  assert.match(composition, /SfxProductionEntryService::new\(generation_service\.clone\(\), sfx_planner\)/u);
});

test("Batch 5 MCP tools replace legacy SFX controls and expose route plus review status", async () => {
  const source = await read("crates/mcp-server/src/lib.rs");
  assert.match(source, /"name": "submit_sfx_production"/u);
  assert.match(source, /"name": "get_sfx_production_route_overview"/u);
  assert.match(source, /"name": "list_sfx_review_batches"/u);
  assert.doesNotMatch(source, /"name": "generate_sfx"/u);
  const start = source.indexOf("fn sfx_production_request_schema");
  const end = source.indexOf("fn sfx_production_receipt_schema", start);
  const schema = source.slice(start, end);
  assert.match(schema, /"additionalProperties": false/u);
  assert.match(schema, /"candidateCount"/u);
  assert.match(schema, /"minimum": 2, "maximum": 8/u);
  assert.match(schema, /let materials = json!\(\{[\s\S]*?"maxItems": 8/u);
  assert.match(schema, /let desired_timbre = json!\(\{[\s\S]*?"maxItems": 12/u);
  assert.match(schema, /let recognition_cues = json!\(\{[\s\S]*?"maxItems": 8/u);
  assert.match(schema, /let forbidden_artifacts = json!\(\{[\s\S]*?"maxItems": 16/u);
  assert.match(schema, /"const": "isolated_layer"/u);
  assert.match(schema, /"category": \{ "const": "ambience" \}/u);
  for (const forbidden of ["prompt", "negative", "seed", "steps", "cfg", "modelPath", "providerId"]) {
    assert.doesNotMatch(schema, new RegExp(`"${forbidden}"`, "u"), forbidden);
  }
  assert.match(source, /fixed_denominator_pass_rate\(\s*summary\.technical_pass_count,\s*summary\.expected_candidate_count/u);
  assert.match(source, /fixed_denominator_pass_rate\(\s*summary\.human_pass_count,\s*summary\.expected_candidate_count/u);
  const routeSchemaStart = source.indexOf("fn sfx_production_route_overview_schema");
  const routeSchemaEnd = source.indexOf("fn sfx_review_status_schema", routeSchemaStart);
  const routeSchema = source.slice(routeSchemaStart, routeSchemaEnd);
  assert.match(routeSchema, /"prefixItems": categories, "items": false/u);
  assert.match(routeSchema, /"category": \{ "const": category \}/u);
  assert.doesNotMatch(routeSchema, /providerId|displayName/u);
  const publicJobStart = source.indexOf("fn public_job_state_json");
  const publicJobEnd = source.indexOf("fn fixed_denominator_pass_rate", publicJobStart);
  const publicJob = source.slice(publicJobStart, publicJobEnd);
  for (const safe of ["candidateArtifactAvailable", "humanReviewRequired", "qualificationGranted"]) assert.match(publicJob, new RegExp(safe, "u"));
  for (const privateField of ["wavPath", "gpuName", "runtimeRevision", "modelRevision", "rawWavPath", "auditJsonPath"]) assert.doesNotMatch(publicJob, new RegExp(privateField, "u"));
  assert.match(source, /require_public_waveform_job_kind\(state\.kind\)\?/u);
  assert.match(source, /"SFX_REVIEW_TOKEN_REQUIRED"/u);
});

test("Batch 5 review surface shows real denominators, pass rates, waiting humans and no qualification", async () => {
  const panel = await read("apps/desktop/src/sfx-review/SfxReviewPanel.tsx");
  for (const label of ["真实分母", "技术通过率", "人工通过率", "等待人工", "Qualification", "未授予"]) assert.match(panel, new RegExp(label, "u"));
  assert.match(panel, /technicalPassCount \/ summary\.expectedCandidateCount/u);
  assert.match(panel, /humanPassCount \/ summary\.expectedCandidateCount/u);
  assert.doesNotMatch(panel, /technicalPassCount \/ summary\.generatedCount/u);
  assert.doesNotMatch(panel, /humanPassCount \/ summary\.humanReviewedCount/u);
});
