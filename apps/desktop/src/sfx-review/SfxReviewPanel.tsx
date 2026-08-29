import { useCallback, useEffect, useRef, useState } from "react";

import { normalizeCommandError, type CommandErrorDto } from "../ipc/generation";
import {
  hasMinimumTrimmedScalars,
  isSafeHumanNotes,
  type SfxBlindReviewSlotV1,
  type SfxHumanRejectionCode,
  type SfxHumanReviewSubmissionV1,
  type SfxReviewBatchProjectionV1,
  type SfxReviewCandidateProjectionV1,
} from "./contracts";
import {
  getSfxReviewAudio,
  listSfxReviewBatches,
  submitSfxHumanReview,
  syncSfxReviewBatch,
} from "./ipc";
import { bindBlindPlayer, createBlindPlayerState, reduceBlindPlayer } from "./waveform";
import "./sfx-review.css";

const REJECTION_OPTIONS: readonly { readonly value: SfxHumanRejectionCode; readonly label: string }[] = [
  { value: "noise_without_event", label: "只有噪声、无清晰事件" },
  { value: "piercing_or_harsh", label: "刺耳或存在安全风险" },
  { value: "wrong_event", label: "事件类型不符" },
  { value: "wrong_temporal_shape", label: "时间形态不符" },
  { value: "wrong_material_or_scale", label: "材质或尺度不符" },
  { value: "unwanted_impact", label: "出现不需要的冲击" },
  { value: "unwanted_music_or_rhythm", label: "出现音乐或节奏" },
  { value: "repetition_or_loop_artifact", label: "重复或循环接缝瑕疵" },
  { value: "muddy_or_indistinct", label: "浑浊、辨识度不足" },
  { value: "mastering_degraded_source", label: "母带处理损伤源素材" },
  { value: "other_described", label: "其他（必须备注）" },
];

export function SfxReviewPanel() {
  const [batches, setBatches] = useState<readonly SfxReviewBatchProjectionV1[]>([]);
  const [selected, setSelected] = useState<SfxReviewBatchProjectionV1 | null>(null);
  const [requestId, setRequestId] = useState("");
  const [reviewerId, setReviewerId] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<CommandErrorDto | null>(null);

  const refresh = useCallback(async () => {
    try {
      const next = await listSfxReviewBatches();
      setBatches(next);
      setSelected((current) => next.find((batch) => batch.requestId === current?.requestId) ?? next[0] ?? null);
      setError(null);
    } catch (reason) {
      setError(normalizeCommandError(reason));
    }
  }, []);

  useEffect(() => { void refresh(); }, [refresh]);

  const sync = async () => {
    if (!requestId.trim()) return;
    setBusy(true);
    try {
      const batch = await syncSfxReviewBatch(requestId.trim());
      setSelected(batch);
      setBatches((current) => [batch, ...current.filter((item) => item.requestId !== batch.requestId)]);
      setError(null);
    } catch (reason) {
      setError(normalizeCommandError(reason));
    } finally {
      setBusy(false);
    }
  };

  const acceptUpdatedBatch = (batch: SfxReviewBatchProjectionV1) => {
    setSelected(batch);
    setBatches((current) => current.map((item) => item.requestId === batch.requestId ? batch : item));
  };

  return (
    <section className="panel sfx-review-panel" aria-labelledby="sfx-review-heading">
      <div className="sfx-review-heading">
        <div>
          <span className="eyebrow">CANDIDATE QA · HUMAN ONLY</span>
          <h2 id="sfx-review-heading">音效候选质检与双盲复核</h2>
          <p>技术通过只允许进入人工试听；这里不会把候选标为 qualified、green 或最终可发布。</p>
        </div>
        <button className="secondary-button compact-button" type="button" onClick={() => void refresh()}>刷新</button>
      </div>

      <div className="sfx-review-controls">
        <label>Production request ID<input value={requestId} onChange={(event) => setRequestId(event.target.value)} /></label>
        <button className="primary-button" type="button" disabled={busy || requestId.trim() === ""} onClick={() => void sync()}>{busy ? "同步中…" : "同步候选事实"}</button>
        <label>人工审核员 ID<input value={reviewerId} onChange={(event) => setReviewerId(event.target.value)} placeholder="必须由真实人工填写" /></label>
      </div>
      {error && <div className="error-banner" role="alert"><strong>{error.code}</strong><span>{error.message}</span><small>若为 stale/conflict/tamper，请刷新批次并重新确认 A/B 后再提交。</small></div>}

      <div className="sfx-review-layout">
        <nav className="sfx-review-batches" aria-label="候选批次">
          {batches.length === 0 && <p>尚无已同步的 production candidate batch。</p>}
          {batches.map((batch) => (
            <button key={batch.requestId} type="button" data-active={selected?.requestId === batch.requestId} onClick={() => setSelected(batch)}>
              <strong>{batch.requestId}</strong><span>{batch.category} · {batch.summary.status}</span>
            </button>
          ))}
        </nav>
        <div className="sfx-review-detail">
          {selected ? <BatchReview batch={selected} reviewerId={reviewerId} onUpdated={acceptUpdatedBatch} onError={(reason) => setError(normalizeCommandError(reason))} /> : <p>选择或同步一个批次后开始复核。</p>}
        </div>
      </div>
    </section>
  );
}

