import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const schemaFiles = {
  arrangement_intent: "arrangement-intent.v1.schema.json",
  section_arrangement_plan: "section-arrangement-plan.v1.schema.json",
  music_quality_disposition: "music-quality-disposition.v1.schema.json",
  music_generation_request: "music-generation-request.v2.schema.json",
  music_design_plan: "music-design-plan.v2.schema.json",
};
const candidateSha256 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const reviewRecordSha256s = [
  "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
  "1111111111111111111111111111111111111111111111111111111111111111",
];
const roleNames = [
  "rhythm",
  "bass",
  "harmony",
  "motif_countermelody",
  "texture_space",
  "transition_fill",
];

const fixture = JSON.parse(
  await readFile(resolve(root, "tests/fixtures/music/pop-arrangement-contracts-v2.minimal.json"), "utf8"),
);
const schemas = Object.fromEntries(
  await Promise.all(
    Object.entries(schemaFiles).map(async ([name, filename]) => [
      name,
      JSON.parse(await readFile(resolve(root, "schemas/music", filename), "utf8")),
    ]),
  ),
);
const validators = createValidators(schemas);
const arrangementExtensionSchema = JSON.parse(
  await readFile(
    resolve(root, "schemas/project/timbre-music-arrangement-extension.v1.schema.json"),
    "utf8",
  ),
);
const systemInteractionReviewedAssetsExtensionSchema = JSON.parse(
  await readFile(
    resolve(root, "schemas/project/system-interaction-reviewed-assets-extension.v1.schema.json"),
    "utf8",
  ),
);
const systemInteractionProductionCellTargetSchema = JSON.parse(
  await readFile(resolve(root, "schemas/sfx/system-interaction-production-cell-target.v1.schema.json"), "utf8"),
);
const systemInteractionEventScoreSchema = JSON.parse(
  await readFile(resolve(root, "schemas/sfx/system-interaction-event-score.v1.schema.json"), "utf8"),
);
const systemInteractionCandidatePreflightSchema = JSON.parse(
  await readFile(resolve(root, "schemas/sfx/system-interaction-candidate-preflight-receipt.v1.schema.json"), "utf8"),
);
const systemInteractionCandidateReviewPackSchema = JSON.parse(
  await readFile(resolve(root, "schemas/sfx/system-interaction-candidate-review-pack.v1.schema.json"), "utf8"),
);
const systemInteractionCandidateHumanReviewSchema = JSON.parse(
  await readFile(resolve(root, "schemas/sfx/system-interaction-candidate-human-review.v1.schema.json"), "utf8"),
);
const systemInteractionReviewedCandidateLineageSchema = JSON.parse(
  await readFile(resolve(root, "schemas/project/system-interaction-reviewed-candidate-lineage.v1.schema.json"), "utf8"),
);
const projectDocumentSchema = JSON.parse(
  await readFile(resolve(root, "schemas/project/project-document.v1.schema.json"), "utf8"),
);
const projectDocumentFixture = JSON.parse(
  await readFile(resolve(root, "tests/fixtures/project-document/valid-minimal.json"), "utf8"),
);
const legacyMusicDesignPlanSchema = JSON.parse(
  await readFile(resolve(root, "schemas/music/music-design-plan.v1.schema.json"), "utf8"),
);
const legacyMusicDesignPlanFixture = JSON.parse(
  await readFile(resolve(root, "tests/fixtures/music/music-design-plan-px084.v1.json"), "utf8"),
);
const legacyMusicDesignPlanValidator = new Ajv2020({ allErrors: true, strict: true }).compile(
  legacyMusicDesignPlanSchema,
);
const arrangementSchemaRegistry = {
  ...schemas,
  arrangement_extension: arrangementExtensionSchema,
  system_interaction_production_cell_target: systemInteractionProductionCellTargetSchema,
  system_interaction_event_score: systemInteractionEventScoreSchema,
  system_interaction_candidate_preflight: systemInteractionCandidatePreflightSchema,
  system_interaction_candidate_review_pack: systemInteractionCandidateReviewPackSchema,
  system_interaction_candidate_human_review: systemInteractionCandidateHumanReviewSchema,
  system_interaction_reviewed_candidate_lineage: systemInteractionReviewedCandidateLineageSchema,
  system_interaction_reviewed_assets_extension: systemInteractionReviewedAssetsExtensionSchema,
  project_document: projectDocumentSchema,
};
const arrangementExtensionValidator = createValidators(arrangementSchemaRegistry).arrangement_extension;
const projectDocumentValidator = createValidators(arrangementSchemaRegistry).project_document;

test("v1 seed identity is frozen to the JavaScript safe-integer boundary", () => {
  for (const seedBase of [Number.MAX_SAFE_INTEGER - 1, Number.MAX_SAFE_INTEGER]) {
    const plan = clone(legacyMusicDesignPlanFixture);
    plan.generation_strategy.seed_base = seedBase;
    assertValid(legacyMusicDesignPlanValidator, plan, `seed_base ${seedBase}`);
  }
  const unsafe = clone(legacyMusicDesignPlanFixture);
  unsafe.generation_strategy.seed_base = Number.MAX_SAFE_INTEGER + 1;
  assertInvalid(legacyMusicDesignPlanValidator, unsafe, "seed_base max + 1");
  const fractional = clone(legacyMusicDesignPlanFixture);
  fractional.generation_strategy.seed_base = 1.5;
  assertInvalid(legacyMusicDesignPlanValidator, fractional, "seed_base fractional");
});

test("Node JCS reference freezes v1 canonical bytes, number boundaries, UTF-16 order and hash", () => {
  assert.equal(
    jcsCanonicalize([0, -0, 0.0, 0.000001, 0.0000001, 999999.999999, 1e20, 1e21, -1e21]),
    "[0,0,0,0.000001,1e-7,999999.999999,100000000000000000000,1e+21,-1e+21]",
  );
  assert.equal(
    jcsCanonicalize({ "\uE000": "private", "😀": "astral", 中: "chinese", é: "precomposed", "e\u0301": "combining", a: "ascii" }),
    "{\"a\":\"ascii\",\"é\":\"combining\",\"é\":\"precomposed\",\"中\":\"chinese\",\"😀\":\"astral\",\"\":\"private\"}",
  );
  assert.equal(
    jcsCanonicalize("quote\" slash/ backslash\\ tab\t newline\n control\u000f 中文😀"),
    "\"quote\\\" slash/ backslash\\\\ tab\\t newline\\n control\\u000f 中文😀\"",
  );

  const plan = clone(legacyMusicDesignPlanFixture);
  plan.title = "中文 e\u0301 😀 quote\" slash/ newline\n";
  plan.sections[0].start_seconds = -0;
  plan.sections[0].intensity = 0.000001;
  plan.generation_strategy.seed_base = Number.MAX_SAFE_INTEGER;
  assertValid(legacyMusicDesignPlanValidator, plan, "schema-valid v1 JCS boundary plan");
  const canonical = jcsCanonicalize(plan);
  assert.ok(canonical.includes('"intensity":0.000001'));
  assert.ok(canonical.includes('"seed_base":9007199254740991'));
  assert.ok(canonical.includes('"start_seconds":0'));
  assert.equal(Buffer.byteLength(canonical, "utf8"), 8032);
  assert.equal(
    createHash("sha256").update(Buffer.from(canonical, "utf8")).digest("hex"),
    "a43a6303c72ede043203f257ff288576a2570dc18a8fae027fe079927d8c7459",
  );

  const reordered = Object.fromEntries(Object.entries(plan).reverse());
  assert.equal(jcsCanonicalize(reordered), canonical, "object source order does not change bytes");
  const changedArray = clone(plan);
  changedArray.acceptance_focus.reverse();
  assert.notEqual(jcsCanonicalize(changedArray), canonical, "array order remains semantic");
});

test("Batch 0 compiles all new schemas and accepts every canonical fixture object", () => {
  for (const [name, validate] of Object.entries(validators)) {
    assertValid(validate, fixture[name], name);
  }
});

