import type {
  MusicGenerationRequestV2Dto,
  StyleProfileId,
  VocalPerformanceDto,
} from "../ipc/generation";

/** The exact frozen Batch 0/2 profile vocabulary. UI labels are presentation only; the ID is
 * passed unchanged to the application compiler, which remains the plan authority. */
export const MUSIC_STYLE_PROFILES = [
  { id: "rock-balanced-v1", label: "Rock", description: "Balanced rock arrangement" },
  { id: "rnb-balanced-v1", label: "R&B", description: "Balanced R&B arrangement" },
  { id: "folk-balanced-v1", label: "Folk", description: "Balanced folk arrangement" },
  { id: "rap-balanced-v1", label: "Rap", description: "Balanced rap arrangement" },
  { id: "edm-balanced-v1", label: "EDM", description: "Balanced EDM arrangement" },
  { id: "mainstream-pop-balanced-v1", label: "Mainstream Pop", description: "Balanced mainstream-pop arrangement" },
  { id: "pop-ballad-balanced-v1", label: "Pop Ballad", description: "Balanced pop-ballad arrangement" },
] as const satisfies readonly { readonly id: StyleProfileId; readonly label: string; readonly description: string }[];

export type SimpleMusicDurationSeconds = 60 | 120 | 180;
export const SIMPLE_MUSIC_DURATION_OPTIONS = [
  { seconds: 60, label: "1 minute" },
  { seconds: 120, label: "2 minutes" },
  { seconds: 180, label: "3 minutes" },
] as const satisfies readonly { readonly seconds: SimpleMusicDurationSeconds; readonly label: string }[];

export type SimpleMusicVocalMode = "instrumental" | "restrained-lead" | "clear-lead";
export const SIMPLE_MUSIC_VOCAL_OPTIONS = [
  {
    id: "instrumental",
    label: "Instrumental",
    vocalPerformance: { presence: "instrumental", delivery: null, foregroundPriority: "none" },
  },
  {
    id: "restrained-lead",
    label: "Restrained lead vocal",
    vocalPerformance: { presence: "lead_vocal", delivery: "restrained", foregroundPriority: "high" },
  },
  {
    id: "clear-lead",
    label: "Clear lead vocal",
    vocalPerformance: { presence: "lead_vocal", delivery: "clear", foregroundPriority: "high" },
  },
] as const satisfies readonly { readonly id: SimpleMusicVocalMode; readonly label: string; readonly vocalPerformance: VocalPerformanceDto }[];

export const SIMPLE_MUSIC_MOOD_OPTIONS = [
  { id: "warm", label: "Warm", phrase: "warm, approachable, balanced dynamics" },
  { id: "uplifting", label: "Uplifting", phrase: "uplifting, confident, clear forward motion" },
  { id: "restrained", label: "Restrained", phrase: "restrained, focused, emotionally controlled" },
] as const;

export interface SimpleMusicSelection {
  readonly profileId: StyleProfileId;
  readonly moodId: (typeof SIMPLE_MUSIC_MOOD_OPTIONS)[number]["id"];
  readonly durationSeconds: SimpleMusicDurationSeconds;
  readonly vocalMode: SimpleMusicVocalMode;
}

export function getMusicStyleProfile(profileId: string): (typeof MUSIC_STYLE_PROFILES)[number] {
  const profile = MUSIC_STYLE_PROFILES.find((candidate) => candidate.id === profileId);
  if (!profile) throw new Error(`Unknown frozen music style profile: ${profileId}`);
  return profile;
}

export function getSimpleMusicVocalOption(vocalMode: string): (typeof SIMPLE_MUSIC_VOCAL_OPTIONS)[number] {
  const option = SIMPLE_MUSIC_VOCAL_OPTIONS.find((candidate) => candidate.id === vocalMode);
  if (!option) throw new Error(`Unknown simple vocal performance: ${vocalMode}`);
  return option;
}

/** Builds only the bounded public request. It intentionally does not compile sections, choose a
 * seed, infer a legacy ACE parameter, or attach an instrument-support layer. */
export function buildSimpleMusicRequest(
  selection: SimpleMusicSelection,
  requestId: string,
  projectId: string,
): MusicGenerationRequestV2Dto {
  const profile = getMusicStyleProfile(selection.profileId);
  const vocal = getSimpleMusicVocalOption(selection.vocalMode);
  const mood = SIMPLE_MUSIC_MOOD_OPTIONS.find((candidate) => candidate.id === selection.moodId);
  if (!mood) throw new Error(`Unknown simple mood: ${selection.moodId}`);
  if (!SIMPLE_MUSIC_DURATION_OPTIONS.some((candidate) => candidate.seconds === selection.durationSeconds)) {
    throw new Error(`Unsupported simple duration: ${selection.durationSeconds}`);
  }
  if (!/^music-request-v2-[a-f0-9]{16}$/u.test(requestId)) {
    throw new Error("Simple music requires a strict v2 request ID");
  }

  return {
    schemaVersion: "2.0.0",
    requestId,
    projectId,
    productMode: "simple",
    styleProfileId: profile.id,
    qualityPolicy: "arrangement_guarded",
    renderScope: "full_song",
    renderTarget: null,
    densityProfileId: "balanced-v1",
    intentionalMinimalReason: null,
    vocalPerformance: vocal.vocalPerformance,
    advancedControls: null,
    arrangementContractVersion: "1.0.0",
    durationFrames: selection.durationSeconds * 48_000,
    description: `${profile.label}; ${mood.phrase}; ${vocal.label}.`,
    lyrics: null,
    referenceUse: { assetId: null, scope: "none" },
    parentCandidateSha256: null,
  };
}
