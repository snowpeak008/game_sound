# Batch 3 Repair-01 实现报告：持久化 admission、route 纯投影与 camelCase wire

日期：2026-08-10  
执行者：原 Batch 3 实现 Agent  
状态：已完成实现与规定回归；**不作自我 PASS 判定，等待同一独立审查者只读复验。**

## 1. 范围与边界

本次只修复 Repair-01 指定的三项 finding，并保留 Batch 3 的冻结语义：生产公开 Expert 的七个 profile 仍因 `lm_thinking=true` 且 LM component 没有可信 metadata 而全部 blocked；内部 generic `lm_thinking=false + AceSingleMixRuntime` 只是纯 resolver 的 future/test contract 分支，未被 public wire、Desktop 或 MCP 宣传为可调用 route。未修改 public v2 request/default、未扩展 ModelPack v1、未从路径或名称反推 component、未新增 non-none reference route。

共享 worktree 原本已有大量 dirty/untracked 内容；本次未 reset、删除或覆盖它们，也未读取或修改 `outputs/**`、`evidence/**`、`offline-cache/**`、`workers/**`。

## 2. RED → GREEN 闭环

| Repair finding | 初始 RED | 落地后的 GREEN |
| --- | --- | --- |
| P1.1 durable admission schema/record | Node/Ajv fixture 将 `execution_admission` 视为 unknown；旧 private record 可以缺失该字段。 | strict schema 要求完整 admission；真实 Rust serializer 的 ProjectDocument 经过 Ajv 后再 raw rehydrate，且旧缺字段 raw record fail-closed。 |
| P1.2 可伪造 route assessment | 可协调篡改 assessment 的 status/evidence/fingerprint，使 timbre-only fixture 自报 Ready。 | assessment 仅持有 versioned dependency snapshot；同一 pure resolver 逐字段重算 expected assessment。篡改 required evidence、fingerprint、scope、candidate/guarded、blocker、limitation、status 或旧五轴都会失败。 |
| P2 nested snake_case wire | Desktop parser 接受 application 的 snake_case nested field；IPC/MCP 直接嵌入 application struct。 | IPC、MCP 显式 projection；Desktop 只接受 nested camelCase。future non-null golden 和 snake-case injection negatives 均通过。 |

## 3. 实现内容

### 3.1 Strict durable `execution_admission`

- `schemas/project/timbre-music-arrangement-extension.v1.schema.json` 将 `internal_submission.execution_admission` 设为 required，并定义带边界的 admission version、route assessment、完整六轴 evidence、dependency snapshot/fingerprint、candidate/guarded、blocker/limitation，以及 path-free `none`/non-none reference snapshot 条件；相关 object 均为 `additionalProperties: false`。
- Rust 私有 record/rehydrate 同步要求该字段。schema fixture 由当前 Rust pure projection 的实际结构与 canonical SHA-256 生成/验证，而非单独手写的 Ajv-only parallel object。
- 补充实际 Rust serialize → Ajv validate → raw rehydrate 交叉测试、fixture exact key-set、unknown/missing/old-five-axis/重复或缺失轴、错误 hash/version/reference snapshot 反例。

### 3.2 唯一 dependency snapshot 与预提交/预派发验证

- `ArrangementRouteAssessmentV1` 删除可独立篡改的 component-evidence 事实源，保留私有 `ArrangementRouteDependencySnapshotV1`；`component_evidence()` 只是该 snapshot 的 accessor。
- `validate_against_request` 先验证 request/snapshot，再调用 `resolve_arrangement_route_v1` 得到完整 expected assessment 并 exact compare，覆盖 route ID、contract/resolver version、components、scopes、candidate/guarded、diagnostics、status 和 dependency fingerprint。
- 修正 component wire 枚举的明确 serde 名为 `ace_lm_1_7b`，与冻结 schema/UI contract 对齐，未从目录或路径推断 variant。
- `admit_pre_submit` 在 `is_ready()`、reference media/path/hash 及任何 durable write 之前验证 resolver 返回；不一致 assessment 降为 typed unavailable。pre-spawn 仍用 fresh trusted resolver 重检，并与 durable snapshot/fingerprint 闭合；live mutation 时 worker spawn/second dispatch 为零，恢复沿既有 same logical job 语义进行。
- `MusicRouteOverviewService` 使用同一 validator；malformed resolver assessment 只投影为既有 unavailable/blocked view，不展示自报 ready/evidence。overview component evidence 从唯一 snapshot accessor 投影。

### 3.3 Reference 与测试 authority