test("Batch 1 arrangement extension schema freezes record/outbox shape and planned-only quality", () => {
  const extension = arrangementExtensionFixture();
  assertValid(arrangementExtensionValidator, extension, "valid pending arrangement extension");

  const accepted = clone(extension);
  accepted.records[fixture.music_generation_request.request_id].dispatch = {
    status: "accepted",
    receipt: {
      schema_version: "1.0.0",
      submission_id: "music-candidate-0123456789abcdef",
      submission_fingerprint_sha256: candidateSha256,
      job_reference: "music-job-music-candidate-0123456789abcdef",
    },
  };
  assertValid(arrangementExtensionValidator, accepted, "valid accepted durable receipt");

  const malformedRecords = clone(extension);
  malformedRecords.records = "not-an-object";
  assertInvalid(arrangementExtensionValidator, malformedRecords, "records must be an object");

  const unknownField = clone(extension);
  unknownField.records[fixture.music_generation_request.request_id].unexpected_field = true;
  assertInvalid(arrangementExtensionValidator, unknownField, "record rejects unknown fields");

  const atLimit = clone(extension);
  const atLimitTemplate = atLimit.records[fixture.music_generation_request.request_id];
  for (let index = 1; index <= 1023; index += 1) {
    atLimit.records[`music-request-v2-${index.toString(16).padStart(16, "0")}`] = clone(atLimitTemplate);
  }
  assertValid(arrangementExtensionValidator, atLimit, "records accepts the frozen 1024 limit");

  const tooMany = clone(extension);
  const templateRecord = tooMany.records[fixture.music_generation_request.request_id];
  for (let index = 1; index <= 1024; index += 1) {
    tooMany.records[`music-request-v2-${index.toString(16).padStart(16, "0")}`] = clone(templateRecord);
  }
  assertInvalid(arrangementExtensionValidator, tooMany, "records maxProperties is frozen at 1024");

  const source90 = clone(extension);
  source90.records[fixture.music_generation_request.request_id].current_quality_disposition.status =
    "source_quality_90_candidate";
  assertInvalid(arrangementExtensionValidator, source90, "source90 cannot enter Batch 1 extension");

  const embeddedSource90 = clone(extension);
  embeddedSource90.records[fixture.music_generation_request.request_id].music_design_plan.initial_quality_disposition.status =
    "source_quality_90_candidate";
  assertInvalid(
    arrangementExtensionValidator,
    embeddedSource90,
    "embedded initial disposition cannot smuggle source90 into Batch 1 extension",
  );

  const human = clone(extension);
  human.records[fixture.music_generation_request.request_id].current_quality_disposition.status =
    "human_accepted_for_project";
  assertInvalid(arrangementExtensionValidator, human, "human final state cannot enter Batch 1 extension");

  const receiptMismatch = clone(accepted);
  receiptMismatch.records[fixture.music_generation_request.request_id].dispatch.receipt = null;
  assertInvalid(arrangementExtensionValidator, receiptMismatch, "accepted outbox requires a receipt");

  const malformedFingerprint = clone(extension);
  malformedFingerprint.records[fixture.music_generation_request.request_id].persistent_fingerprint_sha256 =
    "A".repeat(64);
  assertInvalid(arrangementExtensionValidator, malformedFingerprint, "fingerprints require lowercase sha256 shape");

  const malformedControls = clone(extension);
  malformedControls.records[fixture.music_generation_request.request_id].compiled_arrangement.resolved_render_controls.key_signature.unexpected =
    true;
  assertInvalid(arrangementExtensionValidator, malformedControls, "resolved controls use the strict request key schema");

  const malformedSubmissionTarget = clone(extension);
  malformedSubmissionTarget.records[fixture.music_generation_request.request_id].internal_submission.render_target = {
    section_id: "chorus_1",
    role: null,
    unexpected: true,
  };
  assertInvalid(arrangementExtensionValidator, malformedSubmissionTarget, "internal submission uses the strict render target schema");

  const missingExecutionContext = clone(extension);
  delete missingExecutionContext.records[fixture.music_generation_request.request_id].internal_submission
    .orchestration_context;
  assertInvalid(
    arrangementExtensionValidator,
    missingExecutionContext,
    "Batch 2 private submissions fail closed when durable orchestration context is absent",
  );

  const missingExecutionFact = clone(extension);
  delete missingExecutionFact.records[fixture.music_generation_request.request_id].internal_submission
    .duration_frames;
  assertInvalid(
    arrangementExtensionValidator,
    missingExecutionFact,
    "Batch 2 private submissions fail closed when an execution fact is absent",
  );

  const missingResolvedProvider = clone(extension);
  delete missingResolvedProvider.records[fixture.music_generation_request.request_id].internal_submission
    .resolved_prompt_provider_id;
  assertInvalid(
    arrangementExtensionValidator,
    missingResolvedProvider,
    "private Prompt Writer provenance cannot be defaulted during load",
  );

  const unpairedPromptProvider = clone(extension);
  unpairedPromptProvider.records[fixture.music_generation_request.request_id].internal_submission
    .resolved_prompt_provider_id = "writer-a";
  assertInvalid(
    arrangementExtensionValidator,
    unpairedPromptProvider,
    "resolved Prompt Writer provider must be paired with the expert draft hash",
  );

  const unpairedDraftFingerprint = clone(extension);
  unpairedDraftFingerprint.records[fixture.music_generation_request.request_id].internal_submission
    .expert_draft_fingerprint_sha256 = "f".repeat(64);
  assertInvalid(
    arrangementExtensionValidator,
    unpairedDraftFingerprint,
    "expert draft hash requires the resolved Prompt Writer provider",
  );

  const missingVocalLyrics = clone(extension);
  missingVocalLyrics.records[fixture.music_generation_request.request_id].internal_submission.lyrics = null;
  assertInvalid(
    arrangementExtensionValidator,
    missingVocalLyrics,
    "non-instrumental private execution requires lyrics",
  );
});

test("Batch 3 execution admission is a required strict private extension closure", () => {
  const extension = arrangementExtensionFixture();
  assertValid(
    arrangementExtensionValidator,
    extension,
    "valid private execution admission must be accepted by the extension schema",
  );
  assert.equal(
    extension.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
      .route_assessment.dependency_fingerprint_sha256,
    "d9afb7af5523169fba4ef92a61c876adaf1cd6fa8b25630324db87a5f31b024a",
    "fixture route fingerprint must remain the pure request-plus-snapshot projection",
  );
  assert.equal(
    extension.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
      .reference_snapshot.project_mapping_fingerprint_sha256,
    "5276b5ff17fa79da33d9374a5407ce9c7a13bb6fb70472f4d8da7bd9789e84ae",
    "none reference fixture snapshot must remain the canonical ProjectDocument identity",
  );
  assert.deepEqual(
    Object.keys(extension.records[fixture.music_generation_request.request_id].internal_submission).sort(),
    [
      "schema_version",
      "submission_id",
      "request_id",
      "candidate_id",
      "seed",
      "prompt",
      "lyrics",
      "instrumental",
      "duration_frames",
      "product_mode",
      "style_profile_id",
      "quality_policy",
      "render_scope",
      "render_target",
      "density_profile_id",
      "vocal_performance",
      "advanced_controls",
      "resolved_render_controls",
      "section_arrangement_plan",
      "arrangement_plan_sha256",
      "expert_draft_fingerprint_sha256",
      "resolved_prompt_provider_id",
      "orchestration_context",
      "execution_admission",
    ].sort(),
    "canonical fixture key set must mirror the real Rust private submission record",
  );

  const document = clone(projectDocumentFixture);
  document.extensions["timbre.music-arrangement"] = clone(extension);
  assertValid(projectDocumentValidator, document, "ProjectDocument must retain the same private admission shape");

  const missingAdmission = clone(extension);
  delete missingAdmission.records[fixture.music_generation_request.request_id].internal_submission.execution_admission;
  assertInvalid(arrangementExtensionValidator, missingAdmission, "legacy record without execution_admission");

  const unknownAdmissionField = clone(extension);
  unknownAdmissionField.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
    .caller_authority = true;
  assertInvalid(arrangementExtensionValidator, unknownAdmissionField, "admission rejects unknown authority field");

  const unknownSnapshotField = clone(extension);
  unknownSnapshotField.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
    .route_assessment.dependency_snapshot.relative_path = "never-persisted.wav";
  assertInvalid(arrangementExtensionValidator, unknownSnapshotField, "snapshot rejects paths and unknown fields");

  const oldFiveAxis = clone(extension);
  const oldAxes = oldFiveAxis.records[fixture.music_generation_request.request_id].internal_submission
    .execution_admission.route_assessment.dependency_snapshot.component_evidence;
  oldAxes.splice(oldAxes.findIndex((entry) => entry.component === "ace_turbo"), 1);
  assertInvalid(arrangementExtensionValidator, oldFiveAxis, "old five-axis snapshot is rejected");

  const duplicateAxis = clone(extension);
  duplicateAxis.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
    .route_assessment.dependency_snapshot.component_evidence[1].component = "ace_single_mix_runtime";
  assertInvalid(arrangementExtensionValidator, duplicateAxis, "duplicate component axis is rejected");

  const invalidHash = clone(extension);
  invalidHash.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
    .route_assessment.dependency_fingerprint_sha256 = "not-a-sha256";
  assertInvalid(arrangementExtensionValidator, invalidHash, "route fingerprint must be a bounded SHA-256");

  const invalidVersion = clone(extension);
  invalidVersion.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
    .route_assessment.dependency_snapshot.schema_version = "2.0.0";
  assertInvalid(arrangementExtensionValidator, invalidVersion, "dependency snapshot version is frozen");

  const invalidNoneSnapshot = clone(extension);
  invalidNoneSnapshot.records[fixture.music_generation_request.request_id].internal_submission.execution_admission
    .reference_snapshot.asset_id = "650e8400-e29b-41d4-a716-446655440000";
  assertInvalid(arrangementExtensionValidator, invalidNoneSnapshot, "none reference snapshot is canonical and asset-free");

  const nonNoneSnapshot = clone(extension);
  const reference = nonNoneSnapshot.records[fixture.music_generation_request.request_id].internal_submission
    .execution_admission.reference_snapshot;
  reference.scope = "timbre_only";
  reference.asset_id = "650e8400-e29b-41d4-a716-446655440000";
  reference.rights_record_id = "750e8400-e29b-41d4-a716-446655440000";
  reference.media_sha256 = "d".repeat(64);
  reference.review_fingerprint_sha256 = "e".repeat(64);
  assertValid(arrangementExtensionValidator, nonNoneSnapshot, "non-none snapshot requires a complete path-free closure");
  reference.media_sha256 = null;
  assertInvalid(arrangementExtensionValidator, nonNoneSnapshot, "non-none snapshot cannot omit its media hash");
});

