import { useEffect, useMemo, useState, type FormEvent } from "react";
import { normalizeCommandError } from "../ipc/generation";
import { buildSfxProductionRequest, type SfxLayerRole, type SfxProductionBatchReceiptV1, type SfxProductionFormState, type SfxProductionRouteOverviewV1, type SfxStageAPreparationV1 } from "./contracts";
import { getSfxProductionRouteOverview, getSfxStageAPreparation, getSystemInteractionCandidateDevelopmentOverview, renderSystemInteractionTemplateAudio, resolveSystemInteractionTemplate, saveSystemInteractionTemplateAsset, submitSfxProduction } from "./ipc";
import { buildCustomSystemInteractionTemplate, buildStandardSystemInteractionTemplate, SYSTEM_INTERACTION_EVENTS, systemInteractionStylesForEvent, type SystemInteractionCandidateDevelopmentOverviewV1, type SystemInteractionEventId, type SystemInteractionLocale, type SystemInteractionStyleId, type SystemInteractionTemplateAssetReceiptV1, type SystemInteractionTemplateMode, type SystemInteractionTemplateRequestV1, type SystemInteractionTemplateResolutionV1 } from "./system-interaction-templates";
import "./sfx-production.css";

const LAYER_ROLES: readonly SfxLayerRole[] = ["transient", "body", "detail", "tail", "bed", "motion", "mechanism", "debris"];

const INITIAL: SfxProductionFormState = {
  requestId: "sfx-production-new-001", workflowId: "", intentId: "sfx-intent-new-001", eventKey: "game.event.new",
  locale: "zh-CN", category: "ui", useCase: "one_shot", candidateCount: "3",
  source: "紧凑的游戏界面确认声", action: "一次清晰、轻柔的上行动作", object: "游戏系统界面",
  materials: "柔和电子音, 温暖哑铃音", energyCharacter: "冷静而确定", onset: "圆润清晰的起音",
  body: "两个可辨认的短音", tail: "短而受控的衰减", targetMs: "900", perspective: "近距离居中",
  space: "干声与极短房间尾音", desiredTimbre: "温暖, 清晰, 不刺耳", recognitionCues: "低音先出现, 高音后出现, 单次确认动作",
  forbiddenArtifacts: "人声, 音乐底, 尖锐啸叫, 重复循环", speech: "forbidden", music: "forbidden",
  layerRoles: ["transient", "body", "tail"], masteringProfile: "ui_tonal_soft",
};

