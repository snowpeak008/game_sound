# Batch 4A Wave 01B Repair-02任务书：context lexer、parser矩阵与安全publication

> 日期：2026-08-10  
> 执行者：原Wave 01B实现子Agent（Codex 5.6 Terra，max）  
> 触发：第二次独立复验`FAIL（P0=0，P1=2，P2=4）`  
> 本批只关闭报告02六项，不准入、不解压、不试听素材

## 1. 必读与范围

完整重读根规则、Wave01B原brief/三amendment、Repair-01 brief/两amendment/实现报告、独立报告01/02和当前源码/schema/tests。

允许修改：

- `tools/music/material_intake/archive_subset_wave01b.py`；
- `schemas/music/material-archive-subset-proposal.v1.schema.json`；
- Wave01B manifest只允许升级inspector/limits identity，不改六archive pin；
- Wave01B Python/JS tests及tiny自制fixture；
- Wave01B proposal README与恰好六份current proposal的受控替换；
- `BATCH4A-acquisition-wave-01b-repair-02-implementation-report.md`。

禁止修改共享`intake.py`/`schema_contract.py`、Wave01A、registry、vendor、正式ZIP、retained partial、worker/model/audio、Rust、desktop、IPC/MCP、`outputs/**`、`evidence/**`。0网络、0解压、0模型/GPU/音频。先固化全部六finding RED，再改production。

## 2. P1.1：include与sample共享bounded单遍lexer

实现一个私有、确定性、bounded lexer/state machine，include graph与raw sample evidence必须消费同一token流，不能各自用regex重新解释原文。

至少维护：

- normal；
- quoted value与明确的escape规则；
- `//` line comment；
- `/* ... */` block comment，可跨行；
- script body（从合法`<script>`进入，到精确closing结束）；
- preprocessor directive/macro declaration。

Lexer只在normal runtime statement中输出完整opcode token，只在normal directive位置输出exact static quoted `#include`。要求：

- comment/script/macro declaration内伪token只skip，不生成evidence或edge；
- `$sample`、identifier前后缀不能成为`sample` opcode；
- quoted普通字符串内的`sample=`不能二次tokenize；
- unterminated block comment/script/quote、非法escape或无法确定剩余边界时生成stable raw lexical blocker，不继续猜测；
- line/char/token/state-transition/script/comment/depth等全部有exact/max+1预算；
- runtime restricted parser保持原样fail-closed，raw lexer不声明compatibility/readiness。

必测覆盖报告02全部crafted形态、伪include制造context、真实sample/include对照、块注释前后同一行真实token、跨行状态、empty/unterminated/nested comment、script closing后真实token、escaped quote、`#define`/`$sample`、token boundary和所有max+1。真实Virtuosity计数必须仍为3,390/3,462/0/8。

## 3. P1.2：parser sample relation完整状态矩阵

从target classification和reference kind派生唯一合法矩阵，不得从proposal自报state反推expected evidence。至少强制：

- runtime candidate WAV → `resolved + validated_wav`；
- unsupported non-WAV → `unsupported_runtime_dependency + unsupported_runtime_dependency`；
- missing target → missing状态且target metadata为空；
- excluded ancillary/invalid extension/case/NFC等保持各自唯一state/verifier/blocker组合；
- include reference也按target分类/versioned规则闭合。

新增一个共享纯projection/validation helper，闭合：

- `sfz_closure.references`；
- parser-verified dependency evidence与referenced_by；
- patch `sample_reference_count`、`sample_paths`、`include_targets`；
- root patch count、unique patch paths与include graph；
- evidence summary与dependency/classification path/hash/bytes。

必测必须协调修改所有镜像字段，而非只改一个字段：state/verifier降级+删evidence/referenced_by/summary；删reference/evidence但保留patch count/path；伪patch/ref/evidence三者一致但与target classification不符；include/sample交叉伪造。全部fail-closed。

## 4. P2.1：raw root layout包含safe rejected path

完整archive root layout从以下safe canonical path并集派生：

- accepted classifications；
- validated directories；
- rejected entries中已经通过safe canonicalization的relative path。

Unsafe raw name仍不得持久化。若同一top component同时表现为file/directory，schema需显式`mixed`（或等价closed状态）；`single_directory_root`只有唯一且纯directory component时成立，其他按事实为flat/multi。可另存accepted-only layout，但字段名必须明确，不能替代raw layout。

Builder/validator共享纯派生函数并覆盖invalid dir、file-dir collision、case/NFC collision、accepted+rejected不同top、mixed component、safe rejected bytes/depth。协调篡改root kind/components/hash必须拒绝。

## 5. P2.2：canonical status与next-step单一纯函数

Builder和semantic validator必须共同调用一个无I/O纯函数，按冻结优先级精确派生：

