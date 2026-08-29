# Batch 68：clean-digital 独立服务连接动作开发报告

日期：2026-08-23  
状态：`machine_candidate_closed_review_target_bridge_pending`  
生产授权：否  
当前需要人工试听：否

## 1. 结果

本批建立了第一个不从两个 A 级锚点拆解而来的动作候选：
`clean_digital/service_link_established`。

它对应项目内真实存在的产品行为：用户在 Provider 设置页主动执行 Prompt Provider 测试，
IPC 只有在远端连接和文本契约都通过后才返回成功，Desktop 随后显示可见成功信息。
该动作表达“外部服务当前已经接入并可接受下一次请求”，不表达数据同步、凭据校验、任务完成或后台健康轮询。

## 2. 冻结证据

- 产品行为 evidence：绑定 `ProviderSettings.testProvider` 成功/失败分支，以及 Microsoft 官方
  UI sound restraint 原则；
- 调度 evidence：绑定 `test_prompt_provider_response`、Desktop IPC Promise 与 fulfilled 分支的
  精确源码 SHA-256；
- 两份 evidence 都使用 strict Schema，项目源码 SHA 漂移、结论改写、action rebinding、
  自行写 quality/status 都会失败；
- ontology 通过 canonical evidence SHA-256 精确绑定两份 evidence。

官方指导只用于“有明确用户收益、短促克制、补充可见反馈、相关事件不连续碰撞”等约束，
不用于规定音高、音程或证明声音质量。

## 3. 动作与声音逻辑

动作本体：

1. 用户明确请求测试一个已配置服务；
2. 测试成功，状态从“本次交互尚未验证”变为“当前可连接且契约兼容”；
3. 用户得到一个可独立理解的“服务已接入”结果。

声音 score 只有一个连续阶段 `endpoint_coupling`：两个同时存在的数字端点频谱在同一激励中
形成耦合并共同收束。它没有 `data_register`、`checksum_settle`、第二次独立起音或完成铃声节奏。

第一次机器渲染检测到中段能量下穿阈值并再次起音，返回
`undeclared_or_missing_audio_onset`。实现没有绕过门禁，而是增加同一耦合状态内的连续能量模式；
修复后只保留一个检测起音，单连续动作成立。

## 4. 实施范围

- strict action evidence Schema；
- 两份真实 evidence authority；
- service-link ontology record；
- ontology-required identity policy；
- service-link event score；
- clean-digital service-link Rust renderer；
- causal-audibility registry entry；
- candidate pipeline 的 ontology-required bypass 阻断和 ontology-bound 执行入口；
- Rust/Ajv 正向、hash rebinding、源码漂移、身份漂移、近父相位重绘回归。

## 5. 当前阻塞

现有 `SystemInteractionCandidateReviewPackV1` 的 production target 仍使用旧
`SystemInteractionEventId` 枚举，其中没有 Catalog v1 的 `connect` 槽。把本动作伪装成 `Confirm`
虽然能够构造包，但会造成清单、设计与评审目标不一致，因此本批主动停止，没有生成试听目录。

下一步必须先让评审目标绑定 Catalog v1 的 exact `slotId=connect`，并保持旧包兼容；完成后才能构造
一次单候选有界试听包。

## 6. 当前真值

- A 级 native anchor：2；
- 完整主题：0；
- validated action：0；
- service-link machine candidate：1；
- 持久化试听 WAV：0；
- 当前需要用户试听：否。

机器通过只授权后续构造有界评审包，不授予 action library、主题或生产资格。

## 7. 验证结果

- focused Node Batch 61/67/68：13 passed；
- focused Rust ontology/registry/service-link：15 passed；
- Rust workspace：418 passed，1 个需要空闲 NVIDIA GPU 的 SA3 E2E ignored；
- Node workspace：454 passed，1 个 Windows symlink 权限测试 skipped；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `npm run check:workspace`：PASS；
- Desktop production build：55 modules，PASS；
- renderer source SHA 与 event score 绑定：PASS；
- `git diff --check`：PASS。
