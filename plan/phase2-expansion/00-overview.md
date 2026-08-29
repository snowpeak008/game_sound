# Timbre 阶段二 · 扩容与沉淀(总览)

> 2026-08-06 用户定的四条工作线。基础(纯电子合成 + 人声歌 = AceStep;真实乐器轨 = SFZ+sfizz)已定型,本阶段做**扩容 + 经验沉淀 + 清理**,不做底层重构。

## 三层音源现状(不变的地基)

1. **纯电子合成** —— AceStep(sft 档),已成。
2. **人声歌** —— AceStep 一次带出人声+电子(开 LM/thinking),已成,音色模版偏少 → W2 扩。
3. **真实乐器轨** —— SFZ + sfizz 无头渲染,已定案接受天花板(见记忆 real-instrument-track-sfz-ceiling)→ W1 扩容。

## 四条工作线

| 线 | 名称 | 一句话 |
|---|---|---|
| **W1** | 真实乐器轨扩容 | 加更多 SFZ 乐器,**只做混音/群奏铺底,绝不做独奏**;当前音色认了、不优化 |
| **W2** | 人声音色扩容 | vocalMode 从 2 档扩到多档,满足更多用户音色需求 |
| **W3** | 音乐设计经验 skill | 让 Codex 沉淀本地设计经验,适配各风格,供组 prompt / 指导模型使用 |
| **W4** | 垃圾文件清理 | 清掉根目录误建的空文件/乱码文件,让项目可辨认 |

## 建议顺序

1. **W4 先做**(独立、快、用户要"能看清")——先降噪。
2. **W3 打底**(设计经验 playbook 是 W1/W2 组 prompt 的依据)。
3. **W1 / W2 并行扩容**(都是往预设/翻译层加内容,W3 产出喂给它们)。

## 全局红线(所有线都不许碰)

- **音乐必须 sft 档,turbo 永禁**(记忆 music-must-use-sft-not-turbo)。
- **人声必须开 LM/thinking**;器乐才用无 thinking(记忆 acestep-vocals-need-lm-thinking)。
- **GPU VAE**,别设 CPU VAE(记忆 acestep-must-use-gpu-vae)。
- **基础设施层红线 AI 碰不到**:翻译层输出仍过 validate + DTO deny_unknown_fields,无 dit/turbo/vae/offload 字段(记忆 dual-mode-music-generation-shipped)。
- **真实乐器轨绝不做暴露独奏**(W1 硬约束,见 real-instrument-track-sfz-ceiling)。

## 交付方式

- Leader(Claude)规划、验收、清理已完成 worker 窗口;执行派 Codex。
- 每条线独立可验收,产物不 commit,留给用户 review。

分线细节见本目录 `01`~`04`。
