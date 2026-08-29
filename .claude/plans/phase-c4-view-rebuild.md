# Plan C4: View 重建 — 两功能页 + 播放/波形/参数

> 角色: **Codex worker 执行, Claude leader 验收**。目标: 清空前端旧 demo, 建「音乐 / 音效」两功能页, 经 `invoke` 调用 C1–C3 已就绪的 command, 实现 参数→生成→轮询进度→真实 WAV 播放→波形→走带 的完整 GUI 闭环。架构依据 `.claude/design/target-architecture.md`(D1: Rust 权威逻辑, GUI 是薄 adapter)。

## 已就绪的后端契约(C1–C3 产出, 直接用, 不要改后端签名)
5 个 command 已注册且 capabilities 已授权(`allow-get-app-info/generate-music/generate-sfx/get-job/cancel-job`):

- `get_app_info() -> { name, version, sampleRateHz }`
- `generate_music(params: MusicGenerationParams) -> { jobId }`
- `generate_sfx(params: SfxGenerationParams) -> { jobId }`
- `get_job(jobId) -> JobState`
- `cancel_job(jobId) -> JobState`

**MusicGenerationParams**(camelCase, `deny_unknown_fields`, 均有默认值除 prompt):
`prompt`(String, 必填), `lyrics`(String), `durationSeconds`(f64), `seed`(u64), `steps`(u32), `guidance`(f64), `bpm`(u16 可空), `key`(String), `structure`(String), `lmThinking`(bool)。

**SfxGenerationParams**(camelCase):
`prompt`(String, 必填), `negative`(String), `durationSeconds`(f64), `seed`(u64), `steps`(u32), `cfg`(f64)。

**JobState**(camelCase): `jobId`, `kind`("music"|"sfx"), `status`("queued"|"running"|"succeeded"|"failed"|"cancelled"), `progress`(f64 0..1), `stage`(String), `result?`(JobResult), `error?`({code,message})。
**JobResult** 含: `wavPath`(绝对路径), `sampleRateHz`, `channels`, `sampleWidthBits`, `frames`, `bytes`, `engine`, `elapsedSeconds`, `generationSeconds`, `gpuPeakAllocatedBytes`, `gpuPeakReservedBytes`, `gpuName`, `runtimeRevision`, `modelRevision`。

## ⚠️ 关键约束(踩坑预防, 必读)
1. **无进度事件**: 后端**没有** tauri `emit`/`Channel`。进度只能靠**前端轮询** `get_job(jobId)`(建议 300–500ms 间隔), 直到 `status.isTerminal`(succeeded/failed/cancelled)停轮询。**不要**去后端加 event 机制(那超出 C4, 会动 C3 契约)。若你判断确实需要 event, **先停下报 leader**。
2. **默认值权威在后端**: 参数默认值已在 Rust `Default` 定义。前端表单初值可镜像这些默认, 但发送时**只传用户实际填的字段无妨**(后端 `#[serde(default)]` 补齐), 严禁传后端未定义的字段(`deny_unknown_fields` 会报错)。
3. **provider 固定**: 音乐=AceStep, 音效=SA3, 前端不暴露 provider 选择。

## 任务

### T1 — 清空旧 demo, 建两功能页骨架
- App.tsx(3369 行)及 `candidates/`、`dialogue/`、`audio/procedural-preview.ts` 等旧 demo 逻辑: 凡是服务于旧候选评审/程序化合成/对白工作台的**前端**模块, 在本批删除或停用, 不再挂到 UI。**保留**可复用的通用件: `audio/transport.ts`、`audio/preview-session.ts` 系列(走带/播放状态机)、`timeline/viewport.ts`(`planWaveformViewport` 波形视口)、`theme/`、`i18n/`、`ipc/app-info.ts`。
- 建**顶层导航**: 「音乐 Music」/「音效 SFX」两个功能页(Tab 或路由均可, 简洁即可)。
- **不碰后端 / 不碰** `.project-evidence/`、`.claude/`、`licenses/`、模型缓存。

### T2 — 参数面板(两页各一套)
- **音乐页**: prompt(多行)、lyrics(多行)、durationSeconds、seed、steps、guidance、bpm(可空)、key、structure、lmThinking(开关)。控件类型合理(数值用 number, 布尔用开关), 表单初值镜像后端默认。
- **音效页**: prompt、negative、durationSeconds、seed、steps、cfg。
- 前端做**基础校验**(prompt 非空、数值范围合理), 但**最终校验权威在后端**——后端返回 `GenerationError` 时要在 UI 展示其 `code`/`message`, 不要吞错。

### T3 — 生成 + 取消 + 进度
- 「生成」按钮: 组装 params → `invoke("generate_music"/"generate_sfx")` → 拿 `jobId` → 启动轮询 `get_job`。
- 轮询驱动**进度条 + stage 文案**(用 `JobState.progress` 与 `stage`); 组件卸载 / 新任务开始时清理旧轮询定时器(防泄漏 / 防竞态)。
- 「取消」按钮: 运行中可点, `invoke("cancel_job", jobId)`, UI 反映 cancelled。
- 终态处理: succeeded → 进入 T4 播放; failed/cancelled → 展示错误或已取消, 允许重新生成。

