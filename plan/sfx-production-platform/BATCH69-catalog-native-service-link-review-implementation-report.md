# Batch 69：Catalog-native 服务连接试听桥接实施报告

> 2026-08-23 后续状态：本试听候选已被用户否决，`data_sync_completed` 的商业参考锚点资格也已撤销。本报告仅保留当时“机器允许一次有界人审”的实施事实；现行结论见 `BATCH70-service-link-human-rejection-and-clean-digital-anchor-revocation-report.md`。

日期：2026-08-23

## 结论

Batch 69 已完成 `clean_digital/service_link_established` 到批准 Catalog
`system_interaction_default_28@1.0.0 / connect` 的精确评审桥接，并生成一条有界人耳试听包。

本轮没有把候选伪装成旧 `SystemInteractionEventId::Confirm`，也没有修改历史
`timbre_system_interaction_candidate_review_pack_v1` 的 wire shape。旧枚举单元继续走
`SystemInteractionCandidateReviewPackV1`；Catalog 单元走新的
`SystemInteractionCatalogCandidateReviewPackV1`。

当前结论仍是：机器候选可供一次人耳验收，`productionReachable=false`，完整主题数 0，
validated action 数 0。人耳尚未提交，因此不产生新的 A 级事件或生产单元。

## 实施内容

### 1. Event-to-slot binding

新增 strict binding：

- binding：`clean_digital_service_link_established_to_connect_v1`；
- approval manifest：`system-interaction-standard-stage0-approval-2026-08-23`；
- Catalog/Profile：`system_interaction_default_28@1.0.0` /
  `flagship_general_system_v1`；
- slot：`connect`；
- candidate event：`service_link_established`；
- candidate score SHA：`4f22f38e5d5026d9712d09042ca84c5ca6e7e34125d4349cff2a8c49b2aec0d3`；
- action ontology SHA：`ddd5ed9cc001ac18a2715df2d78748c994cab48d2ec4de46f2e0e152b9e60a24`；
- binding canonical SHA：`778f223884b86381a58035a1815154d6ce58d838cefb741ba21f6f39dba6e875`。

Rust 构造器只接受应用内注册 binding。Catalog、Required Profile、slot、score、ontology、
theme/style 任一重绑都会 fail closed。

### 2. Catalog review pack 与人耳合同

新增 Catalog review target、candidate review-pack、candidate human-review 三份 Schema，Rust
`SystemInteractionCatalogCandidateReviewPackV1`、Node/Ajv 对等 semantic validator，以及本地
保存服务器的 Catalog response 分支。

一条 Catalog pack 只容纳一个 exact cell 候选。它只接受
`SystemInteractionCandidatePipeline` 产出的 opaque machine-approved candidate，不接受裸 WAV、
手写 receipt 或 Python 历史渲染输出。负面/边缘人耳结论可以保存为真实证据，但始终不能自授生产资格。

### 3. 试听包

路径：`outputs/sfx-batch69/clean-digital-service-link-catalog-review-v1/`

- package：`system_catalog_review_dedf5ba031781c9d`；
- package SHA：`dedf5ba031781c9d3199f403999590c5217170eef00e432f787929380f929092`；
- candidate WAV SHA：`2763ce24a1c2d42879d8e3846dff38a7226456211b4f8ad099e752d4b6849c71`；
- preflight receipt SHA：`f1e000b7685f0cf9c6e004528e69325a84713a5dbd1cc5892ec54fe100d327f1`；
- accepted anchor：Batch 52 exact `data_sync_completed` A-grade WAV；
- 当前本地保存服务：`http://127.0.0.1:8803/`；
- 预期保存文件：`human-response.json`（当前不存在，等待用户提交）。

试听页明确显示触发、用户结果、声音内容、时长、禁区和通过标准；左侧锚点不重新评分，右侧
`connect` 是唯一验收对象。

## 状态同步

- vocabulary 增加 `service_link_established -> connect /
  machine_approved_pending_human_review`；
- review status 改为 Batch 69 Catalog review ready；
- 删除 `service_link_review_target_catalog_bridge_pending`；
- 保留 `service_link_human_review_pending`；
- `human_review_required_now=true`；
- 下一授权动作仅为一次有界 service-link Catalog 人耳验收。

## 验证

- focused Rust service-link：3 passed；
- focused Node Batch 54/69：8 passed；
- Rust workspace：419 passed，1 个 GPU E2E ignored；
- Node workspace：457 passed，1 个 Windows symlink skipped；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `npm run check:workspace`：PASS；
- Desktop production build：55 modules，PASS；
- `git diff --check`：PASS；
- in-app browser DOM/health smoke：PASS。

Node 全量首轮唯一旧断言失败，是 Batch 66 测试把全局
`human_review_required_now=false` 写死；修订后断言变为“Batch 66 永不重审，但 Batch 69 新
Catalog 候选可以独立请求一次人审”，全量复跑通过。

## 下一步

等待用户在当前单条页面提交。提交后必须先核验 response 的 package/target/score/WAV/receipt
闭包，再记录人耳结论。失败或 marginal 不触发同页无限重试；solid/high-confidence 全正也只授权
后续 reviewed evidence 流程，不自动生产化或宣称完整主题。
