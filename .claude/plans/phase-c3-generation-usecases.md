# Plan C3: 生成用例 + job 生命周期 — Generation Use Cases

> 角色: Codex worker 执行, Claude leader 验收。目标: `timbre-application` 实现生成用例 + job 生命周期 + 参数 schema,把 C1(command 接线)和 C2(引擎 adapter)接成完整「参数→job→引擎→WAV→job 完成」流程,并经 Tauri command 暴露。见 `.claude/design/target-architecture.md`。

## 现状 / 可用资源
- C1: composition root + `get_app_info` command 已通(timbre-desktop/timbre-ipc)。
- C2: `EngineWorkerPort`(crates/infrastructure/engine_worker.rs) 能 spawn AceStep/SA3 worker、传参、收进度/WAV、取消。两 worker 脚本就绪。
- `timbre-application` 有 EditSession 编辑模型;`timbre-domain` 有 Asset/Track/Clip/48kHz frame。
- schemas 有 music/sfx request/result 合同(C0 已 target-only 收敛)。
- job ledger 雏形在旧 tools/jobs(参考,不直接进运行时)。

## 任务
- **T1 参数 DTO + 校验(schemas 对齐)**: 定义音乐(prompt/lyrics/duration/seed/steps/guidance/BPM/key/structure/lm_thinking)与音效(prompt/negative/duration/seed/steps/cfg)的生成参数 DTO,serde + 校验(范围/必填/默认值);对齐 schemas/music、schemas/sfx。**GUI 与 MCP 共用同一 DTO/校验**(决策 D1)。
- **T2 生成用例(timbre-application)**: 实现 use case:
  - `GenerateMusic(params) -> JobId`、`GenerateSfx(params) -> JobId`(异步启动,固定 provider: 音乐→AceStep、音效→SA3;AceStep 用 GPU VAE,见记忆)。
  - `GetJob(JobId) -> JobState`(状态/进度/结果 WAV 路径/错误)。
  - `CancelJob(JobId)`(经 EngineWorkerPort 取消令牌)。
  - 用 C2 的 EngineWorkerPort 驱动引擎;进度回调更新 job 状态。
- **T3 job 生命周期**: 内存 job registry(状态机: Queued→Running→Succeeded/Failed/Cancelled;含进度、结果、错误)。**本批可用进程内内存态**,持久化留 C6。资源约束: 同时只跑一个 GPU job(串行/排队),防 OOM。
- **T4 command 暴露**: `timbre-ipc` 新增 command: `generate_music`/`generate_sfx`(返回 jobId)、`get_job`(查状态)、`cancel_job`;capabilities 授权;都是薄 adapter,转发到 application 用例。
- **T5 验证**: `cargo build --workspace --offline` 绿;application 用例单元测试绿(引擎可 mock EngineWorkerPort,测状态机/校验/取消,不必真跑 GPU);**一个端到端集成测试或示例**用真 SA3(快, 2.7s)跑通「generate_sfx→轮询 get_job→Succeeded→WAV 存在」,证明 command→application→引擎→job 闭环(AceStep 真跑可选, 太慢可只 mock 或标注手验)。前端 build 绿。
- **T6 收尾**: commit 到 `cleanup/phase-b`(`feat(c3): generation use cases and job lifecycle`);`update_task_binding` 完成 + `report_to_leader` 附: 用例/command 契约、job 状态机、SA3 端到端测试结果、遗留项。

## 硬约束
- **Rust 权威逻辑**: 用例逻辑在 timbre-application,command 只转发;为 C5 MCP 复用同一用例留好接口(用例不依赖 Tauri 类型)。
- **Timbre 命名**,注释不引旧 P 编号;健壮(Result/错误分类/校验/无 unwrap 泛滥)。
- **GPU 串行**: 同时最多一个 GPU 生成 job,排队防 OOM;AceStep 用 GPU VAE。
- **不越界**: 不建 MCP server(C5)、不做完整前端 UI(C4)、不做持久化(C6)。本批做「逻辑层生成用例 + job + command 暴露」。
- 真跑 GPU 前 nvidia-smi 确认空闲;长跑后台+轮询;OOM/卡死中断报我。
- 不碰 `.claude/`、`licenses/`、AceStep/SA3 缓存(只读用);产物写 PX-099 或新建 PX-100-c3。
- 任一验证不绿立即停下报 leader。
