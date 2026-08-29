# Batch 66：系统音效独立动作原子渲染与重新验收实施报告

日期：2026-08-23  
状态：`human_rejected_perceptual_nonindependence`  
生产授权：否  
validated action library 写入：否

## 0. 人工判定与纠正

用户在 2026-08-23 试听后明确判定：四条候选“还都是旧的音效切开的”。该判定关闭本轮，
不再要求用户填写 Batch 66 页面，也不生成伪造的逐项人工回执。

开发实现曾把“没有读取或裁切源 WAV、由独立 Rust 函数重新渲染”错误等同于“声音内容独立”。
这是定义错误：实现来源独立不等于听觉事件独立，WAV SHA 不同也不等于获得了新动作。

只读诊断进一步确认：

- `data_register` 与 Batch 65 旧片段最佳对齐绝对波形相关约 `0.942513`；
- `checksum_settle` 与 Batch 65 旧片段最佳对齐绝对波形相关约 `0.993621`；
- 两项直接复用了旧相位的 `812 Hz / 608 Hz` 载波、`155 ms / 385 ms` 时长和调制参数；
- `muted_contact` / `latch_commit` 虽换成状态渲染器，仍继承旧 `item_docked` 的
  “接触 -> 卡扣”内部语法，因此人耳仍会把它们理解为旧完整事件的两个部分。

相关性只用于定位实现复刻，不能替代或推翻人工听感。Batch 66 全包保留为永久负向回归证据，
本地试听服务已经停止。

## 1. 纠正的问题

Batch 65 把 A 级完整事件的相位裁成四个 WAV。该方法只证明“片段可以被播放”，没有证明：

- 动作能从时间零独立生成；
- 动作有自己的事件分数与因果边界；
- 动作能在没有原完整事件上下文时被理解；
- 动作能被系统单独调度。

用户判定前两项可接受、后两项完全不合格，暴露了相位时长差异：两个 clean-digital 相位本身
已有 155 ms / 385 ms 的完整动作演化；两个 dry-tactile 有效瞬态各只有约 14 ms，裁切后只是
撞击加尾部，不是独立动作。

Batch 66 尝试废弃“裁切等于原子”的假设。四项确实由 Rust 从各自事件分数直接生成，运行时不读取
源 WAV；但它继续复制了旧锚点的相位身份、参数和因果语法，因此没有解决听觉上的切片问题。

## 2. 四项候选设计（已否决其独立性声明）

| 动作 | 独立可听因果 | 源机制 | 声明有效窗口 |
|---|---|---|---:|
| `data_register` | 单个数据单元被短促登记 | FM operator graph | 155 ms |
| `checksum_settle` | 校验结果衰减并稳定落定 | FM operator graph | 385 ms |
| `muted_contact` | 柔顺表面压缩，把能量连续传入阻尼模态并停稳 | modal resonator | 210 ms |
| `latch_commit` | 机构预行程、越过卡点、一次落座，来自同一单调位置状态 | mass-spring state | 200 ms 可听窗口（另有 30 ms 亚阈值状态预载） |

前两项所谓“保留听感目标”实际构成对旧相位的近复刻。后两项虽不再使用 14 ms noise contact，
但仍只是在同一旧事件内部扩写接触和卡扣两个阶段。四项均不能作为独立动作原子写入动作库。

## 3. 可执行身份与门禁

- renderer：`SystemInteractionAtomicActionCandidateRenderer`；
- renderer source SHA-256：`e4f35a7155f37407d6747b4136d11dd4c2d3bec3c786cf30773ea9f1c923de0a`；
- 每项有独立 `SystemInteractionEventScoreV1`；
- 每项必须通过 `SystemInteractionCandidatePipeline`；
- clean-digital 与 dry-tactile 分别由正式 `SystemInteractionCandidateReviewPackV1::build`
  构造 Rust 权威评审包；
