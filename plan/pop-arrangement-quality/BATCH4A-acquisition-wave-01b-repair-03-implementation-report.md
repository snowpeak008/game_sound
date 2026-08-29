# Batch 4A Wave 01B Repair-03 实现报告

> 日期：2026-08-10  
> 执行者：原 Wave 01B 实现 Agent  
> 触发：第三次独立复验 `FAIL（P0=0，P1=1，P2=1）`  
> 性质：离线安全返修；保持零准入、零解压、零试听

## 1. 合同、范围与共享工作树

开始前完整重读 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`、主计划、Wave01B 原 brief、三个 amendment、原实现报告、独立审查 brief/报告 01，以及 Repair-01/02 的全部 brief、amendment、实现报告、独立报告，最后完整读取独立报告 03 与 Repair-03 brief。共享工作树开始时已广泛 dirty/untracked；本轮保留他人改动，没有 reset、checkout、clean 或修复无关文件。

本轮写入严格限于：

- `tools/music/material_intake/archive_subset_wave01b.py`；
- `workers/instrument-render/intake/material-archive-subset-wave-01b.v1.json` 的 inspector/limits identity；
- `tests/python/test_material_acquisition_wave01b.py`；
- `tests/js/material-acquisition-wave01b.test.mjs`；
- `workers/instrument-render/intake/wave-01b-subset-proposals/README.md`；
- 按任务书受控替换的六份 Wave01B current proposal；
- 本报告。

没有修改共享 `intake.py`、`schema_contract.py` 或 proposal schema；没有修改 Wave01A、registry、vendor、正式 ZIP、retained partial、worker/model/audio、Rust/Desktop/IPC/MCP、`outputs/**` 或 `evidence/**`。

## 2. 两项最短 RED 与旧行为

在改 production 前先加入并运行两个独立最短复现：

| finding | RED 测试 | 旧 production 的实际失败 |
|---|---|---|
| P1 logical/physical-line lexer | `test_repair03_red_non_include_preprocessor_preserves_logical_and_physical_line_state` | 对跨行 `#define /* ... */` 与 `#define \\`，错误产生 line 2、line 5 的两个 `Samples/Fake.flac` sample token；bare-CR `//` 又吞掉 line 7 的真实 `Samples/Real.flac`；blockers 为空 |
| P2 README 必存 | `test_repair03_red_missing_readme_prevents_fresh_or_existing_directory_publication` | fresh 缺目录和 existing 缺 README 两种情形都成功写出 JSON，而不是在 stage/final 前拒绝 |

两项均按独立报告 03 原形态先稳定为 RED；完成 production 修复后，前者只产生 line 7 的真实 token且无 blocker，后者两种情形均返回 `MATERIAL_WAVE01B_PROPOSAL_CONFLICT` / `proposal.readme`，并保持 0 final、0 stage。

## 3. P1：统一 physical/logical line lexer

`_lex_raw_sfz_evidence_tokens` 现在是 include、sample、普通文本与 non-include preprocessor 共用的唯一 token/state stream，没有新增关键词 regex scanner，也没有放宽 restricted runtime parser/readiness。

关键闭包如下：

- `_sfz_physical_lines` 与 lexer 的同一换行规则只识别 LF、CRLF、bare CR；CRLF计一个换行，bare CR与LF等价，source line与物理行预算一致；
- `directive_active` 与 normal/line-comment/block-comment/script/quoted/preprocessor 状态正交；non-include directive 的正文永不产生 runtime sample/include relation；
- directive 内开启的 block comment跨物理行保持 comment state；未续行的物理换行结束 directive，但 comment仍继续，comment关闭后的内容按已证明的 normal/directive上下文处理；
- 只有反斜杠紧邻行结束才续行；尾随空白、EOF、未知 escape均稳定产生 `sfz.raw_lexer_directive_continuation` blocker；include continuation仍稳定产生 `sfz.raw_include_syntax`；
- line/block comment中的真实续行也进入相同逻辑，伪 sample/include不产生 relation；
- directive quoted value复用同一 quoted state，只允许 `\"` 与 `\\`；illegal escape/unterminated quote稳定 blocker并停止该 source raw推断；
- exact static quoted `#include` 仍是唯一允许的 include edge；macro、dynamic、comment或continuation不能伪造 include context；
- lexer仅在 parser 已形成验证关系后跳过相应 raw token；失败前看见的 token不会被静默丢弃；runtime parser本身没有变化。

