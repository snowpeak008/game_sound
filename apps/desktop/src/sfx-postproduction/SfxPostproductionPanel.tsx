import { useCallback, useEffect, useRef, useState } from "react";

import { normalizeCommandError, type CommandErrorDto } from "../ipc/generation";
import { bindBlindPlayer, createBlindPlayerState, reduceBlindPlayer } from "../sfx-review/waveform";
import {
  canSubmitHumanPromotion,
  hasSafePromotionNotes,
  uniqueVariantIds,
  type SfxMasteringComparisonSetV1,
  type SfxMasteringVariantV1,
  type SfxPostproductionProjectionV1,
} from "./contracts";
import {
  buildSfxMasteringComparisonSet,
  getSfxMasteringVariantAudio,
  getSfxPostproduction,
  submitSfxHumanPromotion,
} from "./ipc";
import "./sfx-postproduction.css";

export function SfxPostproductionPanel() {
  const [projection, setProjection] = useState<SfxPostproductionProjectionV1 | null>(null);
  const [selectedIds, setSelectedIds] = useState<readonly string[]>([]);
  const [comparison, setComparison] = useState<SfxMasteringComparisonSetV1 | null>(null);
  const [winner, setWinner] = useState("");
  const [reviewerId, setReviewerId] = useState("");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<CommandErrorDto | null>(null);

  const refresh = useCallback(async () => {
    try {
      const next = await getSfxPostproduction();
      setProjection(next);
      setSelectedIds((current) => current.filter((id) => next.masteringVariants.some((item) => item.variantId === id)));
      setError(null);
    } catch (reason) {
      setError(normalizeCommandError(reason));
    }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);

  const toggleVariant = (variant: SfxMasteringVariantV1, checked: boolean) => {
    setComparison(null);
    setWinner("");
    setSelectedIds((current) => checked
      ? uniqueVariantIds([...current, variant.variantId])
      : current.filter((id) => id !== variant.variantId));
  };

  const buildComparison = async () => {
    if (selectedIds.length < 2) return;
    setBusy(true);
    try {
      const next = await buildSfxMasteringComparisonSet(selectedIds);
      setComparison(next);
      setWinner(""); // Human choice is deliberately never inferred or defaulted.
      setError(null);
    } catch (reason) {
      setComparison(null);
      setWinner("");
      setError(normalizeCommandError(reason));
    } finally { setBusy(false); }
  };

  const submit = async () => {
    if (!canSubmitHumanPromotion({ comparison, selectedVariantId: winner, reviewerId, notes })) return;
    setBusy(true);
    try {
      await submitSfxHumanPromotion({
        schemaVersion: "1.0.0",
        promotionId: `sfx-promotion-${crypto.randomUUID()}`,
        revision: 1,
        reviewerKind: "human",
        reviewerId: reviewerId.trim(),
        comparisonVariantIds: comparison!.variantIds,
        comparisonSetSha256: comparison!.comparisonSetSha256,
        selectedVariantId: winner,
        notes: notes.trim(),
        supersedesPromotionSha256: null,
      });
      setComparison(null);
      setSelectedIds([]);
      setWinner("");
      setNotes("");
      await refresh();
    } catch (reason) {
      setError(normalizeCommandError(reason));
    } finally { setBusy(false); }
  };

  const variants = projection?.masteringVariants.filter((variant) => variant.awaitingHumanPromotion && !variant.qualificationGranted) ?? [];
  const selectedLineages = new Set(variants.filter((item) => selectedIds.includes(item.variantId)).map((item) => item.lineageSha256));
  const selectionCoherent = selectedIds.length >= 2 && selectedLineages.size === 1;
  const ready = canSubmitHumanPromotion({ comparison, selectedVariantId: winner, reviewerId, notes });

  return <section className="panel sfx-postproduction-panel" aria-labelledby="sfx-postproduction-heading">
    <header className="sfx-postproduction-heading">
      <div><span className="eyebrow">LAYERED POST-PRODUCTION · HUMAN ONLY</span><h2 id="sfx-postproduction-heading">母带变体比较与人工晋级</h2><p>这里只记录源开发选择，不授予 qualification、发布批准或自动最优结论。</p></div>
      <button className="secondary-button compact-button" type="button" onClick={() => void refresh()}>刷新</button>
    </header>
    {error && <div className="error-banner" role="alert"><strong>{error.code}</strong><span>{error.message}</span></div>}
    <div className="sfx-postproduction-summary">
      <span>合成修订 {projection?.compositions.length ?? 0}</span>
      <span>母带变体 {variants.length}</span>
      <span>人工选择 {projection?.promotions.length ?? 0}</span>
      <span>Qualification：未授予</span>
    </div>
    <div className="sfx-postproduction-variants">
      {variants.length === 0 && <p>暂无可比较的已校验母带变体。先通过后端工作流创建显式 profile 变体。</p>}
      {variants.map((variant) => <article key={variant.variantId} data-selected={selectedIds.includes(variant.variantId)}>
        <label className="sfx-postproduction-select"><input type="checkbox" checked={selectedIds.includes(variant.variantId)} onChange={(event) => toggleVariant(variant, event.target.checked)} /><strong>{variant.profile}</strong></label>
        <small>{variant.variantId}</small><small>lineage {variant.lineageSha256.slice(0, 12)}… · {variant.artifactClosure.actionCount} actions</small>
        {comparison?.variantIds.includes(variant.variantId) && <VariantAudio variant={variant} onError={(reason) => setError(normalizeCommandError(reason))} />}
        {comparison?.variantIds.includes(variant.variantId) && <label className="sfx-postproduction-winner"><input type="radio" name="sfx-human-winner" checked={winner === variant.variantId} onChange={() => setWinner(variant.variantId)} />人工选择此版本</label>}
      </article>)}
    </div>
    <div className="sfx-postproduction-actions">
      <button className="secondary-button" type="button" disabled={busy || !selectionCoherent} onClick={() => void buildComparison()}>建立同 lineage 对比集</button>
      {!selectionCoherent && selectedIds.length > 0 && <small>请选择至少两个、且属于同一 lineage 的变体。</small>}
      {comparison && <><label>人工审核员 ID<input value={reviewerId} onChange={(event) => setReviewerId(event.target.value)} /></label><label>选择备注<textarea rows={3} value={notes} aria-invalid={!hasSafePromotionNotes(notes)} onChange={(event) => setNotes(event.target.value)} /></label><button className="primary-button" type="button" disabled={busy || !ready} onClick={() => void submit()}>确认人工源开发选择</button></>}
      {comparison && !ready && <small>必须由人工填写审核员、显式选择一个版本，并保证备注不含控制字符且不超过 1000 个 Unicode 字符。</small>}
    </div>
  </section>;
}

function VariantAudio({ variant, onError }: { readonly variant: SfxMasteringVariantV1; readonly onError: (error: unknown) => void }) {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [url, setUrl] = useState<string | null>(null);
  const [player, setPlayer] = useState(createBlindPlayerState);
  const [busy, setBusy] = useState(false);
  useEffect(() => () => { if (url) URL.revokeObjectURL(url); }, [url]);
  const load = async () => {
    setBusy(true);
    try {
      if (url) URL.revokeObjectURL(url);
      const payload = await getSfxMasteringVariantAudio(variant.variantId);
      const next = bindBlindPlayer(payload, {
        token: `sfx-mastering-variant:${variant.variantId}`,
        sha256: variant.artifactClosure.mastered.sha256,
        loopExpected: true,
      });
      setUrl(URL.createObjectURL(new Blob([Uint8Array.from(payload.bytes)], { type: payload.mimeType })));
      setPlayer(next);
    } catch (reason) { setUrl(null); setPlayer(createBlindPlayerState()); onError(reason); } finally { setBusy(false); }
  };
  const seek = (seconds: number) => {
    const next = reduceBlindPlayer(player, { type: "seek", seconds });
    if (audioRef.current) audioRef.current.currentTime = next.currentTime;
    setPlayer(next);
  };
  return <div className="sfx-postproduction-audio">{url && player.playback ? <><div className="sfx-review-waveform" aria-hidden="true">{player.playback.peaks.map((peak, index) => <span key={index} style={{ height: `${Math.max(4, peak * 100)}%` }} />)}</div><input aria-label={`${variant.profile} waveform seek`} type="range" min={0} max={player.playback.durationSeconds} step={0.001} value={player.currentTime} onChange={(event) => seek(Number(event.target.value))} /><audio controls ref={audioRef} src={url} loop={player.loopEnabled} onTimeUpdate={(event) => setPlayer((state) => reduceBlindPlayer(state, { type: "time_update", seconds: event.currentTarget.currentTime }))} /><label><input type="checkbox" checked={player.loopEnabled} onChange={(event) => setPlayer((state) => reduceBlindPlayer(state, { type: "set_loop", enabled: event.target.checked }))} />独立循环试听</label></> : <button className="secondary-button" type="button" disabled={busy} onClick={() => void load()}>{busy ? "校验中…" : "加载校验音频"}</button>}</div>;
}
