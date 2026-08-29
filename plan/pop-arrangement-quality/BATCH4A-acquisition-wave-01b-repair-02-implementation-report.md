# Batch 4A 获取 Wave 01B Repair-02 实现报告

> 日期：2026-08-10  
> 执行者：原 Wave 01B 实现 Agent  
> 性质：Repair-02 实现与自测记录；不是独立复验或 PASS 裁决

## 1. 任务边界与前置合同

本轮完整重读并遵守 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`、Batch 4A 主计划/intake、Wave 01A 原 brief 及全部 repair/amendment/实现与独立 PASS 报告、Wave 01B 原 brief、三个 amendment、Repair-01 brief/两个 amendment/实现报告、两次独立复验报告和 Repair-02 brief。

实际修改范围只有：

- `tools/music/material_intake/archive_subset_wave01b.py`；
- `schemas/music/material-archive-subset-proposal.v1.schema.json`；
- Wave 01B manifest 的 inspector/limits identity；
- Wave 01B Python/JS tiny tests；
- Wave 01B proposal README 和受控替换后的六份 current proposal；
- 本实现报告。

没有修改共享 `intake.py`、`schema_contract.py`、Wave 01A、registry、vendor、正式 ZIP、retained partial、worker/model/audio、Rust、desktop、IPC/MCP、`outputs/**` 或 `evidence/**`。共享工作树在开始前已广泛 dirty/untracked；本轮没有 reset、checkout 或清理他人文件。

## 2. RED 固化

先增加六项独立复现，首次运行形成 6 个 test case、7 个预期失败：

| finding | 首次 RED 事实 |
|---|---|
| P1.1 shared lexer | comment/script/macro/非 opcode boundary 伪造了 5 条 raw relation |
| P1.2 parser matrix | 协调降级 state/verifier 并删除 evidence/referenced_by/summary 后仍被接受；删除 reference/evidence 但保留 patch count/path 也未闭合 |
| P2.1 raw root | safe rejected `Other/Broken/` 未进入 root layout |
| P2.2 status | `blocked_archive` 可协调降为较低优先级 status/next-step |
| P2.3 full directory | expected proposal 前后出现同 source/unknown source 文件时存在提前 idempotent 漏检 |
| P2.4 publication | 17-byte short write 后留下 final-named 损坏 JSON |

实现过程中又先后用更细的 tiny 负例固化并关闭：伪 include context、跨行 block comment、script closing 后 token、escaped quote、`$sample`、`foo.sample`、`nonsense>sample`、no-whitespace comment/script/header boundary、nested/unterminated comment/script/quote、illegal escape、include/sample cross-forge、target-class mismatch、late foreign directory entry、协调 license/forbidden priority 篡改、zero/mid write、fsync/readback/link/close、canonical/foreign winner、unknown stage identity、precommit partial mutation，以及 `KeyboardInterrupt` owned-stage 泄漏。

## 3. P1.1：bounded 单遍 shared lexer

新增私有 `_lex_raw_sfz_evidence_tokens`，include graph 与 raw sample evidence只消费同一 `_RawSfzToken` 流，不再各自重新正则解释原文。状态与边界包括：

- normal、quoted、line comment、跨行 block comment、script、preprocessor；
- exact static quoted `#include` directive；
- exact assignment opcode boundary和确定性 section-header boundary；
- 仅 `\"`/`\\` 两种 quoted escape；其他 escape、unterminated/nested/ambiguous state均生成 stable lexical blocker并停止猜测；
- comment、script、macro declaration、普通 quoted 字符串中的伪 sample/include不产生 relation；
- `$sample`、identifier prefix/suffix/member形式和裸 `>` 不成为 sample opcode。

新 frozen 资源边界为：state transitions 4,000,000；comment/script/quoted各 64 MiB；block-comment depth 1；并继续共享已有总 text bytes、line count、line chars、opcode tokens、evidence和static graph的 exact/max+1 限制。所有边界均有 exact/max+1 tiny；raw 层仍只是 evidence，不改变 restricted runtime parser、readiness或 FLAC 兼容性。

## 4. P1.2：parser relation/patch/evidence 双向矩阵

新增共享纯 projection/validation：

- target classification 唯一派生 sample/include 的 target metadata、runtime format、state与parser verification；
- WAV、unsupported non-WAV、missing、excluded ancillary、invalid extension/case/NFC和include target各自保持唯一矩阵；
- complete parser projection必须恰含全部 accepted SFZ patch；blocked/complete 与 canonical blocker集合双向一致；
- patch `sample_reference_count`、`sample_paths`、`include_targets` 从 relation graph重算；
- root flags/count从 unique patch paths与bounded acyclic include graph重算；
- parser-verified non-WAV evidence与unsupported target relation双向相等；dependency bytes/hash/kind、`referenced_by` 和 summary继续反向闭合；
- successfully parsed patch不允许附带 invalid/missing/excluded relation。

协调修改所有镜像字段、删除 relation/evidence、伪造一致 patch/ref/evidence但违背target classification、include/sample交叉伪造均 fail closed。Runtime parser本身未放宽。

## 5. 四项 P2 修复

### 5.1 Raw root layout

`_derive_root_layout` 是 builder/validator共用的纯函数，输入为 accepted classifications、validated directories和所有已有 safe canonical relative path的 rejected entries。Unsafe raw name仍不持久化。顶层同名 file/directory事实显式派生 `mixed` component；只有单一纯 directory component可成为 `single_directory_root`。Root kind/directory/components/top names/hash协调篡改仍被反向重算拒绝。

### 5.2 Canonical status/next-step

Builder和validator共用 `_derive_canonical_disposition`：

```text
forbidden -> blocked_archive / remain_blocked
license -> blocked_license / license_review_required
SFZ -> blocked_sfz_closure / sfz_contract_required
unsupported -> blocked_runtime_dependency / flac_parser_required（或对应 runtime 建议）
otherwise -> requires_independent_review / independent_review
```

此外，license status与其blockers、SFZ status与其blockers、forbidden classifications与archive blockers均反向闭合，不能通过协调修改嵌套事实来降级优先级。全部单项、组合、优先级、status-only与next-step-only tiny均覆盖。

### 5.3 Managed directory先全扫

每次 idempotent 判断前完整枚举并验证：

- exact `README.md` 为 regular/nonlink/nonreparse；
- 其余每项均为 regular/nonlink/nonreparse、closed filename、frozen six-source allowlist；
- 每 source至多一个 current identity；
- filename/content/source/archive/proposal identity及canonical bytes一致；
- same-source不同identity、known/unknown source、排序前后、case variant、foreign/stage/special entry均为 typed conflict。

Owned stage写完且所有 source pin复核后，再做一次只忽略该 exact descriptor-bound stage的完整 precommit directory scan；late foreign entry在 final commit前即阻断。50并发 tiny保持 1 首写/49 idempotent、无 hang或额外文件。

### 5.4 异常安全 publication

Publication使用同目录随机 owned stage、exclusive create、稳定 device/inode（Windows volume/file index）身份、regular/nonreparse检查、完整 write loop、fsync、descriptor readback、precommit source-pin/partial checks、atomic no-replace hard-link commit、final readback、stage handle-bound删除、directory durability和closed-directory rescan。

Windows stage handle只允许外部共享读取，不允许替换/删除；cleanup只作用于创建 handle与path仍绑定的对象。Identity不明时返回 `MATERIAL_WAVE01B_PROPOSAL_CLEANUP_FAILED` 并保留可识别stage，不做path-blind unlink。Canonical concurrent winner被接受为idempotent；foreign winner原样保留并报conflict。`KeyboardInterrupt`等 `BaseException` 也先做identity-bound cleanup再原样传播；cleanup失败则typed cleanup error优先。

Fault matrix覆盖 short/zero/mid write、fsync、close、stage readback、link、late directory entry、canonical/foreign winner、unknown identity、partial last-minute mutation和process-level cancellation。所有identity仍可证明且未commit的fault均为0 final damage/0 stage；unknown identity按合同typed保留可识别stage；commit后close fault保留完整canonical final，retry为idempotent。

## 6. Schema、manifest与受控旧 proposal 替换

Schema新增 closed root component `mixed`，并保留target category/conditional evidence的严格枚举。Inspector identity升级为：

- `wave01b-safe-archive-inspector-repair02-v3`；
- `wave01b-archive-limits-repair02-v3`。

修改前，六项 finding、production tiny、Python semantic和Ajv矩阵均 GREEN。随后在同一安全节点逐项验证 resolved containment、exact filename、regular、nonlink、nonreparse、bytes与SHA-256：

| 旧 defect proposal | bytes | SHA-256 |
|---|---:|---|
| `virtuosity-drums--c6c5d0fe11a394e9--f460be90c91cc38f.v1.json` | 6,109,995 | `8099d77fba0df9a550d4d4cc306c8655f80b476251dbb0215660e6f33aede490` |
| `swirly-drums--dbeb1ad04052da1b--a9748f251243ec5d.v1.json` | 2,451,179 | `f40d58f92e762dd0cfeecd9bea3df36eeb5455e6f86c80d5f353b1dece5afc01` |
| `growlybass--b92dca75494fa39d--e12b0d309cab7297.v1.json` | 180,359 | `a92d8374df27f8355d4606256cd6e5e2ae11772aad282cc96d35b6299aa559fc` |
| `swagbass--4b4db964413be99a--fe255a3db89808b7.v1.json` | 159,264 | `1ac258587cecfe6daef17a394c96abe645ab7ccc46971473815bec7b38474662` |
| `dsmolken-double-bass--380986bb52ee6b64--1890d322d89208f8.v1.json` | 167,396 | `08af018cb2bdb9a6f65e90de28819fdff9ff445ecbbe9e6025bca34e3a2b80e6` |
| `emilyguitar--ffef3b2897276382--87b3494df554ecf4.v1.json` | 153,361 | `02b28e71319c728453414f794c623e9e332c66fece776798ca088596e377cb02` |

全部一致后，只用 `apply_patch` 精确删除上述六个JSON；没有glob、递归删除或README删除。该工作区删除不可恢复，但可由frozen ZIP确定性重建。删除后确认旧六项absent且README仍为safe regular file，再升级identity并重建。一次 cancellation RED曾在系统temp留下打开的tiny stage；测试进程退出释放handle后，仅对精确验证过的 `C:\Users\admin\AppData\Local\Temp\tmpj1ak_cgm` 做了临时目录清理，正式output未受影响。

## 7. 真实六 ZIP 两轮结果

第一轮逐 source full-stream并记录 `tracemalloc` Python peak；第二轮再次全读archive并逐字节验证 current proposal为idempotent。六项两轮均 `partial_metadata_unchanged=true`、blocked且subset null。

| source | stream bytes | first / second seconds | Python peak bytes | current proposal | proposal bytes | proposal SHA-256 | status |
|---|---:|---:|---:|---|---:|---|---|
| Virtuosity | 1,227,151,376 | 25.069 / 6.865 | 53,963,818 | `virtuosity-drums--c6c5d0fe11a394e9--ea70c84774e54656.v1.json` | 6,109,994 | `072a73dff0c41c2c679adf6ae14ce23a0d8f91fd2a55f321fca1562e23fd5977` | `blocked_archive` |
| Swirly | 868,594,745 | 49.094 / 16.722 | 59,260,901 | `swirly-drums--dbeb1ad04052da1b--31224e55ea574824.v1.json` | 2,451,178 | `68922393215eabe60e934898ff04a5ee2feebb8b31581135e5ab139b34a93876` | `blocked_license` |
| Growlybass | 167,454,256 | 29.086 / 3.276 | 54,658,292 | `growlybass--b92dca75494fa39d--5702f19242888b0b.v1.json` | 180,269 | `40f9a55bcd60d3db3d76020b0e8063be99a80eb3dc41538d846b2a09e234c152` | `blocked_license` |
| Swagbass | 144,579,232 | 28.845 / 3.113 | 55,008,704 | `swagbass--4b4db964413be99a--9aa9630a24512ece.v1.json` | 159,174 | `324abac1cf94b50a93a39e180d361abdec1305bdcd07a84cb2eebbf955b779f2` | `blocked_license` |
| DS Molken | 265,232,156 | 28.943 / 2.908 | 55,601,891 | `dsmolken-double-bass--380986bb52ee6b64--31936d6b645ef1d5.v1.json` | 167,306 | `38ceefbf15cb94d57591b8327fe11ca0c469fd15d6a55ce18b25adfb5188f240` | `blocked_archive` |
| Emily | 103,484,350 | 32.738 / 2.682 | 56,438,131 | `emilyguitar--ffef3b2897276382--a9e9e0580959848b.v1.json` | 153,271 | `51db868789f193e2e73b0e9d0e8d5ee2a4bb7c9e8b42a687d0bb780373c6286f` | `blocked_license` |

真实 central/root/license/SFZ 事实：

- Virtuosity：5,357 regular entries，category为78 ancillary、540 forbidden、2 legal、1,347 runtime candidate、3,390 unsupported；multi-component root；license blocked、SFZ blocked；3,390 FLAC dependency / 3,462 lexical evidence / 0 parser evidence / 0 unsupported-dependency orphan / 8 static contexts；
- Swirly：5,102 regular entries，152 ancillary、2 legal、4,948 runtime；multi-component root；license/SFZ blocked；58个exact GUI txt sidecar，unpaired 0；
- Growlybass：393 raw entries（4 accepted directory、389 regular），single root；license/SFZ blocked；
- Swagbass：351 raw entries（3 accepted directory、348 regular），single root；license/SFZ blocked；
- DS Molken：411 raw entries（5 accepted directory、406 regular），401 forbidden、2 legal、3 runtime，single root；license/SFZ blocked；
- Emily：334 raw entries（3 accepted directory、331 regular），single root；license/SFZ blocked。

六个真实archive均无 rejected central entry；两轮每个archive都匹配 frozen bytes/SHA，proposal filename/bytes/SHA逐字节稳定，第二轮全部idempotent。Virtuosity另有928个显式 WAV orphan；它们不是任务要求的 FLAC dependency orphan，且不改变上述 0 unsupported-dependency orphan结论。

## 8. 测试与回归

最终执行结果：

- `python -m compileall tools/music/material_intake tests/python/test_material_acquisition_wave01b.py`：通过；
- `python tools/music/material_intake/run_batch4a_tests.py`：43 tests通过，3个Windows filesystem symlink privilege环境skip；ZIP metadata link覆盖未skip；
- Wave 01 Python：36/36通过；
- Wave 01B Python：58/58通过；包含50并发1首写/49 idempotent与完整fault matrix；
- Node Batch4A：5/5；Wave01：3/3；Wave01B：2/2；
- `npm.cmd run check:workspace`：PASS，2个JavaScript workspace manifests；
- scoped `git diff --check`：通过；
- 全仓 `npm.cmd test`：310 total，307 pass，2 fail，1个ModelPack symlink环境skip。

全仓两个failure均来自共享dirty tree中的其他任务中间态：

1. `desktop-model-runtime-status.test.mjs` 的 route-overview DTO；
2. `pop-arrangement-contracts-batch0.test.mjs` 的 Batch3 `execution_admission` schema closure。

主 Agent已确认两项属于共享 Batch3 Repair-01 中间态，并明确禁止本任务越界修复。本轮没有修改相关 desktop/Batch3 文件；同一 Wave reviewer将在共享任务稳定后独立重跑全量 npm。本报告不把该命令误记为通过。

## 9. 零准入、资源与安全审计

- Registry strict validation通过：18 sources，enabled 0、acquired 0、ready 0、pins 0；canonical SHA-256保持 `ba4f8cf6553d3594f6514b09adfb59fb2c38e3eaee7590e56c1c541ae908c0b9`；
- 六份proposal内registry snapshot均为 `not_acquired`、`inspection_only`、`pins_present=false`；全部blocked、subset null；
- 六个正式ZIP两轮全流读取均匹配frozen SHA/bytes，最终仍为regular/nonlink/nonreparse；未解压任何member；
- Retained partial始终只经 `lstat`/外部stat，未打开内容；最终仍为regular/nonlink/nonreparse、1,227,151,376 bytes，mtime UTC `2026-08-09T20:03:21.9355149Z`；
- 六份Wave01A proposal在每次正式检查前和最终审计中均匹配manifest SHA；
- proposal目录最终恰为六个current JSON加exact `README.md`，无owned stage、foreign或旧defect JSON；
- 网络请求0；未运行sfizz、worker、模型、GPU、FFmpeg或音频播放/试听；未写registry、vendor、ZIP、partial、Wave01A、outputs或evidence；
- 所有真实资源预算均未超限；first-pass Python peak见上表。没有隐藏Wave01B skip。

## 10. 交接

实现已停止写入。当前结果仅交同一独立 reviewer做第三次只读复验；本报告不自判PASS，不授权Wave01C、pin、promotion、安装、解压、试听或任何素材准入。Reviewer应重点复核 shared lexer crafted matrix、parser双向投影、raw root/status反向语义、全目录顺序、publication cancellation/fault行为、Virtuosity 3,390/3,462/0/8、六份proposal identity与两轮byte stability，并在共享Batch3稳定后重跑全量npm。