function BatchReview({ batch, reviewerId, onUpdated, onError }: {
  readonly batch: SfxReviewBatchProjectionV1;
  readonly reviewerId: string;
  readonly onUpdated: (batch: SfxReviewBatchProjectionV1) => void;
  readonly onError: (error: unknown) => void;
}) {
  const summary = batch.summary;
  const technicalPassRate = `${(100 * summary.technicalPassCount / summary.expectedCandidateCount).toFixed(1)}%`;
  const humanPassRate = `${(100 * summary.humanPassCount / summary.expectedCandidateCount).toFixed(1)}%`;
  return <>
    <dl className="sfx-review-summary">
      <div><dt>真实分母</dt><dd>{summary.observedCandidateCount}/{summary.expectedCandidateCount}</dd></div>
      <div><dt>Runtime 失败/取消</dt><dd>{summary.runtimeFailureCount}/{summary.runtimeCancelledCount}</dd></div>
      <div><dt>技术通过/拒绝</dt><dd>{summary.technicalPassCount}/{summary.technicalRejectionCount}</dd></div>
      <div><dt>人工通过/拒绝</dt><dd>{summary.humanPassCount}/{summary.humanFailCount}</dd></div>
      <div><dt>技术通过率</dt><dd>{technicalPassRate}</dd></div>
      <div><dt>人工通过率</dt><dd>{humanPassRate}</dd></div>
      <div><dt>等待人工</dt><dd>{summary.awaitingHumanReviewCount}</dd></div>
      <div><dt>机器错误安慰</dt><dd>{summary.machineFalseReassuranceCount}</dd></div>
      <div><dt>Qualification</dt><dd>未授予</dd></div>
    </dl>
    <div className="sfx-review-failures">
      {batch.candidates.filter((candidate) => candidate.blindSlotId === null).map((candidate, index) => <div key={`${candidate.state}-${index}`}><strong>{candidate.state}</strong><span>{(candidate.terminalErrorCode ?? candidate.technicalFailureCodes.join(", ")) || "未进入试听"}</span></div>)}
    </div>
    {batch.package ? batch.package.slots.map((slot) => {
      const candidate = batch.candidates.find((item) => item.blindSlotId === slot.slotId);
      if (!candidate) return null;
      return <BlindSlotReview key={slot.slotId} slot={slot} candidate={candidate} packageId={batch.package!.packageId} packageSha256={batch.package!.packageSha256} reviewerId={reviewerId} onUpdated={onUpdated} onError={onError} />;
    }) : <p>当前没有技术通过候选；失败项仍保留在上方真实分母中。</p>}
  </>;
}