test("ProjectDocument resolves the exact strict arrangement extension schema", () => {
  const document = clone(projectDocumentFixture);
  document.extensions["timbre.music-arrangement"] = arrangementExtensionFixture();
  assertValid(projectDocumentValidator, document, "ProjectDocument with strict arrangement extension");

  const malformed = clone(document);
  malformed.extensions["timbre.music-arrangement"].records = "not-an-object";
  assertInvalid(projectDocumentValidator, malformed, "ProjectDocument shares extension records object rule");

  const source90 = clone(document);
  source90.extensions["timbre.music-arrangement"].records[
    fixture.music_generation_request.request_id
  ].current_quality_disposition.status = "source_quality_90_candidate";
  assertInvalid(projectDocumentValidator, source90, "ProjectDocument shares planned-only quality rule");

  const embeddedSource90 = clone(document);
  embeddedSource90.extensions["timbre.music-arrangement"].records[
    fixture.music_generation_request.request_id
  ].music_design_plan.initial_quality_disposition.status = "source_quality_90_candidate";
  assertInvalid(
    projectDocumentValidator,
    embeddedSource90,
    "ProjectDocument shares embedded planned-only quality rule",
  );

  const tooMany = clone(document);
  const records = tooMany.extensions["timbre.music-arrangement"].records;
  const templateRecord = records[fixture.music_generation_request.request_id];
  for (let index = 1; index <= 1024; index += 1) {
    records[`music-request-v2-${index.toString(16).padStart(16, "0")}`] = clone(templateRecord);
  }
  assertInvalid(projectDocumentValidator, tooMany, "ProjectDocument shares records maxProperties rule");
});

test("Batch 0 schemas fail closed for unknown fields, missing fields, illegal enums, overlong text, and unsafe frames", () => {
  for (const [name, validate] of Object.entries(validators)) {
    const unknown = clone(fixture[name]);
    unknown.unexpected_field = true;
    assertInvalid(validate, unknown, name + " unknown field");

    const missing = clone(fixture[name]);
    delete missing.schema_version;
    assertInvalid(validate, missing, name + " missing schema_version");
  }

  const illegalStyle = clone(fixture.arrangement_intent);
  illegalStyle.style_profile_id = "unreviewed-style-v1";
  assertInvalid(validators.arrangement_intent, illegalStyle, "unknown style profile");

  const nestedUnknown = clone(fixture.section_arrangement_plan);
  nestedUnknown.sections[0].roles.rhythm.unexpected_field = true;
  assertInvalid(validators.section_arrangement_plan, nestedUnknown, "unknown nested role field");

  const overlongDescription = clone(fixture.music_generation_request);
  overlongDescription.description = "x".repeat(2001);
  assertInvalid(validators.music_generation_request, overlongDescription, "overlong request description");

  const unsafeFrame = clone(fixture.section_arrangement_plan);
  unsafeFrame.sections[0].end_frame = 9007199254740992;
  assertInvalid(validators.section_arrangement_plan, unsafeFrame, "unsafe end frame");

  const schemaExpressibleEndBoundary = clone(fixture.section_arrangement_plan);
  schemaExpressibleEndBoundary.sections[0].end_frame = 0;
  assertInvalid(validators.section_arrangement_plan, schemaExpressibleEndBoundary, "end frame below the expressible positive boundary");
});

test("Batch 0 freezes executable render targets in both requests and normalized intents", () => {
  const contracts = [
    {
      name: "request",
      validate: validators.music_generation_request,
      make: (renderScope, renderTarget) => requestWith({ renderScope, renderTarget }),
    },
    {
      name: "intent",
      validate: validators.arrangement_intent,
      make: (renderScope, renderTarget) => intentWith({ renderScope, renderTarget }),
    },
  ];

  for (const { name, validate, make } of contracts) {
    assertValid(validate, make("full_song", null), name + " full-song null target");
    assertValid(
      validate,
      make("section", { section_id: "chorus_1", role: null }),
      name + " section target",
    );
    assertValid(
      validate,
      make("layer", { section_id: "chorus_1", role: "harmony" }),
      name + " layer target",
    );

    const missingTarget = make("section", { section_id: "chorus_1", role: null });
    delete missingTarget.render_target;
    assertInvalid(validate, missingTarget, name + " missing render target");

    assertInvalid(
      validate,
      make("layer", { section_id: "chorus_1", role: "unfrozen_role" }),
      name + " target with an unknown role",
    );
    assertInvalid(
      validate,
      make("full_song", { section_id: "chorus_1", role: null }),
      name + " full-song target must be null",
    );
    assertInvalid(
      validate,
      make("section", { section_id: "chorus_1", role: "bass" }),
      name + " section target must not name a role",
    );

    const layerMissingRole = make("layer", { section_id: "chorus_1", role: "bass" });
    delete layerMissingRole.render_target.role;
    assertInvalid(validate, layerMissingRole, name + " layer target missing role");

    assertInvalid(
      validate,
      make("layer", { section_id: "../chorus_1", role: "bass" }),
      name + " path-like section target",
    );
    assertInvalid(
      validate,
      make("layer", { section_id: "chorus_1", role: "bass", unexpected: true }),
      name + " target unknown field",
    );
  }
});

