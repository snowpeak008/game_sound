# Batch 4A Wave 01B Repair-01 实现报告：FLAC 关系证据与 raw central 闭包

> 日期：2026-08-10  
> 实现状态：Repair-01 的实现、tiny RED→GREEN、六个 frozen ZIP 只读重检、整组 idempotence、全量回归与范围审计均已完成；**实现者不自判 PASS**。本报告提交原独立 reviewer 复验。  
> 本报告不构成素材准入、法律批准、SFZ/FLAC runtime 兼容、试听质量或 ready 结论。

## 1. 修复范围

本轮严格限于 Repair-01 brief、Static Include Context Amendment-01 和 Defect Proposal Replacement Amendment-02 允许的文件：

- `tools/music/material_intake/archive_subset_wave01b.py`；
- `schemas/music/material-archive-subset-proposal.v1.schema.json`；
- `workers/instrument-render/intake/material-archive-subset-wave-01b.v1.json` 的 inspector/limits identity；
- `tests/python/test_material_acquisition_wave01b.py`；
- `tests/js/material-acquisition-wave01b.test.mjs`；
- `workers/instrument-render/intake/wave-01b-subset-proposals/README.md` 与恰好六份 current proposal；
- 本实现报告。

没有修改共享 `intake.py`、`schema_contract.py`、registry、Wave 01A proposal、vendor、正式 ZIP、retained partial、worker、模型、音频、Rust、desktop、IPC/MCP、`outputs/**` 或 `evidence/**`。本轮网络请求数为 0；未运行 sfizz、worker、模型、GPU、FFmpeg 或音频程序；没有把 ZIP member 解压到磁盘。

Inspector identity 已冻结为：

- `wave01b-safe-archive-inspector-repair01-v2`；
- `wave01b-archive-limits-repair01-v2`。

## 2. 独立报告缺陷的 RED→GREEN

### 2.1 P1：两层 non-WAV evidence

独立复现先确认旧 proposal 的真实缺陷：Virtuosity 有 3,390 个 FLAC dependency，但 `reference_evidence` 为 0，因而 3,390 项全部被误记为 orphan。

修复后保留两种且仅两种 verification：

- `parser_verified_non_wav`：受限 parser 已形成的 exact unsupported non-WAV relation；
- `raw_unverified_non_wav`：bounded、evidence-only lexical relation。

Raw scanner 只读取既有 1 MiB/member capture 边界内、strict UTF-8 成功的 SFZ 文本。它有固定的 total text bytes、lines、line chars、opcode tokens、per-dependency evidence、global evidence 和 proposal bytes 上限。宏、dynamic expression、URI、absolute/drive/UNC/ADS、反斜杠、control、escape、case/NFC 模糊、missing、ancillary、WAV 和 unknown target 均不能形成 non-WAV evidence；只能保留 stable blocker 或现有 parser 结果。

Parser 只在真正形成 `unsupported_runtime_dependency` relation 时对 raw non-WAV relation 去重。Parser 仅看见 token、随后 missing/invalid/ancillary，不能抑制 raw scanner。已验证 WAV 仍属于既有 parser relation，不会被 raw 层伪造成 non-WAV evidence。

每条 evidence 绑定 `source_sfz`、source entry SHA-256、source line、target path 和 verification。Raw evidence 还绑定原始 static literal `requested` 与非空 canonical `context_root_sfzs`。依赖内 evidence、`sfz_closure.raw_non_wav_reference_evidence`、parser references、`referenced_by`、classification path/hash/bytes 和 evidence summary 均由 Python semantic validator 双向闭合。

### 2.2 Amendment-01：bounded static include-context proof

真实只读诊断确认 Virtuosity 的 3,462 个 `.flac` lexical token 按 leaf parent 解析为 0 命中；按 candidate root SFZ parent 作为固定 base，并沿 strict static include chain 证明时，为 3,462 命中、3,390 unique target、0 missing/ambiguous。

实现没有使用 filesystem 最浅层、ancestor fallback、basename 搜索、case/NFC 模糊、`Programs` hard-code 或 source-specific heuristic。它对每个 bounded SFZ candidate root：

