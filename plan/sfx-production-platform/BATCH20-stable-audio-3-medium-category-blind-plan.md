# Batch 20 — Stable Audio 3 Medium 有界类别能力盲听计划

- 状态：人工盲听已提交并完成绑定解盲；整模型不授予资格
- 日期：2026-08-20
- 模型：`stabilityai/stable-audio-3-medium`
- 目的：一次性确认四个窄类别的双 seed 稳定性，不授予整模型生产资格

## 固定分母

本轮在生成前固定为 4 类 × 2 seeds，共 8 条。不得在看到结果后换 Prompt、换 seed、补抽样或隐藏失败项。

1. 简单单声源拟音：陶瓷杯一次放到木桌上；
2. 一次性电能技能：设备释放一次电弧脉冲；
3. 持续自然声景：稳定中等强度风吹松林；
4. 具体材质变形：一个空铝罐被一次连续压扁。

固定 seeds：`2026082001` 至 `2026082008`。全部使用 Stable Audio 3 Medium 官方蒸馏工作点：8 steps、CFG 1.0、空 negative prompt。Prompt 使用 `TrackType: SFX`、1–2 个高密度素材描述句和整数 `Length`。

## 盲听规则

- 每类的两个 seed 以确定性 A/B 顺序呈现；
- 公开页面不显示 provider、模型、Prompt、seed 或本地路径；
- 人工分别记录语义可识别性、事件结构、舒适度、当前需求可用性和跑题后可转用性；
- 只有 8 条全部进入终态后才允许开始人工盲听；
- 技术失败、无法生成和人工失败全部保留在固定分母；
- 本轮完成后只形成类别结论，不自动追加第二轮。

## 退出条件

- 权重身份与 SHA-256 每条重验；
- 48 kHz stereo PCM24 与 mastering audit 闭合；
- review manifest、音频 SHA-256 与私有 answer key 绑定；
- 人工提交必须保存到项目目录并保持 `qualification_granted=false`；
- 未完成人工盲听前，Medium 继续保持 `available_unapproved`。

## 执行快照

- 冻结计划 SHA-256：`cd5f0e78ef6409fe118b43d63269d8ba81bfdbe1b84abc427817c96a8b78d814`；
- 8/8 真实 CUDA 生成完成，runtime failure 0；
- 8/8 mastering 技术门禁通过；
- 8 个请求指纹唯一，8 个最终 WAV SHA-256 唯一；
- 公开评审只盲化同类两个 seed 的 A/B 身份；用户已经明确知道本轮模型是 Medium；
- 人工结果已于 `2026-08-20T23:48:24.751Z` 提交；原始响应 SHA-256、音频、seed、请求指纹和私有答案键绑定全部通过。
- 8 条中语义通过 7、结构通过 7、无需重做即可用 5，平均舒适度 2.75/5。
- 类别结论：风吹松林 2/2 稳定可用；铝罐压扁 2/2 可用但音色舒适度偏低；电弧脉冲 1/2 可用；陶瓷杯放木桌 0/2 可用。
- 本轮不追加 seed，不把单个窄类别结论外推为整模型资格；`qualification_granted=false`，Medium 保持 `available_unapproved`。