function BlindSlotReview({ slot, candidate, packageId, packageSha256, reviewerId, onUpdated, onError }: {
  readonly slot: SfxBlindReviewSlotV1;
  readonly candidate: SfxReviewCandidateProjectionV1;
  readonly packageId: string;
  readonly packageSha256: string;
  readonly reviewerId: string;
  readonly onUpdated: (batch: SfxReviewBatchProjectionV1) => void;
  readonly onError: (error: unknown) => void;
}) {
  const [answers, setAnswers] = useState<Record<string, boolean | null>>({ recognizableEvent: null, matchesDesignSpec: null, pleasantAndSafe: null, usableAsLayer: null, usableAsFinishedEffect: null });
  const [preferred, setPreferred] = useState<"" | "a" | "b" | "no_preference" | "both_unusable">("");
  const [readiness, setReadiness] = useState<"" | "not_ready" | "source_development_usable" | "commercial_candidate">("");
  const [codes, setCodes] = useState<readonly SfxHumanRejectionCode[]>([]);
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const complete = Object.values(answers).every((value) => value !== null) && preferred !== "" && readiness !== "" && reviewerId.trim() !== "";
  const humanPass = complete && Object.values(answers).every(Boolean) && preferred !== "both_unusable";
  const notesAreSafe = isSafeHumanNotes(notes);
  const consistent = complete && notesAreSafe && (humanPass ? codes.length === 0 : codes.length > 0 && readiness === "not_ready") && (!codes.includes("other_described") || hasMinimumTrimmedScalars(notes, 8));

  const submit = async () => {
    if (!consistent) return;
    const revision = candidate.humanReviewRevisionCount + 1;
    const submission: SfxHumanReviewSubmissionV1 = {
      schemaVersion: "1.0.0", reviewId: `human-review-${crypto.randomUUID()}`, revision,
      reviewerKind: "human", reviewerId: reviewerId.trim(), packageId, packageSha256,
      slotId: slot.slotId, candidateFingerprintSha256: slot.candidateFingerprintSha256,
      variantASha256: slot.variantA.artifactSha256, variantBSha256: slot.variantB.artifactSha256,
      recognizableEvent: answers.recognizableEvent!, matchesDesignSpec: answers.matchesDesignSpec!,
      pleasantAndSafe: answers.pleasantAndSafe!, usableAsLayer: answers.usableAsLayer!,
      usableAsFinishedEffect: answers.usableAsFinishedEffect!, commercialReadiness: readiness,
      preferredVariant: preferred, rejectionCodes: codes, notes: notes.trim(),
      supersedesReviewSha256: candidate.humanReviewSha256,
    };
    setBusy(true);
    try { onUpdated(await submitSfxHumanReview(submission)); } catch (error) { onError(error); } finally { setBusy(false); }
  };

  return <article className="sfx-review-slot">
    <header><div><span className="eyebrow">BLIND SLOT</span><h3>{slot.slotId}</h3></div><span>{candidate.sourceDevelopmentDisposition}</span></header>
    <div className="sfx-review-audio-grid">
      <BlindAudio label="A" loopExpected={slot.loopExpected} token={slot.variantA.artifactToken} expectedSha256={slot.variantA.artifactSha256} packageSha256={packageSha256} onError={onError} />
      <BlindAudio label="B" loopExpected={slot.loopExpected} token={slot.variantB.artifactToken} expectedSha256={slot.variantB.artifactSha256} packageSha256={packageSha256} onError={onError} />
    </div>
    <div className="sfx-review-questions">
      {([ ["recognizableEvent", "事件可辨认"], ["matchesDesignSpec", "符合设计规格"], ["pleasantAndSafe", "听感安全且不过度刺耳"], ["usableAsLayer", "可作为分层素材"], ["usableAsFinishedEffect", "可作为完成音效"] ] as const).map(([key, label]) => <BooleanChoice key={key} label={label} value={answers[key] ?? null} onChange={(value) => setAnswers((current) => ({ ...current, [key]: value }))} />)}
      <label>偏好版本<select value={preferred} onChange={(event) => setPreferred(event.target.value as typeof preferred)}><option value="">未判断</option><option value="a">A</option><option value="b">B</option><option value="no_preference">无偏好</option><option value="both_unusable">两者均不可用</option></select></label>
      <label>商业准备度<select value={readiness} onChange={(event) => setReadiness(event.target.value as typeof readiness)}><option value="">未判断</option><option value="not_ready">未准备</option><option value="source_development_usable">仅源素材开发可用</option><option value="commercial_candidate">商业候选（不会自动升级）</option></select></label>
    </div>
    <fieldset className="sfx-review-rejections"><legend>结构化拒绝原因（失败时至少一项）</legend>{REJECTION_OPTIONS.map((option) => <label key={option.value}><input type="checkbox" checked={codes.includes(option.value)} onChange={(event) => setCodes((current) => event.target.checked ? [...current, option.value] : current.filter((code) => code !== option.value))} />{option.label}</label>)}</fieldset>
    <label className="sfx-review-notes">人工备注<textarea rows={3} value={notes} aria-invalid={!notesAreSafe} onChange={(event) => setNotes(event.target.value)} /></label>
    {!notesAreSafe && <small className="sfx-review-help">备注最多 1000 个 Unicode 字符，且不能包含 TAB、换行或其他控制字符。</small>}
    <button className="primary-button" type="button" disabled={!consistent || busy} onClick={() => void submit()}>{busy ? "提交中…" : candidate.humanReviewSha256 ? "追加修订" : "提交人工复核"}</button>
    {!consistent && <small className="sfx-review-help">所有判断均需人工明确选择；失败必须选择拒绝原因并标记为“未准备”。</small>}
  </article>;
}