test("Batch 0 freezes explicit vocal performance independently from density and text", () => {
  const contracts = [
    {
      name: "request",
      validate: validators.music_generation_request,
      make: (vocalPerformance) => requestWith({ vocalPerformance }),
    },
    {
      name: "intent",
      validate: validators.arrangement_intent,
      make: (vocalPerformance) => intentWith({ vocalPerformance }),
    },
  ];

  for (const { name, validate, make } of contracts) {
    const missing = make(vocalPerformance("lead_vocal", "restrained", "high"));
    delete missing.vocal_performance;
    assertInvalid(validate, missing, name + " missing vocal performance");

    const unknown = make(vocalPerformance("lead_vocal", "restrained", "high"));
    unknown.vocal_performance.unexpected = true;
    assertInvalid(validate, unknown, name + " unknown vocal field");

    assertValid(
      validate,
      make(vocalPerformance("instrumental", null, "none")),
      name + " instrumental vocal shape",
    );
    assertInvalid(
      validate,
      make(vocalPerformance("instrumental", "clear", "none")),
      name + " instrumental with vocal delivery",
    );
    assertInvalid(
      validate,
      make(vocalPerformance("lead_vocal", null, "high")),
      name + " vocal with null delivery",
    );
    assertInvalid(
      validate,
      make(vocalPerformance("lead_duet", "powerful", "none")),
      name + " vocal with none foreground priority",
    );

    for (const delivery of [
      "restrained",
      "intimate",
      "breathy",
      "clear",
      "powerful",
      "belting",
    ]) {
      const balanced = make(vocalPerformance("lead_vocal", delivery, "high"));
      assert.equal(balanced.density_profile_id, "balanced-v1");
      assertValid(validate, balanced, name + " balanced density with " + delivery);
    }
  }

  const instrumentalRequestWithLyrics = requestWith({
    vocalPerformance: vocalPerformance("instrumental", null, "none"),
  });
  instrumentalRequestWithLyrics.lyrics = "Creative text retained without authorizing sung output.";
  assertValid(
    validators.music_generation_request,
    instrumentalRequestWithLyrics,
    "instrumental request may retain lyrics as independent creative text",
  );

  const minimalReason = "The expert explicitly chose a sparse contrast around a powerful vocal.";
  assertValid(
    validators.music_generation_request,
    requestWith({
      densityProfileId: "intentional-minimal-v1",
      minimalReason,
      vocalPerformance: vocalPerformance("lead_vocal", "belting", "high"),
    }),
    "expert belting request with intentional minimal density",
  );
  assertValid(
    validators.arrangement_intent,
    intentWith({
      densityProfileId: "intentional-minimal-v1",
      minimalReason,
      vocalPerformance: vocalPerformance("lead_vocal", "powerful", "high"),
    }),
    "expert powerful intent with intentional minimal density",
  );
});

test("Batch 0 locks simple and advanced modes to guarded balanced full-song requests", () => {
  for (const productMode of ["simple", "advanced"]) {
    const candidateOnly = requestWith({
      productMode,
      qualityPolicy: "candidate_only",
      renderScope: "full_song",
    });
    assertInvalid(validators.music_generation_request, candidateOnly, productMode + " candidate-only");

    for (const renderScope of ["section", "layer"]) {
      const request = requestWith({
        productMode,
        qualityPolicy: "arrangement_guarded",
        renderScope,
      });
      assertInvalid(validators.music_generation_request, request, productMode + " " + renderScope);
    }

    const minimal = requestWith({
      productMode,
      qualityPolicy: "arrangement_guarded",
      renderScope: "full_song",
      densityProfileId: "intentional-minimal-v1",
      minimalReason: "A human deliberately chose minimal density.",
    });
    assertInvalid(validators.music_generation_request, minimal, productMode + " intentional minimal");

    const intent = intentWith({
      productMode,
      qualityPolicy: "candidate_only",
      renderScope: "full_song",
    });
    assertInvalid(validators.arrangement_intent, intent, productMode + " intent candidate-only");
  }
});

test("Batch 0 bounds advanced controls without weakening guarded full-song policy", () => {
  const validAdvanced = requestWith({
    productMode: "advanced",
    qualityPolicy: "arrangement_guarded",
    renderScope: "full_song",
    advancedControls: advancedControls(),
  });
  assertValid(validators.music_generation_request, validAdvanced, "valid advanced controls");

  for (const productMode of ["simple", "expert"]) {
    assertInvalid(
      validators.music_generation_request,
      requestWith({ productMode, advancedControls: advancedControls() }),
      productMode + " rejects non-null advanced controls",
    );
  }

  assertInvalid(
    validators.music_generation_request,
    requestWith({
      productMode: "advanced",
      qualityPolicy: "arrangement_guarded",
      advancedControls: null,
    }),
    "advanced rejects null controls",
  );
  const missingAdvanced = requestWith({
    productMode: "advanced",
    qualityPolicy: "arrangement_guarded",
  });
  delete missingAdvanced.advanced_controls;
  assertInvalid(validators.music_generation_request, missingAdvanced, "advanced missing controls");

  for (const [field, validValues, invalidValues] of [
    ["steps", [1, 200], [0, 201, 1.5]],
    ["guidance_milli", [0, 30000], [-1, 30001, 0.5]],
    ["bpm", [null, 30, 300], [29, 301, 112.5]],
  ]) {
    for (const value of validValues) {
      const request = clone(validAdvanced);
      request.advanced_controls[field] = value;
      assertValid(
        validators.music_generation_request,
        request,
        "advanced " + field + " valid boundary " + value,
      );
    }
    for (const value of invalidValues) {
      const request = clone(validAdvanced);
      request.advanced_controls[field] = value;
      assertInvalid(
        validators.music_generation_request,
        request,
        "advanced " + field + " invalid boundary " + value,
      );
    }
  }

  for (const numerator of [1, 16]) {
    const request = clone(validAdvanced);
    request.advanced_controls.time_signature.numerator = numerator;
    assertValid(
      validators.music_generation_request,
      request,
      "advanced time numerator boundary " + numerator,
    );
  }
  for (const numerator of [0, 17, 4.5]) {
    const request = clone(validAdvanced);
    request.advanced_controls.time_signature.numerator = numerator;
    assertInvalid(
      validators.music_generation_request,
      request,
      "advanced invalid time numerator " + numerator,
    );
  }
  for (const denominator of [2, 4, 8, 16]) {
    const request = clone(validAdvanced);
    request.advanced_controls.time_signature.denominator = denominator;
    assertValid(
      validators.music_generation_request,
      request,
      "advanced time denominator " + denominator,
    );
  }
  for (const denominator of [1, 3, 32, 4.5]) {
    const request = clone(validAdvanced);
    request.advanced_controls.time_signature.denominator = denominator;
    assertInvalid(
      validators.music_generation_request,
      request,
      "advanced invalid time denominator " + denominator,
    );
  }

  const allowedTonics = [
    "C",
    "C#",
    "Db",
    "D",
    "D#",
    "Eb",
    "E",
    "F",
    "F#",
    "Gb",
    "G",
    "G#",
    "Ab",
    "A",
    "A#",
    "Bb",
    "B",
  ];
  for (const tonic of allowedTonics) {
    const request = clone(validAdvanced);
    request.advanced_controls.key_signature.tonic = tonic;
    assertValid(validators.music_generation_request, request, "advanced key tonic " + tonic);
  }
  for (const mode of ["major", "minor"]) {
    const request = clone(validAdvanced);
    request.advanced_controls.key_signature.mode = mode;
    assertValid(validators.music_generation_request, request, "advanced key mode " + mode);
  }

  const nullKey = clone(validAdvanced);
  nullKey.advanced_controls.key_signature = null;
  assertValid(validators.music_generation_request, nullKey, "advanced compiler-default key");

  for (const mutate of [
    (request) => {
      request.advanced_controls.key_signature.tonic = "H";
    },
    (request) => {
      request.advanced_controls.key_signature.mode = "modal";
    },
    (request) => {
      request.advanced_controls.key_signature.unexpected = true;
    },
    (request) => {
      request.advanced_controls.time_signature.unexpected = true;
    },
    (request) => {
      request.advanced_controls.time_signature = null;
    },
    (request) => {
      request.advanced_controls.lm_thinking = "true";
    },
  ]) {
    const request = clone(validAdvanced);
    mutate(request);
    assertInvalid(validators.music_generation_request, request, "invalid nested advanced control");
  }

  for (const field of [
    "steps",
    "guidance_milli",
    "bpm",
    "key_signature",
    "time_signature",
    "lm_thinking",
  ]) {
    const request = clone(validAdvanced);
    delete request.advanced_controls[field];
    assertInvalid(validators.music_generation_request, request, "missing advanced field " + field);
  }

  for (const forbiddenField of [
    "seed",
    "attempt_id",
    "candidate_sha256",
    "structure",
    "instrumentLayer",
    "model",
    "model_path",
    "path",
    "worker",
    "url",
    "command",
    "sfz",
    "instrument_id",
  ]) {
    const request = clone(validAdvanced);
    request.advanced_controls[forbiddenField] = "forbidden";
    assertInvalid(
      validators.music_generation_request,
      request,
      "advanced controls reject " + forbiddenField,
    );
  }

  for (const protectedChange of [
    { qualityPolicy: "candidate_only" },
    {
      densityProfileId: "intentional-minimal-v1",
      minimalReason: "Advanced mode must not gain the expert minimal-density permission.",
    },
    { renderScope: "section" },
    { renderScope: "layer" },
  ]) {
    assertInvalid(
      validators.music_generation_request,
      requestWith({
        productMode: "advanced",
        qualityPolicy: "arrangement_guarded",
        advancedControls: advancedControls(),
        ...protectedChange,
      }),
      "advanced protected mode boundary " + JSON.stringify(protectedChange),
    );
  }

  const vocalWithoutLm = clone(validAdvanced);
  vocalWithoutLm.advanced_controls.lm_thinking = false;
  assertInvalid(
    validators.music_generation_request,
    vocalWithoutLm,
    "advanced vocal request requires LM thinking",
  );

  const instrumentalWithoutLm = requestWith({
    productMode: "advanced",
    qualityPolicy: "arrangement_guarded",
    vocalPerformance: vocalPerformance("instrumental", null, "none"),
    advancedControls: advancedControls({ lm_thinking: false }),
  });
  assertValid(
    validators.music_generation_request,
    instrumentalWithoutLm,
    "advanced instrumental request may disable LM thinking",
  );
});

