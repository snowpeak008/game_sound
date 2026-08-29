# Batch 36 — 系统警告 anchor 音色修复实施报告

## 1. 结论

已按 Batch 35 人工反馈冻结 `short_short_long_attention_rhythm`，生成三个 deterministic Rust DSP 候选并完成固定三条人工验收。结果为 0/3 警告语义通过；本批停止规则已触发，不再自动追加候选，warning production qualification 继续 blocked。

## 2. 冻结边界

三个候选全部固定：

- 760 ms；
- 起音 35/155/290 ms；
- 时值 82/82/235 ms；
- 最后一段下行收束；
- source semantic anchor SHA-256：`cd631f86b56c73db4a124ad678eaf4946946434be331c5e12b922cebc07220ea`。

变化只限：主音音区、低八度身体感、二次谐波比例和 -10/-10.5 dBFS 峰值。

## 3. 自动证据

Run A/Run B index SHA-256 均为 `07e9dabed7e6f86a324061158da2da694c30ecac376bf129ab3606661b62c50f`。

WAV SHA-256：

- 音色修复甲：`ff3d0fb5831b07fddde599bf1e59edd85059e6f46cbabe4dcde2fa46f6de539d`；
- 音色修复乙：`f454555b10f6661f6b2db0234e1b08695fb0723f26778e6e86bc5f1d86d8b680`；
- 音色修复丙：`97c81704a7800840ed733ff1acb757934e37bd9109bda2778173d562add9edad`。

3/3 byte-stable、3/3 unique、3/3 PCM24、3/3 signal safety、3/3 frozen rhythm 通过。自动证据明确 `semantic_identity_machine_proven=false`、`timbre_quality_machine_proven=false`。

## 4. 人工包

- 目录：`outputs/sfx-batch36/warning-timbre-run-a/`；
- automatic analysis SHA-256：`802ef2b328062a55a79913e15d694cfafc635a5dbc944c6c293b04b8ddf545af`；
- review manifest SHA-256：`9d1f11f1673a3742960c9119d3f30e9fbb9d99d69796e6d8b5e5dcbb7ba4f018`；
- 本地页面：`http://127.0.0.1:8782/`；
- 保存目标：同目录 `human-response.json`。

浏览器实测三条音频均 readyState=4、时长均为 0.76 秒。人工提交后本地 8782 审核服务已关闭。

## 5. 验证

- Batch 35/36 Python（含 strict human analysis）：6 passed；
- Rust Batch 36 example compile/test：通过；
- `cargo fmt --all -- --check`、`git diff --check`：通过。

## 6. 退出规则

只有语义 pass、结构 pass、舒适度至少 3/5、production usable=true 的候选可进入后续 neutral warning promotion。若多条满足，只选择舒适度最高者；并列时按固定候选顺序选择一条。跨风格 warning 继续 blocked。

## 7. 人工结果与停止结论

- human response SHA-256：`a9884e118af2b53a67a9034e281328e4d63f1573fbb7e806135598a9be04c779`；
- strict human analysis SHA-256：`f035c527b2031cc6f39dc5c920802509b54ae458ad153b0788a990d971eb8b1a`；
- 固定分母：3；
- 警告语义通过：0/3；
- 短短长结构通过：3/3；
- 舒适度至少 3/5：0/3；
- warning production qualified：0/3。

逐条结论：

- 甲没有警告意味，更像某个设备停止运转的提示；人工标记的 `production_usable=true` 只能保留为该偏离用途的观察，不能越过语义失败成为 warning；
- 乙相对甲只表现为音调降低，没有产生警告语义；
- 丙相对甲在人耳感知上只表现为播放加快，没有产生警告语义；其机器合同中的起音与时值并未改变，反而证明音色、包络也会改变速度感。

这次结果纠正了 Batch 35 的过度归纳：Batch 35 只证明了候选丙那一条完整音频在当次听审中具有正确警告逻辑，不能把其节奏单独提升为可跨音色迁移的语义 authority。警告感依赖节奏、音高轮廓、音色、谐波与动态的整体关系。

因此 Batch 36 的“三条全失败即结束”规则已触发。当前不生成 Batch 37 自动试听包，也不要求用户继续重复验收。下一步先在工程侧重新建立稳定的 warning 听觉参照与完整参数 authority，再决定是否值得开启新的有界人工轮次。

## 8. 流程错误复盘

用户进一步指出三次候选没有明显变化、始终在原地重复。复核确认该判断正确：Batch 36 的实现把同一起音/时值和同一三脉冲合成骨架完全冻结，只改变音高、谐波、低八度增益与峰值。开发侧错误地把这些参数差异称为音色修复方案，并在用户已指出逻辑错误后仍未退役骨架。

该错误已转化为 Batch 37 的机器可读 guardrail：人工判定逻辑错误后必须退役 renderer/architecture family；pitch/tempo/gain/harmonic/EQ 参数变体不得再次进入人工包；新设计必须改变至少四项架构维度，并经过历史音频与真实时域差异门禁。
