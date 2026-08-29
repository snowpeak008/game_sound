# Batch 4A Wave 01B 实现报告：固定 quarantine ZIP 的安全分层检查

> 实现状态：已完成实现、真实 ZIP 检查和范围内回归；**未自判 PASS**。后续必须由独立 reviewer 按 `BATCH4A-acquisition-wave-01b-independent-review-brief.md` 复核。
>
> 本报告只描述 Wave 01B 的只读 inspection/subset proposal 工作；不构成准入、法律批准、格式兼容、试听质量或产品 ready 结论。

## 1. 范围和产物

新增的受限实现面为：

- `tools/music/material_intake/archive_subset_wave01b.py`：仅对内置六个 source ID 工作的只读检查器；公开入口为 `inspect_wave01b_source(source_id)`、`inspect_wave01b_all()` 和无参 `load_wave01b_manifest()`。
- `workers/instrument-render/intake/material-archive-subset-wave-01b.v1.json`：六个 frozen source 的唯一 manifest。
- `schemas/music/material-archive-subset-wave-manifest.v1.schema.json` 与 `schemas/music/material-archive-subset-proposal.v1.schema.json`：严格、闭合 schema。
- `tests/python/test_material_acquisition_wave01b.py` 和 `tests/js/material-acquisition-wave01b.test.mjs`：tiny ZIP/SFZ/WAV 与 Python/Ajv 边界矩阵。
- `workers/instrument-render/intake/wave-01b-subset-proposals/`：六份 deterministic proposal 和本目录 README。

实现没有修改共享 `intake.py` 或 `schema_contract.py`，没有修改 registry、Wave 01A proposal、vendor、quarantine ZIP、retained partial、`outputs/**` 或 `evidence/**`。

## 2. 安全合同落实

- 调用方不能传 archive path、URL、root、SHA、header、proxy、token 或 cookie；source ID 必须精确属于六项 frozen 映射。未知、大小写变体和路径式输入拒绝。
- 每个 ZIP 在打开前逐级 `lstat`，拒绝 link/reparse/special file；固定为 SHA 命名 ZIP，完整 streaming bytes/SHA-256 必须与 manifest 匹配。ZIP member 均以固定 chunk 读取、哈希和计数，未解压至磁盘。
- retained partial `offline-cache/material-intake/quarantine/virtuosity-drums/c93a12af866a9e8e84b14e1469f3c26d.partial` 只比较外部 `lstat` identity/mtime/bytes，未打开或读取内容。
- 目录项只在路径、零 body/CRC、属性、parent/collision 等完整 metadata 合同时记录为 `validated_directory_metadata`；不写目录，不进入 runtime subset。
- 每个非目录 entry 恰属于一类；XML/PNG/PDF/Kontakt 只记录 raw bytes/hash 的 ancillary，FLAC/非 WAV runtime 依赖保持 `unsupported_runtime_dependency`，SFZ/WAV 复用既有受限 parser 和 bounded closure。
- root layout 明确记录 `single_directory_root`、`flat_root` 或 `multi_component_root`、全部 top-level component 类型和 canonical hash；没有 strip、rename 或 flatten archive-relative 路径。
- Swirly 的闭合额外规则仅允许 `GUI/**/*.png`、`Resources/pictures/*.png` 和通过受限内容检查的直接 `.txt` GUI sidecar。非空 sidecar 必须同时有 non-empty `gui_sidecar_txt` 与 `unpaired_gui_sidecar_count`；无 sidecar 的 proposal 必须同时省略二者，空数组被 schema 和语义检查拒绝。

检查器没有网络、shell、解压、sfizz、worker、FFmpeg、模型或音频执行表面；本轮也未调用这些程序。

## 3. Amendment 处置记录

所有删除均在删除前对 resolved path、proposal-root containment、regular/nonlink/nonreparse、bytes 和 SHA-256 做精确核验；均为本任务新产生、尚未独立审查的开发 proposal。使用 `apply_patch` 对精确文件删除，未使用 glob 或递归删除。删除后不在本轮创建恢复副本，故就本轮工作区而言不可恢复；旧 Wave 01A proposal、registry、vendor、ZIP 和 partial 均不在删除目标中。

