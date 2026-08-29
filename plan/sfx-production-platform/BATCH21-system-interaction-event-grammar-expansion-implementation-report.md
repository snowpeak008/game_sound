# Batch 21 — 系统交互事件语法扩展实施报告

## 1. 当前状态

固定 6 组、12 条系统交互音效已生成，自动门禁通过，用户已完成固定分母听审。最终为部分通过：8/12 事件 grammar 可保留，但只有 3/12 同时达到舒适度至少 3；本批未授予整体事件扩展资格或稳定质量资格。

## 2. 实施内容

- 使用已通过的 `neutral_clear--balanced` Style DNA，隔离事件语法变量；
- 新增 10 条事件：hover、select、toggle on/off、panel open/close、progress tick、delete commit、denied、achievement；
- 复用 confirm 与 notification 两条 Batch 16 原音频作为回归锚点；
- 增加事件层级峰值，hover/progress 低于 select/toggle/panel，完成/危险操作/成就不超过 -8 dBFS；
- 生成可通过本地 HTTP 保存的 6 组评审页；
- 用户响应只能记录人工结论，页面和服务器都不能授予 qualification。

预生成检查曾发现“全部事件统一归一到 -8 dBFS”会抹掉轻重层级。该输出未交付，已移到 `outputs/sfx-batch21/system-interaction-event-grammar-discarded-pre-level-fix/` 隔离；正式 `v1` 按冻结的事件响度层级重新生成。

## 3. 自动结果

- event：12/12；
- technical：12/12 PASS；
- unique WAV SHA-256：12/12；
- Batch 16 anchor hash match：2/2；
- 最大组内绝对波形相关度：`0.13269475080431758`，低于 0.97 门槛；
- qualification：`false`；
- Batch 14–16 + Batch 21 Python regression：35 passed；
- Batch 21 focused byte-stable：PASS；
- Python compile、JSON parse、scoped diff check：PASS。

## 4. 绑定哈希

- plan SHA-256：`c05fca0aa435a4798af0c9e8b7665e95c86ae46714aa881de2ef5131261a4c7c`；
- generation manifest SHA-256：`bd2d21cc3cc39b8444e8afdccf18e9a92f71c66a4fb99138941c71c2aa218591`；
- review manifest SHA-256：`5d883c05b69fc0f73dc2494d340492f6e8fe902418b6f1c10e63ddf9315a3b10`。

## 5. 人工门禁后的处理

- 通过：再把对应事件加入 Rust enum、bounded resolver、IPC DTO、Desktop 标准模板和跨风格自动矩阵；
- 部分失败：只重构失败的语法，不追加随机候选；
- 大面积失败：停止正式接入，重新定义事件层级和交互语义；
- confirm/error/warning/notification 与现有 16 个 balanced 风格资格不受本批失败影响。

## 6. 人工结果

- semantic：8/12；
- structure：10/12；
- human marked usable：8/12；
- grammar accepted：8/12；
- production quality candidate（comfort >= 3）：3/12；
- mean comfort：2.416667/5；
- failed：hover、select、progress_tick、delete_commit；
- low-comfort grammar pass：toggle_on、toggle_off、panel_open、panel_close、notification；
- quality candidates：confirm、denied、achievement；
- `event_grammar_expansion_granted=false`；
- `system_interaction_stable_quality_granted=false`。

详细解释见 `BATCH21-system-interaction-event-grammar-expansion-human-analysis-report.md`。
