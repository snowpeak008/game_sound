# ADR-011：音乐编曲与质量 v2 合同冻结

- 状态：Accepted
- 日期：2026-08-10
- 决策范围：Batch 0 合同冻结；不实现 worker、MCP/IPC、桌面 UI 或运行时 validator。

## 背景

音乐任务的渲染、技术交付和“可作为当前项目使用的质量结论”是不同事实。现有单混音路线和通用 JobStatus::Succeeded 只能说明任务已渲染/交付，不能证明角色编曲、段落发展或人工听感已通过。

同时，产品模式、质量策略、渲染范围和密度曾有被单一 preview/sparse 词汇混淆的风险。需要先冻结本地严格合同，避免后续入口、worker 或总控以不兼容的字段绕过产品权限。

## 决策

### 1. 渲染成功与质量通过分离

保留通用 job/render 生命周期；新增独立 MusicQualityDisposition v1。渲染成功不得自动写成音乐最终通过。

冻结的质量状态为：

- planned
- rendered_pending_proxy
- proxy_rejected_needs_remediation
- proxy_inconclusive_pending_human_review
- proxy_passed_pending_human_review
- user_skipped_candidate
- human_accepted_for_project
- human_accepted_with_proxy_warning
- source_quality_90_candidate

### Batch 0 repair clarifications

ArrangementIntent v1 and MusicGenerationRequest v2 both require render_target. full_song requires null; section requires a safe section_id and a null role; layer requires the same safe section_id plus exactly one of rhythm, bass, harmony, motif_countermelody, texture_space, or transition_fill. The schema only freezes the target shape. Batch 1 must fail closed unless the section_id exists in the compiled section plan.

Both contracts bind reference_use in the same direction: scope none requires asset_id null, and every non-none scope requires a ProjectDocument asset UUID. Batch 1 must verify actual asset existence, rights, hash, quality scope, and admission, then require request and normalized intent reference_use fields to match exactly.

planned is a pre-render state and therefore has candidate_sha256 null. Every subsequent rendered, proxy, skipped, human-accepted, or source-quality-90 state requires a real SHA-256. Pending states (planned, rendered_pending_proxy, and all three proxy review states) require reviewer null and listened_complete false. user_skipped_candidate requires an explicit human reviewer but permits either listening-completion value; status, not reviewer fields, remains the sole authoritative disposition.

source_quality_90_candidate carries only structural lookup keys: aggregate schema id/version, review pack and aggregate hashes, candidate blind label, review-record schema id/version, and exactly two distinct review-record hashes. Batch 1's trusted resolver must load that pack, aggregate, and both records from trusted ProjectDocument state; verify their common pack; map the outer candidate SHA to the blind label; require aggregate outcome 90; require two distinct human reviewer IDs, review_complete true, completed_without_access_to_other_review true, matching blind item/audio SHA, and the existing score/disposition/veto rule. Caller-supplied booleans cannot upgrade a candidate.

Generation requests never expose client-provided seed or attempt ID. The local application owns them. It must treat the same request ID and canonical fingerprint as a replay (no new attempt); a user regeneration creates a new local seed and attempt while retaining earlier candidates. parent, supersedes, seed, attempt, compiler, intent, and plan belong in the persistent canonical fingerprint. Request parent, lineage parent, and supersedes relationships must remain consistent across the aggregate.

### Amendment 02: explicit vocal intent and bounded advanced controls

MusicGenerationRequest v2 and ArrangementIntent v1 carry the same required vocal_performance object. instrumental requires delivery null and foreground_priority none; lead_vocal or lead_duet requires one frozen vocal delivery and low, medium, or high foreground priority. The normalized intent copies the validated local choice field for field. Description, lyrics, mood, and Prompt Writer text never infer or override it. Lyrics remain independent creative text: an instrumental request may retain lyrics, but explicit presence and the internal instrumental parameter decide whether vocals sound. Vocal delivery and density are orthogonal, including restrained with balanced density and powerful or belting with an expert intentional-minimal request.

