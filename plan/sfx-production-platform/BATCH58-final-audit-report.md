# Batch 58 — 系统音效生产 Registry Revision 最终审计

## 审计结论

PASS。P0 = 0，P1 = 0，P2 = 0。

本报告是当前主开发代理对最终工作树执行的代码、合同和回归审计，不冒充组织隔离的独立 reviewer。审计范围包括完整证据持久化、重启复核、target mapping、managed WAV reader、registry v2、revision compiler、event-score runtime、IPC/Desktop 入口和负向 mutation matrix。

## 核心结论

1. reviewed candidate 不再只有一组不可复算的摘要：anchor/candidate score、preflight、review pack 和 human review 正文全部归档，并由各自规范化 SHA 及交叉引用闭合。
2. 人工结论在试听前绑定一个公开 `eventId + styleId`；theme/style 映射由 checked-in authority 限制，不能借一次通过扩大到整套主题。
3. production revision service 会从 durable ProjectDocument 和 managed storage 重新取得事实，重跑 renderer/pipeline；不接受调用方提供 WAV、source hash 或 preflight 作为权威。
4. proposal 只允许 `replace_exact_cell`，绑定当前 registry SHA 与 current-cell snapshot；输出要求源码签入，Desktop/IPC 没有 apply 命令。
5. registry v2 对 30 个 cell、两类 binding 和计数做 truth closure。当前仍是 30 legacy / 0 event-score，现有 production bytes 未变化。
6. checked-in event-score cell 的 runtime 必须重验完整 lineage、preflight 和最终 WAV SHA；任一证据缺失或漂移都失败，没有 Generic/legacy fallback。

## 审计中发现并关闭的问题

最终人工代码审计发现，首版 durable bundle 已保存 anchor score 正文，却只冻结 candidate score SHA；攻击者若能篡改 ProjectDocument，可能替换比较基准而不直接触发 anchor identity hash。现已新增独立 `anchor_score_sha256`，由 pipeline 自行计算并写入 preflight、lineage 和公开 receipt；Rust 与 Node 在重启、proposal 外层重签和 registry runtime 三条路径均有 anchor body drift 负例。修复后重新执行全量与定向回归，全部通过。

## 最终验证证据

- Rust workspace：390 passed，0 failed，1 GPU-only E2E ignored；
- 系统音效 Node 合同：69 passed；
- ProjectDocument/音乐编排 schema：29 passed；
- Python Skill preflight：5 passed；
- Desktop production build：55 modules transformed；
- workspace check、cargo check、fmt check、diff check：PASS；
- renderer source SHA 与候选谱冻结值一致；
- registry v2 的 30 个 cell 去除新增 null lineage 字段后与 v1 cell 内容逐项完全相同。

## 有意保留的边界

- 本批只建立受控晋级机制，不把测试夹具或任何未真实试听候选写入 production registry。
- source-control check-in、代码审查和全量测试仍是 production authority 的最后一步；这是设计边界，不是缺失的自动化。
- Stable Audio 3 GPU E2E 与本批确定性系统音效 registry revision 无运行依赖，继续按既有条件 ignored。
- 后续真实声音是否好听仍由一次绑定目标的人工判断决定；机器负责消除重复的格式、漂移、伪造和越权验收。
