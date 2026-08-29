import { useState, type FormEvent } from "react";

import { type CommandErrorDto } from "../ipc/generation";
import { commandErrorMessage } from "../ipc/model-runtime";

export interface AdvancedMusicPanelV2Props {
  readonly disabled: boolean;
  readonly canGenerate: boolean;
  readonly projectId: string | null;
  readonly blockedError: CommandErrorDto | null;
}

const ROUTE_BLOCKED: CommandErrorDto = {
  code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
  message: "The current ACE single-mix route only accepts Expert candidate-only full-song submissions.",
  route: "ace_single_mix_candidate_v1",
  qualityPolicy: "arrangement_guarded",
  renderScope: "full_song",
  guidance: "Advanced controls remain editable; select Expert candidate/full-song for the only current ACE route.",
};

/** Bounded advanced fields. This component emits a public request only; it does not compile a
 * plan or expose seed/model/path/worker/instrument-layer controls. */
export function AdvancedMusicPanelV2({
  disabled,
  canGenerate,
  projectId,
  blockedError,
}: AdvancedMusicPanelV2Props) {
  const [description, setDescription] = useState("");
  const [durationSeconds, setDurationSeconds] = useState("60");
  const [steps, setSteps] = useState("64");
  const [guidanceMilli, setGuidanceMilli] = useState("8000");
  const [bpm, setBpm] = useState("112");
  const [tonic, setTonic] = useState<"C" | "D" | "E" | "F" | "G" | "A" | "B">("C");
  const [mode, setMode] = useState<"major" | "minor">("major");
  const [timeNumerator, setTimeNumerator] = useState<2 | 3 | 4 | 6>(4);
  const [lmThinking, setLmThinking] = useState(false);
  const [error, setError] = useState<CommandErrorDto | null>(null);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!projectId || !canGenerate) {
      setError(blockedError ?? { code: "MODEL_RUNTIME_STATUS_LOADING", message: "Music ModelPack status is not ready." });
      return;
    }
    setError(ROUTE_BLOCKED);
    return;
  };

  return (
    <form className="parameter-form" onSubmit={(event) => void submit(event)}>
      <label className="form-field" data-wide><span>Description</span><textarea value={description} maxLength={2_000} rows={5} disabled={disabled} onChange={(event) => setDescription(event.target.value)} /></label>
      <label className="form-field"><span>Duration (seconds)</span><input type="number" value={durationSeconds} min="1" max="600" step="1" disabled={disabled} onChange={(event) => setDurationSeconds(event.target.value)} /></label>
      <label className="form-field"><span>Steps</span><input type="number" value={steps} min="1" max="200" step="1" disabled={disabled} onChange={(event) => setSteps(event.target.value)} /></label>
      <label className="form-field"><span>Guidance milli</span><input type="number" value={guidanceMilli} min="0" max="30000" step="1" disabled={disabled} onChange={(event) => setGuidanceMilli(event.target.value)} /></label>
      <label className="form-field"><span>BPM</span><input type="number" value={bpm} min="30" max="300" step="1" disabled={disabled} onChange={(event) => setBpm(event.target.value)} /></label>
      <label className="form-field"><span>Key</span><select value={tonic} disabled={disabled} onChange={(event) => setTonic(event.target.value as typeof tonic)}>{["C", "D", "E", "F", "G", "A", "B"].map((value) => <option key={value}>{value}</option>)}</select></label>
      <label className="form-field"><span>Mode</span><select value={mode} disabled={disabled} onChange={(event) => setMode(event.target.value as typeof mode)}><option value="major">Major</option><option value="minor">Minor</option></select></label>
      <label className="form-field"><span>Time signature</span><select value={timeNumerator} disabled={disabled} onChange={(event) => setTimeNumerator(Number(event.target.value) as typeof timeNumerator)}>{[2, 3, 4, 6].map((value) => <option key={value} value={value}>{value}/4</option>)}</select></label>
      <label className="toggle-field"><input type="checkbox" checked={lmThinking} disabled={disabled} onChange={(event) => setLmThinking(event.target.checked)} /><span><strong>LM thinking</strong><small>Bounded advanced control only.</small></span></label>
      <div className="inline-error expert-error" role="status"><strong>{ROUTE_BLOCKED.code}</strong><span>{ROUTE_BLOCKED.message}</span></div>
      {error && <div className="inline-error expert-error" role="alert"><strong>{error.code}</strong><span>{commandErrorMessage(error)}</span></div>}
      <button className="primary-button" type="submit" disabled={true} title={ROUTE_BLOCKED.message}>Route unavailable</button>
    </form>
  );
}
