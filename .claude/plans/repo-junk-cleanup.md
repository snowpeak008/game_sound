# 仓库垃圾清理 — Codex 执行 Plan(可逆,只移不删)

> Leader: Claude(只规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 目标:清理项目里的垃圾/临时/可重生成文件,**释放杂乱**,零风险。

## 0. 铁律(违反即失败)

1. **绝不 `rm`/`del`/永久删除任何东西。** 一律 `mv`(move)到 `_trash/cleanup-2026-08-01/`,**保留原相对路径**(可逆、可还原)。
2. **绝不动 git 已跟踪文件。** 移动前用 `git ls-files` 核对:凡是被 git 跟踪的一律跳过(它们不是垃圾)。只处理 untracked / gitignored 的垃圾。
3. **保护区,整块跳过,连读都不必改**:
   `.git/` `.claude/` `.ccpanes/` `offline-cache/` `.project-evidence/` `baselines/` `licenses/` `crates/` `apps/` `packages/` `plan/` `docs/` `knowledge/` `tools/` `schemas/` `tests/` `unity/`(用户 Unity 工程的 `Assets/`、`ProjectSettings/`、`Packages/`)`.venv/` `.toolchain/` `.cargo/` `node_modules/`。
   > 特别注意:`.project-evidence/` 下此刻有 5 个 research worker 正在写文件,**绝对不能碰**。
4. **不 commit、不 git add、不 open_folder、不联网、不改任何非垃圾文件。**
5. 任何**拿不准是不是垃圾**的,**不要移**,列进清单的「需 leader 裁决」区,停下上报。

## 1. 可安全移入 _trash 的垃圾类别(仅限保护区之外、且 git 未跟踪)

- OS 残渣:`Thumbs.db`、`.DS_Store`、`desktop.ini`、`nul`、`Icon\r`
- 编辑器/临时残留:`*.tmp`、`*.temp`、`*.bak`、`*.orig`、`*.swp`、`*.swo`、`*~`、`*.rej`
- 0 字节且文件名异常的文件(纯数字名、含反引号/控制字符/纯空格名,如历史上的 `0`/`1695s`/`50MB`)
- 根目录 `.tmp/` 暂存目录内容(整目录移入 _trash)
- Unity 可重生成缓存(仅 `sound_unity_editor/` 与非用户资产区):`Library/`、`Temp/`、`Logs/`、`obj/`、`Build/`、`*.csproj` 自动生成件——**前提是它们 gitignored / 未跟踪**;若被 git 跟踪则跳过并记录。
- 明显的重复/孤儿 scratch(如 `*.log` 散落在根或临时目录、崩溃转储 `*.dmp`)——**但日志若在 `.project-evidence` 或 evidence 目录内不算,跳过**。

## 2. 执行步骤

### T1 — 扫描 + 出清单(先做,不移动)
1. 全仓库扫一遍(排除第 0.3 保护区),按第 1 节类别归集候选垃圾。
2. 对每个候选:`git ls-files --error-unmatch <path>` 判断是否被跟踪(跟踪的剔除)。
3. 写 `_trash/cleanup-2026-08-01/MANIFEST.md`:两个区
   - **【将移动】**:每条 = 原路径 · 大小 · 类别 · 为何是垃圾
   - **【需 leader 裁决】**:拿不准的,原路径 · 大小 · 疑点

### T2 — 移动(仅【将移动】区)
4. 逐条 `mv` 到 `_trash/cleanup-2026-08-01/<原相对路径>`(建父目录)。
5. 移完 `git status --short` 复核:不得有任何**已跟踪**文件被动;工作树只应减少 untracked 垃圾。

### T3 — 自检 + 汇总
6. 统计:移动文件数、释放字节数、按类别分布;【需 leader 裁决】清单条数。
7. 确认 `.project-evidence/`、保护区、git 跟踪文件**零改动**。

## 3. 收尾(必须执行)
1. `mcp__ccpanes__update_task_binding(id="<WORKER_ID>", status="completed", progress=100, completionSummary="移动N个垃圾/释放M字节到_trash,需裁决K条")`
2. `mcp__ccpanes__report_to_leader(workerId="<WORKER_ID>", status="completed", summary="清理完成:移动N个(释放M),需 leader 裁决K条,详见 _trash/cleanup-2026-08-01/MANIFEST.md")`
3. report 返回 `{queued:true}` 不重试,引擎会补投。
