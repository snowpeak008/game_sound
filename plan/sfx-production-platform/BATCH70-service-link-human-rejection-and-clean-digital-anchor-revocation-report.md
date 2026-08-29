# Batch 70：服务连接人耳否决与 clean-digital 锚点撤销报告

日期：2026-08-23

## 结论

用户明确否决 Batch 69 `clean_digital/service_link_established`：候选听感未达到商用目标，
后半段没有可理解的因果逻辑，无法使用。同时，用户明确否决继续把
`data_sync_completed` 当作试听参考；该声音本身听感差，反复作为所谓 A 级锚点已经形成
循环验证。

因此本轮不是参数返修，也不生成下一版：

- `service_link_established / connect` 判定为 `reject`，不授权新 cell；
- `data_sync_completed / complete` 的现行商业参考锚点资格撤销；
- `clean_digital` 当前支持事件清单归零；
- 全局现行 A 级锚点从 2 个降为 1 个，仅保留 `dry_tactile/item_docked`；
- Batch 69 加入永久负向回归集，但不用于阈值拟合或 holdout；
- `human_review_required_now=false`，不向用户自动索取重听；
- 本轮 8803 试听服务已关闭。

历史 Batch 52/69 音频、manifest 和旧判断均保留，作为“旧判断后来被用户撤销”的可追溯
证据；它们不再具有现行扩展、校准或生产授权。

## 用户证据闭包

用户原话已原样冻结在：

`outputs/sfx-batch69/clean-digital-service-link-catalog-review-v1/human-package-rejection.json`

- record SHA-256：`96b131ede71f46b1835df9d89bc90683a8e4cfadb310f447c79d61b834050547`；
- package SHA-256：`dedf5ba031781c9d3199f403999590c5217170eef00e432f787929380f929092`；
- candidate WAV SHA-256：`2763ce24a1c2d42879d8e3846dff38a7226456211b4f8ad099e752d4b6849c71`；
- score SHA-256：`4f22f38e5d5026d9712d09042ca84c5ca6e7e34125d4349cff2a8c49b2aec0d3`；
- preflight receipt SHA-256：`f1e000b7685f0cf9c6e004528e69325a84713a5dbd1cc5892ec54fe100d327f1`；
- reference WAV SHA-256：`9cd341d9cbb4a56a679c5fe7cef6749299b26e27fe272bfe9fac66f190f062a2`；
- 自动 qualification：false；
- 自动 retry：false。

没有根据用户的一句话虚构六维 checkbox、置信度或精确评分。

## 根因

1. 旧的 A 级判定被错误地长期提升成“商业级参考”。历史某次通过不等于永续授权，尤其不能覆盖用户后来明确的质量否决。
2. 后续候选围绕坏锚点设计，形成循环：机器只证明格式、能量与相位存在，参考对比又把旧锚点当正确答案，因而无法发现整段听觉逻辑本身不成立。
3. `service_link_established` 的后半段虽通过相位能量门禁，却没有在人耳上形成“连接已经稳定建立”的必然结果。机器可听性不等于事件因果成立。
4. 在缺少真实产品参考语料的情况下继续合成，只会产生可测量但不可信的声音，并重复消耗人工验收。

## 合同修正

- gate dataset registry 从 8 条增为 9 条永久负向回归；
- calibration A-grade anchors 从 2 条降为 1 条；
- schema、Rust authority 与 Ajv/Node 对该事实保持一致；
- vocabulary 将 `data_sync_completed` 标记为历史锚点、人耳撤销商业参考资格；
- review status 将 Batch 69 标记为人耳否决，并关闭当前人审要求。

## 下一授权动作

`clean_digital` 不得立刻再渲染。下一步仅允许：

1. 建立独立于现有合成结果的系统产品声音参考语料；
2. 重新冻结一个简单、单结果、没有装饰尾段的事件 brief；
3. 先证明材料机制和事件 score 的因果关系，再由 Rust pipeline 生成最多一个候选；
4. 新候选不得携带或对照 `data_sync_completed`，也不得复用其完整动作、时间或音高骨架。

在新的 solid/high-confidence 人耳证据出现前，`clean_digital` 没有商业锚点、没有已支持事件、
没有完整主题。

## 验证

- focused Node（Stage 0、Batch 54、Batch 69）：19 passed；
- focused Rust `system_interaction_standard`：9 passed；
- `cargo fmt --all -- --check`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `npm.cmd run check:workspace`：PASS；
- `git diff --check`：PASS；
- 8803 review process：stopped；
- 8803 listener：absent。
