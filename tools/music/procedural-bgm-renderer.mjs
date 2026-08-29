import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const PROCEDURAL_BGM_RENDERER_ID = "music.internal_procedural_bgm.v1";
export const PROCEDURAL_BGM_RENDERER_VERSION = "px-001-clear-pulse-v1";

export const PROCEDURAL_BGM_STYLE_PROFILES = Object.freeze({
  CLEAR_PULSE: "clear_pulse_pluck_pizzicato_light_percussion",
  OPEN_CONSONANT_FELT_PIANO: "px039_open_consonant_felt_piano_longform",
  BRIGHT_PIZZICATO_CLOCKWORK: "px039_bright_pizzicato_clockwork_longform",
  DEEP_FELT_BASS_PULSE: "px039_deep_felt_bass_pulse_longform",
  BEST_FELT_PIANO_NOCTURNE: "px040_best_felt_piano_nocturne_short",
  BEST_CRYSTAL_PLUCK_ARP: "px040_best_crystal_pluck_arp_short",
  BEST_WARM_ANALOG_PULSE: "px040_best_warm_analog_pulse_short",
  MELODIC_PIANO_GROOVE: "px041_melodic_piano_groove_songform",
  CRYSTAL_HOOK_GROOVE: "px041_crystal_hook_groove_songform",
  WARM_SYNTH_BASS_GROOVE: "px041_warm_synth_bass_groove_songform"
});

export const PROCEDURAL_BGM_CODES = Object.freeze({
  CANDIDATE_INVALID: "PROCEDURAL_BGM_CANDIDATE_INVALID",
  MARKER_MISMATCH: "PROCEDURAL_BGM_MARKER_MISMATCH",
  PATH_INVALID: "PROCEDURAL_BGM_PATH_INVALID"
});

const SAMPLE_RATE_HZ = 48000;
const STEM_ORDER = ["drums", "bass", "melody", "harmony"];
const DEFAULT_OUTPUT_RELATIVE_PATH = "audio/generated/bgm/procedural-clear-pulse.wav";
const PX041_GRID_STEPS_PER_BAR = 16;
const PX041_MELODIC_PIANO_MOTIFS = Object.freeze([
  [
    { step: 0, interval: 24, length: 3 },
    { step: 3, interval: 27, length: 2 },
    { step: 6, interval: 29, length: 2 },
    { step: 8, interval: 31, length: 4 },
    { step: 13, interval: 29, length: 2 }
  ],
  [
    { step: 1, interval: 31, length: 2 },
    { step: 4, interval: 29, length: 2 },
    { step: 7, interval: 27, length: 3 },
    { step: 11, interval: 24, length: 4 }
  ],
  [
    { step: 0, interval: 19, length: 3 },
    { step: 4, interval: 24, length: 2 },
    { step: 6, interval: 27, length: 2 },
    { step: 10, interval: 29, length: 3 },
    { step: 14, interval: 31, length: 2 }
  ],
  [
    { step: 0, interval: 29, length: 2 },
    { step: 3, interval: 27, length: 2 },
    { step: 6, interval: 24, length: 3 },
    { step: 10, interval: 22, length: 2 },
    { step: 13, interval: 24, length: 3 }
  ]
]);
const PX041_CRYSTAL_HOOK_MOTIFS = Object.freeze([
  [
    { step: 0, interval: 31, length: 2 },
    { step: 2, interval: 36, length: 1 },
    { step: 4, interval: 34, length: 2 },
    { step: 7, interval: 31, length: 2 },
    { step: 10, interval: 29, length: 2 },
    { step: 13, interval: 31, length: 2 }
  ],
  [
    { step: 0, interval: 24, length: 2 },
    { step: 3, interval: 29, length: 2 },
    { step: 5, interval: 31, length: 1 },
    { step: 8, interval: 36, length: 2 },
    { step: 12, interval: 34, length: 3 }
  ],
  [
    { step: 1, interval: 31, length: 2 },
    { step: 4, interval: 34, length: 1 },
    { step: 6, interval: 36, length: 2 },
    { step: 9, interval: 38, length: 2 },
    { step: 13, interval: 36, length: 2 }
  ],
  [
    { step: 0, interval: 34, length: 2 },
    { step: 3, interval: 31, length: 2 },
    { step: 6, interval: 29, length: 2 },
    { step: 9, interval: 27, length: 2 },
    { step: 12, interval: 24, length: 4 }
  ]
]);
const PX041_WARM_SYNTH_MOTIFS = Object.freeze([
  [
    { step: 4, interval: 12, length: 4 },
    { step: 10, interval: 19, length: 3 }
  ],
  [
    { step: 2, interval: 19, length: 3 },
    { step: 8, interval: 22, length: 2 },
    { step: 12, interval: 24, length: 3 }
  ],
  [
    { step: 0, interval: 24, length: 4 },
    { step: 7, interval: 22, length: 2 },
    { step: 11, interval: 19, length: 3 }
  ],
  [
    { step: 3, interval: 17, length: 3 },
    { step: 8, interval: 19, length: 3 },
    { step: 13, interval: 12, length: 3 }
  ]
]);

export class ProceduralBgmRendererError extends Error {
  constructor(code, message, details = {}) {
    super(message);
    this.name = "ProceduralBgmRendererError";
    this.code = code;
    this.details = details;
  }
}

export async function renderProceduralBgm({
  candidate,
  markerSession = null,
  projectRoot,
  output_relative_path = DEFAULT_OUTPUT_RELATIVE_PATH,
  render_stems = true,
  stem_relative_root = "audio/generated/bgm/stems",
  style_profile = PROCEDURAL_BGM_STYLE_PROFILES.CLEAR_PULSE,
  now = () => new Date()
}) {
  assertCandidate(candidate);
  if (markerSession) assertMarkerMatchesCandidate(markerSession, candidate);
  const root = resolveProjectRoot(projectRoot);
  const style = resolveStyleProfile(style_profile);
  const synthesis = synthesizeProceduralBgm({ candidate, markerSession, style });
  const outputSpecs = [
    { stem_id: "full_mix", role: "full_mix", relative_path: output_relative_path, samples: synthesis.fullMix },
    ...(render_stems
      ? STEM_ORDER.map((stemId) => ({
          stem_id: stemId,
          role: stemId,
          relative_path: `${stem_relative_root}/${stemId}.wav`,
          samples: synthesis.stems[stemId]
        }))
      : [])
  ];
  const outputs = [];
  for (const spec of outputSpecs) {
    const outputPath = resolveRelativeProjectPath(root, spec.relative_path);
    await mkdir(dirname(outputPath), { recursive: true });
    const wav = encodeWavPcm24({ samples: spec.samples, frames: candidate.duration_frames, channels: 2 });
    await writeFile(outputPath, wav);
    outputs.push({
      stem_id: spec.stem_id,
      role: spec.role,
      relative_path: normalizeRelativePath(spec.relative_path),
      sha256: sha256Bytes(wav),
      bytes: wav.byteLength,
      audio: {
        sample_rate_hz: SAMPLE_RATE_HZ,
        channels: 2,
        frame_count: candidate.duration_frames,
        codec: "pcm_s24le",
        bit_depth: 24
      },
      stats: audioStats(spec.samples)
    });
  }
  const fullMix = outputs.find((output) => output.stem_id === "full_mix");
  const report = {
    schema_version: "1.0.0",
    renderer_id: PROCEDURAL_BGM_RENDERER_ID,
    renderer_version: PROCEDURAL_BGM_RENDERER_VERSION,
    render_id: `procedural-bgm-${sha256Canonical({
      candidate_id: candidate.candidate_id,
      descriptor_sha256: candidate.descriptor_sha256,
      output_relative_path,
      render_stems,
      renderer_version: PROCEDURAL_BGM_RENDERER_VERSION,
      style_profile: style.id
    }).slice(0, 16)}`,
    generated_at: now().toISOString(),
    source_candidate_id: candidate.candidate_id,
    source_descriptor_sha256: candidate.descriptor_sha256,
    audio_contract: {
      sample_rate_hz: SAMPLE_RATE_HZ,
      format: "wav_pcm24",
      channels: 2,
      deterministic: true,
      network_required: false,
      modelpack_required: false
    },
    arrangement: {
      bpm: candidate.bpm,
      key: candidate.key,
      time_signature: candidate.time_signature,
      structure: candidate.structure,
      profile: style.id,
      instrument_groups: style.instrument_groups,
      pattern_period_beats: style.pattern_period_beats ?? 1,
      music_features: style.music_features ?? null,
      loop_aligned_to_marker: markerSession ? true : null,
      long_structure: describeLongStructure({ candidate, markerSession, style })
    },
    outputs,
    quality_proxy: {
      preview_ready: true,
      machine_profile: style.machine_profile,
      layer_count: STEM_ORDER.length,
      full_mix_peak_dbfs: fullMix.stats.peak_dbfs,
      full_mix_rms_dbfs: fullMix.stats.rms_dbfs,
      stereo_balance_delta: fullMix.stats.stereo_balance_delta,
      roughness_proxy_db: fullMix.stats.roughness_proxy_db,
      masking_proxy_db: fullMix.stats.masking_proxy_db,
      presence_proxy_db: fullMix.stats.presence_proxy_db,
      transient_focus_proxy_db: fullMix.stats.transient_focus_proxy_db,
      timbre_cohesion_proxy_db: fullMix.stats.timbre_cohesion_proxy_db,
      mg003_required: true,
      human_approved: false,
      can_replace_listening_review: false
    },
    provenance: {
      source_kind: "deterministic_procedural_dsp",
      external_source_assets: 0,
      model_artifacts: 0,
      release_status: "source_development_preview_not_human_approved"
    },
    fingerprint: "0".repeat(64)
  };
  report.fingerprint = sha256Canonical({ ...report, fingerprint: null });
  return report;
}

