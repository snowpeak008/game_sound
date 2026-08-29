# 目标架构设计 — 新项目(Tauri 桌面 · 音乐+音效 · GUI/MCP 双入口)

> Leader 设计物(C 阶段实现依据)。定位: 新项目复用旧 demo 的 Tauri 壳 + DDD crates + schemas,其余推倒。本文定三层关系、双入口、引擎接入、前端交互,不写实现代码。

## 0. 核心架构决策(leader 拍板)

**D1 — 逻辑层权威语言 = Rust。** LAYER-GAP 指出 Rust(`crates/application`)与 Node(`tools/*.mjs`)两套 logic 并存,双入口共用要求必须消除二义。裁定: **运行时逻辑全部收敛到 Rust `crates/application`**。Tauri command 本就是 Rust,MCP server 也用 Rust 起,两入口在**同一进程、同一 application service** 上,天然零重复。Node `tools/*` 降级为**离线参考实现/CI 脚本**,不进运行时。

**D2 — 模型引擎 = Python sidecar,被 Rust 驱动。** AceStep / SA3 作为 Python 子进程(`workers/music`、`workers/sfx`),经 `crates/infrastructure` 已有的 worker protocol + Windows Job Object 生命周期被 Rust 调用。GUI 和 MCP 都不直接 spawn Python。

**D3 — schemas/ 是跨语言 SSOT。** 参数/结果/ProjectDocument/job/modelpack 合同以 `schemas/` 为唯一真相,Rust 与 Python 两侧都从它派生,保证 GUI/MCP/引擎三方对齐。

**D4 — 数据层权威 = Rust repository。** ProjectDocument store / job ledger / modelpack registry / peak cache 的运行时实现落在 Rust(`crates/infrastructure`);现有 Node 实现当参考。

## 1. 三层关系总图

```text
┌── View 视图层 ── apps/desktop/src (React/TS, 清空 demo 重建) ──────────────┐
│  两功能页: 音乐生成 / 音效生成                                              │
│  每页: 参数面板 · 生成/取消 · 任务进度 · 结果播放器 · 波形 · 走带控制         │
└───────────────── @tauri-apps/api invoke() ──────────────┬──────────────────┘
                                                          │ Tauri IPC
┌── 双入口 adapter(薄, 只做协议转换, 不含业务) ────────────┴──────────────────┐
│  GUI 入口: crates/ipc  #[tauri::command]                                    │
│  MCP 入口: crates/mcp-server (新增) stdio, tools/list+tools/call            │
└──────────────────── 都调用同一 ↓ ──────────────────────────────────────────┘
┌── Logic 逻辑层(权威·Rust) ── crates/application ───────────────────────────┐
│  用例: GenerateMusic / GenerateSfx / GetJob / CancelJob                     │
│        GetAudioPreview / GetWaveformPeaks / UpdateGenerationDraft           │
│  职责: 参数校验+默认值 · 生成草稿 · job 生命周期 · provider 选择(固定引擎)     │
│         进度/取消 · 结果 promotion                                          │
│  依赖 → crates/domain(Asset/Track/Clip/48kHz frame 不变量)                  │
└──────────────┬───────────────────────────────┬────────────────────────────┘
               │ worker port                    │ repository port
┌── 引擎适配 ──┴─ crates/infrastructure ─┐ ┌── Data 数据层 ─┴ crates/infrastructure ─┐
│  AceStep worker adapter → workers/music │ │  ProjectDocument store (SSOT)            │
│  SA3 worker adapter     → workers/sfx   │ │  job ledger · modelpack registry+lease   │
│  worker protocol · Job Object · 取消/进度│ │  peak cache · BlobStore                  │
└──────────┬──────────────────────────────┘ └──────────────────────────────────────────┘
           │ stdio + job protocol
┌──────────┴─ Python sidecar(仅推理) ──────────────────────────────────────┐
│  workers/music: AceStep(参考 tools/music/run_acestep_v4.py)               │
│  workers/sfx  : SA3     (参考 .project-evidence/.../run_sa3_px097.py)      │
└───────────────────────────────────────────────────────────────────────────┘
```

## 2. 逐层职责

### View(apps/desktop/src)
- 清空现有 demo(candidates/audition-*、dialogue、procedural-preview 合成逻辑),保留可复用: transport view-model(play/pause/stop/loop/scrub/timecode)、`timeline/viewport.planWaveformViewport()`、i18n、theme。
- 两功能页共用一套组件: **参数面板**(音乐: prompt/lyrics/duration/seed/steps/guidance/BPM/key/structure/LM-thinking 开关; 音效: prompt/negative/duration/seed/steps/CFG)、**生成+取消**、**进度条**(订阅 job 事件)、**结果播放器**(真实 WAV,经 Tauri `asset:` protocol → `<audio>`/decodeAudioData)、**波形**(canvas 绘制,peaks 来自 command)、**走带**(seek/loop 绑真实 buffer)。
- 只经 `invoke()` 调 command,不含业务逻辑、不 spawn 引擎、不读证据文件。

