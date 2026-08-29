# Batch 4A Wave 01B Repair-03 任务书：logical preprocessor 与 README 闭包

> 日期：2026-08-10  
> 执行者：原 Wave 01B 实现 Agent（Codex 5.6 Terra，max）  
> 触发：第三次独立复验 `FAIL（P0=0，P1=1，P2=1）`  
> 本批只关闭报告 03 两项；继续零准入、零解压、零试听

## 1. 范围

完整重读 Wave01B 原合同、三个 amendment、Repair-01/02 全部 brief/amendment/实现/独立报告与本任务书。

允许修改：

- `tools/music/material_intake/archive_subset_wave01b.py`
- Wave01B manifest 的 inspector/limits identity
- Wave01B Python/JS tiny tests
- Wave01B proposal README 与受控替换后的六份 current proposal
- `BATCH4A-acquisition-wave-01b-repair-03-implementation-report.md`

只有 schema shape 确实需要新 blocker/state 时才可最小修改 `material-archive-subset-proposal.v1.schema.json`。禁止修改共享 `intake.py`/`schema_contract.py`、Wave01A、registry、vendor、正式 ZIP、retained partial、worker/model/audio、Rust/Desktop/IPC/MCP、`outputs/**`、`evidence/**`；禁止联网、解压、模型/GPU/音频运行。

先固化 P1/P2 独立最短复现为 RED，再改 production。

## 2. P1：统一 physical/logical line 与 preprocessor 状态

shared lexer 必须让 include 与 sample 继续消费同一 token/state stream；不得为修复而恢复第二套 regex scanner。

冻结要求：

- 明确区分 physical line 与 logical preprocessor directive；普通 `#define` 内容不产生 runtime opcode/include evidence。
- directive 内开启的 `/* ... */` 跨 physical line 保持 block-comment state；注释内伪 sample/include 一律忽略。
- 反斜杠紧邻行结束时延续 logical directive；后续 continuation body 的 sample/include 不成为 runtime evidence。非法、含尾随空白或不确定 continuation 稳定 blocker，不猜测。
- directive quoted value、`\"`/`\\` 合法 escape、非法 escape 与 unterminated quote 使用和 normal lexer一致的有界状态；边界不明则 stable blocker 并停止该 source raw 推断。
- CRLF 作为一个换行；bare CR 必须与 LF 等价支持，或在首个 bare CR 处稳定 fail-closed。不能静默吞掉真实 token；line number、line/char/token/state budgets 与实际换行策略完全一致。
- `#include` 仍只接受冻结的 exact static quoted 形式；comment/macro/continuation 不能伪造 context edge。
- 所有 comment/quote/directive continuation/state transition/physical+logical line bytes 与数量都有 exact/max+1 预算；runtime restricted parser/readiness 不放宽。

必须覆盖：报告 03 两个最短复现、macro-started same/cross-line block comment、comment close 后 directive/normal token、single/multiple continuation、continuation 中伪 include、macro quote/escape、unterminated/illegal escape、LF/CRLF/bare-CR、`//` 后真实下一行 sample、line number、budget exact/max+1，以及真实 token/include 对照。真实 Virtuosity 重算必须仍为 3,390/3,462/0/8。

## 3. P2：exact README 是 publication/idempotence 前置条件

每一次 managed-directory scan 都必须证明：

- 恰好一个 exact-case `README.md`；
- regular、nonlink、nonreparse；
- 属于冻结的受控 README identity/content（若合同已有 hash/bytes 则继续闭合）；
- `readme.md`/case variant、缺失、重复、symlink/reparse/special/目录均 typed conflict。

README 条件必须在已有-file idempotence、owned-stage 创建、precommit 与最终 closed-dir rescan 中一致执行。fresh directory 缺 README 时必须在任何 stage/final 写入前拒绝；README 在 precommit 前被删除/替换也必须 0 final/0 stage。commit 后竞态若无法安全回滚，不得伪成功，必须保留完整 canonical final并返回稳定 typed closed-dir/durability error，不能 path-blind 删除 foreign object。

现有 tiny fixture 必须显式创建合法 README，不得由 production writer自动补写或覆盖 README。

## 4. Inspector identity 与六份 current proposal 受控替换

lexer 语义变化必须升级 inspector/limits identity 至新的 Repair-03/v4；不能在旧 identity 下悄悄改变证据算法。只有两项 production/tiny/Ajv/fault/50并发全部 GREEN 后，才允许在同一安全节点核验并精确替换以下六份 Repair-02 proposal：

| 文件 | bytes | SHA-256 |
|---|---:|---|
| `virtuosity-drums--c6c5d0fe11a394e9--ea70c84774e54656.v1.json` | 6,109,994 | `072a73dff0c41c2c679adf6ae14ce23a0d8f91fd2a55f321fca1562e23fd5977` |
| `swirly-drums--dbeb1ad04052da1b--31224e55ea574824.v1.json` | 2,451,178 | `68922393215eabe60e934898ff04a5ee2feebb8b31581135e5ab139b34a93876` |
| `growlybass--b92dca75494fa39d--5702f19242888b0b.v1.json` | 180,269 | `40f9a55bcd60d3db3d76020b0e8063be99a80eb3dc41538d846b2a09e234c152` |
| `swagbass--4b4db964413be99a--9aa9630a24512ece.v1.json` | 159,174 | `324abac1cf94b50a93a39e180d361abdec1305bdcd07a84cb2eebbf955b779f2` |
| `dsmolken-double-bass--380986bb52ee6b64--31936d6b645ef1d5.v1.json` | 167,306 | `38ceefbf15cb94d57591b8327fe11ca0c469fd15d6a55ce18b25adfb5188f240` |
| `emilyguitar--ffef3b2897276382--a9e9e0580959848b.v1.json` | 153,271 | `51db868789f193e2e73b0e9d0e8d5ee2a4bb7c9e8b42a687d0bb780373c6286f` |

同一批全部验证 resolved containment、exact filename、regular/nonlink/nonreparse、bytes/SHA；任一不符立即停报。只可用 `apply_patch` 精确删除这六项，不得 glob/递归/删除 README。删除不可直接恢复但可由 frozen ZIP 确定性重建；执行后立即向主 Agent报告。

随后只读 full-stream 六 ZIP 两轮，恢复恰六新 JSON+README，逐字节幂等；正式 ZIP、partial、Wave01A、registry、vendor 均零写入。

## 5. 回归与退出

重复 Repair-02 全部 Python/Node/workspace/npm/diff、fault/cancellation、50并发、两轮真实 ZIP、零准入/范围审计。最终必须：

- Virtuosity 3,390/3,462/0/8 不变；
- 六项 blocked、subset null；registry 18/0/0/0/pins0；
- managed 目录恰六 current JSON + exact README、0 stage；
- retained partial 只做 `lstat`，内容不打开；
- npm 全量 0 fail，只允许如实记录环境性 symlink skip；
- network/model/GPU/audio/worker/extract 0。

写 `BATCH4A-acquisition-wave-01b-repair-03-implementation-report.md` 后停止写入，不自判 PASS；交同一 Reviewer 第四次只读复验。任一 P0/P1/P2 仍存在则继续返修，不进入 Wave01C/pin/promotion。

