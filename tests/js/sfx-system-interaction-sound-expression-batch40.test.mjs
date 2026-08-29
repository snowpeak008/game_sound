import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));

test("Batch 40 freezes classification-only sound expression and one exact select cell", async () => {
  const [schema, authority, requestSchema, responseSchema] = await Promise.all([
    readJson("schemas/sfx/qualification/system-interaction-sound-expression-authority.v1.schema.json"),
    readJson("schemas/sfx/qualification/system-interaction-sound-expression-authority.v1.json"),
    readJson("schemas/sfx/system-interaction-template-request.v1.schema.json"),
    readJson("schemas/sfx/system-interaction-template-resolution.v1.schema.json"),
  ]);
  const ajv = new Ajv2020({ strict: true, allErrors: true });
  const validateAuthority = ajv.compile(schema);
  const validateRequest = ajv.compile(requestSchema);
  const validateResponse = ajv.compile(responseSchema);
  assert.equal(validateAuthority(authority), true, JSON.stringify(validateAuthority.errors));
  assert.equal(authority.ai_role, "classification_only");
  assert.equal(authority.production_synthesis_policy, "qualified_anchor_only");
  assert.equal(authority.new_mapping_max_candidate_count, 3);
  assert.equal(authority.same_hypothesis_extension_allowed, false);
  assert.equal(authority.generalization_from_exact_anchor_allowed, false);
  assert.equal(authority.machine_scores_can_promote, false);
  assert.equal(authority.qualification_granted_for_unlisted_cells, false);
  assert.deepEqual(authority.anchors.map(({ event_id, style_id, reviewed_candidate_sha256 }) => [event_id, style_id, reviewed_candidate_sha256]), [[
    "select", "neutral_clear--balanced", "81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f",
  ]]);

  for (const mutation of [
    { ...structuredClone(authority), ai_role: "freehand_synthesis" },
    { ...structuredClone(authority), new_mapping_max_candidate_count: 4 },
    { ...structuredClone(authority), same_hypothesis_extension_allowed: true },
    { ...structuredClone(authority), generalization_from_exact_anchor_allowed: true },
    { ...structuredClone(authority), machine_scores_can_promote: true },
    { ...structuredClone(authority), future: true },
  ]) assert.equal(validateAuthority(mutation), false, JSON.stringify(mutation));
  const forged = structuredClone(authority);
  forged.anchors[0].style_id = "soft_round--balanced";
  assert.equal(validateAuthority(forged), false);

  const request = { schemaVersion:"1.0.0", requestId:"select-neutral-001", mode:"standard", standard:{ eventId:"select", styleId:"neutral_clear--balanced" }, custom:null };
  assert.equal(validateRequest(request), true, JSON.stringify(validateRequest.errors));
  request.standard.styleId = "soft_round--balanced";
  assert.equal(validateRequest(request), false, "unreviewed select style must fail closed");

  const response = {
    schemaVersion:"1.0.0", requestId:"select-neutral-001", mode:"standard", eventId:"select", styleId:"neutral_clear--balanced", resolutionEngine:"standard_selection",
    registryPayloadSha256:"dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774", qualificationPayloadSha256:"b99ba13ec1d6cdec0d63cf9f450742aedd74e79ea8bca6c904ee7d7a60f959e1",
    eventQualificationPayloadSha256:"9a585c4194808f7d75ee6c216c459d1f84b7f569d00a2bed0933d0f6ba2c59b0", eventStyleOverridePayloadSha256:"d7ef910bfa296f237fd92b1abca9f703cc07f548044494a60d1fb92aec2ffa2a",
    eventStyleExpansionPayloadSha256:"5c96937183554b3db1a8fc5d273f66444814531d0e82cf6d77c17a80d0ba4749", reviewedAnchorExpansionPayloadSha256:"addef019a02a524c28d8f44ba74328ca1301bc583e87c50f2afb88a28567b804",
    crossStyleSemanticScopePayloadSha256:"7032638759346ab0d09d68043cae60a1c14e4d38e9f67e059b5f1f9a1541e43e", soundExpressionAuthorityPayloadSha256:"d2e9fbfa3b65b46622c7690ff9b21c70e2bd1ce091ccaf5fa52d4c115158e3fb",
    sonicFamilyAuthorityPayloadSha256:"013f4c8469c8ac7dec056f70167fec6ac42f8fd43243369d62ade02a5b5b4379", productionReady:true, suiteStyleStandardGranted:false, rawDspControlsExposed:false,
  };
  assert.equal(validateResponse(response), true, JSON.stringify(validateResponse.errors));
  response.styleId = "soft_round--balanced";
  assert.equal(validateResponse(response), false, "response cannot generalize exact select anchor");
});
