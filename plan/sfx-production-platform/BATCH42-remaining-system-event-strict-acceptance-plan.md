# Batch 42 — 剩余系统事件严格验收计划

## 1. 目的

对当前正式软件 renderer 中尚未在最近独立批次逐项复核的 10 类核心系统事件进行一次固定分母人耳验收。该批不生成新候选、不调参、不自动追加，直接检验已经并入软件的 production bytes。

## 2. 固定范围

1. toggle_on；
2. toggle_off；
3. panel_open；
4. panel_close；
5. hover；
6. progress_increment；
7. workflow_step_advanced；
8. delete_commit；
9. denied；
10. achievement。

confirm、error、warning、notification、select 已有独立人工证据，本批不重复。

## 3. 判定

每条公开目标用途、触发时机、应有声音动作顺序与禁止误读。人工必须分别判断：

- 语义身份；
- 事件结构和动作顺序；
- 舒适度 1–5；
- 是否可直接用于正式系统交互。

任一条失败只说明该精确事件需要撤回或修复，不允许把整批平均分用于掩盖失败项。

## 4. 停止规则

- 固定 10 条提交后结束；
- 不自动生成替代候选；
- 机器检查只证明格式、稳定性和信号安全，不能代替语义判断；
- 人工响应本身不自动授予新资格。