function synthesizeProceduralBgm({ candidate, markerSession, style }) {
  if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.CLEAR_PULSE) {
    return synthesizeClearPulseBgm({ candidate, markerSession });
  }
  if (style.form === "melodic_groove") {
    return synthesizeMelodicGrooveBgm({ candidate, markerSession, style });
  }
  if (style.form === "premium_short") {
    return synthesizePremiumShortBgm({ candidate, markerSession, style });
  }
  return synthesizeLongformBgm({ candidate, markerSession, style });
}

function synthesizeClearPulseBgm({ candidate, markerSession }) {
  const frames = candidate.duration_frames;
  const beatFrames = framesPerBeat(candidate.bpm);
  const key = parseKey(candidate.key);
  const loop = markerSession?.segments?.find((segment) => segment.role === "loop") ?? null;
  const sustainStart = loop?.playable_range?.start_frame ?? 0;
  const sustainEnd = loop?.playable_range?.end_frame ?? frames;
  const stems = Object.fromEntries(STEM_ORDER.map((stemId) => [stemId, new Float64Array(frames * 2)]));
  const totalBeats = Math.ceil(frames / beatFrames) + 1;
  for (let beat = 0; beat < totalBeats; beat += 1) {
    const start = beat * beatFrames;
    if (start >= frames) break;
    addKick(stems.drums, start, Math.round(beatFrames * 0.28), 0.2, sustainStart, sustainEnd);
    addNoiseBurst(stems.drums, start + Math.round(beatFrames * 0.5), Math.round(beatFrames * 0.11), 0.045, 0.08, sustainStart, sustainEnd);
    addNoiseBurst(stems.drums, start + Math.round(beatFrames * 0.25), Math.round(beatFrames * 0.06), 0.022, -0.22, sustainStart, sustainEnd);
    addNoiseBurst(stems.drums, start + Math.round(beatFrames * 0.75), Math.round(beatFrames * 0.06), 0.022, 0.22, sustainStart, sustainEnd);

    addPluck(stems.bass, {
      start,
      length: Math.round(beatFrames * 0.72),
      frequency: midiToHz(key.rootMidi - 12),
      amplitude: 0.12,
      pan: 0,
      tone: "sine",
      sustainStart,
      sustainEnd
    });
    addPluck(stems.melody, {
      start,
      length: Math.round(beatFrames * 0.52),
      frequency: midiToHz(key.rootMidi + 12),
      amplitude: 0.105,
      pan: -0.28,
      tone: "piano_pluck",
      sustainStart,
      sustainEnd
    });
    addPluck(stems.melody, {
      start: start + Math.round(beatFrames * 0.5),
      length: Math.round(beatFrames * 0.48),
      frequency: midiToHz(key.rootMidi + 19),
      amplitude: 0.082,
      pan: 0.28,
      tone: "piano_pluck",
      sustainStart,
      sustainEnd
    });
    addPluck(stems.harmony, {
      start: start + Math.round(beatFrames * 0.25),
      length: Math.round(beatFrames * 0.36),
      frequency: midiToHz(key.rootMidi + (key.mode === "minor" ? 15 : 16)),
      amplitude: 0.052,
      pan: -0.42,
      tone: "pizzicato",
      sustainStart,
      sustainEnd
    });
    addPluck(stems.harmony, {
      start: start + Math.round(beatFrames * 0.75),
      length: Math.round(beatFrames * 0.32),
      frequency: midiToHz(key.rootMidi + 24),
      amplitude: 0.044,
      pan: 0.42,
      tone: "pizzicato",
      sustainStart,
      sustainEnd
    });
  }
  const fullMix = new Float64Array(frames * 2);
  const gains = { drums: 0.95, bass: 0.76, melody: 0.86, harmony: 0.72 };
  for (let index = 0; index < fullMix.length; index += 1) {
    const mixed =
      stems.drums[index] * gains.drums +
      stems.bass[index] * gains.bass +
      stems.melody[index] * gains.melody +
      stems.harmony[index] * gains.harmony;
    fullMix[index] = Math.tanh(mixed * 1.05) * 0.92;
  }
  return { stems, fullMix };
}

function synthesizeLongformBgm({ candidate, markerSession, style }) {
  const frames = candidate.duration_frames;
  const beatFrames = framesPerBeat(candidate.bpm);
  const key = parseKey(candidate.key);
  const loop = markerSession?.segments?.find((segment) => segment.role === "loop") ?? null;
  const sustainStart = loop?.playable_range?.start_frame ?? 0;
  const sustainEnd = loop?.playable_range?.end_frame ?? frames;
  const stems = Object.fromEntries(STEM_ORDER.map((stemId) => [stemId, new Float64Array(frames * 2)]));
  const totalBeats = Math.ceil(frames / beatFrames) + 1;
  for (let beat = 0; beat < totalBeats; beat += 1) {
    const start = beat * beatFrames;
    if (start >= frames) break;
    const section = sectionAtFrame(start, candidate, markerSession);
    const energy = longformEnergy(section);
    const rootMidi = progressionRootMidi({ rootMidi: key.rootMidi, mode: key.mode, beat });
    const phrase = Math.floor(beat / 16);
    if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.OPEN_CONSONANT_FELT_PIANO) {
      renderOpenConsonantBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd });
    } else if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.BRIGHT_PIZZICATO_CLOCKWORK) {
      renderBrightPizzicatoBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd });
    } else if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.DEEP_FELT_BASS_PULSE) {
      renderDeepFeltBassBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd });
    }
  }

  const fullMix = new Float64Array(frames * 2);
  for (let index = 0; index < fullMix.length; index += 1) {
    const mixed =
      stems.drums[index] * style.stem_gains.drums +
      stems.bass[index] * style.stem_gains.bass +
      stems.melody[index] * style.stem_gains.melody +
      stems.harmony[index] * style.stem_gains.harmony;
    fullMix[index] = Math.tanh(mixed * style.drive) * style.output_gain;
  }
  return { stems, fullMix };
}

function synthesizePremiumShortBgm({ candidate, markerSession, style }) {
  const frames = candidate.duration_frames;
  const beatFrames = framesPerBeat(candidate.bpm);
  const key = parseKey(candidate.key);
  const loop = markerSession?.segments?.find((segment) => segment.role === "loop") ?? null;
  const sustainStart = loop?.playable_range?.start_frame ?? 0;
  const sustainEnd = loop?.playable_range?.end_frame ?? frames;
  const stems = Object.fromEntries(STEM_ORDER.map((stemId) => [stemId, new Float64Array(frames * 2)]));
  const totalBeats = Math.ceil(frames / beatFrames) + 1;
  for (let beat = 0; beat < totalBeats; beat += 1) {
    const start = beat * beatFrames;
    if (start >= frames) break;
    const section = sectionAtFrame(start, candidate, markerSession);
    const energy = premiumShortEnergy(section);
    const rootMidi = progressionRootMidi({ rootMidi: key.rootMidi, mode: key.mode, beat });
    const phrase = Math.floor(beat / 8);
    if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.BEST_FELT_PIANO_NOCTURNE) {
      renderBestFeltPianoBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd });
    } else if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.BEST_CRYSTAL_PLUCK_ARP) {
      renderBestCrystalPluckBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd });
    } else if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.BEST_WARM_ANALOG_PULSE) {
      renderBestWarmAnalogBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd });
    }
  }

  const fullMix = new Float64Array(frames * 2);
  for (let index = 0; index < fullMix.length; index += 1) {
    const mixed =
      stems.drums[index] * style.stem_gains.drums +
      stems.bass[index] * style.stem_gains.bass +
      stems.melody[index] * style.stem_gains.melody +
      stems.harmony[index] * style.stem_gains.harmony;
    fullMix[index] = Math.tanh(mixed * style.drive) * style.output_gain;
  }
  applyStereoBloom(fullMix, {
    leftDelayFrames: Math.round(SAMPLE_RATE_HZ * style.bloom.left_delay_seconds),
    rightDelayFrames: Math.round(SAMPLE_RATE_HZ * style.bloom.right_delay_seconds),
    amount: style.bloom.amount
  });
  normalizePeakDbfs(fullMix, style.target_peak_dbfs);
  return { stems, fullMix };
}

function synthesizeMelodicGrooveBgm({ candidate, markerSession, style }) {
  const frames = candidate.duration_frames;
  const beatFrames = framesPerBeat(candidate.bpm);
  const barFrames = beatFrames * 4;
  const stepFrames = Math.round(barFrames / PX041_GRID_STEPS_PER_BAR);
  const key = parseKey(candidate.key);
  const loop = markerSession?.segments?.find((segment) => segment.role === "loop") ?? null;
  const sustainStart = loop?.playable_range?.start_frame ?? 0;
  const sustainEnd = loop?.playable_range?.end_frame ?? frames;
  const stems = Object.fromEntries(STEM_ORDER.map((stemId) => [stemId, new Float64Array(frames * 2)]));
  const totalBars = Math.ceil(frames / barFrames) + 1;
  for (let bar = 0; bar < totalBars; bar += 1) {
    const barStart = bar * barFrames;
    if (barStart >= frames) break;
    const section = sectionAtFrame(barStart, candidate, markerSession);
    const energy = melodicGrooveEnergy(section);
    const rootMidi = progressionRootMidi({ rootMidi: key.rootMidi, mode: key.mode, beat: bar * 4 });
    const phrase = Math.floor(bar / 4);
    if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.MELODIC_PIANO_GROOVE) {
      renderMelodicPianoGrooveBar(stems, {
        barStart,
        bar,
        stepFrames,
        rootMidi,
        phrase,
        energy,
        sustainStart,
        sustainEnd
      });
    } else if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.CRYSTAL_HOOK_GROOVE) {
      renderCrystalHookGrooveBar(stems, {
        barStart,
        bar,
        stepFrames,
        rootMidi,
        phrase,
        energy,
        sustainStart,
        sustainEnd
      });
    } else if (style.id === PROCEDURAL_BGM_STYLE_PROFILES.WARM_SYNTH_BASS_GROOVE) {
      renderWarmSynthBassGrooveBar(stems, {
        barStart,
        bar,
        stepFrames,
        rootMidi,
        phrase,
        energy,
        sustainStart,
        sustainEnd
      });
    }
  }

  const fullMix = new Float64Array(frames * 2);
  for (let index = 0; index < fullMix.length; index += 1) {
    const mixed =
      stems.drums[index] * style.stem_gains.drums +
      stems.bass[index] * style.stem_gains.bass +
      stems.melody[index] * style.stem_gains.melody +
      stems.harmony[index] * style.stem_gains.harmony;
    fullMix[index] = Math.tanh(mixed * style.drive) * style.output_gain;
  }
  applyStereoBloom(fullMix, {
    leftDelayFrames: Math.round(SAMPLE_RATE_HZ * style.bloom.left_delay_seconds),
    rightDelayFrames: Math.round(SAMPLE_RATE_HZ * style.bloom.right_delay_seconds),
    amount: style.bloom.amount
  });
  normalizePeakDbfs(fullMix, style.target_peak_dbfs);
  return { stems, fullMix };
}

