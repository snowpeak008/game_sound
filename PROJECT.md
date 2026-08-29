# Timbre 1.1 — 项目开发与结构说明

> 文本 → 音乐 / 音效 的 Tauri 桌面应用，也可作为总控制软件下属的音乐生成节点。GUI 与 MCP 双入口共用同一套 Rust 权威逻辑。
> 本文档为主目录索引,记录**架构、目录结构、开发历程、如何运行**。

---

## 一、这是什么

一个以本地音频生成为核心的桌面应用，当前有两类生成能力：

- **文本 → 音乐**:由 AceStep 引擎本地生成；简单模式提供模板选择，专家模式可联网把自然语言改写为 `prompt`/`lyrics`，但时长、参数、模型与音频均由本地控制。音乐还可选择 5 套本地 SFZ 支撑层。
- **文本 → 音效**:由 Stable Audio 3 (SA3) 引擎生成(支持 prompt / negative / duration / seed / steps / CFG)。

Timbre 1.1 提供 8 种独唱音色、6 种合唱类型，以及覆盖 16 件已授权映射乐器的 5 套封闭支撑预设。采样合唱只作为非歌词、非独唱背景层使用。

两个入口,**同一套逻辑**:

- **GUI**:Tauri 桌面窗口,可生成 / 调参 / 播放 / 看波形 / 走带。
- **MCP**:stdio JSON-RPC server,总控制软件可 `tools/call` 驱动同一批用例、关联工作流并控制受信根目录中的最终 WAV 地址。

GUI 与 MCP 默认共用仓库根目录 `app-data`：内部产物落在 `app-data\generated\`，项目状态持久化在 `app-data\project\project-document.json`（重启可恢复）。可用绝对路径环境变量 `TIMBRE_DATA_DIRECTORY` 覆盖数据目录；MCP 还通过 `TIMBRE_CONTROLLER_OUTPUT_ROOT` 注册总控交付根。同一数据目录同时只允许一个 Timbre 进程持有，避免出现两个 ProjectDocument 写者和两套 GPU 队列。

---

## 二、架构(三层 + 双入口)

逻辑层权威语言 = **Rust**;模型引擎 = **Python sidecar**,被 Rust 驱动。GUI 与 MCP 都是薄 adapter,零重复。

```
┌─ View 视图层 ── apps/desktop/src (React/TypeScript) ─────────────┐
│  音乐页 / 音效页:参数面板 · 生成/取消 · 进度 · 播放 · 波形 · 走带 │
└──────────────── @tauri-apps/api invoke() ──────────┬────────────┘
                                                     │ Tauri IPC
┌─ 双入口 adapter(薄层,只做协议转换)──────────────┴────────────┐
│  GUI 入口:crates/ipc     #[tauri::command]                     │
│  MCP 入口:crates/mcp-server  stdio JSON-RPC (tools/list+call)  │
└──────────────────── 都调用同一 ↓ ──────────────────────────────┘
┌─ Logic 逻辑层(权威·Rust)── crates/application ────────────────┐
│  用例:SubmitMusicJob / GenerateMusic / GenerateSfx / GetJob    │
│        GetWaveformPeaks / ListJobs / GetProjectOverview        │
│  职责:参数校验 · 幂等/job 生命周期 · 进度/取消 · 结果持久化/交付 │
│  依赖 → crates/domain(ProjectDocument / Asset / 48kHz 不变量)  │
└──────────┬──────────────────────────────┬─────────────────────┘
           │ engine port                   │ repository port
┌─ 引擎适配 ┴ crates/infrastructure ─┐ ┌─ 数据层 ┴ crates/infrastructure ─┐
│  AceStep/SA3/SFZ + artifact adapter│ │  ProjectDocumentStore(磁盘 SSOT) │
│  worker protocol · Job Object      │ │  job ledger 持久化 · peak cache   │
│  取消/进度                          │ │  ModelPackRegistry(SA3 模型解析) │
└──────────┬─────────────────────────┘ └──────────────────────────────────┘
           │ stdio + job protocol