test("Batch 0 aligns musical-form syntax while Batch 1 owns deterministic projection", () => {
  for (const bpm of [30, 300]) {
    const plan = clone(fixture.music_design_plan);
    plan.musical_form.bpm_start = bpm;
    plan.musical_form.bpm_end = bpm;
    assertValid(validators.music_design_plan, plan, "design plan accepts integer BPM boundary " + bpm);
  }
  for (const bpm of [29, 301, 120.5]) {
    const plan = clone(fixture.music_design_plan);
    plan.musical_form.bpm_start = bpm;
    assertInvalid(validators.music_design_plan, plan, "design plan rejects non-frozen BPM " + bpm);
  }
  for (const timeSignature of ["1/2", "4/16", "16/16"]) {
    const plan = clone(fixture.music_design_plan);
    plan.musical_form.time_signature = timeSignature;
    assertValid(
      validators.music_design_plan,
      plan,
      "design plan accepts time signature " + timeSignature,
    );
  }
  for (const timeSignature of ["4/1", "4/3", "4/32", "0/4", "17/4"]) {
    const plan = clone(fixture.music_design_plan);
    plan.musical_form.time_signature = timeSignature;
    assertInvalid(
      validators.music_design_plan,
      plan,
      "design plan rejects time signature " + timeSignature,
    );
  }

  const aligned = advancedAggregate();
  assertValid(
    validators.music_design_plan,
    aligned,
    "advanced aggregate with aligned vocal, BPM, key, and 7/16 form",
  );
  assert.deepEqual(
    musicalFormProjectionMismatches(aligned),
    [],
    "advanced aggregate explicitly satisfies the deterministic projection",
  );

  const mismatchCases = [
    {
      code: "vocal_performance",
      mutate: (plan) => {
        plan.arrangement_intent.vocal_performance.delivery = "restrained";
      },
    },
    {
      code: "instrumental",
      mutate: (plan) => {
        const instrumental = vocalPerformance("instrumental", null, "none");
        plan.generation_request.vocal_performance = clone(instrumental);
        plan.arrangement_intent.vocal_performance = clone(instrumental);
        plan.musical_form.instrumental = false;
      },
    },
    {
      code: "bpm",
      mutate: (plan) => {
        plan.musical_form.bpm_end = 199;
      },
    },
    {
      code: "key_signature",
      mutate: (plan) => {
        plan.musical_form.key_center = "D major";
      },
    },
    {
      code: "time_signature",
      mutate: (plan) => {
        plan.musical_form.time_signature = "4/16";
      },
    },
  ];

  for (const { code, mutate } of mismatchCases) {
    const mismatch = clone(aligned);
    mutate(mismatch);
    assertValid(
      validators.music_design_plan,
      mismatch,
      "Ajv structurally accepts cross-field mismatch reserved for Batch 1: " + code,
    );
    assert.ok(
      musicalFormProjectionMismatches(mismatch).includes(code),
      "Batch 1 semantic validator must reject projection mismatch: " + code,
    );
  }
});

test("Batch 0 gives expert the only candidate-preview and intentional-minimal permissions", () => {
  for (const renderScope of ["full_song", "section", "layer"]) {
    assertValid(
      validators.music_generation_request,
      requestWith({ productMode: "expert", qualityPolicy: "candidate_only", renderScope }),
      "expert candidate-only " + renderScope,
    );
  }
  assertValid(
    validators.music_generation_request,
    requestWith({ productMode: "expert", qualityPolicy: "arrangement_guarded", renderScope: "full_song" }),
    "expert guarded full-song",
  );
  assertValid(
    validators.music_generation_request,
    requestWith({
      productMode: "expert",
      qualityPolicy: "candidate_only",
      renderScope: "section",
      densityProfileId: "intentional-minimal-v1",
      minimalReason: "The user explicitly wants a minimal, evolving section preview.",
    }),
    "expert intentional minimal",
  );
  assertValid(
    validators.arrangement_intent,
    intentWith({
      productMode: "expert",
      qualityPolicy: "candidate_only",
      renderScope: "layer",
      densityProfileId: "intentional-minimal-v1",
      minimalReason: "The user explicitly asks for a minimal, evolving layer preview.",
    }),
    "expert intentional-minimal arrangement intent",
  );
  for (const renderScope of ["section", "layer"]) {
    assertInvalid(
      validators.music_generation_request,
      requestWith({ productMode: "expert", qualityPolicy: "arrangement_guarded", renderScope }),
      "expert guarded " + renderScope,
    );
  }
});

test("Batch 0 binds every non-none reference scope to a ProjectDocument asset UUID", () => {
  const contracts = [
    {
      name: "request",
      validate: validators.music_generation_request,
      make: () => requestWith(),
    },
    {
      name: "intent",
      validate: validators.arrangement_intent,
      make: () => intentWith(),
    },
  ];
  const assetId = "22222222-2222-4222-8222-222222222222";

  for (const { name, validate, make } of contracts) {
    const noneWithAsset = make();
    noneWithAsset.reference_use.asset_id = assetId;
    assertInvalid(validate, noneWithAsset, name + " none scope with an asset");

    const scopedWithoutAsset = make();
    scopedWithoutAsset.reference_use.scope = "groove";
    scopedWithoutAsset.reference_use.asset_id = null;
    assertInvalid(validate, scopedWithoutAsset, name + " non-none scope without an asset");

    const scopedWithAsset = make();
    scopedWithAsset.reference_use.scope = "groove";
    scopedWithAsset.reference_use.asset_id = assetId;
    assertValid(validate, scopedWithAsset, name + " non-none scope with an asset UUID");
  }
});

test("Batch 0 accepts the seven frozen style profiles and rejects unknown styles", () => {
  const profiles = [
    "rock-balanced-v1",
    "rnb-balanced-v1",
    "folk-balanced-v1",
    "rap-balanced-v1",
    "edm-balanced-v1",
    "mainstream-pop-balanced-v1",
    "pop-ballad-balanced-v1",
  ];
  for (const styleProfileId of profiles) {
    assertValid(
      validators.music_generation_request,
      requestWith({ styleProfileId }),
      "style profile " + styleProfileId,
    );
  }
  assertInvalid(
    validators.music_generation_request,
    requestWith({ styleProfileId: "unknown-balanced-v1" }),
    "unknown style profile",
  );
});

test("Batch 0 requires every explicit local role and its role contract", () => {
  for (const role of roleNames) {
    const plan = clone(fixture.section_arrangement_plan);
    delete plan.sections[0].roles[role];
    assertInvalid(validators.section_arrangement_plan, plan, "missing role " + role);
  }

  const missingRoleField = clone(fixture.section_arrangement_plan);
  delete missingRoleField.sections[0].roles.rhythm.entry_method;
  assertInvalid(validators.section_arrangement_plan, missingRoleField, "missing role entry method");
});

test("Batch 0 keeps planned hashes empty and requires real candidate hashes after rendering starts", () => {
  const planned = dispositionForStatus("planned");
  assertValid(validators.music_quality_disposition, planned, "planned with null candidate hash");

  const plannedWithHash = clone(planned);
  plannedWithHash.candidate_sha256 = candidateSha256;
  assertInvalid(validators.music_quality_disposition, plannedWithHash, "planned with a candidate hash");

  for (const status of [
    "rendered_pending_proxy",
    "proxy_rejected_needs_remediation",
    "proxy_inconclusive_pending_human_review",
    "proxy_passed_pending_human_review",
    "human_accepted_for_project",
  ]) {
    const disposition = dispositionForStatus(status);
    assertValid(validators.music_quality_disposition, disposition, status + " with a candidate hash");
    disposition.candidate_sha256 = null;
    assertInvalid(validators.music_quality_disposition, disposition, status + " without a candidate hash");
  }
});

