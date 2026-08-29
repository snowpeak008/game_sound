# Batch 58 — 系统音效生产 Registry Revision 实施报告

## 结论

Batch 58 已完成“候选通过”到“单个正式 production cell 源码提案”之间的受控闭环。机器通过且人工明确确认的候选仍先保存为 `productionReady=false` 的项目资产；只有在完整证据、受管 WAV 和当前 registry 基线再次通过复核后，系统才会生成一个 `replace_exact_cell` proposal。该 proposal 不会自动修改运行时，也不能授予整套主题资格。

本批没有把任何新声音写入正式 registry。现有 30 个 production cell 的 renderer、WAV SHA、人工证据 SHA 与 binding kind 全部保持不变。

## 完整证据与重启复核

reviewed candidate lineage 现在保存并重新验证：

- 明确的 `eventId + styleId` production target；
- anchor score 正文与规范化 SHA；
- candidate score 正文与规范化 SHA；
- 机器 preflight receipt 正文与规范化 SHA；
- review-pack manifest 正文、package id 与规范化 SHA；
- positive human review 正文与规范化 SHA；
- renderer source SHA、managed WAV SHA 与 ProjectAsset identity。

`ValidatedProjectDocument::new` 每次加载都会重新解析全部正文，重算上述哈希并检查跨对象绑定。缺字段、旧格式、anchor/candidate score 漂移、preflight 漂移、试听包漂移、人工备注或结论漂移、target substitution、asset/media 不一致均 fail closed。

最终审计期间发现 anchor score 虽已归档但最初没有独立 SHA。该缺口已在定稿前关闭：`anchor_score_sha256` 同时进入 preflight、durable lineage、asset receipt、Rust/Ajv/Desktop 合同及负向测试，不能通过替换比较基准改变历史机器结论。

## 精确目标与主题边界

试听包在播放前即绑定公开 production target。当前只允许两个已建立原生证据的映射：

- `clean_digital -> crystal_tech--balanced`；
- `dry_tactile -> mechanical_tactile--balanced`。

soft/warm 暂停主题、错误 theme/style 映射、目标事件替换和未列出 style 均被拒绝。一次人工确认只能覆盖试听包中写明的一个 target cell，不能扩张到同风格其他事件，也不能把主题状态改成 qualified。

## Registry v2 与源码提案

新增 revision-aware production registry v2：

- `revision_number=1`，并绑定 v1 registry SHA；
- 30 个 legacy exact cells、0 个 event-score cells；
- legacy/event-score counts 必须由真实 cells 重算闭合；
- event-score cell 必须包含完整 reviewed lineage；
- `machine_scores_can_promote=false`；
- `automatic_apply_allowed=false`；
- `qualification_granted_for_unlisted_cells=false`。

`SystemInteractionProductionRevisionService` 从 durable ProjectDocument 读取 reviewed asset，使用受信 reader 重新读取并哈希 managed WAV，再用归档 anchor/candidate score 重跑完整 verified pipeline。只有重跑 receipt、renderer source 与 WAV bytes 全部一致，且 base registry/current cell/target 精确匹配时，才构造确定性 proposal。

`compile_system_interaction_production_registry_revision` 是纯函数：只生成下一版 JSON，不写文件、不切换运行时、不自动 apply。Desktop/Tauri/IPC 已接入 `build_system_interaction_production_registry_revision_proposal`，输出仍声明 `sourceControlCheckInRequired=true`；全仓没有对应 apply command。

## Event-score production runtime

正式 runtime 现在区分两类 binding：

- legacy cell 继续使用已冻结 renderer family 与精确 WAV SHA；
- event-score cell 必须包含完整 lineage，并通过 score-driven renderer 重跑 preflight 和最终 WAV SHA。

event-score binding 缺 lineage、score/preflight/review 漂移、renderer/source 漂移、WAV SHA 漂移都直接失败，不回退到 Generic DSP 或 legacy renderer。编译测试证明一个测试 proposal 可确定性生成下一版 registry，并从该 registry 重渲染出与 reviewed WAV 相同的 bytes；测试夹具明确不构成真实人工资格。

## 跨语言与存储边界

新增或升级了 target、review pack、human review、preflight、reviewed lineage、registry v2 与 revision proposal 合同。Rust serde、ProjectDocument validator、Ajv、IPC DTO 与 Desktop TypeScript 对 required/null/unknown/enum、target mapping、完整 evidence hash 与 source-control-only flags 保持一致。

`FilesystemSystemInteractionAssetWriter` 同时提供 verified reader：读取时重新校验 canonical managed path、data-root containment、文件类型、非空内容和 expected SHA。路径逃逸、错误 expected SHA 以及写入后文件篡改均有真实文件系统负例。

## 负向矩阵

已覆盖：

- stale base registry、未知 reviewed asset、错误 event target、越权 theme/style；
- anchor/candidate score、preflight、review pack、human review 的正文或哈希漂移；
- managed WAV 被替换、路径逃逸和错误哈希；
- proposal 外层重新签名后内部证据仍被识别为伪造；
- duplicate cell、虚假 binding counts、旧 v1 registry 冒充 v2；
- `automaticApplyAllowed=true`、theme qualification、未列出扩面；
- event-score cell 缺 lineage 或内容漂移后尝试 runtime fallback。

## 最终验证

- Rust workspace：390 passed，0 failed；1 个需空闲 NVIDIA GPU 的 Stable Audio 3 E2E ignored；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`、`git diff --check`：PASS；
- 全部系统音效 Node 合同：69 passed；
- ProjectDocument 与音乐编排 schema 回归：29 passed；
- Python Skill preflight：5 passed；
- Desktop production build：PASS，55 modules transformed；
- JavaScript workspace manifest check：PASS；
- renderer source SHA：`1991f5f352429a25360ea453e8c85ccb03fe55448cc511b8d0654fb8b141ba48`；
- registry v1 SHA：`29a04b78160837ba25928993271d3589285ea983e4144f1d3e07cd57affb33a0`；
- registry v2 SHA：`1ae2ea183474f8dc569876dc8eddfcf71e19c0125032fcdf259263351310e80d`。

## 资格边界

- 新 production cell：0；
- 新完整主题资格：0；
- 自动扩面：0；
- 用户试听请求：0；
- 下一次需要人工介入的时点：只有新的真实候选先通过机器闭环，并生成绑定一个明确 target cell 的试听包之后。
