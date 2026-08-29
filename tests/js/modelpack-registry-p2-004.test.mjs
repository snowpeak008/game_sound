import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { mkdtemp, mkdir, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  installModelPackFromDirectory,
  loadModelPackRegistry,
  MODELPACK_CODES,
  probeModelPack,
  uninstallModelPack
} from "../../tools/modelpacks/modelpack-registry.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));
const readText = async (path) => readFile(resolve(root, path), "utf8");
const schema = await readJson("schemas/modelpack/modelpack.v1.schema.json");

function sha256Text(value) {
  return createHash("sha256").update(value, "utf8").digest("hex");
}

function approvedLicense() {
  return { identifier: "MIT", status: "approved", evidence_path: "LICENSES/rights.txt" };
}

async function writeFixturePack(baseDir, mutate = (manifest) => manifest) {
  const sourceDir = join(baseDir, `source-${randomUUID()}`);
  await mkdir(join(sourceDir, "runtime"), { recursive: true });
  await mkdir(join(sourceDir, "LICENSES"), { recursive: true });
  const worker = "print('offline worker fixture')\n";
  const rights = "fixture rights evidence\n";
  await writeFile(join(sourceDir, "runtime", "worker.py"), worker, "utf8");
  await writeFile(join(sourceDir, "LICENSES", "rights.txt"), rights, "utf8");
  const rightsLicense = approvedLicense();
  const manifest = mutate({
    schema_version: 1,
    pack_id: "fixture.planner",
    version: "1.0.0",
    tasks: ["brief-planning"],
    languages: ["zh-CN", "en-US"],
    source: "offline-fixture:P2-004",
    runtime: {
      kind: "python-3.11-worker",
      version: "3.11.15",
      entrypoint: "runtime/worker.py",
      protocol_version: 1
    },
    licenses: {
      code: rightsLicense,
      weights: rightsLicense,
      voices: rightsLicense,
      dependencies: rightsLicense,
      outputs: rightsLicense
    },
    minimum_hardware: { ram_mib: 1024, vram_mib: 0 },
    files: [
      {
        path: "runtime/worker.py",
        sha256: sha256Text(worker),
        size_bytes: Buffer.byteLength(worker),
        role: "worker-entrypoint"
      },
      {
        path: "LICENSES/rights.txt",
        sha256: sha256Text(rights),
        size_bytes: Buffer.byteLength(rights),
        role: "license"
      }
    ],
    known_limitations: [],
    security: { network: "none", install_scripts: "forbidden", write_scope: "job-staging-only" }
  });
  await writeFile(join(sourceDir, "modelpack.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  return { sourceDir, manifest };
}

test("P2-004 installs, probes and uninstalls an offline ModelPack registry entry", async () => {
  const temp = await mkdtemp(join(tmpdir(), "music-modelpack-p2-004-"));
  const registryRoot = join(temp, "registry");
  const { sourceDir, manifest } = await writeFixturePack(temp);

  const entry = await installModelPackFromDirectory({ schema, sourceDir, registryRoot });
  assert.equal(entry.ref, `${manifest.pack_id}@${manifest.version}`);
  assert.equal(entry.state, "installed");
  assert.equal(entry.install_dir, `packs/${manifest.pack_id}/${manifest.version}`);
  assert.match(entry.manifest_sha256, /^[a-f0-9]{64}$/u);

  const probe = await probeModelPack({
    registryRoot,
    pack_id: manifest.pack_id,
    version: manifest.version,
    task: "brief-planning",
    language: "zh-CN"
  });
  assert.equal(probe.ready, true);
  assert.equal(probe.code, "OK");
  assert.deepEqual(probe.tasks, ["brief-planning"]);

  const unavailable = await probeModelPack({
    registryRoot,
    pack_id: manifest.pack_id,
    version: manifest.version,
    task: "music",
    language: "zh-CN"
  });
  assert.equal(unavailable.ready, false);
  assert.equal(unavailable.code, MODELPACK_CODES.CAPABILITY_UNAVAILABLE);

  const uninstalled = await uninstallModelPack({ registryRoot, pack_id: manifest.pack_id, version: manifest.version });
  assert.equal(uninstalled.uninstalled, true);
  const registry = await loadModelPackRegistry(registryRoot);
  assert.equal(registry.packs[0].state, "uninstalled");
  assert.match(registry.packs[0].trash_dir, /^trash\//u);
});

test("P2-004 blocks tampered ModelPack files with a stable hash mismatch code", async () => {
  const temp = await mkdtemp(join(tmpdir(), "music-modelpack-p2-004-"));
  const registryRoot = join(temp, "registry");
  const { sourceDir } = await writeFixturePack(temp, (manifest) => {
    manifest.files[0].sha256 = "f".repeat(64);
    return manifest;
  });

  await assert.rejects(
    () => installModelPackFromDirectory({ schema, sourceDir, registryRoot }),
    (error) => error.code === MODELPACK_CODES.HASH_MISMATCH
  );
});

test("P2-004 blocks unknown licenses and gated packs before MG-002", async () => {
  const temp = await mkdtemp(join(tmpdir(), "music-modelpack-p2-004-"));
  const registryRoot = join(temp, "registry");
  const unknown = await writeFixturePack(temp, (manifest) => {
    manifest.licenses.weights = { ...manifest.licenses.weights, status: "unknown" };
    return manifest;
  });
  await assert.rejects(
    () => installModelPackFromDirectory({ schema, sourceDir: unknown.sourceDir, registryRoot }),
    (error) => error.code === MODELPACK_CODES.LICENSE_BLOCKED
  );

  const gated = await writeFixturePack(temp, (manifest) => {
    manifest.pack_id = "fixture.gated";
    manifest.source = "gated:stable-audio-open";
    return manifest;
  });
  await assert.rejects(
    () => installModelPackFromDirectory({ schema, sourceDir: gated.sourceDir, registryRoot }),
    (error) => error.code === MODELPACK_CODES.TERMS_REQUIRED
  );

  const accepted = await installModelPackFromDirectory({
    schema,
    sourceDir: gated.sourceDir,
    registryRoot,
    acceptanceRecord: {
      gate_id: "MG-002",
      accepted: true,
      pack_id: "fixture.gated",
      version: "1.0.0"
    }
  });
  assert.equal(accepted.ref, "fixture.gated@1.0.0");
});

test("P2-004 refuses to uninstall a ModelPack while it is leased by a job", async () => {
  const temp = await mkdtemp(join(tmpdir(), "music-modelpack-p2-004-"));
  const registryRoot = join(temp, "registry");
  const { sourceDir, manifest } = await writeFixturePack(temp);
  const entry = await installModelPackFromDirectory({ schema, sourceDir, registryRoot });

  await assert.rejects(
    () => uninstallModelPack({
      registryRoot,
      pack_id: manifest.pack_id,
      version: manifest.version,
      activeLeases: [entry.ref]
    }),
    (error) => error.code === MODELPACK_CODES.IN_USE
  );
});

test("P2-004 blocks symlink entries in directory ModelPack installs", async (t) => {
  const temp = await mkdtemp(join(tmpdir(), "music-modelpack-p2-004-"));
  const registryRoot = join(temp, "registry");
  const { sourceDir } = await writeFixturePack(temp);
  const externalTarget = join(temp, "outside-worker.py");
  await writeFile(externalTarget, "print('outside target')\n", "utf8");
  const workerPath = join(sourceDir, "runtime", "worker.py");
  await rm(workerPath);
  try {
    await symlink(externalTarget, workerPath, "file");
  } catch (error) {
    if (["EPERM", "EACCES", "ENOTSUP"].includes(error?.code)) {
      t.skip(`symlink creation is not available in this environment: ${error.code}`);
      return;
    }
    throw error;
  }

  await assert.rejects(
    () => installModelPackFromDirectory({ schema, sourceDir, registryRoot }),
    (error) => error.code === MODELPACK_CODES.LINK_BLOCKED
  );
});

test("P2-004 registry source does not execute install scripts or use network calls", async () => {
  const source = await readText("tools/modelpacks/modelpack-registry.mjs");
  assert.match(source, /\blstat\s*\(/u);
  assert.match(source, /MODELPACK_LINK_BLOCKED/u);
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
});
