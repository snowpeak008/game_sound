# Batch 50 — 产品化常规性校准与独立风格锚点实施报告

状态：`development_pack_ready_pending_human`。

## 1. 修复目标

Batch 49 已证明四套引擎彼此独立，但人工 4/4 判定声音奇怪、不可用。Batch 50 不再用音高、滤波或响度继续修改失败声音，而是保留引擎隔离、废弃旧 event score，并重新校准日常系统反馈的结构范围。

共同事件改为 `setting_applied`：用户提交的设置已被接受并生效。它是可能高频重复的普通产品反馈，不需要三幕叙事。每条只允许一到两个熟悉动作。

## 2. 只读开源参考校准

测量对象为 KDE Ocean、Ubuntu Yaru、Materia 三套成熟桌面声音主题各四条，共 12 条。参考仓库和冻结 commit：

- KDE Ocean `13ad78d18e844d0b0458ca1d71aa692ea093c845`；
- Ubuntu Yaru `45b7a1560651a1a43100963cdb4e49746d538a6f`；
- Materia `10d30e9a01af4dec6a9cf94317c9536fec5a24f4`。

外部音频只存在于系统临时目录。项目没有复制、改编、重新编码或分发参考音频，只保存结构测量 JSON。Materia README 标明原始音频 CC BY 4.0、仓库 GPLv3；Ocean 提供逐文件 SPDX license；Yaru 为多来源主题，故这些材料均只用于研究测量，不进入产品资产供应链。

总体观察：

- 完整时长中位数 `530.1 ms`；
- 有效发声中位数 `394.1 ms`；
- 明显 onset 中位数 `1`，总范围 `0–2`；
- 频谱可以因主题差异很大，所以频谱距离不作为风格或可用性证明；
- 产品化共同点是动作少、功能反馈短、衰减明确，而不是所有主题共享同一音高或音色。

测量证据：`outputs/sfx-batch50/product-conventionality-calibration/reference-analysis.json`。

## 3. 新锚点设计

四条使用独立 renderer module、graph ID 和 implementation SHA，只共享 PCM24 写入、DC/边界 fade、峰值/RMS 安全交付：

1. `soft_resonant`：柔和接触 → 圆润收稳；单组阻尼共振，删除三组连续展开。
2. `clean_digital`：数字确认 → 快速稳定；低 index 双算子 FM 单次确认，删除两次扫描和高频结晶。
3. `dry_tactile`：控件触点 → 闩锁落定；短聚合物接触，删除滑轨、扑翼和陶瓷式模态。
4. `warm_analog`：圆润确认 → 温和消退；单次谐波脉冲，删除连续抽象开合扫频。

四条总时长为 `340–540 ms`，有效发声为 `200–320 ms`，自动检测均为一个主要 onset。4/4 为 48 kHz stereo PCM24、byte-stable、技术门禁通过。机器没有授予审美、语义、风格或生产资格。

## 4. 新人工合同

页面不再只问“是否独立”。每条必须分别提交：

- 功能清晰；
- 因果顺畅；
- 主题独立；
- 舒适/无污染；
- 重复适用；
- 产品可用；
- 至少四个字的实际听感备注。

响应由本地 HTTP POST 原子保存到项目 `human-response.json`，不触发浏览器下载。任何单一正向维度都不能推导其他维度。

## 5. 边界

- 本批是四个开发锚点，不是四套完整主题；
- 本批不修改正式 Rust production renderer，不并入软件公开风格；
- 人工通过只允许进入每个主题的最小事件词汇扩展，不允许直接外推上百风格；
- 若仍出现“独立但怪”，停止同机制调参，返回物料/声音对象与事件 score 设计，不追加 seed 或候选。

## 6. 验收入口

目录：`outputs/sfx-batch50/product-conventional-style-anchor-v1/`。

本地页面：`http://127.0.0.1:8791/review.html`。

