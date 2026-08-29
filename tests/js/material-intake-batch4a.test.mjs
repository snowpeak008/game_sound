import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";
import { compileProjectDocument } from "../../tools/schema/validate-project-document.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const schemaDirectory = resolve(root, "schemas/music");
const registryPath = resolve(root, "workers/instrument-render/intake/material-source-registry.v1.json");
const prefixItemsMatrixPath = resolve(root, "tests/fixtures/contracts/material-prefix-items-matrix.v1.json");
const schemaFiles = Object.freeze([
  "material-source-registry.v1.schema.json",
  "material-acquisition-receipt.v1.schema.json",
  "material-license-receipt.v1.schema.json",
  "material-source-file-manifest.v1.schema.json",
  "material-rights-record.v1.schema.json",
  "material-catalog.v1.schema.json",
  "material-inspection-report.v1.schema.json",
  "material-sbom-lock.v1.schema.json",
  "material-project-rights-bridge.v1.schema.json"
]);

const readJson = async (path) => JSON.parse(await readFile(path, "utf8"));

const uuidV5 = (namespace, name) => {
  const namespaceBytes = Buffer.from(namespace.replaceAll("-", ""), "hex");
  const digest = createHash("sha1").update(namespaceBytes).update(Buffer.from(name, "utf8")).digest().subarray(0, 16);
  digest[6] = (digest[6] & 0x0f) | 0x50;
  digest[8] = (digest[8] & 0x3f) | 0x80;
  const hex = digest.toString("hex");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
};

test("Batch 4A strict schemas compile and the closed registry has only unacquired inspection-only candidates", async () => {
  const schemas = Object.fromEntries(await Promise.all(schemaFiles.map(async (name) => [name, await readJson(join(schemaDirectory, name))])));
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validators = Object.fromEntries(Object.entries(schemas).map(([name, schema]) => [name, ajv.compile(schema)]));
  const registry = await readJson(registryPath);
  const registryValidator = validators["material-source-registry.v1.schema.json"];
  assert.equal(registryValidator(registry), true, ajv.errorsText(registryValidator.errors));

  const expectedIds = new Set([
    "virtuosity-drums", "swirly-drums", "growlybass", "swagbass", "dsmolken-double-bass", "emilyguitar",
    "freepats-distorted-electric-guitar", "freepats-nylon-guitar", "freepats-world-percussion", "greg-sullivan-e-pianos",
    "akwf-free", "muldjord-kit", "jrhodes3d", "freepats-fss-steel-string", "open-samples", "salamander-drumkit",
    "sample-pi", "stargate-sample-pack"
  ]);
  assert.deepEqual(new Set(registry.sources.map((source) => source.source_id)), expectedIds);
  for (const source of registry.sources) {
    assert.equal(source.status, "candidate_only");
    assert.equal(source.acquisition_state, "not_acquired");
    assert.equal(source.readiness, "inspection_only");
    assert.equal(source.archive_format, "zip");
    assert.equal(source.acquisition_policy.enabled, false);
    assert.equal(source.expected_archive_sha256, null);
    assert.equal(source.source_layout.expected_root_directory, null);
    assert.equal(source.source_layout.license_archive_path, null);
    assert.equal(source.sfz_compatibility, "unverified");
    assert.deepEqual(source.allowed_header_families, ["wav"]);
    assert.ok(!source.allowed_extensions.includes(".flac"));
    assert.ok(!source.allowed_extensions.includes(".ogg"));
    assert.equal(source.attribution.complete, false);
    if (source.redistribution_profile === "cc_by") assert.equal(source.attribution.required, true);
    const fixed = new URL(source.acquisition_urls[0].url);
    assert.equal(fixed.protocol, "https:");
    assert.equal(fixed.hostname, source.acquisition_urls[0].host);
    assert.ok(fixed.pathname.startsWith(source.acquisition_urls[0].path_prefix));
    if (["blocked", "unknown"].includes(source.redistribution_profile)) assert.equal(source.acquisition_policy.enabled, false);
  }

  const unknownField = structuredClone(registry);
  unknownField.unexpected = true;
  assert.equal(registryValidator(unknownField), false);
  const illegalReady = structuredClone(registry);
  illegalReady.sources[0].readiness = "ready";
  assert.equal(registryValidator(illegalReady), false);
});

