# Batch 4A 子任务：本地未映射素材候选挖掘（只读）

## 目标

在任何联网、下载、条款接受或素材改写之前，穷尽仓库现有 `workers/instrument-render/vendor/**` 及明确属于 instrument-render 的既有本地素材，判断是否存在尚未进入 `instrument-map.csv`、但可能补足七风格六角色的候选。

本任务只是候选发现，不得把“文件存在”升级为 `ready`，不得修改代码、catalog、license、rights 或音频。

## 必读

- `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
- `plan/pop-arrangement-quality/00-development-plan.md`；
- `plan/pop-arrangement-quality/BATCH4A-material-inventory-brief.md`；
- `plan/pop-arrangement-quality/BATCH4A-material-inventory-report.md`；
- `workers/instrument-render/instrument-map.csv`、`license-inventory.csv`、`source-revisions.json`；
- `workers/instrument-layer/worker.py`、README 和 tests。

## 范围与安全规则

- 只读扫描 `workers/instrument-render/vendor/**`、与该 worker 直接关联的现有 selection/demo/source metadata；
- 不扫描或改写 `offline-cache/**`、模型目录、用户 outputs/evidence；
- 不联网，不下载，不运行模型/GPU/FFmpeg，不渲染或试听；
- 不计算全库大规模 hash；仅统计文件、解析 SFZ opcode/sample 相对引用、核对许可路径；
- 遇到符号链接/reparse point 只报告，不跟随越界；
- 不做法律结论。许可文本缺失、引用外部条款、族级许可无法绑定到具体文件时一律 `license_unresolved`；
- 不写任何文件，最终只向主 Agent 返回报告。

## 核查问题

1. 列出所有未进入 `instrument-map.csv` 的 `.sfz`，按真实乐器/用途去重，不按文件名数量夸大覆盖。
2. 对以下缺口逐项寻找候选：
   - full kit/kick/hat/tom/cymbal、brush/light percussion、rap/EDM beat components；
   - electric/acoustic/sub/808 bass；
   - electric/acoustic guitar；
   - Rhodes/keys；
   - synth chord/pad、lead/pluck、riser/impact/fill；
   - 可安全形成 motif/countermelody 的 pitched instrument。
3. 对每个候选记录：relative path、library/family、SFZ 引用 sample 是否全部存在、通道/区域/音域等可静态读取事实、license inventory 是否精确覆盖、source revision 是否覆盖、为何只能 candidate/partial/blocked。
4. 检查 `GM-StylePerc.sfz` 等合集是否真的含完整可用键位/样本，还是管弦/通用打击；不得因名字含 GM 就当现代鼓组。
5. 检查 contrabass 等低音乐器是否适合成为七风格 bass 角色；把“声域上可低音”和“风格/音色可承担 bass”分开。
6. 检查本地库是否包含 guitar/modern drums/synth 但未被现有 map/selection 带入；若源 revision 显示 selection deliberately excludes，也要记录。
7. 给出可减少外部 intake 的最小候选集合，以及仍然无法从本地闭合的硬缺口。

## 输出格式

- 先给结论：可直接进入后续 intake 评估的候选数、许可不明数、硬缺口；
- 表格列出 `role / candidate / source / sample refs / license evidence / suitability caveat / status`；
- 精确引用本地绝对路径和行号；
- 明确区分 `candidate_present`、`support_only`、`license_unresolved`、`role_unsuitable`、`missing`；
- 声明未修改文件、未联网/下载/运行音频。
