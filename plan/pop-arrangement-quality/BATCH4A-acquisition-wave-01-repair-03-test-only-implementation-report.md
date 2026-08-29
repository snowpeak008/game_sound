# Batch 4A 获取 Wave 01A Repair-03 test-only 实现报告

> 日期：2026-08-10
>
> 性质：仅补永久回归测试；不是素材准入、许可证批准、运行兼容或质量 PASS 结论
>
> 权威依据：`BATCH4A-acquisition-wave-01-repair-02-amendment-01-delete-pending-and-prefixitems.md` 与协调者转交的第三审结论；第三审报告在本轮开始时尚未固化为文件
>
> 网络请求：0；未重新下载、未处理 retained partial

## 1. 写入范围

本轮只新增或修改以下测试资产：

- `tests/fixtures/contracts/material-prefix-items-matrix.v1.json`；
- `tests/python/test_material_intake_batch4a.py`；
- `tests/js/material-intake-batch4a.test.mjs`；
- `tests/python/test_material_acquisition_wave01.py`；
- `tests/js/material-acquisition-wave01.test.mjs`；
- 本报告。

生产代码、schema、六份 proposal、registry、`workers/instrument-render/vendor/**`、quarantine/partial、模型、音频、`outputs/**`、`evidence/**`、Rust 与 UI 均为零写入。本轮没有清理、覆盖或格式化共享脏树中的其他改动。

## 2. 新增测试与冻结矩阵

### 2.1 Python / Ajv 共用矩阵

共用 fixture `material-prefix-items-matrix.v1.json` 冻结一个合法的 Draft 2020-12 array schema：前两项分别为常量 `head` 和 integer，第二项以后才由 remainder `items={const: tail}` 约束，并以 `minItems=2` 拒绝不完整 prefix。

新增测试名：

- Python：`test_repair03_prefix_items_malformed_and_remainder_matrix_matches_frozen_expectations`；
- Node/Ajv：`Batch 4A prefixItems malformed and remainder matrix is identical in Python and Ajv`。

接受/拒绝对照如下：

| case | 值 | 期望 |
|---|---|---|
| empty prefix | `[]` | 拒绝 |
| only first prefix | `["head"]` | 拒绝 |
| complete prefix, no remainder | `["head", 7]` | 接受 |
| one valid remainder | `["head", 7, "tail"]` | 接受 |
| two valid remainders | `["head", 7, "tail", "tail"]` | 接受 |
| wrong first prefix | `["tail", 7]` | 拒绝 |
| wrong second prefix | `["head", "tail"]` | 拒绝 |
| wrong first remainder | `["head", 7, "wrong"]` | 拒绝 |
| wrong later remainder | `["head", 7, "tail", 9]` | 拒绝 |

`["head", 7]` 的接受结果明确证明 remainder `items` 没有错误作用于 prefix 范围；第三项及以后的一正两反用例证明它只约束 remainder。

malformed `prefixItems` 矩阵冻结三类 fail-closed：

- `prefixItems` 不是 array；
- prefix child 是数字而不是 schema object；
- prefix child 含当前受支持边界之外的 unknown keyword。

Node 测试把同一份 JSON fixture 原样交给 Python validator，并逐项比较 `instances` 和 `malformed_rejected` 两张结果表，避免两套手写期望静默分叉。Ajv 在该通用 remainder 语义测试中保持 `strict: true`，仅关闭 `strictTuples` lint；该 lint 会拒绝合法的开放 tuple + remainder `items` 写法，它不是实例验证规则。unknown keyword 等 strict schema 检查仍然开启。

### 2.2 真实 Wave proposal chain

新增测试名：

- Python：`test_repair03_real_wave_prefix_items_schema_freezes_order_and_exact_length`；
- Node/Ajv：`the real Wave proposal schema freezes prefixItems order and exact chain length`。

两端都从现有真实 blocked proposal 取得 redirect chain，并冻结同一矩阵：正确顺序的 2 项接受；0 项、1 项、3 项和 reversed chain 全部拒绝。这把 Amendment 要求的实际 Wave chain 顺序和精确长度作为永久回归测试，而非只依赖合成 schema。

## 3. 定向与全量验证

定向测试结果：

- Python Batch 4A `-k prefix_items`：1/1 通过；
- Python Wave `-k repair03_real_wave_prefix_items`：1/1 通过；
- Node Batch 4A `--test-name-pattern="prefixItems"`：1/1 通过；
- Node Wave `--test-name-pattern="prefixItems"`：1/1 通过。

