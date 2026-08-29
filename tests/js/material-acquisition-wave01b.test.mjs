import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { access, readFile, readdir } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const schemaDirectory = resolve(root, "schemas/music");
const manifestPath = resolve(root, "workers/instrument-render/intake/material-archive-subset-wave-01b.v1.json");
const proposalDirectory = resolve(root, "workers/instrument-render/intake/wave-01b-subset-proposals");

const readJson = async (path) => JSON.parse(await readFile(path, "utf8"));
const sha256 = (value) => createHash("sha256").update(value, "utf8").digest("hex");

const nonClaims = [
  "This proposal is not an acquisition, promotion, or registry update.",
  "This proposal is not a final license or redistribution approval.",
  "This proposal does not establish sfizz compatibility or runtime admission.",
  "This proposal does not establish audio quality, role fulfillment, or style readiness.",
  "This proposal does not mark the source acquired, compatible, role-ready, product-ready, or ready.",
  "This proposal does not replace independent legal review or listening review."
];

const tinyProposal = () => ({
  schema_version: 1,
  proposal_id: "wave01b.virtuosity-drums.aaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbb",
  wave: {
    wave_id: "pop-arrangement-wave01b-safe-archive-subset-v1",
    wave01a_manifest_sha256: "1".repeat(64),
    wave01b_manifest_sha256: "2".repeat(64)
  },
  source: {
    source_id: "virtuosity-drums",
    archive_sha256: "a".repeat(64),
    archive_bytes: 42,
    wave01a_proposal_file: "virtuosity-drums--aaaaaaaaaaaaaaaa--bbbbbbbbbbbbbbbb.v1.json",
    wave01a_proposal_sha256: "3".repeat(64)
  },
  inspector: { version: "wave01b-safe-archive-inspector-repair03-v4", limits_version: "wave01b-archive-limits-repair03-v4" },
  registry: {
    registry_id: "pop-arrangement-batch4a-v1",
    canonical_sha256: "4".repeat(64),
    source_entry_sha256: "5".repeat(64),
    acquisition_state: "not_acquired",
    readiness: "inspection_only",
    pins_present: false
  },
  central_directory: {
    entry_count: 3,
    non_directory_entry_count: 3,
    directory_entry_count: 0,
    accepted_non_directory_entry_count: 3,
    accepted_directory_entry_count: 0,
    rejected_entry_count: 0,
    rejected_entries: [],
    compressed_bytes: 40,
    unpacked_bytes: 100,
    max_depth: 3
  },
  validated_directory_metadata: [],
  root_layout: {
    layout_schema_version: "archive-root-layout-v1",
    layout_kind: "single_directory_root",
    root_directory: "Tiny",
    top_level_components: ["Tiny"],
    components: [{ name: "Tiny", kind: "directory_prefix" }],
    canonical_sha256: "a".repeat(64)
  },
  license_evidence: {
    status: "requires_independent_review",
    archive_path: "Tiny/LICENSE.txt",
    entry_sha256: "6".repeat(64),
    text_sha256: "6".repeat(64),
    bytes: 42,
    detected_spdx: "CC0-1.0",
    cc0_text_evidence: "matched_required_terms_not_a_legal_approval",
    readme_path: null,
    readme_entry_sha256: null,
    readme_bytes: null,
    obligation_summary: "cc0_text_detected_requires_independent_review",
    blockers: []
  },
  entry_classifications: [
    { central_index: 0, relative_path: "Tiny/LICENSE.txt", category: "legal_metadata", suffix: ".txt", compressed_bytes: 10, bytes: 42, sha256: "6".repeat(64), reference_state: null },
    { central_index: 1, relative_path: "Tiny/Samples/Kick.wav", category: "runtime_candidate", suffix: ".wav", compressed_bytes: 12, bytes: 40, sha256: "7".repeat(64), reference_state: "referenced" },
    { central_index: 2, relative_path: "Tiny/main.sfz", category: "runtime_candidate", suffix: ".sfz", compressed_bytes: 18, bytes: 18, sha256: "8".repeat(64), reference_state: null }
  ],
  runtime_candidates: [
    { relative_path: "Tiny/Samples/Kick.wav", kind: "wav", bytes: 40, sha256: "7".repeat(64), reference_state: "referenced" },
    { relative_path: "Tiny/main.sfz", kind: "sfz", bytes: 18, sha256: "8".repeat(64), reference_state: null }
  ],
  sfz_closure: {
    status: "complete",
    root_patch_count: 1,
    patches: [{ sfz_path: "Tiny/main.sfz", is_root_patch: true, region_count: 1, sample_reference_count: 1, include_targets: [], sample_paths: ["Tiny/Samples/Kick.wav"] }],
    references: [{ source_sfz: "Tiny/main.sfz", source_line: 1, reference_kind: "sample", requested: "Samples/Kick.wav", resolved_path: "Tiny/Samples/Kick.wav", target_category: "runtime_candidate", target_entry_sha256: "7".repeat(64), target_entry_bytes: 40, target_runtime_format: "wav", parser_verification: "validated_wav", state: "resolved" }],
    raw_non_wav_reference_evidence: [],
    static_include_contexts: [],
    non_wav_evidence: { parser_verified_count: 0, raw_unverified_count: 0, total_count: 0, canonical_sha256: sha256("[]") },
    blockers: []
  },
  excluded_ancillary: { xml: [], png: [], pdf: [], kontakt: [] },
  unsupported_runtime_dependencies: [],
  forbidden_blockers: [],
  canonical_runtime_subset: { subset_schema_version: "runtime-subset-v1", entry_count: 2, sha256: "9".repeat(64) },
  status: "requires_independent_review",
  next_step: "independent_review",
  non_claims: [...nonClaims]
});

