# Batch 4A Intake Framework 返修 01 任务书

> 执行者：原实现子 Agent（Codex 5.6 Terra，max）。
> 依据：`BATCH4A-intake-independent-review-brief.md` 的首次独立审查结论 `FAIL`。
> 本轮只返修 intake 框架；仍然不得联网、下载真实素材、写入 `vendor/**`、运行音频/模型或把任何候选标成 ready。

## 1. 返修目标与验收门槛

关闭独立审查确认的全部 2 个 P0、5 个 P1、3 个 P2。完成后必须同时满足：

1. 任何公开生产入口均不接受调用方提供的 URL、header、credential、proxy、命令、archive 路径或输出根路径；
2. recovery/error/cancel 只能删除完整 marker 精确证明属于本工具本次 intake 的 staging；
3. Python 校验、严格 JSON Schema 与实际生成 artifact 完全一致，promote 前有可执行的严格 artifact 校验；
4. canonical identity 和幂等重试绑定当前 registry 条目及完整法律义务闭包；
5. SFZ 未知动态表达式、未知 opcode、所有 sample 媒体文件与容器尾部都 fail-closed；
6. CC-BY attribution/NOTICE 可由结构化 metadata 确定生成，并进入 rights/SBOM/hash 闭包；
7. 正式测试发现命令执行非零测试；流式输入与硬 timeout/byte budget 合同可验证；
8. ProjectDocument rights bridge 只冻结合同和稳定映射规则，不在本批修改 ProjectDocument/runtime；
9. 全部回归通过，真实候选仍为 `0 acquired / 0 ready`。

任一 P0/P1 未关闭，或测试仅因未发现用例而返回成功，均判定本轮失败。

## 2. 必读与范围

开始前重新完整读取：

