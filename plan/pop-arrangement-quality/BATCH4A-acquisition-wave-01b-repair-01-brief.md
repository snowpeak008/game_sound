# Batch 4A 获取 Wave 01B Repair-01 任务书：FLAC 关系闭包与 raw central 统计

> 日期：2026-08-10  
> 执行者：原 Wave 01B 实现子 Agent（Codex 5.6 Terra，max）  
> 触发：第一次独立复验 `FAIL`，P0=0、P1=1、P2=1  
> 本批只关闭报告 01 两项；不批准、解压、安装或试听任何素材
>
> Virtuosity fragment的fixed-base static include语义另见 `BATCH4A-acquisition-wave-01b-repair-01-amendment-01-static-include-context.md`，该amendment为强制组成部分。
>
> Repair-01首次真实运行产生的单份defect Virtuosity proposal替换规则见 `BATCH4A-acquisition-wave-01b-repair-01-amendment-02-defect-proposal-replacement.md`；仅该exact文件获准删除。

## 1. 必读、允许范围与禁止范围

完整重读根规则、主计划、Batch 4A intake/Wave 01A 合同、Wave 01B 原任务书、三份 amendment、Wave 01B 实现报告、独立报告 01 和当前源码/schema/tests。

允许修改：

- `tools/music/material_intake/archive_subset_wave01b.py`；
- `schemas/music/material-archive-subset-proposal.v1.schema.json`；
- `schemas/music/material-archive-subset-wave-manifest.v1.schema.json` 仅在 inspector identity 合同确需时；
- `workers/instrument-render/intake/material-archive-subset-wave-01b.v1.json`，只允许将 inspector/limits identity 明确升级为 Repair-01 版本，不得改变六个 archive pin；
- `workers/instrument-render/intake/wave-01b-subset-proposals/README.md` 与恰好六份当前 Wave 01B proposal 的受控重建；
- `tests/python/test_material_acquisition_wave01b.py`、`tests/js/material-acquisition-wave01b.test.mjs` 及本批 tiny 自制 fixture；
- `plan/pop-arrangement-quality/BATCH4A-acquisition-wave-01b-repair-01-implementation-report.md`。

禁止修改共享 `intake.py`/`schema_contract.py`、Wave 01A proposal、registry、vendor、正式 ZIP、retained partial、worker、模型、音频、Rust、desktop、IPC/MCP、`outputs/**`、`evidence/**`。不得联网、不得解压到磁盘、不得运行 sfizz/worker/模型/GPU/音频。若发现必须越过上述范围，立即停止并报告，不自行扩权。

先把独立报告的最小复现固化为 RED，再改 production。

## 2. P1：两层 SFZ 关系证据，不能放宽 runtime parser

### 2.1 冻结概念

保持现有 restricted SFZ parser 原样 fail-closed。新增的是 **evidence-only 静态关系扫描**，它不参与 runtime compatibility、subset、readiness 或许可判断。

每个 unsupported non-WAV dependency 必须有 canonical、bounded 的 `reference_evidence[]`（字段名可等价，但语义不得弱化），每项至少包含：

- `source_sfz`：safe canonical archive-relative path；
- `source_entry_sha256`；
- `source_line`：正整数；
- `target_path`：safe canonical archive-relative path；
- `verification`：仅 `parser_verified_non_wav | raw_unverified_non_wav`。

如保留 `referenced_by`，它必须精确等于两类 evidence 的 `source_sfz` 去重并集；空数组只能表示真实 orphan。相同 source/line/target 的 evidence 不得重复。canonical 排序与 proposal identity 必须稳定。

### 2.2 raw scanner 安全边界

raw scanner 只处理已经受 1 MiB SFZ capture 上限约束、strict UTF-8 成功的文本；使用固定总文本、总行、总 token、单 dependency evidence 和 proposal bytes 上限，并有 exact/max+1 测试。

只接受静态 literal `sample=` token，且必须：

