import { invoke } from "@tauri-apps/api/core";

import type {
  AdvancedControlsDto,
  ArrangementRole,
  CommandErrorDto,
  DensityProfileId,
  KeySignatureDto,
  ProductMode,
  QualityPolicy,
  RenderScope,
  RenderTargetDto,
  StyleProfileId,
  TimeSignatureDto,
  VocalDelivery,
  VocalForegroundPriority,
  VocalPerformanceDto,
  VocalPresence,
} from "./generation";

export const GET_MUSIC_ROUTE_OVERVIEW_COMMAND = "get_music_route_overview" as const;

export type MusicRouteOverviewVisibility = "internal_only" | "public";
export type MusicRouteStatus = "ready" | "blocked";
export type MusicRouteId =
  | "ace_single_mix_candidate_v1"
  | "popular_music_arranger_guarded_full_song_v1"
  | "ace_section_candidate_v1"
  | "ace_layer_candidate_v1";
export type MusicRouteComponent =
  | "ace_single_mix_runtime"
  | "ace_turbo"
  | "ace_lm_1_7b"
  | "ace_base"
  | "stem_separation"
  | "support_layer_v1";
export type MusicRouteComponentEvidenceState = "verified" | "unverified" | "unavailable";
export type MusicReferenceScope =
  | "none"
  | "timbre_only"
  | "vocal_character"
  | "groove"
  | "arrangement"
  | "full_acoustic";

export interface MusicRouteComponentEvidence {
  readonly component: MusicRouteComponent;
  readonly state: MusicRouteComponentEvidenceState;
}

export interface MusicRouteDiagnostic {
  readonly code: string;
  readonly guidance: string;
}

export type MusicRouteRenderTarget = RenderTargetDto;
export type MusicRouteVocalPerformance = VocalPerformanceDto;
export type MusicRouteKeySignature = KeySignatureDto;
export type MusicRouteTimeSignature = TimeSignatureDto;
export type MusicRouteAdvancedControls = AdvancedControlsDto;

/** A backend-resolved, display-only request state. It is never accepted back over IPC. */
export interface MusicRouteOverviewEntry {
  readonly visibility: MusicRouteOverviewVisibility;
  readonly routeId: MusicRouteId;
  readonly contractVersion: "1.0.0";
  readonly resolverVersion: "arrangement-route-resolver-v1";
  readonly profileId: StyleProfileId;
  readonly productMode: ProductMode;
  readonly qualityPolicy: QualityPolicy;
  readonly renderScope: RenderScope;
  readonly renderTarget: MusicRouteRenderTarget | null;
  readonly densityProfileId: DensityProfileId;
  readonly vocalPerformance: MusicRouteVocalPerformance;
  readonly advancedControls: MusicRouteAdvancedControls | null;
  readonly lmThinking: boolean;
  readonly referenceScope: MusicReferenceScope;
  readonly status: MusicRouteStatus;
  readonly requiredComponents: readonly MusicRouteComponent[];
  readonly optionalComponents: readonly MusicRouteComponent[];
  readonly supportedReferenceScopes: readonly MusicReferenceScope[];
  readonly candidateOnly: boolean;
  readonly guardedVerified: boolean;
  readonly componentEvidence: readonly MusicRouteComponentEvidence[];
  readonly blockers: readonly MusicRouteDiagnostic[];
  readonly limitations: readonly MusicRouteDiagnostic[];
  readonly dependencyFingerprintSha256: string | null;
}

export interface MusicRouteOverview {
  readonly schemaVersion: "1.0.0";
  readonly genericAceSingleMixSubstrate: MusicRouteOverviewEntry;
  readonly publicExpertCandidateProfiles: readonly MusicRouteOverviewEntry[];
  readonly guardedFullSongRoutes: readonly MusicRouteOverviewEntry[];
  readonly sectionCandidateRoute: MusicRouteOverviewEntry;
  readonly layerCandidateRoute: MusicRouteOverviewEntry;
}

export type MusicRouteOverviewState =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly overview: MusicRouteOverview }
  | { readonly status: "refreshing"; readonly previousOverview: MusicRouteOverview | null }
  | { readonly status: "error"; readonly error: CommandErrorDto; readonly previousOverview: MusicRouteOverview | null };

