# SFX Production Platform Batch 2 — Independent Review 01

- 审查日期：2026-08-15
- 审查类型：不同 agent、只读、对抗性审查
- 审查对象：`BATCH2-provider-adapter-development-plan.md`、实现报告与当前 Batch 2 scoped worktree
- 结论：**FAIL**
- 计数：**P0 = 0，P1 = 2，P2 = 4**
- Gate：Batch 2 尚未通过独立审查；不得启动 Batch 3

## 1. 结论摘要

实现的基础骨架是成立的：adapter 实现了既有 planning port，每次规划都会调用 SoundEffects resolver；公共 capability/path-free error 未泄露 resolver 路径；七类 route 全部保持 `diagnostic_only` 且 qualification evidence 为 `null`；候选数、seed、steps/CFG、三种 Prompt strategy、并发稳定性和真实 EntryService 的 ledger/dispatcher 零副作用测试均能通过。

但当前生产 profile 把旧 oracle 的**模型权重 SHA-256**重新命名成了**ModelPack manifest SHA-256**，而真实 inspector 输出的是 `modelpack.json` 原始字节哈希。这个 identity 不能与真实 resolver 闭合，现有测试只用 fake resolver 注入同一个错误常量，从而掩盖了生产 adapter 无法被合法 ModelPack 解锁的问题。另外，loop continuity 被记录为“已显式翻译”，但没有进入任何 worker 可消费的 Prompt/runtime 控制。两项均阻断 Batch 2 通过。另有 short spatial 真值、negative runtime spy、Rust/Ajv parity 以及禁止 evidence 写入四项 P2。

## 2. P0

无。

## 3. P1

### P1-01：把模型权重 SHA 当作 manifest closure SHA，真实 ModelRuntimeInspector 闭包无法成立

**Batch 2 缺陷。**

证据：

- 旧迁移 oracle 明确把 `ed9c...f515` 命名为 `model_sha256`：`tools/sfx/sa3-target.mjs:21-31`；worker 也命名为 `MODEL_SHA256`：`workers/sfx/worker.py:48-52`。
- 新 profile 却把同一值写进 `verified_manifest_sha256`：`schemas/sfx/profiles/stable-audio-3-small-sfx-planning-profile.v1.json:10-13`。
- 新 Node 测试不是独立交叉核对，而是明确断言 `verified_manifest_sha256 === model_sha256`：`tests/js/sfx-provider-adapter-batch2.test.mjs:27-35`。
- 真实 ModelPack inspector 的 manifest identity 是 `SHA-256(modelpack.json 原始字节)`：`crates/infrastructure/src/model_pack.rs:515-517`，随后存入 `VerifiedModelPackDirectory.manifest_sha256`：`crates/infrastructure/src/model_pack.rs:576-581`，并由 resolver 投影为 `verified_pack_manifest_sha256`：`crates/infrastructure/src/model_runtime.rs:716-720`。
- adapter 强制 resolver 的该 manifest hash 等于 profile 中误标的模型 hash：`crates/infrastructure/src/sfx_provider_adapter.rs:97-111`。
- integration test 使用 `StaticResolver` 直接伪造 `verified_pack_manifest_sha256 = ed9c...f515`，没有构造并经过真实 `ModelRuntimeInspector` 验证的 ModelPack：`crates/infrastructure/tests/sfx_provider_adapter.rs:33-65`。

影响：

- 合法 release/test ModelPack 的 manifest hash 是其 manifest 字节的哈希，不会因为其某个 `model.safetensors` 的哈希为 `ed9c...f515` 就等于该值。
- 因此生产 adapter 会对真实 inspector 输出稳定返回 `SFX_PROVIDER_UNAVAILABLE`。实现报告“直到 real external pack matches the frozen ... manifest closure”的表述实际要求制造一个 manifest SHA-256 预像等于既有模型文件哈希，不能作为可执行发布方案。
- fake resolver 通过测试不能证明计划第 5.2、6.1、6.6、11 节要求的真实 inspector/resolver identity closure。