| Amendment | 已删除的精确开发文件 | 删除前 bytes | 删除前 SHA-256 | 原因 |
|---|---|---:|---|---|
| 01 | `virtuosity-drums--c6c5d0fe11a394e9--ce16200ecc135cd5.v1.json` | 2,353,288 | `9f9cf9292712acd60c6e93f219fdfaa92375cca3f439c253b6527d9d421cf917` | 错误附加 `single_root` 阻断规则 |
| 02 | `swirly-drums--dbeb1ad04052da1b--19dc0a0b75a0f5e2.v1.json` | 2,170,758 | `0b1f4ef0118b2398de7ab0e1cbab6cb7940fe23f0eead97d10c34f7d41dfad8b` | GUI Resource sidecar 路径规则过窄 |
| 03 | `dsmolken-double-bass--380986bb52ee6b64--43fc5a733d41d92b.v1.json` | 147,877 | `b6b6d6c122b9c29a26bd4240a75a42160c5a649acb0c4dc1e2375979c3ff3cc3` | 无 sidecar 时非 canonical 空字段 |
| 03 | `emilyguitar--ffef3b2897276382--f45fa63e632bcb9e.v1.json` | 137,206 | `9963389db92202f07f11afd6b00f44294a95843f459514431121ac779dd47458` | 同上 |
| 03 | `growlybass--b92dca75494fa39d--da4c48b7e35d9fe2.v1.json` | 161,402 | `c01d7f0c4228326311bcaf06a644f6691d81ed12b64c9ba5913228e030b76166` | 同上 |
| 03 | `swagbass--4b4db964413be99a--12d47164d8436ad7.v1.json` | 142,451 | `f2d9f29f33436093e9c2f06f75325ac7ee8c8154a0e2da14a8fce392af5e71fc` | 同上 |

## 4. 真实六 ZIP 检查结果

每项 ZIP 都以 frozen bytes/SHA 匹配后才检查。下表中的时间和 peak 是单 source 最终检查的 wall time 与 Python `tracemalloc` peak；`read bytes` 是完整 archive streaming 读取量。每一项 retained partial metadata 都保持不变。

| source | read bytes | time / peak bytes | layout | non-dir 分类 | status / 主要 blocker |
|---|---:|---:|---|---|---|
| Virtuosity | 1,227,151,376 | 9.241s / 17,601,729 | `multi_component_root`，hash `00ec41ef…b77a79b5` | runtime 1,347；ancillary 78（XML 31/PNG 45/PDF 2）；unsupported FLAC 3,390；forbidden 540；legal 2 | `blocked_archive`：`sample.header` 540；license `license_cc0_text`、`unreviewed_legal_metadata`。SFZ roots 419 / patches 10 / refs 8，sample 366、section 35、opcode 8、syntax 1 blocker。|
| Swirly | 868,594,745 | 18.982s / 15,316,680 | `multi_component_root`，hash `34865921…70b5947` | runtime 4,948；ancillary 152（XML 18/PNG 72/PDF 1/Kontakt 3/GUI txt 58）；legal 2 | `blocked_license`：`license_cc0_text`、`unreviewed_legal_metadata`（root changelog）。SFZ roots 152 / patches 21 / refs 13，sample 1、section 122、opcode 8、syntax 1 blocker；GUI sidecar unpaired count 0。|
| Growlybass | 167,454,256 | 2.515s / 3,335,684 | `single_directory_root`，hash `b4c80f22…afd1c4e5` | runtime 387；legal 2 | `blocked_license`：`license_cc0_text`、`readme_additional_restriction`。SFZ roots 7，sample 1、section 7 blocker。|
| Swagbass | 144,579,232 | 2.390s / 3,031,846 | `single_directory_root`，hash `1016865f…171db79` | runtime 346；legal 2 | `blocked_license`：`license_cc0_text`、`readme_additional_restriction`。SFZ roots 5，sample 1、section 5 blocker。|
| DSmolken Double Bass | 265,232,156 | 2.084s / 1,576,626 | `single_directory_root`，hash `8b762fca…6f5be` | runtime 3；legal 2；forbidden 401 | `blocked_archive`：`sample.header` 401；另有 `license_cc0_text`、`readme_additional_restriction`。SFZ roots 3，sample 1、section 3 blocker。|
| Emily Guitar | 103,484,350 | 1.799s / 2,928,182 | `single_directory_root`，hash `2312fafc…2316b4` | runtime 329；legal 2 | `blocked_license`：`license_cc0_text`、`readme_additional_restriction`。SFZ roots 6，sample 3、section 4 blocker。|