- `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
- `00-development-plan.md`；
- `BATCH4A-intake-framework-brief.md`；
- `BATCH4A-intake-independent-review-brief.md`；
- 独立审查首次完整报告及本任务书；
- 当前 intake schemas、registry、Python 实现、fixtures 与 tests。

允许修改范围维持不变：

- `schemas/music/material-*.schema.json`；
- `tools/music/material_intake/**`；
- `workers/instrument-render/intake/**`；
- 仅自制微型 fixture；
- 对应 `tests/python/**`、`tests/js/**`，以及必要的离线测试脚本。

禁止修改：现有 vendor 素材、instrument map、5 个 preset、worker/runtime、engine、desktop、IPC、MCP、模型、`outputs/**`、`evidence/**`、历史 license snapshot。不得新增网络或解压依赖。

## 3. P0 返修

### 3.1 Recovery 删除所有权必须精确证明

`recover_owned_staging()` 在删除前必须：

- lstat 目录、marker 和整棵树，拒绝 link/reparse/special；
- marker 必须是严格对象，且与
  `{"schema_version":1,"source_id":<known>,"nonce":<32-lower-hex>,"owner":<TOOL_NAME>}`
  **键集合和值完全相等**；未知字段、缺字段、错误 owner/version 均保留；
- 目录名必须精确等于 `<source_id>--<nonce>`；
- registry 不认识的 source、malformed JSON、竞态消失、权限错误均保留并报告 retained，不扩大删除范围；
- 尽量复用同一个 marker verifier，避免 recovery 与 `_remove_owned_staging` 再次漂移。

必须新增反例：foreign owner、错误 schema、额外键、缺 owner、marker symlink、目录 symlink、nonce/name mismatch；每例都证明目录仍存在。另保留 exact-owned 正例。

### 3.2 移除任意输出根公共能力

- 生产公开 API 不得再暴露 raw `trusted_vendor_root`/output path；
- 生产根必须由工具根据受管 source-development workspace 位置确定，并在解析后强制为固定 `workers/instrument-render/vendor`；不得从 CLI、env、registry、archive 或调用方参数取得；
- 不得仅把参数重命名为 “trusted” 后继续接受任意 `PathLike`；
- 测试需要临时根时，使用明确的 test-only 私有 harness/adapter；它不得从包的生产 `__init__.py` 导出，也不得被生产入口调用；
- recovery 同样只允许生产固定根；测试专用私有函数才可使用临时根；
- 固定根及其所有父组件必须 lstat/reparse 验证，最终目标必须保持在根内。

新增静态和动态测试：公开导出/签名无 output path；任意临时路径注入不能通过生产入口；测试私有 harness 仍走完全相同的 archive/rights/promotion 核心。

## 4. P1 返修

### 4.1 Python/Schema/Artifact 单一边界

- 系统性对照所有 material schema 的 string/array/integer/bytes/URL/enum/unique/required/additionalProperties 上限，不能只修 `version 96`；
- Python registry validator 必须镜像冻结 schema，`version` 等字段边界一致；
- 生成的 7 类 artifact 在 rename 前必须经过实际 Ajv2020 strict 校验，或一个可证明与 schema 同源、覆盖全部约束的离线 validator；优先复用项目已有 Node/Ajv verifier，不允许网络安装；
- validator 不可出现“校验失败但仍 promote”；失败使用稳定错误码并清理自有 staging；
- 97 字符 version、数组超限、未知字段、错误 format/enum/unique 等 adversarial cases 必须阻止 promote。

如果 Python 调 Node/Ajv 会引入 subprocess，则不可这样做；应改为从共享约束常量/生成器派生 schema 与 Python validator，或在 Python 中完整等价校验，并由跨语言边界矩阵证明一致。禁止新增 shell/subprocess。

### 4.2 幂等身份绑定当前 registry 与法律闭包

- canonical source identity 必须包含当前 canonical registry entry hash；该 hash 至少覆盖 source/version/revision、固定 acquisition/license URL、redistribution profile、结构化 attribution、obligations、layout、limits、allowed formats/header families 与 pins；
- acquisition receipt、license receipt、rights record、catalog、inspection 和 SBOM/lock 必须引用/闭合该 registry entry hash；
- exact retry 必须重新规范化当前 registry entry，并与既有 receipt/lock 精确比较；license URL、obligation、attribution、layout、limit 或其他法律/来源字段变化时稳定 conflict/re-review，不能返回 idempotent true；
- 旧 target 内容、extra/missing artifact、tamper 仍必须 conflict。

新增至少：license URL 改变、obligation 改变、attribution 改变、limit/layout 改变的 retry 反例，以及完全相同 registry 的幂等正例。

### 4.3 SFZ 严格静态语法

- 建立首版明确的 section/opcode/value allowlist；只解析并接受当前 inspection 可以确定理解的静态语法；
- 任意未受支持 opcode、`$` 动态值/未解析 macro、表达式、script/include 扩展、外部资源引用均 fail-closed；
- 不能只在 `sample/default_path` 字段检查 `$`，整份有效 token 流都要受控；
- `seq_length=$unresolved` 等反例必须拒绝，错误保持 `MATERIAL_SFZ_REFERENCE_INVALID` 或任务书冻结的稳定类别；
- 不声称 opcode allowlist 等价完整 sfizz 兼容，兼容状态仍 `unverified`。

### 4.4 所有 sample 与容器闭合

- 对允许扩展名的**所有** sample 文件执行 header/bytes 校验，不得只检查被 SFZ 引用的集合；
- orphan 可以被策略拒绝，或在完整 header 校验且纳入 manifest/rights/inspection 后以显式 orphan 状态保留；不能让伪装 PE/脚本绕过；
- WAV 必须解析 RIFF/RF64/WAVE 允许范围和 chunk 边界，声明 container 长度必须与文件长度精确闭合；尾随 payload、截断/溢出/奇数 padding 错误拒绝；
- FLAC/OGG 等已允许 family 同样要有首版确定性 header/长度规则；不能校验的 family 从首版 allowlist 移除；
- `.wav` 中 `MZ...`、合法 RIFF 后追加 payload、未引用非法 sample 均必须拒绝。

### 4.5 CC-BY NOTICE 闭包

registry 与 receipts 增加严格结构化 attribution metadata，至少包含：作品/包标题、作者/权利人、canonical source URI、license ID + URI、版权/attribution 文本、修改声明要求及实际修改声明；字段有上限且拒绝未知键。

- CC-BY 必须具备完整 attribution；CC0 可按合同为显式空/非必需，但不能伪装 CC-BY；
- 在 staging 确定生成 NOTICE artifact（稳定编码/排序/换行），记录 SHA-256；
- NOTICE 必须进入 file manifest、license receipt、rights coverage、catalog/SBOM/lock 闭包；tamper/missing/extra 均阻止幂等或 promote；
- 本批只生成机器可复验 NOTICE 草案，不替代最终发布法律审阅。

registry 中未获得完整 attribution/pin 的真实候选继续 disabled/not_acquired/inspection_only，不得为了 schema 合法虚构作者或授权事实。

## 5. P2 返修

### 5.1 流式 adapter 与硬预算

- 冻结 adapter 为 chunk iterator/reader 接口，不能要求先返回完整 archive bytes；
- 核心在受管临时文件中逐 chunk 计算 hash/bytes，硬执行 registry max archive bytes、非可选 overall deadline 与 cancel；
- 内存 `bytes` 仅允许 test-only adapter 包装成 chunk stream；生产合同不能公开 `archive_bytes` 大对象入口；
- archive inspection 仍走同一真实 ZIP 路径，临时文件为 marker-owned，异常时只清理自身。

新增 exact byte boundary、超一字节、慢/过期 deadline、cancel mid-stream、reader 异常和清理测试。

### 5.2 正式测试发现不得为零

选择一种并固定：

- 将 Batch 4A Python tests 放到 `tools/music/material_intake` 可发现位置；或
- 修改正式命令为仓库测试目录，并新增 wrapper/断言，发现 `0 tests` 时失败。

验收命令输出必须明确 `Ran N tests` 且 `N > 0`。不要把 `compileall` 或零发现当作测试通过。

### 5.3 Rights ID 到 ProjectDocument 的桥接合同

本批不修改 ProjectDocument，但必须在 material schema/README/ADR 风格说明中冻结：

- material rights record 的内容身份与 ProjectDocument UUID asset/rights identity 是两个层级；
- 后续 intake-to-project bridge 由本地应用层生成稳定 UUID/asset 记录，并保存 material rights record ID/hash 引用；
- 不允许把 `material-rights-<hash>` 填进 UUID 字段，也不允许丢掉来源 hash；
- 给出后续 Batch 的 typed mapping shape 和 fail-closed 条件，加入小型 schema/静态回归测试；本批不得声称桥接已运行。

## 6. 必须新增/保留的回归矩阵

除原 12 个 Python 与 Node/Ajv tests 外，至少覆盖：

- full marker exact-match cleanup 与所有 foreign/malformed retained cases；
- 公共 API 无 URL/output/root/raw bytes，生产固定根边界；
- Python/schema 每个受影响边界的 min/max/max+1；
- promote 前 artifact strict validation；
- registry/legal metadata 改变导致 retry conflict；
- unknown opcode/dynamic token；
- referenced/orphan media header、WAV exact container closure；
- CC0 与 CC-BY NOTICE 正反例及 tamper；
- streaming byte/time/cancel/error cleanup；
- 50+ 并发同一 source仍只有一个 promote，其余 exact idempotent；
- Windows filesystem symlink 无权限可 explicit skip，但 ZIP link metadata 分支必须真实执行；
- 18 个真实 registry 候选仍全部 disabled/not_acquired/inspection_only，0 ready。

测试不得真实联网，不得写真实 `workers/instrument-render/vendor`。固定生产根入口的动态测试应使用只读路径推导/拒绝测试；所有写入只在私有 test harness 的系统 temp 内。

## 7. 必跑验证

```powershell
python -m compileall tools/music/material_intake
python -m unittest discover -s tests/python -p "test_material_intake_batch4a.py"
node --test tests/js/material-intake-batch4a.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- schemas/music tools/music/material_intake workers/instrument-render/intake workers/instrument-render/tests tests/python tests/js
```

另运行独立 adversarial harness，逐项证明本任务书 P0/P1/P2 反例关闭；运行至少 50 次并发同 source。报告每条命令的测试数、pass/fail/skip，不能只写“通过”。

## 8. 完成报告

报告必须逐项映射 P0.1、P0.2、P1.1–P1.5、P2.1–P2.3，列出：

- 实际文件和关键设计；
- 旧复现现在的确定结果；
- 全部命令、测试数量、skip 原因；
- 公共 API/固定根/删除所有权/法律闭包证明；
- 禁止区域未触碰；
- `0 acquired / 0 ready` 与仍未执行真实下载、sfizz/render/听感验收。

返修完成后不得自判最终通过；必须交回原独立审查 Agent 按更新后的实现重新只读复验。
