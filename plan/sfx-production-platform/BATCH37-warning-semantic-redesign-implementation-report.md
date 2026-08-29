# Batch 37 — 系统警告语义架构重设计实施报告

## 1. 结论

Batch 36 的错误流程已经固化为机器可读 guardrail，并完成三个全新 deterministic Rust DSP 架构。旧 `warning-anchor-timbre-polish-dsp-v1` renderer 已退役，`short_short_long_attention_rhythm` 的独立 authority 已撤销。当前只证明新候选与历史失败版本存在实质架构差异，不证明警告语义，也不恢复 production qualification。

## 2. 防复发门禁

Guardrail SHA-256：`2f9a9ee102a5b7f203d120d582c0c4edffae0b41c081ec93d4db7cec6e3fa570`。

规则要求人工判定逻辑错误后必须退役旧 renderer/architecture family；同骨架的 pitch、tempo、gain、harmonic、EQ 变体禁止再次提交人工。新候选相对失败 family 至少改变四项架构维度，候选之间至少改变两项；失败后不允许自动追加。

## 3. 新架构

- 甲：三组高低交替的不协和双音脉冲，共六个活动区；
- 乙：两组上升三连击，使用噪声瞬态与双音主体，机器测得三个活动区；
- 丙：两段被静音隔开的粗糙扫频弧线，共两个活动区。

三条分别改变事件分组、起音数量、声源层拓扑、音高轮廓、包络拓扑和结束行为，不复用 Batch 36 的三脉冲骨架。

## 4. 自动差异证据

- Run A/Run B index SHA-256：`d9c5c9c7bfb0a1d7f4157a10f39b028fda8daa8553ac063780ae5db87ee27d8c`；
- automatic analysis SHA-256：`9468792acb07aef2ba959740e2d61542f8fe9646b9169d88aa1ae0cb43e5f0a2`；
- 甲 WAV：`ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038`；
- 乙 WAV：`495f00059ffd3383b911642e629ec7cc7b89121b958044480fa60312556c078e`；
- 丙 WAV：`14aaadf5cb494771a46be978f62aa95f23f92544bb95d70df7fb5d8af4c6c018`。

结果：3/3 byte-stable、3/3 历史 WAV 非重复、3/3 PCM24 技术门禁、3/3 六项架构维度变化。相对 Batch 35/36 六条历史 WAV 的最大绝对波形相关度分别为 0.0831、0.0227、0.1246；候选之间 architecture distance 为 5/6/6，波形相关度均低于 0.034。

## 5. 一次有界人工包

- 目录：`outputs/sfx-batch37/warning-redesign-run-a/`；
- review manifest SHA-256：`270319704fa79f9e734b02ffc8695d43135d5db692b7f05412a3f4f724cc9eaf`；
- 本地页面：`http://127.0.0.1:8783/`；
- 固定三条，允许全部失败；
- 只询问警告语义、完整事件、舒适度和中性 warning 可用性；
- `qualification_granted=false`，机器结果不可晋级；
- 提交后不自动追加第四条。

浏览器实测三条音频均 readyState=4，时长分别为 0.94、1.02、1.22 秒；保存按钮写入项目内 `human-response.json`，不走浏览器下载目录。

## 6. 验证

- Batch 35–37 Python（含提交后的 strict human analysis）：10 passed；
- Batch 37 Rust example compile/test：通过；
- 双轮真实 Rust 渲染：通过；
- `cargo fmt --all -- --check`、`git diff --check`：通过。

## 7. 退出规则

本批最多接受这一次固定三条人工结果。任一候选只有同时满足警告语义、事件完整、舒适度至少 3/5、production usable，才有资格进入后续单候选 promotion；否则 warning 继续 blocked。三条全失败时结束 Batch 37，不自动调参或生成新试听包。

## 8. 人工结果

人工 response SHA-256：`36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e`；strict human analysis SHA-256：`6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1`。提交后 8783 本地审核服务已关闭。

- 甲：警告语义 pass、事件结构 pass、舒适度 3/5、production usable=true；是唯一满足单候选 promotion 前置门槛的候选；
- 乙：用户准确识别出六段、三段一组、共两组以及第二组音调更高，但整体因此更像提示音，不像警告；
- 丙：事件结构 pass、舒适度 3/5，但内容不可识别且明确不是系统警告。

本轮证明新架构变化能够被人工感知，不再是原地调音；同时也证明“结构明显不同”不等于“警告语义正确”。只选择甲进入后续单候选 promotion，乙、丙永久拒绝；本批不再生成新的人工候选。当前 warning production 与跨风格 warning 仍保持 blocked，机器和本响应文件都没有直接晋级权限。

## 9. Batch 38 晋级回证

甲已经由 Batch 38 正式 production renderer 双轮逐字节复现，并与人工试听 WAV 保持相同 SHA-256。`warning × neutral_clear--balanced` 已进入正式 authority；其他 15 个 warning 风格继续 blocked。该晋级不修改音频，不需要再次人工试听。