冻结资源预算及 exact/max+1 tiny matrix：

- total text：64 MiB；physical lines：1,000,000；每行 8,192 chars / 32 KiB UTF-8 bytes；
- opcode tokens：1,000,000；state transitions：4,000,000；block-comment depth：1；
- comment/script/quoted/directive bytes各 64 MiB；
- logical directives：1,000,000；directive continuations：1,000,000。

tiny覆盖 LF/CRLF/bare-CR、same/cross-line comment、comment关闭后的 directive/normal token、single/multiple continuation、continuation内伪 include、line/block-comment continuation、macro quote/escape、illegal/unterminated/trailing/dangling continuation、include continuation、真实 include/sample对照、line number，以及上述每项 exact/max+1预算。

## 4. P2：README 是 publication/idempotence 前置条件

production不再创建 proposal目录，也不创建、补写或覆盖 README。每次 managed-directory scan都必须证明：

- 目录已存在且为 regular directory、nonlink、nonreparse；
- 恰有 exact-case `README.md`，且为 regular、nonlink、nonreparse；
- README恰为 3,059 bytes、SHA-256 `1866a2676f9f1fac72a362817b4543b2293b83519bdf4f7fabd6c2aa35cacb6a`；
- case variant、缺失、修改、目录、symlink/reparse/special或第二未知项均 typed fail-closed。

同一 `_safe_proposal_files` / `_scan_managed_proposal_directory` 闭包覆盖 initial publication、existing-file idempotence、owned-stage precommit和commit后的final rescan。tiny fixture显式复制受控 README；production从不替fixture补建。

fault matrix确认：fresh/existing缺README在stage前拒绝；README在stage sync后、precommit前删除或替换时保持0 final/0 stage；commit后README竞态保留完整 canonical final、清理owned stage并返回稳定 closed-directory error，不按路径盲删final或foreign object。

## 5. identity 与受控六项替换

实现与 manifest 同步升级为：

- inspector：`wave01b-safe-archive-inspector-repair03-v4`；
- limits：`wave01b-archive-limits-repair03-v4`。

在 production、64项 Wave01B Python、Node/Ajv、完整fault/cancellation与50并发全部 GREEN 后，于同一安全节点一次性验证下列六项的 resolved containment、exact filename、regular/nonlink/nonreparse、bytes与SHA-256；六项全部一致，且目录当时恰为六个JSON加受控README：

| 被替换 Repair-02 proposal | bytes | SHA-256 |
|---|---:|---|
| `virtuosity-drums--c6c5d0fe11a394e9--ea70c84774e54656.v1.json` | 6,109,994 | `072a73dff0c41c2c679adf6ae14ce23a0d8f91fd2a55f321fca1562e23fd5977` |
| `swirly-drums--dbeb1ad04052da1b--31224e55ea574824.v1.json` | 2,451,178 | `68922393215eabe60e934898ff04a5ee2feebb8b31581135e5ab139b34a93876` |
| `growlybass--b92dca75494fa39d--5702f19242888b0b.v1.json` | 180,269 | `40f9a55bcd60d3db3d76020b0e8063be99a80eb3dc41538d846b2a09e234c152` |
| `swagbass--4b4db964413be99a--9aa9630a24512ece.v1.json` | 159,174 | `324abac1cf94b50a93a39e180d361abdec1305bdcd07a84cb2eebbf955b779f2` |
| `dsmolken-double-bass--380986bb52ee6b64--31936d6b645ef1d5.v1.json` | 167,306 | `38ceefbf15cb94d57591b8327fe11ca0c469fd15d6a55ce18b25adfb5188f240` |
| `emilyguitar--ffef3b2897276382--a9e9e0580959848b.v1.json` | 153,271 | `51db868789f193e2e73b0e9d0e8d5ee2a4bb7c9e8b42a687d0bb780373c6286f` |

