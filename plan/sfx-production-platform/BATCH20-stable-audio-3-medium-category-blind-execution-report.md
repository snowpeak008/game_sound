# Batch 20 — Stable Audio 3 Medium 类别能力盲听执行报告

- 状态：技术包与一次性人工盲听均完成；整模型不授予资格
- 日期：2026-08-21
- 资格：`qualification_granted=false`

## 1. 固定分母

生成前已冻结 4 类 × 2 seeds＝8 条：陶瓷杯放木桌、电弧脉冲、风吹松林、空铝罐压扁。所有条目使用 8 steps、CFG 1.0、空 negative prompt；没有看结果后换 Prompt、换 seed、补抽样或隐藏失败项。

冻结计划 SHA-256：`cd5f0e78ef6409fe118b43d63269d8ba81bfdbe1b84abc427817c96a8b78d814`。

## 2. 技术结果

- expected/terminal/generated：8/8/8；
- runtime failed：0；
- mastering technical pass：8/8；
- unique request fingerprints：8/8；
- unique mastered WAV SHA-256：8/8；
- 输出：48 kHz stereo PCM24；
- 公开 A/B 页面不显示 Prompt 或 seed，私有 answer key 绑定 trial、seed、request fingerprint 与 WAV SHA-256。

## 3. Windows 推理性能修复

首轮第 1 条在无 Triton 的 Windows 环境误入 `torch.compile(flex_attention)`，约 27 分钟仍未完成解码，已人工中断；当时只有 request JSON，没有半成品 WAV，也没有改变冻结输入。

官方 `transformer.py` 已定义无 Flash Attention 时的 Tier-3 `chunked-halo SDPA` fallback。Worker 现在在 `flash_attn` 和 Triton 均不存在时直接选择该官方 fallback，避免先做注定失败的 Triton 编译；同一串行资格批次还复用一次已验证模型会话，生产 sidecar 的单 job/进程边界保持不变。

修复后第 1 条真实总耗时 98.528 秒，其中初始化 62.505 秒、生成 33.385 秒；其余条目复用模型会话，总耗时 0.903–6.085 秒。8 个最终 WAV hash 全部不同，未出现错误结果缓存。

## 4. 人工边界

人工 A/B 盲听已提交并严格绑定解盲。页面只记录语义、结构、舒适度、当前需求可用性、跑题可转用性和偏好；没有直接授予资格。

## 5. 人工结果

- 原始人工响应 SHA-256：见 `human-analysis.json`，原文件保持不变；
- 语义通过：7/8；
- 事件结构通过：7/8；
- 无需重做即可用：5/8；
- 跑题后仍可转用：7/8；
- 平均舒适度：2.75/5。

按固定类别拆分：

1. 陶瓷杯放木桌：0/2 直接可用；A 更像真实拖动，B 只有两次触碰，停止推进此拟音场景。
2. 单次电弧脉冲：1/2 直接可用；两条语义和结构均通过，但只有 A 达到当前需求，保留为需 seed 筛选的候选路线。
3. 风吹松林：2/2 直接可用、舒适度均为 4；授予的只能是这个窄自然持续纹理的 source-development 结论，不能外推到雨、动物或全部环境音。
4. 空铝罐压扁：2/2 直接可用；语义和结构稳定，但舒适度为 3/2，需保留音色门禁，暂不视作完成抛光的通用生产路线。

## 6. 路由决定

整模型仍为 `available_unapproved`，`qualification_granted=false`。本轮不追加 seed：自然持续声景进入窄类别 source-development；具体材质变形保留音色门禁；电能技能只作为 seed 筛选候选；简单单声源拟音不推进。完整绑定与逐条解盲结果见 `outputs/sfx-batch20/stable-audio-3-medium-category-blind-v1/human-analysis.json`。
