# Batch 28 — 系统交互正式生产链人工验收分析

## 0. 结论

本轮为 **partial pass**：3/4 严格通过。整体 4 事件稳定生产声明不成立，唯一阻断项为普通通知。

| 事件 | 语义 | 结构 | 舒适度 | 可用 | 严格结论 |
|---|---|---|---:|---|---|
| confirm | PASS | PASS | 4 | 是 | PASS |
| error | PASS | PASS | 4 | 是 | PASS |
| warning | PASS | PASS | 3 | 是 | PASS；节奏偏慢建议 |
| notification | PASS | PASS | 2 | 是 | FAIL；不够干脆利落 |

## 1. 解释

notification 不是语义或事件次数错误，而是尾部/包络与整体动作感不够收敛。用户仍认为可以使用，但预先冻结的生产门槛要求舒适度至少 3，不能用 `production_usable=true` 覆盖 comfort 失败。

warning 达到最低门槛且可用，“速度稍慢”记录为后续非阻断优化建议；本轮不重做、不要求重复试听。

## 2. 产品动作

1. confirm、error 冻结为代表路径通过；
2. warning 保留正式资格，不因非阻断建议重开验收；
3. notification 降为 `production_revalidation_blocked`，从 Desktop 和公开 request/response 白名单移除；
4. 下一批只允许 notification 单事件包络/尾部修复；自动未能证明更干脆时，人工试听数量为 0；
5. select 和其他实验事件不受本批影响，继续保持未获资格。
