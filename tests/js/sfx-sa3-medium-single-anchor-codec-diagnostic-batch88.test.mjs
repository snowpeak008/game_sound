import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";
import vm from "node:vm";

const root = resolve(import.meta.dirname, "../..");
const output = resolve(root, "outputs/sfx-batch88/sa3-medium-single-anchor-codec-diagnostic-v1");
const packPath = resolve(output, "review-manifest.json");
const schemaPath = resolve(root, "schemas/sfx/model-generated-sfx-single-anchor-codec-review-pack.v1.schema.json");
const pagePath = resolve(root, "tools/sfx/sa3_medium_single_anchor_codec_review_batch88.html");

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const canonical = (value) => {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value !== null && typeof value === "object") {
    return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
  }
  return JSON.stringify(value);
};

function reviewContent(value) {
  return Object.fromEntries([
    "contract",
    "diagnosticManifestRawSha256",
    "diagnosticPackageId",
    "diagnosticPackageSha256",
    "scopeId",
    "anchorItemId",
    "playbackProtocol",
    "artifacts",
    "reviewFields",
    "authority",
  ].map((key) => [key, value[key]]));
}

test("Batch88 real review pack is strict and canonically bound", async () => {
  const schema = JSON.parse(await readFile(schemaPath, "utf8"));
  const pack = JSON.parse(await readFile(packPath, "utf8"));
  assert.equal(schema.additionalProperties, false);
  assert.deepEqual(Object.keys(pack).sort(), schema.required.slice().sort());
  const packageSha = sha(Buffer.from(canonical(reviewContent(pack)), "utf8"));
  assert.equal(pack.reviewPackageSha256, packageSha);
  assert.equal(pack.reviewPackageId, `sa3_codec_review_${packageSha.slice(0, 16)}`);
  assert.deepEqual(pack.artifacts.map((item) => item.role), [
    "source_original",
    "resample_only_control",
    "codec_reconstruction",
  ]);
  for (const item of pack.artifacts) {
    assert.equal(sha(await readFile(resolve(output, item.auditionFile))), item.auditionWavSha256);
  }
});

test("Batch88 page module parses and keeps manual replay semantics", async () => {
  const html = await readFile(pagePath, "utf8");
  const match = html.match(/<script type="module">([\s\S]*?)<\/script>/);
  assert.ok(match);
  new vm.SourceTextModule(match[1]);
  assert.match(html, /不要求播放 N 次/);
  assert.match(html, /window\.played\?\.size===3/);
  assert.match(html, /crypto\.subtle\.digest\('SHA-256'/);
});