function renderMelodicPianoGrooveBar(stems, { barStart, bar, stepFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  renderGrooveDrums(stems.drums, {
    barStart,
    stepFrames,
    energy,
    sustainStart,
    sustainEnd,
    kickSteps: [0, 6, 10, 14],
    snareSteps: [4, 12],
    hatSteps: [2, 6, 10, 14],
    ghostSnareSteps: [15],
    kickAmp: 0.105,
    snareAmp: 0.068,
    hatAmp: 0.014
  });
  const bassPattern = [
    { step: 0, interval: -24, length: 3, amp: 0.104 },
    { step: 3, interval: -12, length: 2, amp: 0.056 },
    { step: 6, interval: -17, length: 3, amp: 0.072 },
    { step: 10, interval: -24, length: 2.5, amp: 0.084 },
    { step: 13, interval: -12, length: 2, amp: 0.052 }
  ];
  for (const event of bassPattern) {
    addStepNote(stems.bass, {
      barStart,
      stepFrames,
      step: event.step,
      lengthSteps: event.length,
      rootMidi,
      interval: event.interval,
      amplitude: event.amp * energy.bass,
      pan: 0,
      tone: "round_bass",
      attackRatio: 0.03,
      decayRatio: 0.34,
      sustainLevel: 0.18,
      releaseRatio: 0.3,
      sustainStart,
      sustainEnd
    });
  }
  renderChordSupport(stems.harmony, {
    barStart,
    stepFrames,
    rootMidi,
    energy,
    sustainStart,
    sustainEnd,
    step: 0,
    lengthSteps: 7.5,
    intervals: [12, 19, 24],
    amplitude: 0.024,
    tone: "velvet_pad"
  });
  renderChordSupport(stems.harmony, {
    barStart,
    stepFrames,
    rootMidi,
    energy,
    sustainStart,
    sustainEnd,
    step: 8,
    lengthSteps: 5.5,
    intervals: [19, 24, 31],
    amplitude: 0.016,
    tone: "soft_felt_piano"
  });
  const motif = PX041_MELODIC_PIANO_MOTIFS[bar % PX041_MELODIC_PIANO_MOTIFS.length];
  for (const [index, note] of motif.entries()) {
    addStepNote(stems.melody, {
      barStart,
      stepFrames,
      step: note.step,
      lengthSteps: note.length,
      rootMidi,
      interval: note.interval + (phrase % 3 === 2 && index === 0 ? 7 : 0),
      amplitude: (index === 0 ? 0.096 : 0.064) * energy.melody,
      pan: index % 2 === 0 ? -0.12 : 0.1,
      tone: "soft_felt_piano",
      attackRatio: 0.018,
      decayRatio: 0.3,
      sustainLevel: 0.07,
      releaseRatio: 0.34,
      sustainStart,
      sustainEnd
    });
  }
}

function renderCrystalHookGrooveBar(stems, { barStart, bar, stepFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  renderGrooveDrums(stems.drums, {
    barStart,
    stepFrames,
    energy,
    sustainStart,
    sustainEnd,
    kickSteps: [0, 5, 8, 11, 14],
    snareSteps: [4, 12],
    hatSteps: [2, 6, 10, 14],
    ghostSnareSteps: [7, 15],
    kickAmp: 0.09,
    snareAmp: 0.06,
    hatAmp: 0.018
  });
  const bassPattern = [
    { step: 0, interval: -24, length: 2, amp: 0.078 },
    { step: 5, interval: -12, length: 1.5, amp: 0.046 },
    { step: 8, interval: -17, length: 2, amp: 0.058 },
    { step: 11, interval: -24, length: 2, amp: 0.064 },
    { step: 14, interval: -12, length: 1.5, amp: 0.04 }
  ];
  for (const event of bassPattern) {
    addStepNote(stems.bass, {
      barStart,
      stepFrames,
      step: event.step,
      lengthSteps: event.length,
      rootMidi,
      interval: event.interval,
      amplitude: event.amp * energy.bass,
      pan: 0,
      tone: "round_bass",
      attackRatio: 0.02,
      decayRatio: 0.25,
      sustainLevel: 0.06,
      releaseRatio: 0.28,
      sustainStart,
      sustainEnd
    });
  }
  const motif = PX041_CRYSTAL_HOOK_MOTIFS[bar % PX041_CRYSTAL_HOOK_MOTIFS.length];
  for (const [index, note] of motif.entries()) {
    addStepNote(stems.melody, {
      barStart,
      stepFrames,
      step: note.step,
      lengthSteps: note.length,
      rootMidi,
      interval: note.interval + (phrase % 2 === 1 && index === 3 ? 7 : 0),
      amplitude: (index === 0 ? 0.078 : 0.055) * energy.melody,
      pan: index % 2 === 0 ? -0.22 : 0.2,
      tone: "crystal_pluck",
      attackRatio: 0.012,
      decayRatio: 0.2,
      sustainLevel: 0.03,
      releaseRatio: 0.24,
      sustainStart,
      sustainEnd
    });
  }
  const counterPattern = [
    { step: 3, interval: 19, length: 1.5, pan: 0.28 },
    { step: 9, interval: 24, length: 1.5, pan: -0.26 },
    { step: 13, interval: 31, length: 1.8, pan: 0.18 }
  ];
  for (const event of counterPattern) {
    addStepNote(stems.harmony, {
      barStart,
      stepFrames,
      step: event.step,
      lengthSteps: event.length,
      rootMidi,
      interval: event.interval,
      amplitude: 0.032 * energy.harmony,
      pan: event.pan,
      tone: "soft_pluck",
      attackRatio: 0.014,
      decayRatio: 0.2,
      sustainLevel: 0.02,
      releaseRatio: 0.24,
      sustainStart,
      sustainEnd
    });
  }
}

function renderWarmSynthBassGrooveBar(stems, { barStart, bar, stepFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  renderGrooveDrums(stems.drums, {
    barStart,
    stepFrames,
    energy,
    sustainStart,
    sustainEnd,
    kickSteps: [0, 3, 6, 8, 10, 14],
    snareSteps: [4, 12],
    hatSteps: [2, 6, 10, 14, 15],
    ghostSnareSteps: [7],
    kickAmp: 0.095,
    snareAmp: 0.056,
    hatAmp: 0.013
  });
  const bassPattern = [
    { step: 0, interval: -24, length: 2.4, amp: 0.12 },
    { step: 3, interval: -24, length: 1.4, amp: 0.07 },
    { step: 6, interval: -17, length: 2, amp: 0.088 },
    { step: 8, interval: -12, length: 1.6, amp: 0.072 },
    { step: 10, interval: -24, length: 2.1, amp: 0.096 },
    { step: 14, interval: -17, length: 1.8, amp: 0.068 }
  ];
  for (const event of bassPattern) {
    addStepNote(stems.bass, {
      barStart,
      stepFrames,
      step: event.step,
      lengthSteps: event.length,
      rootMidi,
      interval: event.interval,
      amplitude: event.amp * energy.bass,
      pan: 0,
      tone: "warm_synth_bass",
      attackRatio: 0.025,
      decayRatio: 0.32,
      sustainLevel: 0.26,
      releaseRatio: 0.28,
      sustainStart,
      sustainEnd
    });
  }
  renderChordSupport(stems.harmony, {
    barStart,
    stepFrames,
    rootMidi,
    energy,
    sustainStart,
    sustainEnd,
    step: 0,
    lengthSteps: 8,
    intervals: [12, 19, 24],
    amplitude: 0.018,
    tone: "sine_pad"
  });
  renderChordSupport(stems.harmony, {
    barStart,
    stepFrames,
    rootMidi,
    energy,
    sustainStart,
    sustainEnd,
    step: 8,
    lengthSteps: 6,
    intervals: [7, 19, 24],
    amplitude: 0.014,
    tone: "sine_pad"
  });
  const motif = PX041_WARM_SYNTH_MOTIFS[bar % PX041_WARM_SYNTH_MOTIFS.length];
  for (const [index, note] of motif.entries()) {
    addStepNote(stems.melody, {
      barStart,
      stepFrames,
      step: note.step,
      lengthSteps: note.length,
      rootMidi,
      interval: note.interval + (phrase % 2 === 1 && index === motif.length - 1 ? 5 : 0),
      amplitude: (index === 0 ? 0.062 : 0.048) * energy.melody,
      pan: index % 2 === 0 ? -0.08 : 0.1,
      tone: "clean_lead",
      attackRatio: 0.025,
      decayRatio: 0.3,
      sustainLevel: 0.18,
      releaseRatio: 0.34,
      sustainStart,
      sustainEnd
    });
  }
}

function renderOpenConsonantBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  const barBeat = beat % 4;
  const downbeat = barBeat === 0;
  const evenBeat = beat % 2 === 0;
  const variation = phrase % 2 === 1 ? 5 : 0;
  if (downbeat) {
    addPluck(stems.bass, {
      start: start + Math.round(beatFrames * 0.02),
      length: Math.round(beatFrames * 0.34),
      frequency: midiToHz(rootMidi - 24),
      amplitude: 0.078 * energy.bass,
      pan: 0,
      tone: "round_bass",
      sustainStart,
      sustainEnd
    });
  }
  if (evenBeat) {
    addPluck(stems.melody, {
      start: start + Math.round(beatFrames * 0.08),
      length: Math.round(beatFrames * 0.42),
      frequency: midiToHz(rootMidi + 19 + variation),
      amplitude: (downbeat ? 0.105 : 0.062) * energy.melody,
      pan: downbeat ? -0.06 : 0.05,
      tone: "felt_piano",
      sustainStart,
      sustainEnd
    });
  } else {
    addPluck(stems.harmony, {
      start: start + Math.round(beatFrames * 0.22),
      length: Math.round(beatFrames * 0.26),
      frequency: midiToHz(rootMidi + 31),
      amplitude: 0.032 * energy.harmony,
      pan: 0.1,
      tone: "felt_piano",
      sustainStart,
      sustainEnd
    });
  }
  if (barBeat === 3 && energy.melody > 0.5) {
    addPluck(stems.harmony, {
      start: start + Math.round(beatFrames * 0.62),
      length: Math.round(beatFrames * 0.18),
      frequency: midiToHz(rootMidi + 24),
      amplitude: 0.02 * energy.harmony,
      pan: -0.12,
      tone: "felt_piano",
      sustainStart,
      sustainEnd
    });
  }
}

function renderBrightPizzicatoBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  const barBeat = beat % 4;
  const phraseLift = phrase % 2 === 0 ? 0 : 7;
  if (barBeat === 0 || barBeat === 2) {
    addPluck(stems.bass, {
      start: start + Math.round(beatFrames * 0.03),
      length: Math.round(beatFrames * 0.28),
      frequency: midiToHz(rootMidi - 24),
      amplitude: 0.055 * energy.bass,
      pan: 0,
      tone: "round_bass",
      sustainStart,
      sustainEnd
    });
  }
  addPluck(stems.melody, {
    start: start + Math.round(beatFrames * 0.04),
    length: Math.round(beatFrames * 0.18),
    frequency: midiToHz(rootMidi + 12 + phraseLift),
    amplitude: 0.056 * energy.melody,
    pan: barBeat % 2 === 0 ? -0.28 : 0.24,
    tone: "soft_pluck",
    sustainStart,
    sustainEnd
  });
  addPluck(stems.harmony, {
    start: start + Math.round(beatFrames * 0.48),
    length: Math.round(beatFrames * 0.16),
    frequency: midiToHz(rootMidi + (barBeat === 1 ? 31 : 19)),
    amplitude: 0.046 * energy.harmony,
    pan: barBeat % 2 === 0 ? 0.32 : -0.2,
    tone: "pizzicato",
    sustainStart,
    sustainEnd
  });
  if (barBeat === 3 && energy.melody > 0.65) {
    addPluck(stems.drums, {
      start: start + Math.round(beatFrames * 0.73),
      length: Math.round(beatFrames * 0.08),
      frequency: midiToHz(rootMidi + 36),
      amplitude: 0.017 * energy.melody,
      pan: 0.04,
      tone: "glass_tine",
      sustainStart,
      sustainEnd
    });
  }
}

function renderDeepFeltBassBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  const barBeat = beat % 4;
  const downbeat = barBeat === 0;
  const halfBeat = beat % 2 === 0;
  const phraseDrop = phrase % 3 === 2 ? -5 : 0;
  if (halfBeat) {
    addPluck(stems.bass, {
      start: start + Math.round(beatFrames * 0.02),
      length: Math.round(beatFrames * (downbeat ? 0.62 : 0.42)),
      frequency: midiToHz(rootMidi - 24 + phraseDrop),
      amplitude: (downbeat ? 0.09 : 0.05) * energy.bass,
      pan: 0,
      tone: "round_bass",
      sustainStart,
      sustainEnd
    });
  }
  if (downbeat || barBeat === 2) {
    addPluck(stems.melody, {
      start: start + Math.round(beatFrames * 0.14),
      length: Math.round(beatFrames * 0.5),
      frequency: midiToHz(rootMidi + (downbeat ? 12 : 19)),
      amplitude: 0.056 * energy.melody,
      pan: downbeat ? -0.08 : 0.08,
      tone: "warm_piano",
      sustainStart,
      sustainEnd
    });
  }
  if (barBeat === 1 || barBeat === 3) {
    addPluck(stems.harmony, {
      start: start + Math.round(beatFrames * 0.36),
      length: Math.round(beatFrames * 0.34),
      frequency: midiToHz(rootMidi + (barBeat === 1 ? 24 : 31)),
      amplitude: 0.026 * energy.harmony,
      pan: barBeat === 1 ? 0.18 : -0.14,
      tone: "felt_piano",
      sustainStart,
      sustainEnd
    });
  }
}

function renderBestFeltPianoBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  const barBeat = beat % 4;
  const downbeat = barBeat === 0;
  const evenBeat = beat % 2 === 0;
  const phraseLift = phrase % 3 === 2 ? 7 : 0;
  if (downbeat) {
    addShapedNote(stems.bass, {
      start: start + Math.round(beatFrames * 0.012),
      length: Math.round(beatFrames * 1.15),
      frequency: midiToHz(rootMidi - 24),
      amplitude: 0.052 * energy.bass,
      pan: 0,
      tone: "sub_bass_round",
      attackRatio: 0.035,
      decayRatio: 0.34,
      sustainLevel: 0.18,
      releaseRatio: 0.38,
      sustainStart,
      sustainEnd
    });
    addShapedNote(stems.harmony, {
      start: start + Math.round(beatFrames * 0.04),
      length: Math.round(beatFrames * 3.15),
      frequency: midiToHz(rootMidi + 12),
      amplitude: 0.015 * energy.harmony,
      pan: -0.14,
      tone: "velvet_pad",
      attackRatio: 0.18,
      decayRatio: 0.4,
      sustainLevel: 0.42,
      releaseRatio: 0.35,
      sustainStart,
      sustainEnd
    });
    addShapedNote(stems.harmony, {
      start: start + Math.round(beatFrames * 0.08),
      length: Math.round(beatFrames * 3.05),
      frequency: midiToHz(rootMidi + 19),
      amplitude: 0.011 * energy.harmony,
      pan: 0.16,
      tone: "velvet_pad",
      attackRatio: 0.2,
      decayRatio: 0.38,
      sustainLevel: 0.36,
      releaseRatio: 0.32,
      sustainStart,
      sustainEnd
    });
  }
  if (evenBeat) {
    addShapedNote(stems.melody, {
      start: start + Math.round(beatFrames * (downbeat ? 0.08 : 0.14)),
      length: Math.round(beatFrames * 0.92),
      frequency: midiToHz(rootMidi + (downbeat ? 24 : 19 + phraseLift)),
      amplitude: (downbeat ? 0.082 : 0.048) * energy.melody,
      pan: downbeat ? -0.045 : 0.035,
      tone: "soft_felt_piano",
      attackRatio: 0.018,
      decayRatio: 0.34,
      sustainLevel: 0.08,
      releaseRatio: 0.42,
      sustainStart,
      sustainEnd
    });
  }
  if (barBeat === 3) {
    addShapedNote(stems.melody, {
      start: start + Math.round(beatFrames * 0.58),
      length: Math.round(beatFrames * 0.58),
      frequency: midiToHz(rootMidi + 31),
      amplitude: 0.025 * energy.melody,
      pan: 0.08,
      tone: "soft_felt_piano",
      attackRatio: 0.018,
      decayRatio: 0.3,
      sustainLevel: 0.04,
      releaseRatio: 0.36,
      sustainStart,
      sustainEnd
    });
  }
}

function renderBestCrystalPluckBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  const barBeat = beat % 4;
  const downbeat = barBeat === 0;
  const phraseLift = phrase % 2 === 1 ? 7 : 0;
  const arpeggio = [12, 19, 24, 31, 36, 31, 24, 19];
  if (downbeat || barBeat === 2) {
    addShapedNote(stems.bass, {
      start: start + Math.round(beatFrames * 0.018),
      length: Math.round(beatFrames * 0.74),
      frequency: midiToHz(rootMidi - 24),
      amplitude: (downbeat ? 0.044 : 0.032) * energy.bass,
      pan: 0,
      tone: "round_bass",
      attackRatio: 0.018,
      decayRatio: 0.24,
      sustainLevel: 0.08,
      releaseRatio: 0.32,
      sustainStart,
      sustainEnd
    });
  }
  for (let step = 0; step < 2; step += 1) {
    const note = arpeggio[(beat * 2 + step + phrase) % arpeggio.length] + (step === 1 && phraseLift ? phraseLift - 7 : 0);
    addShapedNote(stems.melody, {
      start: start + Math.round(beatFrames * (step === 0 ? 0.06 : 0.52)),
      length: Math.round(beatFrames * 0.34),
      frequency: midiToHz(rootMidi + note),
      amplitude: (step === 0 ? 0.044 : 0.034) * energy.melody,
      pan: step === 0 ? -0.18 : 0.2,
      tone: "crystal_pluck",
      attackRatio: 0.012,
      decayRatio: 0.24,
      sustainLevel: 0.04,
      releaseRatio: 0.28,
      sustainStart,
      sustainEnd
    });
  }
  if (barBeat === 1 || barBeat === 3) {
    addShapedNote(stems.harmony, {
      start: start + Math.round(beatFrames * 0.28),
      length: Math.round(beatFrames * 0.42),
      frequency: midiToHz(rootMidi + (barBeat === 1 ? 31 : 24)),
      amplitude: 0.024 * energy.harmony,
      pan: barBeat === 1 ? 0.26 : -0.22,
      tone: "soft_pluck",
      attackRatio: 0.014,
      decayRatio: 0.22,
      sustainLevel: 0.03,
      releaseRatio: 0.3,
      sustainStart,
      sustainEnd
    });
  }
  if (barBeat === 3) {
    addShapedNote(stems.drums, {
      start: start + Math.round(beatFrames * 0.76),
      length: Math.round(beatFrames * 0.11),
      frequency: midiToHz(rootMidi + 43),
      amplitude: 0.011 * energy.melody,
      pan: 0.04,
      tone: "muted_tick",
      attackRatio: 0.01,
      decayRatio: 0.12,
      sustainLevel: 0,
      releaseRatio: 0.2,
      sustainStart,
      sustainEnd
    });
  }
}