function BooleanChoice({ label, value, onChange }: { readonly label: string; readonly value: boolean | null; readonly onChange: (value: boolean) => void }) {
  return <fieldset><legend>{label}</legend><label><input type="radio" checked={value === true} onChange={() => onChange(true)} />是</label><label><input type="radio" checked={value === false} onChange={() => onChange(false)} />否</label></fieldset>;
}

function BlindAudio({ label, loopExpected, token, expectedSha256, packageSha256, onError }: { readonly label: string; readonly loopExpected: boolean; readonly token: string; readonly expectedSha256: string; readonly packageSha256: string; readonly onError: (error: unknown) => void }) {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [url, setUrl] = useState<string | null>(null);
  const [player, setPlayer] = useState(createBlindPlayerState);
  const [busy, setBusy] = useState(false);
  useEffect(() => () => { if (url) URL.revokeObjectURL(url); }, [url]);
  const load = async () => {
    setBusy(true);
    try {
      if (url) URL.revokeObjectURL(url);
      setUrl(null);
      setPlayer(createBlindPlayerState());
      const payload = await getSfxReviewAudio(packageSha256, token);
      const nextPlayer = bindBlindPlayer(payload, { token, sha256: expectedSha256, loopExpected });
      setUrl(URL.createObjectURL(new Blob([Uint8Array.from(payload.bytes)], { type: payload.mimeType })));
      setPlayer(nextPlayer);
    } catch (error) {
      setUrl(null);
      setPlayer(createBlindPlayerState());
      onError(error);
    } finally { setBusy(false); }
  };
  const seek = (seconds: number) => {
    const next = reduceBlindPlayer(player, { type: "seek", seconds });
    if (audioRef.current) audioRef.current.currentTime = next.currentTime;
    setPlayer(next);
  };
  const playback = player.playback;
  return <div className="sfx-review-audio"><strong>版本 {label}</strong>{url && playback ? <>
    <div className="sfx-review-waveform" aria-label={`版本 ${label} 波形`} aria-hidden="true">{playback.peaks.map((peak, index) => <span key={index} style={{ height: `${Math.max(4, peak * 100)}%` }} />)}</div>
    <input aria-label={`版本 ${label} 波形定位`} type="range" min={0} max={playback.durationSeconds} step={0.001} value={player.currentTime} onChange={(event) => seek(Number(event.target.value))} />
    <audio controls ref={audioRef} preload="metadata" src={url} loop={player.loopEnabled} onTimeUpdate={(event) => setPlayer((state) => reduceBlindPlayer(state, { type: "time_update", seconds: event.currentTarget.currentTime }))} />
    {playback.loopControlAvailable && <label className="sfx-review-loop"><input type="checkbox" checked={player.loopEnabled} onChange={(event) => setPlayer((state) => reduceBlindPlayer(state, { type: "set_loop", enabled: event.target.checked }))} />版本 {label} 独立循环试听</label>}
  </> : <button className="secondary-button" type="button" disabled={busy} onClick={() => void load()}>{busy ? "校验中…" : `加载 ${label}`}</button>}</div>;
}
