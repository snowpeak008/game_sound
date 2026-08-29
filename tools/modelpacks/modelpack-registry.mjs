import { createHash, randomUUID } from "node:crypto";
import {
  copyFile,
  lstat,
  mkdir,
  readFile,
  rename,
  writeFile
} from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";

import Ajv2020 from "ajv/dist/2020.js";

export const MODELPACK_CODES = Object.freeze({
  ALREADY_INSTALLED: "MODELPACK_ALREADY_INSTALLED",
  CAPABILITY_UNAVAILABLE: "CAPABILITY_UNAVAILABLE",
  HASH_MISMATCH: "MODELPACK_HASH_MISMATCH",
  IN_USE: "MODELPACK_IN_USE",
  LINK_BLOCKED: "MODELPACK_LINK_BLOCKED",
  LICENSE_BLOCKED: "MODELPACK_LICENSE_BLOCKED",
  MANIFEST_INVALID: "MODELPACK_MANIFEST_INVALID",
  PATH_TRAVERSAL_BLOCKED: "MODELPACK_PATH_TRAVERSAL_BLOCKED",
  TERMS_REQUIRED: "MODEL_TERMS_REQUIRED"
});

const registryFileName = "registry.v1.json";

export class ModelPackRegistryError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "ModelPackRegistryError";
    this.code = code;
    this.details = details;
  }
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

async function sha256File(path) {
  return sha256Bytes(await readFile(path));
}

function safeIdentifier(value) {
  return String(value).replace(/[^a-zA-Z0-9._-]/gu, "_");
}

function isWithin(root, candidate) {
  const rel = relative(root, candidate);
  return rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
}

function safeJoin(root, child, code = MODELPACK_CODES.PATH_TRAVERSAL_BLOCKED) {
  if (typeof child !== "string" || child.length === 0 || child.includes("\\") || isAbsolute(child)) {
    throw new ModelPackRegistryError(code, `unsafe ModelPack relative path: ${child}`);
  }
  const resolved = resolve(root, child);
  if (!isWithin(root, resolved)) throw new ModelPackRegistryError(code, `ModelPack path escapes root: ${child}`);
  return resolved;
}

function modelPackRef(packId, version) {
  return `${packId}@${version}`;
}

function compileManifestValidator(schema) {
  return new Ajv2020({ allErrors: true, strict: true }).compile(schema);
}

function classifySchemaFailure(errors = []) {
  if (errors.some((error) => error.instancePath.includes("/licenses"))) return MODELPACK_CODES.LICENSE_BLOCKED;
  if (errors.some((error) => /path|entrypoint|evidence_path/u.test(error.instancePath))) {
    return MODELPACK_CODES.PATH_TRAVERSAL_BLOCKED;
  }
  if (errors.some((error) => error.instancePath.includes("/security"))) return MODELPACK_CODES.MANIFEST_INVALID;
  return MODELPACK_CODES.MANIFEST_INVALID;
}