const OVERVIEW_KEYS = [
  "schemaVersion",
  "genericAceSingleMixSubstrate",
  "publicExpertCandidateProfiles",
  "guardedFullSongRoutes",
  "sectionCandidateRoute",
  "layerCandidateRoute",
] as const;
const ENTRY_KEYS = [
  "visibility",
  "routeId",
  "contractVersion",
  "resolverVersion",
  "profileId",
  "productMode",
  "qualityPolicy",
  "renderScope",
  "renderTarget",
  "densityProfileId",
  "vocalPerformance",
  "advancedControls",
  "lmThinking",
  "referenceScope",
  "status",
  "requiredComponents",
  "optionalComponents",
  "supportedReferenceScopes",
  "candidateOnly",
  "guardedVerified",
  "componentEvidence",
  "blockers",
  "limitations",
  "dependencyFingerprintSha256",
] as const;
const STYLE_PROFILES: readonly StyleProfileId[] = [
  "rock-balanced-v1",
  "rnb-balanced-v1",
  "folk-balanced-v1",
  "rap-balanced-v1",
  "edm-balanced-v1",
  "mainstream-pop-balanced-v1",
  "pop-ballad-balanced-v1",
];
const ROUTE_IDS: readonly MusicRouteId[] = [
  "ace_single_mix_candidate_v1",
  "popular_music_arranger_guarded_full_song_v1",
  "ace_section_candidate_v1",
  "ace_layer_candidate_v1",
];
const COMPONENTS: readonly MusicRouteComponent[] = [
  "ace_single_mix_runtime",
  "ace_turbo",
  "ace_lm_1_7b",
  "ace_base",
  "stem_separation",
  "support_layer_v1",
];
const REFERENCE_SCOPES: readonly MusicReferenceScope[] = [
  "none",
  "timbre_only",
  "vocal_character",
  "groove",
  "arrangement",
  "full_acoustic",
];
const PRODUCT_MODES: readonly ProductMode[] = ["simple", "advanced", "expert"];
const QUALITY_POLICIES: readonly QualityPolicy[] = ["arrangement_guarded", "candidate_only"];
const RENDER_SCOPES: readonly RenderScope[] = ["full_song", "section", "layer"];
const DENSITY_PROFILES: readonly DensityProfileId[] = ["balanced-v1", "intentional-minimal-v1"];
const ARRANGEMENT_ROLES: readonly ArrangementRole[] = [
  "rhythm",
  "bass",
  "harmony",
  "motif_countermelody",
  "texture_space",
  "transition_fill",
];
const VOCAL_PRESENCES: readonly VocalPresence[] = ["instrumental", "lead_vocal", "lead_duet"];
const VOCAL_DELIVERIES: readonly VocalDelivery[] = ["restrained", "intimate", "breathy", "clear", "powerful", "belting"];
const VOCAL_FOREGROUND_PRIORITIES: readonly VocalForegroundPriority[] = ["none", "low", "medium", "high"];
const KEY_TONICS = ["C", "C#", "Db", "D", "D#", "Eb", "E", "F", "F#", "Gb", "G", "G#", "Ab", "A", "A#", "Bb", "B"] as const;
const KEY_MODES = ["major", "minor"] as const;
const RENDER_TARGET_KEYS = ["sectionId", "role"] as const;
const VOCAL_PERFORMANCE_KEYS = ["presence", "delivery", "foregroundPriority"] as const;
const ADVANCED_CONTROL_KEYS = ["steps", "guidanceMilli", "bpm", "keySignature", "timeSignature", "lmThinking"] as const;
const KEY_SIGNATURE_KEYS = ["tonic", "mode"] as const;
const TIME_SIGNATURE_KEYS = ["numerator", "denominator"] as const;
const MAX_DIAGNOSTICS = 16;
const MAX_GUIDANCE_CHARS = 512;

export class MusicRouteOverviewDtoError extends Error {
  readonly code = "MUSIC_ROUTE_OVERVIEW_INVALID";

  constructor(message: string) {
    super(message);
    this.name = "MusicRouteOverviewDtoError";
  }
}

/** Reads backend-owned route state only. No local resolver, file read, or worker start occurs. */
export async function getMusicRouteOverview(): Promise<MusicRouteOverview> {
  const response = await invoke<unknown>(GET_MUSIC_ROUTE_OVERVIEW_COMMAND);
  return parseMusicRouteOverview(response);
}

