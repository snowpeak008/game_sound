# Batch 4A：素材 intake 框架、权利闭包与安全 staging 任务书

> 阶段：可与 Batch 1 并行；本批只实现框架和无网络夹具，不实际下载大型素材。  
> 执行者：子 Agent（Codex 5.6 Terra，max）。  
> 后续真实获取必须再按 allowlist 批次单独派发并独立审查。

## 1. 目标

建立一个 fail-closed、可离线复验、只能处理固定 allowlist source 的音乐素材 intake 框架，为后续 CC0/CC-BY SFZ/sample 包生成：

- 固定 source/release/commit 与 acquisition receipt；
- archive/source 与逐文件 SHA-256、bytes；
- 本地 license snapshot/hash、rights record、attribution/NOTICE metadata；
- SFZ/include/default_path/sample 引用闭合报告；
- 安全路径、link/reparse、entry/depth/bytes 预算；
- catalog、SBOM/lock 与角色候选状态；
- staging→验证→原子 promote 的恢复/清理合同。

本批不声称候选听感、角色、sfizz runtime 或七风格 ready；不下载任何外部 archive，也不运行音频/模型。

## 2. 必读

- `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
- `00-development-plan.md`、`BATCH4A-material-inventory-report.md`、`BATCH4A-external-source-research-report.md`；
- `workers/instrument-render/{instrument-map.csv,license-inventory.csv,source-revisions.json,README.md,sfizz_render.py}`；
- 现有 ModelPack schema/inspection、安全路径和 archive/fuzz 历史合同；
- ProjectDocument rights ID 与现有 blob/rights tests；
- `.gitignore` 中 `/workers/instrument-render/vendor/` 边界。

共享工作树很脏；只修改任务授权范围，不清理或归因无关改动。

## 3. 允许范围

- `schemas/music/**`：新增 material source/receipt/catalog/rights/SBOM/inspection schema；
- `tools/music/material_intake/**` 或现有最合适的纯工具目录；
- `workers/instrument-render/intake/**`：只放小型 registry/README/config，不放真实外部 samples；
- `workers/instrument-render/tests/fixtures/**`：仅自制、极小、无版权依赖的伪 SFZ/WAV header/archive fixtures；
- `tests/js/**` 或 Python/Rust 对应定向 tests；
- 必要的 package script，但不得新增联网依赖。

禁止：

- 不下载/clone/安装候选，不写 ignored `vendor/**` 大素材；
- 不改现有 16 mapping、5 preset、worker runtime、engine、UI/MCP；
- 不改模型、offline-cache、outputs/double-channel、历史 evidence/license snapshot；
- 不调用 shell 拼接用户路径，不执行 archive 内容，不运行 install/build scripts；
- 不把研究报告的候选改成 `ready`；
- 不添加 NPM/Python/Cargo 依赖，除非先报告主 Agent；优先标准库与现有依赖。

## 4. Source registry

registry 是代码内/版本化的封闭 allowlist，不是任意 URL 下载器。每项至少：

- `source_id`、`display_name`、`status=candidate_only`；
- `official_project_url`、固定 `license_url`；
- `acquisition_urls` 的固定 HTTPS host/path pattern；
- `version`、release tag、commit SHA（能固定则必填）；
- expected archive SHA 可在实际获取后由人工/可信 receipt 首次锁定；锁定前状态不可 promote；
- declared sample license 与 code/mapping license 分开；
- allowed redistribution profile：CC0/CC-BY/blocked/unknown；
- attribution、license link、modification notice、no-additional-restrictions 等义务；
- 预期 format、候选 roles/style、明确不可声称的身份；
- `requires_login/payment/clickthrough/manual_terms`；任一 true 必须 blocked；
- maximum compressed bytes/unpacked bytes/entries/depth/path length/file bytes；
- allowed file extensions/MIME/header families；
- known SFZ dialect/compatibility 仍为 unverified。

首版 registry 只能录入研究报告中的候选 metadata；本批所有项保持 `not_acquired`/`candidate_only`。NC/GPL/SA/custom/unknown 作为 blocked negative records 可以存在，但 acquisition URL 不可启用。

## 5. 安全 intake 流程

```text
source_id
  -> resolve fixed registry entry
  -> verify acquisition authority/status
  -> fetch adapter（本批 tests 只用 local fake adapter）
  -> stream to newly-created staging file with byte/time budget
  -> verify pinned archive SHA（未锁定则 blocked，不能 self-approve）
  -> inspect archive entries before extraction
  -> extract only allowed regular files into new staging dir
  -> inspect license/source/SFZ/sample closure/media headers
  -> generate receipt/rights/catalog/SBOM/lock in staging
  -> canonical hash + schema validation
  -> atomic promote to source-specific ignored vendor target
```

### 5.1 路径与 archive

必须拒绝：

- absolute/UNC/device/drive-relative 路径、`..`、空组件、尾点/尾空格、ADS/colon、reserved device name、NUL/control；
- duplicate/case-fold collision、Unicode normalisation collision；
- symlink/hardlink/junction/reparse point、special device/FIFO/socket；
- archive 内 nested archive、executable/script/installer/DLL/EXE，除非 registry 明确且本计划另行批准（首版一律拒绝）；
- entry/depth/path/file/total uncompressed/compression-ratio budget 超限；
- extraction target 逃逸、pre-existing target、staging root 复用；
- Git LFS pointer 伪装为 sample/binary；
- partial/duplicate license 或 unknown root layout。

Windows 上无法创建 symlink 的测试要如实 skip，但必须有纯元数据 archive link entry 测试，不能完全失去覆盖。

### 5.2 网络 adapter 边界

本批不真实联网，但接口必须冻结：

- 只允许 registry 内固定 HTTPS URL；不接收调用方 URL、headers、credentials、proxy、output path；
- redirect 次数有限，重定向目标仍须 allowlist，禁止 scheme/host downgrade；
- no auth/cookie/API key；
- connect/read/overall timeout、streaming bytes limit、cancel；
- 响应状态/content-length/content-type 只是辅助，最终以 hash/header/inspection为准；
- 不在日志输出 query/token；首版 URL 不应含 secret。

### 5.3 SFZ/sample inspection

实现安全、无执行的受限 parser/inspection：

- 解析 include/default_path/sample relative reference；include 深度/数量与循环预算；
- 宏只支持 inspection 所需的受限静态替换，无法确定则 blocked；
- 每个 sample reference 必须落在 pack root、指向存在 regular file；case 敏感/Windows 实际语义都要测试；
- 报告 unique SFZ/sample 数、缺失/孤儿、每 patch 键位/velocity/RR 的静态事实；这些不等于听感/角色 ready；
- WAV/FLAC/OGG 等只接受 registry 允许格式并做 header/bytes 基础检查；输入可 44.1 kHz，实际 worker 输出仍须 48 kHz，不能重写 source 掩盖 hash；
- 不解释/执行任意 opcode、script 或外部 include。

## 6. 权利、receipt、catalog 与 SBOM

每个 promoted source 必须生成且 schema-valid：

- source acquisition receipt：source ID/version/commit/URL/obtained_at/operator kind/archive hash/bytes；
- license receipt：license ID/text hash/path/source URL、是否 CC0/CC-BY、attribution/notice/modification/no-additional-restriction obligations；
- rights record：稳定 ID、覆盖的 file/SFZ/sample hashes、allowed uses、redistribution profile、unknown/blocked reason；
- source file manifest：relative path/bytes/SHA-256/type；
- material catalog：patch ID、真实显示名、source/rights refs、候选 roles/styles、`readiness=inspection_only`；
- SBOM/lock：source/revision/archive/file set/tool version；
- inspection report：archive/path/license/SFZ/sample/media/compatibility 状态。

任何 license text 缺失/hash 不匹配、rights coverage 空洞、file manifest 与目录不一致、unknown extra file 都不能 promote。CC-BY NOTICE 必须由 metadata 可生成，但本批不决定最终发行文案。

## 7. 原子性与可恢复性

- 每次 intake 使用强唯一、原子创建的 staging dir；不要只用时间戳/PID；
- 所有校验在 staging 完成；target 已存在时只允许 exact same canonical source hash 的幂等 no-op；不同内容稳定冲突；
- promote 使用同卷原子 rename；失败保留诊断但不留下半成 target；
- cancel/timeout/error 清理自有 staging，不删除用户/其他 task 目录；
- 进程崩溃恢复只识别自有 marker + registry source ID + nonce，未知目录不自动删；
- 并行相同 source 至少 50 次压力无共享临时目录、互删、重复 promote 或 hash race。

## 8. 稳定状态/错误

至少：

- `MATERIAL_SOURCE_NOT_ALLOWLISTED`
- `MATERIAL_ACQUISITION_NOT_AUTHORIZED`
- `MATERIAL_LICENSE_UNRESOLVED`
- `MATERIAL_ARCHIVE_HASH_UNPINNED`
- `MATERIAL_ARCHIVE_UNSAFE`
- `MATERIAL_RESOURCE_LIMIT_EXCEEDED`
- `MATERIAL_SOURCE_HASH_MISMATCH`
- `MATERIAL_LICENSE_HASH_MISMATCH`
- `MATERIAL_SFZ_REFERENCE_INVALID`
- `MATERIAL_SAMPLE_MISSING`
- `MATERIAL_FORMAT_UNSUPPORTED`
- `MATERIAL_PROMOTION_CONFLICT`
- `MATERIAL_COMPATIBILITY_UNVERIFIED`

错误 metadata 只含 source ID、稳定类别、相对 entry/field、guidance；不泄露绝对用户路径或网络凭据。

## 9. 测试矩阵

至少覆盖：

- registry strict schema、unknown source、blocked license/login/paid/clickthrough；
- URL/redirect downgrade、任意 URL/output path 注入拒绝（fake adapter）；
- zip/tar 或所选格式的 traversal/absolute/UNC/device/ADS/collision/link/bomb/nested archive/LFS pointer；
- entry/depth/bytes/ratio limits 与边界 off-by-one；
- valid tiny SFZ + samples/include/default_path、missing sample、escape、include cycle/depth、unknown macro；
- license/source/rights/hash coverage 缺失和 tamper；
- canonical receipt/catalog/SBOM deterministic；
- idempotent exact retry、different-content conflict、cancel/timeout/cleanup/restart/concurrency；
- Windows symlink privilege skip 明示；无特权 link-metadata test 必须执行；
- registry 中所有真实候选仍为 `not_acquired/inspection_only`，没有 ready。

## 10. 验证

按实际实现语言补充定向命令，至少：

```powershell
npm.cmd run check:workspace
npm.cmd test
python -m compileall tools/music/material_intake
git diff --check -- schemas/music tools/music workers/instrument-render/intake workers/instrument-render/tests tests/js package.json
```

若使用 Rust/Python tests，运行对应离线套件。不得为了测试真实下载网络素材。

## 11. 完成报告

列出：文件、schema、registry entries/状态、limits、安全拒绝、rights闭包、atomicity、全部命令、skip/ignored、禁止区域未触碰。明确写：本批没有任何新素材 acquired/ready，没有改变七风格 runtime readiness。
