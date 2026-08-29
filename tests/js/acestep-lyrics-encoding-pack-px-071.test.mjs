import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  PX071_STATUS_WARN,
  buildPx071AceStepLyricsEncodingPack,
  probeUtf8Hardening
} from "../../tools/music/acestep-lyrics-encoding-pack.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const fixedNow = () => new Date("2026-07-19T14:25:00.000Z");

test("PX-071 verifies UTF-8 lyrics input integrity and reports legacy log mojibake as warning", async () => {
  const tempRoot = await mkdtemp(join(tmpdir(), "px071-encoding-"));
  try {
    await writeSourceFiles(tempRoot);
    await writeQueueAndAttempts(tempRoot);
    const manifest = await buildPx071AceStepLyricsEncodingPack({
      projectRoot: tempRoot,
      outputDir: ".project-evidence/tests/PX-071-acestep-lyrics-encoding",
      now: fixedNow
    });

    assert.equal(manifest.status, PX071_STATUS_WARN);
    assert.equal(manifest.summary.attempt_count, 2);
    assert.equal(manifest.summary.vocal_attempt_count, 1);
    assert.equal(manifest.summary.instrumental_attempt_count, 1);
    assert.equal(manifest.summary.input_integrity_failure_count, 0);
    assert.equal(manifest.summary.legacy_log_encoding_warning_count, 1);
    assert.equal(manifest.summary.source_utf8_hardening_passed, true);
    assert.equal(manifest.boundaries.active_model_inference_run_by_this_task, false);
    assert.equal(manifest.boundaries.full_stderr_copied, false);

    const reportPath = resolve(tempRoot, manifest.report.output_path);
    await stat(reportPath);
    const reportText = await readFile(reportPath, "utf8");
    assert.doesNotMatch(reportText, /very long stderr/u);
    const report = JSON.parse(reportText);
    assert.equal(report.records[0].request_sha_matches_computed, true);
    assert.equal(report.records[0].lyrics_file_matches_attempt_request, true);
    assert.equal(report.records[0].lyrics_replacement_character_count, 0);
    assert.equal(report.records[0].lyrics_non_ascii_character_count > 0, true);
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-071-acestep-lyrics-encoding/manifest.json"));
    await stat(resolve(tempRoot, ".project-evidence/tests/PX-071-acestep-lyrics-encoding/README.md"));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});

test("PX-071 source probe requires both runner env and Python stdio UTF-8 hardening", () => {
  const passed = probeUtf8Hardening({
    runnerSource: 'PYTHONIOENCODING: "utf-8", PYTHONUTF8: "1", encoding: "utf8", HF_HUB_OFFLINE: "1", TRANSFORMERS_OFFLINE: "1"',
    spikeSource: 'def configure_stdio_utf8():\n stream.reconfigure(encoding="utf-8")\nlyrics_utf8_integrity\nroundtrip_ok\nread_text(encoding="utf-8")'
  });
  assert.equal(Object.values(passed).every(Boolean), true);

  const failed = probeUtf8Hardening({ runnerSource: "", spikeSource: "" });
  assert.equal(Object.values(failed).some(Boolean), false);
});

test("PX-071 source remains encoding-report only and does not run generation or rewrite audio", async () => {
  const source = await readFile(resolve(root, "tools/music/acestep-lyrics-encoding-pack.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /\bunlink\b|\brm\b|\brename\b|\bcopyFile\b/u);
  assert.match(source, /encoding_report_only: true/u);
  assert.match(source, /active_model_inference_run_by_this_task: false/u);
  assert.match(source, /audio_files_modified: false/u);
  assert.match(source, /final_quality_claim: false/u);
});

async function writeSourceFiles(tempRoot) {
  await mkdir(resolve(tempRoot, "tools/music"), { recursive: true });
  await writeFile(
    resolve(tempRoot, "tools/music/run-vocal-quality-pack.mjs"),
    'const env = { PYTHONIOENCODING: "utf-8", PYTHONUTF8: "1", HF_HUB_OFFLINE: "1", TRANSFORMERS_OFFLINE: "1" };\nconst options = { encoding: "utf8" };\n',
    "utf8"
  );
  await writeFile(
    resolve(tempRoot, "tools/music/run_acestep_spike.py"),
    'def configure_stdio_utf8():\n    stream.reconfigure(encoding="utf-8")\nlyrics_utf8_integrity = True\nroundtrip_ok = True\nlyrics_file.read_text(encoding="utf-8")\n',
    "utf8"
  );
}

async function writeQueueAndAttempts(tempRoot) {
  const outputRoot = resolve(tempRoot, ".project-evidence/tests/PX-044-vocal-optimization-batch/generated");
  await writeJson(resolve(tempRoot, ".project-evidence/tests/PX-069-acestep-source-development-gate/generation-queue.source-stage.json"), {
    schema_version: 1,
    task: "PX-069",
    queue_items: [
      {
        queue_id: "vocal",
        output_root: ".project-evidence/tests/PX-044-vocal-optimization-batch/generated"
      }
    ]
  });
  await writeJson(resolve(outputRoot, "manifest.json"), {
    schema_version: 1,
    task: "PX-044",
    runs: [
      {
        preset_id: "party",
        manifest_path: resolve(outputRoot, "party/manifest.json")
      }
    ]
  });
  await writeJson(resolve(outputRoot, "party/manifest.json"), {
    schema_version: 1,
    id: "party",
    candidates: [
      {
        seed: 1,
        run_root: resolve(outputRoot, "party/seed-1"),
        generation: { ok: true, stderr: "legacy � log marker" }
      },
      {
        seed: 2,
        run_root: resolve(outputRoot, "party/seed-2"),
        generation: { ok: true, stderr: "clean log" }
      }
    ]
  });
  await writeAttempt(resolve(outputRoot, "party/seed-1"), {
    lyrics: "[Intro]\n灯光慢慢亮起来\n",
    instrumental: false,
    vocalLanguage: "zh"
  });
  await writeAttempt(resolve(outputRoot, "party/seed-2"), {
    lyrics: "[Instrumental]\n",
    instrumental: true,
    vocalLanguage: "instrumental"
  });
}

async function writeAttempt(runRoot, { lyrics, instrumental, vocalLanguage }) {
  await mkdir(runRoot, { recursive: true });
  const lyricsPath = resolve(runRoot, "lyrics.txt");
  await writeFile(lyricsPath, lyrics, "utf8");
  await writeJson(resolve(runRoot, "acestep-attempt.json"), {
    task: "P0-020",
    args: {
      lyrics_file: lyricsPath
    },
    request: {
      lyrics,
      lyrics_sha256: sha256(lyrics),
      instrumental,
      vocal_language: vocalLanguage
    }
  });
}

async function writeJson(path, value) {
  await mkdir(resolve(path, ".."), { recursive: true });
  await writeFile(path, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function sha256(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}