### 双入口 adapter
- **GUI**: `crates/ipc` 定义 `#[tauri::command]`,在 `src-tauri/lib.rs` composition root 用 `.invoke_handler(generate_handler![...])` 装配;`capabilities/default.json` 补 command 权限(现在为空)。
- **MCP**: 新增 `crates/mcp-server`,stdio transport,`tools/list` 暴露 generate_music/generate_sfx/get_job/cancel/get_waveform 等,`tools/call` 转成同一 application 用例。可作为 desktop bin 的 `--mcp` 子命令,或独立 bin,共享同一 application/infrastructure 装配。
- 两 adapter 都是**薄层**: 只做 DTO ↔ 用例入参出参转换,零业务。

### Logic(crates/application) — 最大新建量
- 现状: 只有 EditSession/edit 模型,未接桌面。新增上面 7 个用例 + 一个 **composition root/AppService** 把 domain + infrastructure(worker/repository)组装成可被两入口调用的稳定 API。
- provider 选择**固定**: 音乐→AceStep,音效→SA3,不做 candidate 对比(那是旧 demo 逻辑,已删)。

### Data(crates/infrastructure)
- 运行时装配: app 启动打开 ProjectDocument store、job ledger、modelpack registry、peak cache;GUI/MCP 经用例读同一状态投影(不再 hard-code array)。
- 生成参数草稿有 DTO + ProjectDocument/job draft 映射(现在是 View local state)。
- 波形: peak cache 生成 → 用例 `GetWaveformPeaks(viewport)` → command → View 渲染,打通现在断掉的数据通道。
- SA3 从 staging/evidence 提升为正式 ModelPack(registry/lease/promotion 闭合)。

### 引擎 sidecar(workers/music, workers/sfx)
- 现在是空 manifest。C 阶段填真实推理脚本(以 `run_acestep_v4.py` / `run_sa3_px097.py` 为参考,收敛成稳定 worker 接口: 收 job 参数 → 出 WAV + 进度/错误,支持取消)。
- 契约: 48kHz、格式合约(SA3 已验 48k stereo PCM24)由 schemas 定。

## 3. 关键数据流(以「文本→音效」为例)
1. View 参数面板收集 → `invoke("generate_sfx", draft)` → `crates/ipc` command。
2. command → `application::GenerateSfx`: 校验参数+默认值 → 建 job(job ledger)→ 选 SA3 provider → 经 infrastructure worker adapter spawn `workers/sfx`(Job Object 托管)。
3. Python 推理,流式进度 → worker protocol → application 更新 job 事件 → View 进度条订阅。
4. 完成: WAV 落 BlobStore,peak cache 生成 → job 置完成。
5. View: `get_audio_preview`(asset: 路径)播放 + `get_waveform_peaks` 绘波形,走带 seek 绑真实 buffer。
6. **同一路径 MCP 复用**: 外部 AI `tools/call generate_sfx` 走完全相同的用例,结果一致。

## 4. C 阶段实现分解建议(B 删完后, 分批派 Codex, 每批可验收)
- **C1 骨架接线(Rust)**: composition root 装配 domain+infrastructure;`crates/ipc` 出第一个 command(如 `get_project_sample_rate` → 真用例);前端 `invoke` 打通冒烟。确立 D1 权威逻辑落地。
- **C2 引擎 worker**: `workers/music`(AceStep)+`workers/sfx`(SA3)填真实脚本 + Rust worker adapter,跑通一次真实生成(命令行/测试触发,先不接 UI)。
- **C3 生成用例 + job**: GenerateMusic/GenerateSfx/GetJob/CancelJob + job ledger 运行时装配;参数 schema(schemas/ 收敛 target-only)。
- **C4 View 重建**: 清 demo,建两功能页参数面板+生成+进度+真实播放+波形+走带(用 asset: + peak command)。
- **C5 MCP server**: `crates/mcp-server` stdio,暴露同一批用例,验证外部 AI 可驱动。
- **C6 数据闭合**: ProjectDocument 持久化生成草稿/结果、SA3 ModelPack promotion、峰值/预览缓存收口。

## 5. 未决/待 C 阶段落地时确认
- MCP server 用哪个 Rust SDK(官方 rmcp 等)与 stdio/子命令形态 — C5 选型时定。
- AceStep 人声歌需开 LM/thinking(见记忆),参数面板要暴露该开关。
- 单场景 SFX 逐个调参属「用时再调」,不在骨架范围。