test("Batch 4A Ajv registry boundaries mirror the Python min/max/enum/unique matrix", async () => {
  const schema = await readJson(join(schemaDirectory, "material-source-registry.v1.schema.json"));
  const registry = await readJson(registryPath);
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validate = ajv.compile(schema);
  const base = { schema_version: 1, registry_id: "batch4a-boundary-v1", sources: [structuredClone(registry.sources[0])] };
  const check = (label, mutate, expected) => {
    const candidate = structuredClone(base);
    mutate(candidate.sources[0], candidate);
    assert.equal(validate(candidate), expected, `${label}: ${ajv.errorsText(validate.errors)}`);
  };

  check("version-min", (source) => { source.version = "v"; }, true);
  check("version-max", (source) => { source.version = "v".repeat(96); }, true);
  check("version-max+1", (source) => { source.version = "v".repeat(97); }, false);
  check("version-path", (source) => { source.version = "nested/version"; }, false);
  const exactUrl = `https://a/${"p".repeat(2048 - "https://a/".length)}`;
  check("url-max", (source) => { source.official_project_url = exactUrl; }, true);
  check("url-max+1", (source) => { source.official_project_url = `${exactUrl}p`; }, false);
  check("url-credentials", (source) => { source.official_project_url = "https://user:secret@fixtures.local/source"; }, false);
  check("array-max", (source) => { source.candidate_roles = Array.from({ length: 12 }, (_, index) => `r${index}`); }, true);
  check("array-max+1", (source) => { source.candidate_roles = Array.from({ length: 13 }, (_, index) => `r${index}`); }, false);
  check("array-duplicate", (source) => { source.candidate_roles = ["rhythm", "rhythm"]; }, false);
  check("integer-min", (source) => { source.limits.max_entries = 1; }, true);
  check("integer-max", (source) => { source.limits.max_entries = 100000; }, true);
  check("integer-max+1", (source) => { source.limits.max_entries = 100001; }, false);
  check("integer-wrong-type", (source) => { source.limits.max_entries = true; }, false);
  check("json-number-integral", (source) => { source.limits.max_entries = 1.0; }, true);
  check("format-enum", (source) => { source.archive_format = "tar"; }, false);
  check("notice-line-injection", (source) => { source.attribution.attribution_text = "valid\nInjected: false"; }, false);
  check("unknown-key", (source) => { source.unexpected = true; }, false);
  check("missing-required", (source) => { delete source.version; }, false);

  const incompleteCcBy = structuredClone(registry.sources.find((source) => source.redistribution_profile === "cc_by"));
  incompleteCcBy.acquisition_policy.enabled = true;
  assert.equal(validate({ schema_version: 1, registry_id: "cc-by-boundary", sources: [incompleteCcBy] }), false);
  const enabledBlocked = structuredClone(registry.sources.find((source) => source.redistribution_profile === "blocked"));
  enabledBlocked.acquisition_policy.enabled = true;
  assert.equal(validate({ schema_version: 1, registry_id: "blocked-boundary", sources: [enabledBlocked] }), false);
});

