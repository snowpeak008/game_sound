# SFX Production Platform Batch 11 — Woosh-DFlow 基础能力有界验收计划

- 状态：Approved for real execution（用户于 2026-08-16 明确要求生成并验收）
- Provider：Sony AI Woosh-DFlow public v1.0.0
- Source revision：`f6ff658efc6d63dee9959964cd75c63415910a19`
- 权重许可：CC BY-NC；本轮仅作非商业源码研究与能力评估，不授予生产或商业发布资格
- 问题：公开版 Woosh-DFlow 是否能在本机稳定生成三组基础音效，并值得替代 MOSS v2 继续开发？

## 冻结预算

本轮共 12 条，每个需求只生成一个固定 seed，不追加 seed，不在看到结果后修改 Prompt：

| 组别 | 数量 | 冻结场景 |
|---|---:|---|
| 魔法 / 科幻 / 特殊技能 | 4 | 奥术施法、能量护盾、传送裂隙、蓄力攻击释放 |
| UI / 电子脉冲 / 规则警报 | 4 | 正向提示、电子扫描脉冲、规则违规警报、危险锁定警报 |
| 燃烧 / 风雨持续声景 | 4 | 木柴燃烧、稳定降雨、强风、风雨雷暴 |

Woosh 官方公开模型以 5 秒训练片段和 501 个 latent frames 运行，本轮所有原始候选固定为 5 秒、48 kHz mono；交付审核前统一转换为 48 kHz stereo PCM24 并使用既有分类 mastering profile。DFlow 参数固定为 4 steps、CFG 4.5、renoise `[0, 0.5, 0.5, 0.3]`。

## 验收边界

- 这是 12 条基础能力验收，不是跨 seed 稳定性 qualification；通过也不能证明稳定生产。
- 12 条全部进入真实分母；runtime failure、OOM、无声、错误事件和不适用内容不得删除。
- 审核页隐藏模型内部路径、seed 和自动分数，但显示每条目标描述。
- 人工标签固定为语义识别、事件/持续结构、错误内容、听感舒适度和生产可用性。
- 本轮结束后必须形成 `advance_to_stability_pilot`、`do_not_advance` 或 `revise_runtime` 之一；不得无限补样。

## 后续判定

- 若 runtime 不能 12/12 完成：先修 runtime，不让用户验收技术失败条目。
- 若任一组 4 条中生产可用少于 2 条：该组不进入稳定性 pilot。
- 若某组至少 3/4 可用且没有系统性错误内容：该组才可进入后续两个场景 × 三 seed 的稳定性 pilot。
- UI 确定性 DSP 已获准入；Woosh 的 UI 结果只比较开放纹理能力，不自动替代 DSP route。

