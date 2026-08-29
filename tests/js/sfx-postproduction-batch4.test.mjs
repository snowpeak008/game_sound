import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");

async function json(relativePath) {
  return JSON.parse(await readFile(resolve(root, relativePath), "utf8"));
}

async function validators() {
  const [intentSchema, requestSchema, reviewSchema, commandSchema, compositionSchema, masteringSchema, promotionSchema, extensionSchema, command, composition, mastering, promotion, extension] = await Promise.all([
    json("schemas/sfx/sfx-production-intent.v1.schema.json"),
    json("schemas/sfx/sfx-production-request.v1.schema.json"),
    json("schemas/sfx/sfx-candidate-review-extension.v1.schema.json"),
    json("schemas/sfx/sfx-layer-request.v1.schema.json"),
    json("schemas/sfx/sfx-composition-command.v1.schema.json"),
    json("schemas/sfx/sfx-mastering-variant-command.v1.schema.json"),
    json("schemas/sfx/sfx-postproduction-promotion.v1.schema.json"),
    json("schemas/sfx/sfx-postproduction-extension.v1.schema.json"),
    json("tests/fixtures/sfx/sfx-layer-request.v1.json"),
    json("tests/fixtures/sfx/sfx-composition-command.v1.json"),
    json("tests/fixtures/sfx/sfx-mastering-variant-command.v1.json"),
    json("tests/fixtures/sfx/sfx-postproduction-promotion.v1.json"),
    json("tests/fixtures/sfx/sfx-postproduction-extension.v1.json"),
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  ajv.addSchema(intentSchema);
  ajv.addSchema(requestSchema);
  ajv.addSchema(reviewSchema);
  return {
    command,
    composition,
    mastering,
    promotion,
    extension,
    validateCommand: ajv.compile(commandSchema),
    validateComposition: ajv.compile(compositionSchema),
    validateMastering: ajv.compile(masteringSchema),
    validatePromotion: ajv.compile(promotionSchema),
    validateExtension: ajv.compile(extensionSchema),
  };
}

function clone(value) {
  return structuredClone(value);
}

function canonicalJson(value) {
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  if (value && typeof value === "object") return `{${Object.keys(value).sort().map(key => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
  return JSON.stringify(value);
}

test("Batch 4 layer command and post-production extension pass strict Ajv 2020", async () => {
  const { command, composition, mastering, promotion, extension, validateCommand, validateComposition, validateMastering, validatePromotion, validateExtension } = await validators();
  assert.equal(validateCommand(command), true, JSON.stringify(validateCommand.errors));
  assert.equal(validateComposition(composition), true, JSON.stringify(validateComposition.errors));
  assert.equal(validateMastering(mastering), true, JSON.stringify(validateMastering.errors));
  assert.equal(validatePromotion(promotion), true, JSON.stringify(validatePromotion.errors));
  assert.equal(validateExtension(extension), true, JSON.stringify(validateExtension.errors));
});

test("Batch 4 composition, mastering, and promotion contracts reject implicit or unsafe choices", async () => {
  const { composition, mastering, promotion, validateComposition, validateMastering, validatePromotion } = await validators();
  const duplicateRole = clone(composition);
  duplicateRole.layers.push({ ...clone(duplicateRole.layers[0]), layerId: "transient-02" });
  assert.equal(validateComposition(duplicateRole), true, "Rust owns cross-item role uniqueness");
  const overwrite = clone(composition);
  overwrite.revision = 2;
  assert.equal(validateComposition(overwrite), false);
  const providerControl = clone(composition);
  providerControl.layers[0].seed = 17;
  assert.equal(validateComposition(providerControl), false);

  for (const invalidProfile of ["auto", "prompt_inferred", "stable_audio_default"]) {
    const automatic = clone(mastering);
    automatic.profile = invalidProfile;
    assert.equal(validateMastering(automatic), false, invalidProfile);
  }
  const modelLeak = clone(mastering);
  modelLeak.modelPath = "D:/models/checkpoint";
  assert.equal(validateMastering(modelLeak), false);

  const machine = clone(promotion);
  machine.reviewerKind = "ai";
  assert.equal(validatePromotion(machine), false);
  const oneVariant = clone(promotion);
  oneVariant.comparisonVariantIds = [oneVariant.selectedVariantId];
  assert.equal(validatePromotion(oneVariant), false);
  const controls = clone(promotion);
  controls.notes = "unsafe\nnotes";
  assert.equal(validatePromotion(controls), false);
});

test("Batch 4 command rejects provider controls, future versions, casing, and budget drift", async () => {
  const { command, validateCommand } = await validators();
  for (const [name, mutate] of [
    ["provider", value => { value.provider = "stable_audio_3"; }],
    ["seed", value => { value.seed = 17; }],
    ["steps", value => { value.steps = 8; }],
    ["cfg", value => { value.cfg = 1; }],
    ["negative", value => { value.negativePrompt = "noise"; }],
    ["future", value => { value.schemaVersion = "2.0.0"; }],
    ["uppercase-id", value => { value.operationId = "Layer-Operation-01"; }],
    ["under-budget", value => { value.candidateCount = 1; }],
    ["over-budget", value => { value.candidateCount = 9; }],
    ["auto-role", value => { value.layerRole = "auto"; }],
  ]) {
    const tampered = clone(command);
    mutate(tampered);
    assert.equal(validateCommand(tampered), false, name);
  }
});

test("Batch 4 extension rejects qualification, source substitution, event deletion, and unknown fields", async () => {
  const { extension, validateExtension } = await validators();
  const qualified = clone(extension);
  qualified.qualificationGranted = true;
  assert.equal(validateExtension(qualified), false);

  const uppercaseHash = clone(extension);
  uppercaseHash.layerRequests["layer-operation-01"].source.artifactSha256 = "A".repeat(64);
  assert.equal(validateExtension(uppercaseHash), false);

  const missingSourceReview = clone(extension);
  delete missingSourceReview.layerRequests["layer-operation-01"].source.humanReviewSha256;
  assert.equal(validateExtension(missingSourceReview), false);

  const deletedEvent = clone(extension);
  deletedEvent.events = [];
  assert.equal(validateExtension(deletedEvent), true, "Ajv owns shape; Rust owns event reference closure");

  const providerLeak = clone(extension);
  providerLeak.layerRequests["layer-operation-01"].request.intent.provider = "stable_audio_3";
  assert.equal(validateExtension(providerLeak), false);

  const automatic = clone(extension);
  automatic.layerRequests["layer-operation-01"].source.purpose = "auto";
  assert.equal(validateExtension(automatic), false);
});

test("Batch 4 durable projection contains no provider runtime controls or release claim", async () => {
  const { extension } = await validators();
  const encoded = JSON.stringify(extension);
  for (const forbidden of ["modelPath", "checkpoint", "seed", "steps", "cfg", "negativePrompt", "sampler", "releaseApproved", "commercialApproved"]) {
    assert.equal(encoded.includes(forbidden), false, forbidden);
  }
  assert.equal(extension.qualificationGranted, false);
  assert.equal(extension.layerRequests["layer-operation-01"].qualificationGranted, false);
});

test("Batch 4 non-empty mastering extension uses the Rust tagged-enum wire shape and at least three actions", async () => {
  const { extension, validateExtension } = await validators();
  const value = clone(extension);
  const sha = character => character.repeat(64);
  const metrics = { peakDbfsMilli: -6000, rmsDbfsMilli: -18000, subBassRatioPpm: 100000, bodyRatioPpm: 200000, presenceRatioPpm: 300000, harshBandRatioPpm: 50000, harshCenterHzMilli: 2000000, dominantFrequencyHzMilli: 440000 };
  value.masteringVariants["sfx-mastering-variant-01"] = {
    schemaVersion: "1.0.0", variantId: "sfx-mastering-variant-01", operationId: "master-operation-01", commandSha256: sha("a"),
    source: { kind: "composition", composition_id: "composition-01", revision: 1, composition_sha256: sha("b"), lineage_sha256: sha("c"), artifact: { relativePath: "postproduction/composition-01.wav", sha256: sha("d"), bytes: 144044, frames: 48000, sampleRateHz: 48000, channels: 1, sampleWidthBits: 24 } },
    profile: "impact_heavy",
    artifactClosure: {
      raw: { relativePath: "postproduction/master-operation-01.raw.wav", sha256: sha("d") },
      mastered: { relativePath: "postproduction/master-operation-01.wav", sha256: sha("e"), bytes: 144044, frames: 48000, sampleRateHz: 48000, channels: 1, sampleWidthBits: 24 },
      audit: { relativePath: "postproduction/master-operation-01.mastering.json", sha256: sha("f") },
      masteringPolicyVersion: "timbre-sfx-mastering-v1", masteringProfile: "impact_heavy", masteringProfileFingerprintSha256: "11d3295b97cad784bde6c5b5733098258437b0ef29afaf1d2e8cfd5edc8e34f9",
      rawMetrics: metrics, finalMetrics: metrics, actionCount: 3, passed: true,
    },
    lineageSha256: sha("c"), createdAt: "2026-08-15T00:00:00Z", variantSha256: sha("2"), awaitingHumanPromotion: true, qualificationGranted: false,
  };
  assert.equal(validateExtension(value), true, JSON.stringify(validateExtension.errors));
  const fingerprintTamper = clone(value);
  fingerprintTamper.masteringVariants["sfx-mastering-variant-01"].artifactClosure.masteringProfileFingerprintSha256 = sha("9");
  assert.equal(validateExtension(fingerprintTamper), false);
  for (const unsafePath of ["foo//bar.wav", "foo/./bar.wav", "foo/"]) {
    const unsafe = clone(value);
    unsafe.masteringVariants["sfx-mastering-variant-01"].artifactClosure.raw.relativePath = unsafePath;
    assert.equal(validateExtension(unsafe), false, unsafePath);
  }
  value.masteringVariants["sfx-mastering-variant-01"].artifactClosure.actionCount = 2;
  assert.equal(validateExtension(value), false);
  const camelizedEnum = clone(value);
  camelizedEnum.masteringVariants["sfx-mastering-variant-01"].artifactClosure.actionCount = 3;
  camelizedEnum.masteringVariants["sfx-mastering-variant-01"].source.compositionId = "composition-01";
  delete camelizedEnum.masteringVariants["sfx-mastering-variant-01"].source.composition_id;
  assert.equal(validateExtension(camelizedEnum), false);
});

test("Batch 4 Desktop comparison has verified audio, independent transport, and no default winner", async () => {
  const [panel, ipc, contracts, compositionRoot] = await Promise.all([
    readFile(resolve(root, "apps/desktop/src/sfx-postproduction/SfxPostproductionPanel.tsx"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-postproduction/ipc.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src/sfx-postproduction/contracts.ts"), "utf8"),
    readFile(resolve(root, "apps/desktop/src-tauri/src/lib.rs"), "utf8"),
  ]);
  assert.match(panel, /setWinner\(""\)/);
  assert.doesNotMatch(panel, /useState\([^)]*variantId/);
  assert.match(panel, /name="sfx-human-winner"/);
  assert.match(panel, /reduceBlindPlayer/);
  assert.match(panel, /独立循环试听/);
  assert.match(panel, /getSfxMasteringVariantAudio\(variant\.variantId\)/);
  assert.match(panel, /variant\.artifactClosure\.mastered\.sha256/);
  assert.match(contracts, /comparison\.variantIds\.includes\(input\.selectedVariantId\)/);
  assert.match(contracts, /isPostproductionId\(input\.reviewerId\.trim\(\)\)/);
  assert.match(contracts, /\^\[a-z0-9\]\[a-z0-9\._-\]\{0,127\}\$/);
  assert.match(ipc, /get_sfx_mastering_variant_audio/);
  assert.doesNotMatch(ipc, /relativePath|absolutePath|modelPath|seed|steps|cfg/);
  assert.match(compositionRoot, /SfxPostproductionArtifactReader/);
  assert.match(compositionRoot, /with_artifact_reader\(postproduction_artifact_reader\)/);
  assert.match(compositionRoot, /get_sfx_mastering_variant_audio/);
});

test("Batch 4 freezes all nine Python profile fingerprints into Rust and Ajv", async () => {
  const [registry, rust, schema] = await Promise.all([
    json("workers/shared/sfx_mastering_profiles.v1.json"),
    readFile(resolve(root, "crates/application/src/generation.rs"), "utf8"),
    readFile(resolve(root, "schemas/sfx/sfx-postproduction-extension.v1.schema.json"), "utf8"),
  ]);
  assert.equal(registry.policy_version, "timbre-sfx-mastering-v1");
  assert.equal(registry.profiles.length, 9);
  for (const profile of registry.profiles) {
    const fingerprint = createHash("sha256").update(canonicalJson(profile)).digest("hex");
    assert.match(rust, new RegExp(fingerprint), profile.id);
    assert.match(schema, new RegExp(fingerprint), profile.id);
  }
});