- 当前 production 没有合法 non-none route；route blocked 时不会读取 reference media。`reference=none` 仍持久化 canonical snapshot，且不触碰 reference policy。
- 删除旧的 timbre-only Ready 权威。正常 test composition 仅注入完整、validator-closed 的 test-only verified LM snapshot；生产 Desktop/MCP 构造仍固定真实 resolver/policy，wire 不能选择 authority 或注入 snapshot。
- `MalformedReadyRouteResolver` 仅保留为明确的负向攻击测试，验证被拒绝时 media read、ProjectDocument/CAS 写入与 dispatcher/worker 均为零；它不进入 production composition。
- infrastructure 中仅两处 `#[cfg(test)]` 读取机械改为 `component_evidence()` accessor；没有改变 production resolver、evidence 语义或 infrastructure 其他逻辑。

### 3.4 IPC / MCP / Desktop nested camelCase

- IPC 创建显式 DTO/manual mapping，覆盖 render target、vocal performance、advanced controls、key/time signature、component evidence、blocker 和 limitation。
- MCP 使用等价显式 JSON projection；不再以 application struct 直接嵌入 `json!`。
- Desktop parser 仅认可 `foregroundPriority` 等 camelCase nested keys；拒绝 `foreground_priority`、`section_id`、`guidance_milli` 注入。IPC/MCP/Desktop 都有 exact-key golden，当前七 profile blocked matrix 保持冻结。

## 4. 修改文件

- `crates/application/src/route_capability.rs`
- `crates/application/src/execution_admission.rs`
- `crates/application/src/music_arrangement.rs`
- `crates/application/src/route_overview.rs`
- `crates/application/tests/route_capability_contract.rs`
- `crates/infrastructure/src/arrangement_route_resolver.rs`（仅授权的两个 `#[cfg(test)]` accessor 适配）
- `crates/ipc/src/lib.rs`
- `crates/mcp-server/src/lib.rs`
- `crates/mcp-server/tests/stdio_protocol.rs`
- `apps/desktop/src/ipc/route-overview.ts`
- `schemas/project/timbre-music-arrangement-extension.v1.schema.json`
- `tests/js/pop-arrangement-contracts-batch0.test.mjs`
- `tests/js/desktop-model-runtime-status.test.mjs`
- 本报告

## 5. 验证记录

以下命令均在本地离线 workspace 执行并通过：

```text
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-domain --locked --offline                 # 13 passed
cargo test -p timbre-application --locked --offline            # 107 + 7 passed
cargo test -p timbre-infrastructure --locked --offline         # 104 + 4 + 4 passed
cargo test -p timbre-ipc --locked --offline                     # 12 passed
cargo test -p timbre-mcp-server --locked --offline              # 4 + 15 passed
cargo test --workspace --locked --offline                       # passed
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs  # 23 passed
npm.cmd run check:workspace                                     # passed
npm.cmd test                                                     # 309 passed, 1 skipped
npm.cmd run build --workspace apps/desktop                       # passed
git diff --check -- crates/application crates/domain crates/infrastructure crates/ipc crates/mcp-server apps/desktop schemas tests plan/pop-arrangement-quality
```

另做了 scoped untracked/tracked trailing-whitespace 与 route-authority source audit；未发现 `permits_timbre_only`、旧 reference test helper、`bypass`/`skip_admission` 或 `AceSingleMixTurbo` 反推路径。

系统 temp 外部 harness：`C:\Users\admin\AppData\Local\Temp\timbre-batch3-repair01-harness-20260810\run-repair01-harness.ps1` 已重跑并输出 `HARNESS: PASS`。它覆盖 pure-projection tamper、canonical Rust fixture fingerprints、malformed resolver 的 media/persist/dispatch=0、Rust→Ajv→raw、pre-spawn fingerprint mutation、restart same logical job、100 并发恢复、IPC/MCP nested camelCase golden、MCP observed matrix、Ajv fixture matrix 与 Desktop matrix。该 harness 不在仓库或产品数据根，保留供复验。

环境/合同边界：GPU SA3 E2E 在 infrastructure suite 中按要求 `ignored`；`npm.cmd test` 中一项既有 symlink fixture 因 Windows `EPERM` 被 `skipped`。没有联网；未启动真实 ModelPack/ACE/sfizz/worker/GPU/FFmpeg 或真实音频处理。

## 6. 交接

本报告之后停止写入。请由同一独立审查者按 Repair-01 brief 对上述边界、source authority、schema/raw 交叉和 external harness 作第二次只读复验；本实现者不对结果作 PASS 裁决。
