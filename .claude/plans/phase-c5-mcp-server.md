# Plan C5: MCP Server — 第二入口(stdio)

> 角色: **Codex worker 执行, Claude leader 验收**。目标: 新增 `crates/mcp-server`(stdio MCP), 暴露与 GUI **完全相同**的一批用例, 让外部 AI 经 `tools/call` 驱动生成, 结果与 GUI 路径一致。架构依据 `.claude/design/target-architecture.md`(D1: GUI 与 MCP 同一 application service, 零重复; §2 双入口 adapter 都是薄层)。

## Leader 已定的关键决策(照此执行, 不要另选)
1. **形态**: 新增独立 crate `crates/mcp-server`, 出一个 bin(stdio server)。加入 workspace members。不做成 desktop 子命令(独立 crate 更干净、可单独 cargo test)。
2. **传输/协议 = 手写极简 stdio JSON-RPC 2.0**(newline-delimited JSON, 逐行读 stdin / 写 stdout)。**不引入 rmcp / 任何 MCP SDK**——Cargo.lock 现无这些, 引入需联网, 违反离线硬约束。MCP stdio 本质就是 JSON-RPC 2.0, 用**已在依赖里的 `serde` / `serde_json`** 手写足够, 且契合"adapter 薄层"。实现 MCP 最小子集: `initialize`、`tools/list`、`tools/call`(外加 `notifications/initialized` 收下即可)。若你判断必须用外部 SDK 才可行, **先停下报 leader**(这是允许停的情形之一)。
3. **复用同一组装**: MCP bin 用与 desktop composition root **相同**方式组装 service(见 `apps/desktop/src-tauri/src/lib.rs`):
   - `engine = Arc::new(PythonGenerationEngineAdapter::new(PythonGenerationEngineConfig::from_repository_root(&repo_root)))`
   - `GenerationService::new(engine, output_dir)`
   - `WaveformService::new(Arc::new(PcmWavPeakReader))`
   - `AppService::new()`
   - **output_dir 必须与 desktop 对齐** = `$APPLOCALDATA/com.timbre.desktop/generated`(desktop 用 tauri app_local_data_dir; MCP 无 app handle, 用等价方式定位同一目录, 如 `dirs`/env/已知路径), 保证 GUI 与 MCP 产物**同源同目录**(架构 §3.6 双入口结果一致)。若定位该目录需要新依赖且离线不可得, 停下报 leader。

## 要暴露的 tools(与 GUI command 一一对应, 复用 C1–C4 契约, 不改后端签名)
`generate_music`、`generate_sfx`、`get_job`、`cancel_job`、`get_app_info`、`get_waveform_peaks`。
- 每个 tool 的 `inputSchema` 反映对应 application DTO 的字段(camelCase, 与 `MusicGenerationParams`/`SfxGenerationParams`/`JobId`/`get_waveform_peaks(jobId,buckets)` 一致)。
- `tools/call`: 按 tool 名反序列化 arguments → 调**同一** application 用例(`GenerationService`/`AppService`/`WaveformService`)→ 结果序列化回 JSON-RPC result(MCP tool result content, 建议 `content: [{type:"text", text: <json>}]` 或结构化)。
- **错误映射**: application 的 `GenerationError` 等 → tool result `isError: true` + code/message(不要 panic, 不要吞错)。协议级错误(未知 method / 解析失败)→ JSON-RPC error 对象。

