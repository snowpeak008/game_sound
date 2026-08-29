# Phase 1：公共合同与本地引擎注册表

## 1. 目标

建立所有本地生成、人工导入和组合共享的严格合同。本阶段不渲染音频。

## 2. 合同分批

禁止一次实现全部未来合同。先证明现有合同的 concrete gap，再按 tranche 增加：

### Tranche A：第一方 system 纵切必需

- `local-sfx-engine-manifest.v1`
- `sfx-authoring-job.v1`
- `sfx-execution-start-record.v1`
- `sfx-authoring-receipt.v1`
- 对现有 system intent/score/target 的只读 mapping；不新造 generic score authority

### Tranche B：人工 source 与最小 composition 前才实现

- `local-sfx-engine-capability.v1`
- `sfx-rights-decision.v1`
- `sfx-source-artifact.v1`
- `sfx-manual-intake.v1`
- `sfx-causal-layer-graph.v2`（现有 postproduction 的兼容 successor）
- `reviewed-source-authority.v2`（discriminated source union）
- `sfx-source-layer-eligibility-review.v1`
- `sfx-final-exact-qualification-review.v1`

### Tranche C：只有 Desktop/跨领域确有 gap 时实现

- `sfx-intent-envelope.v1`、`sfx-event-score-envelope.v1`、`sfx-theme-envelope.v1`
- `sfx-exact-scope-qualification-projection.v1`（只投影既有领域 authority 的决定）

所有实际新增 JSON Schema 使用 Draft 2020-12、严格 `additionalProperties:false`、token/UTC/hash/bytes/path 格式约束。只有真正跨 Rust/TypeScript/Python 边界的 public contract 才做三语言 round-trip；单语言内部值对象不为追求形式统一而复制三份 parser。

若 Tranche C 被触发，三个 envelope 必须保存与现有 `SfxProductionIntentV1`、`SoundDesignSpecV1` 和 system-interaction score 的 exact mapping。历史 v1 不重解释；无法无损映射时写结构化 gap。没有 gap 就继续使用现有 authority，不新增 envelope。

## 3. Domain API

Rust domain/application port 也按 tranche 实现。Phase 1A 只需要：

- `LocalSfxEngineRegistryPort`
- `LocalSfxAuthoringResolverPort`
- `LocalSfxExecutionPort`
- `SfxArtifactStorePort`

Phase 1B/1C 按真实 source/composition 需要再增加：

- `LocalSfxProductionResolverPort`
- `ManualSfxIntakePort`
- existing `SfxPostproduction` application port 的 v2 扩展（不新增平行 compositor owner）
- `SfxRightsPolicyPort`
- `GeneralGameSourceLayerReviewPackBuilder`
- `GeneralGameSourceLayerEligibilityService`

`AuthoringResolver` 输入所属 domain 现有 authority 的 intent/score/target 引用；只有 Tranche C 已证明需要时才接收 generic envelope。它可返回匹配 mechanism capability 的 unqualified engine，并强制 `productionReachable=false`。`ProductionResolver` 只返回 exact qualified cell。两者不能启动进程、不能修改 registry、不能自动 fallback。

### 3.1 Domain authority router

- 第一步只按 domain 选择唯一 qualification authority：`system_interaction` 进入现有 Catalog、Rust candidate pipeline、causal-audibility/radiation、现有 review constructor 与 reviewed-asset service；`general_sfx` 进入 `timbre.sfx-review` 的兼容 v2；`game_magic_cinematic` 进入新的版本化 game/magic/cinematic review authority；
- 第二步才按 source kind 选择技术 closure：`model_provider | local_authoring | manual_intake | open_benchmark`。source kind 不得改变或覆盖第一步的 qualification authority；
- 因此 model-generated magic 仍归 game/magic authority，local-authored general SFX 仍归 general v2；external/imported system artifact 若 existing system pipeline 无法承载，只能保持 benchmark/reference；
- registry/job/artifact 合同不得直接写 `qualificationGranted=true`；projection 只能引用 authority receipt/package/response 的 exact hashes。

## 4. `ProjectDocument` 扩展

新增版本化 `timbre.sfx-authoring-provenance` 扩展，只拥有：

- engine snapshot 引用；
- local/manual execution job 与 attempt ledger；
- source provenance 与 rights decision；
- 对 generation/review/composition/qualification owner 的 `{ownerKey,schemaVersion,objectSha256}` 引用。

事实 ownership 固定为：既有 provider job 仍归 `timbre.generation`；review 归 `timbre.sfx-review` 或所属领域 authority；composition/mastering 归 `timbre.sfx-postproduction` 的 v2 successor；qualification 归所属领域 authority。禁止把这些对象再次复制到 provenance 扩展。