1. 以 candidate root parent 为整个 context 的固定 base；
2. 只跟随 exact quoted static `#include` literal；
3. nested include 保持同一 fixed base，不 rebasing 到 leaf parent；
4. 只接受 exact existing runtime-candidate `.sfz` target；
5. 对 roots、nodes、bytes、lines、tokens、edges、depth 和 roots-per-token 均实行 frozen max/max+1 边界；
6. cycle、dynamic/macro、URI、absolute、backslash、escape、case/NFC、missing 和 ambiguous target 均 fail closed。

同一 lexical `(source_sfz, source_line, target_path)` 经多个 proven roots 命中同一 exact target 时，只生成一条 evidence，并合并 sorted unique roots；若不同 roots 命中不同 target，生成 `sfz.raw_context_ambiguous_target` blocker且不造 evidence。Proposal 保存实际使用的 8 个 Virtuosity context proof；standalone validator 校验 fixed base、reachable nodes、include edges、acyclic/reachable graph、classification binding 和 raw target closure，真实 ZIP 重检则每次重新从 captured archive text 推导 graph。

### 2.3 P2：raw / accepted / rejected central 三层统计

Raw central facts 在任何 acceptance 或 early `continue` 前计入：entry、directory/non-directory、compressed/unpacked bytes 和 max depth。Proposal 新增 accepted directory/non-directory、rejected count 和 bounded rejected records；每个 rejected record绑定 unique central index、entry kind、safe path（仅在已安全 canonicalize 时）、bytes/depth 和 blockers。

Semantic validator强制：

```text
raw entry = raw directory + raw non-directory
accepted directory = validated directory metadata count
accepted non-directory = entry classifications count
raw entry = accepted directory + accepted non-directory + rejected
rejected count = unique rejected central indices
raw compressed/unpacked totals = accepted + rejected byte facts
raw max depth = max(accepted and rejected depth facts)
```

Tiny matrix覆盖 exact/case/NFC regular collision、file-directory、duplicate/case directory、invalid directory body/compressed/unpacked/CRC/flag、symlink/reparse/special directory，以及 regular symlink作为 accepted non-directory forbidden 对照。删除/伪造 rejected record、duplicate index、count/bytes/depth mutation均被拒绝。

## 3. Tiny、schema 与并发矩阵

Wave 01B Python suite 当前为 40 tests，全数通过。Repair-01 相关覆盖包括：

- parser-verified FLAC、parser missing 后 static-context raw evidence、invalid opcode/section 后续 FLAC；
- duplicate token/source、同 target 多行、parser/raw 去重；
- 三层 fixed-base include chain、leaf-parent 0-hit 对照、两个 roots 同 target 合并、不同 target ambiguous；
- candidate root path depth independence、nested include no-rebase；
- dynamic/macro/URI/absolute/drive/UNC/backslash/escape/case/NFC/missing/cycle；
- roots/nodes/bytes/lines/tokens/edges/depth/roots-per-token exact 与 max+1；
- orphan FLAC、evidence delete/forge/wrong line/hash/verification/referenced_by；
- context root/fixed-base/reachable/edge mutation与真实 ZIP fresh recomputation conflict；
- P2 raw/accepted/rejected partition与全部 reverse semantic mutation；
- exact `README.md` 保护，其他未知 output entry fail closed；
- 50 个 concurrent tiny inspection：1 个首写、49 个 idempotent。

Ajv strict 2020-12 matrix验证 raw evidence 的 `requested`/non-empty `context_root_sfzs` 条件字段、parser evidence 禁止携带 raw-only 字段、static context/edge 的 closed object，以及 accepted/rejected/raw evidence/static contexts/reachable nodes/edges/context roots 全部 exact/max+1 上限。Python local schema evaluator与 Ajv 均通过。

## 4. 受控 proposal 删除记录

所有删除均先在同一安全节点验证 resolved proposal-root containment、exact filename、regular、nonlink、nonreparse、bytes 和 SHA-256；任何一项不一致都不会删除。删除只使用 `apply_patch` 精确目标，没有 glob、递归删除或 README 删除。删除在本工作区内不可恢复，但正式 frozen ZIP 可确定性重建 proposal。

