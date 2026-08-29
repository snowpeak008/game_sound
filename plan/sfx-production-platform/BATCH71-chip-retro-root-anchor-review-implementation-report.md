# Batch 71：chip-retro 新主题根锚点试听实施报告

日期：2026-08-23

## 结论

本轮没有继续修改 `clean_digital`，也没有引用已经撤销资格的
`data_sync_completed`。实现了一条完全独立的新主题根候选：

- theme：`chip_retro`；
- Catalog slot：`select`；
- event：`menu_item_selected`；
- 用户结果：菜单、列表或工具面板中的当前选择移动到一个新条目，但尚未执行、打开或提交；
- 声音动作：一个量化脉冲单元移动并锁入选中状态，随后立即结束；
- 主题机制：有限谐波芯片脉冲通道与四位量化增益包络；
- 结构：一个因果相位，没有第二起音、装饰尾段、扫动、房间尾音或参考音频。

该候选通过机器预检后只获准进入一次有界人工试听。用户随后对精确绑定包提交了高置信度
`reject`；因此它没有获得商业锚点、生产 cell、支持事件或完整主题资格。最终人工闭包见
`BATCH71-chip-retro-root-anchor-human-rejection-report.md`。

## 为什么换方向

Batch 70 已证明围绕旧锚点继续调参会形成错误闭环。本轮执行 stop rule：

1. 不修 `service_link_established`；
2. 不使用 `data_sync_completed` 作正例或对照；
3. 不借用 `dry_tactile/item_docked` 的材料、score 或时间骨架；
4. 换成天然适合纯合成的 `chip_retro` 主题；
5. 选择低语义风险、可高频触发的 `menu_item_selected` 作为新主题 root，而不是完成、奖励、警告等高负担事件。

## 新合同与实现

- 新增 root-anchor brief、binding、preflight receipt、review target、review pack 与 human review strict schemas；
- Rust candidate pipeline 新增 `execute_root_anchor`，要求 root score 自绑定且 comparator changes 为空；
- 新增 `ChipRetroMenuSelectRootRenderer`，由 Rust 确定性生成 PCM24 WAV；
- causal-audibility registry 冻结该事件的一个相位、90–125 ms active duration 与 radiation contract；
- 本地保存服务新增 `system_interaction_root_anchor_v1` 严格分支；
- review page 明示“无参考音频”，并要求事件清晰、单动作闭环、主题身份、舒适度、重复适用与商业可用六项判断。

## 身份闭包

- package ID：`system_root_review_f526359ec35f3a6d`；
- package SHA-256：`f526359ec35f3a6d7a9fd4177a24558dcc7f4d24801df7ed07bd198c04d98ee5`；
- candidate WAV SHA-256：`913c9ce040394016324faee6f1e9a8230ea63d3c853a7dc085b35501cc7e00dd`；
- score SHA-256：`a9b07f8608cd8afdb7160a72c9a88506c50b2b4e15486c96fa7429c5d839f4ff`；
- engine source SHA-256：`d539dcaf458b9abfc3983b230e9809530fc0088a24baba0b06896dc6e169394d`；
- brief SHA-256：`f128db5491d2610718673e03a5315ec0b3b8cda90ae3dda806919cb1f10d200f`；
- preflight receipt SHA-256：`e9e4c4ad9b43bdc6b5a423783fd154434d20ea7fea35499058297a083fd4f7f3`；
- binding canonical SHA-256：`f6e97c9521ad85a68f09d1680eedb882db870dfc542f8ec12eba5937f7b43d2b`；
- rejected reference used：false；
- reference audio included：false；
- production qualification granted：false。

## 机器结果

- machine preflight：PASS；
- causal phase legibility：PASS；
- causal radiation：PASS；
- detected onset：5 ms，只有一个；
- review pack allowed：true；
- production reachable：false。

这些结果只证明结构与技术合同闭合，不证明声音好听、语义正确或达到商用品质。

## 人工验收结果

保存成功的 `human-response.json` SHA-256 为
`7656171346d0ac157f4ae05c358f655a7fcee32dc94f45b7e8730fef2ca482ba`，严格绑定本报告
“身份闭包”中的 package、WAV、score 与 preflight receipt。用户提交为：

- event clarity：false；
- causal coherence：true；
- theme identity clear：false；
- comfort：false；
- repetition suitable：false；
- production usable：false；
- quality tier：`reject`；
- decision confidence：`high`；
- 原始文字：`质量非常差的一声电子音，`。

机器通过没有覆盖该人工否决。候选已转为永久负向回归，不进入校准集，不自动重试。

## 验证

- Rust Batch 71 integration：4 passed；
- Python Batch 71：2 passed；
- Node Batch 69 + Batch 71 + Stage 0：17 passed；
- `npm.cmd --workspace @timbre/desktop run build`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `npm.cmd run check:workspace`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `git diff --check`：PASS；
- 页面 DOM、单个 WAV player 与严格保存表单已在应用内浏览器复核；
- 人工提交后的 focused 验证全部通过；PID 33756 已停止，端口 8804 无 listener。完整闭包见
  最终人工否决报告。

## 人工决策边界

用户已经提交高置信度 `reject`。`chip_retro` 的 supported event inventory 保持为空，完整主题
仍为 0；在新的显式授权前只能做产品声音语法、参考与材料机制研究，不再生成或提交下一条声音。
