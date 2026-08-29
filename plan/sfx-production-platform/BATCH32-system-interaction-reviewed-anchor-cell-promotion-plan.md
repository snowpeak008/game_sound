# Batch 32 — 系统互动已评审锚点单元提升计划

- 状态：`completed_seven_exact_cells_promoted_no_additional_human_review`；

## 0. 固定范围

本批只提升过去已经满足语义、结构、舒适度至少 3 和可用门槛的七个冻结单元：

1. `hover × neutral_clear--balanced`；
2. `progress_increment × neutral_clear--balanced`；
3. `workflow_step_advanced × neutral_clear--balanced`；
4. `delete_commit × neutral_clear--balanced`；
5. `panel_close × neutral_clear--balanced`；
6. `denied × neutral_clear--balanced`；
7. `achievement × neutral_clear--balanced`。

不生成新候选，不创建人工试听页，不重新打开 Batch 21、22、25；`select` 和旧 `progress_tick` 继续阻断。七个事件的其他 15 种风格不能由 neutral 单元外推资格。

## 1. 证据规则

- 每个单元必须绑定过去的人工响应 SHA-256、实际试听 WAV SHA-256 与原 renderer 版本；
- 生产实现必须复用原确定性配方，不能使用相似音频、改名或机器评分替代；
- 正式路径必须独立运行两次，且两次 WAV 都逐字节等于人工试听 WAV；
- authority 必须固定顺序、精确 7 条分母、`machine_scores_can_promote=false` 和 `qualification_granted_for_unlisted_cells=false`；
- Rust、Ajv、IPC 与 Desktop 必须公开同一事件集合和 neutral-only 边界。

## 2. 退出条件

- 7/7 生产 WAV 双运行稳定且逐字节等于评审锚点；
- 正式矩阵由 52 增至 59 个单元；
- 11 个扩展事件只允许 neutral，其余 165 个事件×非 neutral 请求/响应组合全部 fail closed；
- application、IPC、Node/Ajv、Python verifier、Desktop build 与 Rust workspace 全部通过；
- 用户不需要追加人工验收。
