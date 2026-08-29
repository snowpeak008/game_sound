# SFX Production Platform Batch 6：本地模型 Qualification 开发计划

- 日期：2026-08-15
- 前置门禁：Batch 0–5 均完成，Batch 5 Independent Review 01 PASS（P0/P1/P2 全为 0）
- 目标：用固定分母、固定场景、固定 Prompt strategy 与冻结 seed，对本地 SFX provider 做可复现的分类 qualification；不得把随机试听或技术 QA 当作稳定音质证明
- 当前授权：仅允许 6A 离线准备；不允许运行模型/GPU、生成真实音频、写 qualification/listening evidence 或升级 route

## 0. 两阶段授权边界

### 6A：离线 qualification 基础设施

本阶段无需用户介入，允许：

- 新增 strict Stage A suite/plan/readiness 合同；
- 冻结 `ui`、`impact`、`foley`、`ambience` 各 2 个代表场景；
- 编译 2 strategy × 3 shared seed × 2 scenario 的 12-trial/category 计划；
- 新增 provider-neutral、path-free、seed-free 的只读 Desktop/MCP preparation 摘要；真实 provider/model/runtime/profile readiness preflight 留在获得 6B 授权后执行；
- 使用 synthetic/fixture/offline tests 验证固定分母、无 seed extension、无 route 升级；
- 独立审查源码与离线回归。

本阶段禁止：模型/GPU/worker、真实 WAV、试听包、`.project-evidence`、qualification report、route status 写入、provider green 或 release 声明。

### 6B：真实 Stage A 执行

只有用户明确授权后才允许：

- 检查空闲 GPU 与本地只读 ModelPack/runtime；
- 对四个类别逐类生成固定 12 个 raw trials，共 48 个 raw generation；
- 保存每条 raw/mastered/audit/prompt-plan/capability/model/runtime/profile hash lineage；
- 运行 Batch 3 技术 QA 并生成 token-bound blind review package；
- 由用户完成结构化盲听；
- 生成 `prompt_diagnostic` report，状态最多为 `diagnostic_complete`，不得直接 qualification。

任一 category 执行中断时，失败 trial 保留在固定 12 分母内；不得补抽 seed。

## 1. Stage A 固定矩阵

首轮只覆盖：

- `ui`
- `impact`
- `foley`
- `ambience`

每类固定：

- 2 个 provider-neutral `SfxProductionIntentV1` 场景；
- `official_caption_short` 与 `structured_physical_event` 两种策略；
- 3 个 shared frozen seeds；
- 12 个 trial，顺序为 scenario → strategy → seed；
- `allowSeedExtension=false`；
- `humanReviewRequired=true`；
- `qualificationGranted=false`。

冻结 seed 只能存在于 internal qualification plan，不得出现在 Desktop/MCP submit request、普通 receipt 或公开 route overview。

## 2. Strict 合同

新增：

- `sfx-stage-a-suite.v1.schema.json`：四类、每类两场景、顺序固定；
- `sfx-stage-a-plan.v1.schema.json`：48 个内部 trial、固定策略/seed/分母与 suite hash；
- `sfx-stage-a-preparation.v1.schema.json`：只读公开摘要、固定 blocker、授权与 qualification 均为 false；
- canonical suite fixture；
- Rust 等价类型、validator 与 canonical SHA-256。

合同要求：

- unknown/missing/null/casing/future version fail-closed；
- category/scenario/trial ID 使用安全 ASCII token；
- scenario intent 的 category、useCase、loop、layerRoles 必须通过现有 application validator；
- scenario ID 唯一，设计意图 canonical hash 唯一；
- 每个 category 恰好 12 trial，四类总计 48；
- strategy 与 seed 的笛卡尔积完整，无重复、缺失、重排或扩展；
- plan 不含路径、credential、网络、GPU、sampler、steps、CFG 或用户可选 seed；
- preparation 不提供执行方法；`realRunAuthorized=false` 固定 fail-closed。

