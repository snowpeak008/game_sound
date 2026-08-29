# Batch 4A 子任务：外部素材/程序化路线候选研究（只读、联网）

## 1. 目标

基于本地盘点的硬缺口，为七风格 `popular-music-arranger-v1` 研究一组可合法、可离线、可独立 ModelPack 再分发的候选来源，并评估哪些角色更适合由项目自有程序化合成实现。

本任务只研究和记录候选，不下载、不安装、不接受条款、不登录、不付费、不修改仓库，也不宣称法律批准或素材 ready。

## 2. 必读

- 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
- `plan/pop-arrangement-quality/00-development-plan.md`；
- `plan/pop-arrangement-quality/BATCH4A-material-inventory-report.md`；
- `plan/pop-arrangement-quality/BATCH4A-local-candidate-mining-brief.md`（理解本地已穷尽边界）；
- 现有 `workers/instrument-render/license-inventory.csv`、`source-revisions.json` 的证据形态。

## 3. 研究范围

硬缺口：

- modern pop/rock full drum kit；folk brush/light percussion；rap/EDM kit；
- electric bass、acoustic/folk bass、sub/808；
- rock electric rhythm guitar、folk/pop-ballad acoustic guitar；
- Rhodes/现代 keys；
- synth chord/pad、lead/pluck、riser/impact/drop fill；
- 可执行 hook/motif/countermelody 的 pitched voice。

同时评估不依赖第三方采样的本地程序化路线：

- kick/snare/hat/clap/tom/perc 的物理/合成 DSP；
- sub/808、synth bass、pad/chord、lead/pluck、noise riser/impact；
- 哪些角色程序化生成可达到源码阶段可听候选，哪些（尤其真实 guitar/bass/Rhodes）不应冒充。

## 4. 来源与引用规则

- 必须联网核实，因为许可、release、仓库状态可能变化；
- 只使用第一方/权威来源：项目官方仓库、作者站、官方 LICENSE/README/release；技术算法使用原论文/官方文档；
- 不以搜索摘要、聚合下载站、论坛转述、博客许可总结作为最终证据；
- 对每个候选直接链接具体 license/terms/source/release 页面并记录访问日期；
- 不引用超过来源许可的长文本，只做短摘要；
- 若 samples 与 code 许可证不同，分别记录；若只有 code license，样本许可仍为 unknown；
- GPL/LGPL/AGPL、CC-BY-SA、NC、ND、Sampling Plus、custom/unknown 不自动判为可嵌入专有软件或独立 ModelPack；只列风险/需确认；
- CC0/CC-BY 也不自动 ready，仍需 attribution、source snapshot、hash、rights record、receipt、SBOM/lock 和人工听审。

## 5. 强制筛选条件

每个推荐候选必须回答：

1. 能否下载且无需账号/登录/点击额外 EULA；
2. 样本本体是否明确允许商业使用、修改、复制和再分发；
3. 是否允许把样本装入独立 ModelPack/RAR；
4. attribution/share-alike/source-offer/notice 要求；
5. 版本/revision 是否可固定，是否有官方 archive/release；
6. 音频格式、规模、采样率/bit depth、round-robin/velocity 等官方可证事实；
7. 是否有 SFZ/SF2/DrumGizmo 等可转换/可消费描述，转换许可是否允许；
8. 覆盖哪些角色和风格，不能覆盖什么；
9. 是否需要人工试听、和声/chord map、masking 测试；
10. 最终状态：`promising_cc0`、`promising_cc_by`、`terms_confirmation_required`、`login_or_paid_user_decision`、`redistribution_unclear`、`license_incompatible_risk`、`not_suitable`。

## 6. 研究策略

优先级：

1. 官方明确 CC0、无需登录、可固定 release 的样本库；
2. 官方明确 CC-BY 3.0/4.0、允许再分发、署名可闭合的样本库；
3. 项目自有程序化合成，依赖仅限当前已许可技术栈或可审查的 permissive dependency；
4. 需要用户自行安装的 ModelPack（若再分发不允许）；
5. 付费/登录/额外 EULA 仅作为需用户决定的候选，不执行。

不要为了“七风格都 ready”降低标准；找不到合适来源就写明确 blocker。

## 7. 输出

最终报告应包括：

- 按角色的候选对比表和直接官方链接；
- 最小推荐组合：哪些用程序化、哪些用哪一采样候选、哪些仍 blocked；
- 预计 ModelPack 拆分方式和 attribution/notice 清单；
- 需用户确认事项的精确列表（不要泛泛说“许可问题”）；
- 不应采用的知名候选及原因，避免后续重复研究；
- 明确声明没有下载、安装、登录、付费、接受条款或修改文件。

本报告先交主 Agent；主 Agent在写入正式 intake 计划并取得必要用户决定前，不得派发下载/导入。