`ReviewedSourceAuthorityV2` 至少包含 `generation_provider_v1 | local_authoring_v1 | manual_intake_v1 | open_benchmark_v1`。本计划明确禁止完整 system-interaction cue 作为 postproduction layer；现有 `productionUsable` 不等同于 `usableAsLayer`。如果未来确有该需求，必须另立 system-owned layer-eligibility schema/constructor，绑定现有 Pipeline/reviewed asset，不能由通用 service 写 receipt。每个现有分支从自己的 owner 重载 immutable closure；不得伪造 ModelPack/promptPlan 塞入旧 provider ledger。

`GeneralGameSourceLayerReviewPackBuilder` 只为 non-system general/game source 构建匿名、hash-bound package；`GeneralGameSourceLayerEligibilityService` 是 `timbre.sfx-review` v2 中唯一可写 `usableAsLayer` receipt 的服务。提交必须 write-once，并精确绑定 source artifact、target composition spec、phase、causal role、rights decision 与实际 served presentation。人工字段固定为 `roleIntelligibility`、`causalFit`、`pollutionFree`、`comfort`、`editSuitability`、`decisionConfidence`、原始 notes 和 complete flag；`rightsAllowed` 只能由 `SfxRightsPolicyPort` 对绑定 decision 机械派生，不能由用户勾选。前五项与 rights 全 true、confidence=high、complete=true 且绑定闭合时才派生 `usableAsLayer=true`；该 receipt 不授予 standalone/final production qualification。

不得另建权威 SQLite/JSON sidecar。缓存可以重建，但所有事实必须从 ProjectDocument 和 managed artifact 重验。

## 5. 路径与身份

- 对外只保存 managed relative ref 或 opaque token；
- 内部绝对路径在边界处 canonicalize；
- 所有 source/patch/executable/audio 记录 SHA-256；
- package hash 使用明确 canonical JSON 规则；
- raw file hash 与 canonical contract hash 分字段保存，不混称。
- rights evidence/license bytes、decision revision、义务、expiry 和 decision SHA 全部绑定；
- 全平台固定 `trainingIntakeAuthority=false`，不提供训练 route 或 project-store discovery。

## 6. 写前状态机

执行采用不可逆 write-ahead：

1. `planned`
2. 预检失败写 `preflight_blocked`，或成功写 `preflight_passed`
3. 原子持久化 `execution_started`
4. 调用引擎
5. `rendered` 或 `failed_after_start_non_retryable`

只有 durable record 明确停在执行前、且错误位于白名单，才允许新 attempt。执行是否已开始不确定时禁止补跑。

`composition_ready` 与两类 review 状态不属于 authoring job；domain router 只通过跨 owner hash reference 推进 system 或 general/game 后续。人工 intake 另用 `intake_planned | intake_blocked | source_selected | imported | import_failed`，不得复用自动执行状态。

## 7. 测试

测试也按 tranche 增长，不能在 Phase 1A 为尚不存在的 source/composition surface 写占位测试。

### 7.1 Tranche A

- schema unknown/duplicate/non-finite/invalid UTF-8 拒绝；
- engine manifest/receipt rebinding、实现身份漂移拒绝；
- exact event topology 不支持时不调用 adapter；
- ProjectDocument CAS conflict/restart/extension coexistence；
- `execution_started` crash window；
- relative path escape、symlink escape、absolute path、shell token 拒绝；
- model provider 和 procedural engine 身份不可互换；
- system candidate 绕过既有 Rust pipeline/review constructor 必须失败；
- engine operational state 不能因一个 exact cell 通过而全局 qualified。

### 7.2 Tranche B/C（只在对应 tranche 实施时）

- rights downgrade、source/executable drift 与 cross-owner dangling/rebound ref 拒绝；
- system rendered 后直接进入 existing system review、general/game 未取得 layer receipt 不得进入 composition；跨 owner 状态不能回写 authoring job；
- same bytes + renamed engine 不能得到新资格；
- 只有通过 domain router 并进入 general/game postproduction 的 first-party/manual/open source，才能进入各自 `ReviewedSourceAuthorityV2` 分支；system first-party candidate 始终留在 existing system authority；
- source eligibility review 与 final composition review 不能互相冒充；
- layer package rebind、重复 reviewId、双 POST、response 覆盖、非 high confidence 或任一 eligibility 字段为 false 时，`usableAsLayer` 必须为 false；
- cross-owner object 必须先存在，再在同一受控 CAS 或后续 event 中写 hash reference；启动重载拒绝 dangling/rebound owner ref。

## 8. 完成标准

Tranche A contract 与 registry 可在无任何工具安装时启动并报告真实状态，并支撑 Phase 2 单机制纵切；没有为了 Tranche B/C 写占位 schema。fake adapter 只存在于测试 composition；production constructor 不暴露伪造 `qualified` 的入口。
