# Batch 49 — 多 Skill 重构与独立引擎风格锚点准备报告

> 历史准备快照。人工已完成并确认四条均独立，但整体声音奇怪，4/4 不可用。终态以 `BATCH49-independent-engine-style-anchor-analysis-report.md` 为准。

状态：`superseded_by_human_analysis`。

## 流程重构

已建立项目专属 `timbre-system-sound-design` Skill，融合并纠正三个开源 Skill 的有效方法：

- UI Sound Design Skill：参考音分析、即时试听和显式实现规则；
- Godot Procedural Audio Skill：产品内语义锁定、跨主题重设计、确定性缓存与克制原则；
- Local Sound Effects Skill：声源/材质/动作/空间提示结构，仅保留给非系统拟声路径。

项目 Skill 明确禁止把“温暖/明亮/专业”等词直接降维成音高、响度或滤波器变体；不同主题必须有独立 engine module、signal graph、材质机制、event score 和污染规则。

## 本轮固定试听

共同功能：`device_added`，含义为“一个此前不存在的设备已经被系统接入并可被识别”。

只生成四条、每个引擎一条：

1. `soft_modal_v1`：柔和激励与三组模态共振；
2. `crystal_fm_v1`：三算子非整数比 FM 扫描与结晶；
3. `mechanical_physical_v1`：确定性导轨 stick-slip、触点与闩锁共振；
4. `warm_subtractive_v1`：带限谐波声源、动态减法滤波与轻度饱和。

四套源生成位于四个独立 Python 模块；只共享 PCM24 写入、DC 移除、边界淡化和安全峰值/RMS 工具。它们是开发原型，不是最终 Rust 生产实现。

## 自动门禁

- 候选：4/4；
- 技术通过：4/4；
- byte-stable：4/4；
- engine ID / graph ID / engine module / implementation SHA：全部唯一；
- 48 kHz stereo PCM24：4/4；
- sample peak：-8.80 至 -5.89 dBFS；
- RMS：-24.50 至 -21.14 dBFS（机械瞬态较稀疏，峰值保持同一安全区）；
- 自动主题资格：false；
- 生产可达：false；
- manifest content SHA-256：`0cbb1fc2342053d4b3748d390f118cd4c6a42ffd1e6fda17bcb4934181058116`。

## 人工问题

本轮不验收完整事件库，只判断：

- 四条各自声音逻辑是否成立；
- 四套是否真正来自不同声音世界；
- 是否仍有任意两套像同一声音的音色换皮；
- 是否存在无法解释的声音、污染、刺耳或重复疲劳。

若任意两套被判同一家族换皮，立即停止并返回 engine architecture，不调音高、响度、截止频率或混响继续伪装差异。
