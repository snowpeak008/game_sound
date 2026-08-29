# Batch 14 — 系统交互音效风格统一测试实施报告

- 状态：自动矩阵 PASS；人工主题一致性 FAIL
- 日期：2026-08-16
- renderer：`procedural-system-interaction-renderer-v2`
- 模型依赖：无
- 当前 `style_standard_granted=false`

## 1. 实际矩阵

本批生成 4 个系统事件 × 3 个风格，共 12 个唯一确定性资产：

- 事件：确认成功、操作错误、系统警告、普通通知；
- 风格：柔和圆润、中性清晰、科技晶亮；
- 不生成随机候选、不使用 seed、不允许追加变体。

统一事件骨架固定为上行双音、下行双音、均匀三脉冲、单次柔和提示。风格仅改变整体音高注册与二、三次谐波比例。

## 2. 自动结果

- 单项 signal/structure：`12/12 PASS`
- 跨风格事件一致性：`4/4 PASS`
- 目标峰值：全部 `-8 dBFS`
- 跨风格 RMS spread：确认 `0.825236 dB`、错误 `0.600314 dB`、警告 `0.843021 dB`、通知 `0.702274 dB`
- 5 ms 活动区间检测容差：`4/4 PASS`
- 平均亮度代理：柔和 `0.060075789` < 中性 `0.065471232` < 科技 `0.076536848`
- 风格可分离性：PASS
- byte-stable 重跑：PASS
- manifest payload SHA-256：`6d2e030c2f1c1a9d62540b542f54430506d14313f67717f31adee7b3857de363`

Batch 13 + Batch 14 focused regression 为 `14 passed`，Python compile 与 scoped `git diff --check` 均 PASS。

## 3. 当前边界

自动结果证明统一的时间、语义、响度与技术标准可以跨不同音色风格执行，但不能替代人耳对主题一致性和产品适配性的判断。人工只需要完成一次主题检查：同一行是否仍表达同一事件、同一列是否形成统一主题、哪个主题适合作为默认系统音色。

人工结论前不得授予 style standard，不得接入 production route。若三个主题均不合格，修改应以 renderer/style token 新版本进入新的有界校准，而不是逐条音效无限调参。

## 4. 证据

- plan：`schemas/sfx/qualification/system-interaction-style-matrix.v1.json`
- renderer：`tools/sfx/render_system_interaction_style_matrix.py`
- tests：`tests/python/test_sfx_batch14_system_interaction_styles.py`
- generation：`outputs/sfx-batch14/system-interaction-style-matrix-v1/generation-manifest.json`
- review：`outputs/sfx-batch14/system-interaction-style-matrix-v1/review.html`

## 5. 人工结论

用户完成试听后的原始判断为：“未看出风格化，只看到同一个内容的音调变化，其他无变化”。因此：

- `style_perceptually_distinct=false`；
- `style_family_coherent=false`；
- `style_standard_granted=false`；
- disposition：`style_layer_failed_pitch_and_harmonics_only`。

自动亮度代理虽然能按柔和 < 中性 < 科技排序，但没有预测人耳可识别的风格差异，不能再作为风格通过的充分条件。当前 renderer 只改变 pitch scale 与二、三次谐波比例，事件包络、瞬态材质、调制、空间和尾音基本相同；自动一致性通过只证明基础语义骨架统一，不能证明风格化成立。

下一版本不得直接重跑完整 12 条矩阵。应先只制作三个风格锚点，每种风格一条相同事件，并要求至少在声源材质、瞬态、包络、调制/空间、尾音中改变四个可听维度；三条锚点经一次人工确认可明显区分后，才允许扩展回 4 × 3 矩阵。这样避免继续逐条无效验收。