/** Rejects malformed, extended, future-ready, or caller-shaped route matrices fail-closed. */
export function parseMusicRouteOverview(value: unknown): MusicRouteOverview {
  const record = exactRecord(value, OVERVIEW_KEYS);
  if (record.schemaVersion !== "1.0.0") throw invalid("unsupported route overview schema version");

  const genericAceSingleMixSubstrate = parseEntry(record.genericAceSingleMixSubstrate);
  const publicExpertCandidateProfiles = parseEntryArray(record.publicExpertCandidateProfiles, 7);
  const guardedFullSongRoutes = parseEntryArray(record.guardedFullSongRoutes, 3);
  const sectionCandidateRoute = parseEntry(record.sectionCandidateRoute);
  const layerCandidateRoute = parseEntry(record.layerCandidateRoute);

  if (genericAceSingleMixSubstrate.visibility !== "internal_only"
    || genericAceSingleMixSubstrate.routeId !== "ace_single_mix_candidate_v1"
    || genericAceSingleMixSubstrate.lmThinking !== false) {
    throw invalid("generic ACE substrate is not an internal lm=false candidate projection");
  }
  if (!sameMembers(publicExpertCandidateProfiles.map((entry) => entry.profileId), STYLE_PROFILES)
    || publicExpertCandidateProfiles.some((entry) => entry.visibility !== "public"
      || entry.routeId !== "ace_single_mix_candidate_v1"
      || entry.productMode !== "expert"
      || entry.qualityPolicy !== "candidate_only"
      || entry.renderScope !== "full_song"
      || !entry.lmThinking
      || entry.status !== "blocked")) {
    throw invalid("current public Expert candidate matrix must remain the seven blocked lm=true projections");
  }
  if (!sameMembers(guardedFullSongRoutes.map((entry) => entry.productMode), PRODUCT_MODES)
    || guardedFullSongRoutes.some((entry) => entry.visibility !== "public"
      || entry.routeId !== "popular_music_arranger_guarded_full_song_v1"
      || entry.qualityPolicy !== "arrangement_guarded"
      || entry.renderScope !== "full_song"
      || entry.status !== "blocked")) {
    throw invalid("current guarded full-song matrix must remain blocked");
  }
  if (!isBlockedPublicRoute(sectionCandidateRoute, "ace_section_candidate_v1", "section")
    || !isBlockedPublicRoute(layerCandidateRoute, "ace_layer_candidate_v1", "layer")) {
    throw invalid("current section and layer candidate routes must remain public blocked projections");
  }

  return {
    schemaVersion: "1.0.0",
    genericAceSingleMixSubstrate,
    publicExpertCandidateProfiles,
    guardedFullSongRoutes,
    sectionCandidateRoute,
    layerCandidateRoute,
  };
}

export function musicRouteOverviewSnapshot(state: MusicRouteOverviewState): MusicRouteOverview | null {
  switch (state.status) {
    case "ready": return state.overview;
    case "refreshing":
    case "error": return state.previousOverview;
    case "loading": return null;
  }
}

export function beginMusicRouteOverviewRequest(
  current: MusicRouteOverviewState,
  preservePreviousOverview: boolean,
): MusicRouteOverviewState {
  if (!preservePreviousOverview) return { status: "loading" };
  return { status: "refreshing", previousOverview: musicRouteOverviewSnapshot(current) };
}

/** Old refresh responses must never replace a newer request or an unmounted component. */
export function acceptsMusicRouteOverviewResponse(
  mounted: boolean,
  latestRequestId: number,
  responseRequestId: number,
): boolean {
  return mounted && latestRequestId === responseRequestId;
}

function parseEntry(value: unknown): MusicRouteOverviewEntry {
  const record = exactRecord(value, ENTRY_KEYS);
  const renderTarget = parseRenderTarget(record.renderTarget);
  const vocalPerformance = parseVocalPerformance(record.vocalPerformance);
  const advancedControls = parseAdvancedControls(record.advancedControls);
  if (!isOneOf(record.visibility, ["internal_only", "public"] as const)
    || !isOneOf(record.routeId, ROUTE_IDS)
    || record.contractVersion !== "1.0.0"
    || record.resolverVersion !== "arrangement-route-resolver-v1"
    || !isOneOf(record.profileId, STYLE_PROFILES)
    || !isOneOf(record.productMode, PRODUCT_MODES)
    || !isOneOf(record.qualityPolicy, QUALITY_POLICIES)
    || !isOneOf(record.renderScope, RENDER_SCOPES)
    || !isOneOf(record.densityProfileId, DENSITY_PROFILES)
    || typeof record.lmThinking !== "boolean"
    || !isOneOf(record.referenceScope, REFERENCE_SCOPES)
    || !isOneOf(record.status, ["ready", "blocked"] as const)
    || !isComponentArray(record.requiredComponents)
    || !isComponentArray(record.optionalComponents)
    || !isReferenceScopeArray(record.supportedReferenceScopes)
    || typeof record.candidateOnly !== "boolean"
    || typeof record.guardedVerified !== "boolean"
    || !isComponentEvidenceArray(record.componentEvidence)
    || !isDiagnosticArray(record.blockers)
    || !isDiagnosticArray(record.limitations)
    || !(record.dependencyFingerprintSha256 === null || isSha256(record.dependencyFingerprintSha256))) {
    throw invalid("route overview entry does not match the bounded display contract");
  }
  const entry: MusicRouteOverviewEntry = {
    visibility: record.visibility,
    routeId: record.routeId,
    contractVersion: "1.0.0",
    resolverVersion: "arrangement-route-resolver-v1",
    profileId: record.profileId,
    productMode: record.productMode,
    qualityPolicy: record.qualityPolicy,
    renderScope: record.renderScope,
    renderTarget,
    densityProfileId: record.densityProfileId,
    vocalPerformance,
    advancedControls,
    lmThinking: record.lmThinking,
    referenceScope: record.referenceScope,
    status: record.status,
    requiredComponents: record.requiredComponents,
    optionalComponents: record.optionalComponents,
    supportedReferenceScopes: record.supportedReferenceScopes,
    candidateOnly: record.candidateOnly,
    guardedVerified: record.guardedVerified,
    componentEvidence: record.componentEvidence,
    blockers: record.blockers,
    limitations: record.limitations,
    dependencyFingerprintSha256: record.dependencyFingerprintSha256,
  };
  if (!hasValidNestedContext(entry)) {
    throw invalid("route overview entry contains contradictory nested request fields");
  }
  return entry;
}