随后只用 `apply_patch` 精确删除上述六个JSON；没有glob、递归删除或README删除。该删除在当前工作区不可直接恢复，但可由六个frozen ZIP确定性重建；删除事实已立即报告主 Agent。README保留，旧六项均absent后才开始真实重建。

## 6. 真实六 ZIP 两轮结果

第一轮逐source full-stream并用 `tracemalloc`记录Python peak；第二轮再次全读同一archive并逐字节验证 current proposal。两轮均匹配frozen archive bytes/SHA，`partial_metadata_unchanged=true`、strict production true；第二轮六项全部 `proposal_idempotent=true`。

| source | archive bytes | archive SHA-256 | first / second seconds | first Python peak bytes | status |
|---|---:|---|---:|---:|---|
| Virtuosity | 1,227,151,376 | `c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a` | 31.921 / 7.213 | 54,034,236 | `blocked_archive` |
| Swirly | 868,594,745 | `dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3` | 57.012 / 17.396 | 59,316,805 | `blocked_license` |
| Growlybass | 167,454,256 | `b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc` | 31.853 / 3.434 | 54,746,024 | `blocked_license` |
| Swagbass | 144,579,232 | `4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a` | 33.085 / 3.253 | 55,083,507 | `blocked_license` |
| DS Molken | 265,232,156 | `380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb` | 31.415 / 3.043 | 55,666,419 | `blocked_archive` |
| Emily | 103,484,350 | `ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb` | 39.375 / 2.835 | 56,495,120 | `blocked_license` |

新 Repair-03/v4 proposal identity：

| current proposal | bytes | SHA-256 |
|---|---:|---|
| `virtuosity-drums--c6c5d0fe11a394e9--80eec5f2eaf02b6e.v1.json` | 6,109,994 | `8a9d17252859acd1bd65c522f2fc8193d6491ad52c7ad85738ca6696ef7428a9` |
| `swirly-drums--dbeb1ad04052da1b--ad62df28cb3243db.v1.json` | 2,451,178 | `bba1c04aa43da4479c8021ae41650465cbfb5652ff436fc0321339f67cdf5cd6` |
| `growlybass--b92dca75494fa39d--246c8e764829fb25.v1.json` | 180,269 | `eada35052b34679ecaa4f764a8b974c2b2df738c47a71e96fa08f9bc40695d3a` |
| `swagbass--4b4db964413be99a--3f64225fdb53757c.v1.json` | 159,174 | `3e871b3f74b94e10d983fbcaea20e4740a34d8b39141390c61f2dbe3b82d1fe1` |
| `dsmolken-double-bass--380986bb52ee6b64--77aa115194b5cac8.v1.json` | 167,306 | `2be1b2805bc5dd25dad378da571c2af087a0f4e53753c21d2e2f35345badff45` |
| `emilyguitar--ffef3b2897276382--006ccebc622cf74d.v1.json` | 153,271 | `51652660228ec76034e0bc94933aca593ce0b5cedb7f8628089f4681396b6c05` |

真实分类、许可与SFZ闭包保持不变：

| source | central / root | exact regular-entry分类 | license blockers | SFZ blocker fields（count） |
|---|---|---|---|---|
| Virtuosity | 5,357 regular、0 rejected；multi-component | ancillary 78、forbidden 540、legal 2、runtime 1,347、unsupported 3,390 | `license_cc0_text`, `unreviewed_legal_metadata` | opcode 8、raw include missing 21、raw non-WAV missing 120、raw WAV unverified 100、sample 366、section 35、syntax 1 |
| Swirly | 5,102 regular、0 rejected；multi-component | ancillary 152、legal 2、runtime 4,948 | `license_cc0_text`, `unreviewed_legal_metadata` | opcode 8、raw include syntax 1、raw non-WAV missing 121、raw WAV unverified 115、sample 1、section 122、syntax 1 |
| Growlybass | 4 accepted dirs + 389 regular、0 rejected；single root | legal 2、runtime 387 | `license_cc0_text`, `readme_additional_restriction` | raw sample dynamic 7、section 7 |
| Swagbass | 3 accepted dirs + 348 regular、0 rejected；single root | legal 2、runtime 346 | `license_cc0_text`, `readme_additional_restriction` | raw sample dynamic 5、section 5 |
| DS Molken | 5 accepted dirs + 406 regular、0 rejected；single root | forbidden 401、legal 2、runtime 3 | `license_cc0_text`, `readme_additional_restriction` | raw sample dynamic 3、section 3 |
| Emily | 3 accepted dirs + 331 regular、0 rejected；single root | legal 2、runtime 329 | `license_cc0_text`, `readme_additional_restriction` | raw sample dynamic 6、sample 2、section 4 |