- 排除注释、脚本、宏/变量、动态表达式、URI、绝对路径、drive/UNC、ADS、NUL/control、反斜杠、空值；
- 使用现有 safe relative-path/NFC/case/device-name 规则；
- `..` 只能在从 source SFZ 目录归一后仍位于 archive logical root、无 root escape、唯一 exact 命中已存在 unsupported non-WAV entry时形成 evidence；
- case/NFC 模糊、missing、ancillary、WAV、unknown target 不得伪造成 non-WAV evidence，必须保留稳定 blocker或现有 parser结果；
- 不扩宏、不递归解释未知 section/opcode、不把 raw evidence 写入 `sfz_closure.references`。

对于 strict parser 已验证的 non-WAV relation，写 `parser_verified_non_wav`；raw scanner 与 verified relation重合时不得重复为第二条 unverified evidence。受限 parser 更早失败后仍可记录后续静态 non-WAV literal为 `raw_unverified_non_wav`，但 SFZ closure仍是 blocked。

### 2.3 双向 semantic closure

validator 必须证明：

1. parser-verified evidence 与 `sfz_closure.references` 中的 non-WAV relation 双向一致；
2. raw evidence 与 inspector 本次从 captured archive SFZ 文本推导的 canonical raw 输出双向一致；
3. 每个 `unsupported_runtime_dependency` classification 恰好有一个 dependency record；
4. 每个 dependency 的 path/hash/bytes 与 central entry一致；
5. `referenced_by` 精确等于 evidence source 并集；
6. standalone JSON semantic validator至少验证 proposal内部双向闭合；真实 ZIP regression必须重新从 archive text推导，不能只信 proposal自报。

### 2.4 必测

- strict parser 有效 FLAC relation；
- invalid opcode/section 出现在 FLAC token之前；
- root include → invalid child → static FLAC；
- duplicate token/source去重与多行同target；
- macro/dynamic/URI/absolute/drive/UNC/backslash/escape/case/NFC/missing；
- 删除、伪造、错line、错source hash、错verification、错referenced_by均 semantic reject；
- orphan FLAC保持空 evidence而不被误判引用；
- 真实 Virtuosity：3,390 dependency、3,462 relation evidence、0 false orphan；顶层仍 `blocked_archive`、subset仍 null，不能改称兼容或 ready。

## 3. P2：raw、accepted、rejected central-directory 三层统计

### 3.1 统计语义

所有可产 proposal 的 raw central members 必须在任何 acceptance/`continue` 前计入 raw：

- `entry_count`；
- raw `directory_entry_count`、`non_directory_entry_count`；
- raw compressed/unpacked totals 与 raw max depth。

新增显式：

- `accepted_directory_entry_count`；
- `accepted_non_directory_entry_count`；
- `rejected_entry_count`；
- bounded `rejected_entries[]`（或语义等价结构），至少含 stable central index 和 blocker identity。只有已通过 safe path canonicalization 时才可附 safe relative path；unsafe raw name不得强行持久化。

以下不变量必须由 schema可表达部分和Python semantic共同强制：

```text
raw entry = raw directory + raw non-directory
accepted directory = validated directory metadata count
accepted non-directory = entry classifications count
raw entry = accepted directory + accepted non-directory + rejected
rejected entry count = unique rejected central index count
```

一个 rejected entry可以有多个 blocker，但只能计数一次。case/NFC/exact duplicate、file-vs-directory collision、invalid directory metadata不能从raw bytes/depth消失。hard error且完全不产 proposal 的 NUL/unsafe path/central max budget保持原先 fail-closed，不要求序列化不安全路径。

### 3.2 必测

- exact duplicate、case collision、NFC collision；
- file-vs-directory collision、duplicate/case directory；
- nonzero body、compressed/unpacked/CRC、symlink/reparse/special/flag invalid directory；
- regular symlink/metadata blocker作为accepted-non-dir forbidden对照；
- 每项断言 raw count/bytes/depth、accepted counts、rejected unique indices与blocker闭合；
- 删除/伪造 rejected entry、重复index、count±1、bytes/depth不一致均 fail-closed；
- raw/accepted数组的 max/max+1 与 proposal bytes budget。

## 4. 六份当前 defect proposal 的受控替换授权