test("Batch 4A self-made fixture output is schema-valid in Node/Ajv and remains inspection-only", async () => {
  const temporary = await mkdtemp(join(tmpdir(), "timbre-batch4a-ajv-"));
  try {
    const python = [
      "from pathlib import Path",
      "import sys",
      "from tests.python.test_material_intake_batch4a import FIXED_OBTAINED_AT, make_registry, make_zip, valid_entries",
      "from tools.music.material_intake._test_support import _MemoryArchiveStreamAdapter, _intake_for_test",
      "archive = make_zip(valid_entries())",
      "_intake_for_test(registry=make_registry(archive), source_id='fixture-sfz-pack', adapter=_MemoryArchiveStreamAdapter({'fixture-sfz-pack': archive}), vendor_root=Path(sys.argv[1]), obtained_at=FIXED_OBTAINED_AT)"
    ].join("\n");
    execFileSync("python", ["-c", python, temporary], { cwd: root, encoding: "utf8", stdio: "pipe" });
    const artifactRoot = join(temporary, "fixture-sfz-pack", "fixture-1.0", ".timbre-material-intake");
    const byArtifact = {
      "material-acquisition-receipt.v1.json": "material-acquisition-receipt.v1.schema.json",
      "material-license-receipt.v1.json": "material-license-receipt.v1.schema.json",
      "material-source-file-manifest.v1.json": "material-source-file-manifest.v1.schema.json",
      "material-rights-record.v1.json": "material-rights-record.v1.schema.json",
      "material-catalog.v1.json": "material-catalog.v1.schema.json",
      "material-inspection-report.v1.json": "material-inspection-report.v1.schema.json",
      "material-sbom-lock.v1.json": "material-sbom-lock.v1.schema.json"
    };
    const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
    const schemas = Object.fromEntries(await Promise.all(Object.values(byArtifact).map(async (schemaName) => [schemaName, await readJson(join(schemaDirectory, schemaName))])));
    for (const [artifactName, schemaName] of Object.entries(byArtifact)) {
      const artifact = await readJson(join(artifactRoot, artifactName));
      const validate = ajv.compile(schemas[schemaName]);
      assert.equal(validate(artifact), true, `${artifactName}: ${ajv.errorsText(validate.errors)}`);
      assert.equal(artifact.status, "inspection_only");
      assert.doesNotMatch(JSON.stringify(artifact), /"ready"\s*:\s*true/u);
    }
    const notice = await readFile(join(temporary, "fixture-sfz-pack", "fixture-1.0", "fixture", "NOTICE.timbre-generated.txt"), "utf8");
    assert.match(notice, /machine-generated draft/u);
  } finally {
    await rm(temporary, { recursive: true, force: true });
  }
});

