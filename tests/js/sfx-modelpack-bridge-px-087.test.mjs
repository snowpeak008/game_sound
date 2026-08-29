import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

import {
  loadSa3ProviderResultSchema,
  Sa3ModelpackProvider,
  Sa3ProviderError,
  SA3_PROVIDER_CODES
} from "../../tools/sfx/sa3-provider.mjs";
import { loadSoundDesignSpecSchema } from "../../tools/sfx/sound-design-spec.mjs";
import {
  buildSa3ProviderRequest,
  loadSfxProviderRequestSchema,
  SA3_TARGET_CONTRACT
} from "../../tools/sfx/sa3-target.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const modelpack = {
  pack_id: "fixture-sfx-pack",
  modelpack_ref: "fixture-local-modelpack",
  revision: "fixture-revision-1",
  bytes: 123456,
  sha256: "a".repeat(64),
  runtime_entrypoint: "runtime/fixture_bridge.py",
  bridge_kind: "fixture-bridge"
};

async function bridgeSetup({ bridge } = {}) {
  const [soundDesignSpecSchema, providerRequestSchema, resultSchema, soundDesignSpec] = await Promise.all([
    loadSoundDesignSpecSchema(),
    loadSfxProviderRequestSchema(),
    loadSa3ProviderResultSchema(),
    readJson("tests/fixtures/sfx/sa3-sound-design-spec.v1.json")
  ]);
  const providerRequest = buildSa3ProviderRequest({
    soundDesignSpec,
    seed: 870001,
    soundDesignSpecSchema,
    requestSchema: providerRequestSchema
  });
  const stagingRoot = await mkdtemp(join(tmpdir(), "sfx-modelpack-bridge-"));
  await mkdir(join(stagingRoot, "job-1"), { recursive: true });
  const provider = new Sa3ModelpackProvider({
    resultSchema,
    providerRequestSchema,
    modelGate: {
      requires_mg002: true,
      mg002_approved: true,
      verified_local_modelpack: true,
      hash_closure_verified: true,
      runtime_entrypoint_declared: true,
      modelpack
    },
    bridge,
    stagingRoot
  });
  return {
    provider,
    providerRequest,
    resultSchema,
    stagingRoot,
    request: {
      job_id: "sfx-bridge-job-1",
      provider_request: providerRequest,
      staging_relative_path: "job-1"
    }
  };
}

async function readJson(path) {
  return JSON.parse(await (await import("node:fs/promises")).readFile(resolve(root, path), "utf8"));
}

function bridgeResult({ providerRequest, bytes, relativePath = "candidate.wav", overrides = {} }) {
  const durationFrames = providerRequest.generation.duration_ms * 48;
  const channels = providerRequest.generation.channels;
  const output = {
    role: "candidate_wav",
    relative_path: relativePath,
    sha256: createHash("sha256").update(bytes).digest("hex"),
    bytes: bytes.length,
    sample_rate_hz: 48000,
    channels,
    format: "wav_pcm24",
    duration_frames: durationFrames
  };
  return {
    schema_version: "1.0.0",
    job_id: "sfx-bridge-job-1",
    brief_id: providerRequest.fidelity.brief_id,
    provider_id: SA3_TARGET_CONTRACT.provider_id,
    adapter_kind: "modelpack",
    status: "succeeded",
    candidate_count: 1,
    audio_contract: { sample_rate_hz: 48000, format: "wav_pcm24", channels: [channels], output_mode: "modelpack_generated_audio" },
    provenance: {
      input_sha256: "b".repeat(64),
      normalized_input_sha256: "c".repeat(64),
      parameters_sha256: "d".repeat(64),
      provider_id: SA3_TARGET_CONTRACT.provider_id,
      modelpack_ref: modelpack.modelpack_ref,
      modelpack_revision: modelpack.revision,
      modelpack_bytes: modelpack.bytes,
      modelpack_sha256: modelpack.sha256,
      modelpack_provenance: {
        pack_id: modelpack.pack_id,
        runtime_entrypoint: modelpack.runtime_entrypoint,
        bridge_kind: modelpack.bridge_kind,
        verified_local_pack: true
      },
      policy_version: "phase2.sfx-provider-result.v1",
      external_source_assets: 0,
      model_artifacts: 1
    },
    candidates: [
      {
        candidate_id: "sfx-bridge-candidate-1",
        brief_id: providerRequest.fidelity.brief_id,
        unity_event_key: providerRequest.fidelity.unity_event_key,
        display_name: "fixture modelpack candidate",
        duration_frames: durationFrames,
        sample_rate_hz: 48000,
        channels,
        seed: 870001,
        descriptor_sha256: "e".repeat(64),
        source_kind: "modelpack_generated_audio",
        editable: false,
        layers: [],
        render_plan: { plan_kind: "modelpack_generated_audio_file", codec: "pcm_s24le", sample_rate_hz: 48000, channels, duration_frames: durationFrames, layer_count: 0 },
        outputs: [output],
        approval: { status: "candidate", human_approved: false, reason: "requires_human_review" },
        provenance: {
          provider_id: SA3_TARGET_CONTRACT.provider_id,
          adapter_kind: "modelpack",
          source_kind: "modelpack_generated_audio",
          algorithm: "fixture-modelpack-bridge-v1",
          seed: 870001,
          input_sha256: "b".repeat(64),
          normalized_input_sha256: "c".repeat(64),
          external_source_assets: 0,
          model_artifacts: 1,
          release_status: "technical_candidate_not_human_approved"
        }
      }
    ],
    ...overrides
  };
}

