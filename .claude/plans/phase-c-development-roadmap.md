# Timbre 1.0 开发路线图 — Phase C (C1–C6)

> Leader 总纲。目标: 把清场后的空壳骨架建成真正的 Timbre 1.0 —— 文本→音乐(AceStep)/音效(SA3)、GUI+MCP 双入口共用一套 Rust 逻辑、带真实播放/波形/参数。架构依据: `.claude/design/target-architecture.md`。

## 贯穿原则(每批都遵守)
1. **Timbre 1.0 身份**: 全新命名 `timbre-*`,注释不引旧 phase/P 编号,不留旧项目关联。
2. **Rust 权威逻辑**: 运行时逻辑收敛在 `timbre-application`;GUI(Tauri command)与 MCP 都是薄 adapter,共用同一 use case,零重复。
3. **健壮不粗糙**: 类型安全 DTO、显式错误处理(Result/thiserror)、无 unwrap 泛滥、边界校验;不是 demo 级糊弄。
4. **执行分工**: 每批 leader 写详细 plan → Codex worker 执行 → leader 验收 → 进下一批。串行 C1→C6。
5. **验证 gate**: 每批 `cargo check/build --workspace` 绿 + 相关测试绿,不绿不进下一批。
6. **分支**: 继续在 `cleanup/phase-b`(整条清理+重建线),全部完成后统一并回 main 供用户审查。

## 批次分解

### C1 — 骨架接线(composition root + 首个 command)
- **目标**: 打通「GUI → Tauri command → application → 返回」最小闭环,确立 Rust 权威逻辑落地。
- **关键**: `timbre-desktop` 装配 application/infrastructure(AppState/manage);`timbre-ipc` 出第一个真 `#[tauri::command]`(调 application,非硬编码);capabilities 授权;前端 invoke 冒烟。
- **验收**: workspace build 绿;command 单元/集成测试绿;前端 build 绿 + invoke 冒烟证明连通。
- **产出**: 三层第一次连通的可验证骨架。

### C2 — 引擎 worker(AceStep + SA3 sidecar)
- **目标**: `workers/music`(AceStep)、`workers/sfx`(SA3)填真实推理脚本 + `timbre-infrastructure` worker adapter,命令行/测试能真生成一次音乐和一次音效。
- **关键**: 以 `tools/music/run_acestep_v4.py`、PX-097 `run_sa3_px097.py` 为参考,收敛成稳定 worker 接口(收 job 参数→出 WAV+进度+错误,支持取消);Rust adapter 经 worker protocol + Job Object 驱动 Python;契约用 schemas 定(48kHz)。
- **验收**: 后台触发一次 AceStep 出 WAV、一次 SA3 出 WAV(48k 格式合约);OOM/取消路径有处理;不接 UI。
- **依赖**: 引擎脚本相对独立,可在 C1 后立即开始。

### C3 — 生成用例 + job 生命周期
- **目标**: `timbre-application` 实现 GenerateMusic/GenerateSfx/GetJob/CancelJob 用例 + job ledger 运行时装配 + 参数 schema(target-only,固定 AceStep/SA3)。
- **关键**: 参数校验+默认值、生成草稿、job 状态机、进度/取消、结果 promotion;provider 固定(音乐→AceStep、音效→SA3)。
- **验收**: 经 command(或测试)完整跑通「参数→job→引擎→WAV→job 完成」,状态可查。

### C4 — View 重建(两功能页 + 播放/波形/参数)
- **目标**: 清空前端 demo,建音乐/音效两功能页: 参数面板(AceStep: prompt/lyrics/duration/seed/steps/guidance/BPM/key/LM-thinking; SA3: prompt/negative/duration/seed/steps/CFG)、生成+取消、进度、真实 WAV 播放(asset: protocol)、波形(canvas+peak command)、走带(seek/loop 绑真实 buffer)。
- **关键**: 复用 transport view-model 与 `planWaveformViewport`;删 procedural 合成与 dialogue;只经 invoke 调 command。
- **验收**: GUI 能输入参数→生成→听到真实产物→看到波形→走带可用。

### C5 — MCP server(第二入口)
- **目标**: 新增 `timbre-mcp` crate,stdio MCP server,tools/list 暴露 generate_music/generate_sfx/get_job/cancel/get_waveform 等,tools/call 转同一 application 用例。
- **关键**: 选 Rust MCP SDK;与 GUI 共享同一 application/infrastructure 装配;外部 AI 可驱动生成,结果与 GUI 路径一致。
- **验收**: MCP client(或测试)tools/call 走完全相同用例生成成功;双入口一致性验证。

### C6 — 数据闭合
- **目标**: ProjectDocument 运行时持久化生成草稿/结果、SA3 从 staging 提升为正式 ModelPack(registry/lease/promotion)、peak/preview 缓存收口、GUI/MCP 读同一状态投影。
- **验收**: 重启后草稿/结果可恢复;ModelPack 闭合;无重复实现分歧(Rust 权威 repository)。

## 已知遗留待办(不阻塞主线,择机处理)
- 2 个 JS 测试失败(引用 B 阶段删除的工具模块)——C 阶段某批顺带修或删。
- 本机 Node 24.15.0 vs 锁定 24.18.0——正式开发前对齐,避免 engine 门禁反复。

## 完成定义(C 阶段 Done)
Timbre 1.0 能: 文本→音乐/音效两功能均出真实产物;GUI 可生成/调参/播放/看波形/走带;MCP 外部 AI 可驱动同一逻辑;数据可持久化恢复;全程 Timbre 命名、健壮、无旧关联。届时并回 main 供用户审查。