test("Batch 4A ProjectDocument rights bridge freezes UUID/hash separation without running it", async () => {
  const schema = await readJson(join(schemaDirectory, "material-project-rights-bridge.v1.schema.json"));
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validate = ajv.compile(schema);
  const canonicalSourceSha256 = "c".repeat(64);
  const rightsRecordSha256 = "b".repeat(64);
  const assetNamespace = "7d362f8a-4282-5c98-9b15-266fb08e22f4";
  const rightsNamespace = "b4b8a413-90b8-58bf-a7e5-44c4ed8875bd";
  const bridge = {
    schema_version: 1,
    mapping_version: "material-project-rights-bridge-v1",
    mapping_status: "proposed_not_applied",
    material: {
      source_id: "fixture-sfz-pack",
      rights_record_id: `material-rights-${canonicalSourceSha256.slice(0, 32)}`,
      rights_record_sha256: rightsRecordSha256,
      canonical_source_sha256: canonicalSourceSha256,
      registry_entry_sha256: "d".repeat(64),
      file_manifest_sha256: "e".repeat(64)
    },
    project_document: {
      asset_id: uuidV5(assetNamespace, `material-asset:${canonicalSourceSha256}`),
      rights_record_id: uuidV5(rightsNamespace, `material-rights:${rightsRecordSha256}`)
    },
    derivation: {
      algorithm: "uuidv5-sha1-rfc4122",
      asset_namespace_uuid: assetNamespace,
      rights_namespace_uuid: rightsNamespace,
      asset_name_template: "material-asset:{canonical_source_sha256}",
      rights_name_template: "material-rights:{rights_record_sha256}"
    },
    fail_closed_on: [
      "material_hash_mismatch", "registry_hash_mismatch", "manifest_hash_mismatch", "invalid_project_uuid",
      "uuid_derivation_mismatch", "existing_mapping_conflict", "unsupported_project_schema", "non_atomic_project_write"
    ]
  };
  const frozenMaterial = structuredClone(bridge.material);
  const acceptsBridgeSemantics = (candidate) => {
    if (!validate(candidate)) return false;
    if (JSON.stringify(candidate.material) !== JSON.stringify(frozenMaterial)) return false;
    if (candidate.material.rights_record_id !== `material-rights-${candidate.material.canonical_source_sha256.slice(0, 32)}`) return false;
    if (candidate.project_document.asset_id !== uuidV5(assetNamespace, `material-asset:${candidate.material.canonical_source_sha256}`)) return false;
    return candidate.project_document.rights_record_id === uuidV5(rightsNamespace, `material-rights:${candidate.material.rights_record_sha256}`);
  };
  assert.equal(validate(bridge), true, ajv.errorsText(validate.errors));
  assert.equal(acceptsBridgeSemantics(bridge), true);
  assert.equal(bridge.project_document.asset_id, uuidV5(assetNamespace, `material-asset:${bridge.material.canonical_source_sha256}`));
  assert.equal(bridge.project_document.rights_record_id, uuidV5(rightsNamespace, `material-rights:${bridge.material.rights_record_sha256}`));

  const projectSchema = await readJson(join(root, "schemas/project/project-document.v1.schema.json"));
  const validateProjectDocument = compileProjectDocument(projectSchema);
  const projectDocument = {
    schema_version: "1.0.0",
    project_id: "ac30e08e-dc91-41ec-a72c-b873b614f9d5",
    revision: 0,
    display_name: "Batch 4A bridge contract fixture",
    saved_at: "2026-08-10T00:00:00Z",
    audio_settings: { sample_rate_hz: 48000, timeline_unit: "sample_frame" },
    assets: {
      [bridge.project_document.asset_id]: {
        asset_id: bridge.project_document.asset_id,
        kind: "source",
        relative_path: "assets/source/material-fixture.wav",
        media_sha256: bridge.material.canonical_source_sha256,
        rights_record_id: bridge.project_document.rights_record_id,
        sample_rate_hz: 48000,
        channels: 1,
        frame_count: 1
      }
    },
    timelines: [],
    characters: {},
    character_voice_assignments: [],
    extensions: {}
  };
  assert.deepEqual(validateProjectDocument(projectDocument), { valid: true, errors: [] });

  const materialIdAsUuid = structuredClone(bridge);
  materialIdAsUuid.project_document.rights_record_id = bridge.material.rights_record_id;
  assert.equal(validate(materialIdAsUuid), false);
  assert.equal(acceptsBridgeSemantics(materialIdAsUuid), false);
  const missingSourceHash = structuredClone(bridge);
  delete missingSourceHash.material.canonical_source_sha256;
  assert.equal(validate(missingSourceHash), false);
  const claimsApplied = structuredClone(bridge);
  claimsApplied.mapping_status = "applied_by_batch4a";
  assert.equal(validate(claimsApplied), false);
  const changedDerivation = structuredClone(bridge);
  changedDerivation.derivation.asset_name_template = "material-asset:{rights_record_sha256}";
  assert.equal(validate(changedDerivation), false);

  const swappedProjectUuids = structuredClone(bridge);
  [swappedProjectUuids.project_document.asset_id, swappedProjectUuids.project_document.rights_record_id] = [
    swappedProjectUuids.project_document.rights_record_id,
    swappedProjectUuids.project_document.asset_id
  ];
  assert.equal(validate(swappedProjectUuids), true, ajv.errorsText(validate.errors));
  assert.equal(acceptsBridgeSemantics(swappedProjectUuids), false);

  const tamperedCandidates = [];
  for (const [field, value] of [
    ["canonical_source_sha256", "f".repeat(64)],
    ["rights_record_sha256", "1".repeat(64)],
    ["registry_entry_sha256", "2".repeat(64)],
    ["file_manifest_sha256", "3".repeat(64)]
  ]) {
    const tampered = structuredClone(bridge);
    tampered.material[field] = value;
    tamperedCandidates.push(tampered);
    assert.equal(acceptsBridgeSemantics(tampered), false, `${field} tamper must fail closed`);
  }

  const oldField = structuredClone(bridge);
  oldField.project_document.rights_id = oldField.project_document.rights_record_id;
  delete oldField.project_document.rights_record_id;
  assert.equal(validate(oldField), false);

  const pythonValidation = [
    "import json, sys",
    "from tools.music.material_intake.schema_contract import validate_project_rights_bridge",
    "payload = json.load(sys.stdin)",
    "validate_project_rights_bridge(payload['bridge'], expected_material=payload['expected_material'])"
  ].join("\n");
  const pythonAccepts = (candidate, expectedMaterial = candidate.material) => {
    try {
      execFileSync("python", ["-c", pythonValidation], {
        cwd: root,
        input: JSON.stringify({ bridge: candidate, expected_material: expectedMaterial }),
        stdio: ["pipe", "pipe", "pipe"]
      });
      return true;
    } catch {
      return false;
    }
  };
  assert.equal(pythonAccepts(bridge, frozenMaterial), true);
  for (const candidate of [materialIdAsUuid, missingSourceHash, changedDerivation, swappedProjectUuids, oldField]) {
    assert.equal(pythonAccepts(candidate, frozenMaterial), false);
  }
  for (const candidate of tamperedCandidates) assert.equal(pythonAccepts(candidate, frozenMaterial), false);

  const sourceIdMax = structuredClone(bridge);
  sourceIdMax.material.source_id = "s".repeat(96);
  const sourceIdOverMax = structuredClone(bridge);
  sourceIdOverMax.material.source_id = "s".repeat(97);
  const unknownProperty = structuredClone(bridge);
  unknownProperty.project_document.unexpected = true;
  const uuidV4 = structuredClone(bridge);
  uuidV4.project_document.asset_id = "2ecfcb1a-cd64-4474-b38d-aee76a5689c4";
  const failClosedTooShort = structuredClone(bridge);
  failClosedTooShort.fail_closed_on.pop();
  for (const [label, candidate, expected] of [
    ["source-id-max", sourceIdMax, true],
    ["source-id-max+1", sourceIdOverMax, false],
    ["unknown-property", unknownProperty, false],
    ["uuid-v4", uuidV4, false],
    ["array-min", failClosedTooShort, false]
  ]) {
    assert.equal(validate(candidate), expected, `${label} Ajv boundary`);
    assert.equal(pythonAccepts(candidate), expected, `${label} Python boundary`);
  }
});

