# SFX Production Platform Batch 2 — Independent Review 02

- 审查日期：2026-08-15
- 审查类型：Review 01 同一 reviewer 的只读复验
- 复验范围：Review 01 的 2 个 P1、3 个 P2及其回归影响，并抽查 Batch 2 退出条件
- 结论：**FAIL**
- 计数：**P0 = 0，P1 = 0，P2 = 1**
- Gate：Batch 2 尚未通过；不得启动 Batch 3

## 1. 总结

Review 01 的两个 P1 已修复：生产 profile 不再把模型权重 SHA 冒充 manifest SHA，`approved_manifest_sha256=null` 会在真实 resolver inspection 后如实 fail-closed；test-only tiny ModelPack 会经过真实 `ModelRuntimeInspector`、trust catalog、manifest signature、runtime binding 与 payload hash 检查，并在 payload tamper 后的下一次 plan 中阻断。loop/non-loop 与 short/structured 的 worker-facing caption 也已携带明确 continuity 和 space 语义。

Review 01 的 negative runtime-spy 和 category-routes schema 缺陷也已修复。但原 spatial translation P2 只修到了 short/structured：`isolated_layer` 仍没有把 perspective/space 写入 provider-facing caption，而共享 translation 仍对它声明两者已经写入。因此本轮仍有 1 个 P2，不能 PASS。

## 2. P0

无。

## 3. P1

无。Review 01 的两个 P1 均已关闭。

### 已关闭 P1-01：model artifact / approved manifest identity

- production profile 已把 `model_artifact_sha256` 与 required-null `approved_manifest_sha256` 分开：`schemas/sfx/profiles/stable-audio-3-small-sfx-planning-profile.v1.json:10-14`；schema 同样要求两字段且当前 approval 只能为 `null`：`schemas/sfx/sfx-provider-planning-profile.v1.schema.json:31-45`。
- production validator 固定已知 artifact hash 并拒绝虚构 manifest pin：`crates/infrastructure/src/sfx_provider_adapter.rs:445-453`。
- 每次 plan 先调用 resolver，再因 production approval 为 null 返回 stable unavailable：`crates/infrastructure/src/sfx_provider_adapter.rs:95-128`。
- tiny fixture 构造真实 payload、runtime binding、manifest、signature 和 trust catalog：`crates/infrastructure/src/sfx_provider_adapter.rs:836-999`；测试证明 artifact SHA 与 manifest SHA 不同、连续两次 inspection-backed plan 一致，并在 model payload tamper 后下一次 plan 阻断：`crates/infrastructure/src/sfx_provider_adapter.rs:1046-1086`。
- test-only profile authority 保持私有；production constructor 仍只读取 compile-time profile。

### 已关闭 P1-02：loop continuity provider-facing 语义

- compiler 为 loop 写入 `continuous seamless loop`，为非 loop 写入 `bounded non-loop event`，并在 short/structured 实际 caption 中使用：`crates/infrastructure/src/sfx_provider_adapter.rs:507-542`。
- translation 的 provider value 与实际文案相符：`crates/infrastructure/src/sfx_provider_adapter.rs:617-632`。
- inspector-backed test 同时核对 loop/non-loop 的实际 `compiled_positive_text`，不是只比较 seed/hash：`crates/infrastructure/src/sfx_provider_adapter.rs:1088-1137`。

## 4. P2

### P2-01：`isolated_layer` 的 spatial translation 仍虚报 provider-facing caption

**Review 01 P2-01 的残余 Batch 2 缺陷。**

证据：

- `isolated_layer` compiler 只拼接 layer role、source/action、material、temporal shape、continuity 与 recording character，没有拼接 `segments.perspective` 或 `segments.space`：`crates/infrastructure/src/sfx_provider_adapter.rs:543-556`。
- `compile_translations()` 不接收 strategy，对所有候选统一写入 `perspective and space explicitly carried in the provider-facing positive caption`，状态为 `Preserved`：`crates/infrastructure/src/sfx_provider_adapter.rs:567-615`。
- 新 spatial/loop test 只生成两个 full-event 候选（short + structured）并检查 space：`crates/infrastructure/src/sfx_provider_adapter.rs:1088-1108`。
- isolated-layer test 只断言 strategy 与 `not a finished effect`，没有核对 perspective/space 或 translation 真值：`crates/infrastructure/src/sfx_provider_adapter.rs:1170-1181`。

影响：

- isolated-layer durable PromptPlan 会声称 spatial facts 已经进入模型实际 caption，worker 实际收到的 positive prompt 却没有这些字段。
- 这仍违反 Review 01 对“共享 translation 不得虚报”的修复要求，也会污染后续 layer-level QA/归因记录。