### T4 — 真实 WAV 播放(asset protocol)
- 用 Tauri **asset protocol** 加载 `JobResult.wavPath` 的真实音频(`convertFileSrc` → `<audio>` 或 WebAudio)。
- 需要在 `tauri.conf.json` 开启 `assetProtocol` 并设 **scope 限制到生成输出目录**(不要开全盘), 同步在 `capabilities/default.json` 补 asset 读权限。scope 用生成结果所在目录(job output 根目录)。
- 播放接到已有 `audio/preview-session.ts` / `transport.ts` 走带状态机: play/pause/seek/loop 绑**真实解码 buffer 的帧数**, 不再用 procedural 合成。

### T5 — 波形 canvas + peak
- 目标: succeeded 后画出真实波形并支持走带光标 / seek。
- **优先方案(Rust 权威)**: 新增一个只读 command `get_waveform_peaks(jobId 或 wavPath, buckets: u32) -> Vec<f32>`(或 min/max 对), 在 `timbre-application` + `timbre-infrastructure` 读 WAV 降采样出 peak(复用 C3 写 WAV 时的解析能力); ipc 出 command + capabilities 授权 + 前端 canvas 绘制, 复用 `planWaveformViewport` 做视口 / 缩放。
- **备选(若加 command 阻塞过大)**: 前端 WebAudio `decodeAudioData` 出 peak。**优先走 Rust command 方案**(符合 D1); 只有确有阻塞才降级, 且降级要在报告里说明原因。
- 走带光标位置由 T4 的真实播放进度驱动; canvas 上可点击 seek。

### T6 — 验证 gate(不绿不算完成)
1. `cargo build --workspace --offline` 绿; 若加了 waveform command, 相关 Rust 单测绿。
2. `cargo test --workspace --offline` 绿(不得因本批回归)。
3. 前端 `npm run build`(tsc + vite)绿; 清理旧 demo 后**不得残留断裂 import / 死代码编译错误**。
4. **真实端到端手验(GPU 门禁)**: 起 `npm run tauri dev`, 在**音效页**输入 prompt 真实生成一次(SA3 快, ~3s), 走完 参数→生成→进度→播放→波形→走带; 截图或记录产物路径 + 波形可见。
   - **GPU 门禁**: 生成前先 `nvidia-smi` 自检, 仅在显存空闲(无其他真实 compute job、占用低)时启动; 若 GPU 忙则**停下**, 标 waiting 报 leader, 不要抢占。
   - 音乐页(AceStep 需 GPU VAE, ~17s)可只做一次或留手验说明; 至少音效页要真实跑通。
5. 4 项全绿才算完成。

### T7 — 收尾
- commit 到 `cleanup/phase-b`, message: `feat(c4): rebuild views with generation, playback, and waveform`, 末尾加:
  `Co-Authored-By: Claude Opus 4.8 (1M context) <noreply@anthropic.com>`
- `update_task_binding` 标 completed + `report_to_leader` 附: 删除/新增/改动文件清单、是否新增 waveform command 及其签名、build/test 结果、真实生成的 引擎/耗时/显存峰值/WAV 路径、手验说明。
- 若 CC-Panes MCP 报 401(凭据失效), 照常完成代码 + commit, 在终端输出里写清完成摘要, leader 会在其侧补 binding。

## 硬约束
- **Timbre 1.0 身份**: 全用 `timbre-*` 命名, 注释不引旧 phase/P 编号 / 旧项目名。
- **健壮不粗糙**: TypeScript 类型安全(command 返回建 DTO 类型)、错误显式展示、轮询定时器有清理、无 unwrap/any 泛滥。
- **薄 adapter**: 前端只经 `invoke` 调 command, 业务逻辑不在前端重写; 不绕过 application 直接摸文件(除 asset protocol 播放 / 若降级的 WebAudio 解码)。
- **不越界**: 不做 MCP(C5)、不做持久化 / ModelPack 提升(C6)。本批只把 GUI 建起来能真用。
- **不联网**: 依赖已装; 若确需新 npm 包(如无则尽量用现有 `@tauri-apps/api`), 先报 leader, 勿擅自联网 install。
- 任一验证不绿或遇契约冲突, **立即停下报 leader**, 不硬改后端签名。

## 验收(leader 侧独立核对)
- git 看 commit 真实改了前端两页 + 清了旧 demo; App.tsx 大幅重构。
- leader 侧重跑 `cargo build/test --workspace` + `npm run build` 复核绿。
- 检查 asset scope 未开全盘; capabilities 未放松 CSP。
- worker 报告的真实生成证据(WAV 路径存在、波形 command 若有则签名合理)。