## 任务
- **T1**: 建 `crates/mcp-server`(Cargo.toml + src/main.rs 或 lib+bin), 加入 workspace `members`。依赖仅用**已在 workspace 的**: `timbre-application`、`timbre-infrastructure`(engine/peak reader)、`serde`、`serde_json`(+ 定位输出目录所需, 若离线可得)。**不加 rmcp / 联网依赖**。
- **T2**: 组装 composition root(同 desktop, 见上决策 3)。抽一个 `run(stdin, stdout)` 便于测试。
- **T3**: 实现 JSON-RPC 2.0 stdio loop: 读一行 → 解析 → 分派 `initialize`/`tools/list`/`tools/call`/`notifications/initialized` → 写一行响应。`initialize` 返回 server info + capabilities(tools)。`tools/list` 返回上面 6 个 tool 的 name/description/inputSchema。
- **T4**: `tools/call` 分派到 6 个用例, DTO 转换 + 错误映射如上。provider 固定(音乐 AceStep / 音效 SA3), 不暴露 provider 选择。
- **T5 验证 gate**(不绿不提交):
  1. `cargo build --workspace --offline` 绿。
  2. `cargo test --workspace --offline` 绿, **含 mcp-server 集成测试**: 用内存/管道喂 JSON-RPC 帧, 断言 (a) `initialize` 握手 OK; (b) `tools/list` 含 6 个 tool 且 inputSchema 合理; (c) 一次 `tools/call generate_sfx`(用 mock engine 或 stub, 避免测试强依赖 GPU)证明**转发到同一 application 用例**并回合法 result; (d) 一个错误用例(如非法参数)映射成 isError。
  3. 前端 `npm run build` 绿(C5 不动前端, 但确保没连带破坏)。
  4. **可选真实手验**(GPU 空闲时): 手动用 JSON-RPC 帧调 `tools/call generate_sfx` 真跑一次 SA3 出 WAV, 证明 MCP 入口端到端可用、产物落在与 GUI 同一 generated 目录。GPU 忙则跳过并说明, 不抢占。
- **T6 收尾**: commit 到 `cleanup/phase-b`, message `feat(c5): stdio mcp server exposing generation use cases`, 末尾加:
  `Co-Authored-By: Claude Opus 4.8 (1M context) <noreply@anthropic.com>`
  `update_task_binding` 标 completed + `report_to_leader`(401 或 leader 未找到就把完成摘要打印到终端): 新增文件、tools 列表、build/test 结果、双入口一致性说明、真实手验(若做)。

## 授权(避免来回拉锯)
**授权你自主修复所有你在 C5 引入的琐碎不一致**(缺失 feature、import、workspace members、类型/lint 小错等), 一路修到全部 gate 绿, 不要每修一个就停。只有这三种才停下报 leader:
(a) 需要改动 C1–C4 后端 command 签名 / DTO 契约;
(b) 需要联网安装依赖 / 必须用外部 MCP SDK 才可行;
(c) 真实设计冲突, 或 GPU 忙无法做(可选的)真实手验。

## 硬约束
- **离线**: 不加 rmcp / 任何需联网 fetch 的依赖; 手写 JSON-RPC。若确需新依赖, 先报 leader。
- **Timbre 1.0 身份**: 全用 `timbre-*` 命名, 注释不引旧 phase/P 编号 / 旧项目名。
- **薄 adapter · Rust 权威**: MCP 层只做协议 ↔ 用例转换, 零业务; 不复制 GUI 已有逻辑, 调同一 application service。
- **不越界**: 不做 C6 持久化 / ModelPack promotion; 不改 C1–C4 后端签名; 不动前端功能。
- **不碰** `.project-evidence/`、`.claude/`、`licenses/`、模型缓存。
- 任一 gate 不绿或遇上述停止情形, 立即停下贴完整错误, 不硬改契约、不强行提交。

## 验收(leader 侧独立核对)
- git 看 commit 真新增 `crates/mcp-server` + workspace members 更新, 未动 C1–C4 后端签名。
- leader 侧重跑 `cargo build/test --workspace --offline` 复核绿, 确认 mcp 集成测试真断言了 tools/list + tools/call 转发。
- 确认**无 rmcp / 联网依赖**混入 Cargo.lock(grep 校验)。
- 双入口一致性: MCP `generate_sfx` 与 GUI 走同一 `GenerationService::generate_sfx`。