MusicGenerationRequest v2 also requires advanced_controls. simple and expert require null. advanced requires the strict steps, fixed-point guidance_milli, optional BPM, optional key signature, structured time signature, and lm_thinking object while remaining arrangement_guarded, balanced, full-song, and null-target. Vocal advanced requests require lm_thinking true; instrumental advanced requests may choose either boolean. Unknown controls and seed, attempt, candidate, structure text, instrument layer, model, worker, path, URL, command, SFZ, or arbitrary instrument identifiers are rejected. Local versioned compiler/profile defaults supply simple and expert values.

Advanced controls affect internal render parameters and the persistent canonical fingerprint, but never weaken the arrangement contract. Batch 1 must require request and intent vocal fields to match exactly and must include validated advanced controls or resolved compiler defaults in the stored fingerprint.

The expert workflow is ordered: local selection of style/profile, vocal performance, quality policy, and render scope/target; local ModelPack admission; Prompt Writer receives only user text and returns only prompt/lyrics; the application combines those texts with the local restricted values into v2; then local compilation proceeds. Prompt Writer cannot return or override vocal performance, advanced controls, BPM, key, steps, guidance, LM behavior, seed, route, or quality status. Advanced and simple modes do not call Prompt Writer.

### Amendment 02 repair: deterministic musical-form projection

MusicDesignPlan v2 musical_form is a deterministic projection, not a second editable source. musical_form.instrumental must equal whether generation_request.vocal_performance.presence is instrumental, and request and intent vocal_performance must be equal field for field. BPM is frozen as an integer in the inclusive 30–300 range: Rust controls use integer BPM and the canonical projection never introduces a decimal representation. For advanced requests, a non-null BPM requires bpm_start and bpm_end to equal that integer; a non-null key signature requires canonical key_center text in the form <tonic> <mode>; and time_signature is the canonical <numerator>/<denominator> text. The v2 form accepts numerators 1 through 16 and denominators 2, 4, 8, or 16.

For advanced null BPM/key and for simple or expert requests, the versioned compiler resolves profile defaults before writing musical_form. Those resolved defaults enter the stored canonical fingerprint. steps, guidance_milli, and lm_thinking stay in the request and internal projection rather than being duplicated in musical_form, but they also enter the fingerprint.

Batch 1 must reject every request/intent/form mismatch. It must not use musical_form to overwrite the request, infer missing intent, or silently repair caller payloads.

机器 proxy 只提供可审计的状态和警告，不能代替人工听审或生成 human reviewer。

### 2. 正交维度及模式权限

持久化合同一律使用 snake_case。未来 IPC/MCP transport 必须显式映射为 camelCase，不得在同一持久化对象混用两套键名。

两个正交维度固定为：

- quality_policy: arrangement_guarded | candidate_only
- render_scope: full_song | section | layer

product_mode 是 v2 request 的必填字段，schema 以条件约束冻结以下权限：

| 模式 | 允许质量策略与范围 | 密度 |
| --- | --- | --- |
| simple | 仅 arrangement_guarded + full_song | 仅 balanced-v1 |
| advanced | 仅 arrangement_guarded + full_song | 仅 balanced-v1 |
| expert | candidate_only + full_song/section/layer，或 arrangement_guarded + full_song | balanced-v1 或显式极简 |

极简的唯一 canonical 值是 density_profile_id=intentional-minimal-v1。任务书中出现的下划线写法不进入 schema；该值只可由 expert 显式提供非空理由。人声的 restrained、breathy、intimate 等表达不推导任何编曲密度。

### 3. 第一批风格与段落角色

style_profile_id 严格限定为七个已冻结 profile：

- rock-balanced-v1
- rnb-balanced-v1
- folk-balanced-v1
- rap-balanced-v1
- edm-balanced-v1
- mainstream-pop-balanced-v1
- pop-ballad-balanced-v1

SectionArrangementPlan v1 的每一个 section 必须显式写入 rhythm、bass、harmony、motif_countermelody、texture_space、transition_fill 六个角色。每个角色都有 presence、activity、register、foreground_role、entry_method 与 exit_method，即使该角色本段为 absent。

