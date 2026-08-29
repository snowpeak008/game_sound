# 第一批 · Codex 执行简报（确定性活，一次跑完）

> Leader(Claude) 已把阶段二拆两批。**你只做第一批**：全是确定性、无网络下载、无 GPU 渲染、无需人判断的活。第二批（SFZ 取包 / demo 渲染）不归你，遇到就停。

## 权威计划（先完整读）
- `plan/phase2-expansion/00-overview.md`（总览 + 全局红线）
- `plan/phase2-expansion/01-instrument-palette-expansion.md`（W1）
- `plan/phase2-expansion/02-vocal-timbre-expansion.md`（W2）
- `plan/phase2-expansion/03-music-design-experience-skill.md`（W3）
- `plan/phase2-expansion/04-junk-cleanup.md`（W4）

**不许改任何 plan 文件本身。** 有出入就记录、停下问，不擅改。

---

## 第一批范围（只做这些，按此顺序）

### ① W4 垃圾清理（全做）
按 `04-junk-cleanup.md` 全部执行：
- A 根目录误建的 0 字节空文件 / 乱码中文名文件：**逐个确认是 0 字节或明显乱码无意义再删**；非空或拿不准的 → 移到 `_trash/`，不直接删。
- B spike 大文件：清 `Virtual-Playing-Orchestra3/`、`downloads/*.zip`、临时 `.venv/`；**保留** `SalamanderGrandPiano/` + v1/v2 WAV 产物 + render 脚本 + README/report。
- C 补 `.gitignore`（挡 spike venv / 大 vendor / 下载压缩包）。
- **必须保留**：`Timbre 1.0.lnk`、`PROJECT.md`/`README.md`/`AGENTS.md`/`AI_README.md`/`LICENSE`、所有真实目录、所有构建/锁文件。
- 产出：删除/移动清单（删了啥、移了啥进 `_trash`、为什么）。

### ② W3 设计经验 playbook（全做）
按 `03-music-design-experience-skill.md`：
- 在既有 `knowledge/music_design_experience/`（`INDEX.md` / `genre_playbooks.md` / `music_director_contract.md`）基础上**扩**，不从零起。
- 为多风格各写一份统一模板 playbook（典型编制/织体、结构模版、caption 配方 <512 字符、lyrics 方括号结构标签、参数建议、器乐 vs 人声差异）。风格覆盖：管弦/史诗、流行、民谣、电子/EDM、Lo-fi、氛围/ambient、摇滚、国风、爵士、影视配乐（可分批但本批尽量覆盖）。
- 经验只从既有记忆 + 已跑通成功配方（如 epic-war-symphony）提炼，**不空造**。
- playbook 里标注：哪些风格适合挂真实乐器叠层（钢琴/拨弦/群奏，无独奏），哪些人声音色配哪些风格。
- 更新 `INDEX.md` + 写一份「生成层如何取用 playbook」的约定说明。

### ③ W1 只做「渲染封装 + 映射表」（**不下载、不渲 demo**）
按 `01-...md` 的任务 2：
- 把 spike 的一次性脚本收敛成可复用 `sfizz_render` 封装（输入：乐器id + MIDI → 输出 stem WAV），乐器→SFZ 路径用一张**映射表**管理。放独立目录（如 `workers/instrument-render/`）。暂不接进 Tauri。
- 建乐器族→SFZ 库的**映射表骨架 + 许可清单文件的空表头**（列：乐器族 / 库名 / 许可证 / 来源），条目留空待第二批填。
- **不要做**：任务 1 的「选型 + 取包（下载 SFZ 库）」、任务 3 的 demo 渲染。这俩是第二批，遇到就跳过并在报告里标「留第二批」。
- 可写任务 4 的「接入设计方案文档」（纯文档，不实装）。

### ④ W2 只做「设计 + 代码增补」（**不渲 demo**）
按 `02-...md` 任务 1、2：
- 定义人声音色分类体系（性别/音区、唱法/风格、质感/情绪修饰）+ 模版表（每档 caption/lyrics 描述片段）。
- 简单模式：`apps/desktop/src/presets/music-presets.ts` 把 vocalMode 从二元扩成「人声音色」多档枚举 + 每档描述片段。
- 专家模式：`crates/application/src/translation_prompt.rs` 增补「人声音色」识别与映射规则。
- 音色用词优先取 W3 playbook 的权威写法（你本批也写 W3，前后自洽即可）。
- **不要做**：任务 3 的每档 demo 渲染（第二批）。

---

## 全局红线（碰任何一条就是事故）
- **音乐必须 sft 档，turbo 永禁**。
- **人声必须开 LM/thinking**；器乐才无 thinking。
- **GPU VAE**，别设 CPU VAE。
- **基础设施层红线 AI 碰不到**：翻译层/预设输出仍须过 validate + DTO `deny_unknown_fields`，**绝不引入 `dit`/`turbo`/`vae`/`offload` 等字段**。改 `translation_prompt.rs` 只加人声音色的语义→描述映射，不碰底层生成参数。
- **真实乐器轨绝不做暴露独奏**（W1 只群奏/铺底/混音）。
- **不许联网下载**任何采样库/模型（第二批经授权再做）。
- **不 commit**，产物留给用户 review。

## 停止条件（遇到就停，别硬来）
- 需要联网下载 → 停，标「留第二批·待授权」。
- 需要跑 sfizz / AceStep 渲染 demo → 停，标「留第二批·GPU」。
- plan 与代码现状矛盾 → 停，记录，不擅改 plan。

## 完成后
1. `git status` + `git diff --stat` 汇总改动。
2. 逐条报告 W4/W3/W1封装/W2设计 各自完成情况，明确哪些标了「留第二批」。
3. 不跑不了的测试不硬跑；能跑的（如 `translation_prompt.rs` 相关 Rust 测试、presets 相关 JS 测试）跑一下并附结果。

## 收尾（必须执行，不能跳）
1. 先持久化状态：
   `mcp__ccpanes__update_task_binding(id: "<WORKER_ID>", status: "completed", progress: 100, completionSummary: "第一批 W4/W3/W1封装/W2设计 完成，改动 M 文件，X 项留第二批")`
2. 再上报 leader：
   `mcp__ccpanes__report_to_leader(workerId: "<WORKER_ID>", status: "completed", summary: "第一批完成，详见 PTY")`
3. 若 report 返回 `{sent:false, queued:true, skipReason:"leader busy"}` → 不重试，引擎会补投。
