# SFX Production Platform Batch 5 Independent Review 01

- 审查日期：2026-08-15
- 审查对象：`BATCH5-desktop-mcp-entry-migration-development-plan.md` 所定义的最终实现快照
- 审查方式：独立、只读、离线；未运行模型/GPU、真实音频或 `npm test`，未写 qualification、route、evidence 或项目状态
- 最终结论：**PASS**

## 1. Finding 计数

| 等级 | 数量 |
| --- | ---: |
| P0 | 0 |
| P1 | 0 |
| P2 | 0 |

最终快照未发现阻止 Batch 5 完成的 P0/P1/P2。审查过程中识别出的 public provider identity、固定分母、route schema 闭包、generic SFX job/path/runtime 泄漏、非 blind waveform 旁路及前导空白绝对路径绕过，均已在报告定稿前进入当前树；本报告重新读取并重新运行回归确认这些问题已经关闭，而非将中间快照判为通过。

## 2. 独立核验结果

### 2.1 唯一入口、strict request 与持久化链

- public request 仍是 model-independent `SfxProductionRequestV1`，Rust validation 位于 `crates/application/src/sfx_production.rs:174-291`；ID、2–8 candidate budget、loop、isolated-layer、ambience、human-review 与文本/list 边界均 fail-closed。
- 文本路径检测使用 trimmed value，覆盖带前导空白的 POSIX、drive 与 UNC absolute path：`crates/application/src/sfx_production.rs:319-347`；Desktop 使用相同语义：`apps/desktop/src/sfx-production/contracts.ts:79-117`；MCP schema 的等价 negative lookahead 位于 `crates/mcp-server/src/lib.rs:1613-1693`。
- `SfxProductionEntryService::submit` 仍先验证、闭合 request fingerprint、检查 idempotent replay，再调用 planner 与 durable batch：`crates/application/src/sfx_generation_entry.rs:409-499`。旧 `GenerationService::generate_sfx` 只保留在 application 内部，Desktop/Tauri/MCP production command/tool 未公开该入口。
- IPC 使用 `deny_unknown_fields` 的完整 camelCase DTO 树并显式映射：`crates/ipc/src/lib.rs:83-187`；实际 mutation test 覆盖 unknown/missing/null/casing/nested future/provider controls。MCP decode 与 schema 同样 strict，测试入口位于 `crates/mcp-server/src/lib.rs:2176-2250`。

### 2.2 route overview 与 production composition

- application overview 固定七类、精确顺序、availability/blocker 关系、qualified report ID/hash 绑定以及 `qualificationGranted=false`：`crates/application/src/sfx_generation_entry.rs:288-304,395-404,507-582`。
- production adapter 从冻结 profile 与实时 resolver/`ModelRuntimeInspector` 投影同一真值；missing、unapproved/mismatch、approved match 分别映射为 fail-closed availability，且当前 report binding 如实为 null：`crates/infrastructure/src/sfx_provider_adapter.rs:245-286`。
- 当前 Batch 2 production profile 有意禁止靠 provider profile 自证 `source_development_qualified`，`approved_manifest_sha256` 仍为空；未来 qualification 必须由 Batch 6 的独立 hash-bound authority/ledger overlay 引入。这符合 Batch 5“不写 qualification、不启动 Stage A/B”的明确非目标，不计为本批缺陷。
- Desktop production composition 使用同一 `ModelRuntimeInspector` 实例构造 adapter 与 entry service：`apps/desktop/src-tauri/src/lib.rs:123-160`；invoke handler 仅暴露新 SFX production/overview 命令：`apps/desktop/src-tauri/src/lib.rs:78-112`。
- MCP production composition 注入真实 entry/review/durable services：`crates/mcp-server/src/lib.rs:521-633`；submit/overview/review handlers 位于 `crates/mcp-server/src/lib.rs:789-821`，没有 legacy fallback。

### 2.3 path-free/provider-neutral public projection 与 blind 边界