test("Batch 0 keeps pending review fields hygienic and requires a human for user skips", () => {
  for (const status of [
    "planned",
    "rendered_pending_proxy",
    "proxy_rejected_needs_remediation",
    "proxy_inconclusive_pending_human_review",
    "proxy_passed_pending_human_review",
  ]) {
    const pending = dispositionForStatus(status);
    pending.reviewer = humanReviewer();
    pending.listened_complete = true;
    assertInvalid(
      validators.music_quality_disposition,
      pending,
      status + " must not carry a human-complete review",
    );
  }

  const skipped = dispositionForStatus("user_skipped_candidate");
  assertValid(validators.music_quality_disposition, skipped, "user skip with a human and incomplete listening");

  const skippedAfterListening = clone(skipped);
  skippedAfterListening.listened_complete = true;
  assertValid(
    validators.music_quality_disposition,
    skippedAfterListening,
    "user skip with a human and complete listening",
  );

  const skippedWithoutHuman = clone(skipped);
  skippedWithoutHuman.reviewer = null;
  assertInvalid(
    validators.music_quality_disposition,
    skippedWithoutHuman,
    "user skip requires an explicit human reviewer",
  );
});

test("Batch 0 allows human project acceptance only after complete human listening", () => {
  const accepted = dispositionForStatus("human_accepted_for_project");
  assertValid(validators.music_quality_disposition, accepted, "human accepted project");

  const missingReviewer = clone(accepted);
  missingReviewer.reviewer = null;
  assertInvalid(validators.music_quality_disposition, missingReviewer, "missing human reviewer");

  const incompleteListening = clone(accepted);
  incompleteListening.listened_complete = false;
  assertInvalid(validators.music_quality_disposition, incompleteListening, "incomplete listening");

  const machineReviewer = clone(accepted);
  machineReviewer.reviewer.kind = "machine";
  assertInvalid(validators.music_quality_disposition, machineReviewer, "machine reviewer");
});

test("Batch 0 validates only structural source-quality-90 review lookup keys", () => {
  const warningAccepted = dispositionForStatus("human_accepted_with_proxy_warning");
  assertValid(
    validators.music_quality_disposition,
    warningAccepted,
    "human accepted with proxy warning",
  );

  const missingWarning = clone(warningAccepted);
  missingWarning.proxy.warning_codes = [];
  assertInvalid(
    validators.music_quality_disposition,
    missingWarning,
    "warning acceptance without warning",
  );

  const source90 = dispositionForStatus("source_quality_90_candidate");
  assertValid(
    validators.music_quality_disposition,
    source90,
    "source-quality-90 structural review reference",
  );

  for (const recordHashes of [
    [],
    [reviewRecordSha256s[0]],
    [reviewRecordSha256s[0], reviewRecordSha256s[1], candidateSha256],
  ]) {
    const wrongCount = clone(source90);
    wrongCount.source_quality_review.review_record_sha256s = recordHashes;
    assertInvalid(
      validators.music_quality_disposition,
      wrongCount,
      "source-quality-90 review record hash count " + recordHashes.length,
    );
  }

  const duplicateRecords = clone(source90);
  duplicateRecords.source_quality_review.review_record_sha256s = [
    reviewRecordSha256s[0],
    reviewRecordSha256s[0],
  ];
  assertInvalid(
    validators.music_quality_disposition,
    duplicateRecords,
    "source-quality-90 duplicate review record hashes",
  );

  const missingBlindLabel = clone(source90);
  delete missingBlindLabel.source_quality_review.candidate_blind_label;
  assertInvalid(
    validators.music_quality_disposition,
    missingBlindLabel,
    "source-quality-90 missing blind label",
  );

  const wrongRecordSchemaId = clone(source90);
  wrongRecordSchemaId.source_quality_review.review_record_schema_id =
    "https://schemas.local.timbre.dev/music/other-review-record/v1.json";
  assertInvalid(
    validators.music_quality_disposition,
    wrongRecordSchemaId,
    "source-quality-90 wrong review record schema id",
  );

  const wrongRecordSchemaVersion = clone(source90);
  wrongRecordSchemaVersion.source_quality_review.review_record_schema_version = "2.0.0";
  assertInvalid(
    validators.music_quality_disposition,
    wrongRecordSchemaVersion,
    "source-quality-90 wrong review record schema version",
  );

  const selfDeclaredReviewFacts = clone(source90);
  selfDeclaredReviewFacts.source_quality_review.independent_human_reviewer_count = 2;
  assertInvalid(
    validators.music_quality_disposition,
    selfDeclaredReviewFacts,
    "source-quality-90 rejects caller-declared review facts",
  );

  const ordinaryAcceptance = dispositionForStatus("human_accepted_for_project");
  ordinaryAcceptance.source_quality_review = sourceQualityReview();
  assertInvalid(
    validators.music_quality_disposition,
    ordinaryAcceptance,
    "ordinary status carrying a source-quality-90 reference",
  );
});

test("Batch 0 fixture is a contiguous balanced full-song plan with a final-chorus lift", () => {
  const sections = fixture.section_arrangement_plan.sections;
  const request = fixture.music_generation_request;
  const form = fixture.music_design_plan.musical_form;

  assert.equal(request.render_scope, "full_song");
  assert.equal(request.render_target, null);
  assert.equal(fixture.arrangement_intent.render_scope, "full_song");
  assert.equal(fixture.arrangement_intent.render_target, null);
  assert.deepEqual(
    request.vocal_performance,
    fixture.arrangement_intent.vocal_performance,
    "request and normalized intent carry identical explicit vocal performance",
  );
  assert.deepEqual(
    fixture.music_design_plan.arrangement_intent.vocal_performance,
    fixture.arrangement_intent.vocal_performance,
    "aggregate intent preserves explicit vocal performance",
  );
  assert.equal(request.advanced_controls, null, "expert fixture has null advanced controls");
  assert.deepEqual(
    fixture.music_design_plan.generation_request,
    request,
    "aggregate generation request exactly matches the canonical request",
  );
  assert.equal(sections[0].start_frame, 0, "first section starts at frame zero");
  for (let index = 1; index < sections.length; index += 1) {
    assert.equal(
      sections[index].start_frame,
      sections[index - 1].end_frame,
      "sections are contiguous at index " + index,
    );
  }
  assert.equal(
    sections.at(-1).end_frame,
    request.duration_frames,
    "last section ends at request duration",
  );
  assert.equal(
    sections.at(-1).end_frame,
    form.target_duration_frames,
    "last section ends at form duration",
  );

  const verse = sections.find((section) => section.section_function === "verse");
  const chorus = sections.find((section) => section.section_function === "chorus");
  const finalChorus = sections.find((section) => section.section_function === "final_chorus");
  assert.ok(verse, "balanced full-song fixture has a verse");
  assert.ok(chorus, "balanced full-song fixture has a chorus");
  assert.ok(finalChorus, "balanced full-song fixture has a final chorus");
  assert.equal(verse.roles.motif_countermelody.presence, "thin", "verse declares a thinning strategy");

  const nonLoudnessRoleChanges = roleNames.filter((role) =>
    [
      "presence",
      "activity",
      "register",
      "foreground_role",
      "entry_method",
      "exit_method",
    ].some((field) => chorus.roles[role][field] !== finalChorus.roles[role][field]),
  );
  assert.ok(
    nonLoudnessRoleChanges.length >= 2,
    "final chorus has at least two non-loudness role changes from the first chorus",
  );
  for (const role of roleNames) {
    assert.notEqual(finalChorus.roles[role].exit_method, "none", "final chorus " + role + " exits");
  }

  assert.deepEqual(
    fixture.music_design_plan.section_arrangement_plan.sections.map((section) => [
      section.section_id,
      section.start_frame,
      section.end_frame,
    ]),
    sections.map((section) => [section.section_id, section.start_frame, section.end_frame]),
    "aggregate section plan uses the same contiguous full-song spans",
  );
});

