export interface BlindWaveform {
  readonly durationSeconds: number;
  readonly peaks: readonly number[];
}

export interface BlindPlaybackModel extends BlindWaveform {
  readonly loopControlAvailable: boolean;
}

export interface BlindPlayerState {
  readonly playback: BlindPlaybackModel | null;
  readonly currentTime: number;
  readonly loopEnabled: boolean;
}

export type BlindPlayerAction =
  | { readonly type: "seek" | "time_update"; readonly seconds: number }
  | { readonly type: "set_loop"; readonly enabled: boolean };

export function createBlindPlayerState(): BlindPlayerState {
  return { playback: null, currentTime: 0, loopEnabled: false };
}

export function bindBlindPlayer(
  payload: { readonly token: string; readonly mimeType: string; readonly sha256: string; readonly bytes: readonly number[] },
  expected: { readonly token: string; readonly sha256: string; readonly loopExpected: boolean },
): BlindPlayerState {
  return { playback: buildBlindPlaybackModel(payload, expected), currentTime: 0, loopEnabled: false };
}

export function reduceBlindPlayer(state: BlindPlayerState, action: BlindPlayerAction): BlindPlayerState {
  if (!state.playback) return state;
  if (action.type === "set_loop") {
    return { ...state, loopEnabled: state.playback.loopControlAvailable && action.enabled };
  }
  return { ...state, currentTime: clampWaveformSeek(action.seconds, state.playback.durationSeconds) };
}

export function buildBlindPlaybackModel(
  payload: { readonly token: string; readonly mimeType: string; readonly sha256: string; readonly bytes: readonly number[] },
  expected: { readonly token: string; readonly sha256: string; readonly loopExpected: boolean },
): BlindPlaybackModel {
  if (payload.token !== expected.token || payload.sha256 !== expected.sha256 || payload.mimeType !== "audio/wav") {
    throw new Error("SFX_REVIEW_AUDIO_BINDING_INVALID");
  }
  return { ...buildPcm24Waveform(payload.bytes), loopControlAvailable: expected.loopExpected };
}

function readU16(bytes: Uint8Array, offset: number): number {
  return bytes[offset]! | (bytes[offset + 1]! << 8);
}

function readU32(bytes: Uint8Array, offset: number): number {
  return (bytes[offset]! | (bytes[offset + 1]! << 8) | (bytes[offset + 2]! << 16) | (bytes[offset + 3]! << 24)) >>> 0;
}

function chunkId(bytes: Uint8Array, offset: number): string {
  return String.fromCharCode(bytes[offset]!, bytes[offset + 1]!, bytes[offset + 2]!, bytes[offset + 3]!);
}

export function buildPcm24Waveform(input: readonly number[] | Uint8Array, binCount = 96): BlindWaveform {
  const bytes = input instanceof Uint8Array ? input : Uint8Array.from(input);
  if (bytes.length < 44 || chunkId(bytes, 0) !== "RIFF" || chunkId(bytes, 8) !== "WAVE" || readU32(bytes, 4) + 8 !== bytes.length) {
    throw new Error("SFX_REVIEW_WAVEFORM_FORMAT_INVALID");
  }
  let offset = 12;
  let format: { readonly channels: number; readonly sampleRate: number; readonly blockAlign: number } | null = null;
  let data: Uint8Array | null = null;
  while (offset + 8 <= bytes.length) {
    const id = chunkId(bytes, offset);
    const size = readU32(bytes, offset + 4);
    const start = offset + 8;
    const end = start + size;
    if (!Number.isSafeInteger(end) || end > bytes.length || end + (size % 2) > bytes.length
      || (size % 2 === 1 && bytes[end] !== 0)) throw new Error("SFX_REVIEW_WAVEFORM_FORMAT_INVALID");
    if (id === "fmt ") {
      if (format || size !== 16) throw new Error("SFX_REVIEW_WAVEFORM_FORMAT_INVALID");
      const channels = readU16(bytes, start + 2);
      const sampleRate = readU32(bytes, start + 4);
      const byteRate = readU32(bytes, start + 8);
      const blockAlign = readU16(bytes, start + 12);
      if (readU16(bytes, start) !== 1 || readU16(bytes, start + 14) !== 24 || ![1, 2].includes(channels)
        || blockAlign !== channels * 3 || byteRate !== sampleRate * blockAlign) {
        throw new Error("SFX_REVIEW_WAVEFORM_FORMAT_INVALID");
      }
      format = { channels, sampleRate, blockAlign };
    } else if (id === "data") {
      if (data) throw new Error("SFX_REVIEW_WAVEFORM_FORMAT_INVALID");
      data = bytes.subarray(start, end);
    }
    offset = end + (size % 2);
  }
  if (!format || !data || offset !== bytes.length || data.length === 0 || data.length % format.blockAlign !== 0
    || !Number.isInteger(binCount) || binCount < 16 || binCount > 256) {
    throw new Error("SFX_REVIEW_WAVEFORM_FORMAT_INVALID");
  }
  const frames = data.length / format.blockAlign;
  const peaks = Array.from({ length: binCount }, (_, bin) => {
    const firstFrame = Math.floor(bin * frames / binCount);
    const lastFrame = Math.max(firstFrame + 1, Math.floor((bin + 1) * frames / binCount));
    let peak = 0;
    for (let frame = firstFrame; frame < Math.min(lastFrame, frames); frame += 1) {
      for (let channel = 0; channel < format.channels; channel += 1) {
        const sampleOffset = frame * format.blockAlign + channel * 3;
        let sample = data[sampleOffset]! | (data[sampleOffset + 1]! << 8) | (data[sampleOffset + 2]! << 16);
        if ((sample & 0x800000) !== 0) sample |= ~0xffffff;
        peak = Math.max(peak, Math.abs(sample) / 8_388_608);
      }
    }
    return peak;
  });
  return { durationSeconds: frames / format.sampleRate, peaks };
}

export function clampWaveformSeek(seconds: number, durationSeconds: number): number {
  if (!Number.isFinite(seconds) || !Number.isFinite(durationSeconds) || durationSeconds <= 0) return 0;
  return Math.min(durationSeconds, Math.max(0, seconds));
}
