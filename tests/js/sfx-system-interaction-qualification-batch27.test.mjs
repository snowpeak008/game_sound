import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const read = (path) => readFile(resolve(root, path), "utf8");
const clone = (value) => structuredClone(value);

test("Batch 27 freezes exact per-event production and experimental dispositions", async () => {
  const [schemaText, registryText] = await Promise.all([
    read("schemas/sfx/qualification/system-interaction-event-qualification-registry.v1.schema.json"),
    read("schemas/sfx/qualification/system-interaction-event-qualification-registry.v1.json"),
  ]);
  const schema = JSON.parse(schemaText);
  const registry = JSON.parse(registryText);
  const validate = new Ajv2020({ strict: true, allErrors: true }).compile(schema);
  assert.equal(validate(registry), true, JSON.stringify(validate.errors));
  assert.deepEqual(
    registry.events.filter((event) => event.status === "production_ready").map((event) => event.event_id),
    ["confirm", "error", "warning"],
  );
  assert.deepEqual(
    registry.events.find((event) => event.event_id === "select"),
    { event_id: "select", status: "experimental_unqualified", reason: "human_semantic_unstable" },
  );
  assert.deepEqual(
    registry.events.find((event) => event.event_id === "notification"),
    { event_id: "notification", status: "production_revalidation_blocked", reason: "human_timbre_comfort_below_threshold" },
  );
  assert.equal(registry.machine_scores_can_promote, false);
  assert.equal(registry.qualification_granted_for_experimental_events, false);

  const mutations = [];
  const promoted = clone(registry);
  promoted.events[5] = { event_id: "select", status: "production_ready", reason: "batch16_human_approved" };
  mutations.push(promoted);
  const scored = clone(registry);
  scored.machine_scores_can_promote = true;
  mutations.push(scored);
  const reordered = clone(registry);
  [reordered.events[0], reordered.events[1]] = [reordered.events[1], reordered.events[0]];
  mutations.push(reordered);
  const duplicate = clone(registry);
  duplicate.events[5] = clone(duplicate.events[4]);
  mutations.push(duplicate);
  mutations.push({ ...registry, future: true });
  for (const mutation of mutations) assert.equal(validate(mutation), false, JSON.stringify(mutation));
});