section 使用 48 kHz integer frame，并包含 density band、角色上下限、非响度 contrast_from_previous、vocal-space budget、transition windows、motif refs 与 observable-evidence 声明。unknown evidence 是允许且诚实的状态；不能因计划写了角色而宣称模型已执行。

### 4. Prompt Writer 保持文本边界

只有 expert 路径可在既有本地 ModelPack 准入之后调用 Prompt Writer。其返回边界仍只有 prompt/lyrics 文本；不得返回或决定模型、worker、路径、URL、命令、SFZ、任意 instrument ID、seed、BPM、段落执行参数或质量结论。

本 ADR 不将 Prompt Writer 的输出变成新的控制器，也不新增联网、下载或 runtime readiness 的 schema 常量。

### 5. 抽卡、候选谱系与人工边界

每次“再生成一个”必须创建新 attempt/seed，并携带可选父候选 hash；旧候选保留，不可覆盖。MusicQualityDisposition v1 将 prior_candidates_retained=true 设为合同字段，但实际不删除旧候选是状态库/文件系统的后续执行责任。

普通项目接受必须具有 reviewer.kind=human 与 listened_complete=true。如果保留 proxy 告警，唯一正确状态是 human_accepted_with_proxy_warning，且必须包含至少一个 warning code。

source_quality_90_candidate 不得由普通单人接受伪造。它必须引用既有 MusicQualityReviewAggregate v1 的 hash-bound、provenance-blind、双独立 human review 边界，且该引用声明两名独立审核者均完成。

### 6. 破坏性音乐 request v2

MusicGenerationRequest v2 是新音乐入口的唯一外部/应用 DTO。它不提供 legacy v1 music request 的兼容分支，也不接受路径、URL、worker、命令、SFZ、任意 instrument ID 或模型路径字段。严格 additionalProperties:false 使旧形状和未知控制字段被拒绝。

MCP 是 transport，不是额外产品模式；未来 MCP v2 必须映射到相同的 product_mode、style、quality policy、render scope 和密度权限。

### 7. ProjectDocument 是唯一编辑事实源

可编辑的 intent、section plan、request hash、route capability snapshot、candidate lineage、代理状态和人工 review 引用最终应嵌入 ProjectDocument.extensions["timbre.music-arrangement"]。本 Batch 只定义可嵌入的严格值合同，不改变 project-document.v1 的既有语义。

worker manifest、MCP response、外部 JSON 和 evidence 都是 hash-linked 投影或不可变证据，不能反向成为第二编辑事实源。

## JSON Schema 与后续 Rust validator 的边界

JSON Schema 已拒绝未知字段、非法枚举、文本越界、非安全 frame、0/负 end frame、错误模式组合、缺失角色、非 human reviewer，以及不带 review provenance 的 source-quality-90。

以下不变量需要后续 Rust semantic validator（并由 Batch 1+ 测试）：

1. 任意正 frame 的 end_frame > start_frame；JSON Schema 只能表达 end frame 必须为正，不能标准地比较两个动态字段。
2. section 和 transition windows 的连续、有序、无重叠、位于父 section 内，以及总 frame 与目标时长一致。
3. active_role_floor <= active_role_ceiling、role presence/activity/entry/exit 的语义一致性，以及 balanced/minimal 风格模板的真实角色下限。
4. ArrangementIntent、request、section plan 与 disposition 的 ID/hash、mode/style/policy/scope 一致性。
5. route readiness、ModelPack/rights/reference admission、计划角色与实际 worker event manifest 的闭合；schema 不得将本机 ModelPack ready 硬编码为真。
6. attempt 的父代确实存在、旧候选未被覆盖，以及 source-quality aggregate 的实际候选、pack hash 和双人记录确实匹配。

## 后果

后续实现必须把所有入口收敛到同一后端 compiler 和 semantic validator。guarded 路线若不能兑现已冻结角色合同，应 fail closed；不得静默降级为单混音并把 render success 标成最终质量通过。

本 ADR 不批准任何模型生成、人工听审、质量结论、发布、许可动作或网络扩张。
