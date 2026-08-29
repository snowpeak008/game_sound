import { useEffect, useRef, useState } from "react";

import {
  listMusicCandidatesV2,
  normalizeCommandError,
  type CommandErrorDto,
  type MusicArrangementCandidateProjectionV2Dto,
} from "../ipc/generation";
import { commandErrorMessage } from "../ipc/model-runtime";

export interface MusicCandidateListProps {
  /** Bump only after an accepted v2 submission. The list is always loaded from the durable
   * candidate projection, never reconstructed from React submission state. */
  readonly refreshToken: number;
}

export function MusicCandidateList({ refreshToken }: MusicCandidateListProps) {
  const [candidates, setCandidates] = useState<readonly MusicArrangementCandidateProjectionV2Dto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<CommandErrorDto | null>(null);
  const epochRef = useRef(0);

  useEffect(() => {
    const epoch = epochRef.current + 1;
    epochRef.current = epoch;
    setLoading(true);
    setError(null);
    void listMusicCandidatesV2()
      .then((next) => {
        if (epochRef.current === epoch) setCandidates(next);
      })
      .catch((reason: unknown) => {
        if (epochRef.current === epoch) setError(normalizeCommandError(reason));
      })
      .finally(() => {
        if (epochRef.current === epoch) setLoading(false);
      });
    return () => {
      epochRef.current += 1;
    };
  }, [refreshToken]);

  return (
    <section className="panel music-candidate-list" aria-labelledby="music-candidate-list-title">
      <div className="panel-heading">
        <div>
          <span className="eyebrow">DURABLE CANDIDATES</span>
          <h2 id="music-candidate-list-title">Music candidates</h2>
        </div>
        <span className="provider-lock">NOT FINAL ACCEPTANCE</span>
      </div>
      <p className="panel-subtitle">This list is reloaded from the persisted v2 candidate projection. A rendered candidate is not human-approved, final, or source-quality-90.</p>
      {loading && <p className="panel-subtitle">Loading persisted candidates…</p>}
      {error && <div className="error-banner" role="alert"><strong>{error.code}</strong><span>{commandErrorMessage(error)}</span></div>}
      {!loading && !error && candidates.length === 0 && <p className="panel-subtitle">No music candidate has been submitted yet.</p>}
      {!loading && !error && candidates.length > 0 && (
        <ul className="music-candidate-items">
          {candidates.map((candidate) => (
            <li key={candidate.candidateId}>
              <strong>{candidate.candidateId}</strong>
              <span>{candidate.styleProfileId} · {candidate.qualityPolicy} · {candidate.renderScope}</span>
              <span>{candidate.dispatchStatus} · {candidate.qualityStatus} · {candidate.jobReference ?? "pending receipt"}</span>
              <small>Candidate only — no final acceptance is implied.</small>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export default MusicCandidateList;
