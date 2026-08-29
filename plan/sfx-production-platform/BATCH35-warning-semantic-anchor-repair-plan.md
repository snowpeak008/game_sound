# Batch 35 — 系统警告语义 anchor 修复计划

## 1. 目标

Batch 34 已将 `warning` 整体从正式生产能力中下线。本批不恢复跨风格、不调整 palette，也不把机器指标解释成人工语义证据；唯一目标是重新建立一个中性、清晰、可重复的系统警告 anchor。

## 2. 根因

旧 warning 使用三次间隔较慢、音高轻微下行的 tonal pulse。该结构能通过 onset、响度、稳定性等机器门禁，但与普通通知、操作反馈的听觉语法过于接近，不能可靠表达“需要立即关注”。Batch 33 的人工反例已经否定其语义资格。

## 3. 有界修复

只生成三个 deterministic Rust DSP 候选：

1. 快速三段注意提示；
2. 高频/低频交替报警提示；
3. “短、短、长”的明确注意节奏。

三者都限制为 48 kHz stereo PCM24、短于 1 秒、峰值约 -9 dBFS，无语音、无素材、无模型、无长 siren、无音乐旋律。自动门禁只验证格式、安全、结构、byte stability 和候选差异，`machine_scores_can_promote=false`。

## 4. 人工边界

审核页面固定三条，只询问：是否一听就像系统警告、节奏结构是否成立、舒适度、是否可正式使用。用户可以全部拒绝；审核响应本身固定 `qualification_granted=false`。

若至少一条通过，后续批次才能把胜出 anchor 接入 neutral warning，并重新冻结 authority；跨风格 warning 仍保持 blocked。若全部失败，本批结束并记录失败，不自动继续生成更多版本。