test("Batch 0 freezes cross-object lineage and keeps local seed and attempt controls off requests", () => {
  assert.equal(
    fixture.music_generation_request.parent_candidate_sha256,
    fixture.music_quality_disposition.candidate_lineage.parent_candidate_sha256,
    "top-level request parent equals lineage parent",
  );
  assert.equal(
    fixture.music_design_plan.generation_request.parent_candidate_sha256,
    fixture.music_design_plan.initial_quality_disposition.candidate_lineage.parent_candidate_sha256,
    "aggregate request parent equals initial disposition lineage parent",
  );
  assert.equal(
    fixture.music_quality_disposition.candidate_lineage.supersedes_candidate_sha256,
    null,
    "initial candidate does not supersede an earlier candidate",
  );
  assert.equal(
    fixture.music_quality_disposition.candidate_lineage.prior_candidates_retained,
    true,
    "candidate lineage retains earlier candidates",
  );

  for (const forbiddenKey of ["seed", "attempt_id"]) {
    const request = requestWith();
    request[forbiddenKey] = "local-only-control";
    assertInvalid(
      validators.music_generation_request,
      request,
      "external request rejects local " + forbiddenKey,
    );
  }
});

test("Batch 0 v2 request rejects legacy music shapes and unsafe execution controls", () => {
  for (const forbiddenKey of [
    "output_path",
    "command",
    "worker",
    "sfz",
    "instrument_id",
    "url",
    "model_path",
  ]) {
    const request = requestWith();
    request[forbiddenKey] = "unsafe-value";
    assertInvalid(
      validators.music_generation_request,
      request,
      "forbidden request field " + forbiddenKey,
    );
  }

  assertInvalid(
    validators.music_generation_request,
    {
      requestId: "legacy-request",
      prompt: "old request shape",
      durationSeconds: 60,
      qualityPolicy: "candidate_only",
    },
    "legacy music request shape",
  );
});

function arrangementExtensionFixture() {
  const resolvedControls = {
    schema_version: "1.0.0",
    steps: 64,
    guidance_milli: 8000,
    bpm: 112,
    key_signature: { tonic: "C", mode: "major" },
    time_signature: { numerator: 4, denominator: 4 },
    lm_thinking: true,
    instrumental: false,
  };
  const submission = {
    schema_version: "1.0.0",
    submission_id: "music-candidate-0123456789abcdef",
    request_id: fixture.music_generation_request.request_id,
    candidate_id: "music-candidate-0123456789abcdef",
    seed: 42,
    // Batch 2 deliberately extends only the private durable execution projection.  The
    // externally frozen Batch 0 request and intent fixtures above remain unchanged.
    prompt: fixture.music_generation_request.description,
    lyrics: "Private execution lyrics remain distinct from the frozen Batch 0 draft fixture.",
    instrumental: false,
    duration_frames: fixture.music_generation_request.duration_frames,
    product_mode: fixture.music_generation_request.product_mode,
    style_profile_id: fixture.music_generation_request.style_profile_id,
    quality_policy: fixture.music_generation_request.quality_policy,
    render_scope: fixture.music_generation_request.render_scope,
    render_target: null,
    density_profile_id: fixture.music_generation_request.density_profile_id,
    vocal_performance: clone(fixture.music_generation_request.vocal_performance),
    advanced_controls: null,
    resolved_render_controls: resolvedControls,
    section_arrangement_plan: clone(fixture.section_arrangement_plan),
    arrangement_plan_sha256: "c".repeat(64),
    expert_draft_fingerprint_sha256: null,
    resolved_prompt_provider_id: null,
    orchestration_context: null,
    execution_admission: executionAdmissionFixture(),
  };
  return {
    schema_version: "1.0.0",
    records: {
      [fixture.music_generation_request.request_id]: {
        schema_version: "1.0.0",
        compiler_version: "popular-music-arranger-v1",
        lexicon_version: "arrangement-conflict-lexicon-v1",
        request_fingerprint_sha256: "d".repeat(64),
        persistent_fingerprint_sha256: "e".repeat(64),
        compiled_arrangement: {
          arrangement_intent: clone(fixture.arrangement_intent),
          arrangement_intent_sha256: "a".repeat(64),
          section_arrangement_plan: clone(fixture.section_arrangement_plan),
          musical_form: clone(fixture.music_design_plan.musical_form),
          resolved_render_controls: clone(resolvedControls),
          canonical_plan_sha256: "c".repeat(64),
        },
        music_design_plan: clone(fixture.music_design_plan),
        current_quality_disposition: clone(fixture.music_quality_disposition),
        local_attempt_identity: {
          attempt_id: "music-attempt-0123456789abcdef",
          attempt_number: 1,
          candidate_id: "music-candidate-0123456789abcdef",
          seed: 42,
        },
        internal_submission: submission,
        submission_fingerprint_sha256: candidateSha256,
        dispatch: { status: "pending", receipt: null },
      },
    },
  };
}

function executionAdmissionFixture() {
  const dependencySnapshot = {
    schema_version: "1.0.0",
    music_pack_id: "test-arrangement-pack",
    music_pack_version: "1.0.0",
    runtime_fingerprint_sha256: "a".repeat(64),
    component_evidence: [
      { component: "ace_single_mix_runtime", state: "verified" },
      { component: "ace_turbo", state: "unverified" },
      { component: "ace_lm_1_7b", state: "verified" },
      { component: "ace_base", state: "unverified" },
      { component: "stem_separation", state: "unverified" },
      { component: "support_layer_v1", state: "unverified" },
    ],
  };
  const routeRequest = {
    product_mode: fixture.music_generation_request.product_mode,
    profile_id: fixture.music_generation_request.style_profile_id,
    quality_policy: fixture.music_generation_request.quality_policy,
    render_scope: fixture.music_generation_request.render_scope,
    render_target: null,
    density_profile_id: fixture.music_generation_request.density_profile_id,
    vocal_performance: clone(fixture.music_generation_request.vocal_performance),
    advanced_controls: null,
    lm_thinking: true,
    reference_scope: "none",
  };
  const requiredComponents = ["ace_single_mix_runtime", "ace_lm_1_7b"];
  return {
    schema_version: "1.0.0",
    route_assessment: {
      route_id: "ace_single_mix_candidate_v1",
      contract_version: "1.0.0",
      resolver_version: "arrangement-route-resolver-v1",
      status: "ready",
      profile_id: routeRequest.profile_id,
      product_mode: routeRequest.product_mode,
      quality_policy: routeRequest.quality_policy,
      render_scope: routeRequest.render_scope,
      render_target: routeRequest.render_target,
      density_profile_id: routeRequest.density_profile_id,
      vocal_performance: routeRequest.vocal_performance,
      advanced_controls: routeRequest.advanced_controls,
      lm_thinking: routeRequest.lm_thinking,
      reference_scope: routeRequest.reference_scope,
      dependency_snapshot: dependencySnapshot,
      required_components: requiredComponents,
      optional_components: ["ace_lm_1_7b"],
      supported_reference_scopes: ["none"],
      candidate_only: true,
      guarded_verified: false,
      limitations: [
        { code: "CANDIDATE_ONLY", guidance: "the current route produces a candidate only; it is not project acceptance" },
        { code: "SINGLE_MIX_ROLE_OBSERVABILITY_UNAVAILABLE", guidance: "single-mix execution does not provide observable role or stem guarantees" },
        { code: "REFERENCE_SCOPE_NONE_ONLY", guidance: "the current ACE reference input is global, so only reference_scope=none is admitted" },
        { code: "MODEL_VARIANT_EVIDENCE_UNVERIFIED", guidance: "the verified generic ACE runtime does not prove Turbo, Base, LM, stem, section, layer, or support-layer variants" },
      ],
      blockers: [],
      dependency_fingerprint_sha256: canonicalSha256({
        route_id: "ace_single_mix_candidate_v1",
        request: routeRequest,
        dependencies: dependencySnapshot,
        required_components: requiredComponents,
      }),
    },
    reference_snapshot: {
      schema_version: "1.0.0",
      scope: "none",
      asset_id: null,
      rights_record_id: null,
      media_sha256: null,
      review_fingerprint_sha256: null,
      project_mapping_fingerprint_sha256: canonicalSha256({
        project_id: projectDocumentFixture.project_id,
        scope: "none",
      }),
      project_revision: 0,
    },
  };
}

function canonicalSha256(value) {
  return createHash("sha256").update(Buffer.from(jcsCanonicalize(value), "utf8")).digest("hex");
}

function createValidators(loadedSchemas) {
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  for (const schema of Object.values(loadedSchemas)) ajv.addSchema(schema);
  return Object.fromEntries(
    Object.entries(loadedSchemas).map(([name, schema]) => [name, ajv.getSchema(schema.$id)]),
  );
}

