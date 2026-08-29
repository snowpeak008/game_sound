import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import test from "node:test";

import { loadSoundDesignSpecSchema } from "../../tools/sfx/sound-design-spec.mjs";
import {
  buildSa3ProviderRequest,
  buildSa3RuntimeInvocation,
  loadSfxProviderRequestSchema,
  SA3_PROVIDER_ID,
  SA3_REQUEST_CODES,
  SA3_TARGET_CONTRACT,
  Sa3TargetError,
  validateSa3ProviderRequest
} from "../../tools/sfx/sa3-target.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const readJson = async (path) => JSON.parse(await readFile(resolve(root, path), "utf8"));

async function fixtures() {
  const [soundDesignSpecSchema, requestSchema, soundDesignSpec] = await Promise.all([
    loadSoundDesignSpecSchema(),
    loadSfxProviderRequestSchema(),
    readJson("tests/fixtures/sfx/sa3-sound-design-spec.v1.json")
  ]);
  return { soundDesignSpec, soundDesignSpecSchema, requestSchema };
}

test("SA3 target contract pins the PX-097 verified runtime without granting quality approval", () => {
  assert.equal(SA3_TARGET_CONTRACT.modelpack.model_revision, "ae12755283df9d62ca39a9b050a39a0b607b8c20");
  assert.equal(SA3_TARGET_CONTRACT.modelpack.code_commit, "9ae61a0ae72fb22c80caf00378c61882fff25921");
  assert.equal(SA3_TARGET_CONTRACT.modelpack.model_sha256, "ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515");
  assert.equal(SA3_TARGET_CONTRACT.modelpack.t5gemma_sha256, "9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3");
  assert.deepEqual(SA3_TARGET_CONTRACT.generation, {
    precision: "fp16",
    steps: 8,
    cfg_scale: 1,
    batch_size: 1,
    chunked_decode: true,
    device: "cuda"
  });
  assert.deepEqual(SA3_TARGET_CONTRACT.source_audio, { sample_rate_hz: 44100, channels: 2, format: "wav_float32" });
  assert.deepEqual(SA3_TARGET_CONTRACT.delivery_audio, { sample_rate_hz: 48000, channels: 2, format: "wav_pcm24", codec: "pcm_s24le" });
  assert.equal(SA3_TARGET_CONTRACT.approval.technical_generation_verified, true);
  assert.equal(SA3_TARGET_CONTRACT.approval.quality_verified, false);
  assert.equal(SA3_TARGET_CONTRACT.approval.provider_green, false);
});

test("SA3 request and runtime invocation are deterministic and target-only", async () => {
  const { soundDesignSpec, soundDesignSpecSchema, requestSchema } = await fixtures();
  const input = { soundDesignSpec, seed: 970401, soundDesignSpecSchema, requestSchema };
  const request = buildSa3ProviderRequest(input);
  assert.deepEqual(request, buildSa3ProviderRequest(input));
  assert.equal(request.provider_id, SA3_PROVIDER_ID);
  assert.equal(request.prompt.adapter_id, SA3_TARGET_CONTRACT.prompt_adapter_id);
  assert.equal(request.no_implicit_provider_fallback, true);
  const validation = validateSa3ProviderRequest(request, { schema: requestSchema, soundDesignSpec });
  assert.equal(validation.valid, true, validation.errors.join("; "));

  const invocation = buildSa3RuntimeInvocation(request, { requestSchema });
  assert.equal(invocation.target_id, "stable-audio-3-small-sfx");
  assert.equal(invocation.generation.seed, 970401);
  assert.equal(invocation.generation.steps, 8);
  assert.equal(invocation.generation.cfg_scale, 1);
  assert.equal(invocation.generation.precision, "fp16");
  assert.equal(invocation.generation.chunked_decode, true);
  assert.equal(invocation.source_audio.sample_rate_hz, 44100);
  assert.equal(invocation.delivery_audio.sample_rate_hz, 48000);
  assert.equal(invocation.delivery_audio.codec, "pcm_s24le");
  assert.equal(invocation.no_network, true);
});

test("SA3 request fails closed for invalid seed, provider substitution and forbidden fields", async () => {
  const { soundDesignSpec, soundDesignSpecSchema, requestSchema } = await fixtures();
  assert.throws(
    () => buildSa3ProviderRequest({ soundDesignSpec, seed: 0, soundDesignSpecSchema, requestSchema }),
    (error) => error instanceof Sa3TargetError && error.code === SA3_REQUEST_CODES.REQUEST_INVALID
  );
  const request = buildSa3ProviderRequest({ soundDesignSpec, seed: 970101, soundDesignSpecSchema, requestSchema });
  const substituted = structuredClone(request);
  substituted.provider_id = "sfx.candidate.other";
  const substitution = validateSa3ProviderRequest(substituted, { schema: requestSchema, soundDesignSpec });
  assert.equal(substitution.valid, false);
  assert.ok(substitution.errors.some((error) => error.includes("Stable Audio 3 Small SFX")));
  const injected = structuredClone(request);
  injected.prompt.token = "secret";
  assert.equal(validateSa3ProviderRequest(injected, { schema: requestSchema }).valid, false);
});

test("SA3 target module has no network or process execution surface", async () => {
  const source = await readFile(resolve(root, "tools/sfx/sa3-target.mjs"), "utf8");
  assert.doesNotMatch(source, /\bfetch\s*\(/u);
  assert.doesNotMatch(source, /node:child_process/u);
  assert.doesNotMatch(source, /\bspawn\s*\(/u);
  assert.doesNotMatch(source, /\bexec(?:File)?\s*\(/u);
  assert.doesNotMatch(source, /stable-audio-3-medium|stable-audio-open|dasheng|moss/iu);
});
