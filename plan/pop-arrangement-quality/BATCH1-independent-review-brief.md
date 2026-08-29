# Batch 1 独立审查任务书：应用层编译器、原子性与谱系

> 审查者不得是 Batch 1 实现者。初始阶段只读，不修改文件。
> 只有主 Agent明确下发返修后，原实现者才改代码；审查者负责复验。

## 1. 必读与事实基线

- `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
- `plan/pop-arrangement-quality/00-development-plan.md`；
- `BATCH0-contract-freeze-brief.md`、`BATCH0-repair-01-brief.md`、`BATCH0-amendment-02-vocal-advanced-brief.md`、`BATCH0-amendment-02-repair-01-brief.md`、`BATCH1-application-compiler-brief.md`；
- ADR-011、五个 Batch 0 schema、canonical fixture、Batch 0 Ajv tests；
- Batch 1 所有 scoped diff 与新增测试；
- 现有 ProjectDocument、store、GenerationService、dispatcher/ledger/idempotency 代码。

先记录共享脏工作树；不得把其他 Agent/用户改动归因于 Batch 1，也不得清理。

## 2. 审查结论与分级

输出 `PASS/FAIL` 与 P0/P1/P2：

- P0：能绕过人工/90 分边界、任意路径/命令/联网、破坏 ProjectDocument/旧候选、错误派发外部任务，或系统性数据损坏；
- P1：模式/计划/route 语义可绕过，持久化失败仍排队，幂等/seed/attempt 冲突，七 profile 伪实现，frame/target 不闭合，hash 不确定，source90 任意升级；
- P2：明确边界/恢复/测试缺口，会导致错误提示、状态卫生或小概率竞态，但无直接严重绕过。

每项 finding 必须有文件/行号、可复现输入/命令、预期/实际、影响与最小修复建议。没有真实证据不要报假阳性。

## 3. 强制审计面

### 3.1 Rust DTO 与 Batch 0 schema 对齐

- snake_case/wire 名称、required/null、enum、safe integer、unknown field 完全一致；
- Rust serialization 经 Ajv strict；canonical fixture 可 round-trip 且语义 validator 接受；
- legacy/错 version/错 casing/unknown enum/path-like/worker/model/SFZ/control fields 拒绝；
- 不出现 `Other(String)`、serde alias/default 把非法输入变合法；
- `render_target` 三组合与 schema 一致，section/layer 还必须命中编译后真实 section；
- reference scope/asset 在 request、intent、aggregate 和 ProjectDocument 中一致。
- request/intent 的 vocal performance 必须逐字段一致，instrumental/vocal conditional 与 amendment-02 一致；
- advanced controls 只能 advanced，固定点 guidance/steps/BPM/key/time-signature/LM 投影准确，seed/route/instrument/path 不得混入。

### 3.2 模式权限与 Prompt Writer 边界

- simple/advanced 只能 guarded+full+balanced，任何内部构造/反序列化/API 路径都不能绕过；
- intentional minimal/candidate/section/layer 只 expert；guarded section/layer 拒绝；
- MCP/transport 身份（若本批未接）不能作为绕过参数；
- Prompt Writer 输出仍只有 prompt/lyrics；它不能决定 profile/policy/scope/target/seed/BPM/model/layer/path/质量状态；
- vocal restraint 与 arrangement density 无隐式推导。
- Prompt Writer 不能覆盖本地 vocal performance；advanced 不联网，simple/expert 的本地 defaults 不由远端决定。

### 3.3 本地冲突词表

- 词表有版本、进入 hash、完全离线且界限清楚；
- “克制/亲密演唱 + 丰满编曲”不误拦；否定表达不被粗 substring 误判；
- simple/advanced 的明确 sparse arrangement 返回 typed conflict + guidance，不静默改写原文；
- expert intentional minimal 不因相同词被错误拒绝；
- mood/lyrics/Prompt Writer caption 不会自动切 density profile。

### 3.4 七 profile 不是复制改名

逐个检查 rock/R&B/folk/rap/EDM/mainstream-pop/pop-ballad：

- section function/order、density arc、六角色 schedule、vocal space、motif/transition/final lift/bridge减法存在实质差异；
- 不用一个模板只换 ID；
- balanced 核心段落不退化为 voice+rhythm；
- first chorus→final chorus 至少两项非响度变化；
- intentional minimal 仍有真实结构发展；
- 每个进入/持续角色有 exit/thin/替换；
- 编译器只产生 planned requirements，不伪造 worker/audio evidence 或 route ready。

用程序化比较而不是仅肉眼：去掉 ID 后比 canonical plan/hash/role deltas，证明各风格差异。

### 3.5 48 kHz frame 与计划不变量

- 从 duration 到 frame 不用浮点累计；safe integer、overflow、极短/极长边界；
- section 首段 0、严格连续、无空洞/重叠、end>start、末段=target；
- transition 落在 section 内；motif ref 不悬空/自循环；floor<=ceiling 且与实际 active roles 相容；
- section/layer target 必须存在；
- 任一 validator 失败时不持久化、不派发。

### 3.6 canonical hash 与跨运行稳定性

- 不使用 `HashMap` iteration、debug output、当前时间、随机 UUID、平台路径、非规范浮点格式进入 plan hash；
- 同合法请求 100+ 次/不同进程重放逐字节 hash 一致；
- profile/policy/scope/target/reference/compiler/lexicon/semantic override 任一改变则 hash 改变；
- attempt envelope 与 plan hash 边界明确：same request retry 不因 seed生成顺序变 hash；reroll 必须新 attempt/seed；
- compiler/lexicon version 不是死字段而未进入 hash。

### 3.7 ProjectDocument 原子性

注入 store failure、ledger failure/冲突、dispatcher spy：

- `ProjectDocumentStorePort::compare_and_swap` 是必需 object-safe 方法且没有 load/save fallback；infra、application memory 与获准的 IPC test-only store 都必须显式实现真实 revision compare；
- generation checkpoint 与 arrangement use case 必须共享同一 CAS 边界，不能用各自局部 Mutex 或 stale `load -> save`；
- 文档内存副本先变更，CAS 成功后才进入 ledger/dispatcher；
- save 失败：revision、文件、ledger、dispatcher 均不前移；
- CAS conflict 必须从返回的 current document 重放有限次数，保留对方新增 extension；到达上限返回 typed error，不派发；
- 若 ledger/dispatcher 后续失败，状态有明确可恢复语义，不能出现“文件说 queued 但无 job”或重复派发；
- 重启读取 intent/plan/disposition/hash/lineage 一致；backup/recovery/并行测试无共享 temp 目录/PID/时间戳碰撞；
- ProjectDocument 是 SSOT，不增加未授权 sidecar/SQLite/worker 事实；extension key 版本化且 schema 对齐。

### 3.8 idempotency、reroll 与旧候选保留

- 幂等查找发生在生成新 seed/attempt/candidate 之前；
- same request ID + same fingerprint 返回原 attempt/seed，不生成新值、不重复派发；
- same request ID + different fingerprint 稳定冲突；
- reroll 必须新 request ID、本地新 seed/attempt/candidate，parent/supersedes 一致，旧 candidate 仍可寻址；
- 外部 seed/attempt/candidate 注入拒绝；seed 在跨语言 safe integer 范围；
- 生成器可注入测试且不以单独时间戳/PID 保证唯一性；并发 100+ 次无碰撞；
- planned candidate SHA 为空，真实 render/hash 后才变为非空。

### 3.9 disposition 与 source-quality-90

- 普通 submit 只能创建 planned；不能从请求反序列化 human/source90；
- 状态构造器/字段可见性不能让其他 crate 任意拼 final struct；
- 若 trusted resolver 尚未完整实现，source90 transition 必须 unavailable/fail-closed；
- 若实现：必须实际解析 ProjectDocument 中 pack/aggregate/exactly two records，核对内容 hash、candidate↔blind label、共同 pack、不同 human ID、complete/independent、评分/veto/outcome；
- 任意自报 boolean、空 aggregate outcome、重复 record、同 reviewer、hash mismatch、candidate mismatch 拒绝；
- AI/机器不能成为 human reviewer；ordinary warning accept 不能升级 90。

### 3.10 v1 迁移

- 当前仓库没有冻结的 v1 ProjectDocument extension key，因此本批**不得**虚构 on-open persisted migration；
- 仅审查显式 typed helper：给定已解析的 v1 JSON，确定、幂等、只读投影为 `v1_unverified`，不伪装 v2、guarded pass 或 source90，也不覆盖/删除原输入；
- 损坏或未知 v1 输入 fail-closed，有稳定错误；不得把该 helper 描述成已完成自动迁移；
- 新外部请求不提供 legacy compatibility branch。

## 4. 必须独立运行的命令

按实际 package 名调整但不得减少覆盖：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --locked --offline -p timbre-domain
cargo test --locked --offline -p timbre-application
cargo test --locked --offline -p timbre-infrastructure project_document
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- crates/domain crates/application crates/infrastructure/src/project_document_store.rs crates/infrastructure/tests schemas/project schemas/music tests
```

另做独立测试/临时 inline harness（不写仓库）覆盖：

- 100 次 compiler determinism；
- 七 profile 去 ID 后的实质差异；
- store failure dispatcher=0；
- same request 并发幂等与 reroll 谱系；
- source90 任意构造/错误 evidence fail-closed；
- Rust serialized DTO 经真实 Ajv2020 strict。

如果 SA3/GPU/真实音频测试存在，保持本批不运行并如实列为 skipped/ignored；不得为审查运行模型或修改 `outputs/double-channel`。

## 5. 输出

先列 findings，按严重度排序；无 findings 时明确 `P0/P1/P2=0`。随后给：

- 实际修改范围审计；
- 每个强制审计面的证据；
- 全部命令与数量；
- skipped/ignored 与原因；
- 仍留给 Batch 2/3/6 的 seam，不能误称已完成能力；
- 禁止区域/共享脏树未触碰声明。