┌──────────┴─ Python sidecar(仅推理)────────────────────────────┐
│ workers/music: AceStep · workers/sfx: SA3 · instrument-layer: SFZ│
└─────────────────────────────────────────────────────────────────┘
```

---

## 三、目录结构

```
music_and_sound/
├─ PROJECT.md              ← 本文档
├─ Timbre.exe              ← 源码阶段测试启动程序（由 release 构建刷新）
├─ Cargo.toml              ← Rust workspace(6 个 crate)
├─ package.json            ← 前端/工具脚本
│
├─ apps/desktop/           ← Tauri 桌面应用
│  ├─ src/                 ← React/TS 前端(音乐页/音效页/播放/波形)
│  │  ├─ ipc/              ← invoke 封装(app-info / generation)
│  │  ├─ audio/            ← 播放/走带 transport
│  │  └─ timeline/         ← 波形视口
│  └─ src-tauri/           ← Tauri Rust 壳(composition root + command 注册)
│
├─ crates/                 ← Rust 逻辑(权威)
│  ├─ domain/              ← 领域模型:ProjectDocument / Asset / Track / 48kHz 帧不变量
│  ├─ application/         ← 用例层:生成/job/波形/投影 + AppService/GenerationService
│  ├─ infrastructure/      ← 引擎 adapter + 磁盘 store + peak cache + ModelPackRegistry
│  ├─ ipc/                 ← GUI 入口:#[tauri::command] 薄封装
│  └─ mcp-server/          ← MCP 入口:stdio JSON-RPC server(11 个 tool)
│
├─ workers/                ← Python 推理 sidecar
│  ├─ music/               ← AceStep
│  ├─ sfx/                 ← Stable Audio 3
│  ├─ instrument-layer/    ← 5 套封闭 SFZ 本地支撑层
│  └─ shared/              ← 共用 worker 协议
│
├─ schemas/                ← 跨语言 SSOT(参数/结果/ProjectDocument/modelpack 契约)
├─ tools/                  ← 离线参考实现 / CI 脚本(非运行时)
├─ tests/                  ← 测试套件与 fixtures
├─ licenses/               ← 第三方许可
│
├─ offline-cache/          ← 模型与本地运行时(gitignore,运行必需,勿删)
│  ├─ ACE-Step-1.5-v0.1.8/ ← 音乐模型 + venv
│  ├─ models/              ← 模型权重
│  ├─ staging/             ← SA3 运行时 + 模型
│  └─ toolchain/
│
├─ target/                 ← Rust 构建产物(gitignore,可重新生成)
└─ .project-evidence/      ← 测试证据(gitignore;历史测试音频已清理,仅留 PX-100-c3)
```

### 6 个 Rust crate 职责一句话
| crate | 职责 |
|---|---|
| `timbre-domain` | 领域模型与不变量(ProjectDocument、48kHz 帧、Asset/Track/Clip) |
| `timbre-application` | 用例 + 服务装配(生成、job 生命周期、波形、文档投影) |
| `timbre-infrastructure` | 引擎 adapter、磁盘 store、peak cache、ModelPack 解析 |
| `timbre-ipc` | GUI 入口薄 adapter（Tauri command） |
| `timbre-mcp-server` | MCP 入口（手写离线 stdio JSON-RPC） |
| `timbre-desktop`(apps) | Tauri 壳 + composition root |

---

## 四、命令契约

| 用例 | 说明 |
|---|---|
| `submit_music_job(...)` → `{ jobId }` | 总控提交带 `requestId/workflowId` 的幂等专业音乐任务，可选安全 WAV 交付 |
| `submit_expert_music_job(...)` → `{ jobId }` | Prompt Writer 只生成 `prompt/lyrics`，其余参数与音频仍由本地控制 |
| `generate_music(params)` → `{ jobId }` | 提交音乐生成 job |
| `generate_sfx(params)` → `{ jobId }` | 提交音效生成 job |
| `get_job(jobId)` → `JobState` | 查 job 状态(queued/running/succeeded/failed/cancelled + progress/stage/result) |
| `cancel_job(jobId)` → `JobState` | 取消运行中的 job |
| `get_waveform_peaks(jobId, buckets)` → `Vec<f32>` | 波形峰值（带磁盘缓存） |
| `list_jobs()` / `get_project_overview()` | 读持久化文档投影（历史 job / 项目摘要） |
| `get_app_info()` | 应用元信息（name/version/sampleRateHz=48000） |
| `get_capabilities()` | 返回编排版本、交付根、Prompt-only 网络边界和本地支撑层预设 |

- 进度靠**前端轮询** `get_job`（后端无 event 机制）。
- provider 固定：音乐 = AceStep，音效 = SA3。
- MCP 成功或失败均同时返回兼容文本 `content` 与机器可直接读取的 `structuredContent`。
- 总控不得传绝对输出路径、模型/SFZ 路径、可执行文件或命令；只能传已注册 `rootId` 下的安全相对 `.wav` 路径。
- `requestId` 相同且负载相同会返回原 `jobId`；同 ID 不同负载返回 `GENERATION_REQUEST_CONFLICT`。

---

## 五、开发历程（B 清理 → C 重建）

项目定位为**与旧 0.x 彻底切割的全新 1.0**：命名全 `timbre-*`，不留旧痕迹。

**B 阶段 — 脱离源码 / 真删**：砍 Unity、砍被否决的 SFX 提供方、删 dialogue TTS/planner、删探针 crate 与假 worker、删旧文档/发布工具，并 rebrand 为 Timbre 1.0。

**C 阶段 — 正式重建 1.0**（串行 8 批，全部完成并验收）：

| 批次 | 内容 | commit |
|---|---|---|
| C0 | 身份重塑（Timbre 命名） | `4530e1d` |
| C1 | 骨架接线（GUI→command→application 最小闭环） | `53019bb` |
| C2 | 引擎 worker（AceStep + SA3 真出 WAV + Rust adapter） | `be519df` |
| C3 | 生成用例 + job 生命周期 | `d6dc87c` |
| C4 | 前端两功能页 + 播放 / 波形 / 走带 | `427f00f` |
| C5 | MCP server 第二入口（离线手写 JSON-RPC） | `f52c524` |
| C6a | 持久化基座（ProjectDocument + store + 重启恢复） | `bb3a674` |
| C6b | 数据闭合（文档投影 + peak cache + ModelPack 收敛） | `9a78838` |

**1.1 源码开发状态**：双模式音乐、Prompt-only 专家联网、Windows Credential Manager 密钥存储、8 种独唱、6 种合唱和 5 套本地支撑层已进入产品代码。Rust workspace、JS、前端构建和 instrument-layer 测试已通过，两套新增支撑预设已真实出 WAV；根目录 `Timbre.exe` 已启用 Tauri `custom-protocol`，正文级 smoke 确认内嵌前端完整渲染且不依赖 Vite 开发服务器。当前不进入安装包与发布阶段。

---

## 六、如何运行

### 直接启动（推荐）
双击主目录 `Timbre.exe`，或运行 `target\release\timbre-desktop.exe`。
（exe 用编译期绝对路径定位 `offline-cache` 模型，从任意位置启动都可用。）

### 从源码开发
```bash
# 前端 + 桌面（dev 模式，带热更）
cd apps/desktop && npm run tauri dev