Repair-01 brief 授权删除的六份独立审查缺陷 proposal：

| source | 删除文件 | bytes | SHA-256 |
|---|---|---:|---|
| Virtuosity | `virtuosity-drums--c6c5d0fe11a394e9--25fc634aa58bdc4b.v1.json` | 2,353,716 | `b6fe7d90ece09ae4fc60555cd5b04d72643a543bdb6fe053f293aca0fbabd36a` |
| Swirly | `swirly-drums--dbeb1ad04052da1b--30144d42d944d4c9.v1.json` | 2,181,476 | `8310da1acf480ccfbe8386ca92a391e48c1a43e3755e492a71245948be1d810b` |
| Growlybass | `growlybass--b92dca75494fa39d--21fbce1aeb3e3a0a.v1.json` | 161,350 | `c0707a3fd62696500f9ebc67a38f5da3929a545b5957de61c6762d2ac2315d9d` |
| Swagbass | `swagbass--4b4db964413be99a--e68c5b06067664f3.v1.json` | 142,399 | `01d019f634ee7b0e09aa8e5173647dd711ee701fc17ed31d341bc1b86660d7b5` |
| DSmolken | `dsmolken-double-bass--380986bb52ee6b64--ba8dd4f89b4daca5.v1.json` | 147,825 | `4e18648be457d640e558ca3633bc9fe9642e159fcfab4f84bfe0c5d44c34d2d2` |
| Emily | `emilyguitar--ffef3b2897276382--bdaf214356dfc3cf.v1.json` | 137,154 | `220f143cdf2a3adbc963c3ddf2dda2f08f10cfa275c0d15f9becab99ff9c7d94` |

首次 Repair-01 Virtuosity 实跑暴露 static include-context 缺口，生成了未覆盖/未通过验收的开发 proposal。Amendment-02 再次精确授权后删除：

| 删除文件 | bytes | SHA-256 | 原因 |
|---|---:|---|---|
| `virtuosity-drums--c6c5d0fe11a394e9--9cd7f0efacdbf559.v1.json` | 2,722,614 | `46ca9fcc95ceae1244fd4fe32cc3836724c209a277e7f5a7cd47541dd9ba11f4` | 3,390 dependencies / 0 evidence / 3,390 false orphan |

删除后确认旧目标不存在，`README.md` 保留为 regular/nonlink/nonreparse（1,710 bytes；当时 SHA-256 `b61d14fe0db2ba3d5664eda4bcf570a7bb1c71d0cffffbe95920de0fe654b1fd`），再生成预计算 identity 完全一致的新 Virtuosity proposal。

## 5. 六个 frozen ZIP 首轮真实检查

每项均由唯一 source-id API 派生 exact SHA-named ZIP，完整 full-stream bytes/SHA 后才检查。ZIP member 未落盘；retained partial 只做前后 `lstat` identity 比较且每项 unchanged。

| source | archive bytes / SHA prefix | 首写 time / tracemalloc peak | raw central（dir/non-dir；accepted；rejected；depth） | classification | status |
|---|---|---:|---|---|---|
| Virtuosity | 1,227,151,376 / `c6c5d0fe…1963a` | 13.089s / 32,419,197 | 5,357（0/5,357；0/5,357；0；5） | runtime 1,347；ancillary 78；unsupported FLAC 3,390；forbidden 540；legal 2 | `blocked_archive` |
| Swirly | 868,594,745 / `dbeb1ad0…36c3` | 26.972s / 20,667,290 | 5,102（0/5,102；0/5,102；0；4） | runtime 4,948；ancillary 152；legal 2 | `blocked_license` |
| Growlybass | 167,454,256 / `b92dca75…374bc` | 3.048s / 3,342,336 | 393（4/389；4/389；0；3） | runtime 387；legal 2 | `blocked_license` |
| Swagbass | 144,579,232 / `4b4db964…535a` | 2.754s / 3,036,994 | 351（3/348；3/348；0；3） | runtime 346；legal 2 | `blocked_license` |
| DSmolken | 265,232,156 / `380986bb…7ccb` | 2.531s / 2,244,649 | 411（5/406；5/406；0；4） | runtime 3；forbidden 401；legal 2 | `blocked_archive` |
| Emily | 103,484,350 / `ffef3b28…cacb` | 3.037s / 4,818,935 | 334（3/331；3/331；0；3） | runtime 329；legal 2 | `blocked_license` |

