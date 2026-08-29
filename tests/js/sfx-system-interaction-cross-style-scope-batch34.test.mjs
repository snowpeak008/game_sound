import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));

test("Batch 37 restores only the exact human-approved neutral warning cell", async () => {
  const [scopeSchema, scope, requestSchema, responseSchema] = await Promise.all([
    readJson("schemas/sfx/qualification/system-interaction-cross-style-semantic-scope.v1.schema.json"),
    readJson("schemas/sfx/qualification/system-interaction-cross-style-semantic-scope.v1.json"),
    readJson("schemas/sfx/system-interaction-template-request.v1.schema.json"),
    readJson("schemas/sfx/system-interaction-template-resolution.v1.schema.json"),
  ]);
  const ajv = new Ajv2020({ strict: true, allErrors: true });
  const validateScope = ajv.compile(scopeSchema);
  const validateRequest = ajv.compile(requestSchema);
  const validateResponse = ajv.compile(responseSchema);
  assert.equal(validateScope(scope), true, JSON.stringify(validateScope.errors));
  assert.equal(scope.qualified_core_cell_count, 18);
  assert.equal(scope.qualified_total_cell_count, 30);
  assert.equal(scope.batch37_warning_human_response_file_sha256, "36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e");
  assert.equal(scope.batch37_warning_human_analysis_file_sha256, "6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1");
  assert.equal(scope.batch37_warning_reviewed_candidate_sha256, "ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038");
  assert.equal(scope.machine_scores_can_promote, false);
  assert.deepEqual(scope.core_events.map((event) => [event.event_id, event.allowed_style_ids.length]), [
    ["confirm", 16], ["error", 1], ["warning", 1],
  ]);

  const request = {
    schemaVersion: "1.0.0",
    requestId: "batch34-scope-001",
    mode: "standard",
    standard: { eventId: "confirm", styleId: "luxury_glass--balanced" },
    custom: null,
  };
  assert.equal(validateRequest(request), true, JSON.stringify(validateRequest.errors));
  request.standard.eventId = "error";
  assert.equal(validateRequest(request), false, "error cross-style request must fail");
  request.standard.styleId = "neutral_clear--balanced";
  assert.equal(validateRequest(request), true, JSON.stringify(validateRequest.errors));
  request.standard.eventId = "warning";
  assert.equal(validateRequest(request), true, JSON.stringify(validateRequest.errors));
  request.standard.styleId = "soft_round--balanced";
  assert.equal(validateRequest(request), false, "unreviewed warning style must remain blocked");
  request.standard.styleId = "neutral_clear--balanced";

  const response = {
    schemaVersion: "1.0.0",
    requestId: "batch34-scope-001",
    mode: "standard",
    eventId: "error",
    styleId: "neutral_clear--balanced",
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
  assert.equal(validateResponse(response), true, JSON.stringify(validateResponse.errors));
  response.eventId = "warning";
  assert.equal(validateResponse(response), true, JSON.stringify(validateResponse.errors));
  response.styleId = "luxury_glass--balanced";
  assert.equal(validateResponse(response), false, "unreviewed warning response style must remain blocked");

  const promoted = structuredClone(scope);
  promoted.core_events[2].allowed_style_ids.push("luxury_glass--balanced");
  assert.equal(validateScope(promoted), false);
  const scored = structuredClone(scope);
  scored.machine_scores_can_promote = true;
  assert.equal(validateScope(scored), false);
  assert.equal(validateScope({ ...scope, future: true }), false);
});
