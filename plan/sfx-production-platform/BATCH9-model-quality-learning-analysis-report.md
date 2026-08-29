# SFX 大模型质量标尺分析报告

- 样本：固定 8 条，每场景中间 seed
- 人工可用：1/8
- 语义通过：2/8
- 结构通过：2/8
- 平均舒适度：1.25/5
- 自动组合门禁：TP=1 / FP=0 / TN=7 / FN=0
- provider 决定：`do_not_advance_unchanged`
- qualification：`false`

## 结论

1. 上一轮高质量 UI 来自确定性 DSP renderer；本轮来自 MOSS v2，生成机制不同，不是同一方法退化。
2. 七条不可用样本中六条被标记为 noise，一条为 wrong_material；唯一可用项是 steady machine-room ambience。
3. Signal QA 与 Audiobox 在 8 条上全部通过，说明“格式正常/总体审美分不低”不能代表内容正确。
4. CLAP semantic margin 与人工可用性在本轮 8 条上完全一致；structural gate 能排除大多数离散事件错误，但不能替代语义门禁。
5. MOSS `do_not_advance` 保持不变。短促 UI 优先确定性合成；下一大模型只在开放、稳定纹理上进行 category-specific qualification。