必须修复：

- 二选一：把 perspective/space 确定性加入 isolated-layer provider-facing caption；或让 translation strategy-aware，并对 isolated-layer 如实记录未进入 caption的状态/原因。
- 增加 isolated-layer golden，同时断言实际 `compiled_positive_text` 与 spatial translation 完全一致。

## 5. 已关闭的 Review 01 P2

### negative `None` runtime spy：已关闭

- Node 测试解析 `workers/sfx/worker.py` 的真实 AST，抽取唯一 `wrapper.generate(...)` call expression，实际执行该表达式并由 spy 观察空 legacy negative 变为 `None`；同时证明非空值不会被无条件吞掉：`tests/js/sfx-provider-adapter-batch2.test.mjs:51-106`。
- 该测试不导入模型、torch、GPU 或音频栈，不是单纯 regex。

### ordered unique category routes：已关闭

- schema 使用恰好 7 个 `prefixItems` 和 `items:false` 固定 ui/action/skill/weapon/impact/foley/ambience 顺序：`schemas/sfx/sfx-provider-planning-profile.v1.schema.json:112-125`、`138-155`。
- Node matrix 拒绝 duplicate、missing、reordered、null、numeric 和 unknown route：`tests/js/sfx-provider-adapter-batch2.test.mjs:129-145`。
- Rust `validate_common()` 保持相同固定顺序和 route status 语义：`crates/infrastructure/src/sfx_provider_adapter.rs:366-418`。

## 6. 退出条件抽查

通过：

- production profile 现在没有已批准 release manifest，真实 resolver 即使返回外部 pack 也不会被误授权；source-development legacy 仍不能冒充 external pack。
- real inspector fixture 检查 manifest/signature/trust/runtime binding/payload，且每次 plan 重检；tamper 回归通过。
- artifact、manifest、runtime/profile canonical identity 在 test composition 中相互独立并确定性闭合；production canonical profile SHA 为 `04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2`。
- short/structured 的 loop、non-loop 与 space provider-facing text 真实；仅 isolated-layer 仍受本报告 P2 阻断。
- negative plan 为 null，legacy projection 为空字符串，实际 Python generate-call AST boundary 观察为 `None`。
- 七类 route 恰好各一次且均 diagnostic-only/null evidence；inspector-backed EntryService 在 ledger/dispatcher 前返回 route-unqualified，ProjectDocument 不含 `timbre.generation`，engine calls=0。
- 50 个 inspector-backed 并发计划逐字节稳定；seed、8 steps、CFG milli 1000 与无 fallback 边界保持通过。
- 未发现 Desktop/IPC/MCP、worker implementation、audio、qualification 或 provider fallback 的 Batch 2 越界改动。

## 7. 独立复跑命令

通过：

- `cargo fmt --all -- --check`
- `cargo check --workspace --locked --offline`
- `cargo test -p timbre-application --locked --offline`：110 unit + 7 route + 9 SFX entry，全部通过
- `cargo test -p timbre-infrastructure --locked --offline`：113 unit + 4 concurrency + 4 restart + 2 adapter integration，全部通过；1 个 SA3 GPU E2E ignored
- `cargo test --workspace --locked --offline`：295 passed，1 ignored，0 failed
- `cargo test -p timbre-infrastructure sfx_provider_adapter --locked --offline`：8 adapter module tests passed
- `cargo test -p timbre-infrastructure --test sfx_provider_adapter --locked --offline`：2 integration tests passed
- `node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs`：15 passed，0 failed
- `npm.cmd run check:workspace`
- `npm.cmd run build --workspace apps/desktop`

未重跑 `npm.cmd test`，因为任务明确禁止 evidence 写入，而该命令的既有 PX-090 测试会重写 PX-088 evidence。实现报告的新计数为 `332 passed / 1 skipped / 0 failed`，与新增 1 个 Node test 的增量相符；本 reviewer 不把未独立重跑包装成独立验证。

PX-088 当前只读 hash 与实现报告记录一致：

- `contracts.json`: `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`
- `manifest.json`: `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`

实现报告保留了首次运行无 before hash、修复后 rerun 才有 before/after byte-identical 证据的区别，没有回填不支持的历史断言。当前文件 hash 能独立核对 after 值；本 reviewer 未改写 evidence。

## 8. 安全与 Gate

- 本轮未联网、未读取 credential、未运行模型/GPU、未生成/修改音频、未下载、未写 ModelPack/cache/evidence、未清理共享 dirty tree。
- 唯一新增文件是本 Review 02 报告。
- 因仍有 **P2 = 1**，Review 02 结论为 **FAIL**。修复并复验至 P0/P1/P2 全为 0 前，Batch 3 不得启动。
