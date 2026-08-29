import {
  commandErrorMessage,
  type ModelRuntimeCapabilityGate,
} from "../ipc/model-runtime";

export interface ModelRuntimeCapabilityGateProps {
  readonly gate: ModelRuntimeCapabilityGate;
  readonly onRefresh: () => void;
}

export function modelRuntimeGateDescriptionId(capability: ModelRuntimeCapabilityGate["capability"]): string {
  return `model-runtime-${capability}-gate`;
}

export function ModelRuntimeCapabilityGate({ gate, onRefresh }: ModelRuntimeCapabilityGateProps) {
  const name = gate.capability === "music" ? "音乐" : "音效";
  const detailId = modelRuntimeGateDescriptionId(gate.capability);

  if (gate.ready && gate.pack) {
    return (
      <aside className="capability-gate ready" id={detailId} role="status" data-status={gate.pack.status}>
        <div>
          <strong>{name} ModelPack has a verified base runtime state</strong>
          <span><code>{gate.pack.packId}</code>{gate.pack.version ? ` · ${gate.pack.version}` : ""}</span>
        </div>
        <small>Route-level admission remains separate: this base ModelPack state does not make a guarded or public music route ready.</small>
      </aside>
    );
  }

  const error = gate.error;
  const message = error ? commandErrorMessage(error) : "模型状态尚不可用于生成。";
  const role = error?.code === "MODEL_RUNTIME_STATUS_LOADING" || error?.code === "MODEL_RUNTIME_STATUS_REFRESHING"
    ? "status"
    : "alert";
  return (
    <aside className="capability-gate blocked" id={detailId} role={role} data-status={gate.pack?.status ?? "unknown"}>
      <div className="capability-gate-copy">
        <strong>{error?.code ?? "MODEL_RUNTIME_UNAVAILABLE"}</strong>
        <span>{message}</span>
        {gate.pack && <small>所需 ModelPack：<code>{gate.pack.packId}</code> · {packStatusText(gate.pack.status)}</small>}
        {gate.pack?.expectedDirectory && <small>请按后端说明将对应 ModelPack 放置到：<code title={gate.pack.expectedDirectory}>{gate.pack.expectedDirectory}</code></small>}
      </div>
      <button className="secondary-button compact-button" type="button" onClick={onRefresh}>刷新模型状态</button>
    </aside>
  );
}

function packStatusText(status: NonNullable<ModelRuntimeCapabilityGate["pack"]>["status"]): string {
  switch (status) {
    case "missing": return "未安装（missing）";
    case "invalid": return "无效（invalid）";
    case "incompatible": return "不兼容（incompatible）";
    case "installed": return "已安装（installed）";
  }
}

export default ModelRuntimeCapabilityGate;
