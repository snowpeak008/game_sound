# Phase 8：人工试听、学习与窄范围资格

## 1. 目标

把人工判断放到最早可回答问题的位置，而不是等十个阶段完成后才发现声音方向错误。所有质量和语义结论来自人工提交。

本 Phase 是横切 authority：

- **Q1**：Phase 2 首条 system candidate 后立即执行，决定继续/重做/暂停该机制；
- **Q2**：Phase 6 首个 composition master 后执行，决定是否值得扩展 processor、层数或第三方 adapter；
- 可选 provider benchmark 只有在 Q1/Q2 已存在 exact target 时才执行。

## 2. 送审资格

候选进入 review 前必须满足：

- intent/score/theme/engine/artifact/composition 全哈希闭合；
- audio artifact 严格解码与非静音；WAV 时再执行完整 RIFF/PCM 检查；
- domain-first、再按 source-kind 选择的技术 policy 通过；
- rights 允许项目试听；
- 没有同字节永久 reject；
- machine identity 与现有 stop ledger 没有阻断；
- package 明确 `productionReachable:false`。

技术 policy 先按 domain，再按 source kind。任何寻求 system-interaction 资格的候选，无论来自 first-party、GameSynth、manual 或 UI SFX，都只能走现有 system authority；若现有 Rust pipeline 不能承载 external/imported artifact，它只能是 benchmark/reference，不能写 `qualifiedExactCell`。仅非-system domain 才按 source kind：model provider 使用其 model-native/result/mastering closure；manual/GameSynth/open benchmark 只验证可观察的 artifact、来源、时序和用户 phase mapping，不冒充 renderer radiation receipt。

正式 general/game composition 前，每个 source 已在 Phase 6A 完成 versioned `source/layer eligibility` review 并取得 `usableAsLayer=true`。本计划禁止把完整 system-interaction cue 当作 layer，也不把 `productionUsable` 映射成 layer eligibility。本 Phase 只对 composition master 执行 `final exact qualification`。两种 review 不是同一状态。

## 3. 播放合同

- 每次用户操作只播放一遍；
- 播放结束后可任意次数手动重听；
- 不要求自动连续播放 N 次；
- 至少成功播放一次才能提交；
- 重听次数只记录为诊断，不作为 pass/fail 条件；
- browser-compatible derivative 与生产 artifact 分别绑定；答卷绑定 `{servedArtifactSha256,mediaType,codecOrContainer,artifactRole}`，WAV 时再绑定 `servedWavSha256`。

## 4. 评审字段

共同六维、tier、confidence、原始 notes 由新的严格版本表达，不能重解释现有通用 review v1 的五项用途判断/A-B/commercial readiness。system interaction 仍用现有唯一 review authority；其他领域各有 versioned source-eligibility 与 final-qualification schema。额外领域字段：

### UI/system interaction

- 事件是否与最近邻语义可区分；
- 是否抢占视觉/语音内容；
- 高频重复是否舒适；
- 是否像一个完整产品机构而非 generic beep/laser。

### 游戏技能/魔法

- 阶段拓扑是否完整；
- 能量是否从前段传到 release/impact/collapse/materialize；
- 尾部是否属于主事件；
- 是否出现枪、激光炮、进度条、音乐或无关 ambience 污染。

专项字段按 task topology 派生，不能要求没有 impact 的 shield collapse 填写 impact coherence。

## 5. 匿名比较

MVP 默认单候选 exact review，不为展示平台能力强制做多引擎比较。同一 spec 确有两个预登记候选时才隐藏 provider、价格、文件名与预期，并显示 outcome、因果阶段、机制/材料、目标身份和禁止解释。原始音量差异过大时可额外提供 attenuation-only level-match pair；pair 只产生偏好证据。只有被 exact 六维问题直接评分的 artifact 才能获得资格，不能把对 derivative 的结论转授给 raw master。

## 6. 资格公式

`humanHighQualityPass` 必须由冻结字段机械派生。默认需要：

- 六维全部 true；
- `qualityTier` 为 `solid` 或 `exceptional`；
- `decisionConfidence=high`；
- 领域专项字段全部通过；
- `humanReviewComplete=true`；
- response 与 package/served artifact/spec/engine/composition 精确绑定。

质量资格只写 exact supported item set。不能从一个 `select` 推断完整 UI 主题，也不能从一个 magic impact 推断完整游戏 SFX 域。

## 7. 学习与回归

- reject 保留为永久负向 regression；
- marginal 只能说明可继续研究，不能生产；
- 同字节不同批次人工标签冲突时排除 calibration/training，只做 package/response/presentation 的证据审计与冲突裁决；不得重新播放、重新资格或用新呈现覆盖旧答案；
- 原始 notes 只可总结，不能替用户补成结构字段；
- 人审经验可更新设计规则，但不得把具体第三方音频反编译成代码。

## 8. 停止规则

- 同事件两轮均被判同一错误类型：停止参数微调，重新设计机制；
- 多个“风格”被判几乎无差别：停止共享骨架扩展；
- 出现第二撞击、错误阶段、激光炮/音乐/人声污染：停止该 topology；
- 只有机器通过、无人耳提交：保持 unqualified；
- 用户完成一次审查后不自动生成下一条。

机械终态：

- same bytes，或 `candidateCoreIdentity` 相同：送审前 `blocked_same_identity`。core 使用以 `reviewKind` 与 `sourceKind` 为 discriminator 的 strict union；公共字段为 domain、scopeKey、score 与 seed/variation，每个 branch 精确要求一种 `renderedCandidateIdentity | patchRenderIdentity | compositionMasterIdentity`，并绑定 target artifact 与 production processor closure。禁止用 `targetMasterOrSourceIdentity`、`rendererOrPatch` 这类含糊 or-field；
- 人耳判同族：当前 pack 立即 `stopped_same_family`，其余 item 保持 unadjudicated；
- wrong causal logic：`return_to_event_score`；
- source pollution：`return_to_source_layer`；
- targeted repair 后仍 marginal：`retired_no_repeat_solicitation`；
- 同一 architecture 两次失败：`research_pause_architecture_failure`。

相同 engine/mechanism 但不同、且机器验证为真实 causal topology 的 cell 不自动阻断；若人耳听成同族，再触发 `stopped_same_family`。

播放呈现另存 `presentationIdentity=(servedArtifactSha256,mediaType,codecOrContainer,artifactRole,auditionTransformClosure)`。同一个 core 仅更换 WAV/MP3 编码、浏览器转码、artifact role 或 attenuation derivative，不能重开送审；真正修复必须产生新的 target revision。response 同时绑定 core target 与实际 served presentation。

每条 stop record 保存 scope key、round denominator、触发字段、package/response hashes 与 canonical error code；不能只在报告中写自然语言。

## 9. 完成标准

Q1 至少一个真实 system candidate 完成 write-once 响应；若 Phase 6 有 real source，Q2 至少一个 composition master 完成响应。全部 reject 仍可工程完成，但扩展轨和高级 processor 保持关闭，supported inventory 不增长，报告必须明确“闭环完成，声音质量尚未达标”。
