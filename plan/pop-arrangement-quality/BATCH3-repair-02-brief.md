# Batch 3 Repair-02 任务书：Desktop nested wire 与 MCP capability oracle

> 日期：2026-08-10  
> 执行者：原 Batch 3 实现 Agent（Codex 5.6 Terra，max）  
> 触发：第二审 `FAIL（P0=0，P1=0，P2=2）`  
> 本批只关闭两个 P2，不改变 production route authority

## 1. 范围与禁止项

完整重读 Batch 3 原 brief、四 amendments、Repair-01 brief/实现/二审报告。

允许修改：

- `apps/desktop/src/ipc/route-overview.ts`
- `tests/js/desktop-model-runtime-status.test.mjs`
- `crates/mcp-server/tests/stdio_protocol.rs`
- 若测试 helper 拆分需要，仅最小修改同一 MCP test 模块内的 test-only constructor/helper
- `BATCH3-repair-02-implementation-report.md`

除非编译机械要求，不得修改 production application/IPC/MCP/Desktop composition。禁止改 public v2 DTO/default、route resolver、ModelPack v1、execution admission、worker/model/audio/material/`outputs/**`/`evidence/**`/`offline-cache/**`；禁止联网或运行模型/GPU/音频。

先固化两个现有复现为 RED，再改实现/测试。

## 2. Desktop 完整 nested camelCase parser

把 wire shape 解析与“当前 public matrix 必须 blocked”的产品语义校验分层。

建立 exact-key、bounded TypeScript 类型与 parser，和 IPC/MCP golden 完全一致：

- `renderTarget: null | { sectionId, role }`
- `vocalPerformance: { presence, delivery, foregroundPriority }`
- `advancedControls: null | { steps, guidanceMilli, bpm, keySignature, timeSignature, lmThinking }`
- `keySignature: null | { tonic, mode }`
- `timeSignature: { numerator, denominator }`

字段枚举、nullable 条件、整数范围、文本长度与 cross-field 条件应复用/镜像冻结的 music v2 contract，不得用宽泛 `Record<string, unknown>` 直接放行。

必须：

- 接受与 IPC/MCP 完整 golden 相同的合法 non-null camelCase；
- 继续接受当前全-null blocked matrix；
- 拒绝 `section_id`、`foreground_priority`、`guidance_milli`、`key_signature`、`time_signature`、`lm_thinking` 等 snake_case；
- 拒绝 unknown/missing、错误 null、浮点/越界、错误 vocal 条件、render target 条件和 nested extra fields；
- 当前七个 public Expert `lm=true`、guarded/section/layer 状态仍必须 blocked；合法 nested shape 绝不能把 future-ready 状态放行。

加入一个三端共享 fixture或逐字节等价 golden：IPC JSON、MCP JSON 与 Desktop parser必须对同一完整 non-null对象达成一致；不要只写正则静态断言。

## 3. MCP accepted-path authority 与 capability overview 分离

`TestRouteResolver` 的 LM verified closure 只能服务 accepted-path execution admission。它不得再注入 `MusicRouteOverviewService` 或任何 capability oracle。

测试组合应显式拆分：

- execution admission：可继续使用 validator-closed test-only LM resolver；
- route overview/capabilities：使用 conservative unavailable overview，或仅 generic runtime verified、LM unverified 的 current-blocked overview resolver；
- production constructor保持真实 `ModelPackArrangementRouteResolver + FilesystemReferenceUsePolicy`，不因测试改动。

更新 capability golden：

- generic `lm=false` substrate若证据存在，只能 `internal_only`；
- 七个 public Expert profile 必须 `blocked && lmThinking=true`；
- 三个 guarded、section、layer继续 blocked；
- 不允许 test-only LM evidence出现在 public capability evidence/fingerprint中；
- accepted-path idempotency/50×8/outbox仍可使用独立 test execution authority且保持通过。

增加静态/运行时断言，证明 test-only resolver没有进入 overview helper、production constructor或 release surface。

## 4. 回归与退出

重跑原 Batch 3/Repair-01 全部命令与外部 harness，至少包括：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-mcp-server --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/desktop-model-runtime-status.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/domain crates/infrastructure crates/ipc crates/mcp-server apps/desktop schemas tests plan/pop-arrangement-quality
```

保留并重跑首审两个 P1 的 Rust↔Ajv/raw、malformed assessment/media=0、pre-spawn/restart/100 并发回归。列出 GPU ignored、symlink skip 和任何环境限制。

实现完成后写 `BATCH3-repair-02-implementation-report.md`，停止写入、不自判 PASS；交同一审查者第三次只读复验。任一 P0/P1/P2 存在则继续返修。

