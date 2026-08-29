import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson } from "../../tools/jobs/generation-job-ledger.mjs";
import { SA3_TARGET_CONTRACT } from "../../tools/sfx/sa3-target.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const schemaPath = resolve(root, "schemas/sfx/sfx-provider-planning-profile.v1.schema.json");
const fixturePath = resolve(root, "tests/fixtures/sfx/stable-audio-3-small-sfx-planning-profile.v1.json");
const productionProfilePath = resolve(root, "schemas/sfx/profiles/stable-audio-3-small-sfx-planning-profile.v1.json");

async function load() {
  const [schema, profile, fixture] = await Promise.all([
    readFile(schemaPath, "utf8").then(JSON.parse),
    readFile(productionProfilePath, "utf8").then(JSON.parse),
    readFile(fixturePath, "utf8").then(JSON.parse),
  ]);
  assert.deepEqual(profile, fixture);
  return { schema, profile };
}

test("Batch 2 frozen SA3 planning profile is strict and matches the migration oracle", async () => {
  const { schema, profile } = await load();
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  assert.equal(validate(profile), true, JSON.stringify(validate.errors));
  assert.equal(profile.provider_id, "sfx.candidate.stable_audio_3_small_sfx");
  assert.equal(profile.prompt_adapter_id, SA3_TARGET_CONTRACT.prompt_adapter_id);
  assert.equal(profile.model.revision, SA3_TARGET_CONTRACT.modelpack.model_revision);
  assert.equal(profile.model.model_artifact_sha256, SA3_TARGET_CONTRACT.modelpack.model_sha256);
  assert.equal(profile.model.approved_manifest_sha256, null);
  assert.equal(profile.runtime.code_revision, SA3_TARGET_CONTRACT.modelpack.code_commit);
  assert.equal(profile.runtime.steps, 8);
  assert.equal(profile.runtime.cfg_milli, 1000);
  assert.equal(profile.runtime.network, "disabled");
  assert.equal(profile.runtime.implicit_fallback, false);
  assert.equal(profile.prompt.negative_prompt, "unsupported_no_effect");
  assert.deepEqual(profile.category_routes.map(({ category }) => category), [
    "ui", "action", "skill", "weapon", "impact", "foley", "ambience",
  ]);
  assert.ok(profile.category_routes.every(({ status }) => status !== "source_development_qualified"));
  const digest = createHash("sha256").update(canonicalJson(profile), "utf8").digest("hex");
  assert.equal(digest, "04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2");
});

test("Batch 2 negative prompt reaches the actual Python generate-call AST as None", async () => {
  const [applicationSource, workerSource] = await Promise.all([
    readFile(resolve(root, "crates/application/src/generation.rs"), "utf8"),
    readFile(resolve(root, "workers/sfx/worker.py"), "utf8"),
  ]);
  assert.match(applicationSource, /negative prompt; the Python worker converts it to `None`/);
  assert.match(workerSource, /negative_prompt=parameters\["negative_prompt"\] or None/);
  const workerPath = resolve(root, "workers/sfx/worker.py");
  const runtimeSpy = String.raw`
import ast
import pathlib
import sys

source = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
tree = ast.parse(source, filename=sys.argv[1])
calls = [
    node for node in ast.walk(tree)
    if isinstance(node, ast.Call)
    and isinstance(node.func, ast.Attribute)
    and node.func.attr == "generate"
    and any(keyword.arg == "negative_prompt" for keyword in node.keywords)
]
assert len(calls) == 1, f"expected one model generate call, got {len(calls)}"
expression = ast.fix_missing_locations(ast.Expression(body=calls[0]))
compiled = compile(expression, sys.argv[1], "eval")

class SpyWrapper:
    def __init__(self):
        self.calls = []

    def generate(self, **kwargs):
        self.calls.append(kwargs)
        return kwargs

wrapper = SpyWrapper()
parameters = {
    "prompt": "fixture",
    "negative_prompt": "",
    "duration_seconds": 0.9,
    "seed": 7,
    "steps": 8,
    "cfg_scale": 1.0,
}
observed = eval(compiled, {"wrapper": wrapper, "parameters": parameters})
assert observed["negative_prompt"] is None
assert wrapper.calls[0]["negative_prompt"] is None
parameters["negative_prompt"] = "non-empty-control"
observed = eval(compiled, {"wrapper": wrapper, "parameters": parameters})
assert observed["negative_prompt"] == "non-empty-control"
`;
  const result = spawnSync("python", ["-c", runtimeSpy, workerPath], {
    cwd: root,
    encoding: "utf8",
    windowsHide: true,
  });
  assert.equal(result.status, 0, result.stderr || result.stdout);
});

test("Batch 2 profile rejects qualification, network, fallback, no-op negative and runtime knob tampering", async () => {
  const { schema, profile } = await load();
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  for (const mutate of [
    (value) => { value.category_routes[0].status = "source_development_qualified"; },
    (value) => { value.category_routes[0].qualification_report_id = "forged"; },
    (value) => { value.runtime.network = "enabled"; },
    (value) => { value.runtime.implicit_fallback = true; },
    (value) => { value.prompt.negative_prompt = "supported"; },
    (value) => { value.runtime.steps = 50; },
    (value) => { value.runtime.cfg_milli = 6000; },
    (value) => { value.model.approved_manifest_sha256 = value.model.model_artifact_sha256; },
    (value) => { value.seed = 7; },
  ]) {
    const changed = structuredClone(profile);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});

test("Batch 2 profile schema enforces the same seven ordered category routes as Rust", async () => {
  const { schema, profile } = await load();
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const cases = [
    (value) => { value.category_routes = Array.from({ length: 7 }, () => ({ category: "ui", status: "diagnostic_only" })); },
    (value) => { value.category_routes.splice(3, 1); },
    (value) => { [value.category_routes[0], value.category_routes[1]] = [value.category_routes[1], value.category_routes[0]]; },
    (value) => { value.category_routes[0].category = null; },
    (value) => { value.category_routes[0].category = 1; },
    (value) => { value.category_routes[0].unknown = "forbidden"; },
  ];
  for (const mutate of cases) {
    const changed = structuredClone(profile);
    mutate(changed);
    assert.equal(validate(changed), false, JSON.stringify(changed));
  }
});

test("Batch 2 public request remains provider-neutral", async () => {
  const requestSchema = JSON.parse(await readFile(resolve(root, "schemas/sfx/sfx-production-request.v1.schema.json"), "utf8"));
  const intentSchema = JSON.parse(await readFile(resolve(root, "schemas/sfx/sfx-production-intent.v1.schema.json"), "utf8"));
  const request = JSON.parse(await readFile(resolve(root, "tests/fixtures/sfx/sfx-production-request.valid.v1.json"), "utf8"));
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  ajv.addSchema(intentSchema);
  const validate = ajv.compile(requestSchema);
  assert.equal(validate(request), true, JSON.stringify(validate.errors));
  for (const [field, value] of [
    ["seed", 1], ["steps", 8], ["cfg", 1], ["provider", "sa3"],
    ["model", "stable-audio"], ["negative_prompt", "noise"],
  ]) {
    assert.equal(validate({ ...request, [field]: value }), false, field);
  }
});