当前六份 JSON 是本任务自生成、尚未通过独立审查且含本报告缺陷的开发产物。为保持 proposal 目录恰好六份 canonical 当前结果，本任务授权在以下严格流程中删除并重建 **仅这六个文件**：

| 文件 | 删除前 bytes | 删除前 SHA-256 |
|---|---:|---|
| `virtuosity-drums--c6c5d0fe11a394e9--25fc634aa58bdc4b.v1.json` | 2,353,716 | `b6fe7d90ece09ae4fc60555cd5b04d72643a543bdb6fe053f293aca0fbabd36a` |
| `swirly-drums--dbeb1ad04052da1b--30144d42d944d4c9.v1.json` | 2,181,476 | `8310da1acf480ccfbe8386ca92a391e48c1a43e3755e492a71245948be1d810b` |
| `growlybass--b92dca75494fa39d--21fbce1aeb3e3a0a.v1.json` | 161,350 | `c0707a3fd62696500f9ebc67a38f5da3929a545b5957de61c6762d2ac2315d9d` |
| `swagbass--4b4db964413be99a--e68c5b06067664f3.v1.json` | 142,399 | `01d019f634ee7b0e09aa8e5173647dd711ee701fc17ed31d341bc1b86660d7b5` |
| `dsmolken-double-bass--380986bb52ee6b64--ba8dd4f89b4daca5.v1.json` | 147,825 | `4e18648be457d640e558ca3633bc9fe9642e159fcfab4f84bfe0c5d44c34d2d2` |
| `emilyguitar--ffef3b2897276382--bdaf214356dfc3cf.v1.json` | 137,154 | `220f143cdf2a3adbc963c3ddf2dda2f08f10cfa275c0d15f9becab99ff9c7d94` |

删除前必须一次性复验：resolved path位于精确 proposal目录内、regular file、nonlink/nonreparse、文件名/bytes/SHA全部与表一致，且六项均没有他人改写；任一不一致立即停止。先完成production修复和tiny RED→GREEN，再用 `apply_patch` 精确删除这六个文件；禁止glob、递归删除或删除README。删除不可恢复，但正式 ZIP、retained partial、Wave 01A proposal、registry和vendor不在目标中。删除后将 inspector identity 从 v1 明确升级为 Repair-01/v2，再只读重跑六个 frozen ZIP并生成新的六份 proposal。

删除/重建完成后必须向主 Agent报告精确旧/新文件名、bytes、SHA和原因。不得为了通过测试保留12份、覆盖同名文件或建立宽松legacy-equivalence。

## 5. 全量验证与证据

必须执行并如实报告：

```powershell
python -m compileall tools/music/material_intake tests/python/test_material_acquisition_wave01b.py
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"
python -m unittest discover -s tests/python -p "test_material_acquisition_wave01b.py"
node --test tests/js/material-intake-batch4a.test.mjs
node --test tests/js/material-acquisition-wave01.test.mjs
node --test tests/js/material-acquisition-wave01b.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality
```

另须：

- 六个正式 ZIP逐项 full stream，exact bytes/SHA、partial只lstat且unchanged；
- 六项整组至少重复一次，proposal byte/hash/idempotence全同；
- 真实 Virtuosity 3,390/3,462/0 orphan闭包；
- tiny 50并发仍1首写/49 idempotent；
- registry 18/0/0/0/pins0、vendor/ZIP/partial/outputs/evidence零改；
- 所有skip、shared-tree失败、网络请求数和peak memory逐项列明。

## 6. 退出标准

- P1 的 raw/unverified evidence完整但绝不被当成runtime verified；
- P2 的raw/accepted/rejected统计对所有pre-record rejection闭合；
- 六份新proposal全部仍blocked、subset null、零准入，真实 Virtuosity关系数闭合；
- 全量验证通过或任何共享无关失败被精确隔离；
- 实现者写 `BATCH4A-acquisition-wave-01b-repair-01-implementation-report.md`，停止写入且不自判PASS；
- 交回同一独立 Reviewer第二次只读复验。任一P0/P1/P2仍存在则继续返修。