test("Batch 4A prefixItems malformed and remainder matrix is identical in Python and Ajv", async () => {
  const matrix = await readJson(prefixItemsMatrixPath);
  const ajv = new Ajv2020({ allErrors: true, strict: true, strictTuples: false, validateFormats: false });
  const validate = ajv.compile(matrix.schema);
  const ajvObserved = Object.fromEntries(
    matrix.instances.map((item) => [item.id, validate(item.value)])
  );
  assert.deepEqual(
    ajvObserved,
    Object.fromEntries(matrix.instances.map((item) => [item.id, item.valid]))
  );

  const ajvMalformedRejected = {};
  for (const item of matrix.malformed_schemas) {
    try {
      ajv.compile(item.schema);
      ajvMalformedRejected[item.id] = false;
    } catch {
      ajvMalformedRejected[item.id] = true;
    }
  }
  assert.deepEqual(
    ajvMalformedRejected,
    Object.fromEntries(matrix.malformed_schemas.map((item) => [item.id, true]))
  );

  const pythonMatrixProbe = [
    "import json, sys",
    "import tools.music.material_intake.schema_contract as contract",
    "matrix = json.load(sys.stdin)",
    "schema = matrix['schema']",
    "contract._assert_supported_schema(schema, '$')",
    "instances = {}",
    "for case in matrix['instances']:",
    "    try:",
    "        contract._validate(case['value'], schema, schema, '$', None)",
    "    except contract.ContractValidationError:",
    "        instances[case['id']] = False",
    "    else:",
    "        instances[case['id']] = True",
    "malformed_rejected = {}",
    "for case in matrix['malformed_schemas']:",
    "    try:",
    "        contract._assert_supported_schema(case['schema'], '$')",
    "    except contract.ContractValidationError:",
    "        malformed_rejected[case['id']] = True",
    "    else:",
    "        malformed_rejected[case['id']] = False",
    "print(json.dumps({'instances': instances, 'malformed_rejected': malformed_rejected}, sort_keys=True))"
  ].join("\n");
  const pythonObserved = JSON.parse(execFileSync("python", ["-c", pythonMatrixProbe], {
    cwd: root,
    input: JSON.stringify(matrix),
    stdio: ["pipe", "pipe", "pipe"]
  }).toString("utf8"));
  assert.deepEqual(pythonObserved.instances, ajvObserved);
  assert.deepEqual(pythonObserved.malformed_rejected, ajvMalformedRejected);
});