```text
forbidden/archive blocker
  -> blocked_archive / remain_blocked
license blocked
  -> blocked_license / license_review_required
SFZ closure blocked
  -> blocked_sfz_closure / sfz_contract_required
unsupported dependency
  -> blocked_runtime_dependency / flac_parser_required或对应runtime建议
otherwise
  -> requires_independent_review / independent_review
```

不得只验证“所选status有某blocker”。覆盖所有单项、组合、优先级置换、status/next-step分别篡改和真实六proposal。

## 6. P2.3：managed output目录先完整扫描再判idempotent

每次publication前完整枚举并验证目录；遇到expected canonical文件也不能提前return。必须证明：

- exact `README.md`为regular/nonlink/nonreparse；
- 其余每项是regular/nonlink/nonreparse且文件名严格符合closed proposal格式；
- source ID属于固定六项allowlist；
- 每source最多一份current proposal；
- 当前source若有文件，必须恰为expected filename+bytes+hash；
- 同source不同identity、unknown allowlist source、额外合法排序在expected前/后、case variant、stage/foreign/special均typed conflict。

只有完成全目录验证后才能返回idempotent。50并发仍必须1首写/49 idempotent，0hang/额外文件。

## 7. P2.4：短写/异常安全publication

Publication必须保证“未完整验证的字节不会成为稳定final文件”。可选同目录owned staging+atomic no-replace，或O_EXCL final+同handle/identity-bound cleanup，但必须实际证明：

- write loop覆盖short write、0-byte write、mid-write exception、fsync/close/verify异常；
- cleanup只处理本次创建且dev/ino（Windows volume/file index）仍匹配的regular nonreparse对象；
- 不覆盖、不删除并发winner/foreign replacement；identity不明时fail-closed并明确cleanup error，不能path-blind unlink；
- publication前最后一次复验archive identity、Wave01A pin、registry canonical hash和retained partial `lstat`，变化则不发布；
- 完成后read-back bytes/hash、directory fsync/等价durability与closed-dir重扫；
- failure/cancel/timeout后0 final damage、0 owned staging；无法安全清理必须typed报告并保留可识别owned staging，绝不能伪成功。

禁止为了简单而覆盖existing final、使用shell解压/移动或放宽closed output目录。测试要有short-write 17-byte复现、write/fsync/close/readback/rename/link异常、foreign replacement、concurrent winner和partial metadata临门变化。

## 8. 六份current defect proposal受控替换

以下六份尚未通过第二审。只有六finding production+tiny/Ajv全部GREEN后，才允许在同一安全节点核验exact containment/regular/nonlink/nonreparse/bytes/SHA全部一致，并用`apply_patch`精确删除：

| 文件 | bytes | SHA-256 |
|---|---:|---|
| `virtuosity-drums--c6c5d0fe11a394e9--f460be90c91cc38f.v1.json` | 6,109,995 | `8099d77fba0df9a550d4d4cc306c8655f80b476251dbb0215660e6f33aede490` |
| `swirly-drums--dbeb1ad04052da1b--a9748f251243ec5d.v1.json` | 2,451,179 | `f40d58f92e762dd0cfeecd9bea3df36eeb5455e6f86c80d5f353b1dece5afc01` |
| `growlybass--b92dca75494fa39d--e12b0d309cab7297.v1.json` | 180,359 | `a92d8374df27f8355d4606256cd6e5e2ae11772aad282cc96d35b6299aa559fc` |
| `swagbass--4b4db964413be99a--fe255a3db89808b7.v1.json` | 159,264 | `1ac258587cecfe6daef17a394c96abe645ab7ccc46971473815bec7b38474662` |
| `dsmolken-double-bass--380986bb52ee6b64--1890d322d89208f8.v1.json` | 167,396 | `08af018cb2bdb9a6f65e90de28819fdff9ff445ecbbe9e6025bca34e3a2b80e6` |
| `emilyguitar--ffef3b2897276382--87b3494df554ecf4.v1.json` | 153,361 | `02b28e71319c728453414f794c623e9e332c66fece776798ca088596e377cb02` |

任一identity不符立即停止。禁止glob/递归/README删除。删除不可恢复但可由frozen ZIP重建；升级inspector/limits至Repair-02/v3并生成恰好六份新proposal。删除完成后立即报告旧/新identity与不可恢复事实。

## 9. 回归与退出

重复Repair-01全部Python/Node/workspace/npm/diff命令，另执行：

- 报告02全部crafted RED→GREEN；
- 真实六ZIP两轮full stream、byte/hash/idempotence；
- Virtuosity 3,390/3,462/0/8不变；
- 50并发1/49、writer fault matrix、closed-dir前后排序；
- registry18/0/0/0/pins0、vendor/ZIP/partial/Wave01A/outputs/evidence零改、network0；
- peak memory与所有skip精确列出。

实现者写`BATCH4A-acquisition-wave-01b-repair-02-implementation-report.md`后停止，不自判PASS；交同一Reviewer第三次只读复验。任一P0/P1/P2仍存在则继续返修，不进入Wave01C/pin/promotion。

