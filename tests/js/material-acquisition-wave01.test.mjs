import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, readdir } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const schemaDirectory = resolve(root, "schemas/music");
const manifestPath = resolve(root, "workers/instrument-render/intake/material-acquisition-wave-01.v1.json");
const registryPath = resolve(root, "workers/instrument-render/intake/material-source-registry.v1.json");
const proposalDirectory = resolve(root, "workers/instrument-render/intake/wave-01-proposals");

const readJson = async (path) => JSON.parse(await readFile(path, "utf8"));

test("Wave 01 manifest and pin-proposal schemas are strict and preserve the six unacquired registry candidates", async () => {
  const [manifestSchema, proposalSchema, manifest, registry] = await Promise.all([
    readJson(resolve(schemaDirectory, "material-acquisition-wave-manifest.v1.schema.json")),
    readJson(resolve(schemaDirectory, "material-acquisition-pin-proposal.v1.schema.json")),
    readJson(manifestPath),
    readJson(registryPath)
  ]);
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validateManifest = ajv.compile(manifestSchema);
  const validateProposal = ajv.compile(proposalSchema);
  assert.equal(validateManifest(manifest), true, ajv.errorsText(validateManifest.errors));
  assert.deepEqual(manifest.sources.map((item) => item.source_id), [
    "virtuosity-drums", "swirly-drums", "growlybass", "swagbass", "dsmolken-double-bass", "emilyguitar"
  ]);
  assert.equal(new Set(manifest.sources.map((item) => item.source_id)).size, 6);
  for (const source of registry.sources) {
    assert.equal(source.acquisition_state, "not_acquired");
    assert.equal(source.readiness, "inspection_only");
    assert.equal(source.acquisition_policy.enabled, false);
    assert.equal(source.expected_archive_sha256, null);
    assert.equal(source.expected_archive_bytes, null);
  }

  const reviewable = {
    schema_version: 1,
    proposal_id: "wave01.virtuosity-drums.aaaaaaaaaaaaaaaa",
    wave_id: "pop-arrangement-wave01-cc0-github-release-v1",
    source_id: "virtuosity-drums",
    status: "requires_independent_review",
    observed_at: "2026-08-10T12:00:00Z",
    registry: { registry_id: "pop-arrangement-batch4a-v1", entry_sha256: "b".repeat(64), acquisition_state: "not_acquired", readiness: "inspection_only", pins_present: false },
    frozen_source: { owner: "sfzinstruments", repository: "virtuosity_drums", release_tag: "v0.925", commit_short_prefix: "9f04cf9", resolved_commit_sha: "9f04cf9" + "a".repeat(33), expected_asset_name: "Tiny-Package.zip" },
    release: {
      release_id: 1,
      published_at: "2024-01-02T03:04:05Z",
      asset_id: 2,
      asset_name: "Tiny-Package.zip",
      asset_size: 42,
      asset_content_type: "application/zip",
      initial_url: { scheme: "https", host: "github.com", path: "/sfzinstruments/virtuosity_drums/releases/download/v0.925/Tiny-Package.zip", exact_url_sha256: "c".repeat(64), query_present: false },
      redirect_chain: [
        { scheme: "https", host: "github.com", path: "/sfzinstruments/virtuosity_drums/releases/download/v0.925/Tiny-Package.zip", exact_url_sha256: "c".repeat(64), query_present: false },
        { scheme: "https", host: "release-assets.githubusercontent.com", path: "/github-production-release-asset/123/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee", exact_url_sha256: "e".repeat(64), query_present: true }
      ],
      final_url: { scheme: "https", host: "release-assets.githubusercontent.com", path: "/github-production-release-asset/123/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee", exact_url_sha256: "e".repeat(64), query_present: true },
      etag: null,
      last_modified: null
    },
    archive: { sha256: "a".repeat(64), bytes: 42, quarantine_locator: `virtuosity-drums/${"a".repeat(64)}.zip`, partial_policy: "retain-unresumable-partials-v1", content_type: "application/zip", content_length_verified: true },
    inspection: {
      entry_count: 3,
      compressed_bytes: 40,
      unpacked_bytes: 100,
      root_directory: "TinyPack",
      checks: { path: "passed", link_and_special_file: "passed", lfs_pointer: "passed", extensions: "passed", resource_limits: "passed" },
      license: { archive_path: "TinyPack/LICENSE.txt", text_sha256: "d".repeat(64), utf8_status: "strict_utf8_within_limit", bytes: 42, cc0_text_evidence: "matched_required_terms_not_a_legal_approval" },
      sfz_file_count: 1,
      sample_file_count: 1
    },
    non_claims: [
      "Not a final license approval.",
      "Not a runtime approval.",
      "Not an audio quality approval.",
      "Not an acquired or ready state.",
      "Not a human review substitute."
    ]
  };
  const canonicalInitialUrl = "https://github.com/sfzinstruments/virtuosity_drums/releases/download/v0.925/Tiny-Package.zip";
  const canonicalInitialHash = createHash("sha256").update(canonicalInitialUrl, "utf8").digest("hex");
  reviewable.release.initial_url.exact_url_sha256 = canonicalInitialHash;
  reviewable.release.redirect_chain[0].exact_url_sha256 = canonicalInitialHash;
  assert.equal(validateProposal(reviewable), true, ajv.errorsText(validateProposal.errors));
  for (const mutate of [
    (item) => { item.release.final_url.host = "Release-Assets.GitHubusercontent.com"; },
    (item) => { item.release.final_url.host = "release-assets.githubusercontent.com:443"; },
    (item) => { item.release.final_url.path = "/wrong-prefix/123/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"; },
    (item) => { item.release.final_url.path = "/github-production-release-asset/abc/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"; },
    (item) => { item.release.final_url.path = "/github-production-release-asset/123/AAAAAAAA-bbbb-cccc-dddd-eeeeeeeeeeee"; },
    (item) => { item.release.final_url.query_present = false; },
    (item) => { item.release.redirect_chain = []; },
    (item) => { item.release.redirect_chain = [item.release.initial_url]; },
    (item) => { item.release.redirect_chain.push(structuredClone(item.release.final_url)); },
    (item) => { item.release.redirect_chain.reverse(); }
  ]) {
    const invalidReleaseUrl = structuredClone(reviewable);
    mutate(invalidReleaseUrl);
    assert.equal(validateProposal(invalidReleaseUrl), false);
  }
  const unknown = structuredClone(reviewable);
  unknown.unexpected = true;
  assert.equal(validateProposal(unknown), false);
  const missingCommit = structuredClone(reviewable);
  delete missingCommit.frozen_source.resolved_commit_sha;
  assert.equal(validateProposal(missingCommit), false);
  const reviewableWithBlock = structuredClone(reviewable);
  reviewableWithBlock.block_stage = "download";
  assert.equal(validateProposal(reviewableWithBlock), false);
  const blocked = structuredClone(reviewable);
  delete blocked.release;
  delete blocked.archive;
  delete blocked.inspection;
  delete blocked.frozen_source.resolved_commit_sha;
  blocked.status = "blocked";
  blocked.block_stage = "metadata";
  blocked.block_reasons = [{ code: "MATERIAL_WAVE01_METADATA_INVALID", field: "metadata.json" }];
  assert.equal(validateProposal(blocked), true, ajv.errorsText(validateProposal.errors));
  const fakePin = structuredClone(blocked);
  fakePin.status = "requires_independent_review";
  assert.equal(validateProposal(fakePin), false);
});

