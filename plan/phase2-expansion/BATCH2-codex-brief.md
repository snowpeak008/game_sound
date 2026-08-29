# 第二批 · Codex 执行简报（取包 + 渲 demo，带门控）

> Leader(Claude) 已就许可证与用户拍板。本批做第一批延后的 3 件：W1 SFZ 取包（联网下载，已授权）、W1 群奏 demo 渲染（sfizz/CPU）、W2 人声音色 demo 渲染（AceStep/GPU）。**严格按下方口径，越界即事故。**

## 权威计划
- `plan/phase2-expansion/01-instrument-palette-expansion.md`（W1 全文）
- `plan/phase2-expansion/02-vocal-timbre-expansion.md`（W2 全文）
- `plan/phase2-expansion/00-overview.md`（全局红线）
- 第一批已建 `workers/instrument-render/`（sfizz_render.py + 空骨架 map/license csv + README），本批在其上填实。

**不许改任何 plan 文件本身。**

---

## A. W1 取包（用户已批的下载集，口径写死）

下载到 `workers/instrument-render/vendor/<库名>/`（大 vendor 已在 .gitignore，别进 git）。**每下一个库必须同时**：① 保留该库自带 LICENSE 文件；② 往 `license-inventory.csv` 加一行（family, library_name, license, source URL）。**许可证空/不明 → 该乐器禁用，不得进 map**（README 已有此规矩）。

**准下集（只下这些）：**
1. **VSCO2 CE** — 许可证 **CC0** — 官方 SFZ 版：`https://github.com/sgossner/VSCO-2-CE`（releases 1.1.0 或 sfz 分支）。取：弦乐群/铜管群/木管群/pizzicato/打击/键盘。
2. **VCSL** — 许可证 **CC0** — `https://github.com/sgossner/VCSL`（SFZ releases）。取：竖琴/吉他/idiophones(marimba/glock/vibraphone)/membranophones(timpani/snare/cymbal)。
3. **SSO(Sonatina Symphonic Orchestra)** — 许可证 **CC Sampling Plus 1.0** — `https://github.com/peastman/sso`。**⚠️ 严格只取 choir/合唱 ahh-ooh pad 的 patch，其余一律不用**（choir 之外的族全走上面两个 CC0 库）。在 license-inventory 里对 SSO 行显著标注「Sampling Plus 1.0 · 仅用于 choir · 已获用户授权」。
4. **Salamander Grand Piano** — 已在 `spike/instrument-track-v2/vendor/SalamanderGrandPiano/`（CC-BY 3.0）——**不用重下**，只在 map/license 里登记引用它。

**3 个缺口处理：**
- **电钢、风琴**：找**干净 CC0 或 CC-BY** 的小 SFZ 包（记录许可+来源）。找不到干净的 → **本批留缺**，在报告和 map 里标「留待·无干净许可源」，**绝不用 Sampling Plus 或不明许可凑数**。
- **合唱 pad**：用 SSO 的 choir patch 填（见上）。

**体积控制**：优先官方 SFZ「vanilla」版；若某库只有巨型 raw 包，取够群奏铺底用的子集即可，别把 GB 级全拉。确认 vendor 目录已被 .gitignore 挡住。

**填 map**：`instrument-map.csv` 逐行填 instrument_id / instrument_family / library_name / sfz_path / intended_role。**intended_role 只能是 group/bed/layer/mixed_accent，绝不 solo。**

**打通 renderer**：让 `sfizz_render.py --list-instruments` 能列出已填乐器，且 `instrument_id + MIDI → WAV` 真能跑通（离线、可复现）。

## B. W1 群奏 demo（sfizz，CPU）
- 为每个已 map 的乐器渲**一小段群奏/铺底/叠层语境**的 demo（和弦 pad / section swell / 织体 ostinato）——**绝不是暴露独奏抒情线**。需要就生成简单 MIDI 片段喂进去。
- 汇成 `workers/instrument-render/demos/` + 一张 manifest（乐器→demo 文件→语境说明），给用户抽验「够当混音层」。

## C. W2 人声音色 demo（AceStep，GPU，带强停止条件）
- 为简单模式新增的人声档位（`music-presets.ts` 里 female-warm-mid / female-breathy / female-clear-high / male-warm-low / male-clear-high / androgynous-airy / power-belt / rhythmic-chant 这 8 档）各渲一小段人声 demo（约 30–60s 短片即可）。
- **必须走既有生成用例/管线**（`crates` 里的 generation use-case，不许旁路、不许直接拼底层参数绕过 DTO 校验）。
- **红线（渲人声必须）**：dit = **sft**（turbo 永禁）；**开 LM/thinking**（人声必开）；**GPU VAE**（别设 CPU VAE）。
- 汇成 `workers/vocal-demos/` + manifest（档位→demo 文件→用的 caption/lyrics 摘要），给用户抽验音色可辨。
- **强停止条件**：若 AceStep 无法在本环境被无头驱动、或单条渲染明显超时(>5min 不出)、或出现 OOM/CPU-VAE 回退 → **立即停**，报告已完成部分 + 卡点，**不要反复重试烧机器**。可先渲 3–4 个代表性档位报一次进度，再续渲剩下的。

---

## 全局红线（碰任一条=事故）
- 音乐必须 **sft**，**turbo 永禁**。
- 人声必须开 **LM/thinking**；器乐才无 thinking。
- **GPU VAE**，绝不 CPU VAE。
- **基础设施层 AI 碰不到**：不改底层生成参数契约，不引入/不绕过 `dit`/`turbo`/`vae`/`offload` 等字段，人声 demo 走正规用例经 DTO `deny_unknown_fields` 校验。
- **真实乐器轨绝不做暴露独奏**（W1 只群奏/铺底/混音）。
- 只用**可商用**许可库；SSO 仅限 choir 且已标注授权；许可空/不明的乐器禁用。
- **不 commit**，产物留用户 review。

## 停止条件（遇到就停并报告，别硬来）
- 下载失败 / 库体积过大 / 许可不明 → 停该项，标「留待」，报告，不强下。
- 找不到干净 CC0/CC-BY 的电钢/风琴 → 本批留缺，不碰灰区。
- AceStep 无法无头驱动 / 超时 / OOM / CPU-VAE 回退 → 停，报告，不反复重试。

## 完成后
1. `git status` + `git diff --stat` 汇总（注意：工作树本就有大量第一批/双模式旧改动，报告里区分「本批新增」）。
2. 逐条报告 A/B/C 完成度：下了哪些库(各许可)、map 填了几族、W1 demo 几条、W2 demo 几条、哪些「留待」及原因。
3. license-inventory.csv 贴出来。

## 收尾（必做）
1. `update_task_binding(id: "<WORKER_ID>", status: "completed", progress: 100, completionSummary: "第二批: 下N库/map M族/W1 demo X条/W2 demo Y条/Z项留待")`
2. `report_to_leader(workerId: "<WORKER_ID>", status: "completed", summary: "第二批完成，详见PTY")`
3. report 返回 queued/leader busy → 不重试。
