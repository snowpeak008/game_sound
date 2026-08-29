import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const defaultRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");

const disallowedDomainDependencies = [
  "timbre-application",
  "timbre-infrastructure",
  "timbre-ipc",
  "tauri",
  "rusqlite",
  "sqlx",
  "sqlite",
  "tokio",
  "reqwest",
  "ureq",
  "serde_json",
  "win32job",
  "zip",
];

const disallowedDomainSourcePatterns = [
  { name: "application-crate", pattern: /\btimbre_application\b/ },
  { name: "infrastructure-crate", pattern: /\btimbre_infrastructure\b/ },
  { name: "ipc-crate", pattern: /\btimbre_ipc\b/ },
  { name: "tauri", pattern: /\btauri::/ },
  { name: "sqlite", pattern: /\b(rusqlite|sqlx|sqlite)\b/ },
  { name: "process-command", pattern: /\bstd::process::Command\b/ },
  { name: "filesystem-adapter", pattern: /\bstd::fs\b/ },
  { name: "network-client", pattern: /\b(reqwest|ureq)::/ },
  { name: "worker-adapter", pattern: /\b(worker_protocol|process_supervisor)\b/ },
  { name: "ffmpeg-adapter", pattern: /\bffmpeg\b/i },
];

async function collectRustFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const absolute = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      files.push(...(await collectRustFiles(absolute)));
    } else if (entry.isFile() && entry.name.endsWith(".rs")) {
      files.push(absolute);
    }
  }
  return files;
}

function toRepoPath(root, absolutePath) {
  return path.relative(root, absolutePath).replaceAll(path.sep, "/");
}

function inspectCargoToml(root, cargoToml) {
  const errors = [];
  const lines = cargoToml.split(/\r?\n/);
  let section = "";
  for (const [index, raw] of lines.entries()) {
    const line = raw.trim();
    const sectionMatch = line.match(/^\[(.+)]$/);
    if (sectionMatch) {
      section = sectionMatch[1];
      continue;
    }
    if (!section.includes("dependencies") || line.startsWith("#") || line.length === 0) {
      continue;
    }
    for (const dependency of disallowedDomainDependencies) {
      const dependencyPattern = new RegExp(`^${dependency.replaceAll("-", "[-_]")}\\s*=`);
      if (dependencyPattern.test(line)) {
        errors.push({
          rule: "domain-disallowed-cargo-dependency",
          file: "crates/domain/Cargo.toml",
          line: index + 1,
          detail: `Domain crate must not depend on implementation crate or adapter dependency: ${dependency}`,
        });
      }
    }
  }
  return errors;
}

async function inspectDomainSources(root) {
  const errors = [];
  const domainSrc = path.join(root, "crates", "domain", "src");
  for (const file of await collectRustFiles(domainSrc)) {
    const text = await readFile(file, "utf8");
    const lines = text.split(/\r?\n/);
    for (const [index, line] of lines.entries()) {
      for (const rule of disallowedDomainSourcePatterns) {
        if (rule.pattern.test(line)) {
          errors.push({
            rule: `domain-disallowed-source-reference:${rule.name}`,
            file: toRepoPath(root, file),
            line: index + 1,
            detail: "Domain source must not reference application, infrastructure, runtime, file, process, network, worker, or FFmpeg adapters.",
          });
        }
      }
    }
  }
  return errors;
}

export async function checkMonorepoBoundaries(options = {}) {
  const root = path.resolve(options.root ?? defaultRoot);
  const cargoToml = await readFile(path.join(root, "crates", "domain", "Cargo.toml"), "utf8");
  const errors = [
    ...inspectCargoToml(root, cargoToml),
    ...(await inspectDomainSources(root)),
  ];

  return {
    schema_version: 1,
    task: "P1-001",
    status: errors.length === 0 ? "passed" : "failed",
    checked: {
      domain_cargo: "crates/domain/Cargo.toml",
      domain_sources: "crates/domain/src/**/*.rs",
      disallowed_domain_dependencies: disallowedDomainDependencies,
      disallowed_domain_source_patterns: disallowedDomainSourcePatterns.map((rule) => rule.name),
    },
    errors,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const report = await checkMonorepoBoundaries();
  console.log(JSON.stringify(report, null, 2));
  if (report.status !== "passed") {
    process.exitCode = 1;
  }
}