必须修复：

1. 分离 `model_artifact_sha256` 与 `verified_manifest_sha256` 语义，禁止继续把旧 `model_sha256` 复制到 manifest 字段。
2. 生产 pin 若当前尚无 release manifest，就必须如实表达“尚无已批准 manifest identity”并 fail-closed，不能伪造 closure；准备真实 release pin 时再记录实际 manifest hash。
3. 增加一个经过真实 `ModelRuntimeInspector`、manifest/signature/trust catalog、runtime binding 和 payload hash 检查的 tiny external ModelPack fixture；adapter 必须直接消费该 resolver 结果并闭合 capability hash。
4. 对模型 revision/模型文件 hash、runtime/code revision 与 manifest closure 分别建立可审计绑定，不得用一个错误命名的 SHA 替代多种 identity。

### P1-02：loop continuity 声称已显式翻译，但没有进入 provider invocation

**Batch 2 缺陷。**

证据：

- 两个完整事件 Prompt compiler 都不读取 `intent.design.temporal.loop`；short 只拼接 source/action/material/onset/tail/perspective/recording，structured 也只拼接 onset/body/tail/perspective/space/recording：`crates/infrastructure/src/sfx_provider_adapter.rs:477-504`。
- runtime binding 只携带 seed、duration 和 runtime profile identity：`crates/infrastructure/src/sfx_provider_adapter.rs:210-216`；provider runtime settings 只有 steps/CFG：`crates/infrastructure/src/sfx_provider_adapter.rs:221-226`。
- 但 translation 对 loop 请求写出 `loop continuity carried as an approximate generation intent`，状态是 `TranslatedExplicitly`：`crates/infrastructure/src/sfx_provider_adapter.rs:576-588`。
- generation engine 最终传给 SFX worker 的仍只有 prompt、negative、duration、seed、steps、CFG：`crates/infrastructure/src/generation_engine.rs:425-453`。translation metadata 不进入 worker。

影响：

- 对 `use_case=loop` 的合法 ambience 请求，worker 没有收到“continuous/loop/seamless”等语义或 provider control；intent hash 导致 seed 改变并不等价于 loop 控制。
- durable plan 却宣称该能力已显式翻译，破坏了 capability translation 的真实性，并会让后续 Stage A/技术 QA 错误归因。

必须修复：

- 把 loop 事实确定性地编入实际 provider-facing positive prompt（或若当前 provider 无法表达，则把 translation 标为真实的 unsupported/blocked 并在进入候选前阻断），并增加 loop/non-loop worker-facing golden 回归，证明差异来自显式语义而不是只换 seed。

## 4. P2

### P2-01：short strategy 的 spatial translation 记录与实际 Prompt 不一致

**Batch 2 缺陷。**

- `official_caption_short` 拼接 perspective，但没有拼接 `segments.space`：`crates/infrastructure/src/sfx_provider_adapter.rs:482-492`。
- 每个 strategy 共用的 translation 却写 `perspective and space carried in the positive caption`，状态为 `Preserved`：`crates/infrastructure/src/sfx_provider_adapter.rs:570-575`。

这会让 short 候选的审计记录谎报 space 已进入 provider caption。应让 translation strategy-aware，或把 space 真正加入 short caption，并补 short/structured 分别核对 provider-facing text 的 golden。

### P2-02：negative 到 Python 模型调用 `None` 的“runtime spy”未实现

**Batch 2 缺陷/必测项缺失。**

- Batch 2 Node 测试只是读取源码并做正则匹配：`tests/js/sfx-provider-adapter-batch2.test.mjs:49-56`。
- Batch 1 的 Rust spy 只停在 `GenerationEnginePort`，观察到的是 legacy `String` 为空：`crates/application/tests/sfx_production_entry_contract.rs:210-246`、`500-525`。
- 实际 Python 模型调用确实写成 `parameters["negative_prompt"] or None`：`workers/sfx/worker.py:182-190`，但没有 runtime spy 证明执行边界收到 `None`。

