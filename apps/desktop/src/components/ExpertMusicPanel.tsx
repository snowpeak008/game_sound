import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";

import {
  createMusicRequestId,
  listAiProviders,
  normalizeCommandError,
  previewMusicArrangementV2,
  type AiProviderDto,
  type ArrangementRole,
  type CommandErrorDto,
  type DensityProfileId,
  type ExpertMusicSubmissionV2Dto,
  type MusicArrangementPreviewV2Dto,
  type MusicGenerationRequestV2Dto,
  type QualityPolicy,
  type RenderScope,
  type StyleProfileId,
  type VocalDelivery,
  type VocalForegroundPriority,
  type VocalPresence,
} from "../ipc/generation";
import { commandErrorMessage } from "../ipc/model-runtime";
import { MUSIC_STYLE_PROFILES, SIMPLE_MUSIC_DURATION_OPTIONS, type SimpleMusicDurationSeconds } from "../presets/music-presets";
import "./ExpertMusicPanel.css";

export interface ExpertMusicPanelProps {
  readonly disabled?: boolean;
  readonly canGenerate?: boolean;
  readonly projectId: string | null;
  readonly blockedError?: CommandErrorDto | null;
  readonly disabledDescriptionId?: string;
  readonly onRefreshModelRuntime?: () => void;
  readonly providersRevision: number;
  readonly onGenerate: (submission: ExpertMusicSubmissionV2Dto) => Promise<void>;
  readonly onManageProviders: () => void;
}

interface ExpertDraftState {
  readonly description: string;
  readonly durationSeconds: SimpleMusicDurationSeconds;
  readonly profileId: StyleProfileId;
  readonly qualityPolicy: QualityPolicy;
  readonly densityProfileId: DensityProfileId;
  readonly intentionalMinimalReason: string;
  readonly renderScope: RenderScope;
  readonly sectionId: string;
  readonly role: ArrangementRole | null;
  readonly presence: VocalPresence;
  readonly delivery: VocalDelivery | null;
  readonly foregroundPriority: VocalForegroundPriority;
}

const DEFAULT_DRAFT: ExpertDraftState = {
  description: "",
  durationSeconds: 60,
  profileId: "rock-balanced-v1",
  qualityPolicy: "candidate_only",
  densityProfileId: "balanced-v1",
  intentionalMinimalReason: "",
  renderScope: "full_song",
  sectionId: "",
  role: null,
  presence: "instrumental",
  delivery: null,
  foregroundPriority: "none",
};

const ROLE_OPTIONS: readonly { readonly id: ArrangementRole; readonly label: string }[] = [
  { id: "rhythm", label: "Rhythm" },
  { id: "bass", label: "Bass" },
  { id: "harmony", label: "Harmony" },
  { id: "motif_countermelody", label: "Motif / countermelody" },
  { id: "texture_space", label: "Texture / space" },
  { id: "transition_fill", label: "Transition / fill" },
];

function routeError(draft: ExpertDraftState): CommandErrorDto | null {
  if (draft.qualityPolicy === "candidate_only" && draft.renderScope === "full_song") return null;
  return {
    code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
    message: "The current ACE single-mix route only accepts Expert candidate-only full-song submissions.",
    profileId: draft.profileId,
    route: "ace_single_mix_candidate_v1",
    qualityPolicy: draft.qualityPolicy,
    renderScope: draft.renderScope,
    guidance: "This draft can be previewed locally, but it cannot contact Prompt Writer, persist a candidate, or dispatch until a future route supports it.",
  };
}

function makeRequest(
  draft: ExpertDraftState,
  requestId: string,
  projectId: string,
  previewOnly: boolean,
): MusicGenerationRequestV2Dto {
  const renderScope = previewOnly ? "full_song" : draft.renderScope;
  const target = previewOnly || renderScope === "full_song"
    ? null
    : { sectionId: draft.sectionId, role: renderScope === "layer" ? draft.role : null };
  return {
    schemaVersion: "2.0.0",
    requestId,
    projectId,
    productMode: "expert",
    styleProfileId: draft.profileId,
    qualityPolicy: previewOnly ? "candidate_only" : draft.qualityPolicy,
    renderScope,
    renderTarget: target,
    densityProfileId: draft.densityProfileId,
    intentionalMinimalReason: draft.densityProfileId === "intentional-minimal-v1"
      ? draft.intentionalMinimalReason.trim() || null
      : null,
    vocalPerformance: {
      presence: draft.presence,
      delivery: draft.presence === "instrumental" ? null : draft.delivery,
      foregroundPriority: draft.presence === "instrumental" ? "none" : draft.foregroundPriority,
    },
    advancedControls: null,
    arrangementContractVersion: "1.0.0",
    durationFrames: draft.durationSeconds * 48_000,
    description: draft.description.trim(),
    // Prompt Writer is the only expert source of prompt/lyrics text; never send its replay hash
    // or a caller-created final lyric payload through the desktop transport.
    lyrics: null,
    referenceUse: { assetId: null, scope: "none" },
    parentCandidateSha256: null,
  };
}