最终对固定顺序的全部六项再运行一次：35.400s、总 streaming 2,776,496,115 bytes、peak 22,712,409 bytes。六项 SHA/bytes、partial metadata、strict-production gate 和 proposal idempotence 均为 true。

所有六份 proposal 的 `canonical_runtime_subset` 均为 `null`；没有任何 source 被标为 acquired、compatible、role-ready、product-ready 或 ready。

## 5. 最终 canonical proposal 集合

这些是当前目录中唯一六份 JSON proposal；已经用 Python schema/semantic validator 逐份复验。

| source | proposal | bytes | SHA-256 |
|---|---|---:|---|
| Virtuosity | `virtuosity-drums--c6c5d0fe11a394e9--25fc634aa58bdc4b.v1.json` | 2,353,716 | `b6fe7d90ece09ae4fc60555cd5b04d72643a543bdb6fe053f293aca0fbabd36a` |
| Swirly | `swirly-drums--dbeb1ad04052da1b--30144d42d944d4c9.v1.json` | 2,181,476 | `8310da1acf480ccfbe8386ca92a391e48c1a43e3755e492a71245948be1d810b` |
| Growlybass | `growlybass--b92dca75494fa39d--21fbce1aeb3e3a0a.v1.json` | 161,350 | `c0707a3fd62696500f9ebc67a38f5da3929a545b5957de61c6762d2ac2315d9d` |
| Swagbass | `swagbass--4b4db964413be99a--e68c5b06067664f3.v1.json` | 142,399 | `01d019f634ee7b0e09aa8e5173647dd711ee701fc17ed31d341bc1b86660d7b5` |
| DSmolken | `dsmolken-double-bass--380986bb52ee6b64--ba8dd4f89b4daca5.v1.json` | 147,825 | `4e18648be457d640e558ca3633bc9fe9642e159fcfab4f84bfe0c5d44c34d2d2` |
| Emily | `emilyguitar--ffef3b2897276382--bdaf214356dfc3cf.v1.json` | 137,154 | `220f143cdf2a3adbc963c3ddf2dda2f08f10cfa275c0d15f9becab99ff9c7d94` |

Only Swirly contains `excluded_ancillary.gui_sidecar_txt` (58 items) and paired `unpaired_gui_sidecar_count` (0). The remaining five proposal files omit both fields, rather than representing absence as an empty array.

## 6. 测试、审计与已知外部失败

已执行：

- `python -m compileall tools/music/material_intake`：通过。
- `python tools/music/material_intake/run_batch4a_tests.py`：43 通过，3 项 Windows filesystem symlink privilege 不可用而明确 skip；ZIP metadata link coverage 未 skip。
- `python -m unittest discover -s tests/python -p "test_material_acquisition_wave01*.py"`：50 通过。
- `node --test tests/js/material-intake-batch4a.test.mjs`：5 通过。
- `node --test tests/js/material-acquisition-wave01.test.mjs`：3 通过。
- `node --test tests/js/material-acquisition-wave01b.test.mjs`：2 通过。
- `npm.cmd run check:workspace`：通过。
- `git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality`：通过。

`npm.cmd test` 完整 suite 为 305 通过、1 skip、1 失败。失败不在 Wave 01B 文件或执行面：`tests/js/desktop-model-runtime-status.test.mjs` 的 `string and Error JSON cannot spoof typed CommandError context` 期望 `IPC_ERROR`，实际为 `ARRANGEMENT_ROUTE_UNAVAILABLE`。该共享 desktop/runtime 行为未在本批次修改，未尝试修复；独立 reviewer 或相应所有者需另行裁定。

范围/零准入审计结果：六份 proposal 全部 `blocked_*`；全部 `canonical_runtime_subset=null`；全部 registry snapshot 仍为 `acquisition_state=not_acquired`、`readiness=inspection_only`、`pins_present=false`。受限路径的 tracked `git diff --name-only` 对 registry/vendor/outputs/evidence 无输出。工作树在任务开始时已广泛 dirty/untracked，因此本报告不把它表述为全仓 clean；本实现没有清理、重置或触碰无关改动。

## 7. 交接

请独立 reviewer 复验六份 final JSON、六个 exact ZIP identity、partial 未打开约束、root/sidecar amendments、状态优先级、schema/Ajv 一致性和 scope audit。Wave 01B 在此停止写入；它不授予任何 material admission，也不应据此启动 Wave 01C pin/promotion。