function renderBestWarmAnalogBeat(stems, { start, beat, beatFrames, rootMidi, phrase, energy, sustainStart, sustainEnd }) {
  const barBeat = beat % 4;
  const downbeat = barBeat === 0;
  const halfBeat = beat % 2 === 0;
  const phraseDrop = phrase % 3 === 2 ? -5 : 0;
  addShapedNote(stems.bass, {
    start: start + Math.round(beatFrames * 0.012),
    length: Math.round(beatFrames * (halfBeat ? 0.78 : 0.48)),
    frequency: midiToHz(rootMidi - 24 + phraseDrop),
    amplitude: (downbeat ? 0.066 : halfBeat ? 0.048 : 0.032) * energy.bass,
    pan: 0,
    tone: "sub_bass_round",
    attackRatio: 0.028,
    decayRatio: 0.32,
    sustainLevel: 0.24,
    releaseRatio: 0.3,
    sustainStart,
    sustainEnd
  });
  if (downbeat || barBeat === 2) {
    addShapedNote(stems.melody, {
      start: start + Math.round(beatFrames * 0.16),
      length: Math.round(beatFrames * 1.05),
      frequency: midiToHz(rootMidi + (downbeat ? 12 : 19)),
      amplitude: 0.056 * energy.melody,
      pan: downbeat ? -0.08 : 0.08,
      tone: "warm_piano",
      attackRatio: 0.026,
      decayRatio: 0.34,
      sustainLevel: 0.1,
      releaseRatio: 0.42,
      sustainStart,
      sustainEnd
    });
  }
  if (downbeat) {
    addShapedNote(stems.harmony, {
      start: start + Math.round(beatFrames * 0.08),
      length: Math.round(beatFrames * 3.4),
      frequency: midiToHz(rootMidi + 24),
      amplitude: 0.012 * energy.harmony,
      pan: 0.12,
      tone: "velvet_pad",
      attackRatio: 0.22,
      decayRatio: 0.4,
      sustainLevel: 0.34,
      releaseRatio: 0.38,
      sustainStart,
      sustainEnd
    });
  }
  if (barBeat === 1 || barBeat === 3) {
    addShapedNote(stems.melody, {
      start: start + Math.round(beatFrames * 0.52),
      length: Math.round(beatFrames * 0.48),
      frequency: midiToHz(rootMidi + (barBeat === 1 ? 31 : 24)),
      amplitude: 0.026 * energy.melody,
      pan: barBeat === 1 ? 0.14 : -0.1,
      tone: "soft_felt_piano",
      attackRatio: 0.018,
      decayRatio: 0.26,
      sustainLevel: 0.04,
      releaseRatio: 0.32,
      sustainStart,
      sustainEnd
    });
  }
}

function resolveStyleProfile(styleProfile) {
  const profile = String(styleProfile ?? PROCEDURAL_BGM_STYLE_PROFILES.CLEAR_PULSE);
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.CLEAR_PULSE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.CLEAR_PULSE,
      machine_profile: "clear_rhythm_separated_layers",
      instrument_groups: ["piano_pluck", "pizzicato_pulse", "soft_bass", "light_percussion"],
      stem_gains: { drums: 0.95, bass: 0.76, melody: 0.86, harmony: 0.72 },
      drive: 1.05,
      output_gain: 0.92
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.OPEN_CONSONANT_FELT_PIANO) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.OPEN_CONSONANT_FELT_PIANO,
      machine_profile: "open_low_mid_consonant_felt_piano",
      instrument_groups: ["felt_piano_consonant", "round_bass_anchor", "sparse_phrase_variation"],
      stem_gains: { drums: 0, bass: 0.84, melody: 0.98, harmony: 0.72 },
      drive: 1.0,
      output_gain: 0.9
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.BRIGHT_PIZZICATO_CLOCKWORK) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.BRIGHT_PIZZICATO_CLOCKWORK,
      machine_profile: "bright_plucked_clockwork_pulse",
      instrument_groups: ["soft_pluck_motif", "pizzicato_counterpulse", "light_glass_tick", "round_bass_anchor"],
      stem_gains: { drums: 0.42, bass: 0.7, melody: 0.92, harmony: 0.82 },
      drive: 1.12,
      output_gain: 1.36
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.DEEP_FELT_BASS_PULSE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.DEEP_FELT_BASS_PULSE,
      machine_profile: "deep_felt_half_time_pulse",
      instrument_groups: ["round_bass_pulse", "warm_piano_low_motif", "felt_piano_air"],
      stem_gains: { drums: 0, bass: 0.92, melody: 0.78, harmony: 0.58 },
      drive: 1.08,
      output_gain: 1.24
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.BEST_FELT_PIANO_NOCTURNE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.BEST_FELT_PIANO_NOCTURNE,
      form: "premium_short",
      machine_profile: "best_effort_short_soft_felt_piano_nocturne",
      instrument_groups: ["soft_felt_piano_motif", "velvet_pad_air", "sub_bass_round_anchor"],
      stem_gains: { drums: 0, bass: 0.86, melody: 1.04, harmony: 0.64 },
      drive: 0.98,
      output_gain: 1.08,
      target_peak_dbfs: -14.2,
      bloom: { left_delay_seconds: 0.072, right_delay_seconds: 0.118, amount: 0.052 }
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.BEST_CRYSTAL_PLUCK_ARP) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.BEST_CRYSTAL_PLUCK_ARP,
      form: "premium_short",
      machine_profile: "best_effort_short_crystal_pluck_arp",
      instrument_groups: ["crystal_pluck_arpeggio", "soft_pluck_counterline", "round_bass_anchor", "muted_tick"],
      stem_gains: { drums: 0.34, bass: 0.66, melody: 0.98, harmony: 0.72 },
      drive: 1.02,
      output_gain: 1.12,
      target_peak_dbfs: -14.8,
      bloom: { left_delay_seconds: 0.048, right_delay_seconds: 0.084, amount: 0.036 }
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.BEST_WARM_ANALOG_PULSE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.BEST_WARM_ANALOG_PULSE,
      form: "premium_short",
      machine_profile: "best_effort_short_warm_analog_bass_pulse",
      instrument_groups: ["warm_sub_bass_pulse", "warm_piano_answer", "velvet_pad_support"],
      stem_gains: { drums: 0, bass: 0.84, melody: 0.9, harmony: 0.52 },
      drive: 1.04,
      output_gain: 1.08,
      target_peak_dbfs: -14.5,
      bloom: { left_delay_seconds: 0.096, right_delay_seconds: 0.142, amount: 0.044 }
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.MELODIC_PIANO_GROOVE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.MELODIC_PIANO_GROOVE,
      form: "melodic_groove",
      machine_profile: "melodic_piano_groove_songform",
      instrument_groups: ["four_bar_melody_motif", "backbeat_drums", "syncopated_round_bass", "chord_support"],
      stem_gains: { drums: 0.74, bass: 0.8, melody: 1.08, harmony: 0.58 },
      drive: 1.04,
      output_gain: 1.12,
      target_peak_dbfs: -13.8,
      pattern_period_beats: 16,
      bloom: { left_delay_seconds: 0.052, right_delay_seconds: 0.088, amount: 0.032 },
      music_features: {
        rhythm_grid: "16th_note",
        has_backbeat: true,
        has_syncopated_bass: true,
        has_melody_motif: true,
        motif_period_bars: 4,
        songform: "intro_core_outro"
      }
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.CRYSTAL_HOOK_GROOVE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.CRYSTAL_HOOK_GROOVE,
      form: "melodic_groove",
      machine_profile: "crystal_hook_groove_songform",
      instrument_groups: ["crystal_hook_motif", "backbeat_drums", "syncopated_pluck_bass", "counter_pluck"],
      stem_gains: { drums: 0.76, bass: 0.72, melody: 1.0, harmony: 0.64 },
      drive: 1.02,
      output_gain: 1.14,
      target_peak_dbfs: -14.0,
      pattern_period_beats: 16,
      bloom: { left_delay_seconds: 0.044, right_delay_seconds: 0.078, amount: 0.026 },
      music_features: {
        rhythm_grid: "16th_note",
        has_backbeat: true,
        has_syncopated_bass: true,
        has_melody_motif: true,
        motif_period_bars: 4,
        songform: "intro_core_outro"
      }
    };
  }
  if (profile === PROCEDURAL_BGM_STYLE_PROFILES.WARM_SYNTH_BASS_GROOVE) {
    return {
      id: PROCEDURAL_BGM_STYLE_PROFILES.WARM_SYNTH_BASS_GROOVE,
      form: "melodic_groove",
      machine_profile: "warm_synth_bass_groove_songform",
      instrument_groups: ["warm_synth_bass_ostinato", "backbeat_drums", "clean_lead_answer", "warm_pad_support"],
      stem_gains: { drums: 0.68, bass: 0.92, melody: 0.82, harmony: 0.5 },
      drive: 1.08,
      output_gain: 1.1,
      target_peak_dbfs: -13.6,
      pattern_period_beats: 16,
      bloom: { left_delay_seconds: 0.064, right_delay_seconds: 0.104, amount: 0.03 },
      music_features: {
        rhythm_grid: "16th_note",
        has_backbeat: true,
        has_syncopated_bass: true,
        has_melody_motif: true,
        motif_period_bars: 4,
        songform: "intro_core_outro"
      }
    };
  }
  throw new ProceduralBgmRendererError(PROCEDURAL_BGM_CODES.CANDIDATE_INVALID, "Unknown procedural BGM style profile", {
    style_profile: styleProfile
  });
}

