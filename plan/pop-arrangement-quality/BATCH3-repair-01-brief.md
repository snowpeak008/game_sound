# Batch 3 Repair-01 任务书：持久化 admission、route 纯投影与 wire camelCase

> 日期：2026-08-10  
> 执行者：原 Batch 3 实现子 Agent（Codex 5.6 Terra，max）  
> 触发：独立复验 01 `FAIL（P0=0，P1=2，P2=1）`  
> 本批只关闭三项 finding；不新增 public route、不更改 Expert LM 默认、不扩 ModelPack v1

## 1. 必读、范围与禁止项

完整重读 Batch 3 原 brief、四份 amendment、实现报告、独立复验 01、Batch 0/1/2 最终合同和 model-runtime separation 权威计划。

允许最小修改：

- `crates/application/src/route_capability.rs`
- `crates/application/src/execution_admission.rs`
- `crates/application/src/route_overview.rs`，仅用于从唯一 dependency snapshot accessor 投影 component evidence，不改变 route 语义
- 为同步 private record 所必需的 `crates/application/src/music_arrangement.rs`
- `crates/infrastructure/src/arrangement_route_resolver.rs` 的 `#[cfg(test)]` 仅可机械改用同一 component-evidence accessor，不改变 production resolver
- `schemas/project/timbre-music-arrangement-extension.v1.schema.json`
- canonical Batch 0/1 fixture、Ajv/schema verifier tests
- route overview 的 `crates/ipc/src/lib.rs`、`crates/mcp-server/src/lib.rs`、`apps/desktop/src/ipc/route-overview.ts`
- 对应 Rust/JS tests 与 `BATCH3-repair-01-implementation-report.md`

禁止：修改公开 v2 request/default、把 `lm_thinking` 改 false、扩 ModelPack v1、从路径/名称反推组件、增加可调用 route、启用 non-none reference、修改 worker/model/audio/material/`outputs/**`/`evidence/**`/`offline-cache/**`、联网或运行模型/GPU/音频。

先把本报告三项独立复现固化为 RED，再改生产代码。

## 2. P1.1：严格 ProjectDocument schema 与真实 Rust record 同形

在 private extension schema 中新增并 require `internal_submission.execution_admission`。至少严格表达：

- admission schema version；
- route assessment 的 route/contract/resolver/request projection；
- 完整六轴 component evidence；
- 可重算的有界 dependency closure 与 fingerprint；
- required/optional components、supported reference scopes、candidate/guarded、blockers/limitations；
- path-free reference snapshot 及 `none`/non-none 条件；
- 所有对象 `additionalProperties:false`、数组/文本/诊断/hash/version 有界。

更新 canonical valid fixture，使其与当前 Rust serializer 的真实结构一致；不要手写一个仅为 Ajv 通过、Rust 不会产生的平行对象。新增：

- 完整正例与 ProjectDocument 嵌套正例；
- 缺 `execution_admission`、unknown field、旧五轴、重复/缺失轴、错误 hash/version/snapshot 条件反例；
- Rust serialize → Ajv schema 交叉验证，以及 schema-valid → Rust raw rehydrate 交叉验证；
- 真实 record 与 fixture 的 required key 集完全一致。

旧 Batch 2 record 缺 admission 必须在 schema 与 Rust 两层都稳定 fail-closed，不静默迁移或伪造 ready。

## 3. P1.2：route assessment 必须是 request＋dependency 的唯一纯投影

不得继续把 assessment 自报的 `status`、evidence、scope 或 64 位字符串当权威。采用一个有界、versioned dependency snapshot，使 validator 能从 request＋snapshot 调用同一纯 resolver 重算完整 expected assessment，并要求逐字段完全一致。

推荐结构：assessment（或 private admission）持有完整 `ArrangementRouteDependencySnapshotV1`；`resolve_arrangement_route_v1` 从它产生 component evidence、required/optional、scopes、candidate/guarded、limitations、blockers、status 与 dependency fingerprint；`validate_against_request` 先验证 snapshot，再重算并 exact compare。不得保留两份可独立篡改的组件事实源。

强制边界：

- resolver 返回后立即完成结构/语义验证，必须在 `is_ready()`、reference path/hash 和任何 durable write 之前；
- `MusicRouteOverviewService` 也必须用同一 validator；畸形 resolver assessment 只能降为现有 unavailable/blocked 视图，不能展示自报 status/evidence；
- Ready 的每个 required component 必须为 `Verified`；
- dependency fingerprint 必须重算，不能只验 lowercase SHA 外形；
- route ID、scope、limitations、blockers、candidate/guarded 与 current matrix 精确一致；
- pre-spawn 继续用 fresh production resolver，并与 durable dependency identity 闭合；旧 snapshot 不能授权。

删除现有“手改当前 ACE route 使 timbre-only reference Ready”的测试权威。当前 production 没有合法 non-none route：

- service 层 non-none 必须在 rights/review 后、media path/hash 前被 current route 阻断；
- path/hash 正例放在 `ReferenceUsePolicy` adapter 的独立测试；
- accepted persistence/outbox tests 只使用 `reference=none`，由 normal trusted test resolver 通过完整 dependency snapshot 调用纯 resolver生成 validator-closed assessment；
- 不新增 bypass flag、环境开关、wire authority 或伪 production route。

必须 RED→GREEN：required evidence 降级、任意 fingerprint、scope/limitation/status/blocker/component 协调篡改、unknown/missing dependency snapshot、旧五轴，以及恶意 resolver 返回畸形 Ready；全部在 media open/read=0、candidate/CAS/dispatcher/engine=0 前拒绝。另保留 100 并发、restart、pre-spawn live mutation 与同 logical job 恢复。

## 4. P2：所有 route overview 嵌套结构显式 camelCase

IPC 与 MCP 不得直接嵌入或 `json!` 序列化 application struct。为 route overview 的嵌套对象建立显式 wire projection，至少覆盖：

- `vocalPerformance.foregroundPriority`；
- render target、advanced controls、key/time signature（即使当前 public matrix 为 null，也要冻结未来输出）；
- component evidence、blocker、limitation；
- 所有顶层和嵌套字段。

Desktop parser 只接受 camelCase；`foreground_priority`、`section_id`、`guidance_milli` 等 snake_case 注入必须拒绝。IPC、MCP 与 Desktop 使用同一完整 golden matrix，分别测试 exact keys、unknown/missing/null 条件和 current seven-profile blocked matrix。不要靠字符串替换或双格式兼容。

## 5. 回归与退出

执行并记录：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-domain --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test -p timbre-mcp-server --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/domain crates/infrastructure crates/ipc crates/mcp-server apps/desktop schemas tests plan/pop-arrangement-quality
```

另以系统 temp 外部 harness 重放三项原 finding、malformed resolver/media-read 计数、Rust↔Ajv 双向交叉、IPC/MCP/Desktop golden、pre-spawn mutation、restart 与 100 并发。列明 GPU ignored、symlink skip 和任何无法运行的边界。

实现完成后写 `BATCH3-repair-01-implementation-report.md` 并停止写入，不自判 PASS；交同一独立审查者第二次只读复验。任一 P0/P1/P2 仍存在则继续返修。