- receipt 只含 request fingerprint、candidate index/job ID、replay、human-review 与 false qualification；route overview 已删除 provider ID/display name，MCP route schema固定七个 exact `prefixItems` 并闭合 status/report、availability/blocker：`crates/mcp-server/src/lib.rs:1696-1758`。
- generic polling/cancel 对 SFX job 使用专用安全 projection，只返回 opaque job/state/progress、candidate artifact availability、稳定错误码、human-review-required 与 false qualification；context、path/hash、engine/GPU/runtime/model/mastering/error detail 均不返回：IPC `crates/ipc/src/lib.rs:1266-1333`，MCP `crates/mcp-server/src/lib.rs:1097-1126`。
- project generated asset overview 只保留 `assetId`，不再序列化 relative path：`crates/application/src/generation.rs:650-663,1762-1782`；MCP project overview schema 同样 exact：`crates/mcp-server/src/lib.rs:1794-1813`。
- generic waveform 对 SFX job 稳定返回 `SFX_REVIEW_TOKEN_REQUIRED`，因此不能用 receipt 的 candidate index/job ID 绕过 Batch 3 blind package token：IPC `crates/ipc/src/lib.rs:1456-1479`，MCP `crates/mcp-server/src/lib.rs:970-1007`。含私有 path/engine/GPU/runtime/model/error 的行为测试位于 `crates/mcp-server/src/lib.rs:2073-2131`。

### 2.4 Desktop/MCP review truthfulness

- Desktop 提交 gate 只信任 backend availability 与 category `source_development_qualified`：`apps/desktop/src/sfx-production/SfxProductionPanel.tsx:20-37`；当前 profile 因 diagnostic/unapproved 如实禁用提交。成功 receipt 不自动播放、选优或 promotion。
- Desktop technical/human pass rate 都使用 `expectedCandidateCount` 固定分母，并同时显示 observed/expected、runtime failure/cancelled、technical/human counts、awaiting 与 false qualification：`apps/desktop/src/sfx-review/SfxReviewPanel.tsx:119-135`。
- MCP 使用相同固定分母，包含明确的 1/8 = 0.125、0/8、0/0 behavior test：`crates/mcp-server/src/lib.rs:1062-1071,1129-1135,2046-2051`。review list 不返回 blind token、artifact path 或 provider/runtime facts。
- Desktop 实际挂载 production/review panels：`apps/desktop/src/App.tsx:325-331`。Batch 5 Node tests 对 form、Tauri/ACL、MCP schema、route/readiness、blind waveform 与真实分母做 scoped assertions：`tests/js/sfx-entry-migration-batch5.test.mjs:9-105`。

## 3. 独立执行的验证

| 命令 | 结果 |
| --- | --- |
| `cargo test --workspace --locked --offline` | PASS，333 passed，1 个真实 NVIDIA GPU/SA3 E2E 按计划 ignored，所有 doctest PASS |
| `node --test`（Batch 0–5、mastering、Desktop focused 的独立组合） | PASS，57/57 |
| `npm --prefix apps/desktop run build` | PASS，54 modules transformed |
| `npm run check:workspace` | PASS，2 JavaScript workspace manifests |
| `cargo check --workspace --locked --offline` | PASS |
| `cargo fmt --all -- --check` | PASS |
| `git diff --check` | PASS |
| scoped `rg` public-surface/path/provider-control scan | PASS；`generate_sfx` 仅见于 negative assertions，production command/tool 无匹配 |

全量 Rust 的最终成功复跑是在实现者停止并发修改后的稳定快照执行。审查期间曾在中间修订快照遇到一次 IPC rustdoc import 错误和一次 Desktop rustdoc stale-artifact 错误；前者已修复，后者在单独 doctest与最终 full workspace 复跑中均消失，因此不构成最终 finding。

## 4. PX-088 与副作用边界

未运行会重写 PX-088 evidence 的 `npm test`。只读 SHA-256 复核结果与实施报告一致：

- `.project-evidence/tests/PX-088-music-quality-contracts/contracts.json`: `6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`
- `.project-evidence/tests/PX-088-music-quality-contracts/manifest.json`: `e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`

工作区在审查前已有跨 Batch 的大量 dirty/untracked 文件；本 reviewer 未清理、覆盖或归属这些既有改动。除本报告外未写入任何任务文件、合同、schema、fixture、测试、qualification、route、evidence 或 memory。

## 5. 最终判定

Batch 5 当前最终树满足开发计划的唯一公开入口、strict wire parity、provider-neutral/path-free projection、真实 review denominator、blind human-review 边界、production composition 与离线回归门禁。P0/P1/P2 均为 0，故判定 **PASS**。

此 PASS 不授予任何 provider/category qualification，不证明真实模型音质或 release readiness，也不授权启动 Batch 6 Stage A/B。
