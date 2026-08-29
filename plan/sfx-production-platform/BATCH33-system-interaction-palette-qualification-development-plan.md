# Batch 33 — 系统互动音效 Palette 自动资格与有界人工校准计划

## 1. 目标

在不要求人工逐条试听 112 个候选的前提下，验证 Batch 16 已登记的七类非 balanced palette 是否形成真实、稳定、可复现的听感变化，并保持系统事件语义。

本批只建立候选渲染、自动淘汰和有界校准包；自动分数不能授予 production 资格。

## 2. 固定分母

- 16 个已人工批准的 archetype；
- 8 个 palette，其中 balanced 作为已批准基准，非 balanced 候选为 112 个 profile；
- confirm、error、warning 三个当前允许多风格的正式事件；
- 单次矩阵 384 条，其中候选 336 条；
- 两次独立渲染要求 384/384 音频 SHA-256 完全一致。

`select` 与其他没有跨风格授权的事件不进入本批，也不会因 palette 测试被间接解锁。

## 3. 自动门禁

1. registry、profile fingerprint、事件集合和固定分母 hash-bound；
2. 48 kHz / stereo / PCM24、目标峰值、无 clipping、无 DC 偏移、onset 数量与方向全部重验；
3. 每个非 balanced profile 必须保留至少四个 clamp 后真实控制差；
4. palette 的控制方向必须符合冻结定义，例如 bright 不得降低 brightness、compact 不得延长 decay/tail、spacious 不得缩小 width/tail；
5. 候选与同 archetype/same event 的 balanced 基准不得是相同音频，也不得退化成仅改名；
6. 三事件中的 palette 差异必须方向一致，不能只在单个事件偶然出现；
7. 机器发现失败时只淘汰或回到 DSP 修复，不创建人工试听包。

## 4. 人工边界

只有自动门禁全部闭合后，才从每个 palette 选择一个风险最高但自动通过的 archetype，形成 7 组 balanced/candidate A/B，共 14 个音频。人工只回答：差异是否符合 palette 名称、事件语义是否保持、是否出现刺耳/浑浊/拖尾等副作用。

人工批准按 palette 授权，不按 112 条逐个授权；任何未通过 palette 整组保持 `registered_unqualified`。production allowlist、Desktop picker 和公开 schema 在人工结果落盘前保持不变。

## 5. 退出条件

- 候选 runtime 与生产 runtime 隔离，且显式 `qualification_granted=false`、`production_exposure_allowed=false`；
- 两轮 384 条渲染、自动验证与 mutation tests 通过；
- 自动报告明确列出淘汰项、风险排序与是否允许创建 14 条有界人工包；
- 没有机器自动 promotion，没有扩大事件 allowlist，没有修改已批准 profile fingerprint。
