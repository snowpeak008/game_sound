# Batch 71：chip-retro 根锚点人工否决报告

日期：2026-08-23

## 结论

用户对唯一候选 `chip_retro / menu_item_selected / select` 提交了完整、高置信度的
`reject`。人工结论覆盖机器“可进入有界试听”的结果：该候选不是可接受锚点，不授权
supported event、主题扩展、生产 cell 或自动重试。

六维原始字段为：

- event clarity：false；
- causal coherence：true；
- theme identity clear：false；
- comfort：false；
- repetition suitable：false；
- production usable：false。

quality tier 为 `reject`，decision confidence 为 `high`。用户原始文字逐字保留为：

> 质量非常差的一声电子音，

没有把 causal coherence 的单项通过扩张成人耳通过，也没有用 machine preflight、phase
legibility 或 radiation 的通过覆盖另外五个否定字段。

## 保存与身份闭包

响应文件：
`outputs/sfx-batch71/chip-retro-menu-select-root-anchor-v1/human-response.json`

- response SHA-256：`7656171346d0ac157f4ae05c358f655a7fcee32dc94f45b7e8730fef2ca482ba`；
- package ID：`system_root_review_f526359ec35f3a6d`；
- package SHA-256：`f526359ec35f3a6d7a9fd4177a24558dcc7f4d24801df7ed07bd198c04d98ee5`；
- candidate WAV SHA-256：`913c9ce040394016324faee6f1e9a8230ea63d3c853a7dc085b35501cc7e00dd`；
- score SHA-256：`a9b07f8608cd8afdb7160a72c9a88506c50b2b4e15486c96fa7429c5d839f4ff`；
- preflight receipt SHA-256：`e9e4c4ad9b43bdc6b5a423783fd154434d20ea7fea35499058297a083fd4f7f3`；
- review target：`system_interaction_default_28@1.0.0 / select / chip_retro / menu_item_selected`；
- human review complete：true；
- production qualification granted：false。

响应由 UTF-8 strict decode、重复键拒绝、Python 保存合同、Ajv/Node schema 与 Rust
`deny_unknown_fields` 合同分别复核；package、root target、WAV、score 和 preflight receipt
均保持精确绑定。保存链路没有失败，因此没有改写保存服务，也没有代填任何人工字段。

试听服务实际从 D 盘主检出目录提供该包；提交后保留到当前工作树的响应及全部文本包与服务侧
逐字节一致，服务侧和当前工作树的 WAV 也具有同一指定 SHA。复核同时发现 Node 下游严格验证
曾用 `JSON.stringify` 比较键序不同但语义相同的 root target，造成伪 rebinding；现已改为 canonical
SHA 比较，并由真实人工响应回归测试覆盖。该问题不影响已经成功的 Python 原子保存。

## 根因判定

人工证据能支持的根因不是“相位顺序错误”：causal coherence 明确为 true。实际失败是：

1. 单一脉冲虽然在机器合同里闭环，但在人耳上只成为“质量非常差的一声电子音”，没有形成
   清楚的菜单选择语义；
2. `themeIdentityClear=false`，说明有限谐波、量化包络与占空比约束没有形成足以代表
   `chip_retro` 的可识别主题材料；
3. comfort 与 repetition suitability 同时为 false，高频导航事件的核心使用场景不成立；
4. production usability 为 false，不能把格式正确、单起音、能量与 radiation 合格解释为
   商用品质。

用户没有指出某个可单独删除的污染层，因此本轮不虚构具体频段、音高或波形根因，也不以
降低音量、改 EQ、改 cutoff 或换一个音高作为修复。

## Gate 与主题状态

- Batch 71 加入永久负向回归集；回归集由 9 条增至 10 条；
- 该响应不用于阈值拟合，也不是 performance holdout；
- calibration set 保持不变：仍只有 `dry_tactile/item_docked` 一个 A 级锚点，reference
  corpus 仍为空；
- `chip_retro` accepted native anchor：0；
- `chip_retro` supported event inventory：空；
- 全局 accepted A-grade native anchor：1；
- qualified complete theme：0；
- validated atomic action：0；
- human review required now：false；
- production reachable：false。

## 停止决定与下一授权动作

本轮已经完成验收，不自动生成下一条声音。8804 试听服务在验收闭包后关闭。

下一步只授权为研究输入，不授权渲染：

1. 从独立、可合法分析的产品菜单选择声音中提取熟悉的交互语法，不复制音频；
2. 重写 `chip_retro` 的材料机制与动作词汇，使主题身份不再等同于一声通用电子脉冲；
3. 先提出新的 root brief 与 engine architecture，并由用户显式授权后，Rust pipeline 才能
   最多生成一个新候选；
4. 新候选不得借用本次落选 WAV，不得靠音高、响度、EQ、cutoff 或包络微调冒充新架构。

## 验证

- Rust Batch 71 integration：4 passed；
- Node Batch 69 + Batch 71 + Stage 0：17 passed；
- Python Batch 71：2 passed；
- `npm.cmd --workspace @timbre/desktop run build`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `npm.cmd run check:workspace`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `git diff --check`：PASS；
- Batch 71 响应严格解码、schema、绑定与指定 SHA 复核：PASS；
- PID 33756 已停止；进程不存在，端口 8804 无 listener。
