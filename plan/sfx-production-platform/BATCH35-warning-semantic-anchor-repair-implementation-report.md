# Batch 35 — 系统警告语义 anchor 修复实施报告

## 1. 当前结论

旧 warning 未被恢复。已生成固定三个中性警告语义候选，等待一次有界人工验收；人工响应本身仍固定 `qualification_granted=false`，正式 production scope 继续按 Batch 34 的 28 个 cell 执行，warning 全部 blocked。

## 2. 修复方向

不再把旧“三次较慢下行音”继续调速或换音色。本批分别实现：

- 候选甲：快速三段注意提示并以更坚定的低位收束；
- 候选乙：高低交替报警节奏并以低位停止；
- 候选丙：短、短、长的明确注意节奏。

三个候选均由 `system_interaction_warning_semantic_repair` Rust example 确定性生成；没有模型、外部素材、语音、长 siren 或音乐内容，也没有接入 production renderer。

## 3. 自动门禁

Run A/Run B index SHA-256 均为：

`21c08d3878a571b211ce5aeb92a5f860c3bb80d3d368046fc357abccd429a7ec`

三个 WAV SHA-256：

- 候选甲：`d90613f4f273837d1d70d3037de64ea9ed519f729d25713076ff62561393e16f`；
- 候选乙：`ae0d1b8e6e3eedfd2646903ccc42d2bda2778d23bfadbed62eac791b15890e53`；
- 候选丙：`cd631f86b56c73db4a124ad678eaf4946946434be331c5e12b922cebc07220ea`。

3/3 byte-stable、3/3 unique、3/3 48 kHz stereo PCM24、3/3 signal safety、3/3 onset structure 通过。时长分别为 720/820/760 ms，峰值均约 -9.0 dBFS。自动报告明确记录 `semantic_identity_machine_proven=false` 与 `machine_scores_can_promote=false`。

## 4. 人工包

审核目录：`outputs/sfx-batch35/warning-semantic-run-a/`。

- automatic analysis SHA-256：`341b922e30370ae946913013137bf8beb82a022ee27f79616b8f91cb3a569025`；
- review manifest SHA-256：`56cd9c0fd3cdb95a5e0a545e55c51322312ef416c784f4094ce8135eff64364e`；
- 页面固定三条，可全部拒绝，不追加候选；
- 本地审核服务：`http://127.0.0.1:8781/`；
- 保存目标：同目录 `human-response.json`，不使用浏览器下载目录。

页面已经过真实浏览器检查：三个 `<audio>` 均完成加载，时长与 720/820/760 ms 合同一致；空表提交被必填门禁拒绝。当前等待用户人工提交。

## 5. 验证

- Batch 35 Python：3 passed；
- Rust example compile/test：通过；
- application Rust：160 passed；
- 双轮真实 Rust 渲染和自动分析：通过；
- `cargo check --workspace --locked --offline`、`cargo fmt --all -- --check`、`git diff --check`：通过。

## 6. 后续门禁

提交后只做一次严格分析：

1. 绑定 package/item/audio hash 与固定三条分母；
2. 语义、结构、可用性任一失败的候选不得晋级；
3. 若至少一条合格，只选一条建立 neutral warning anchor；
4. 在新的 authority 和回归完成前，公开 warning 仍保持 blocked；
5. 三条全失败则记录失败并结束本轮，不自动无限重试。

## 7. 人工结果

人工 response SHA-256：`f1776abaa61ab357e8dda923ef621e5ae8b3a8160964717fd0cdd418af8e93a6`；strict human analysis SHA-256：`963aa98f75a9426e4a376364403aa145eae3c9e260b20f597450aa6d7a63c301`。

- 候选甲：语义失败；人工判断更像电话短信、QQ/微信消息或广告推送；
- 候选乙：语义失败；前四声只有轻微风险感，第五声使整体完全不准确；
- 候选丙：语义、结构、用途通过，确认 `short_short_long_attention_rhythm` 是正确警告逻辑；但舒适度 2/5，音色质量低、听感难受。

因此 production qualified 仍为 0。只允许进入 Batch 36 单次有界音色修复，并冻结候选丙的三段起音和短短长时值关系。

## 8. Batch 36 回证修正

Batch 36 在保持上述起音和时值关系后，三个音色候选均被人工判为警告语义失败。这证明本批候选丙的通过结论只适用于该条完整音频，不能推导为“短短长节奏本身就是可迁移的警告语义 authority”。后续若重启 warning 修复，必须绑定完整听觉参照及其音高轮廓、音色、谐波和动态，不能只冻结节奏。