test("Batch 40 exposes only the twelve exact neutral-only expansion cells", async () => {
  const [requestSchemaText, responseSchemaText, overrideSchemaText, overrideText, expansionSchemaText, expansionText, reviewedSchemaText, reviewedText, desktop] = await Promise.all([
    read("schemas/sfx/system-interaction-template-request.v1.schema.json"),
    read("schemas/sfx/system-interaction-template-resolution.v1.schema.json"),
    read("schemas/sfx/qualification/system-interaction-event-style-override.v1.schema.json"),
    read("schemas/sfx/qualification/system-interaction-event-style-override.v1.json"),
    read("schemas/sfx/qualification/system-interaction-event-style-expansion.v1.schema.json"),
    read("schemas/sfx/qualification/system-interaction-event-style-expansion.v1.json"),
    read("schemas/sfx/qualification/system-interaction-reviewed-anchor-expansion.v1.schema.json"),
    read("schemas/sfx/qualification/system-interaction-reviewed-anchor-expansion.v1.json"),
    read("apps/desktop/src/sfx-production/system-interaction-templates.ts"),
  ]);
  const requestSchema = JSON.parse(requestSchemaText);
  const responseSchema = JSON.parse(responseSchemaText);
  const overrideSchema = JSON.parse(overrideSchemaText);
  const override = JSON.parse(overrideText);
  const expansionSchema = JSON.parse(expansionSchemaText);
  const expansion = JSON.parse(expansionText);
  const reviewedSchema = JSON.parse(reviewedSchemaText);
  const reviewed = JSON.parse(reviewedText);
  const ajv = new Ajv2020({ strict: true, allErrors: true });
  const validateRequest = ajv.compile(requestSchema);
  const validateResponse = ajv.compile(responseSchema);
  const validateOverride = ajv.compile(overrideSchema);
  const validateExpansion = ajv.compile(expansionSchema);
  const validateReviewed = ajv.compile(reviewedSchema);
  assert.equal(validateOverride(override), true, JSON.stringify(validateOverride.errors));
  assert.deepEqual(override.overrides, [{
    event_id: "notification",
    style_id: "neutral_clear--balanced",
    status: "production_ready",
    renderer_version: "notification-crisp-dsp-v1.1",
    reviewed_candidate_sha256: "7d9fb7cab0038c4bd246636adea028393e5c1c2ed90fc6d417ff5d6869250d4b",
    human_response_sha256: "7fcb6a5f658dcab89b3a5eaf4db948979e6e11cb104f443bce48de082ea74e95",
    gain_db_milli: 1500,
  }]);
  assert.equal(override.machine_scores_can_promote, false);
  assert.equal(override.qualification_granted_for_unlisted_cells, false);
  assert.equal(validateExpansion(expansion), true, JSON.stringify(validateExpansion.errors));
  assert.deepEqual(expansion.cells.map((cell) => cell.event_id), ["toggle_on", "toggle_off", "panel_open"]);
  assert.deepEqual(expansion.cells.map((cell) => cell.style_id), Array(3).fill("neutral_clear--balanced"));
  assert.equal(expansion.machine_scores_can_promote, false);
  assert.equal(expansion.qualification_granted_for_unlisted_cells, false);
  const forgedExpansion = clone(expansion);
  forgedExpansion.cells[0].style_id = "soft_round--balanced";
  assert.equal(validateExpansion(forgedExpansion), false);
  assert.equal(validateReviewed(reviewed), true, JSON.stringify(validateReviewed.errors));
  assert.deepEqual(reviewed.cells.map((cell) => cell.event_id), [
    "hover", "progress_increment", "workflow_step_advanced", "delete_commit", "panel_close", "denied", "achievement",
  ]);
  assert.deepEqual(reviewed.cells.map((cell) => cell.style_id), Array(7).fill("neutral_clear--balanced"));
  assert.equal(reviewed.machine_scores_can_promote, false);
  assert.equal(reviewed.qualification_granted_for_unlisted_cells, false);
  const forgedReviewed = clone(reviewed);
  forgedReviewed.cells[6].reviewed_candidate_sha256 = "0".repeat(64);
  assert.equal(validateReviewed(forgedReviewed), false);

  const publicEvents = [
    "confirm", "error", "warning", "notification", "toggle_on", "toggle_off", "panel_open", "hover",
    "select", "progress_increment", "workflow_step_advanced", "delete_commit", "panel_close", "denied", "achievement",
  ];
  const neutralOnlyEvents = ["error", ...publicEvents.slice(2)];
  assert.deepEqual(requestSchema.$defs.eventId.enum, publicEvents);
  assert.deepEqual(responseSchema.properties.eventId.enum, publicEvents);
  assert.equal(responseSchema.properties.productionReady.const, true);
  const request = {
    schemaVersion: "1.0.0",
    requestId: "notification-neutral-001",
    mode: "standard",
    standard: { eventId: "notification", styleId: "neutral_clear--balanced" },
    custom: null,
  };
  const unreviewedStyles = requestSchema.$defs.styleId.enum.filter((styleId) => styleId !== "neutral_clear--balanced");
  assert.equal(unreviewedStyles.length, 15);
  for (const eventId of neutralOnlyEvents) {
    request.standard.eventId = eventId;
    request.standard.styleId = "neutral_clear--balanced";
    assert.equal(validateRequest(request), true, JSON.stringify(validateRequest.errors));
    for (const styleId of unreviewedStyles) {
      request.standard.styleId = styleId;
      assert.equal(validateRequest(request), false, `unreviewed request cell ${eventId}/${styleId} must be rejected`);
    }
  }
  request.standard.styleId = "neutral_clear--balanced";

  const response = {
    schemaVersion: "1.0.0",
    requestId: "notification-neutral-001",
    mode: "standard",
    eventId: "notification",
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
  for (const eventId of neutralOnlyEvents) {
    response.eventId = eventId;
    response.styleId = "neutral_clear--balanced";
    assert.equal(validateResponse(response), true, JSON.stringify(validateResponse.errors));
    for (const styleId of unreviewedStyles) {
      response.styleId = styleId;
      assert.equal(validateResponse(response), false, `response cannot claim unreviewed cell ${eventId}/${styleId}`);
    }
  }

  const desktopIds = [...desktop.matchAll(/\{ id: "([a-z_]+)", label:/gu)].map((match) => match[1]);
  assert.deepEqual(desktopIds, publicEvents);
  assert.match(desktop, /NEUTRAL_ONLY_EVENTS\.has\(eventId\) && styleId !== "neutral_clear--balanced"/u);
  assert.match(desktop, /systemInteractionStylesForEvent/u);
  for (const experimental of ["progress_tick"]) {
    assert.equal(desktopIds.includes(experimental), false);
  }
});