源码 regex 不能满足开发计划第 5.8 节“静态与运行时 spy 两类回归”和第 6.5.3 节要求，也无法防止重构后代码仍匹配文本但调用路径行为改变。应使用不加载模型/GPU的 fake wrapper/monkeypatch，执行 worker invocation building/call boundary并断言实际参数为 `None`。

### P2-03：planning profile JSON Schema 接受七条重复 category，Rust/Ajv 严格性不一致

**Batch 2 缺陷。**

- schema 只要求 `category_routes` 长度恰好为 7，没有 `uniqueItems`、`contains`/`maxContains` 或固定 `prefixItems`：`schemas/sfx/sfx-provider-planning-profile.v1.schema.json:106-119`。
- Rust profile validator 则通过固定顺序 zip 强制七类各一次：`crates/infrastructure/src/sfx_provider_adapter.rs:352-405`。
- 独立复现命令把七条 route 全部改成 `ui/diagnostic_only` 后，Ajv 输出 `{"accepted":true,"errors":null}`：

```powershell
node --input-type=module -e "... profile.category_routes=Array.from({length:7},()=>({category:'ui',status:'diagnostic_only'})); ..."
```

这违反开发计划第 6.2.1 与 6.7.2 的七类唯一和 Rust/Ajv 一致要求。应在 schema 中逐类固定或用能证明每类恰好一次的约束，并新增 duplicate/missing/reordered（若顺序属于 canonical 规则）交叉矩阵。

### P2-04：实施验证已写入任务书明确禁止修改的 evidence，且没有运行前 hash

**Batch 2 验证/范围缺陷，不是 production adapter 逻辑缺陷。**

- 开发计划明确禁止修改 `evidence`，并把禁止目录零触碰列为退出条件：`plan/sfx-production-platform/BATCH2-provider-adapter-development-plan.md:335-352,367,395-407`。
- 实现报告明确记录：`npm.cmd test` 通过 `music-quality-planning-px-090.test.mjs` 的默认 repo 路径，重写了 `.project-evidence/tests/PX-088-music-quality-contracts/contracts.json` 和 `manifest.json`，两个文件 mtime 已改变，且没有捕获运行前 hash：`plan/sfx-production-platform/BATCH2-provider-adapter-implementation-report.md:93,99-110`、`tests/js/music-quality-planning-px-090.test.mjs:75-76`。
- reviewer 只读记录的当前状态为：

```text
contracts.json  13,318 bytes  mtime 2026-08-15T01:59:00.8736119Z
sha256 6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78

manifest.json   3,180 bytes   mtime 2026-08-15T01:59:00.8801408Z
sha256 e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7
```

deterministic builder 不能替代运行前/后 byte-identity 证据；已知全量测试副作用也不能把明确的零触碰退出条件改写成例外。应让 PX-090 测试写系统临时目录，或在已核验的隔离工作副本中运行全量 npm，并对所有保护目录记录运行前/后路径、bytes、hash 与 mtime。

## 5. 已验证通过的关键项