# 构建独立 release exe（内嵌前端）
cargo build --release --offline -p timbre-desktop
# 产物：target/release/timbre-desktop.exe

# 全量测试
cargo test --workspace --offline

# 前端构建
cd apps/desktop && npm run build

# MCP server（stdio）
cargo run --offline -p timbre-mcp-server

# 无第三方依赖的总控示例（先构建 release MCP server）
python tools/mcp/timbre_stdio_client.py `
  --output-root D:\TimbreControllerOutput `
  --prompt "cinematic ambient orchestral music"
```

总控接入合同、进程环境和响应示例见 `plan/external-orchestration-v1/01-controller-integration.md`。源码阶段 MCP server 位于 `target\release\timbre-mcp-server.exe`；根目录仍只保留供人工测试 GUI 的 `Timbre.exe`。

### 关键约束
- **联网边界**：仅专家模式 Prompt Writer 可联网返回 `prompt`/`lyrics` 文本；音频、模型、运行参数、下载与 fallback 一律保持本地/禁用。
- **源码开发**：不下载模型，不制作安装包；依赖已锁定后优先使用 `--offline` 校验。
- **进程边界**：桌面端与 MCP 默认使用同一 `app-data`，不能同时占用；总控应拥有 MCP 子进程的启动、stdio 和退出生命周期。
- **GPU**：AceStep 必须用 GPU VAE（8GB 本机 CPU VAE 会卡死）；真实生成前做 GPU 门禁自检，忙则不抢占。
- **勿删**：`offline-cache/`（模型）、`crates/`、`apps/`、`workers/`、`tools/`、`schemas/`、`packages/`。
- **可删可再生**：`target/`（构建缓存）、`.project-evidence/` 未跟踪测试音频、`node_modules/`。

---

## 七、打包状态

当前明确处于源码开发阶段，`tauri.conf.json` 保持 `bundle.active = false`。不制作 MSI、安装器、签名包或发布材料；只把 release 桌面二进制复制为根目录 `Timbre.exe`，方便本机测试。