test("the six checked-in proposals preserve one canonical stable initial URL without raw signed query data", async () => {
  const proposalSchema = await readJson(resolve(schemaDirectory, "material-acquisition-pin-proposal.v1.schema.json"));
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validateProposal = ajv.compile(proposalSchema);
  const names = (await readdir(proposalDirectory)).filter((name) => name.endsWith(".v1.json")).sort();
  assert.equal(names.length, 6);
  const forbidden = ["sig=", "jwt=", "x-amz-", "temporary-signature=", "token=", "cookie="];
  for (const name of names) {
    const raw = await readFile(resolve(proposalDirectory, name), "utf8");
    const proposal = JSON.parse(raw);
    assert.equal(validateProposal(proposal), true, `${name}: ${ajv.errorsText(validateProposal.errors)}`);
    const frozen = proposal.frozen_source;
    const exact = `https://github.com/${frozen.owner}/${frozen.repository}/releases/download/${frozen.release_tag}/${frozen.expected_asset_name}`;
    const expected = {
      scheme: "https",
      host: "github.com",
      path: new URL(exact).pathname,
      exact_url_sha256: createHash("sha256").update(exact, "utf8").digest("hex"),
      query_present: false
    };
    assert.deepEqual(proposal.release.initial_url, expected, name);
    assert.deepEqual(proposal.release.redirect_chain[0], expected, name);
    assert.deepEqual(proposal.release.final_url, proposal.release.redirect_chain.at(-1), name);
    const lowered = raw.toLowerCase();
    assert.equal(forbidden.some((term) => lowered.includes(term)), false, name);
  }
});

test("the real Wave proposal schema freezes prefixItems order and exact chain length", async () => {
  const proposalSchema = await readJson(resolve(schemaDirectory, "material-acquisition-pin-proposal.v1.schema.json"));
  const ajv = new Ajv2020({ allErrors: true, strict: true, validateFormats: false });
  const validateProposal = ajv.compile(proposalSchema);
  const names = (await readdir(proposalDirectory)).filter((name) => name.endsWith(".v1.json")).sort();
  const proposal = await readJson(resolve(proposalDirectory, names[0]));
  const original = structuredClone(proposal.release.redirect_chain);
  const chains = [
    ["correct-two-item-order", original, true],
    ["zero-items", [], false],
    ["one-item", original.slice(0, 1), false],
    ["three-items", [...original, structuredClone(original[1])], false],
    ["reversed", [...original].reverse(), false]
  ];
  for (const [label, chain, expected] of chains) {
    const candidate = structuredClone(proposal);
    candidate.release.redirect_chain = chain;
    assert.equal(validateProposal(candidate), expected, `${label}: ${ajv.errorsText(validateProposal.errors)}`);
  }
});