test("PX-087 injected ModelPack bridge accepts only the validated request and reports staged output provenance", async () => {
  const audioBytes = Buffer.from("fixture modelpack output bytes", "utf8");
  let captured = null;
  const setup = await bridgeSetup({
    bridge: {
      async generate(context) {
        captured = context;
        await writeFile(join(context.output_staging_directory, "candidate.wav"), audioBytes);
        return bridgeResult({ providerRequest: setup.providerRequest, bytes: audioBytes });
      }
    }
  });
  try {
    assert.equal(setup.provider.probe().ready, true);
    const result = await setup.provider.run(setup.request);
    assert.equal(result.provenance.modelpack_revision, modelpack.revision);
    assert.equal(result.provenance.modelpack_sha256, modelpack.sha256);
    assert.equal(captured.provider_request.provider_id, SA3_TARGET_CONTRACT.provider_id);
    assert.deepEqual(Object.keys(captured).sort(), ["job_id", "modelpack", "output_staging_directory", "provider_request", "signal"]);
    assert.equal(captured.provider_request.request_id, setup.providerRequest.request_id);
    assert.equal("brief" in captured, false);
    assert.match(captured.output_staging_directory, /job-1$/u);
  } finally {
    await rm(setup.stagingRoot, { recursive: true, force: true });
  }
});

test("PX-087 ModelPack bridge stays cancelled before invocation and never falls back to another provider", async () => {
  let calls = 0;
  const setup = await bridgeSetup({ bridge: { async generate() { calls += 1; return {}; } } });
  try {
    const controller = new AbortController();
    controller.abort();
    await assert.rejects(
      () => setup.provider.run(setup.request, { signal: controller.signal }),
      (error) => error instanceof Sa3ProviderError && error.code === SA3_PROVIDER_CODES.CANCELLED
    );
    assert.equal(calls, 0);
  } finally {
    await rm(setup.stagingRoot, { recursive: true, force: true });
  }
});

test("PX-087 ModelPack bridge rejects malformed results unsafe paths and missing staged outputs", async () => {
  const badResultSetup = await bridgeSetup({ bridge: { async generate() { return {}; } } });
  try {
    await assert.rejects(
      () => badResultSetup.provider.run(badResultSetup.request),
      (error) => error instanceof Sa3ProviderError && error.code === SA3_PROVIDER_CODES.RESULT_INVALID
    );
  } finally {
    await rm(badResultSetup.stagingRoot, { recursive: true, force: true });
  }

  const bytes = Buffer.from("unsafe path fixture", "utf8");
  const unsafePathSetup = await bridgeSetup({
    bridge: {
      async generate(context) {
        await writeFile(join(context.output_staging_directory, "candidate.wav"), bytes);
        return bridgeResult({ providerRequest: unsafePathSetup.providerRequest, bytes, relativePath: "../candidate.wav" });
      }
    }
  });
  try {
    await assert.rejects(
      () => unsafePathSetup.provider.run(unsafePathSetup.request),
      (error) => error instanceof Sa3ProviderError && error.code === SA3_PROVIDER_CODES.RESULT_INVALID
    );
  } finally {
    await rm(unsafePathSetup.stagingRoot, { recursive: true, force: true });
  }

  const missingOutputSetup = await bridgeSetup({
    bridge: {
      async generate() {
        return bridgeResult({ providerRequest: missingOutputSetup.providerRequest, bytes: Buffer.from("missing fixture", "utf8") });
      }
    }
  });
  try {
    await assert.rejects(
      () => missingOutputSetup.provider.run(missingOutputSetup.request),
      (error) => error instanceof Sa3ProviderError && error.code === SA3_PROVIDER_CODES.RESULT_INVALID
    );
  } finally {
    await rm(missingOutputSetup.stagingRoot, { recursive: true, force: true });
  }
});

test("PX-087 default ModelPack provider remains blocked without the full verified gate and injected bridge", async () => {
  const setup = await bridgeSetup({ bridge: null });
  try {
    assert.equal(setup.provider.probe().ready, false);
    await assert.rejects(
      () => setup.provider.run(setup.request),
      (error) => error instanceof Sa3ProviderError && error.code === SA3_PROVIDER_CODES.CAPABILITY_UNAVAILABLE
    );
  } finally {
    await rm(setup.stagingRoot, { recursive: true, force: true });
  }
});

test("PX-087 ModelPack bridge seam remains process and network free", async () => {
  const source = await (await import("node:fs/promises")).readFile(resolve(root, "tools/sfx/sa3-provider.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
});
