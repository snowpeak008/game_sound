import {
  commandErrorMessage,
  modelRuntimeOverviewSnapshot,
  type ModelPackRuntimeState,
  type ModelRuntimeOverviewState,
} from "../ipc/model-runtime";

export interface ModelRuntimeOverviewPanelProps {
  readonly state: ModelRuntimeOverviewState;
  readonly onRefresh: () => void;
}

export function ModelRuntimeOverviewPanel({ state, onRefresh }: ModelRuntimeOverviewPanelProps) {
  const overview = modelRuntimeOverviewSnapshot(state);
  const refreshing = state.status === "refreshing";

  return (
    <section className="panel model-runtime-overview-panel" aria-labelledby="model-runtime-title">
      <div className="panel-heading">
        <div>
          <span className="eyebrow">LOCAL MODELPACKS</span>
          <h2 id="model-runtime-title">本地模型状态</h2>
        </div>
        <button
          className="secondary-button compact-button"
          type="button"
          aria-label="刷新本地模型状态"
          aria-busy={refreshing}
          onClick={onRefresh}
        >
          {refreshing ? "再次刷新" : "刷新状态"}
        </button>
      </div>
      <p className="panel-subtitle">前端不自行访问文件系统；状态来自后端的只读目录、manifest 与 hash 验证，不会安装、下载或启动模型。</p>

      <RuntimeQueryNotice state={state} />

      {overview && (
        <>
          <dl className="model-runtime-summary">
            <div><dt>运行模式</dt><dd>{overview.mode === "portable" ? "便携运行（portable）" : "源码开发（sourceDevelopment）"}</dd></div>
            <div className="path-value"><dt>模型根目录</dt><dd><code title={overview.modelPackDirectory}>{overview.modelPackDirectory}</code></dd></div>
          </dl>
          <div className="model-pack-list" aria-label="ModelPack 状态列表">
            {overview.packs.map((pack) => <ModelPackCard key={pack.capability} pack={pack} />)}
          </div>
        </>
      )}
    </section>
  );
}

function RuntimeQueryNotice({ state }: { readonly state: ModelRuntimeOverviewState }) {
  switch (state.status) {
    case "loading":
      return <p className="model-runtime-notice" role="status">正在读取本地模型运行状态；生成入口暂时关闭。</p>;
    case "refreshing":
      return <p className="model-runtime-notice" role="status">正在刷新模型状态。下方如有旧快照仅供查看，生成入口在刷新完成前保持关闭。</p>;
    case "error":
      return (
        <div className="error-banner model-runtime-query-error" role="alert">
          <strong>{state.error.code}</strong>
          <span>{commandErrorMessage(state.error)}</span>
          {state.error.guidance && state.error.guidance !== state.error.message && <small>后端消息：{state.error.message}</small>}
          {state.previousOverview && <small>正在保留上一次状态快照供排查；生成入口保持关闭，刷新后才会重新判断。</small>}
        </div>
      );
    case "ready":
      return <p className="model-runtime-notice ready" role="status">已读取本地模型状态。即使显示已就绪，最终提交仍由后端 admission 决定。</p>;
  }
}

function ModelPackCard({ pack }: { readonly pack: ModelPackRuntimeState }) {
  return (
    <article className="model-pack-card" data-status={pack.status}>
      <div className="model-pack-card-heading">
        <div>
          <strong>{pack.displayName}</strong>
          <code>{pack.packId}</code>
        </div>
        <span>{modelPackStatusLabel(pack.status)}</span>
      </div>
      <dl>
        <div><dt>能力</dt><dd>{pack.capability === "music" ? "音乐" : "音效"}</dd></div>
        <div><dt>版本</dt><dd>{pack.version ?? "未报告"}</dd></div>
        <div className="path-value"><dt>期望放置目录</dt><dd><code title={pack.expectedDirectory}>{pack.expectedDirectory}</code></dd></div>
        <div className="path-value"><dt>后端说明</dt><dd>{pack.detail ?? "后端未提供额外说明。"}</dd></div>
      </dl>
    </article>
  );
}

function modelPackStatusLabel(status: ModelPackRuntimeState["status"]): string {
  switch (status) {
    case "installed": return "已就绪 · installed";
    case "missing": return "未安装 · missing";
    case "invalid": return "无效 · invalid";
    case "incompatible": return "不兼容 · incompatible";
  }
}

export default ModelRuntimeOverviewPanel;