Virtuosity保持任务书冻结结果：3,390 FLAC dependencies、3,462 lexical raw evidence、0 parser-verified non-WAV evidence、0 dependency orphan/ambiguous/unproven、8 fixed-base static include contexts。所有 FLAC仍仅为evidence-only unsupported runtime dependency，未进入 canonical runtime subset；其余source没有产生unsupported dependency proposal。六项均 `canonical_runtime_subset=null`，license/SFZ blocker没有被Repair-03放宽。

## 7. tiny、fault、并发与全量回归

最终命令结果：

- `python -m compileall tools/music/material_intake tests/python/test_material_acquisition_wave01b.py`：通过；
- `python tools/music/material_intake/run_batch4a_tests.py`：43 discovered，40 pass、3个Windows filesystem symlink privilege环境skip；ZIP metadata link覆盖未skip；
- Wave01 Python：36/36通过；
- Wave01B Python：64/64通过；含Repair-03完整lexer/README矩阵、既有parser/raw/central/status双向语义、publication fault/cancellation，以及50并发的1首写/49 idempotent；
- Node/Ajv：Batch4A 5/5、Wave01 3/3、Wave01B 2/2；
- `npm.cmd run check:workspace`：PASS，2个JavaScript workspace manifests；
- `npm.cmd test`：310 total、309 pass、0 fail、1个ModelPack symlink环境skip；
- scoped `git diff --check`：通过。

publication fault matrix继续覆盖短写、zero/mid write、fsync/readback/link、owned-stage identity、foreign winner、partial/ZIP/Wave01A/registry临门变化、precommit全目录变化、postcommit durability/README竞态与cancellation。最终目录没有stage泄漏，任何fail-closed路径均未产生partial final。

## 8. 零准入、资源与安全审计

- registry strict validation通过：18 sources，enabled 0、acquired 0、ready 0、pins 0；canonical SHA-256仍为 `ba4f8cf6553d3594f6514b09adfb59fb2c38e3eaee7590e56c1c541ae908c0b9`；
- 六份current proposal均schema/semantic/canonical identity通过；registry snapshot均为 `not_acquired`、`inspection_only`、`pins_present=false`；全部blocked、subset null；
- proposal目录最终恰为六个current JSON加exact README，所有七项均regular/nonlink/nonreparse，0 owned stage、0 foreign、0旧defect JSON；
- 六份Wave01A proposal最终SHA逐项匹配manifest；六个ZIP两轮full-stream匹配frozen bytes/SHA，最终均regular/nonlink/nonreparse；没有把任何member解压到磁盘；
- retained partial始终仅通过 `lstat`/外部stat检查，内容从未打开；最终仍为regular/nonlink/nonreparse、1,227,151,376 bytes、mtime UTC `2026-08-09T20:03:21.9355149Z`；
- vendor只读快照仍为883 files / 100 directories，与独立报告03基线一致；
- 网络请求0；未运行sfizz、production worker、模型、GPU、FFmpeg或真实音频播放/试听；未写registry、vendor、ZIP、partial、Wave01A、outputs或evidence；
- 共享工作树仍广泛dirty/untracked，本轮没有清理或覆盖他人改动。所有正式资源预算均未超限，没有隐藏Wave01B skip。

## 9. 交接

实现与产物写入到本报告为止。此结果只交同一独立Reviewer做第四次只读复验；本报告不自判PASS，也不授权Wave01C、pin、promotion、安装、解压、试听或任何素材准入。Reviewer应重点复核统一lexer的directive/comment/continuation/bare-CR状态、README四阶段闭包与postcommit竞态、Virtuosity `3,390/3,462/0/8`、六份proposal identity及两轮byte stability。
