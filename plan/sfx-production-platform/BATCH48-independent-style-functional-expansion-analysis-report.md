# Batch 48 — 独立风格功能音效扩展人工终止与根因报告

状态：`rejected_by_human_architecture_invalid`。

## 1. 人工结论

人工在听取大部分候选后终止本轮，不再继续逐条提交：所谓四种新风格与此前风格没有形成独立声音语言，只是在同一类声音上做了有限的音色变化。16 条候选全部不得进入生产、不得作为风格锚点、不得用于宣称系统已经支持四套独立风格。

本轮没有 `human-response.json`，不是“尚待审核”，而是审核过程发现了矩阵级架构错误后主动停止。准备报告中的 `ready_for_fixed_16_item_human_review` 仅是历史快照，已被本报告取代。

## 2. 自动门禁为什么误导

自动分析曾证明：16 个 WAV 哈希不同、content profile / event structure / timing skeleton 标识不同、最大跨风格波形相关度为 0.116891937，且没有 clipping、DC 或活动区外声音。这些结论只证明文件和若干信号代理不同，不能证明人耳听到的是四套独立声音主题。

“低波形相关度”不是“独立风格”。不同频率、不同包络和不同脉冲位置足以显著降低相关度，却仍可能保持同一声源气质、同一合成手势和同一产品家族。

## 3. 代码级根因

Batch 48 的 16 个 cell 虽有不同 `StyleFunctionSpec`、`Archetype`、`StyleControls` 和时间区间，但全部经过同一条核心链路：

`render_system_interaction_style_function_candidate` → `render_samples` → `source_sample`

这意味着“风格”只是单一合成器内部的分支参数，而不是独立的声音引擎、乐器材质、事件配器与母带空间。计划文本宣称“不共享完整声学内容”，实现却共享了决定听觉家族的核心声源与渲染器；这是本轮的主要架构错误。

## 4. 开源资料验证

- [freedesktop Sound Theme Specification](https://specifications.freedesktop.org/sound-theme/latest-single/) 把声音主题定义为共享共同感觉或乐器集合的一组事件声音，并使用事件名到文件的映射、继承、显式禁用和缺失回退；主题不是一个全局振荡器的参数预设。
- [freedesktop Sound Naming Specification](https://specifications.freedesktop.org/sound-naming/0.2/) 把 Alert、Notification、Action 等功能事件作为独立语义层，说明“事件是什么”和“主题如何表达”必须分离。
- [KDE Ocean Sound Theme](https://github.com/KDE/ocean-sound-theme) 保留独立 LMMS 工程，使用并大量修改乐器预设；其一致性来自受控乐器、attack/release、空间和完整事件制作，而非只改音高或响度。
- [Ubuntu Yaru](https://github.com/ubuntu/yaru) 将声音作为独立主题组件，并通过策展多个明确来源构建主题；这说明真实主题可以拥有独立素材谱系，但素材授权和来源必须单独管理。
- [ZynAddSubFX](https://zynaddsubfx.sourceforge.io/Doc/) 明确区分 additive、subtractive 与 PAD 等合成引擎；[Csound 示例目录](https://csound.com/manual/misc/examples/) 进一步区分 FM、granular、physical modelling、waveguide 等生成家族。这些是架构级差异，而不是同一 source function 的枚举分支。
- [Microsoft sound guidance](https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-sound) 与 [Apple audio guidance](https://developer.apple.com/design/human-interface-guidelines/playing-audio) 都强调声音必须与操作因果和语义匹配、保持克制并避免过度使用；“新奇音色”不能替代功能逻辑。

本阶段只学习架构和评价方法，不复制、下载或并入上述项目的音频资产；若未来使用外部声音，必须先完成逐资产来源、许可证和再分发审查。

## 5. 本次流程错误与永久规则

1. 禁止再用“同一渲染器 + style enum/controls”宣称多个独立主题。
2. 波形哈希、低相关度、频谱距离、节奏标识只能作技术证据，不能批准风格独立性。
3. 每个主题必须拥有独立 engine implementation、signal graph、instrument/material palette、event score 和 mastering/space profile。
4. 主题不必支持同一份完整事件表；缺失事件必须返回 `unsupported`，不得静默回退或换皮补位。
5. 新主题先通过架构身份审计，再生成少量人听样本；不再让人工用大矩阵替架构找错。

## 6. 处置

- Batch 48：整体退役；
- 既有 WAV/analysis/manifest：仅保留为失败证据；
- `render_system_interaction_style_function_candidate`：继续保持生产不可达，不授予任何资格；
- 下一阶段：执行 Batch 49 的多引擎、主题自有事件谱与最小听审设计。
