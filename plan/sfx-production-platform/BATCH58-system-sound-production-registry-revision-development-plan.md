# Batch 58 — 系统音效生产 Registry Revision 开发计划

## 目标

把 Batch 57 的“人工通过但仍非生产”资产接到一个严格、可重启、不可自批的单元级生产晋级流程。晋级只允许替换一个明确的 `event_id + style_id` cell；不得自动授予完整主题资格，不得扩大到未试听事件或其他风格。

## 当前缺口

- reviewed-assets extension 只保存 score/preflight/review 等 SHA，没有保存可重新规范化和复核的证据正文；进程重启后无法重新编译生产 revision。
- review pack 没有绑定最终公开 `event_id + style_id`，人工结论无法证明自己审核的是哪个标准模板 cell。
- production registry v1 固定 30 个 legacy cells、legacy count 也固定为 30；虽然枚举了 `event_score_v1`，实际上无法形成真实 revision。
- runtime 对所有 cell 仍先走旧 renderer family；即便手写一个 event-score binding，也无法按冻结 score/source 重新渲染。

## 实施范围

1. 将 anchor score、candidate score、machine preflight receipt、review-pack manifest、human review 与目标 cell 作为严格 evidence bundle 持久化到 ProjectDocument；每次 load 重算所有 SHA 和交叉绑定。
2. 在创建试听包前绑定明确的 production target，并通过 checked-in theme→style mapping 限制映射；target 必须在现有公开 event/style vocabulary 中。
3. 将 production registry 升级为 revision-aware v2：冻结 base/previous registry SHA、legacy/event-score counts、单 cell evidence bundle 和 `automatic_apply_allowed=false`。
4. 实现 production revision compiler：读取 durable reviewed asset、重新读取并哈希 managed WAV、用登记 renderer 重跑完整 pipeline、重绑人工证据，只生成下一版 registry proposal；不会在运行时修改 checked-in registry。
5. 实现 event-score cell runtime：只有 checked-in registry 中的严格 cell 才能按 embedded anchor/candidate score 重跑 renderer，并再次匹配 source/score/WAV/preflight/human hashes。
6. 增加 Rust/Ajv/IPC/Desktop 合同与负向矩阵：stale base、错误 target、theme/style 越权、WAV/source/score/preflight/review drift、重复 cell、整套主题扩面、旧 v1 伪造和 runtime fallback 全部失败。

## 明确边界

- 本批不把任何新声音写入正式 registry；现有 30 个生产 cell 的音频字节保持不变。
- 测试中的正向人工结论仅为单元测试夹具，不构成真实人工资格。
- production revision 必须通过源码变更/check-in 才能生效；Desktop/IPC 只能显示 readiness 或生成 proposal，不能自动 apply。
- 本批不要求用户试听。只有未来真实候选完成机器闭环后，才请求一次绑定目标 cell 的人工判断。

## 退出条件

- 重启后完整 evidence bundle 可重新校验，缺失或任一字段漂移 fail closed；
- revision compiler 能为一个测试 cell 生成确定性 proposal，并拒绝所有越权/漂移 mutation；
- 当前 30 个生产 cell byte-for-byte 不变；
- Rust workspace、跨语言 schema、Desktop build、fmt/check/diff 全部通过；
- 最终审计残余 P0/P1/P2 为 0。
