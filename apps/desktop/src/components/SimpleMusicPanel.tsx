import { useMemo, useState, type FormEvent } from "react";

import { type CommandErrorDto } from "../ipc/generation";
import { commandErrorMessage } from "../ipc/model-runtime";
import {
  MUSIC_STYLE_PROFILES,
  SIMPLE_MUSIC_DURATION_OPTIONS,
  SIMPLE_MUSIC_MOOD_OPTIONS,
  SIMPLE_MUSIC_VOCAL_OPTIONS,
  getMusicStyleProfile,
  type SimpleMusicSelection,
} from "../presets/music-presets";
import "./SimpleMusicPanel.css";

export interface SimpleMusicPanelProps {
  readonly disabled?: boolean;
  readonly canGenerate?: boolean;
  readonly projectId: string | null;
  readonly blockedError?: CommandErrorDto | null;
  readonly disabledDescriptionId?: string;
  readonly onRefreshModelRuntime?: () => void;
}

type SubmitState =
  | { readonly status: "idle" }
  | { readonly status: "submitting" }
  | { readonly status: "submitted"; readonly message: string }
  | { readonly status: "error"; readonly error: CommandErrorDto };

const DEFAULT_SELECTION: SimpleMusicSelection = {
  profileId: "rock-balanced-v1",
  moodId: "warm",
  durationSeconds: 60,
  vocalMode: "instrumental",
};

const ROUTE_BLOCKED: CommandErrorDto = {
  code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
  message: "The current ACE single-mix route only accepts Expert candidate-only full-song submissions.",
  profileId: "rock-balanced-v1",
  route: "ace_single_mix_candidate_v1",
  qualityPolicy: "arrangement_guarded",
  renderScope: "full_song",
  guidance: "Simple requests remain editable. Use Expert candidate/full-song when an ACE candidate is appropriate.",
};

export function SimpleMusicPanel({
  disabled = false,
  canGenerate = false,
  projectId,
  blockedError = null,
  disabledDescriptionId,
  onRefreshModelRuntime,
}: SimpleMusicPanelProps) {
  const [selection, setSelection] = useState<SimpleMusicSelection>(DEFAULT_SELECTION);
  const [submitState, setSubmitState] = useState<SubmitState>({ status: "idle" });
  const profile = useMemo(() => getMusicStyleProfile(selection.profileId), [selection.profileId]);
  const isSubmitting = submitState.status === "submitting";
  const fieldsDisabled = disabled || isSubmitting;
  const routeBlocked = ROUTE_BLOCKED;
  const availabilityError = blockedError ?? {
    code: "MODEL_RUNTIME_STATUS_LOADING",
    message: "Local music ModelPack status is still loading.",
  };
  const generationEnabled = false;
  const generateDisabled = fieldsDisabled || !generationEnabled;

  const change = (next: SimpleMusicSelection) => {
    setSelection(next);
    setSubmitState({ status: "idle" });
  };

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!projectId) {
      setSubmitState({ status: "error", error: availabilityError });
      return;
    }
    if (!canGenerate) {
      setSubmitState({ status: "error", error: availabilityError });
      return;
    }
    setSubmitState({ status: "error", error: routeBlocked });
    return;
  };

  return (
    <section className="simple-music-panel" aria-labelledby="simple-music-title">
      <div className="simple-music-heading">
        <div>
          <p className="eyebrow">SIMPLE</p>
          <h3 id="simple-music-title">Bounded balanced arrangement</h3>
          <p>Style, duration, vocal performance, and mood are bounded choices. Timbre compiles the authoritative arrangement plan locally.</p>
        </div>
        <span className="simple-music-offline-badge">LOCAL PLAN AUTHORITY</span>
      </div>

      <form className="simple-music-form" onSubmit={(event) => void submit(event)}>
        <label className="form-field">
          <span>Style profile</span>
          <select value={selection.profileId} disabled={fieldsDisabled} onChange={(event) => change({ ...selection, profileId: event.target.value as SimpleMusicSelection["profileId"] })}>
            {MUSIC_STYLE_PROFILES.map((option) => <option key={option.id} value={option.id}>{option.label}</option>)}
          </select>
        </label>

        <label className="form-field">
          <span>Mood</span>
          <select value={selection.moodId} disabled={fieldsDisabled} onChange={(event) => change({ ...selection, moodId: event.target.value as SimpleMusicSelection["moodId"] })}>
            {SIMPLE_MUSIC_MOOD_OPTIONS.map((option) => <option key={option.id} value={option.id}>{option.label}</option>)}
          </select>
        </label>

        <label className="form-field">
          <span>Duration</span>
          <select value={selection.durationSeconds} disabled={fieldsDisabled} onChange={(event) => change({ ...selection, durationSeconds: Number(event.target.value) as SimpleMusicSelection["durationSeconds"] })}>
            {SIMPLE_MUSIC_DURATION_OPTIONS.map((option) => <option key={option.seconds} value={option.seconds}>{option.label}</option>)}
          </select>
        </label>

        <label className="form-field">
          <span>Vocal performance</span>
          <select value={selection.vocalMode} disabled={fieldsDisabled} onChange={(event) => change({ ...selection, vocalMode: event.target.value as SimpleMusicSelection["vocalMode"] })}>
            {SIMPLE_MUSIC_VOCAL_OPTIONS.map((option) => <option key={option.id} value={option.id}>{option.label}</option>)}
          </select>
        </label>

        <div className="simple-music-summary" aria-live="polite">
          <strong>{profile.label}</strong>
          <span>{profile.description}. Fixed policy: guarded / full song / balanced.</span>
        </div>

        <div className="simple-music-message" data-status="error" role="status">
          <strong>{routeBlocked.code}</strong>
          <span>{routeBlocked.message}</span>
          {routeBlocked.guidance && <small>{routeBlocked.guidance}</small>}
        </div>

        <button
          className="primary-button simple-music-generate"
          type="submit"
          disabled={generateDisabled}
          aria-describedby={disabledDescriptionId}
          title={commandErrorMessage(routeBlocked)}
        >
          {isSubmitting ? "Submitting candidate…" : "Route unavailable"}
        </button>
      </form>

      {submitState.status === "submitted" && <p className="simple-music-message" data-status="submitted" role="status">{submitState.message}</p>}
      {submitState.status === "error" && submitState.error.code !== routeBlocked.code && (
        <div className="simple-music-message" data-status="error" role="alert">
          <strong>{submitState.error.code}</strong>
          <span>{commandErrorMessage(submitState.error)}</span>
          {submitState.error.guidance && <small>{submitState.error.guidance}</small>}
          {submitState.error.code.startsWith("MODELPACK_") && onRefreshModelRuntime && (
            <button className="secondary-button compact-button" type="button" onClick={onRefreshModelRuntime}>Refresh ModelPack status</button>
          )}
        </div>
      )}
    </section>
  );
}

export default SimpleMusicPanel;