六个 archive 的 compressed/unpacked totals分别为：

- Virtuosity：1,226,220,780 / 1,488,795,308；
- Swirly：867,768,113 / 1,826,996,675；
- Growlybass：167,398,040 / 190,765,319；
- Swagbass：144,531,082 / 174,246,979；
- DSmolken：265,162,622 / 288,893,301；
- Emily：103,437,104 / 125,538,629。

真实 ZIP 恰好没有需要序列化的 rejected central member；pre-record rejection 的非零路径由 tiny matrix覆盖。所有 raw totals仍通过 accepted/rejected closure。

### 5.1 Virtuosity relation 验收

- unsupported dependency：3,390；
- total lexical evidence：3,462；
- `raw_unverified_non_wav`：3,462；
- `parser_verified_non_wav`：0；
- false orphan：0；
- serialized static contexts：8；
- top-level status：`blocked_archive`；
- canonical runtime subset：`null`。

`sample.header` 的 540 个 archive blocker、license blocker 和 restricted SFZ parser blocker均保留。Raw evidence没有进入 runtime references、没有解析 FLAC、没有使 source compatible/ready。

### 5.2 其他 source 的 blocker 保留

- Swirly license仍为 blocked；152 ancillary 包括 XML 18、PNG 72、PDF 1、Kontakt 3、GUI txt 58，paired unpaired count为 0。SFZ closure仍 blocked，raw layer没有产生 non-WAV evidence。
- Growlybass、Swagbass、Emily均因现有 license/readme约束为 `blocked_license`，SFZ closure也保持 blocked。
- DSmolken 的 401 个 WAV 继续因 `sample.header` classified forbidden，顶层为 `blocked_archive`。
- 除 Virtuosity 外五项 unsupported dependency均为 0；不存在 evidence 或 false orphan。

## 6. 当前六份 canonical proposal

| source | proposal | bytes | SHA-256 |
|---|---|---:|---|
| Virtuosity | `virtuosity-drums--c6c5d0fe11a394e9--f460be90c91cc38f.v1.json` | 6,109,995 | `8099d77fba0df9a550d4d4cc306c8655f80b476251dbb0215660e6f33aede490` |
| Swirly | `swirly-drums--dbeb1ad04052da1b--a9748f251243ec5d.v1.json` | 2,451,179 | `f40d58f92e762dd0cfeecd9bea3df36eeb5455e6f86c80d5f353b1dece5afc01` |
| Growlybass | `growlybass--b92dca75494fa39d--e12b0d309cab7297.v1.json` | 180,359 | `a92d8374df27f8355d4606256cd6e5e2ae11772aad282cc96d35b6299aa559fc` |
| Swagbass | `swagbass--4b4db964413be99a--fe255a3db89808b7.v1.json` | 159,264 | `1ac258587cecfe6daef17a394c96abe645ab7ccc46971473815bec7b38474662` |
| DSmolken | `dsmolken-double-bass--380986bb52ee6b64--1890d322d89208f8.v1.json` | 167,396 | `08af018cb2bdb9a6f65e90de28819fdff9ff445ecbbe9e6025bca34e3a2b80e6` |
| Emily | `emilyguitar--ffef3b2897276382--87b3494df554ecf4.v1.json` | 153,361 | `02b28e71319c728453414f794c623e9e332c66fece776798ca088596e377cb02` |

目录中除以上六份 JSON 外只有 `README.md`。六份均为 regular/nonlink/nonreparse，均通过 Python schema+semantic validator；inspector/limits identity一致；全部 `canonical_runtime_subset=null`，全部 status为 `blocked_*`。