## 3. Application 与 durable lineage

新增 `SfxQualificationPreparationService`：

- 从 checked-in canonical suite 编译 deterministic Stage A plan；
- 复用 `SfxProductionIntentV1::validate()`；
- 计算 suite、intent、trial 与 plan hash；
- 输出只读 preparation projection，不创建 generation job；
- 同一 suite 重放字节稳定；
- suite/hash/profile identity 变化产生新 plan identity，不覆盖旧 plan。

真实 6B 将新增独立 qualification authority/ledger overlay。Batch 2 provider profile 继续禁止自行写入 `source_development_qualified`；route 只能消费通过固定分母审核产生的 hash-bound report，不能由 provider profile 自证资格。

## 4. Readiness 与执行门禁

6A production composition 固定 `realRunAuthorized=false`，公开 preparation 只显示固定 suite/plan hash、四类计数和 `SFX_STAGE_A_REAL_RUN_NOT_AUTHORIZED`、`SFX_STAGE_A_HUMAN_REVIEW_PENDING`，因此即使本机模型存在，也不检查或泄露 provider/model/runtime 身份，更不启动 worker。

6B 启动前必须同时闭合：

- 用户本轮明确授权；
- 本地 ModelPack manifest/hash/runtime/profile identity；
- 输出根与空间预算；
- GPU 空闲检查；
- 48-trial 固定计划 hash；
- human reviewer 可用；
- evidence 写入位置与范围单独批准。

## 5. Desktop/MCP

6A 只读 surface：

- `get_sfx_stage_a_preparation`
- 显示四类、2×2×3、12/category、48 total、suite/plan hash；
- 显示所有 blocker 与“尚未授权真实运行”；
- 不显示 seed 数值、provider identity、model/runtime path 或私有 prompt；
- 不提供 start/run 按钮或 MCP mutation tool。

6B 的 start/cancel/resume 工具在获得授权前不得实现或暴露。

## 6. 测试矩阵

Rust：

- canonical suite strict decode；
- 四类顺序与 2 scenario/category；
- 48 trial 完整笛卡尔积；
- shared seed identity 跨 strategy/scenario 一致；
- missing/duplicate/reordered/extended trial fail-closed；
- intent category/useCase/loop/layer drift fail-closed；
- plan hash deterministic；
- preparation 零 ledger/dispatcher/worker/audio/evidence side effect；
- unauthorized execution fail-closed。

Node/Ajv：

- schema/fixture strict compile；
- unknown/missing/null/casing/future version；
- exact array budgets/order；
- no provider-native controls/path/seed exposure in public projection；
- Rust/Node canonical suite/plan hash parity，并由 Ajv 对 48 条 canonical order 做真实 mutation 验证。

回归：

- Batch 0–5 focused Node；
- workspace Rust；
- Desktop build；
- fmt/check/diff；
- PX-088 evidence hash 只读不变。

## 7. 完成门禁

### 6A 完成

- offline contracts/service/readiness/public summary 完成；
- 无模型/GPU/audio/evidence/qualification/route 写入；
- full offline regression 通过；
- implementation report 完成；
- 独立 reviewer P0/P1/P2 全为 0。

### 6B 完成

- 用户明确授权真实运行与 evidence 范围；
- 48/48 固定 trial 均有终态，失败不从分母删除；
- raw/mastered/audit/prompt/identity lineage 闭合；
- 用户完成 blind human review；
- 四份 Stage A diagnostic report 完成；
- report 只回答归因与是否值得进入 Stage B，不授予 category qualification。

## 8. 用户参与时间点

现在不需要用户测试。用户第一次必须介入是在 6A 独立审查通过、准备启动 6B 时：

1. 授权真实模型/GPU 与输出/evidence 范围；
2. 确认可以占用本机 GPU；
3. 生成完成后进行 blind A/B 结构化听审。

未获得上述授权前，开发必须停在可复现的 preparation/readiness 状态。