function parseEntryArray(value: unknown, expectedLength: number): readonly MusicRouteOverviewEntry[] {
  if (!Array.isArray(value) || value.length !== expectedLength) throw invalid("route overview matrix has an unexpected number of entries");
  return value.map(parseEntry);
}

function isBlockedPublicRoute(
  entry: MusicRouteOverviewEntry,
  routeId: MusicRouteId,
  renderScope: RenderScope,
): boolean {
  return entry.visibility === "public"
    && entry.routeId === routeId
    && entry.productMode === "expert"
    && entry.qualityPolicy === "candidate_only"
    && entry.renderScope === renderScope
    && entry.lmThinking
    && entry.status === "blocked";
}

function isComponentArray(value: unknown): value is readonly MusicRouteComponent[] {
  return Array.isArray(value) && value.length <= COMPONENTS.length
    && value.every((entry) => isOneOf(entry, COMPONENTS)) && new Set(value).size === value.length;
}

function isReferenceScopeArray(value: unknown): value is readonly MusicReferenceScope[] {
  return Array.isArray(value) && value.length <= REFERENCE_SCOPES.length
    && value.every((entry) => isOneOf(entry, REFERENCE_SCOPES)) && new Set(value).size === value.length;
}

function isComponentEvidenceArray(value: unknown): value is readonly MusicRouteComponentEvidence[] {
  if (!Array.isArray(value) || !(value.length === 0 || value.length === COMPONENTS.length)) return false;
  return value.every((entry) => {
    const record = exactRecordOrNull(entry, ["component", "state"]);
    return record !== null && isOneOf(record.component, COMPONENTS)
      && isOneOf(record.state, ["verified", "unverified", "unavailable"] as const);
  }) && new Set(value.map((entry) => (entry as MusicRouteComponentEvidence).component)).size === value.length;
}

function isDiagnosticArray(value: unknown): value is readonly MusicRouteDiagnostic[] {
  return Array.isArray(value) && value.length <= MAX_DIAGNOSTICS && value.every((entry) => {
    const record = exactRecordOrNull(entry, ["code", "guidance"]);
    return record !== null && isStableCode(record.code) && isGuidance(record.guidance);
  });
}

function parseRenderTarget(value: unknown): MusicRouteRenderTarget | null {
  if (value === null) return null;
  const record = exactRecord(value, RENDER_TARGET_KEYS);
  if (typeof record.sectionId !== "string"
    || !/^[a-z][a-z0-9_-]{1,63}$/u.test(record.sectionId)
    || !(record.role === null || isOneOf(record.role, ARRANGEMENT_ROLES))) {
    throw invalid("route overview renderTarget is outside the frozen bounded contract");
  }
  return { sectionId: record.sectionId, role: record.role };
}

function parseVocalPerformance(value: unknown): MusicRouteVocalPerformance {
  const record = exactRecord(value, VOCAL_PERFORMANCE_KEYS);
  if (!isOneOf(record.presence, VOCAL_PRESENCES)
    || !(record.delivery === null || isOneOf(record.delivery, VOCAL_DELIVERIES))
    || !isOneOf(record.foregroundPriority, VOCAL_FOREGROUND_PRIORITIES)) {
    throw invalid("route overview vocalPerformance is outside the frozen bounded contract");
  }
  if (record.presence === "instrumental") {
    if (record.delivery !== null || record.foregroundPriority !== "none") {
      throw invalid("instrumental route overview requires delivery=null and foregroundPriority=none");
    }
  } else if (record.delivery === null || record.foregroundPriority === "none") {
    throw invalid("vocal route overview requires delivery and a non-none foregroundPriority");
  }
  return {
    presence: record.presence,
    delivery: record.delivery,
    foregroundPriority: record.foregroundPriority,
  };
}