function describeLongStructure({ candidate, markerSession, style }) {
  const beatFrames = framesPerBeat(candidate.bpm);
  const sourceSegments = markerSession?.segments?.length ? markerSession.segments : candidate.segments;
  return sourceSegments.map((segment) => ({
    role: segment.role,
    start_seconds: Number((segment.range.start_frame / SAMPLE_RATE_HZ).toFixed(3)),
    end_seconds: Number((segment.range.end_frame / SAMPLE_RATE_HZ).toFixed(3)),
    approximate_bars: Number(((segment.range.end_frame - segment.range.start_frame) / (beatFrames * 4)).toFixed(2)),
    arrangement_focus: longStructureFocus(segment.role, style.id)
  }));
}

function longStructureFocus(role, styleId) {
  if (role === "intro") return "sparse motif introduction with low-density entry";
  if (role === "outro") return "reduced ending that removes accents before fade";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.MELODIC_PIANO_GROOVE) return "four-bar piano melody over backbeat drums and syncopated bass";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.CRYSTAL_HOOK_GROOVE) return "four-bar crystal hook over backbeat groove and counter plucks";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.WARM_SYNTH_BASS_GROOVE) return "warm bass ostinato groove with short lead answer motif";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.BEST_FELT_PIANO_NOCTURNE) return "short best-effort felt-piano core phrase with minimal accompaniment";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.BEST_CRYSTAL_PLUCK_ARP) return "short best-effort crystal pluck arpeggio with clean register separation";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.BEST_WARM_ANALOG_PULSE) return "short best-effort warm bass pulse with restrained piano answers";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.BRIGHT_PIZZICATO_CLOCKWORK) return "clockwork loop with alternating plucked registers";
  if (styleId === PROCEDURAL_BGM_STYLE_PROFILES.DEEP_FELT_BASS_PULSE) return "half-time bass loop with restrained felt-piano answers";
  return "open consonant loop with felt-piano phrase variation";
}

function sectionAtFrame(frame, candidate, markerSession) {
  const sourceSegments = markerSession?.segments?.length ? markerSession.segments : candidate.segments;
  const segment =
    sourceSegments.find((item) => frame >= item.range.start_frame && frame < item.range.end_frame) ??
    sourceSegments[sourceSegments.length - 1];
  const start = segment?.range?.start_frame ?? 0;
  const end = Math.max(start + 1, segment?.range?.end_frame ?? candidate.duration_frames);
  return {
    role: segment?.role ?? "full",
    progress: (frame - start) / (end - start)
  };
}

function longformEnergy(section) {
  if (section.role === "intro") {
    const rise = smoothstep(section.progress);
    return {
      bass: 0.34 + rise * 0.42,
      melody: 0.22 + rise * 0.62,
      harmony: 0.08 + rise * 0.48
    };
  }
  if (section.role === "outro") {
    const fall = 1 - smoothstep(section.progress);
    return {
      bass: 0.18 + fall * 0.5,
      melody: 0.16 + fall * 0.48,
      harmony: 0.04 + fall * 0.32
    };
  }
  return { bass: 1, melody: 1, harmony: 0.86 };
}

function premiumShortEnergy(section) {
  if (section.role === "intro") {
    const rise = smoothstep(section.progress);
    return {
      bass: 0.22 + rise * 0.5,
      melody: 0.28 + rise * 0.68,
      harmony: 0.12 + rise * 0.46
    };
  }
  if (section.role === "outro") {
    const fall = 1 - smoothstep(section.progress);
    return {
      bass: 0.18 + fall * 0.5,
      melody: 0.16 + fall * 0.62,
      harmony: 0.08 + fall * 0.42
    };
  }
  return { bass: 0.98, melody: 1, harmony: 0.78 };
}

function melodicGrooveEnergy(section) {
  if (section.role === "intro") {
    const rise = smoothstep(section.progress);
    return {
      drums: 0.2 + rise * 0.62,
      bass: 0.3 + rise * 0.58,
      melody: 0.38 + rise * 0.6,
      harmony: 0.16 + rise * 0.42
    };
  }
  if (section.role === "outro") {
    const fall = 1 - smoothstep(section.progress);
    return {
      drums: 0.16 + fall * 0.58,
      bass: 0.22 + fall * 0.58,
      melody: 0.24 + fall * 0.62,
      harmony: 0.08 + fall * 0.38
    };
  }
  return { drums: 1, bass: 0.96, melody: 1, harmony: 0.74 };
}

function progressionRootMidi({ rootMidi, mode, beat }) {
  const minorProgression = [0, -4, -2, -5];
  const majorProgression = [0, -5, -3, -7];
  const progression = mode === "minor" ? minorProgression : majorProgression;
  return rootMidi + (progression[Math.floor(beat / 8) % progression.length] ?? 0);
}

function addPluck(target, { start, length, frequency, amplitude, pan, tone, sustainStart, sustainEnd }) {
  if (length <= 0) return;
  const [leftGain, rightGain] = panGains(pan);
  const attackFrames = Math.max(12, Math.round(length * 0.015));
  const decayFrames = Math.max(1, length * 0.28);
  for (let offset = 0; offset < length; offset += 1) {
    const frame = start + offset;
    const sampleIndex = frame * 2;
    if (sampleIndex + 1 >= target.length || frame < 0) continue;
    const attack = Math.min(1, offset / attackFrames);
    const decay = Math.exp(-offset / decayFrames);
    const envelope = attack * decay * sectionGain(frame, sustainStart, sustainEnd, target.length / 2);
    const phase = (2 * Math.PI * frequency * offset) / SAMPLE_RATE_HZ;
    const value = amplitude * envelope * toneSample(tone, phase);
    target[sampleIndex] += value * leftGain;
    target[sampleIndex + 1] += value * rightGain;
  }
}

function renderGrooveDrums(
  target,
  { barStart, stepFrames, energy, sustainStart, sustainEnd, kickSteps, snareSteps, hatSteps, ghostSnareSteps, kickAmp, snareAmp, hatAmp }
) {
  for (const step of kickSteps) {
    addKick(target, barStart + Math.round(step * stepFrames), Math.round(stepFrames * 1.45), kickAmp * energy.drums, sustainStart, sustainEnd);
  }
  for (const step of snareSteps) {
    addSnare(target, {
      start: barStart + Math.round(step * stepFrames),
      length: Math.round(stepFrames * 0.9),
      amplitude: snareAmp * energy.drums,
      sustainStart,
      sustainEnd
    });
  }
  for (const step of ghostSnareSteps) {
    addSnare(target, {
      start: barStart + Math.round(step * stepFrames),
      length: Math.round(stepFrames * 0.55),
      amplitude: snareAmp * 0.26 * energy.drums,
      sustainStart,
      sustainEnd
    });
  }
  for (const step of hatSteps) {
    addClosedHat(target, {
      start: barStart + Math.round(step * stepFrames),
      length: Math.round(stepFrames * 0.26),
      amplitude: hatAmp * energy.drums,
      pan: step % 4 === 2 ? -0.18 : 0.18,
      sustainStart,
      sustainEnd
    });
  }
}

function renderChordSupport(target, { barStart, stepFrames, rootMidi, energy, sustainStart, sustainEnd, step, lengthSteps, intervals, amplitude, tone }) {
  intervals.forEach((interval, index) => {
    addStepNote(target, {
      barStart,
      stepFrames,
      step,
      lengthSteps,
      rootMidi,
      interval,
      amplitude: amplitude * (1 - index * 0.14) * energy.harmony,
      pan: index === 0 ? -0.16 : index === 1 ? 0.14 : 0.02,
      tone,
      attackRatio: tone === "sine_pad" || tone === "velvet_pad" ? 0.16 : 0.024,
      decayRatio: 0.38,
      sustainLevel: tone === "sine_pad" || tone === "velvet_pad" ? 0.42 : 0.08,
      releaseRatio: 0.34,
      sustainStart,
      sustainEnd
    });
  });
}

function addStepNote(
  target,
  {
    barStart,
    stepFrames,
    step,
    lengthSteps,
    rootMidi,
    interval,
    amplitude,
    pan,
    tone,
    attackRatio,
    decayRatio,
    sustainLevel,
    releaseRatio,
    sustainStart,
    sustainEnd
  }
) {
  addShapedNote(target, {
    start: barStart + Math.round(step * stepFrames),
    length: Math.max(1, Math.round(lengthSteps * stepFrames)),
    frequency: midiToHz(rootMidi + interval),
    amplitude,
    pan,
    tone,
    attackRatio,
    decayRatio,
    sustainLevel,
    releaseRatio,
    sustainStart,
    sustainEnd
  });
}