const rawEvidenceProposal = () => {
  const proposal = tinyProposal();
  const evidence = {
    source_sfz: "Tiny/main.sfz",
    source_entry_sha256: "8".repeat(64),
    source_line: 1,
    target_path: "Tiny/Samples/Bass.flac",
    verification: "raw_unverified_non_wav",
    requested: "Samples/Bass.flac",
    context_root_sfzs: ["Tiny/main.sfz"]
  };
  proposal.central_directory.entry_count = 4;
  proposal.central_directory.non_directory_entry_count = 4;
  proposal.central_directory.accepted_non_directory_entry_count = 4;
  proposal.entry_classifications.push({
    central_index: 3,
    relative_path: "Tiny/Samples/Bass.flac",
    category: "unsupported_runtime_dependency",
    suffix: ".flac",
    compressed_bytes: 1,
    bytes: 1,
    sha256: "a".repeat(64),
    reference_state: "referenced"
  });
  proposal.sfz_closure.raw_non_wav_reference_evidence = [structuredClone(evidence)];
  proposal.sfz_closure.static_include_contexts = [{
    context_root_sfz: "Tiny/main.sfz",
    fixed_base: "Tiny",
    reachable_sfzs: ["Tiny/main.sfz"],
    include_edges: []
  }];
  proposal.sfz_closure.non_wav_evidence = {
    parser_verified_count: 0,
    raw_unverified_count: 1,
    total_count: 1,
    canonical_sha256: "b".repeat(64)
  };
  proposal.unsupported_runtime_dependencies = [{
    relative_path: "Tiny/Samples/Bass.flac",
    bytes: 1,
    sha256: "a".repeat(64),
    kind: "flac",
    referenced_by: ["Tiny/main.sfz"],
    reference_evidence: [structuredClone(evidence)]
  }];
  proposal.canonical_runtime_subset = null;
  proposal.status = "blocked_runtime_dependency";
  proposal.next_step = "flac_parser_required";
  return proposal;
};

