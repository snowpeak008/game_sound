import { convertFileSrc } from "@tauri-apps/api/core";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";

import {
  applyAudioPreviewProgress,
} from "./audio/preview-progress";
import {
  createAudioPreviewSessionState,
  pauseAudioPreview,
  playAudioPreview,
  seekAudioPreviewFrames,
  stopAudioPreview,
  toggleAudioPreviewLoop,
  type AudioPreviewSessionState,
} from "./audio/preview-session";
import { formatFrameTimecode } from "./audio/transport";
import { getAppInfo, type AppInfoDto } from "./ipc/app-info";
import {
  cancelJob,
  getJob,
  getProjectOverview,
  getWaveformPeaks,
  normalizeCommandError,
  submitExpertMusicV2,
  submitMusicV2,
  type CommandErrorDto,
  type ExpertMusicSubmissionV2Dto,
  type GenerationKind,
  type JobResultDto,
  type JobStateDto,
  type MusicJobStateDto,
  type MusicGenerationRequestV2Dto,
} from "./ipc/generation";
import {
  acceptsModelRuntimeOverviewResponse,
  beginModelRuntimeOverviewRequest,
  commandErrorMessage,
  getModelRuntimeCapabilityGate,
  getModelRuntimeOverview,
  modelRuntimeOverviewSnapshot,
  requireModelRuntimeCapability,
  type ModelRuntimeOverviewState,
} from "./ipc/model-runtime";
import {
  acceptsMusicRouteOverviewResponse,
  beginMusicRouteOverviewRequest,
  getMusicRouteOverview,
  musicRouteOverviewSnapshot,
  type MusicRouteOverviewState,
} from "./ipc/route-overview";
import { ExpertMusicPanel } from "./components/ExpertMusicPanel";
import { AdvancedMusicPanelV2 } from "./components/AdvancedMusicPanelV2";
import {
  ModelRuntimeCapabilityGate,
  modelRuntimeGateDescriptionId,
} from "./components/ModelRuntimeCapabilityGate";
import { ModelRuntimeOverviewPanel } from "./components/ModelRuntimeOverviewPanel";
import { MusicRouteOverviewPanel } from "./components/MusicRouteOverviewPanel";
import { MusicCandidateList } from "./components/MusicCandidateList";
import { ProviderSettings } from "./components/ProviderSettings";
import { SimpleMusicPanel } from "./components/SimpleMusicPanel";
import { SfxReviewPanel } from "./sfx-review/SfxReviewPanel";
import { SfxPostproductionPanel } from "./sfx-postproduction/SfxPostproductionPanel";
import { SfxProductionPanel } from "./sfx-production/SfxProductionPanel";
import { planWaveformViewport } from "./timeline/viewport";

const POLL_INTERVAL_MS = 400;
const WAVEFORM_BUCKETS = 1_024;

type PageId = "music" | "sfx" | "settings";
type MusicMode = "simple" | "expert" | "advanced";
type AppInfoState =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly value: AppInfoDto }
  | { readonly status: "error"; readonly error: CommandErrorDto };

interface GenerationController {
  readonly job: MusicJobStateDto | null;
  readonly requestError: CommandErrorDto | null;
  readonly submitting: boolean;
  readonly isActive: boolean;
  readonly startMusic: (request: MusicGenerationRequestV2Dto) => Promise<void>;
  readonly startExpertMusic: (submission: ExpertMusicSubmissionV2Dto) => Promise<void>;
  readonly cancel: () => Promise<void>;
}

