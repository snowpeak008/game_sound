import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import Ajv2020 from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..", "..");
const schema = JSON.parse(
  await readFile(resolve(root, "schemas/modelpack/timbre-runtime.v1.schema.json"), "utf8"),
);
const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);

function binding({
  engine = "acestep-1.5",
  sourceRoot = "source",
  includeSourceRoot = engine === "acestep-1.5",
  applicationVersion = { minimum_inclusive: "1.0.0", maximum_exclusive: "2.0.0" },
} = {}) {
  const value = {
    schema_version: 1,
    pack_id: engine === "acestep-1.5" ? "acestep-1.5-music" : "stable-audio-3-small-sfx",
    pack_version: "1.0.0",
    engine,
    worker_protocol_version: 1,
    runtime_version: "fixture-runtime-1",
    application_version: applicationVersion,
    python_executable: "runtime/python.exe",
    worker_entrypoint: engine === "acestep-1.5" ? "workers/music_worker.py" : "workers/sfx_worker.py",
    model_root: "models",
  };
  if (engine === "stable-audio-3") value.model_variant = "small-sfx";
  if (includeSourceRoot) value.source_root = sourceRoot;
  return value;
}

function rawBindingWithNumericConstants(literal) {
  return JSON.parse(`{
    "schema_version": ${literal},
    "pack_id": "acestep-1.5-music",
    "pack_version": "1.0.0",
    "engine": "acestep-1.5",
    "worker_protocol_version": ${literal},
    "runtime_version": "fixture-runtime-1",
    "application_version": { "minimum_inclusive": "1.0.0", "maximum_exclusive": "2.0.0" },
    "python_executable": "runtime/python.exe",
    "worker_entrypoint": "workers/music_worker.py",
    "source_root": "source",
    "model_root": "models"
  }`);
}

test("Timbre runtime schema compiles in strict draft 2020-12 mode", () => {
  assert.equal(validate(binding()), true, JSON.stringify(validate.errors));
});

test("Timbre runtime schema treats numeric const 1 with JSON numeric semantics", () => {
  for (const literal of ["1", "1.0", "1e0"]) {
    assert.equal(validate(rawBindingWithNumericConstants(literal)), true, `${literal}: ${JSON.stringify(validate.errors)}`);
  }
});

test("Timbre runtime schema rejects out-of-contract semantic versions", () => {
  const nineteenDigits = "9".repeat(19);
  const twentyDigits = "1".repeat(20);
  for (const [version, expected] of [
    ["1.0.0", true],
    [`${nineteenDigits}.0.0`, true],
    [`${twentyDigits}.0.0`, false],
    ["+1.0.0", false],
    ["1..0", false],
    ["١.0.0", false],
    ["1.0.0.0", false],
  ]) {
    assert.equal(
      validate(binding({ applicationVersion: { minimum_inclusive: version, maximum_exclusive: "2.0.0" } })),
      expected,
      version,
    );
  }
});

test("Timbre runtime schema distinguishes source_root omission from explicit null", () => {
  assert.equal(validate(binding({ includeSourceRoot: false })), false, "music requires source_root");
  assert.equal(
    validate(binding({ engine: "stable-audio-3", includeSourceRoot: false })),
    true,
    JSON.stringify(validate.errors),
  );
  assert.equal(validate(binding({ sourceRoot: null })), false, "music source_root null is invalid");
  assert.equal(
    validate(binding({ engine: "stable-audio-3", includeSourceRoot: true, sourceRoot: null })),
    false,
    "SFX source_root must be absent, not null",
  );
  assert.equal(
    validate(binding({ engine: "moss-soundeffect-v2", includeSourceRoot: false })),
    true,
    JSON.stringify(validate.errors),
  );
  assert.equal(
    validate(binding({ engine: "moss-soundeffect-v2", includeSourceRoot: true })),
    false,
    "MOSS SFX source_root must be absent",
  );
});

test("Timbre runtime schema freezes the MOSS v2 engine discriminator", () => {
  assert.equal(
    validate(binding({ engine: "moss-soundeffect-v2", includeSourceRoot: false })),
    true,
    JSON.stringify(validate.errors),
  );
  for (const engine of ["MOSS-SoundEffect-v2", "moss_soundeffect_v2", "moss-soundeffect-v3", null]) {
    assert.equal(validate(binding({ engine, includeSourceRoot: false })), false, String(engine));
  }
});

test("Timbre runtime schema requires a strict Stable Audio 3 model variant", () => {
  for (const modelVariant of ["small-sfx", "medium"]) {
    const value = binding({ engine: "stable-audio-3", includeSourceRoot: false });
    value.model_variant = modelVariant;
    assert.equal(validate(value), true, `${modelVariant}: ${JSON.stringify(validate.errors)}`);
  }

  for (const modelVariant of [undefined, null, "small_sfx", "Medium", "large"]) {
    const value = binding({ engine: "stable-audio-3", includeSourceRoot: false });
    if (modelVariant === undefined) delete value.model_variant;
    else value.model_variant = modelVariant;
    assert.equal(validate(value), false, String(modelVariant));
  }

  for (const engine of ["acestep-1.5", "moss-soundeffect-v2"]) {
    const value = binding({ engine, includeSourceRoot: engine === "acestep-1.5" });
    value.model_variant = "medium";
    assert.equal(validate(value), false, `${engine} must reject Stable Audio model_variant`);
  }
});