export function ExpertMusicPanel({
  disabled = false,
  canGenerate = false,
  projectId,
  blockedError = null,
  disabledDescriptionId,
  onRefreshModelRuntime,
  providersRevision,
  onGenerate,
  onManageProviders,
}: ExpertMusicPanelProps) {
  const [draft, setDraft] = useState<ExpertDraftState>(DEFAULT_DRAFT);
  const [providers, setProviders] = useState<readonly AiProviderDto[]>([]);
  const [providerId, setProviderId] = useState("");
  const [providerLoading, setProviderLoading] = useState(true);
  const [preview, setPreview] = useState<MusicArrangementPreviewV2Dto | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<CommandErrorDto | null>(null);
  const [error, setError] = useState<CommandErrorDto | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [retrySubmission, setRetrySubmission] = useState<ExpertMusicSubmissionV2Dto | null>(null);
  const previewEpoch = useRef(0);

  const availabilityError = blockedError ?? {
    code: "MODEL_RUNTIME_STATUS_LOADING",
    message: "Local music ModelPack status is still loading.",
  };
  const fieldsDisabled = disabled || submitting;
  const hasProviders = providers.length > 0;
  const localRouteError = routeError(draft);
  const selectedSection = preview?.sections.find((section) => section.sectionId === draft.sectionId) ?? null;
  const targetMissing = draft.renderScope !== "full_song" && (!selectedSection || (draft.renderScope === "layer" && draft.role === null));
  const minimalReasonMissing = draft.densityProfileId === "intentional-minimal-v1" && !draft.intentionalMinimalReason.trim();
  const submitEnabled = canGenerate && projectId !== null && !localRouteError && !targetMissing && !minimalReasonMissing
    && !providerLoading && hasProviders && Boolean(providerId) && Boolean(draft.description.trim());

  const updateDraft = (patch: Partial<ExpertDraftState>) => {
    setDraft((current) => ({ ...current, ...patch }));
    setError(null);
    setRetrySubmission(null);
  };

  useEffect(() => {
    let active = true;
    setProviderLoading(true);
    void listAiProviders()
      .then((nextProviders) => {
        if (!active) return;
        setProviders(nextProviders);
        setProviderId((current) => current && nextProviders.some((provider) => provider.id === current)
          ? current
          : nextProviders.find((provider) => provider.isDefault)?.id ?? nextProviders[0]?.id ?? "");
      })
      .catch((reason: unknown) => {
        if (!active) return;
        setProviders([]);
        setProviderId("");
        setError(normalizeCommandError(reason));
      })
      .finally(() => {
        if (active) setProviderLoading(false);
      });
    return () => {
      active = false;
    };
  }, [providersRevision]);

  // Preview stays purely local: no ModelPack, provider, Prompt Writer, candidate persistence,
  // dispatch, or job allocation occurs here. Epoch ownership discards stale/unmounted replies.
  useEffect(() => {
    const epoch = previewEpoch.current + 1;
    previewEpoch.current = epoch;
    if (!projectId || !draft.description.trim()) {
      setPreview(null);
      setPreviewError(null);
      setPreviewLoading(false);
      return () => {
        previewEpoch.current += 1;
      };
    }
    setPreviewLoading(true);
    setPreviewError(null);
    const request = makeRequest(draft, createMusicRequestId(), projectId, true);
    void previewMusicArrangementV2(request)
      .then((nextPreview) => {
        if (previewEpoch.current !== epoch) return;
        setPreview(nextPreview);
        setDraft((current) => {
          if (current.renderScope === "full_song") return current;
          const section = nextPreview.sections.find((candidate) => candidate.sectionId === current.sectionId)
            ?? nextPreview.sections[0];
          return section ? { ...current, sectionId: section.sectionId } : current;
        });
      })
      .catch((reason: unknown) => {
        if (previewEpoch.current !== epoch) return;
        setPreview(null);
        setPreviewError(normalizeCommandError(reason));
      })
      .finally(() => {
        if (previewEpoch.current === epoch) setPreviewLoading(false);
      });
    return () => {
      previewEpoch.current += 1;
    };
  }, [draft.description, draft.profileId, draft.densityProfileId, draft.intentionalMinimalReason, draft.durationSeconds, draft.presence, draft.delivery, draft.foregroundPriority, projectId]);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!projectId) {
      setError(availabilityError);
      return;
    }
    if (!canGenerate) {
      setError(availabilityError);
      return;
    }
    if (localRouteError) {
      setError(localRouteError);
      return;
    }
    if (minimalReasonMissing) {
      setError({ code: "FORM_INVALID", message: "Intentional minimal density requires a reason." });
      return;
    }
    if (targetMissing) {
      setError({ code: "FORM_INVALID", message: "Choose a section and, for a layer, a role from the current local preview." });
      return;
    }
    if (!providerId || !draft.description.trim()) {
      setError({ code: "FORM_INVALID", message: "A music description and Prompt Writer provider are required." });
      return;
    }

    const submission = retrySubmission ?? {
      request: makeRequest(draft, createMusicRequestId(), projectId, false),
      providerId,
    };
    setRetrySubmission(submission);
    setSubmitting(true);
    setError(null);
    try {
      await onGenerate(submission);
      setRetrySubmission(null);
    } catch (reason) {
      setError(normalizeCommandError(reason));
    } finally {
      setSubmitting(false);
    }
  };

  const profileLabel = useMemo(
    () => MUSIC_STYLE_PROFILES.find((profile) => profile.id === draft.profileId)?.label ?? draft.profileId,
    [draft.profileId],
  );

  return (
    <section className="expert-music-panel" aria-labelledby="expert-music-title">
      <div className="expert-music-heading">
        <div>
          <p className="eyebrow">EXPERT CANDIDATE</p>
          <h3 id="expert-music-title">Prompt Writer writes text only</h3>
          <p>Local Timbre owns the plan and controls. Prompt Writer can return only prompt/lyrics after ModelPack and route admission; a rendered result remains a candidate, never final acceptance.</p>
        </div>
        <button className="secondary-button compact-button" type="button" onClick={onManageProviders}>Manage Prompt Writer</button>
      </div>

      <form className="expert-music-form" onSubmit={(event) => void submit(event)}>
        <label className="form-field">
          <span>Music description</span>
          <textarea value={draft.description} maxLength={2_000} rows={7} disabled={fieldsDisabled} placeholder="Describe genre, mood, and production intent." onChange={(event) => updateDraft({ description: event.target.value })} />
        </label>

        <label className="form-field">
          <span>Style profile</span>
          <select value={draft.profileId} disabled={fieldsDisabled} onChange={(event) => updateDraft({ profileId: event.target.value as StyleProfileId })}>
            {MUSIC_STYLE_PROFILES.map((profile) => <option key={profile.id} value={profile.id}>{profile.label}</option>)}
          </select>
        </label>

        <label className="form-field">
          <span>Duration</span>
          <select value={draft.durationSeconds} disabled={fieldsDisabled} onChange={(event) => updateDraft({ durationSeconds: Number(event.target.value) as SimpleMusicDurationSeconds })}>
            {SIMPLE_MUSIC_DURATION_OPTIONS.map((option) => <option key={option.seconds} value={option.seconds}>{option.label}</option>)}
          </select>
        </label>

        <label className="form-field">
          <span>Quality intent</span>
          <select value={draft.qualityPolicy} disabled={fieldsDisabled} onChange={(event) => updateDraft({ qualityPolicy: event.target.value as QualityPolicy })}>
            <option value="candidate_only">Candidate only</option>
            <option value="arrangement_guarded">Guarded arrangement</option>
          </select>
        </label>

        <label className="form-field">
          <span>Render scope</span>
          <select value={draft.renderScope} disabled={fieldsDisabled} onChange={(event) => updateDraft({ renderScope: event.target.value as RenderScope, sectionId: event.target.value === "full_song" ? "" : draft.sectionId, role: event.target.value === "layer" ? draft.role : null })}>
            <option value="full_song">Full song</option>
            <option value="section">Section</option>
            <option value="layer">Layer</option>
          </select>
        </label>

        <label className="form-field">
          <span>Density</span>
          <select value={draft.densityProfileId} disabled={fieldsDisabled} onChange={(event) => updateDraft({ densityProfileId: event.target.value as DensityProfileId })}>
            <option value="balanced-v1">Balanced</option>
            <option value="intentional-minimal-v1">Intentional minimal</option>
          </select>
        </label>

        {draft.densityProfileId === "intentional-minimal-v1" && (
          <label className="form-field" data-wide>
            <span>Why minimal?</span>
            <input value={draft.intentionalMinimalReason} maxLength={500} disabled={fieldsDisabled} onChange={(event) => updateDraft({ intentionalMinimalReason: event.target.value })} />
          </label>
        )}

        <label className="form-field">
          <span>Vocal presence</span>
          <select value={draft.presence} disabled={fieldsDisabled} onChange={(event) => {
            const presence = event.target.value as VocalPresence;
            updateDraft({ presence, delivery: presence === "instrumental" ? null : "restrained", foregroundPriority: presence === "instrumental" ? "none" : "high" });
          }}>
            <option value="instrumental">Instrumental</option>
            <option value="lead_vocal">Lead vocal</option>
            <option value="lead_duet">Lead duet</option>
          </select>
        </label>

        {draft.presence !== "instrumental" && (
          <label className="form-field">
            <span>Vocal delivery</span>
            <select value={draft.delivery ?? "restrained"} disabled={fieldsDisabled} onChange={(event) => updateDraft({ delivery: event.target.value as VocalDelivery })}>
              <option value="restrained">Restrained</option><option value="intimate">Intimate</option><option value="breathy">Breathy</option><option value="clear">Clear</option><option value="powerful">Powerful</option><option value="belting">Belting</option>
            </select>
          </label>
        )}

        {draft.renderScope !== "full_song" && (
          <label className="form-field">
            <span>Preview section</span>
            <select value={draft.sectionId} disabled={fieldsDisabled || previewLoading || !preview?.sections.length} onChange={(event) => updateDraft({ sectionId: event.target.value })}>
              {!preview?.sections.length && <option value="">Preview a valid draft first</option>}
              {preview?.sections.map((section) => <option key={section.sectionId} value={section.sectionId}>{section.sectionId} · {section.sectionFunction}</option>)}
            </select>
          </label>
        )}

        {draft.renderScope === "layer" && (
          <label className="form-field">
            <span>Preview role</span>
            <select value={draft.role ?? ""} disabled={fieldsDisabled || !selectedSection} onChange={(event) => updateDraft({ role: event.target.value as ArrangementRole })}>
              <option value="">Choose a role</option>
              {ROLE_OPTIONS.map((role) => <option key={role.id} value={role.id}>{role.label}</option>)}
            </select>
          </label>
        )}

        <label className="form-field">
          <span>Prompt Writer (text only)</span>
          <select value={providerId} disabled={fieldsDisabled || providerLoading || !hasProviders} onChange={(event) => { setProviderId(event.target.value); setError(null); setRetrySubmission(null); }}>
            {!hasProviders && <option value="">No provider configured</option>}
            {providers.map((provider) => <option key={provider.id} value={provider.id}>{provider.name}{provider.isDefault ? " (default)" : ""} · {provider.model}</option>)}
          </select>
        </label>

        <div className="simple-music-summary" aria-live="polite">
          <strong>Local preview · {profileLabel}</strong>
          {previewLoading && <span>Compiling local section map…</span>}
          {!previewLoading && preview && <span>{preview.sections.length} sections · plan {preview.arrangementPlanSha256.slice(0, 12)}… · preview is not route readiness or a candidate.</span>}
          {!previewLoading && !preview && <span>Enter a valid description to request a local-only preview.</span>}
        </div>

        {previewError && <div className="inline-error expert-error" role="alert"><strong>{previewError.code}</strong><span>{commandErrorMessage(previewError)}</span></div>}
        {localRouteError && <div className="inline-error expert-error" role="status"><strong>{localRouteError.code}</strong><span>{localRouteError.message}</span><small>{localRouteError.guidance}</small></div>}
        {error && <div className="inline-error expert-error" role="alert"><strong>{error.code}</strong><span>{commandErrorMessage(error)}</span>{error.guidance && <small>{error.guidance}</small>}{error.code.startsWith("MODELPACK_") && onRefreshModelRuntime && <button className="secondary-button compact-button" type="button" onClick={onRefreshModelRuntime}>Refresh ModelPack status</button>}</div>}

        <button className="primary-button expert-music-generate" type="submit" disabled={fieldsDisabled || !submitEnabled} aria-describedby={!submitEnabled ? disabledDescriptionId : undefined} title={!submitEnabled ? commandErrorMessage(localRouteError ?? availabilityError) : undefined}>
          {submitting ? "Writing text and submitting candidate…" : "Submit ACE candidate"}
        </button>
      </form>
    </section>
  );
}

export default ExpertMusicPanel;