## 7. 整组六项重复与 idempotence

首轮生成后，固定顺序再次 full-stream 全部六项。每项 `proposal_idempotent=true`、partial metadata unchanged，filename/bytes/SHA 与首轮逐字节一致：

| source | repeat time / peak bytes | result |
|---|---:|---|
| Virtuosity | 13.330s / 32,415,641 | byte-stable / idempotent |
| Swirly | 20.545s / 18,453,536 | byte-stable / idempotent |
| Growlybass | 2.719s / 3,091,771 | byte-stable / idempotent |
| Swagbass | 2.343s / 2,784,228 | byte-stable / idempotent |
| DSmolken | 2.149s / 1,937,257 | byte-stable / idempotent |
| Emily | 2.666s / 4,561,959 | byte-stable / idempotent |

整组 repeat wall time为 43.752s；六项完整 archive read总量为 2,776,496,115 bytes。

## 8. 全量测试结果

已执行并通过：

- `python -m compileall tools/music/material_intake tests/python/test_material_acquisition_wave01b.py`；
- `python tools/music/material_intake/run_batch4a_tests.py`：43 discovered，40 pass，3 个 Windows filesystem symlink privilege显式 skip；ZIP metadata link coverage未 skip；
- `python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"`：36/36 pass；
- `python -m unittest discover -s tests/python -p "test_material_acquisition_wave01b.py"`：40/40 pass；
- `node --test tests/js/material-intake-batch4a.test.mjs`：5/5 pass；
- `node --test tests/js/material-acquisition-wave01.test.mjs`：3/3 pass；
- `node --test tests/js/material-acquisition-wave01b.test.mjs`：2/2 pass；
- `npm.cmd run check:workspace`：PASS，2 个 JavaScript workspace manifests；
- `npm.cmd test`：308 tests，307 pass，1 个环境性 ModelPack symlink skip，0 fail；
- `git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality`：通过。

没有隐藏 skip 或 Wave 01B 失败。两个命令组中的 skip均来自当前 Windows symlink创建权限，不涉及本轮 ZIP metadata link/reparse tiny coverage。

## 9. 范围与零准入审计

Registry重新加载并通过 strict validation：

- source count 18；
- `candidate_only` 18；
- `not_acquired` 18；
- `inspection_only` 18；
- acquisition enabled 0；
- archive pin count 0；
- canonical SHA-256 `ba4f8cf6553d3594f6514b09adfb59fb2c38e3eaee7590e56c1c541ae908c0b9`。

六份 proposal内 registry snapshot均为 `not_acquired`、`inspection_only`、`pins_present=false`。正式 ZIP 每次 full-stream 前后保持 exact inode/device/size identity并匹配 frozen bytes/SHA。Retained partial始终只经 `lstat`；最终外部 metadata为 regular/nonlink/nonreparse、1,227,151,376 bytes，检查前后未变，内容未打开。Wave 01A proposal在每次真实 source检查前均以冻结 SHA复验。

共享工作树在任务开始前已广泛 dirty/untracked（包括 `outputs/` 与 intake tree），本轮保留所有他人改动，没有 reset、checkout、清理或尝试修复无关文件。本轮没有对 registry、vendor、ZIP、partial、Wave 01A、outputs或evidence发出写操作。

## 10. 交接

实现者在写完本报告并完成最终只读复验后停止写入，不自判 PASS。请原独立 reviewer重点复验：

1. P1 parser/raw evidence双向闭包与 raw-only non-admission；
2. Amendment-01 fixed-base include graph、ambiguous target与所有资源上限；
3. P2 raw/accepted/rejected central reverse closure；
4. Virtuosity 3,390 / 3,462 / 0 与 8 contexts；
5. 六份 proposal identity、byte stability、blocked status和 subset null；
6. registry/vendor/ZIP/partial/Wave 01A/outputs/evidence零准入边界。

只有独立 reviewer可给出后续 PASS/返修裁决；本报告不授权 Wave 01C、pin、promotion、安装、解压或试听。