test("Wave 01B frozen manifest and strict subset proposal schema reject unknown and conditional bypasses", async () => {
  const [manifestSchema, proposalSchema, manifest] = await Promise.all([
    readJson(resolve(schemaDirectory, "material-archive-subset-wave-manifest.v1.schema.json")),
    readJson(resolve(schemaDirectory, "material-archive-subset-proposal.v1.schema.json")),
    readJson(manifestPath)
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validateManifest = ajv.compile(manifestSchema);
  const validateProposal = ajv.compile(proposalSchema);
  assert.equal(validateManifest(manifest), true, ajv.errorsText(validateManifest.errors));
  assert.deepEqual(manifest.sources.map((item) => item.source_id), [
    "virtuosity-drums", "swirly-drums", "growlybass", "swagbass", "dsmolken-double-bass", "emilyguitar"
  ]);
  assert.deepEqual(manifest.sources.map((item) => item.archive_bytes), [1227151376, 868594745, 167454256, 144579232, 265232156, 103484350]);
  const valid = tinyProposal();
  assert.equal(validateProposal(valid), true, ajv.errorsText(validateProposal.errors));
  for (const mutate of [
    (value) => { value.unknown = true; },
    (value) => { value.status = "blocked_archive"; },
    (value) => { value.canonical_runtime_subset = null; },
    (value) => { value.central_directory.entry_count = 100001; },
    (value) => { delete value.central_directory.accepted_non_directory_entry_count; },
    (value) => { delete value.central_directory.rejected_entries; },
    (value) => { value.sfz_closure.references[0].source_line = 0; },
    (value) => { delete value.sfz_closure.raw_non_wav_reference_evidence; },
    (value) => { delete value.sfz_closure.static_include_contexts; },
    (value) => { value.runtime_candidates[0].kind = "flac"; },
    (value) => { value.source.archive_sha256 = "not-a-sha"; }
  ]) {
    const candidate = structuredClone(valid);
    mutate(candidate);
    assert.equal(validateProposal(candidate), false, ajv.errorsText(validateProposal.errors));
  }
  const acceptedMax = proposalSchema.properties.entry_classifications.maxItems;
  const rejectedMax = proposalSchema.$defs.centralDirectory.properties.rejected_entries.maxItems;
  const rawEvidenceMax = proposalSchema.$defs.sfzClosure.properties.raw_non_wav_reference_evidence.maxItems;
  const staticContextMax = proposalSchema.$defs.sfzClosure.properties.static_include_contexts.maxItems;
  const reachableMax = proposalSchema.$defs.staticIncludeContext.properties.reachable_sfzs.maxItems;
  const staticEdgeMax = proposalSchema.$defs.staticIncludeContext.properties.include_edges.maxItems;
  const contextRootsMax = proposalSchema.$defs.nonWavReferenceEvidence.properties.context_root_sfzs.maxItems;
  assert.equal(acceptedMax, 100000);
  assert.equal(rejectedMax, 100000);
  assert.equal(rawEvidenceMax, 100000);
  assert.equal(staticContextMax, 100000);
  assert.equal(reachableMax, 100000);
  assert.equal(staticEdgeMax, 100000);
  assert.equal(contextRootsMax, 4096);
  for (const maximum of [acceptedMax, rejectedMax, rawEvidenceMax, staticContextMax, reachableMax, staticEdgeMax, contextRootsMax]) {
    const validateArrayBound = ajv.compile({ type: "array", maxItems: maximum });
    assert.equal(validateArrayBound(new Array(maximum)), true);
    assert.equal(validateArrayBound(new Array(maximum + 1)), false);
  }
  const raw = rawEvidenceProposal();
  assert.equal(validateProposal(raw), true, ajv.errorsText(validateProposal.errors));
  for (const mutate of [
    (value) => { delete value.sfz_closure.raw_non_wav_reference_evidence[0].requested; },
    (value) => { delete value.sfz_closure.raw_non_wav_reference_evidence[0].context_root_sfzs; },
    (value) => { value.sfz_closure.raw_non_wav_reference_evidence[0].context_root_sfzs = []; },
    (value) => { value.sfz_closure.raw_non_wav_reference_evidence[0].verification = "parser_verified_non_wav"; },
    (value) => { delete value.sfz_closure.static_include_contexts[0].fixed_base; },
    (value) => { value.sfz_closure.static_include_contexts[0].reachable_sfzs = []; },
    (value) => { value.sfz_closure.static_include_contexts[0].unknown = true; }
  ]) {
    const candidate = structuredClone(raw);
    mutate(candidate);
    assert.equal(validateProposal(candidate), false, ajv.errorsText(validateProposal.errors));
  }
  const mixedRoot = structuredClone(valid);
  mixedRoot.root_layout.layout_kind = "multi_component_root";
  mixedRoot.root_layout.root_directory = null;
  mixedRoot.root_layout.components = [{ name: "Tiny", kind: "mixed" }];
  assert.equal(validateProposal(mixedRoot), true, ajv.errorsText(validateProposal.errors));
  mixedRoot.root_layout.components[0].kind = "file_and_directory";
  assert.equal(validateProposal(mixedRoot), false, ajv.errorsText(validateProposal.errors));

  for (const [status, nextStep] of [
    ["blocked_archive", "remain_blocked"],
    ["blocked_license", "license_review_required"],
    ["blocked_sfz_closure", "sfz_contract_required"],
    ["blocked_runtime_dependency", "flac_parser_required"],
    ["blocked_runtime_dependency", "sfz_contract_required"]
  ]) {
    const blocked = structuredClone(valid);
    blocked.status = status;
    blocked.next_step = nextStep;
    blocked.canonical_runtime_subset = null;
    assert.equal(validateProposal(blocked), true, `${status}/${nextStep}: ${ajv.errorsText(validateProposal.errors)}`);
  }
  for (const [status, nextStep] of [
    ["blocked_archive", "license_review_required"],
    ["blocked_license", "sfz_contract_required"],
    ["blocked_sfz_closure", "remain_blocked"],
    ["requires_independent_review", "flac_parser_required"]
  ]) {
    const invalidPair = structuredClone(valid);
    invalidPair.status = status;
    invalidPair.next_step = nextStep;
    invalidPair.canonical_runtime_subset = status === "requires_independent_review"
      ? structuredClone(valid.canonical_runtime_subset)
      : null;
    assert.equal(validateProposal(invalidPair), false, `${status}/${nextStep}`);
  }
  const parserEvidenceWithRawOnlyFields = structuredClone(raw);
  parserEvidenceWithRawOnlyFields.unsupported_runtime_dependencies[0].reference_evidence[0].verification = "parser_verified_non_wav";
  assert.equal(validateProposal(parserEvidenceWithRawOnlyFields), false, ajv.errorsText(validateProposal.errors));
  const rootsAtMax = structuredClone(raw);
  rootsAtMax.sfz_closure.raw_non_wav_reference_evidence[0].context_root_sfzs = Array.from(
    { length: contextRootsMax },
    (_, index) => `Tiny/root-${index}.sfz`
  );
  assert.equal(validateProposal(rootsAtMax), true, ajv.errorsText(validateProposal.errors));
  rootsAtMax.sfz_closure.raw_non_wav_reference_evidence[0].context_root_sfzs.push("Tiny/root-overflow.sfz");
  assert.equal(validateProposal(rootsAtMax), false, ajv.errorsText(validateProposal.errors));
  const contextWithEdge = structuredClone(raw);
  contextWithEdge.sfz_closure.static_include_contexts[0].reachable_sfzs.push("Tiny/child.sfz");
  contextWithEdge.sfz_closure.static_include_contexts[0].include_edges.push({
    source_sfz: "Tiny/main.sfz",
    source_line: 1,
    requested: "child.sfz",
    target_sfz: "Tiny/child.sfz"
  });
  assert.equal(validateProposal(contextWithEdge), true, ajv.errorsText(validateProposal.errors));
  for (const mutate of [
    (value) => { delete value.sfz_closure.static_include_contexts[0].include_edges[0].requested; },
    (value) => { value.sfz_closure.static_include_contexts[0].include_edges[0].source_line = 0; },
    (value) => { value.sfz_closure.static_include_contexts[0].include_edges[0].unknown = true; }
  ]) {
    const candidate = structuredClone(contextWithEdge);
    mutate(candidate);
    assert.equal(validateProposal(candidate), false, ajv.errorsText(validateProposal.errors));
  }
  const sidecar = structuredClone(valid);
  sidecar.excluded_ancillary.gui_sidecar_txt = [{ relative_path: "Resources/pictures/panel.txt", bytes: 1, sha256: "a".repeat(64) }];
  sidecar.excluded_ancillary.unpaired_gui_sidecar_count = 0;
  assert.equal(validateProposal(sidecar), true, ajv.errorsText(validateProposal.errors));
  for (const mutate of [
    (value) => { value.excluded_ancillary.gui_sidecar_txt = []; value.excluded_ancillary.unpaired_gui_sidecar_count = 0; },
    (value) => { value.excluded_ancillary.gui_sidecar_txt = [{ relative_path: "Resources/pictures/panel.txt", bytes: 1, sha256: "a".repeat(64) }]; },
    (value) => { value.excluded_ancillary.unpaired_gui_sidecar_count = 0; },
    (value) => { value.excluded_ancillary.gui_sidecar_txt = [{ relative_path: "Resources/pictures/panel.txt", bytes: 1, sha256: "a".repeat(64) }, { relative_path: "Resources/pictures/panel.txt", bytes: 1, sha256: "a".repeat(64) }]; value.excluded_ancillary.unpaired_gui_sidecar_count = 0; },
    (value) => { value.excluded_ancillary.gui_sidecar_txt = [{ relative_path: "Resources/pictures/panel.txt", bytes: 1, sha256: "a".repeat(64) }]; value.excluded_ancillary.unpaired_gui_sidecar_count = 100001; }
  ]) {
    const candidate = structuredClone(valid);
    mutate(candidate);
    assert.equal(validateProposal(candidate), false, ajv.errorsText(validateProposal.errors));
  }
});

test("Wave 01B checked-in proposals, when generated, remain strict subset proposals with no raw path or ready claim", async () => {
  try {
    await access(proposalDirectory);
  } catch {
    // Tiny fixtures run before the deliberate six-ZIP read-only inspection.
    return;
  }
  const proposalSchema = await readJson(resolve(schemaDirectory, "material-archive-subset-proposal.v1.schema.json"));
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validate = ajv.compile(proposalSchema);
  const directoryNames = (await readdir(proposalDirectory)).sort();
  assert.equal(directoryNames.filter((name) => name === "README.md").length, 1);
  const readme = await readFile(resolve(proposalDirectory, "README.md"));
  assert.equal(readme.length, 3059);
  assert.equal(createHash("sha256").update(readme).digest("hex"), "1866a2676f9f1fac72a362817b4543b2293b83519bdf4f7fabd6c2aa35cacb6a");
  const names = directoryNames.filter((name) => name.endsWith(".v1.json"));
  assert.equal(names.length, 6);
  for (const name of names) {
    const raw = await readFile(resolve(proposalDirectory, name), "utf8");
    const proposal = JSON.parse(raw);
    assert.equal(validate(proposal), true, `${name}: ${ajv.errorsText(validate.errors)}`);
    assert.equal(proposal.status.includes("ready"), false);
    assert.equal(proposal.non_claims.some((item) => item.includes("product-ready")), true);
    assert.equal(raw.includes("\\\\"), false, name);
    assert.equal(raw.includes(":" + "//"), false, name);
    assert.equal(sha256(raw).length, 64);
  }
});