- `StableAudio3SfxPlanningAdapter` 实现现有 `SfxProviderPlanningPort`，没有新增第二个 public generation entry。
- `plan_candidates()` 每次调用 `resolve_sound_effects()`；resolver error 只向上暴露 stable code，不复制内部路径。
- `SourceDevelopmentLegacy`、pack id/version/source/manifest 值不匹配均在 adapter 层 fail-closed（注意：manifest 正确语义仍受 P1-01 阻断）。
- capability 序列化不含 Python、worker、model root 绝对路径；七类 route 都是 `diagnostic_only`，qualification id/hash 都为 `null`。
- 三种 Prompt strategy 均有实现；isolated-layer 需要 Rust intent validation 的单一 role，且文案明确 `not a finished effect`。
- seed 由 policy/intent/capability/index 和有界 collision counter 决定，2–8 范围内非零、上限内且唯一；50 线程同输入输出稳定。
- provider settings 固定 steps=8、CFG milli=1000；public request schema 仍拒绝 seed/steps/CFG/provider/model/negative 字段。
- 真实 `SfxProductionEntryService` 组合测试在 route-unqualified 时没有写 `timbre.generation`，engine 调用数为 0。
- generation engine 既有代码在真正派发前重新 `resolve_sound_effects()`；既有回归覆盖 resolver 失败不启动 worker。
- profile canonical SHA `3a831bcdca5fec41210890d3647e0fcf379ddc1316045fdf9e9226e3b117c716` 在 Rust/Node oracle 一致（但它包含 P1-01 的错误字段值，因此 hash 一致不等于 identity 正确）。

## 6. 独立复跑结果

通过：

- `cargo fmt --all -- --check`
- `cargo check --workspace --locked --offline`
- `cargo test -p timbre-application --locked --offline`：110 unit + 7 route + 9 SFX entry，全部通过
- `cargo test -p timbre-infrastructure --locked --offline`：107 unit + 4 concurrency + 4 restart + 6 adapter，全部通过；1 个 SA3 GPU E2E 按计划 ignored
- `cargo test --workspace --locked --offline`：293 passed，1 ignored，0 failed
- `node --test tests/js/sfx-production-contracts-batch0.test.mjs tests/js/sfx-production-entry-batch1.test.mjs tests/js/sfx-provider-adapter-batch2.test.mjs`：14 passed，0 failed
- `npm.cmd run check:workspace`
- `npm.cmd run build --workspace apps/desktop`
- Batch 2 scoped `git diff --check`/trailing-whitespace 检查

没有重跑 `npm.cmd test`：实现报告已披露该命令会重写 ignored 的 PX-088 evidence 文件，而本次独立审查只授权新增本报告、禁止 evidence 写入。该决定不把实现者记录的 `331 passed / 1 skipped / 0 failed` 改判为失败，但本 reviewer 不声称独立复验了该条命令。

## 7. 禁止范围与既有问题区分

- 本 reviewer 未联网、未读取 credential、未运行模型/GPU、未生成或修改音频、未修改 ModelPack/cache/evidence、未清理 dirty tree。
- 当前仓库存在大量 Batch 2 之前的 tracked/untracked dirty 内容；本审查未把它们归为 Batch 2 缺陷。
- `crates/infrastructure/src/lib.rs` 中除 `pub mod sfx_provider_adapter;` 外的未提交 exports 按实现报告与 worktree 事实属于既有共享改动，本审查不归因给 Batch 2。
- 实现报告披露的 PX-088 evidence 写入不是本批 production adapter 逻辑缺陷，但它违反本批验证/禁止范围合同，已单独计为 P2-04；由于实现前 hash 未留存，本 reviewer 不补作 byte-identity 断言。
- Clippy 在 pinned toolchain 不可用属于既有工具链限制，不计本批缺陷。

## 8. 复审要求

修复以上 2 个 P1 与 4 个 P2 后，必须由 reviewer 复验：

1. 真实 tiny ModelPack → `ModelRuntimeInspector` → adapter → capability 的 manifest/model/runtime/profile 四重 identity closure；
2. loop 与 non-loop、short 与 structured 的 worker-facing Prompt/translation 真值；
3. Python 边界 negative runtime spy；
4. duplicate/missing/null/unknown/numeric 边界的 Rust/Ajv profile parity；
5. 全量测试在隔离输出中运行，保护目录运行前后 bytes/hash/mtime 均可证明未变；
6. 现有 route-unqualified 零副作用、并发、workspace 回归保持通过。

在复审记录 P0/P1/P2 全为 0 之前，本报告不授予 PASS，Batch 3 保持阻断。