export function SfxProductionPanel() {
  const [form, setForm] = useState(INITIAL);
  const [overview, setOverview] = useState<SfxProductionRouteOverviewV1 | null>(null);
  const [stageAPreparation, setStageAPreparation] = useState<SfxStageAPreparationV1 | null>(null);
  const [receipt, setReceipt] = useState<SfxProductionBatchReceiptV1 | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [templateMode, setTemplateMode] = useState<SystemInteractionTemplateMode>("standard");
  const [templateEventId, setTemplateEventId] = useState<SystemInteractionEventId>("confirm");
  const [templateStyleId, setTemplateStyleId] = useState<SystemInteractionStyleId>("neutral_clear--balanced");
  const [templateDescription, setTemplateDescription] = useState("生成一个科技晶亮、清晰克制的系统确认成功音");
  const [templateLocale, setTemplateLocale] = useState<SystemInteractionLocale>("zh-cn");
  const [templateResolution, setTemplateResolution] = useState<SystemInteractionTemplateResolutionV1 | null>(null);
  const [templateRequest, setTemplateRequest] = useState<SystemInteractionTemplateRequestV1 | null>(null);
  const [templateAssetReceipt, setTemplateAssetReceipt] = useState<SystemInteractionTemplateAssetReceiptV1 | null>(null);
  const [templateAudioUrl, setTemplateAudioUrl] = useState<string | null>(null);
  const [templateBusy, setTemplateBusy] = useState(false);
  const [candidateDevelopment, setCandidateDevelopment] = useState<SystemInteractionCandidateDevelopmentOverviewV1 | null>(null);

  const refresh = () => Promise.all([getSfxProductionRouteOverview(), getSfxStageAPreparation(), getSystemInteractionCandidateDevelopmentOverview()]).then(([nextOverview, nextPreparation, nextCandidateDevelopment]) => {
    setOverview(nextOverview); setStageAPreparation(nextPreparation); setCandidateDevelopment(nextCandidateDevelopment);
  }).catch((reason: unknown) => {
    const normalized = normalizeCommandError(reason); setError(`${normalized.code}: ${normalized.message}`);
  });
  useEffect(() => { void refresh(); }, []);
  useEffect(() => () => { if (templateAudioUrl) URL.revokeObjectURL(templateAudioUrl); }, [templateAudioUrl]);
  const selectedRoute = useMemo(() => overview?.categories.find((route) => route.category === form.category) ?? null, [overview, form.category]);
  const admitted = overview?.availability === "available" && selectedRoute?.status === "source_development_qualified";
  const availableTemplateStyles = useMemo(() => systemInteractionStylesForEvent(templateEventId), [templateEventId]);

  const submit = async (event: FormEvent) => {
    event.preventDefault(); setBusy(true); setError(null); setReceipt(null);
    try { setReceipt(await submitSfxProduction(buildSfxProductionRequest(form))); }
    catch (reason) { const normalized = normalizeCommandError(reason); setError(`${normalized.code}: ${normalized.message}`); }
    finally { setBusy(false); }
  };
  const update = <K extends keyof SfxProductionFormState>(key: K, value: SfxProductionFormState[K]) => setForm((current) => ({ ...current, [key]: value }));
  const toggleRole = (role: SfxLayerRole) => update("layerRoles", form.layerRoles.includes(role) ? form.layerRoles.filter((item) => item !== role) : [...form.layerRoles, role]);
  const generateSystemTemplate = async () => {
    setTemplateBusy(true); setError(null); setTemplateResolution(null);
    try {
      const request = templateMode === "standard"
        ? buildStandardSystemInteractionTemplate(form.requestId, templateEventId, templateStyleId)
        : buildCustomSystemInteractionTemplate(form.requestId, templateDescription, templateLocale);
      const [resolution, bytes] = await Promise.all([
        resolveSystemInteractionTemplate(request),
        renderSystemInteractionTemplateAudio(request),
      ]);
      if (templateAudioUrl) URL.revokeObjectURL(templateAudioUrl);
      setTemplateRequest(request);
      setTemplateAssetReceipt(null);
      setTemplateResolution(resolution);
      setTemplateAudioUrl(URL.createObjectURL(new Blob([bytes], { type: "audio/wav" })));
    } catch (reason) {
      const normalized = normalizeCommandError(reason); setError(`${normalized.code}: ${normalized.message}`);
    } finally { setTemplateBusy(false); }
  };
  const saveSystemTemplate = async () => {
    if (!templateRequest) return;
    setTemplateBusy(true); setError(null);
    try { setTemplateAssetReceipt(await saveSystemInteractionTemplateAsset(templateRequest)); }
    catch (reason) { const normalized = normalizeCommandError(reason); setError(`${normalized.code}: ${normalized.message}`); }
    finally { setTemplateBusy(false); }
  };

  return <section className="panel sfx-production-panel" aria-labelledby="sfx-production-heading">
    <div className="sfx-production-heading"><div><span className="eyebrow">MODEL-INDEPENDENT SFX · CANDIDATE ONLY</span><h2 id="sfx-production-heading">音效声音设计请求</h2><p>填写声音事实和候选预算。运行参数由 provider adapter 管理，任何结果仍须技术检查与人工审核。</p></div><button className="secondary-button compact-button" type="button" onClick={() => void refresh()}>刷新类别状态</button></div>
    <section className="system-template-panel" aria-labelledby="system-template-heading">
      <div className="system-template-heading"><div><span className="eyebrow">OFFLINE DETERMINISTIC · PCM24 WAV</span><h3 id="system-template-heading">系统互动音效模板</h3><p>标准模板直接选择内容和已批准风格；自定义模板先解析描述，再进入同一个确定性渲染器。</p></div><div className="system-template-tabs" role="tablist"><button type="button" data-active={templateMode === "standard"} onClick={() => setTemplateMode("standard")}>标准模板</button><button type="button" data-active={templateMode === "custom"} onClick={() => setTemplateMode("custom")}>自定义模板</button></div></div>
      {templateMode === "standard" ? <div className="system-template-fields">
        <label>内容<select value={templateEventId} onChange={(event) => { const nextEventId = event.target.value as SystemInteractionEventId; setTemplateEventId(nextEventId); if (systemInteractionStylesForEvent(nextEventId).length === 1) setTemplateStyleId("neutral_clear--balanced"); }}>{SYSTEM_INTERACTION_EVENTS.map((item) => <option key={item.id} value={item.id}>{item.label} · {item.description}</option>)}</select></label>
        <label>风格<select value={templateStyleId} onChange={(event) => setTemplateStyleId(event.target.value as SystemInteractionStyleId)}>{availableTemplateStyles.map((item) => <option key={item.id} value={item.id}>{item.label}</option>)}</select></label>
      </div> : <div className="system-template-fields">
        <label>描述语言<select value={templateLocale} onChange={(event) => setTemplateLocale(event.target.value as SystemInteractionLocale)}><option value="zh-cn">中文</option><option value="en-us">English</option></select></label>
        <label data-wide="true">向 AI 描述内容与风格<textarea rows={4} value={templateDescription} onChange={(event) => setTemplateDescription(event.target.value)} placeholder="例如：生成一个机械触感、克制但明确的系统警告音" /></label>
        <small data-wide="true">当前版本使用本地 bounded semantic resolver；AI provider 接入后只允许输出结构化 event/style，不允许直接控制 DSP 参数。</small>
      </div>}
      <div className="system-template-actions"><button className="primary-button" type="button" disabled={templateBusy} onClick={() => void generateSystemTemplate()}>{templateBusy ? "生成中…" : "直接生成 WAV"}</button><span>离线 · 无 Python/CUDA · 不调用音效模型</span></div>
      {candidateDevelopment && <div className="system-template-result" data-testid="system-interaction-candidate-development"><strong>新系统音效候选门禁已启用</strong><span>{candidateDevelopment.supportedRenderFunctions.join(" · ")} · machine preflight required · human review required · automatic production qualification disabled</span><small>renderer source {candidateDevelopment.rendererSourceSha256.slice(0, 16)}…；未通过候选不会进入试听，人工通过后仍须登记生产单元。</small></div>}
      {templateAudioUrl && templateResolution && <div className="system-template-result"><strong>{templateResolution.eventId} · {templateResolution.styleId}</strong><span>{templateResolution.resolutionEngine} · 单事件已认证 · {templateResolution.suiteStyleStandardGranted ? "套装风格已认证" : "套装风格待统一"} · DSP controls hidden</span><audio controls preload="metadata" src={templateAudioUrl} /><button className="secondary-button" type="button" disabled={templateBusy} onClick={() => void saveSystemTemplate()}>{templateBusy ? "保存中…" : "保存到项目资产"}</button>{templateAssetReceipt && <small>已保存 · asset {templateAssetReceipt.assetId} · project revision {templateAssetReceipt.projectRevision} · {templateAssetReceipt.productionBindingKind === "event_score_v1" ? "event-score 绑定" : "历史精确人工 WAV 绑定"} · {templateAssetReceipt.idempotentReplay ? "幂等复用" : "新资产"}</small>}</div>}
    </section>
    {overview && <div className="sfx-route-overview"><div><strong>SFX 生产路由</strong><span>{overview.availability}{overview.blockerCode ? ` · ${overview.blockerCode}` : ""}</span></div><div className="sfx-route-grid">{overview.categories.map((route) => <button type="button" key={route.category} data-active={form.category === route.category} onClick={() => update("category", route.category)}><strong>{route.category}</strong><span>{route.status}</span><small>qualification：未授予</small></button>)}</div></div>}
    {stageAPreparation && <div className="sfx-route-overview" data-testid="sfx-stage-a-preparation"><div><strong>Stage A 离线准备</strong><span>{stageAPreparation.expectedTrialCount} trials · {stageAPreparation.categories.length} categories · 未授权真实运行</span></div><small>{stageAPreparation.blockerCodes.join(" · ")} · qualification 未授予</small></div>}
    {error && <div className="error-banner" role="alert">{error}</div>}
    <form className="sfx-design-form" onSubmit={(event) => void submit(event)}>
      <label>Request ID<input value={form.requestId} onChange={(event) => update("requestId", event.target.value)} /></label><label>Intent ID<input value={form.intentId} onChange={(event) => update("intentId", event.target.value)} /></label><label>Event key<input value={form.eventKey} onChange={(event) => update("eventKey", event.target.value)} /></label><label>Workflow ID（可空）<input value={form.workflowId} onChange={(event) => update("workflowId", event.target.value)} /></label>
      <label>类别<select value={form.category} onChange={(event) => update("category", event.target.value as typeof form.category)}>{overview?.categories.map((route) => <option key={route.category} value={route.category}>{route.category} · {route.status}</option>)}</select></label>
      <label>设计语言<select value={form.locale} onChange={(event) => update("locale", event.target.value as typeof form.locale)}><option value="zh-CN">zh-CN</option><option value="en-US">en-US</option></select></label>
      <label>使用方式<select value={form.useCase} onChange={(event) => update("useCase", event.target.value as typeof form.useCase)}><option value="one_shot">one shot</option><option value="sequence">sequence</option><option value="loop">loop</option><option value="isolated_layer">isolated layer</option></select></label>
      <label>候选预算（2–8）<input type="number" min="2" max="8" value={form.candidateCount} onChange={(event) => update("candidateCount", event.target.value)} /></label><label>目标时长（毫秒）<input type="number" min="50" max="120000" value={form.targetMs} onChange={(event) => update("targetMs", event.target.value)} /></label>
      {([ ["source", "声音来源"], ["action", "动作"], ["object", "对象"], ["materials", "材料（逗号分隔）"], ["energyCharacter", "能量特征（可空）"], ["onset", "起音"], ["body", "主体"], ["tail", "尾音"], ["perspective", "听音视角"], ["space", "空间"], ["desiredTimbre", "目标音色（逗号分隔）"], ["recognitionCues", "识别线索（逗号分隔）"], ["forbiddenArtifacts", "禁止伪影（逗号分隔）"] ] as const).map(([key, label]) => <label key={key} data-wide="true">{label}<textarea rows={2} value={form[key]} onChange={(event) => update(key, event.target.value)} /></label>)}
      <label>人声策略<select value={form.speech} onChange={(event) => update("speech", event.target.value as typeof form.speech)}><option value="forbidden">forbidden</option><option value="nonverbal_only">nonverbal only</option><option value="allowed">allowed</option></select></label><label>音乐策略<select value={form.music} onChange={(event) => update("music", event.target.value as typeof form.music)}><option value="forbidden">forbidden</option><option value="allowed">allowed</option></select></label>
      <label>母带意图<select value={form.masteringProfile} onChange={(event) => update("masteringProfile", event.target.value as typeof form.masteringProfile)}>{["general_transparent","ui_tonal_soft","magic_energy","projectile_whoosh","impact_heavy","material_bright","ambience_natural","foley_natural","low_frequency_cinematic"].map((item) => <option key={item}>{item}</option>)}</select></label>
      <fieldset data-wide="true"><legend>显式分层角色</legend><div className="sfx-role-grid">{LAYER_ROLES.map((role) => <label key={role}><input type="checkbox" checked={form.layerRoles.includes(role)} onChange={() => toggleRole(role)} />{role}</label>)}</div></fieldset>
      <div className="sfx-production-submit" data-wide="true"><button className="primary-button" type="submit" disabled={busy || !admitted}>{busy ? "提交中…" : "提交候选批次"}</button><span>{admitted ? "当前类别允许 source-development 候选" : "当前 provider/category 尚未通过生产路由门禁"}</span></div>
    </form>
    {receipt && <div className="sfx-production-receipt"><strong>候选批次已持久化</strong><span>request fingerprint：{receipt.requestFingerprintSha256}</span><span>{receipt.candidateCount} candidates · replay={String(receipt.idempotentReplay)} · human review required · qualification 未授予</span><ol>{receipt.candidates.map((item) => <li key={item.candidateIndex}>#{item.candidateIndex} · {item.jobId}</li>)}</ol></div>}
  </section>;
}
