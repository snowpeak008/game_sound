import {
  musicRouteOverviewSnapshot,
  type MusicRouteOverviewEntry,
  type MusicRouteOverviewState,
} from "../ipc/route-overview";
import { commandErrorMessage } from "../ipc/model-runtime";

export interface MusicRouteOverviewPanelProps {
  readonly state: MusicRouteOverviewState;
  readonly onRefresh: () => void;
}

/**
 * A display-only view of backend-resolved route state. It deliberately does not turn the
 * generic ACE substrate or `musicReady` into a callable UI route.
 */
export function MusicRouteOverviewPanel({ state, onRefresh }: MusicRouteOverviewPanelProps) {
  const overview = musicRouteOverviewSnapshot(state);
  const refreshing = state.status === "refreshing";

  return (
    <section className="panel music-route-overview-panel" aria-labelledby="music-route-overview-title">
      <div className="panel-heading">
        <div>
          <span className="eyebrow">MUSIC EXECUTION ROUTES</span>
          <h2 id="music-route-overview-title">Music route status</h2>
        </div>
        <button
          className="secondary-button compact-button"
          type="button"
          aria-label="Refresh music route status"
          aria-busy={refreshing}
          onClick={onRefresh}
        >
          {refreshing ? "Refreshing" : "Refresh routes"}
        </button>
      </div>
      <p className="panel-subtitle">
        Route status is resolved by the local backend. A generic ACE runtime is an internal
        substrate, not a public ready route; ModelPack installation alone never verifies an arranger.
      </p>

      <RouteQueryNotice state={state} />

      {overview && (
        <div className="music-route-overview-content">
          <article className="music-route-substrate" data-status={overview.genericAceSingleMixSubstrate.status}>
            <div>
              <span className="route-visibility">Internal only</span>
              <strong>Generic ACE single-mix substrate</strong>
              <code>{overview.genericAceSingleMixSubstrate.routeId}</code>
            </div>
            <RouteStatus entry={overview.genericAceSingleMixSubstrate} />
          </article>
          <p className="music-route-current-blocker" role="status">
            All currently legal public music routes are blocked. The seven Expert defaults require
            verified LM evidence; guarded, section, layer, base, stem, support-layer, and reference
            routes are not made ready by this substrate.
          </p>
          <div className="music-route-list" aria-label="Current public music route states">
            {overview.publicExpertCandidateProfiles.map((entry) => <RouteCard key={`expert-${entry.profileId}`} entry={entry} />)}
            {overview.guardedFullSongRoutes.map((entry) => <RouteCard key={`guarded-${entry.productMode}`} entry={entry} />)}
            <RouteCard entry={overview.sectionCandidateRoute} />
            <RouteCard entry={overview.layerCandidateRoute} />
          </div>
        </div>
      )}
    </section>
  );
}

function RouteQueryNotice({ state }: { readonly state: MusicRouteOverviewState }) {
  switch (state.status) {
    case "loading":
      return <p className="music-route-notice" role="status">Reading backend route evidence. Public music submission remains unavailable.</p>;
    case "refreshing":
      return <p className="music-route-notice" role="status">Refreshing route evidence. The previous snapshot is display-only and does not enable submission.</p>;
    case "error":
      return (
        <div className="error-banner music-route-query-error" role="alert">
          <strong>{state.error.code}</strong>
          <span>{commandErrorMessage(state.error)}</span>
          <small>Route status is fail-closed until a fresh backend response is accepted.</small>
        </div>
      );
    case "ready":
      return <p className="music-route-notice ready" role="status">Route evidence loaded from the local backend. Submission admission is still rechecked server-side.</p>;
  }
}

function RouteCard({ entry }: { readonly entry: MusicRouteOverviewEntry }) {
  return (
    <article className="music-route-card" data-status={entry.status}>
      <div className="music-route-card-heading">
        <div>
          <strong>{routeLabel(entry)}</strong>
          <code>{entry.routeId}</code>
        </div>
        <RouteStatus entry={entry} />
      </div>
      <dl>
        <div><dt>Mode</dt><dd>{entry.productMode}</dd></div>
        <div><dt>Profile</dt><dd>{entry.profileId}</dd></div>
        <div><dt>Scope</dt><dd>{entry.renderScope}</dd></div>
        <div><dt>LM thinking</dt><dd>{entry.lmThinking ? "required" : "off"}</dd></div>
      </dl>
      <RouteGuidance entry={entry} />
    </article>
  );
}

function RouteStatus({ entry }: { readonly entry: MusicRouteOverviewEntry }) {
  return <span className="route-status">{entry.status === "ready" ? "ready" : "blocked"}</span>;
}

function RouteGuidance({ entry }: { readonly entry: MusicRouteOverviewEntry }) {
  const guidance = [...entry.blockers, ...entry.limitations]
    .map((diagnostic) => diagnostic.guidance)
    .filter((value, index, all) => all.indexOf(value) === index)
    .slice(0, 2);
  if (guidance.length === 0) return <p className="route-guidance">No additional safe route detail is available.</p>;
  return <ul className="route-guidance">{guidance.map((message) => <li key={message}>{message}</li>)}</ul>;
}

function routeLabel(entry: MusicRouteOverviewEntry): string {
  if (entry.routeId === "popular_music_arranger_guarded_full_song_v1") return `${entry.productMode} guarded full song`;
  if (entry.routeId === "ace_section_candidate_v1") return "Expert section candidate";
  if (entry.routeId === "ace_layer_candidate_v1") return "Expert layer candidate";
  return `Expert candidate: ${entry.profileId}`;
}

export default MusicRouteOverviewPanel;
