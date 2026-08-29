# Timbre 0.2.0 项目结构

Timbre 是 Windows 本地音乐与音效生成工作台。桌面端与 stdio MCP 共享同一套 Rust application authority；Python worker 只负责本地推理和确定性后处理，不形成第二事实源。

## 当前能力

- 音乐：简单模板与专家描述两种产品入口；专家模式联网仅生成 `prompt`/`lyrics` 文本，音频仍由本地 AceStep 生成。
- 音效：provider-neutral 生产请求、Stable Audio 3 本地候选、技术审计、人工评审与后制作；system-interaction 另走 Catalog、event score、causal-audibility 和 reviewed-asset 权威链。
- 工程：`ProjectDocument` 为唯一编辑事实源，所有时间使用 48 kHz integer sample frame。
- 外部控制：`timbre-mcp-server` 通过 stdio JSON-RPC 暴露与桌面端相同的应用服务。

## 权威分层

```text
React/Tauri GUI ─┐
                 ├─ IPC/MCP adapters ─ application use cases ─ domain invariants
stdio MCP ───────┘                                      │
                                                       ├─ infrastructure stores
                                                       └─ local Python workers
```

- `crates/domain`：ProjectDocument、Asset、Track、Clip 与 48 kHz 帧不变量。
- `crates/application`：音乐编排、生成、SFX 生产/评审/后制作、system-interaction 与项目服务。
- `crates/infrastructure`：磁盘 store、ModelPack、worker、运行时与交付 adapter。
- `crates/ipc`：Tauri command DTO adapter。
- `crates/mcp-server`：stdio MCP adapter。
- `apps/desktop`：React/Tauri 产品界面与 composition root。
- `workers`：AceStep、Stable Audio 3、instrument-layer 本地 sidecar。

## 当前公开 MCP 入口

音乐入口：

- `preview_music_arrangement_v2`
- `submit_music_v2`
- `submit_expert_music_v2`
- `list_music_candidates_v2`

音效入口：

- `submit_sfx_production`
- `get_sfx_production_route_overview`
- `get_sfx_stage_a_preparation`
- `list_sfx_review_batches`

通用查询与控制包括 `get_job`、`list_jobs`、`cancel_job`、`get_project_overview`、`get_app_info`、`get_model_runtime_overview`、`get_capabilities` 和 `get_waveform_peaks`。精确参数以运行时 `tools/list` 返回的 schema 为准。旧 v1 music job wrapper 与 provider-control SFX 入口已删除。

## 本地运行与验证

```powershell
npm --workspace @timbre/desktop run build
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
npm run check:workspace
npm test
python -B -m pytest -q -p no:cacheprovider tests/python
```

构建 MCP server：

```powershell
cargo build --release --locked --offline -p timbre-mcp-server
```

模型权重、runtime 和缓存不进入 Git。它们只能位于项目内 `offline-cache/staging` 或配置的外部 ModelPack 根，并必须经过身份、哈希、许可与运行时闭包校验。

## 发布边界

当前版本为 `0.2.0` 源码开发版。`tauri.conf.json` 保持 `bundle.active = false`，不生成安装器或签名发布包。0.1.0 是清理前恢复点，0.1.1 是去重后的工程基线；0.2.0 发布当前工作区内容与统一后的版本身份。
