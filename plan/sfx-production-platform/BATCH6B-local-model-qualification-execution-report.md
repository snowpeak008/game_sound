# Batch 6B 本地 SFX 模型 Stage A 真实执行报告

- 日期：2026-08-15
- 运行边界：用户已授权本机 GPU、固定 48 条真实生成、专用 output/evidence 写入与人耳双盲评审
- 最终状态：`diagnostic_complete_do_not_advance`
- Qualification：`false`
- Route upgrade：未执行

## 1. 冻结执行身份

正式运行使用：

- suite SHA-256：`ab70800fd7dbaffc57599f80e742c0d8fe6ce6d2f12001ded2cbb16babbdd321`
- internal plan SHA-256：`8bf337debed8548dff8915755713274cea8193c2ac3c95c291b4b51c80024efb`
- run-plan file SHA-256：`518649de866bf67ee6561d49f8dcd1a1c254a5167f064a878eb75b5e19f1619d`
- runtime profile：`sa3-small-sfx-posttrained-standard-8step`
- runtime profile SHA-256：`04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2`
- generation：8 steps、CFG 1.0、provider 默认 sampler
- frozen seeds：`104729`、`130363`、`155921`
- seed extension：`false`

审查前发现旧 calibration 的 50-step/pingpong 设置被误带入首次单条预检。该预检已整体归档为 `batch6b-stage-a-invalid-preflight-50step`，没有计入正式 48 条分母。正式输出目录从空状态重新创建，没有补种子或替换 trial。

## 2. 生成与技术 QA

正式 48 条全部获得终态：

- generated：48/48
- runtime failed：0/48
- raw WAV：48
- mastered WAV：48
- audit：48
- 自动技术 QA：36 pass / 12 fail
- generation manifest file SHA-256：`0982f578a93a151986180dc096d678d39f5c97978da6f45bbad9c925259695c3`
- generation manifest canonical bound SHA-256：`728e57bbb8b655a08dba4a7644c672fd2acbf5d8230b62f721d194208fda84d6`

12 个技术失败全部来自 `ui`，原因是 `presence_ratio`、`body_ratio`、`sub_bass_ratio`。所有文件均可解码；失败没有从分母删除。

## 3. 盲评包

48 条 mastered WAV 按同 scenario、同 seed、不同 Prompt strategy 配成 24 组 A/B。A/B 顺序由 plan-bound deterministic blind assignment 生成。

公开包不含 strategy、seed、prompt、provider/model/runtime、源路径或技术 QA 判定；私有答案表单独写入批准的 qualification evidence 目录。

- public package canonical SHA-256：`ba8b274528df4b5bbc75a58e0c4bf668a01b78761beacaee4a58601d8a28fdc7`
- public manifest file SHA-256：`99a0a9887bfe1ee1f486af2f0f7d495d129544e968ca7b94ee34489f4b86d781`
- private answer-key canonical SHA-256：`fe4055b23dde03b78a7514365f2cb0b1a7714ac52c6a1bde47fb133cd0b13067`
- private answer-key file SHA-256：`60ae7b68e132283b863b2dd8771aa16617c91726a8bd864e5fde693e55ede2a7`

浏览器实际验证 24 个 pair、48 个 audio metadata 全部加载，页面控制台无 error/warning。导出脚本的首次换行转义错误在交付前被浏览器验证捕获并修复；旧页面归档为 `batch6b-stage-a-blind-review-pre-ui-fix`，未用于最终人工提交。

## 4. 人工双盲结果

用户完成 24/24 组评审，review SHA-256 为：

`f75376bf3c75c1e39fd432bb25a20fca5bad3ce15eaaf6a2f7a52b6de3d10938`

结果：

- `neither`：21/24
- `tie`：3/24
- A preferred：0/24
- B preferred：0/24
- 人耳可用：6/48
- 平均目标匹配：1.54/5
- 平均音质：1.54/5
- 明确 unwanted artifact：12/48

主要主观反馈：

- `ui`：类似电锯声；
- `impact`：高频重复敲击并伴随很大噪声，或类似电锯声；
- `foley`：类似电锯声；
- forest ambience：只有白噪声，没有目标音色；
- machine-room ambience：6 条达到 4–5 分，是唯一稳定正向信号。

两个 Prompt strategy 的平均目标匹配、平均音质均为 1.541667，各自只有 3/24 样本达到人耳可用，且没有任何 pair 明确偏好某一策略。因此当前失败不能归因于单一 Prompt strategy。

## 5. 技术 QA 与人耳 QA 的冲突

36 条自动技术通过样本中，30 条仍未达到人耳可用，误乐观比例为 83.3%。其中 impact、foley 与 forest ambience 可在数值门槛上通过，同时在人耳评审中明显偏离目标或音质不可接受。

结论是：现有技术 QA 可以验证文件格式、削波和频谱数值边界，但不能作为感知质量或 intent match 的代理。该结果不会反向删除或篡改原技术审计；诊断报告显式保存两者冲突。

## 6. 四类 Stage A 决策

- `ui`：`do_not_advance`
- `impact`：`do_not_advance`
- `foley`：`do_not_advance`
- `ambience`：`do_not_advance`

机器房单场景的正向结果不足以代表整个 ambience 类别，因为森林轻风场景 3/3 pair 均为 `neither`。没有类别满足“两个代表场景均出现可解释稳定结果”的 Stage B 前提。

## 7. 退出结论与下一步

本轮 Batch 6B 已形成完整 Stage A 诊断，但没有任何类别进入 Stage B，且没有授予 provider/category qualification。不得追加 seed 来稀释本轮失败分母，也不得自动升级生产 route。

下一步应执行 Batch 7：选择第二个本地 provider，并用相同 provider-neutral intent、固定候选预算、技术审计和人工盲评边界做替换验证。当前 Stable Audio 3 Small-SFX 仅保留为失败基线；若后续开展 8-step runtime/profile 修复，应作为新的版本化实验，不能覆盖本报告。

## 8. Evidence

专用 evidence 根：`.project-evidence/qualification/SFX-BATCH6B-stage-a-v1`

包含：

- 正式 run plan；
- generation run state 与 generation manifest 冻结副本；
- private blind answer key；
- 完整 human review；
- `ui`、`impact`、`foley`、`ambience` 四份 JSON/Markdown diagnostic report；
- 总结 JSON/Markdown report。

该流程没有运行会重写 PX-088 evidence 的聚合 `npm test`，PX-088 不在本批写入范围。

## 9. 最终验证

- `cargo test --workspace --locked --offline`：342 passed / 1 个 GPU E2E ignored；
- Stage A Rust diagnostic compiler focused：1 passed；
- Stage A Python execution/blind/finalizer strict tests：6 passed；
- Batch 6 Node/Ajv：4 passed；
- run-plan exporter `cargo check`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `git diff --check`：PASS；
- 最终 blind review 页面：24 pairs、48 audio metadata ready、0 console error/warning；
- PX-088 `contracts.json`：`6df32733c570f3b8c87f8c899bfb2ee938f01d864806ba5eff3930f8bd896b78`；
- PX-088 `manifest.json`：`e98725679b89417c75dda3f04f3e4c624e04a8ff5844b00302ac9987cfc26dd7`。