首次执行共用 Ajv fixture 时，Ajv 的 `strictTuples` lint 在实例矩阵运行前拒绝了合法 remainder schema；测试 harness 随即按上述边界只关闭该 lint，未修改 production/schema，也未放宽 `strict` 或任何 archive 门禁。修正后四项定向测试全部转绿。

规定回归结果：

- `python -m compileall tests/python`：通过；
- `python tools/music/material_intake/run_batch4a_tests.py`：43 项，40 通过、3 跳过、0 失败；
- `python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"`：36/36 通过；20×50 压力回归全部完成，最长一轮 2.438 秒；
- `node --test tests/js/material-intake-batch4a.test.mjs`：5/5 通过；
- `node --test tests/js/material-acquisition-wave01.test.mjs`：3/3 通过；
- `npm.cmd run check:workspace`：PASS 2 JavaScript workspace manifests；
- `npm.cmd test`：303 项，302 通过、1 跳过、0 失败；
- scoped `git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality`：通过；
- 对本轮五份测试资产和本报告执行行尾空白扫描：通过。

Batch 4A 的 3 个 skip 均为当前环境缺少 symlink privilege：filesystem symlink、directory symlink、marker symlink。全量 npm 的唯一 skip 同样是既有 ModelPack symlink 用例因 Windows `EPERM` 无法创建 symlink。本轮开始前曾由共享中间态导致失败的 Batch 0/1 arrangement fixture 已由对应 lane 恢复；本次实际全量结果没有失败。

## 4. 零生产改动与准入不变量审计

以下生产/schema/registry 文件与 Repair-02 基线的 bytes 和 SHA-256 完全一致：

| 文件 | bytes | SHA-256 |
|---|---:|---|
| `tools/music/material_intake/acquisition_wave01.py` | 121,425 | `db6090e3745f85581f0e6f8fc8a253820a0d63c0d744fa9dcfadd95f36691057` |
| `tools/music/material_intake/schema_contract.py` | 15,308 | `ee98990b3d1d78d9b752072e493d679af19fbf33cfcefa9dbd51ffaabbd78d28` |
| `schemas/music/material-acquisition-pin-proposal.v1.schema.json` | 10,514 | `c5d5cee373b1741faefd942f5cc9902db1de5566ef30f8d5ce597fd294374f77` |
| `workers/instrument-render/intake/material-source-registry.v1.json` | 40,874 | `82af8c90e41b56fb16fc4ad4344133221ab0c95d041bbae52b08a65c83e8b977` |

Registry 仍为 18 sources，全部 `candidate_only / not_acquired / inspection_only`，`enabled/acquired/ready/pins` 均为 0。

六份 proposal 仍全部 `status=blocked`、redirect chain 长度恰好为 2，且文件 bytes/SHA-256 与 Repair-02 基线一致：

| source ID | bytes | SHA-256 |
|---|---:|---|
| `dsmolken-double-bass` | 2,940 | `1ef58c0bcde6c75baae9e99781bb1fac81092fb7b78fa5e8dfed54b2c2837ebf` |
| `emilyguitar` | 2,920 | `72882ca86669b110cf5b9170c2aa3cded01cf020b3548262c2e05123c6fb8862` |
| `growlybass` | 2,910 | `3a960a59d7f18426f5f9805eee1ad5e3339e448b828ef0bb644ca05a24538bf6` |
| `swagbass` | 2,890 | `a421a141aa2c5cff9cd732d613c7a01203841688dab15df63269eafc0ba5dfbc` |
| `swirly-drums` | 2,889 | `72f4daf8198c73d2806cc98fbbe882163e1b24b05d521884b0af8c7b21343a90` |
| `virtuosity-drums` | 2,909 | `decec26c70ce7765355d1f929706cfdd70f2eb72bcbd360a9391e13e017130f3` |

补充只读快照：

- `workers/instrument-render/vendor/**`：883 files / 100 directories（含 hidden 项），零写入；
- retained partial `offline-cache/material-intake/quarantine/virtuosity-drums/c93a12af866a9e8e84b14e1469f3c26d.partial`：1,227,151,376 bytes，未删除、未改写、未重命名、未复用、未提取；
- 六项仍 blocked；没有 registry/vendor promotion，没有模型或音频执行，没有许可证、ready、pin 或质量结论；
- 未改变 archive 目录项、XML、FLAC、扩展名或结构门禁；未新增 URL/path/token/proxy 能力。

## 5. 交接

本实现者不自判 PASS。请由执行前序复验的同一独立 reviewer 只读复验本报告、共用矩阵、Python/Ajv 一致性、真实 Wave 0/1/2/3/reversed chain，以及全量测试与零准入不变量。