function parseAdvancedControls(value: unknown): MusicRouteAdvancedControls | null {
  if (value === null) return null;
  const record = exactRecord(value, ADVANCED_CONTROL_KEYS);
  const keySignature = parseKeySignature(record.keySignature);
  const timeSignature = parseTimeSignature(record.timeSignature);
  if (!isIntegerInRange(record.steps, 1, 200)
    || !isIntegerInRange(record.guidanceMilli, 0, 30_000)
    || !(record.bpm === null || isIntegerInRange(record.bpm, 30, 300))
    || typeof record.lmThinking !== "boolean") {
    throw invalid("route overview advancedControls is outside the frozen bounded contract");
  }
  return {
    steps: record.steps,
    guidanceMilli: record.guidanceMilli,
    bpm: record.bpm,
    keySignature,
    timeSignature,
    lmThinking: record.lmThinking,
  };
}

function parseKeySignature(value: unknown): MusicRouteKeySignature | null {
  if (value === null) return null;
  const record = exactRecord(value, KEY_SIGNATURE_KEYS);
  if (!isOneOf(record.tonic, KEY_TONICS) || !isOneOf(record.mode, KEY_MODES)) {
    throw invalid("route overview keySignature is outside the frozen bounded contract");
  }
  return { tonic: record.tonic, mode: record.mode };
}

function parseTimeSignature(value: unknown): MusicRouteTimeSignature {
  const record = exactRecord(value, TIME_SIGNATURE_KEYS);
  if (!isIntegerInRange(record.numerator, 1, 16) || !isTimeSignatureDenominator(record.denominator)) {
    throw invalid("route overview timeSignature is outside the frozen bounded contract");
  }
  return { numerator: record.numerator, denominator: record.denominator };
}

function hasValidNestedContext(entry: MusicRouteOverviewEntry): boolean {
  if (entry.renderTarget !== null) {
    if (entry.renderScope === "full_song"
      || (entry.renderScope === "section" && entry.renderTarget.role !== null)
      || (entry.renderScope === "layer" && entry.renderTarget.role === null)) {
      return false;
    }
  }
  if (entry.advancedControls !== null) {
    if (entry.productMode !== "advanced" || entry.advancedControls.lmThinking !== entry.lmThinking) {
      return false;
    }
    if (entry.vocalPerformance.presence !== "instrumental" && !entry.advancedControls.lmThinking) {
      return false;
    }
  }
  return true;
}

function isIntegerInRange(value: unknown, minimum: number, maximum: number): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= minimum && value <= maximum;
}

function isTimeSignatureDenominator(value: unknown): value is 2 | 4 | 8 | 16 {
  return value === 2 || value === 4 || value === 8 || value === 16;
}

function exactRecord(value: unknown, keys: readonly string[]): Record<string, unknown> {
  const record = exactRecordOrNull(value, keys);
  if (!record) throw invalid("route overview response contains unknown, missing, or non-record fields");
  return record;
}

function exactRecordOrNull(value: unknown, keys: readonly string[]): Record<string, unknown> | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const record = value as Record<string, unknown>;
  return Object.keys(record).length === keys.length && keys.every((key) => Object.hasOwn(record, key))
    ? record
    : null;
}

function sameMembers<T>(actual: readonly T[], expected: readonly T[]): boolean {
  return actual.length === expected.length && new Set(actual).size === actual.length
    && actual.every((entry) => expected.includes(entry));
}

function isOneOf<const T extends readonly string[]>(value: unknown, values: T): value is T[number] {
  return typeof value === "string" && values.includes(value as T[number]);
}

function isStableCode(value: unknown): value is string {
  return typeof value === "string" && /^[A-Z][A-Z0-9_]*$/u.test(value) && value.length <= 96;
}

function isGuidance(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0 && value.length <= MAX_GUIDANCE_CHARS
    && !/[\u0000-\u001f\u007f]/u.test(value);
}

function isSha256(value: unknown): value is string {
  return typeof value === "string" && /^[0-9a-f]{64}$/u.test(value);
}

function invalid(message: string): MusicRouteOverviewDtoError {
  return new MusicRouteOverviewDtoError(message);
}
