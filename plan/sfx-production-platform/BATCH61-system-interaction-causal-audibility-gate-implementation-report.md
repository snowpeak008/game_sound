# Batch 61 — 系统音效因果阶段可听性门禁实施报告

## 结论

Batch 61 已把“事件谱写了多个动作阶段，但成品只听到一个触发、一个持续声团或一个无法解释的动作”从人工试听问题前移为机器阻断问题。Rust `SystemInteractionCandidatePipeline` 现在除既有 WAV、起音、阶段范围和 renderer 实现审计外，还必须绑定一份精确的因果可听性合同，并对实际 PCM 样本重算阶段可听性。任何失败均返回 `passed=false`、`reviewPackAllowed=false`，不能构建试听包。

本批没有生成新试听页，没有要求用户重复验收，也没有授予任何新 production cell 或主题资格。

## 新增因果可听性事实源

新增严格 schema 与 checked-in registry：

- `system-interaction-causal-audibility-registry.v1.schema.json` 冻结字段、token、阈值范围与 unknown-field 拒绝；
- registry 以 `(theme_id, event_id, engine_render_function)` 为精确身份；
- 每条记录必须按事件谱原顺序列出 phases 与相邻 transitions；
- Rust 还重验身份唯一、phase id 唯一、transition 必须连接真实相邻 phase、所有 min/max 顺序合法；
- registry 原始字节 SHA-256 为 `de2c8aa9047add90f378970764573f8197e6aa8a766d360faa195d408ffe3558`，进入成功 preflight receipt，阈值或登记内容变化会改变证据身份。

没有 exact registry 记录、phase/transition 绑定漂移或 registry 语义无效时，候选在 renderer 执行前 fail closed。

## 实际 PCM 门禁

Rust 解码真实 48 kHz PCM 后，以 5 ms RMS 窗口重算：

- 从首个到最后一个有效窗口的整体 active duration；
- 每个声明 phase 对完整候选的能量占比；
- 每个 phase 超过统一有效阈值的 active duration；
- 每个 phase 相对全局峰值的 peak RMS；
- 每一对相邻 phase 的 RMS contrast。

这些指标按 exact renderer/event 合同分别设限，不用一套全局阈值伪装所有系统事件。失败代码区分整体拖长、阶段无声、阶段能量不足、有效时长不足、相对峰值不足及阶段对比不足/过强，便于返回事件架构而不是 EQ、音高或响度修补。

## 人工否决反推机器回归

两份用户已经高置信度否决的真实 renderer/WAV 路径已从旧的“机器通过”测试改成永久 machine-blocked 回归：

- Batch 59 `dry_tactile / toggle_engaged / render_toggle_engaged_v2`：整体 active duration 超出事件合同，control/detent 阶段 RMS 对比不足；这对应用户听到一个连续但错误、近似压力释放的声团。
- Batch 60 `dry_tactile / toggle_engaged / render_toggle_bistable_snap`：第二阶段能量占比与相对峰值不足，且阶段对比超出合同；这对应用户只听到一个 engagement trigger，press/travel/detent/seat 没有形成完整事件。

两项集成测试均使用真实 renderer 生成并审计 WAV，而不是只用正则检查源码。它们同时断言 blocked outcome 不能转换为 review candidate，因此以后即使其它旧指标仍通过，也不能再次把同类失败交给用户发现。

## 跨语言与流程闭包

- preflight receipt schema 新增 `causal_audibility_registry_sha256` 与 `causal_phase_legibility_passed`；
- `passed=true` 强制 registry SHA 非空且 legibility 为 true；blocked receipt 强制 legibility 为 false；
- Rust serde、Ajv、Node mutation tests 与 Desktop TypeScript wire 类型已同步；
- 系统音效项目 Skill、event-score contract 和 listening gate 已更新：Rust 是唯一试听授权，Python 历史 preflight 即使成功也不能授予试听权；
- Skill 明确要求 active duration、phase energy/activity/relative peak 与 transition contrast 全部通过后才能请求人工语义判断。

## 最终验证

- Rust workspace：398 passed，0 failed；1 个需要空闲 NVIDIA GPU 的 Stable Audio 3 E2E ignored；
- timbre-application focused：191 passed；
- 系统音效 Node 合同：72 passed；
- Batch 57/58/61 定向 Node 合同：10 passed；
- Python Skill preflight：5 passed；
- Desktop production build：PASS，55 modules transformed；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`、`git diff --check`：PASS；
- `npm run check:workspace`：PASS。

## 保留的人类边界

本门禁能保证“实现是否兑现了设计中声明的可听阶段”，并能阻断已知的阶段塌陷、持续声团和时长失控。它不能凭数值证明一个音效符合人类熟悉的产品语义、材质联想、审美或长期舒适度。因此新的、机器通过的事件架构仍需一次有边界的人工试听；已经被机器识别的结构性错误不再反复交给用户验收。
