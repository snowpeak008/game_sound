import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { checkMonorepoBoundaries } from "../../tools/ci/check-monorepo-boundaries.mjs";

test("P1-001 monorepo boundary check passes the current domain crate", async () => {
  const report = await checkMonorepoBoundaries();

  assert.equal(report.status, "passed");
  assert.deepEqual(report.errors, []);
  assert.equal(report.checked.domain_cargo, "crates/domain/Cargo.toml");
  assert.ok(report.checked.disallowed_domain_dependencies.includes("timbre-infrastructure"));
});

test("P1-001 monorepo boundary check rejects infrastructure dependencies in domain", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "music-boundary-"));
  await mkdir(path.join(root, "crates", "domain", "src"), { recursive: true });
  await writeFile(
    path.join(root, "crates", "domain", "Cargo.toml"),
    `[package]
name = "timbre-domain"
version = "0.0.0"
edition = "2024"

[dependencies]
timbre-infrastructure = { path = "../infrastructure" }
`,
    "utf8",
  );
  await writeFile(
    path.join(root, "crates", "domain", "src", "lib.rs"),
    "pub fn leak() { let _ = std::process::Command::new(\"cmd\"); }\n",
    "utf8",
  );

  const report = await checkMonorepoBoundaries({ root });

  assert.equal(report.status, "failed");
  assert.ok(report.errors.some((error) => error.rule === "domain-disallowed-cargo-dependency"));
  assert.ok(report.errors.some((error) => error.rule.includes("process-command")));
});
