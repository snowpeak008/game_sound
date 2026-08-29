# Batch 56 — 正式事件谱与生产字节绑定实施报告

## 结论

系统音效研发 Skill 的事件谱现已进入正式应用合同。软件当前允许生成的 30 个精确 event/style 单元，也第一次统一绑定到当前 renderer family 和最终 WAV SHA-256。renderer 代码、路由或母带发生未登记变化时，预览/保存会 fail closed，不会把“仍有旧资格记录但声音已经变了”的资产写进项目。

本批没有生成新试听候选，没有要求用户人工验收，也没有授予任何新风格或完整主题资格。

## 正式 event-score 合同

- Ajv authority：`schemas/sfx/system-interaction-event-score.v1.schema.json`。
- Rust authority：`crates/application/src/system_interaction_event_score.rs`。
- Skill route：`.codex/skills/timbre-system-sound-design/references/event-score-contract.md`。

三端共同冻结：一至三段 causal phase、source kind/role、material motion、state model、transition energy、render functions、engine source SHA、noise weight/seed 和 candidate-to-anchor change dimensions。Rust comparison 与 Python preflight 使用相同的核心错误语义。

## 正式生产单元闭包

新增 `system-interaction-production-cell-registry.v1.json`，精确列出：

- 16 个 Batch 16 已听 confirm/style 单元；
- error、warning、notification 等 14 个 neutral-only 已听单元；
- 每个单元的 renderer family；
- 当前最终 production WAV SHA-256；
- human evidence SHA-256；
- binding kind 与 event-score SHA。

当前 30 个单元均诚实标记为 `legacy_exact_human_audio`，`event_score_sha256 = null`。这表示它们按听过的精确音频继续可用，但没有伪装成已经拥有新事件谱。registry 明确要求任何新增单元必须采用 `event_score_v1`，机器分数不能晋级，未列出单元不获资格。

Rust `resolve` 现在必须同时通过历史 qualification authority 与新 production registry；Rust `render` 会复算 WAV SHA 并核对 renderer family。只改 registry、只改 renderer 或只改旧 qualification 文件都不能单独扩大生产面。

## 资产 lineage

项目资产回执新增：

- `productionCellRegistrySha256`；
- `productionBindingKind`；
- `eventScoreSha256`。

Ajv、Rust IPC DTO 与 Desktop TypeScript 一致。Desktop 保存结果会明确显示“历史精确人工 WAV 绑定”或未来的“event-score 绑定”，不再把单事件可用误写成完整套装风格资格。

## 验证快照

- Rust application focused system-interaction：20/20 PASS。
- Rust IPC focused system-interaction：2/2 PASS。
- Batch 56 Node：4/4 PASS。
- Batch 41 asset lineage regression：2/2 PASS。
- Desktop production build：PASS，55 modules。
- `cargo fmt --all -- --check`：PASS（最终验证阶段复核）。

## 尚未完成

Goal 仍为 active。下一阶段需要让新候选只能通过统一 score-driven pipeline 进入 preflight/render/review，并补声音实际时间、未申报 onset/layer 和 renderer bypass 回归；当前完整主题资格仍为 0。
