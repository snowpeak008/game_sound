# Theme vocabulary contract 修订稿(供用户审查)

```
documentId: timbre-sfx-theme-vocabulary-contract-amendment
documentVersion: 1.1
supersedes: 1(同路径,2026-08-23;v1.1 将"share the same base score"改为
      "share a score-family lineage, independent event-score identity",与语义初稿对齐)
note: 批准时内容 SHA 由外部批准清单绑定;再修订前必须先快照旧版
```

日期:2026-08-23
状态:`供用户审查,未经批准不进入执行`
目标文件:`.codex/skills/timbre-system-sound-design/references/theme-vocabulary-contract.md`
批准后由 Codex 落地到 skill 文件与 schema。

## 修订内容

替换现行合同第 14 行段落中的:

> Within a theme, events share material and delivery grammar but must not reuse a complete timing or pitch skeleton.

为以下文本(Codex 起草、双方收敛版,全文采纳):

> Within a theme, events share material and delivery grammar.
>
> Two event cells may share a score-family lineage only through a declared primary family-derivation edge; each cell keeps its own independent event-score identity (exact score hash). The derived cell's semantic attribute vector MUST differ from its parent exactly in the dimensions declared by that edge.
>
> The theme realization MUST bind every changed semantic dimension to an explicit audible cue, and bounded human review MUST confirm that the intended relation is perceptually distinguishable.
>
> Acoustic properties associated with unchanged semantic dimensions MUST remain within the family invariance tolerances. Exact equality of timing, pitch, or waveform is neither required nor sufficient.
>
> Events without a declared derivation edge MUST NOT reuse a complete action, timing, and pitch skeleton. Label changes, graph identifiers, or parameter changes without a declared semantic derivation do not create a new event cell.
>
> Exact reuse is not a family derivation: a reused slot points to an existing qualified cell and does not create a new derived cell.
>
> Cross-theme reuse of a complete primary material source, renderer, event skeleton, or undeclared fallback remains prohibited. Shared delivery utilities and the project-wide asset-management system are allowed.

## 关键语义(修订依据)

- "恰好只变化声明维度"约束的是**语义属性向量**,不是声学特征;
- 声学指标只要求未变化维度保持在家族不变容差内,不要求数学绝对不变;
- `reuse` 不是推导边,不生成新 cell;推导边生成新 cell,且关系必须经人耳盲听证明可辨;
- 跨主题仍禁止共享完整主材料源、renderer、事件骨架与未声明 fallback;交付工具链与全项目资产管理系统允许共享。

## 同步范围(批准后一并执行,不允许只改本合同)

1. `listening-gate.md` 机器门禁项 "at least one real causal-topology change for a theme-native expansion" 补充:有声明推导边的 cell 改为检查"语义向量差集精确等于 changedDimensions + 未变化维度落在 invariance tolerance 内";无推导边的 cell 维持原骨架禁令;
2. 标准(现行版)§7 与手册(现行版)§2 的对应表述与本合同一致;
3. Codex 落地的 catalog / profile / derivation-graph JSON Schema(见 DAG 语义初稿);
4. `theme-vocabularies` 与 `review-status` 状态文件在同一批同步(含 v1 审查稿 §9 指出的 Batch 64 前遗留项)。