function addShapedNote(
  target,
  { start, length, frequency, amplitude, pan, tone, attackRatio, decayRatio, sustainLevel, releaseRatio, sustainStart, sustainEnd }
) {
  if (length <= 0) return;
  const [leftGain, rightGain] = panGains(pan);
  const attackFrames = Math.max(12, Math.round(length * attackRatio));
  const decayFrames = Math.max(1, Math.round(length * decayRatio));
  const releaseFrames = Math.max(1, Math.round(length * releaseRatio));
  for (let offset = 0; offset < length; offset += 1) {
    const frame = start + offset;
    const sampleIndex = frame * 2;
    if (sampleIndex + 1 >= target.length || frame < 0) continue;
    const attack = Math.min(1, offset / attackFrames);
    const decay = sustainLevel + (1 - sustainLevel) * Math.exp(-Math.max(0, offset - attackFrames) / decayFrames);
    const releaseStart = Math.max(0, length - releaseFrames);
    const release = offset >= releaseStart ? 1 - smoothstep((offset - releaseStart) / releaseFrames) : 1;
    const envelope = attack * decay * release * sectionGain(frame, sustainStart, sustainEnd, target.length / 2);
    const phase = (2 * Math.PI * frequency * offset) / SAMPLE_RATE_HZ;
    const value = amplitude * envelope * toneSample(tone, phase);
    target[sampleIndex] += value * leftGain;
    target[sampleIndex + 1] += value * rightGain;
  }
}

function applyStereoBloom(samples, { leftDelayFrames, rightDelayFrames, amount }) {
  if (amount <= 0) return;
  const dry = Float64Array.from(samples);
  for (let frame = 0; frame < samples.length / 2; frame += 1) {
    const index = frame * 2;
    const leftEchoIndex = (frame - leftDelayFrames) * 2 + 1;
    const rightEchoIndex = (frame - rightDelayFrames) * 2;
    const leftEcho = leftEchoIndex >= 0 ? dry[leftEchoIndex] : 0;
    const rightEcho = rightEchoIndex >= 0 ? dry[rightEchoIndex] : 0;
    samples[index] = samples[index] * (1 - amount * 0.28) + leftEcho * amount;
    samples[index + 1] = samples[index + 1] * (1 - amount * 0.28) + rightEcho * amount;
  }
}

function normalizePeakDbfs(samples, targetDbfs) {
  const targetPeak = dbfsToLinear(targetDbfs);
  let peak = 0;
  for (const sample of samples) peak = Math.max(peak, Math.abs(sample));
  if (peak <= 0) return;
  const gain = targetPeak / peak;
  for (let index = 0; index < samples.length; index += 1) {
    samples[index] = Math.tanh(samples[index] * gain * 1.01) * 0.99;
  }
}

function addKick(target, start, length, amplitude, sustainStart, sustainEnd) {
  for (let offset = 0; offset < length; offset += 1) {
    const frame = start + offset;
    const sampleIndex = frame * 2;
    if (sampleIndex + 1 >= target.length || frame < 0) continue;
    const t = offset / SAMPLE_RATE_HZ;
    const sweep = 96 - 42 * Math.min(1, offset / Math.max(1, length));
    const envelope = Math.exp(-offset / Math.max(1, length * 0.22)) * sectionGain(frame, sustainStart, sustainEnd, target.length / 2);
    const value = amplitude * envelope * Math.sin(2 * Math.PI * sweep * t);
    target[sampleIndex] += value * 0.72;
    target[sampleIndex + 1] += value * 0.72;
  }
}

function addSnare(target, { start, length, amplitude, sustainStart, sustainEnd }) {
  addNoiseBurst(target, start, length, amplitude, 0, sustainStart, sustainEnd);
  addShapedNote(target, {
    start,
    length: Math.round(length * 1.15),
    frequency: 178,
    amplitude: amplitude * 0.48,
    pan: 0,
    tone: "snare_body",
    attackRatio: 0.012,
    decayRatio: 0.18,
    sustainLevel: 0,
    releaseRatio: 0.3,
    sustainStart,
    sustainEnd
  });
}

function addClosedHat(target, { start, length, amplitude, pan, sustainStart, sustainEnd }) {
  addNoiseBurst(target, start, length, amplitude, pan, sustainStart, sustainEnd);
}

function addNoiseBurst(target, start, length, amplitude, pan, sustainStart, sustainEnd) {
  const [leftGain, rightGain] = panGains(pan);
  for (let offset = 0; offset < length; offset += 1) {
    const frame = start + offset;
    const sampleIndex = frame * 2;
    if (sampleIndex + 1 >= target.length || frame < 0) continue;
    const envelope = Math.exp(-offset / Math.max(1, length * 0.18)) * sectionGain(frame, sustainStart, sustainEnd, target.length / 2);
    const value = amplitude * envelope * highPassedNoise(frame);
    target[sampleIndex] += value * leftGain;
    target[sampleIndex + 1] += value * rightGain;
  }
}

function toneSample(tone, phase) {
  if (tone === "sine") return Math.sin(phase);
  if (tone === "round_bass") return Math.sin(phase) * 0.95 + Math.sin(phase * 2) * 0.04;
  if (tone === "sub_bass_round") return Math.sin(phase) * 0.975 + Math.sin(phase * 2) * 0.025;
  if (tone === "felt_piano") return Math.sin(phase) * 0.88 + Math.sin(phase * 2) * 0.05 + triangle(phase * 0.5) * 0.03;
  if (tone === "soft_felt_piano") return Math.sin(phase) * 0.91 + Math.sin(phase * 2) * 0.035 + triangle(phase * 0.5) * 0.018;
  if (tone === "warm_piano") return Math.sin(phase) * 0.82 + Math.sin(phase * 2) * 0.08 + triangle(phase * 0.5) * 0.06;
  if (tone === "soft_pluck") return Math.sin(phase) * 0.68 + triangle(phase) * 0.22 + Math.sin(phase * 2) * 0.08;
  if (tone === "crystal_pluck") return Math.sin(phase) * 0.74 + Math.sin(phase * 2.003) * 0.08 + triangle(phase) * 0.055;
  if (tone === "glass_tine") return Math.sin(phase) * 0.74 + Math.sin(phase * 2.01) * 0.1 + Math.sin(phase * 3.99) * 0.04;
  if (tone === "muted_tick") return Math.sin(phase) * 0.64 + Math.sin(phase * 2.01) * 0.045 + highShape(phase) * 0.06;
  if (tone === "velvet_pad") return Math.sin(phase) * 0.88 + Math.sin(phase * 0.5) * 0.07 + Math.sin(phase * 2) * 0.025;
  if (tone === "sine_pad") return Math.sin(phase) * 0.92 + Math.sin(phase * 0.5) * 0.05 + Math.sin(phase * 1.5) * 0.02;
  if (tone === "clean_lead") return Math.sin(phase) * 0.82 + triangle(phase) * 0.09 + Math.sin(phase * 2) * 0.05;
  if (tone === "warm_synth_bass") return Math.sin(phase) * 0.88 + triangle(phase) * 0.08 + Math.sin(phase * 2) * 0.045;
  if (tone === "snare_body") return Math.sin(phase) * 0.62 + Math.sin(phase * 1.52) * 0.22 + Math.sin(phase * 2.02) * 0.08;
  if (tone === "pizzicato") return 0.82 * triangle(phase) + 0.18 * Math.sin(phase * 2);
  return 0.72 * Math.sin(phase) + 0.2 * Math.sin(phase * 2) + 0.08 * triangle(phase * 0.5);
}

function triangle(phase) {
  return (2 / Math.PI) * Math.asin(Math.sin(phase));
}

function highShape(phase) {
  return Math.sin(phase * 3.02) * 0.7 + Math.sin(phase * 5.01) * 0.3;
}

function highPassedNoise(frame) {
  return deterministicNoise(frame) - 0.72 * deterministicNoise(frame - 1);
}

function deterministicNoise(frame) {
  let value = (frame | 0) ^ 0x9e3779b9;
  value = Math.imul(value ^ (value >>> 16), 0x7feb352d);
  value = Math.imul(value ^ (value >>> 15), 0x846ca68b);
  value = (value ^ (value >>> 16)) >>> 0;
  return value / 0xffffffff * 2 - 1;
}

function sectionGain(frame, sustainStart, sustainEnd, totalFrames) {
  if (sustainStart > 0 && frame < sustainStart) return smoothstep(frame / sustainStart);
  if (sustainEnd < totalFrames && frame >= sustainEnd) return 1 - smoothstep((frame - sustainEnd) / Math.max(1, totalFrames - sustainEnd));
  return 1;
}

function smoothstep(value) {
  const x = Math.max(0, Math.min(1, value));
  return x * x * (3 - 2 * x);
}

function panGains(pan) {
  const p = Math.max(-1, Math.min(1, pan));
  return [Math.sqrt((1 - p) / 2), Math.sqrt((1 + p) / 2)];
}