- 聚合页面只引用这两份已绑定包，不自行授予机器权限；
- 14 ms 裁切分数、改标签冒充和复合分数伪装均有真实 Rust negative test；
- 所有候选 `productionReachable=false`、`combinationAuthorizationGranted=false`、
  `validatedLibraryWriteAuthorized=false`。

## 4. 已关闭的验收包

- 路径：`outputs/sfx-batch66/system-interaction-independent-atomic-action-review-v1/`；
- package ID：`system_interaction_atomic_candidate_6551739ffbaf1290`；
- content SHA-256：`6551739ffbaf1290c42209501db0e6a49d3e80ece9e486fa4dcea3ff9dcc47dd`；
- 四条候选 WAV SHA-256：
  - `data_register`：`002cf0826a3e08a7708ccf792cd78bcdedf49ea7570273db4ffb56f9fe876982`；
  - `checksum_settle`：`0ab03a8f40f275807ddb94ce13e77f19c976a385077ae0db633afe4682bb5737`；
  - `muted_contact`：`2181c563afe94f14922a9d4125480d18c6f06b95aa16ecb274c7dc0757c894bb`；
  - `latch_commit`：`b9047486436ee32788ad5a9f9d42d28382913f0868fe4e69e8839ef273c01083`。

该页面不再要求人工填写。包、WAV 与 manifest 只作为“代码独立但声音内容不独立”的负向证据，
不得生成 accepted receipt，也不得证明任意组合事件成立。

Batch 67 已进一步把这四个身份接入当前 candidate pipeline 的 fail-closed 门禁，返回
`action_ontology_forbidden_internal_phase`。Batch 66 renderer 仅为历史包的字节稳定回归保留，
不再是当前可送审的候选生成入口。

## 5. 实施范围

- `crates/application/src/system_interaction_atomic_action_renderer.rs`
- `crates/application/src/system_interaction_candidate_pipeline.rs`
- `crates/application/tests/system_interaction_atomic_action_candidate.rs`
- `crates/application/examples/system_interaction_atomic_action_candidate_review.rs`
- `tests/fixtures/sfx/system-interaction-event-score.atomic-*.v1.json`
- `schemas/sfx/qualification/system-interaction-causal-audibility-registry.v1.json`
- `schemas/sfx/system-interaction-atomic-action-candidate-review-pack.v1.schema.json`
- `schemas/sfx/system-interaction-atomic-action-review-submission.v1.schema.json`
- `tools/sfx/system_interaction_atomic_action_candidate_review.html`
- `tools/sfx/system-interaction-standard-contract.mjs`
- `tools/sfx/serve_local_blind_review.py`
- 当前主题词汇与 review-status 文件（记录人工否决，计数仍为 0）

## 6. 验证结果

- focused Rust 独立动作候选：2 passed；
- focused Node Stage 0 + Batch 65/66：8 passed；
- Rust workspace：413 passed，1 个需空闲 NVIDIA GPU 的 SA3 E2E ignored；
- Node workspace：452 passed，1 个 Windows symlink 权限 skipped；
- `npm run check:workspace`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- Desktop production build：55 modules，PASS。

## 7. 下一道门

暂停动作音频生成与人工试听。先重构动作原子的语义边界：

1. `data_register` / `checksum_settle` 退回 `data_sync_completed` 的内部 score phase，不再冒充可独立调度原子；
2. `muted_contact` / `latch_commit` 退回 `item_docked` 的内部 score phase；
3. 新原子必须先有独立的用户可观察触发、状态变化和完成结果，再设计完整的 onset/body/closure；
4. 禁止从已接受事件的相位名、时间窗、主要参数或完整因果顺序反向命名“新原子”；
5. clean-digital 先做动作本体与参考研究；dry-tactile 还必须先完成已授权/自录接触素材准入。

在上述语义/素材条件闭合前，不再制作新的试听包，不做音高、响度、时长、包络或 EQ 微调冒充新架构。
