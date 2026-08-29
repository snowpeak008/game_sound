# Plan: 项目真回归盘点(只读) — Regression Inventory Audit

> 角色: Codex worker 执行, Claude leader 验收。**纯只读**: 不删、不移动、不联网、不 commit、不改任何文件(除在 `.project-evidence/tests/PX-098-regression-inventory/` 下写自己的产出)。

## 背景与锁定决策(判据来源)
成品 = **单个 Tauri 桌面应用**(现状已是 Tauri: `apps/desktop` Vite/TS 前端 + `crates/` DDD 后端)。两大功能: 文本→音乐(引擎 **AceStep**)、文本→音效(引擎 **Stable Audio 3 Small SFX**)。额外: 项目自身做 **MCP server**(外部 AI 接入驱动生成); **GUI 与 MCP 同等、双入口、共用同一套逻辑层**; GUI 暴露可调参数供人工修正, 支持**播放 + 走带控制 + 波形/音频数据可视化**。

已定去留(硬判据):
- **Unity 整块退役**: `unity/`、`sound_unity_editor/`、任何 UPM 包 → 一律 `not-needed`。
- **引擎只保 AceStep + SA3**: 其余落选模型(MOSS、AudioFly、Tango/Tango2、AudioLDM、Stable Audio Open Small、ThinkSound 等)的适配/脚本/测试/证据 → `not-needed`(证据类可标 `archive`)。
- 后续会**真删**(git 留底), 本轮只出清单不动手。

## 目标产出(写到 `.project-evidence/tests/PX-098-regression-inventory/`)
1. **INVENTORY.md** — 逐顶层目录、逐 crate、逐 package 分类表, 每行: 路径 | 判定(`needed`/`not-needed`/`archive`/`存疑`) | 理由 | 证据(是否在 workspace 构建内 / 被谁引用 / 最近改动 / 体积)。粒度: 顶层目录必到; `crates/*`、`apps/*`、`packages/*`、`workers/*` 每个单列; 大杂目录(`tests/ docs/ knowledge/ tools/ schemas/ plan/ traceability/ release/ baselines/ licenses/ .project-evidence/`)按子类聚合说明并抽样举证。
2. **LAYER-GAP.md** — 现状 vs 目标三层(View / Logic / Data)映射:
   - 每层现在由哪些 crate/dir/package 承担;
   - **缺失项**: MCP server 入口、波形可视化、播放+走带控制、参数暴露通道 —— 现有代码里有没有雏形, 在哪, 还差什么;
   - **错层/耦合**: 逻辑层是否被 GUI 绑死(妨碍 MCP 复用)、引擎调用是否泄漏到 View 等。
3. **BUILD-GRAPH.md** — 机器可查的支撑证据: Cargo workspace 成员与依赖图(`cargo metadata`, 不联网只读本地)、`apps/desktop` 与 `packages/*` 的 TS 引用/import 图、找出**未被引用的 crate/package/模块**(死代码线索)、`_trash/`+`offline-cache/`+`target/`+`node_modules/` 的体积(物理删候选, 不必逐文件)。

## 任务
- **T1 顶层与构建骨架**: 枚举顶层, 跑 `cargo metadata`(离线) + 读 `package.json`/`tsconfig`/`pnpm-workspace`(如有), 建立"谁在构建内/谁被引用"的事实基线 → BUILD-GRAPH.md。
- **T2 逐 crate/app/package/worker 判定**: 对照锁定决策逐个判 `needed/not-needed/archive/存疑` → INVENTORY.md 主表。**拿不准的一律 `存疑` 交 leader**, 不自行归入 not-needed。
- **T3 大杂目录盘点**: `tests/`(258)、`docs/`(211)、`knowledge/`(219)、`tools/`(223)、`schemas/`、`plan/`、`traceability/`、`release/`、`baselines/`、`licenses/`、`.project-evidence/` —— 分「服务锁定成品的」vs「旧探索/落选模型/一次性」两类, 抽样举证 → 并入 INVENTORY.md。
- **T4 Unity + 落选模型专项**: 列出 Unity 全量路径、所有落选模型相关文件(适配/脚本/证据/依赖) → 归 not-needed/archive, 单独成节便于 B 阶段直接删。
- **T5 三层差距分析**: 产出 LAYER-GAP.md。
- **T6 收尾**: `update_task_binding` 置完成 + `report_to_leader`, 附三份产出路径 + Top 级结论(可删体积估算、存疑清单条数、三层最大缺口)。

## 硬约束
- 只读; 唯一可写目录是自己的 `.project-evidence/tests/PX-098-regression-inventory/`。
- 不联网、不下载、不 commit、不 `open_folder`。
- 任何删除/移动都**不做**, 只在清单里标注建议。
- 遇 `存疑` 停在标注即可, 不猜测扩大 not-needed 范围。