export function App() {
  const [page, setPage] = useState<PageId>("sfx");
  const [providersRevision, setProvidersRevision] = useState(0);
  const [appInfo, setAppInfo] = useState<AppInfoState>({ status: "loading" });
  const modelRuntime = useModelRuntimeOverviewController();
  const musicRouteOverview = useMusicRouteOverviewController();

  useEffect(() => {
    let active = true;
    void getAppInfo()
      .then((value) => {
        if (active) setAppInfo({ status: "ready", value });
      })
      .catch((error: unknown) => {
        if (active) setAppInfo({ status: "error", error: normalizeCommandError(error) });
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <main className="app-shell">
      <header className="app-header">
        <div className="brand-block">
          <span className="brand-mark" aria-hidden="true">T</span>
          <div>
            <h1>Timbre</h1>
            <p>本地音频生成工作台</p>
          </div>
        </div>
        <nav className="page-tabs" aria-label="功能页">
          <button className="page-tab" data-active={page === "music"} onClick={() => setPage("music")}>
            <span>音乐</span><small>Music · AceStep</small>
          </button>
          <button className="page-tab" data-active={page === "sfx"} onClick={() => setPage("sfx")}>
            <span>音效</span><small>SFX · Sound Design</small>
          </button>
          <button className="page-tab" data-active={page === "settings"} onClick={() => setPage("settings")}>
            <span>设置</span><small>本地模型 + Prompt 服务</small>
          </button>
        </nav>
        <AppStatus state={appInfo} />
      </header>

      <section hidden={page !== "music"} aria-label="音乐生成">
        <MusicPage
          providersRevision={providersRevision}
          onManageProviders={() => setPage("settings")}
          modelRuntimeState={modelRuntime.state}
          onRefreshModelRuntime={modelRuntime.refresh}
          musicRouteOverviewState={musicRouteOverview.state}
          onRefreshMusicRouteOverview={musicRouteOverview.refresh}
        />
      </section>
      <section hidden={page !== "sfx"} aria-label="音效生成">
        <SfxPage />
      </section>
      <section hidden={page !== "settings"} aria-label="本地模型与 Prompt 服务设置">
        <SettingsPage
          modelRuntimeState={modelRuntime.state}
          onRefreshModelRuntime={modelRuntime.refresh}
          musicRouteOverviewState={musicRouteOverview.state}
          onRefreshMusicRouteOverview={musicRouteOverview.refresh}
          onProvidersChanged={() => setProvidersRevision((current) => current + 1)}
        />
      </section>
    </main>
  );
}

function SettingsPage({
  modelRuntimeState,
  onRefreshModelRuntime,
  musicRouteOverviewState,
  onRefreshMusicRouteOverview,
  onProvidersChanged,
}: {
  readonly modelRuntimeState: ModelRuntimeOverviewState;
  readonly onRefreshModelRuntime: () => void;
  readonly musicRouteOverviewState: MusicRouteOverviewState;
  readonly onRefreshMusicRouteOverview: () => void;
  readonly onProvidersChanged: () => void;
}) {
  return (
    <div className="settings-page">
      <ModelRuntimeOverviewPanel state={modelRuntimeState} onRefresh={onRefreshModelRuntime} />
      <MusicRouteOverviewPanel state={musicRouteOverviewState} onRefresh={onRefreshMusicRouteOverview} />
      <ProviderSettings onProvidersChanged={onProvidersChanged} />
    </div>
  );
}

function AppStatus({ state }: { readonly state: AppInfoState }) {
  if (state.status === "loading") return <span className="app-status">连接本地后端…</span>;
  if (state.status === "error") {
    return <span className="app-status error">{state.error.code}: {state.error.message}</span>;
  }
  return (
    <span className="app-status ready">
      {state.value.name} {state.value.version} · {state.value.sampleRateHz / 1_000} kHz
    </span>
  );
}

function MusicPage({
  providersRevision,
  onManageProviders,
  modelRuntimeState,
  onRefreshModelRuntime,
  musicRouteOverviewState,
  onRefreshMusicRouteOverview,
}: {
  readonly providersRevision: number;
  readonly onManageProviders: () => void;
  readonly modelRuntimeState: ModelRuntimeOverviewState;
  readonly onRefreshModelRuntime: () => void;
  readonly musicRouteOverviewState: MusicRouteOverviewState;
  readonly onRefreshMusicRouteOverview: () => void;
}) {
  const [mode, setMode] = useState<MusicMode>("simple");
  const [projectId, setProjectId] = useState<string | null>(null);
  const [projectError, setProjectError] = useState<CommandErrorDto | null>(null);
  const [candidateRefresh, setCandidateRefresh] = useState(0);
  const controller = useGenerationController("music");
  const musicGate = getModelRuntimeCapabilityGate(modelRuntimeState, "music");
  const musicGateDescriptionId = modelRuntimeGateDescriptionId("music");
  const publicMusicRouteError = currentPublicMusicRouteBlockedError(musicRouteOverviewState);
  // Amendment-03 freezes every current public music request as blocked. This UI early gate is
  // intentionally more conservative than the backend and does not reinterpret an internal
  // generic substrate as a public selectable route.
  const canSubmitCurrentPublicMusic = false;

  useEffect(() => {
    let active = true;
    void getProjectOverview()
      .then((overview) => {
        if (!active) return;
        setProjectId(overview.projectId);
        setProjectError(null);
      })
      .catch((error: unknown) => {
        if (!active) return;
        setProjectId(null);
        setProjectError(normalizeCommandError(error));
      });
    return () => {
      active = false;
    };
  }, []);

  const submitExpert = async (submission: ExpertMusicSubmissionV2Dto) => {
    if (!canSubmitCurrentPublicMusic) throw publicMusicRouteError;
    requireModelRuntimeCapability(modelRuntimeState, "music");
    await controller.startExpertMusic(submission);
    setCandidateRefresh((current) => current + 1);
  };

  const workspace = (() => {
    switch (mode) {
      case "simple":
        return (
          <GenerationWorkspace
            title="简单生成"
            subtitle="纯点选预设 · 自动填写配器、结构与质量参数"
            engineBadge="离线预设"
            controller={controller}
            formError={null}
            form={(
              <SimpleMusicPanel
                disabled={controller.isActive}
                canGenerate={musicGate.ready && canSubmitCurrentPublicMusic}
                projectId={projectId}
                blockedError={projectError ?? musicGate.error ?? publicMusicRouteError}
                disabledDescriptionId={musicGateDescriptionId}
                onRefreshModelRuntime={onRefreshModelRuntime}
              />
            )}
          />
        );
      case "expert":
        return (
          <GenerationWorkspace
            title="专家生成"
            subtitle="联网只写 Prompt · AceStep 本地生成"
            engineBadge="Prompt → 本地 AceStep"
            controller={controller}
            formError={null}
            form={
                <ExpertMusicPanel
                  disabled={controller.isActive}
                  canGenerate={musicGate.ready && canSubmitCurrentPublicMusic}
                  projectId={projectId}
                  blockedError={projectError ?? musicGate.error ?? publicMusicRouteError}
                  disabledDescriptionId={musicGateDescriptionId}
                  onRefreshModelRuntime={onRefreshModelRuntime}
                  providersRevision={providersRevision}
                  onGenerate={submitExpert}
                  onManageProviders={onManageProviders}
              />
            }
          />
        );
      case "advanced":
        return (
          <GenerationWorkspace
            title="高级生成"
            subtitle="AceStep 完整参数 · 适合精细控制与调试"
            controller={controller}
             formError={null}
             form={<AdvancedMusicPanelV2 disabled={controller.isActive} canGenerate={musicGate.ready && canSubmitCurrentPublicMusic} projectId={projectId} blockedError={projectError ?? musicGate.error ?? publicMusicRouteError} />}
          />
        );
    }
  })();

  return (
    <div className="music-page">
      <nav className="music-mode-tabs" aria-label="音乐生成模式">
        <button type="button" data-active={mode === "simple"} onClick={() => setMode("simple")}>简单</button>
        <button type="button" data-active={mode === "expert"} onClick={() => setMode("expert")}>专家</button>
        <button type="button" data-active={mode === "advanced"} onClick={() => setMode("advanced")}>高级</button>
      </nav>
      <ModelRuntimeCapabilityGate gate={musicGate} onRefresh={onRefreshModelRuntime} />
      <MusicRouteOverviewPanel state={musicRouteOverviewState} onRefresh={onRefreshMusicRouteOverview} />
      {workspace}
      <MusicCandidateList refreshToken={candidateRefresh} />
    </div>
  );
}

function SfxPage() {
  return (
    <div className="sfx-page">
      <SfxProductionPanel />
      <SfxReviewPanel />
      <SfxPostproductionPanel />
    </div>
  );
}

function GenerationWorkspace({
  title,
  subtitle,
  controller,
  form,
  formId,
  formError,
  engineBadge = "引擎固定",
  generationEnabled = false,
  generationError = null,
  generationDisabledDescriptionId,
  onRefreshModelRuntime,
}: {
  readonly title: string;
  readonly subtitle: string;
  readonly controller: GenerationController;
  readonly form: React.ReactNode;
  readonly formId?: string;
  readonly formError: string | null;
  readonly engineBadge?: string;
  readonly generationEnabled?: boolean;
  readonly generationError?: CommandErrorDto | null;
  readonly generationDisabledDescriptionId?: string;
  readonly onRefreshModelRuntime?: () => void;
}) {
  const error = controller.requestError ?? controller.job?.error ?? null;
  const displayedError = error ?? generationError;
  const disabledReason = generationError ? commandErrorMessage(generationError) : "模型状态尚未就绪，暂时不能生成。";
  return (
    <div className="workspace-grid">
      <aside className="panel parameter-panel">
        <div className="panel-heading">
          <div><span className="eyebrow">PARAMETERS</span><h2>{title}</h2></div>
          <span className="provider-lock">{engineBadge}</span>
        </div>
        <p className="panel-subtitle">{subtitle}</p>
        {form}
        {(formError || displayedError) && (
          <div className="error-banner" role="alert">
            <strong>{displayedError?.code ?? "FORM_INVALID"}</strong>
            <span>{displayedError ? commandErrorMessage(displayedError) : formError}</span>
            {displayedError && hasCommandErrorGuidance(displayedError) && displayedError.guidance !== displayedError.message && <small>后端消息：{displayedError.message}</small>}
            {displayedError?.code.startsWith("MODELPACK_") && onRefreshModelRuntime && (
              <button className="secondary-button compact-button" type="button" onClick={onRefreshModelRuntime}>刷新模型状态</button>
            )}
          </div>
        )}
        <div className="generate-actions" data-cancel-only={!formId}>
          {formId && (
            <button
              className="primary-button"
              type="submit"
              form={formId}
              disabled={controller.isActive || controller.submitting || !generationEnabled}
              aria-describedby={!generationEnabled ? generationDisabledDescriptionId : undefined}
              title={!generationEnabled ? disabledReason : undefined}
            >
              {controller.submitting ? "正在提交…" : "生成"}
            </button>
          )}
          <button className="secondary-button danger" type="button" disabled={!controller.isActive} onClick={() => void controller.cancel()}>
            取消
          </button>
        </div>
      </aside>

      <section className="panel result-panel">
        <JobProgress job={controller.job} submitting={controller.submitting} />
        {controller.job?.kind === "music" && controller.job.status === "succeeded" && controller.job.result ? (
          <AudioResult jobId={controller.job.jobId} kind={controller.job.kind} result={controller.job.result} />
        ) : (
          <EmptyResult status={controller.job?.status ?? null} />
        )}
      </section>
    </div>
  );
}

function JobProgress({ job, submitting }: { readonly job: JobStateDto | null; readonly submitting: boolean }) {
  const progress = job ? Math.round(Math.max(0, Math.min(1, job.progress)) * 100) : 0;
  const stage = submitting ? "submitting" : job?.stage ?? "idle";
  return (
    <div className="job-strip" data-status={job?.status ?? "idle"}>
      <div className="job-strip-copy">
        <span className="status-dot" aria-hidden="true" />
        <div><strong>{statusLabel(job?.status ?? (submitting ? "queued" : null), job?.kind ?? null)}</strong><small>{stage}</small></div>
        <code>{job?.jobId ?? "尚未创建任务"}</code>
        <span className="progress-value">{progress}%</span>
      </div>
      <progress max={1} value={job?.progress ?? 0} aria-label="生成进度" />
    </div>
  );
}

function EmptyResult({ status }: { readonly status: JobStateDto["status"] | null }) {
  return (
    <div className="empty-result">
      <div className="empty-wave" aria-hidden="true">⌁⌁⌁</div>
      <h3>{status === "cancelled" ? "任务已取消" : status === "failed" ? "生成失败" : "等待生成结果"}</h3>
      <p>{status === "cancelled" || status === "failed" ? "调整参数后可以重新生成。" : "完成后将在这里加载真实 WAV、波形与走带。"}</p>
    </div>
  );
}

function AudioResult({ jobId, kind, result }: { readonly jobId: string; readonly kind: GenerationKind; readonly result: JobResultDto }) {
  const audioRef = useRef<HTMLAudioElement>(null);
  const [session, setSession] = useState<AudioPreviewSessionState>(() => createPreviewSession(jobId, result));
  const [peaks, setPeaks] = useState<readonly number[]>([]);
  const [waveformError, setWaveformError] = useState<CommandErrorDto | null>(null);
  const [playbackError, setPlaybackError] = useState<string | null>(null);
  const audioUrl = useMemo(() => convertFileSrc(result.wavPath), [result.wavPath]);

  useEffect(() => {
    setSession(createPreviewSession(jobId, result));
    setPeaks([]);
    setWaveformError(null);
    let active = true;
    void getWaveformPeaks(jobId, WAVEFORM_BUCKETS)
      .then((value) => {
        if (active) setPeaks(value);
      })
      .catch((error: unknown) => {
        if (active) setWaveformError(normalizeCommandError(error));
      });
    return () => {
      active = false;
    };
  }, [jobId, result]);

  const play = async () => {
    const element = audioRef.current;
    if (!element) return;
    setPlaybackError(null);
    try {
      await element.play();
      setSession((current) => playAudioPreview(current));
    } catch (error) {
      setPlaybackError(error instanceof Error ? error.message : String(error));
    }
  };

  const pause = () => {
    audioRef.current?.pause();
    setSession((current) => pauseAudioPreview(current));
  };

  const stop = () => {
    const element = audioRef.current;
    if (element) {
      element.pause();
      element.currentTime = 0;
    }
    setSession((current) => stopAudioPreview(current));
  };

  const toggleLoop = () => {
    setSession((current) => {
      const next = toggleAudioPreviewLoop(current);
      if (audioRef.current) audioRef.current.loop = next.loopEnabled;
      return next;
    });
  };

  const seek = useCallback((frame: number) => {
    const clamped = Math.max(0, Math.min(result.frames, Math.round(frame)));
    const element = audioRef.current;
    if (element) element.currentTime = clamped / result.sampleRateHz;
    setSession((current) => seekAudioPreviewFrames(current, clamped));
  }, [result.frames, result.sampleRateHz]);

  const syncFromMedia = () => {
    const element = audioRef.current;
    if (!element) return;
    const currentFrame = Math.max(0, Math.min(result.frames, Math.round(element.currentTime * result.sampleRateHz)));
    setSession((current) => applyAudioPreviewProgress(current, {
      targetId: jobId,
      currentFrame,
      status: element.paused ? "stopped" : "playing",
      elapsedFrames: currentFrame,
      reachedEnd: element.ended,
    }));
  };

  return (
    <div className="audio-result">
      <audio ref={audioRef} src={audioUrl} preload="metadata" onTimeUpdate={syncFromMedia} onEnded={() => setSession((current) => stopAudioPreview(current))} />
      <div className="result-heading">
        <div><span className="eyebrow">{kind === "music" ? "MUSIC CANDIDATE — NOT FINAL" : "GENERATED WAV"}</span><h2>{result.engine}</h2></div>
        <span className="format-badge">{result.sampleRateHz / 1_000} kHz · {result.sampleWidthBits}-bit · {result.channels} ch</span>
      </div>
      <WaveformCanvas peaks={peaks} frames={result.frames} currentFrame={session.currentFrame} onSeek={seek} />
      {waveformError && <div className="inline-error">{waveformError.code}: {waveformError.message}</div>}
      <div className="transport-bar">
        <button className="transport-button primary" onClick={() => void play()} disabled={session.status === "playing"}>▶</button>
        <button className="transport-button" onClick={pause} disabled={session.status !== "playing"}>Ⅱ</button>
        <button className="transport-button" onClick={stop}>■</button>
        <button className="transport-button loop" data-active={session.loopEnabled} onClick={toggleLoop}>↻ Loop</button>
        <div className="timecode">
          <strong>{formatFrameTimecode(session.currentFrame, result.sampleRateHz)}</strong>
          <span>/ {formatFrameTimecode(result.frames, result.sampleRateHz)}</span>
        </div>
      </div>
      {playbackError && <div className="inline-error">PLAYBACK_ERROR: {playbackError}</div>}
      <ResultMetadata result={result} />
    </div>
  );
}

function WaveformCanvas({
  peaks,
  frames,
  currentFrame,
  onSeek,
}: {
  readonly peaks: readonly number[];
  readonly frames: number;
  readonly currentFrame: number;
  readonly onSeek: (frame: number) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const draw = () => {
      const rect = canvas.getBoundingClientRect();
      const ratio = window.devicePixelRatio || 1;
      canvas.width = Math.max(1, Math.round(rect.width * ratio));
      canvas.height = Math.max(1, Math.round(rect.height * ratio));
      const context = canvas.getContext("2d");
      if (!context) return;
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      context.clearRect(0, 0, rect.width, rect.height);
      const styles = getComputedStyle(canvas);
      context.fillStyle = styles.getPropertyValue("--surface-raised").trim();
      context.fillRect(0, 0, rect.width, rect.height);
      context.strokeStyle = styles.getPropertyValue("--surface-border").trim();
      context.beginPath();
      context.moveTo(0, rect.height / 2);
      context.lineTo(rect.width, rect.height / 2);
      context.stroke();
      if (peaks.length > 0 && frames > 0) {
        const framesPerPeak = Math.max(1, Math.ceil(frames / peaks.length));
        const viewport = planWaveformViewport({
          levels: [{ frames_per_peak: framesPerPeak, points_per_channel: peaks.length }],
          viewportStartFrame: 0,
          viewportEndFrame: frames,
          viewportWidthPx: Math.max(1, Math.round(rect.width)),
          maxPeakPoints: WAVEFORM_BUCKETS,
        });
        const visible = peaks.slice(viewport.pointStart, viewport.pointEnd);
        context.strokeStyle = styles.getPropertyValue("--waveform-primary").trim();
        context.lineWidth = Math.max(1, rect.width / Math.max(visible.length, 1));
        context.beginPath();
        visible.forEach((peak, index) => {
          const x = ((index + 0.5) / visible.length) * rect.width;
          const height = Math.max(1, Math.min(1, peak) * rect.height * 0.44);
          context.moveTo(x, rect.height / 2 - height);
          context.lineTo(x, rect.height / 2 + height);
        });
        context.stroke();
      }
      if (frames > 0) {
        const cursorX = (currentFrame / frames) * rect.width;
        context.strokeStyle = styles.getPropertyValue("--accent-primary").trim();
        context.lineWidth = 2;
        context.beginPath();
        context.moveTo(cursorX, 0);
        context.lineTo(cursorX, rect.height);
        context.stroke();
      }
    };
    draw();
    const observer = new ResizeObserver(draw);
    observer.observe(canvas);
    return () => observer.disconnect();
  }, [currentFrame, frames, peaks]);

  const handleClick = (event: ReactMouseEvent<HTMLCanvasElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return;
    onSeek(((event.clientX - rect.left) / rect.width) * frames);
  };

  return (
    <div className="waveform-wrap" data-loading={peaks.length === 0}>
      <canvas ref={canvasRef} className="waveform-canvas" onClick={handleClick} aria-label="音频波形；点击可定位" />
      {peaks.length === 0 && <span>正在读取真实 WAV 波形…</span>}
    </div>
  );
}

function ResultMetadata({ result }: { readonly result: JobResultDto }) {
  return (
    <dl className="result-metadata">
      <div><dt>生成耗时</dt><dd>{result.generationSeconds.toFixed(2)} s</dd></div>
      <div><dt>总耗时</dt><dd>{result.elapsedSeconds.toFixed(2)} s</dd></div>
      <div><dt>GPU 峰值</dt><dd>{formatBytes(result.gpuPeakAllocatedBytes)} / {formatBytes(result.gpuPeakReservedBytes)}</dd></div>
      <div><dt>GPU</dt><dd>{result.gpuName}</dd></div>
      <div><dt>音频大小</dt><dd>{formatBytes(result.bytes)}</dd></div>
      <div className="path-value"><dt>WAV 路径</dt><dd title={result.wavPath}>{result.wavPath}</dd></div>
      <div className="path-value"><dt>Runtime</dt><dd title={result.runtimeRevision}>{result.runtimeRevision}</dd></div>
      <div className="path-value"><dt>Model</dt><dd title={result.modelRevision}>{result.modelRevision}</dd></div>
      {result.mastering && <>
        <div><dt>Mastering</dt><dd>{result.mastering.profile} · {result.mastering.actionCount} actions</dd></div>
        <div><dt>Final peak / RMS</dt><dd>{result.mastering.finalMetrics.peakDbfs.toFixed(2)} / {result.mastering.finalMetrics.rmsDbfs.toFixed(2)} dBFS</dd></div>
        <div className="path-value"><dt>Raw WAV</dt><dd title={result.mastering.rawWavPath}>{result.mastering.rawWavPath}</dd></div>
        <div className="path-value"><dt>Mastering audit</dt><dd title={result.mastering.auditJsonPath}>{result.mastering.auditJsonPath}</dd></div>
      </>}
    </dl>
  );
}

function useModelRuntimeOverviewController(): {
  readonly state: ModelRuntimeOverviewState;
  readonly refresh: () => void;
} {
  const [state, setState] = useState<ModelRuntimeOverviewState>({ status: "loading" });
  const mountedRef = useRef(false);
  const latestRequestRef = useRef(0);

  const requestOverview = useCallback((preservePreviousOverview: boolean) => {
    const requestId = latestRequestRef.current + 1;
    latestRequestRef.current = requestId;
    setState((current) => beginModelRuntimeOverviewRequest(current, preservePreviousOverview));

    void getModelRuntimeOverview()
      .then((overview) => {
        if (!acceptsModelRuntimeOverviewResponse(mountedRef.current, latestRequestRef.current, requestId)) return;
        setState({ status: "ready", overview });
      })
      .catch((error: unknown) => {
        if (!acceptsModelRuntimeOverviewResponse(mountedRef.current, latestRequestRef.current, requestId)) return;
        const normalized = normalizeCommandError(error);
        setState((current) => ({
          status: "error",
          error: normalized,
          previousOverview: modelRuntimeOverviewSnapshot(current),
        }));
      });
  }, []);

  useEffect(() => {
    mountedRef.current = true;
    requestOverview(false);
    return () => {
      mountedRef.current = false;
      latestRequestRef.current += 1;
    };
  }, [requestOverview]);

  return {
    state,
    refresh: () => requestOverview(true),
  };
}

function useMusicRouteOverviewController(): {
  readonly state: MusicRouteOverviewState;
  readonly refresh: () => void;
} {
  const [state, setState] = useState<MusicRouteOverviewState>({ status: "loading" });
  const mountedRef = useRef(false);
  const latestRequestRef = useRef(0);

  const requestOverview = useCallback((preservePreviousOverview: boolean) => {
    const requestId = latestRequestRef.current + 1;
    latestRequestRef.current = requestId;
    setState((current) => beginMusicRouteOverviewRequest(current, preservePreviousOverview));

    void getMusicRouteOverview()
      .then((overview) => {
        if (!acceptsMusicRouteOverviewResponse(mountedRef.current, latestRequestRef.current, requestId)) return;
        setState({ status: "ready", overview });
      })
      .catch((error: unknown) => {
        if (!acceptsMusicRouteOverviewResponse(mountedRef.current, latestRequestRef.current, requestId)) return;
        const normalized = normalizeCommandError(error);
        setState((current) => ({
          status: "error",
          error: normalized,
          previousOverview: musicRouteOverviewSnapshot(current),
        }));
      });
  }, []);

  useEffect(() => {
    mountedRef.current = true;
    requestOverview(false);
    return () => {
      mountedRef.current = false;
      latestRequestRef.current += 1;
    };
  }, [requestOverview]);

  return {
    state,
    refresh: () => requestOverview(true),
  };
}

function currentPublicMusicRouteBlockedError(state: MusicRouteOverviewState): CommandErrorDto {
  if (state.status === "loading" || state.status === "refreshing") {
    return {
      code: "MUSIC_ROUTE_STATUS_LOADING",
      message: "Music route evidence is being read; public music submission remains blocked until a fresh backend response is available.",
    };
  }
  if (state.status === "error") return state.error;
  return {
    code: "ARRANGEMENT_ROUTE_UNAVAILABLE",
    message: "All current public music routes are blocked. The generic ACE single-mix substrate is internal only and does not prove verified LM, guarded arranger, section, layer, base, stem, support-layer, or reference execution.",
    guidance: "A future public route requires separately verified ModelPack component metadata and a controlled contract change; installing a ModelPack alone does not unblock it.",
  };
}

function useGenerationController(kind: "music"): GenerationController {
  const [job, setJob] = useState<MusicJobStateDto | null>(null);
  const [requestError, setRequestError] = useState<CommandErrorDto | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const timerRef = useRef<number | null>(null);
  const epochRef = useRef(0);

  const clearPolling = useCallback(() => {
    epochRef.current += 1;
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  useEffect(() => clearPolling, [clearPolling]);

  const poll = useCallback((jobId: string, epoch: number) => {
    const read = async () => {
      try {
        const next = await getJob(jobId);
        if (next.kind !== "music") throw new Error("JOB_KIND_MISMATCH: music controller received an SFX job");
        if (epochRef.current !== epoch) return;
        setJob(next);
        if (isTerminal(next.status)) {
          timerRef.current = null;
          return;
        }
        timerRef.current = window.setTimeout(() => void read(), POLL_INTERVAL_MS);
      } catch (error) {
        if (epochRef.current !== epoch) return;
        setRequestError(normalizeCommandError(error));
        timerRef.current = null;
      }
    };
    void read();
  }, []);

  const begin = useCallback(async (request: () => Promise<{ readonly jobId: string }>) => {
    clearPolling();
    setSubmitting(true);
    setRequestError(null);
    setJob(null);
    try {
      const response = await request();
      const epoch = epochRef.current;
      setJob({
        jobId: response.jobId,
        kind,
        status: "queued",
        progress: 0,
        stage: "queued",
        result: null,
        error: null,
      });
      poll(response.jobId, epoch);
    } catch (error) {
      const normalized = normalizeCommandError(error);
      setRequestError(normalized);
      throw normalized;
    } finally {
      setSubmitting(false);
    }
  }, [clearPolling, kind, poll]);

  const startMusic = useCallback(
    (request: MusicGenerationRequestV2Dto) => begin(async () => {
      const submission = await submitMusicV2({ request });
      return { jobId: submission.jobReference };
    }),
    [begin],
  );

  const startExpertMusic = useCallback(
    (submission: ExpertMusicSubmissionV2Dto) => begin(async () => {
      const accepted = await submitExpertMusicV2(submission);
      return { jobId: accepted.jobReference };
    }),
    [begin],
  );

  const cancel = useCallback(async () => {
    if (!job || isTerminal(job.status)) return;
    try {
      const cancelled = await cancelJob(job.jobId);
      if (cancelled.kind !== "music") throw new Error("JOB_KIND_MISMATCH: music controller received an SFX job");
      clearPolling();
      setJob(cancelled);
      setRequestError(null);
    } catch (error) {
      setRequestError(normalizeCommandError(error));
    }
  }, [clearPolling, job]);

  return {
    job,
    requestError,
    submitting,
    isActive: submitting || Boolean(job && !isTerminal(job.status)),
    startMusic,
    startExpertMusic,
    cancel,
  };
}

function Field({ label, wide = false, children }: { readonly label: string; readonly wide?: boolean; readonly children: React.ReactNode }) {
  return <label className="form-field" data-wide={wide}><span>{label}</span>{children}</label>;
}

function NumberField({ label, value, onChange, ...input }: { readonly label: string; readonly value: string; readonly onChange: (value: string) => void; readonly min?: string; readonly max?: string; readonly step?: string }) {
  return <Field label={label}><input type="number" value={value} {...input} onChange={(event) => onChange(event.target.value)} /></Field>;
}

function requireText(value: string, label: string, maximum: number): string {
  const trimmed = value.trim();
  if (!trimmed) throw new Error(`${label}不能为空`);
  if ([...value].length > maximum) throw new Error(`${label}不能超过 ${maximum} 个字符`);
  return trimmed;
}

function parseRange(value: string, label: string, minimum: number, maximum: number): number {
  const parsed = Number(value);
  if (!Number.isFinite(parsed) || parsed < minimum || parsed > maximum) {
    throw new Error(`${label}必须在 ${minimum}–${maximum} 之间`);
  }
  return parsed;
}

function parseInteger(value: string, label: string, minimum: number, maximum: number): number {
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed) || parsed < minimum || parsed > maximum) {
    throw new Error(`${label}必须是 ${minimum}–${maximum} 之间的整数`);
  }
  return parsed;
}

function createPreviewSession(jobId: string, result: JobResultDto): AudioPreviewSessionState {
  return createAudioPreviewSessionState({
    targets: [{
      targetId: jobId,
      sourceKind: "timeline",
      labelKey: jobId,
      sampleRateHz: result.sampleRateHz,
      durationFrames: result.frames,
      playable: true,
      loop: { startFrame: 0, endFrame: result.frames },
    }],
    activeTargetId: jobId,
  });
}

function isTerminal(status: JobStateDto["status"]): boolean {
  return status === "succeeded" || status === "failed" || status === "cancelled";
}

function hasCommandErrorGuidance(error: { readonly code: string; readonly message: string }): error is CommandErrorDto & { readonly guidance: string } {
  return typeof (error as { readonly guidance?: unknown }).guidance === "string";
}

function statusLabel(status: JobStateDto["status"] | null, kind: GenerationKind | null): string {
  switch (status) {
    case "queued": return "排队中";
    case "running": return "生成中";
    case "succeeded": return kind === "music" ? "候选已生成（非最终成品）" : "生成完成";
    case "failed": return "生成失败";
    case "cancelled": return "已取消";
    default: return "就绪";
  }
}

function formatBytes(bytes: number): string {
  if (bytes < 1_024) return `${bytes} B`;
  if (bytes < 1_048_576) return `${(bytes / 1_024).toFixed(1)} KiB`;
  if (bytes < 1_073_741_824) return `${(bytes / 1_048_576).toFixed(1)} MiB`;
  return `${(bytes / 1_073_741_824).toFixed(2)} GiB`;
}