function requestWith(options = {}) {
  const {
    productMode = "expert",
    styleProfileId = "mainstream-pop-balanced-v1",
    qualityPolicy = "candidate_only",
    renderScope = "full_song",
    densityProfileId = "balanced-v1",
    minimalReason = null,
  } = options;
  const request = clone(fixture.music_generation_request);
  request.product_mode = productMode;
  request.style_profile_id = styleProfileId;
  request.quality_policy = qualityPolicy;
  request.render_scope = renderScope;
  request.render_target = hasOwn(options, "renderTarget")
    ? options.renderTarget
    : renderTargetFor(renderScope);
  request.density_profile_id = densityProfileId;
  request.intentional_minimal_reason = minimalReason;
  request.vocal_performance = hasOwn(options, "vocalPerformance")
    ? clone(options.vocalPerformance)
    : clone(fixture.music_generation_request.vocal_performance);
  request.advanced_controls = hasOwn(options, "advancedControls")
    ? clone(options.advancedControls)
    : productMode === "advanced"
      ? advancedControls()
      : null;
  return request;
}

function intentWith(options = {}) {
  const {
    productMode = "expert",
    qualityPolicy = "candidate_only",
    renderScope = "full_song",
    densityProfileId = "balanced-v1",
    minimalReason = null,
  } = options;
  const intent = clone(fixture.arrangement_intent);
  intent.product_mode = productMode;
  intent.quality_policy = qualityPolicy;
  intent.render_scope = renderScope;
  intent.render_target = hasOwn(options, "renderTarget")
    ? options.renderTarget
    : renderTargetFor(renderScope);
  intent.density_profile_id = densityProfileId;
  intent.intentional_minimal_reason = minimalReason;
  intent.vocal_performance = hasOwn(options, "vocalPerformance")
    ? clone(options.vocalPerformance)
    : clone(fixture.arrangement_intent.vocal_performance);
  return intent;
}

function vocalPerformance(presence, delivery, foregroundPriority) {
  return {
    presence,
    delivery,
    foreground_priority: foregroundPriority,
  };
}

function advancedControls(overrides = {}) {
  return {
    steps: 64,
    guidance_milli: 8000,
    bpm: 112,
    key_signature: {
      tonic: "D",
      mode: "minor",
    },
    time_signature: {
      numerator: 4,
      denominator: 4,
    },
    lm_thinking: true,
    ...overrides,
  };
}

function advancedAggregate() {
  const plan = clone(fixture.music_design_plan);
  const performance = vocalPerformance("lead_vocal", "clear", "high");
  plan.arrangement_intent = intentWith({
    productMode: "advanced",
    qualityPolicy: "arrangement_guarded",
    renderScope: "full_song",
    vocalPerformance: performance,
  });
  plan.generation_request = requestWith({
    productMode: "advanced",
    qualityPolicy: "arrangement_guarded",
    renderScope: "full_song",
    vocalPerformance: performance,
    advancedControls: advancedControls({
      bpm: 200,
      key_signature: {
        tonic: "D#",
        mode: "major",
      },
      time_signature: {
        numerator: 7,
        denominator: 16,
      },
    }),
  });
  plan.musical_form.bpm_start = 200;
  plan.musical_form.bpm_end = 200;
  plan.musical_form.key_center = "D# major";
  plan.musical_form.time_signature = "7/16";
  plan.musical_form.instrumental = false;
  return plan;
}

function musicalFormProjectionMismatches(plan) {
  const request = plan.generation_request;
  const intent = plan.arrangement_intent;
  const form = plan.musical_form;
  const mismatches = [];
  const vocalFields = ["presence", "delivery", "foreground_priority"];

  if (
    vocalFields.some(
      (field) => request.vocal_performance[field] !== intent.vocal_performance[field],
    )
  ) {
    mismatches.push("vocal_performance");
  }
  if (form.instrumental !== (request.vocal_performance.presence === "instrumental")) {
    mismatches.push("instrumental");
  }

  if (request.product_mode === "advanced") {
    const controls = request.advanced_controls;
    if (
      controls.bpm !== null &&
      (form.bpm_start !== controls.bpm || form.bpm_end !== controls.bpm)
    ) {
      mismatches.push("bpm");
    }
    if (
      controls.key_signature !== null &&
      form.key_center !== controls.key_signature.tonic + " " + controls.key_signature.mode
    ) {
      mismatches.push("key_signature");
    }
    if (
      form.time_signature !==
      controls.time_signature.numerator + "/" + controls.time_signature.denominator
    ) {
      mismatches.push("time_signature");
    }
  }

  return mismatches;
}

function renderTargetFor(renderScope) {
  if (renderScope === "full_song") return null;
  if (renderScope === "section") return { section_id: "chorus_1", role: null };
  if (renderScope === "layer") return { section_id: "chorus_1", role: "harmony" };
  throw new Error("unexpected render scope: " + renderScope);
}

function dispositionForStatus(status) {
  const disposition = clone(fixture.music_quality_disposition);
  disposition.status = status;
  disposition.candidate_sha256 = status === "planned" ? null : candidateSha256;
  disposition.source_quality_review = null;
  disposition.reviewer = null;
  disposition.listened_complete = false;
  disposition.proxy = {
    status: "not_run",
    analyzer_version: null,
    warning_codes: [],
  };

  if (status === "planned" || status === "rendered_pending_proxy") return disposition;
  if (status === "proxy_rejected_needs_remediation") {
    disposition.proxy.status = "rejected";
    disposition.proxy.analyzer_version = "music-quality-proxy-v1";
    return disposition;
  }
  if (status === "proxy_inconclusive_pending_human_review") {
    disposition.proxy.status = "inconclusive";
    disposition.proxy.analyzer_version = "music-quality-proxy-v1";
    return disposition;
  }
  if (status === "proxy_passed_pending_human_review") {
    disposition.proxy.status = "passed";
    disposition.proxy.analyzer_version = "music-quality-proxy-v1";
    return disposition;
  }
  if (status === "user_skipped_candidate") {
    disposition.reviewer = humanReviewer();
    return disposition;
  }
  if (status === "human_accepted_for_project") {
    disposition.proxy = {
      status: "passed",
      analyzer_version: "music-quality-proxy-v1",
      warning_codes: [],
    };
    disposition.reviewer = humanReviewer();
    disposition.listened_complete = true;
    return disposition;
  }
  if (status === "human_accepted_with_proxy_warning") {
    disposition.proxy = {
      status: "inconclusive",
      analyzer_version: "music-quality-proxy-v1",
      warning_codes: ["arrangement_density_proxy_inconclusive"],
    };
    disposition.reviewer = humanReviewer();
    disposition.listened_complete = true;
    return disposition;
  }
  if (status === "source_quality_90_candidate") {
    disposition.proxy = {
      status: "passed",
      analyzer_version: "music-quality-proxy-v1",
      warning_codes: [],
    };
    disposition.reviewer = humanReviewer();
    disposition.listened_complete = true;
    disposition.source_quality_review = sourceQualityReview();
    return disposition;
  }
  throw new Error("unexpected disposition status: " + status);
}

function humanReviewer() {
  return {
    kind: "human",
    reviewer_id: "creator-01",
    display_name: "Project creator",
  };
}

function sourceQualityReview() {
  return {
    review_aggregate_schema_id: "https://schemas.local.timbre.dev/music/music-quality-review-aggregate/v1.json",
    review_aggregate_schema_version: "1.0.0",
    review_pack_sha256: "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
    review_aggregate_sha256: "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
    candidate_blind_label: "MQ-90",
    review_record_schema_id: "https://schemas.local.timbre.dev/music/music-quality-review-record/v1.json",
    review_record_schema_version: "1.0.0",
    review_record_sha256s: clone(reviewRecordSha256s),
  };
}

function jcsCanonicalize(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(jcsCanonicalize).join(",")}]`;
  return `{${Object.keys(value)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${jcsCanonicalize(value[key])}`)
    .join(",")}}`;
}

function hasOwn(value, key) {
  return Object.prototype.hasOwnProperty.call(value, key);
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function assertValid(validate, value, label) {
  assert.equal(validate(value), true, label + ": " + JSON.stringify(validate.errors));
}

function assertInvalid(validate, value, label) {
  assert.equal(validate(value), false, label + ": expected invalid");
}