export function validateModelPackManifest(schema, manifest) {
  const validate = compileManifestValidator(schema);
  const valid = validate(manifest);
  if (valid) return { valid: true, errors: [] };
  const errors = (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`);
  return { valid: false, errors, code: classifySchemaFailure(validate.errors ?? []) };
}

function requiresTermsAcceptance(manifest) {
  return /^gated:/u.test(String(manifest.source ?? ""));
}

function assertTermsAccepted(manifest, acceptanceRecord) {
  if (!requiresTermsAcceptance(manifest)) return;
  if (
    !acceptanceRecord ||
    acceptanceRecord.gate_id !== "MG-002" ||
    acceptanceRecord.accepted !== true ||
    acceptanceRecord.pack_id !== manifest.pack_id ||
    acceptanceRecord.version !== manifest.version
  ) {
    throw new ModelPackRegistryError(
      MODELPACK_CODES.TERMS_REQUIRED,
      `ModelPack ${modelPackRef(manifest.pack_id, manifest.version)} requires MG-002 acceptance`
    );
  }
}

async function readManifest(sourceDir) {
  const manifestPath = safeJoin(sourceDir, "modelpack.json");
  const raw = await readFile(manifestPath, "utf8");
  return { manifest: JSON.parse(raw), manifest_sha256: sha256Bytes(raw) };
}

async function verifyManifestFiles(sourceDir, manifest) {
  const seen = new Set();
  const results = [];
  for (const file of manifest.files) {
    if (seen.has(file.path)) {
      throw new ModelPackRegistryError(MODELPACK_CODES.MANIFEST_INVALID, `duplicate ModelPack file path: ${file.path}`);
    }
    seen.add(file.path);
    const fullPath = safeJoin(sourceDir, file.path);
    const info = await lstat(fullPath);
    if (info.isSymbolicLink()) {
      throw new ModelPackRegistryError(MODELPACK_CODES.LINK_BLOCKED, `ModelPack entry is a link: ${file.path}`);
    }
    if (!info.isFile()) {
      throw new ModelPackRegistryError(MODELPACK_CODES.MANIFEST_INVALID, `ModelPack entry is not a file: ${file.path}`);
    }
    if (info.size !== file.size_bytes) {
      throw new ModelPackRegistryError(MODELPACK_CODES.HASH_MISMATCH, `size mismatch for ${file.path}`);
    }
    const actual = (await sha256File(fullPath)).toLowerCase();
    if (actual !== file.sha256.toLowerCase()) {
      throw new ModelPackRegistryError(MODELPACK_CODES.HASH_MISMATCH, `hash mismatch for ${file.path}`);
    }
    results.push({ ...file, sha256: actual });
  }
  if (!results.some((file) => file.path === manifest.runtime.entrypoint && file.role === "worker-entrypoint")) {
    throw new ModelPackRegistryError(MODELPACK_CODES.MANIFEST_INVALID, "runtime entrypoint must be listed as worker-entrypoint");
  }
  return results;
}

function registryPath(registryRoot) {
  return join(registryRoot, registryFileName);
}

export async function loadModelPackRegistry(registryRoot) {
  try {
    return JSON.parse(await readFile(registryPath(registryRoot), "utf8"));
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return { schema_version: 1, packs: [] };
  }
}

async function writeRegistry(registryRoot, registry) {
  await mkdir(registryRoot, { recursive: true });
  const stagingPath = join(registryRoot, `${registryFileName}.${randomUUID()}.tmp`);
  await writeFile(stagingPath, `${JSON.stringify(registry, null, 2)}\n`, "utf8");
  await rename(stagingPath, registryPath(registryRoot));
}

function installedEntry({ registryRoot, manifest, manifestSha256, files }) {
  const installDir = `packs/${manifest.pack_id}/${manifest.version}`;
  return {
    pack_id: manifest.pack_id,
    version: manifest.version,
    ref: modelPackRef(manifest.pack_id, manifest.version),
    state: "installed",
    install_dir: installDir,
    manifest_sha256: manifestSha256,
    installed_at: new Date().toISOString(),
    tasks: manifest.tasks,
    languages: manifest.languages,
    runtime: manifest.runtime,
    minimum_hardware: manifest.minimum_hardware,
    files: files.map((file) => ({ path: file.path, sha256: file.sha256, size_bytes: file.size_bytes, role: file.role }))
  };
}

export async function installModelPackFromDirectory({
  schema,
  sourceDir,
  registryRoot,
  acceptanceRecord = null
}) {
  if (!schema) throw new Error("installModelPackFromDirectory requires a ModelPack schema");
  const resolvedSource = resolve(sourceDir);
  const resolvedRegistry = resolve(registryRoot);
  const { manifest, manifest_sha256: manifestSha256 } = await readManifest(resolvedSource);
  const validation = validateModelPackManifest(schema, manifest);
  if (!validation.valid) {
    throw new ModelPackRegistryError(validation.code, `invalid ModelPack manifest: ${validation.errors.join("; ")}`, {
      errors: validation.errors
    });
  }
  assertTermsAccepted(manifest, acceptanceRecord);
  const files = await verifyManifestFiles(resolvedSource, manifest);

  const registry = await loadModelPackRegistry(resolvedRegistry);
  if (registry.packs.some((entry) => entry.ref === modelPackRef(manifest.pack_id, manifest.version) && entry.state === "installed")) {
    throw new ModelPackRegistryError(MODELPACK_CODES.ALREADY_INSTALLED, `ModelPack already installed: ${manifest.pack_id}@${manifest.version}`);
  }

  const destination = safeJoin(resolvedRegistry, `packs/${manifest.pack_id}/${manifest.version}`);
  const staging = safeJoin(
    resolvedRegistry,
    `staging/${safeIdentifier(manifest.pack_id)}-${safeIdentifier(manifest.version)}-${randomUUID()}`
  );
  await mkdir(staging, { recursive: true });
  for (const file of files) {
    const from = safeJoin(resolvedSource, file.path);
    const to = safeJoin(staging, file.path);
    await mkdir(dirname(to), { recursive: true });
    await copyFile(from, to);
  }
  await writeFile(join(staging, "modelpack.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  await mkdir(dirname(destination), { recursive: true });
  await rename(staging, destination);

  const entry = installedEntry({ registryRoot: resolvedRegistry, manifest, manifestSha256, files });
  registry.packs.push(entry);
  await writeRegistry(resolvedRegistry, registry);
  return entry;
}

function findInstalled(registry, packId, version) {
  return registry.packs.find((entry) => entry.pack_id === packId && entry.version === version && entry.state === "installed") ?? null;
}

export async function probeModelPack({ registryRoot, pack_id, version, task = null, language = null }) {
  const registry = await loadModelPackRegistry(resolve(registryRoot));
  const entry = findInstalled(registry, pack_id, version);
  if (!entry) {
    return {
      ready: false,
      code: MODELPACK_CODES.CAPABILITY_UNAVAILABLE,
      pack_id,
      version
    };
  }
  const taskOk = task === null || entry.tasks.includes(task);
  const languageOk = language === null || entry.languages.includes(language);
  return {
    ready: taskOk && languageOk,
    code: taskOk && languageOk ? "OK" : MODELPACK_CODES.CAPABILITY_UNAVAILABLE,
    pack_id,
    version,
    ref: entry.ref,
    tasks: entry.tasks,
    languages: entry.languages,
    runtime: entry.runtime,
    minimum_hardware: entry.minimum_hardware
  };
}

export async function uninstallModelPack({ registryRoot, pack_id, version, activeLeases = [] }) {
  const resolvedRegistry = resolve(registryRoot);
  const ref = modelPackRef(pack_id, version);
  if (activeLeases.includes(ref)) {
    throw new ModelPackRegistryError(MODELPACK_CODES.IN_USE, `ModelPack is in use: ${ref}`);
  }
  const registry = await loadModelPackRegistry(resolvedRegistry);
  const entry = findInstalled(registry, pack_id, version);
  if (!entry) return { uninstalled: false, code: MODELPACK_CODES.CAPABILITY_UNAVAILABLE, ref };

  const installDir = safeJoin(resolvedRegistry, entry.install_dir);
  const trashDir = safeJoin(resolvedRegistry, `trash/${safeIdentifier(pack_id)}-${safeIdentifier(version)}-${randomUUID()}`);
  await mkdir(dirname(trashDir), { recursive: true });
  await rename(installDir, trashDir);
  entry.state = "uninstalled";
  entry.uninstalled_at = new Date().toISOString();
  entry.trash_dir = relative(resolvedRegistry, trashDir).replace(/\\/gu, "/");
  delete entry.absolute_install_dir;
  await writeRegistry(resolvedRegistry, registry);
  return { uninstalled: true, ref, trash_dir: entry.trash_dir };
}