function parseKey(keyText) {
  const text = String(keyText ?? "C major").trim();
  const [, note = "C", modeText = "major"] = text.match(/^([A-Ga-g](?:#|b)?)(?:\s+(major|minor))?/u) ?? [];
  const normalized = note[0].toUpperCase() + note.slice(1);
  const semitones = {
    C: 0,
    "C#": 1,
    Db: 1,
    D: 2,
    "D#": 3,
    Eb: 3,
    E: 4,
    F: 5,
    "F#": 6,
    Gb: 6,
    G: 7,
    "G#": 8,
    Ab: 8,
    A: 9,
    "A#": 10,
    Bb: 10,
    B: 11
  };
  return {
    rootMidi: 60 + (semitones[normalized] ?? 0),
    mode: modeText === "minor" ? "minor" : "major"
  };
}

function midiToHz(midi) {
  return 440 * 2 ** ((midi - 69) / 12);
}

function framesPerBeat(bpm) {
  const frames = Math.round((SAMPLE_RATE_HZ * 60) / Number(bpm));
  return Number.isSafeInteger(frames) && frames > 0 ? frames : 24000;
}

function encodeWavPcm24({ samples, frames, channels }) {
  const bytesPerSample = 3;
  const blockAlign = channels * bytesPerSample;
  const dataBytes = frames * blockAlign;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write("RIFF", 0, "ascii");
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write("WAVE", 8, "ascii");
  buffer.write("fmt ", 12, "ascii");
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(channels, 22);
  buffer.writeUInt32LE(SAMPLE_RATE_HZ, 24);
  buffer.writeUInt32LE(SAMPLE_RATE_HZ * blockAlign, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(24, 34);
  buffer.write("data", 36, "ascii");
  buffer.writeUInt32LE(dataBytes, 40);
  for (let index = 0; index < samples.length; index += 1) {
    const sample = Math.max(-1, Math.min(1, samples[index]));
    let value = sample <= -1 ? -8388608 : Math.round(sample * 8388607);
    if (value < 0) value += 0x1000000;
    const offset = 44 + index * 3;
    buffer[offset] = value & 0xff;
    buffer[offset + 1] = (value >>> 8) & 0xff;
    buffer[offset + 2] = (value >>> 16) & 0xff;
  }
  return buffer;
}

function audioStats(samples) {
  let peak = 0;
  let sumSquares = 0;
  let leftSquares = 0;
  let rightSquares = 0;
  let diffSquares = 0;
  let diffCount = 0;
  let monoSquares = 0;
  let monoFourthPowers = 0;
  let lowState = 0;
  let lowMidState = 0;
  let presenceLowState = 0;
  let presenceHighState = 0;
  let maskingSquares = 0;
  let presenceSquares = 0;
  const lowAlpha = onePoleAlpha(95, SAMPLE_RATE_HZ);
  const lowMidAlpha = onePoleAlpha(720, SAMPLE_RATE_HZ);
  const presenceLowAlpha = onePoleAlpha(1600, SAMPLE_RATE_HZ);
  const presenceHighAlpha = onePoleAlpha(5200, SAMPLE_RATE_HZ);
  for (let index = 0; index < samples.length; index += 2) {
    const left = samples[index];
    const right = samples[index + 1];
    const previousLeft = samples[index - 2] ?? 0;
    const previousRight = samples[index - 1] ?? 0;
    const monoSample = (left + right) * 0.5;
    const monoPower = monoSample * monoSample;
    peak = Math.max(peak, Math.abs(left), Math.abs(right));
    sumSquares += left * left + right * right;
    leftSquares += left * left;
    rightSquares += right * right;
    monoSquares += monoPower;
    monoFourthPowers += monoPower * monoPower;
    lowState += lowAlpha * (monoSample - lowState);
    lowMidState += lowMidAlpha * (monoSample - lowMidState);
    const lowMidBand = lowMidState - lowState;
    maskingSquares += lowMidBand * lowMidBand;
    presenceLowState += presenceLowAlpha * (monoSample - presenceLowState);
    presenceHighState += presenceHighAlpha * (monoSample - presenceHighState);
    const presenceBand = presenceHighState - presenceLowState;
    presenceSquares += presenceBand * presenceBand;
    if (index > 0) {
      diffSquares += (left - previousLeft) ** 2 + (right - previousRight) ** 2;
      diffCount += 2;
    }
  }
  const rms = Math.sqrt(sumSquares / samples.length);
  const leftRms = Math.sqrt(leftSquares / (samples.length / 2));
  const rightRms = Math.sqrt(rightSquares / (samples.length / 2));
  const roughnessRms = Math.sqrt(diffSquares / Math.max(1, diffCount));
  const maskingRms = Math.sqrt(maskingSquares / Math.max(1, samples.length / 2));
  const presenceRms = Math.sqrt(presenceSquares / Math.max(1, samples.length / 2));
  const monoMeanSquare = monoSquares / Math.max(1, samples.length / 2);
  const monoMeanFourthPower = monoFourthPowers / Math.max(1, samples.length / 2);
  const rmsDbfs = linearToDbfs(rms);
  const roughnessProxyDb = Number((linearToDbfs(roughnessRms) - rmsDbfs).toFixed(3));
  const maskingProxyDb = Number((linearToDbfs(maskingRms) - rmsDbfs).toFixed(3));
  const presenceProxyDb = Number((linearToDbfs(presenceRms) - rmsDbfs).toFixed(3));
  return {
    peak_dbfs: linearToDbfs(peak),
    rms_dbfs: rmsDbfs,
    stereo_balance_delta: Number(Math.abs(linearToDbfs(leftRms) - linearToDbfs(rightRms)).toFixed(3)),
    roughness_proxy_db: roughnessProxyDb,
    masking_proxy_db: maskingProxyDb,
    presence_proxy_db: presenceProxyDb,
    transient_focus_proxy_db: powerRatioToDb(monoMeanFourthPower / Math.max(1e-12, monoMeanSquare * monoMeanSquare)),
    timbre_cohesion_proxy_db: timbreCohesionFrom({
      rmsDbfs,
      roughnessProxyDb,
      maskingProxyDb,
      presenceProxyDb
    })
  };
}

function timbreCohesionFrom({ rmsDbfs, roughnessProxyDb, maskingProxyDb, presenceProxyDb }) {
  const roughnessReliefDb = -roughnessProxyDb;
  const densityReliefDb = Math.max(0, -32 - rmsDbfs) * 0.12;
  const presenceTargetPenaltyDb = Math.abs(clamp(presenceProxyDb, -30, 0) + 11);
  const maskingPenaltyDb = Math.max(0, maskingProxyDb + 7) * 0.5;
  return Number((roughnessReliefDb + densityReliefDb - presenceTargetPenaltyDb - maskingPenaltyDb).toFixed(3));
}

function linearToDbfs(value) {
  if (!Number.isFinite(value) || value <= 0) return -120;
  return Number(Math.max(-120, Math.min(12, 20 * Math.log10(value))).toFixed(3));
}

function dbfsToLinear(value) {
  if (!Number.isFinite(value)) return 0.2;
  return 10 ** (value / 20);
}

function powerRatioToDb(value) {
  if (!Number.isFinite(value) || value <= 0) return -120;
  return Number(Math.max(-120, Math.min(60, 10 * Math.log10(value))).toFixed(3));
}

function onePoleAlpha(cutoffHz, sampleRateHz) {
  const dt = 1 / sampleRateHz;
  const rc = 1 / (2 * Math.PI * cutoffHz);
  return dt / (rc + dt);
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function assertCandidate(candidate) {
  if (
    !candidate ||
    typeof candidate.candidate_id !== "string" ||
    !/^[a-f0-9]{64}$/u.test(String(candidate.descriptor_sha256 ?? "")) ||
    (candidate.sample_rate_hz ?? SAMPLE_RATE_HZ) !== SAMPLE_RATE_HZ ||
    candidate.channels !== 2 ||
    !Number.isSafeInteger(candidate.duration_frames) ||
    candidate.duration_frames < SAMPLE_RATE_HZ ||
    !Number.isFinite(candidate.bpm) ||
    typeof candidate.key !== "string" ||
    typeof candidate.time_signature !== "string" ||
    !Array.isArray(candidate.segments)
  ) {
    throw new ProceduralBgmRendererError(PROCEDURAL_BGM_CODES.CANDIDATE_INVALID, "Procedural BGM renderer requires a valid music candidate");
  }
}

function assertMarkerMatchesCandidate(markerSession, candidate) {
  if (
    markerSession.source_candidate_id !== candidate.candidate_id ||
    markerSession.source_descriptor_sha256 !== candidate.descriptor_sha256 ||
    markerSession.duration_frames !== candidate.duration_frames ||
    markerSession.sample_rate_hz !== SAMPLE_RATE_HZ
  ) {
    throw new ProceduralBgmRendererError(PROCEDURAL_BGM_CODES.MARKER_MISMATCH, "Procedural BGM marker session does not match candidate", {
      marker_candidate_id: markerSession.source_candidate_id,
      candidate_id: candidate.candidate_id
    });
  }
}

function resolveProjectRoot(projectRoot) {
  if (!projectRoot) throw new ProceduralBgmRendererError(PROCEDURAL_BGM_CODES.PATH_INVALID, "projectRoot is required");
  return resolve(projectRoot);
}

function resolveRelativeProjectPath(root, relativePath) {
  const normalized = normalizeRelativePath(relativePath);
  const resolved = resolve(root, ...normalized.split("/"));
  const rel = relative(root, resolved);
  if (rel.startsWith("..") || isAbsolute(rel)) {
    throw new ProceduralBgmRendererError(PROCEDURAL_BGM_CODES.PATH_INVALID, "Output path must stay inside project root", { relativePath });
  }
  return resolved;
}

function normalizeRelativePath(value) {
  const output = String(value ?? "").replaceAll("\\", "/");
  if (!output || output.startsWith("/") || /^[A-Za-z]:/u.test(output) || output.split("/").includes("..") || !/^[A-Za-z0-9._/-]+$/u.test(output)) {
    throw new ProceduralBgmRendererError(PROCEDURAL_BGM_CODES.PATH_INVALID, "Output path is invalid", { relative_path: value });
  }
  return output;
}

function sha256Bytes(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

async function main() {
  const [candidatePath, markerSessionPath, projectRoot] = process.argv.slice(2);
  if (!candidatePath || !markerSessionPath || !projectRoot) {
    throw new Error("Usage: procedural-bgm-renderer <candidate.json> <marker-session.json> <project-root>");
  }
  const [candidate, markerSession] = await Promise.all([
    readFile(candidatePath, "utf8").then(JSON.parse),
    readFile(markerSessionPath, "utf8").then(JSON.parse)
  ]);
  const report = await renderProceduralBgm({ candidate, markerSession, projectRoot });
  console.log(JSON.stringify(report, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
