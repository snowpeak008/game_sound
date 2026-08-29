# SFX Production Platform Batch 5：Desktop/MCP 模型无关入口迁移开发计划

- 日期：2026-08-15
- 前置门禁：Batch 0–4 已完成；Batch 4 Independent Review 01 为 PASS（P0/P1/P2 全为 0）
- 目标：让 Desktop 与 MCP 只提交同一份 `SfxProductionRequestV1` 语义，不再暴露 provider prompt、negative、seed、steps、CFG、sampler、model path 或 provider identity
- 非目标：不运行模型/GPU，不生成真实试听包，不写 qualification report，不授予 category/provider qualification，不启动 Stage A/B

## 1. 不可协商边界

1. `SfxProductionEntryService` 是唯一公开 SFX 生产入口；旧 `GenerationService::generate_sfx(SfxGenerationParams)` 只保留为应用内部 dispatch 兼容层，不再出现在 Desktop/Tauri/MCP public command/tool。
2. Desktop 与 MCP 的 transport 使用 camelCase；进入 application 前显式映射到 strict snake_case `SfxProductionRequestV1`。未知、遗漏、null、枚举大小写、未来字段和 provider-native controls 必须 fail-closed。
3. 用户只可表达声音设计事实：category、use case、source/action/object/material、energy、temporal shape、perspective、space、timbre、recognition cues、forbidden artifacts、speech/music policy、layer roles、mastering profile、candidate budget。
4. `requestId`、`intentId`、`eventKey`、nullable `workflowId` 与完整 request fingerprint 必须进入既有 durable Batch 1 candidate chain；重放必须幂等，冲突必须 fail-closed。
5. public response 只返回 batch receipt、候选 job identity 与 human-review-required；不返回 prompt、seed、steps、CFG、model/runtime path 或 private provider capability。
6. route/readiness 状态必须由后端只读 projection 提供；Desktop 不从 ModelPack 是否存在、按钮是否可点或本地错误文案推断 category qualification。
7. Batch 3 review summary 是候选通过率与人工批准状态的唯一来源。技术通过不等于 human pass，human pass 不等于 qualification，所有 public projection 的 `qualificationGranted` 固定为 `false`。

## 2. Application 与 provider projection

- 新增 path-free `SfxProductionRouteOverviewV1`：七个固定 category、route status、qualification report nullable binding、provider availability 与稳定 blocker code；不得包含 path、prompt、seed、runtime controls 或模型私有参数。
- `SfxProviderPlanningPort` 增加只读 overview 能力，或引入等价独立 port；production adapter 从同一冻结 profile/实时 ModelPack closure 投影，不复制第二套路由真值。
- `SfxProductionEntryService` 暴露 `overview()` 与既有 `submit()`；两者共享同一 planner authority。
- resolver/profile 缺失时 overview 必须稳定返回 unavailable/diagnostic 状态，而不是抛出后由 UI 猜测；submit 继续使用稳定 `SFX_PROVIDER_UNAVAILABLE` / `SFX_PROVIDER_ROUTE_UNQUALIFIED`。

## 3. IPC/Tauri

- 新增 strict `SfxProductionRequestV1Dto` 及所有嵌套 DTO；显式 camelCase→application 映射并复用 application validate。
- 新增 `submit_sfx_production` 与 `get_sfx_production_route_overview`。
- `AppState` 与 production desktop composition 注入真实 `SfxProductionEntryService`，其 planner 为 `StableAudio3SfxPlanningAdapter` + 现有 `ModelRuntimeInspector`。
- 从 Tauri invoke handler、ACL/capability 与 Desktop client 删除 legacy `generate_sfx` public surface；保留 job polling/cancel 供 receipt 中候选 job 后续观察。

## 4. Desktop

- 用独立 `SfxProductionPanel` 替换旧 prompt/negative/seed/steps/CFG 表单。
- 表单包含 category、use case、目标时长、声音来源/动作/对象/材料、能量、onset/body/tail、perspective、space、timbre、recognition cues、forbidden artifacts、speech/music、layer roles、mastering profile、2–8 candidate budget。
- loop/use-case/layer-role 在客户端执行最小一致性 gate，但后端仍为 authority；不得把 UI 校验当作资格判定。
- 显示七类 backend route status、候选技术通过率、人工审核通过率、awaiting-human 数量以及固定“未授予 qualification”。
- 提交成功后显示 request fingerprint、candidate job IDs、idempotent replay 与 human review required；不自动播放、不自动选优、不自动 promotion。

## 5. MCP

- 用 `submit_sfx_production` 替换 `generate_sfx` 工具；input schema 与 Desktop 同语义且 `additionalProperties=false`。
- 新增 `get_sfx_production_route_overview` 与 `list_sfx_review_batches` 只读工具，使 agent 能看到 category readiness、真实分母、技术/人工通过率与未批准状态。
- production MCP composition 注入同一 planning adapter、candidate review service 与 durable project store；测试构造器可保持显式 unavailable service，但必须返回稳定错误。
- 工具 schema/description 明示 candidate-only、human review required、qualification false；不得暗示音效稳定性或 release readiness。

## 6. 合同与测试

- Rust：DTO unknown/missing/null/casing/provider-control negatives；Desktop/MCP response path-free；entry idempotence/conflict；overview 七类闭包；unavailable 与 diagnostic-only truth；review summary 原样投影。
- Node：扫描 Desktop/Tauri/MCP public surface，断言不存在 legacy `generate_sfx`、prompt/negative/seed/steps/CFG/model/provider controls；表单实际包含设计字段与 2–8 budget；MCP schema strict；Desktop 显示 route/pass-rate/human/qualification 状态。
- Desktop build、IPC tests、MCP stdio protocol、Batch 0–5 focused Node、full Rust workspace、fmt/check/diff check 全部通过。
- 不运行会写 PX-088 evidence 的副作用测试；不运行真实 GPU E2E。

## 7. 完成门禁

只有同时满足以下条件才可标记 Batch 5 完成：

- Desktop/Tauri/MCP 不再公开 legacy provider-native SFX controls；
- Desktop/MCP 均走 `SfxProductionEntryService`；
- backend route overview 与 Batch 3 review status 在两端可见且不夸大资格；
- strict wire parity 与 negative mutation tests 通过；
- full offline regression 通过，PX-088 evidence 未变；
- implementation report 完成；
- 不同 reviewer 独立审查 P0/P1/P2 全为 0。

Batch 5 通过后才允许进入 Batch 6 Stage A；Stage A 仍需单独授权并使用固定分母真实生成与人工评审。
