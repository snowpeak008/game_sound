# Batch 4A Intake Framework 独立审查 01 报告

> 审查性质：只读独立复验。
> 结论：**FAIL — P0=2，P1=5，P2=3**。
> 审查期间未联网、下载、运行模型/音频/GPU，未修改文件，也未触碰 `outputs/**`、`evidence/**`、`vendor/**`。

## P0

### P0.1 Recovery 会删除外来 staging

`tools/music/material_intake/intake.py` 的 `recover_owned_staging()` 只检查 `source_id`、`nonce` 和目录名，未检查 marker 的完整 `owner`/`schema_version`。

独立复现：系统临时目录中使用已知 source ID、合法 nonce、但 `owner="foreign-tool"` 的 marker；调用后返回 removed，`foreign_still_exists=false`。

最小修复：与 `_remove_owned_staging()` 一样，只有 marker 与完整预期字典精确相等时才允许删除。

### P0.2 公共 intake API 接受任意输出根

`intake_zip_bytes(... trusted_vendor_root=...)` 暴露 raw path，`_prepare_trusted_vendor_root()` 只绝对化并创建目录；该入口还从包 `__init__.py` 导出。

独立复现：授权的内存 fixture registry + 合法 ZIP，传入任意系统临时根，成功创建 `<任意根>/fixture-sfz-pack/fixture-1.0`。

最小修复：移除公共 raw-path 参数；生产目标只能从应用拥有的固定 `workers/instrument-render/vendor` 派生。测试临时根必须走非生产、非导出的私有 harness，且不能绕开共同安全核心。

## P1

### P1.1 Python registry 校验与 JSON Schema 不一致

Python 允许 `version` 长度至 160；registry 与 acquisition receipt schema 上限为 96。生成后未在 promote 前执行严格 schema 校验。

独立复现：`version` 为 97 字符时 Python 成功 promote，Ajv2020 对生成 receipt 返回 `/version maxLength 96`。

最小修复：系统性镜像全部 schema 边界；全部生成 artifact 在 rename 前经严格、无 subprocess 的等价校验，并以跨语言边界矩阵证明一致。

### P1.2 幂等重试未绑定当前 registry/legal closure

canonical preimage 未覆盖 registry entry hash、URL 或 obligations；existing target 验证也不把既有 receipt 与当前 registry entry 比较。

独立复现：第一次 promote 后只改变 registry 的 `license_url` 和 obligations；相同 archive 重试仍返回 `idempotent=true`，并保留旧 URL/义务和旧 registry hash。

最小修复：当前 canonical registry entry hash 必须进入 source identity、receipts、rights、catalog、inspection 与 lock；任何来源/许可/义务/attribution/layout/limit 变化都应 conflict 或要求重新审查。

### P1.3 SFZ 未知动态 opcode/macro 未 fail-closed

parser 只抽取 `sample|default_path`，未建立完整首版 opcode/value allowlist。

独立复现：fixture 加入 `seq_length=$unresolved` 后仍成功 promote。

最小修复：首版使用严格 opcode/value allowlist；除受控静态替换外，任何 `$`、未知 opcode 或动态表达式均拒绝。

### P1.4 未引用 sample 没有 header 检查，RIFF 尾随数据可绕过

实现只 probe 被 SFZ 引用的 sample。WAV 只拒绝声明 RIFF 长度大于文件长度，没有要求容器精确闭合。

独立复现：加入未引用 `.wav`、内容为 `MZ...` 仍 promote；合法 RIFF 后追加 `MZ` 两字节也成功。

最小修复：所有允许的 sample 都做 header/bytes 校验；orphan 要么拒绝，要么完整验证并纳入闭包；WAV/RF64 chunk 和 container 长度必须精确闭合，拒绝尾随 payload。

### P1.5 CC-BY 不能生成完整 NOTICE/attribution

registry/license receipt 只有义务布尔值，没有作者、标题、版权、原始 URI、license 文本或 NOTICE 载荷，无法满足任务书要求的可生成 NOTICE。

最小修复：增加严格结构化 attribution metadata，确定性生成 NOTICE artifact/hash，并将它闭合进 manifest、license receipt、rights、catalog 与 SBOM/lock。

## P2

### P2.1 Adapter 不是 streaming，timeout 可关闭

`ArchiveByteAdapter` 返回完整 `bytes`；`intake_zip_bytes()` 再复制，且 `deadline_monotonic=None` 默认关闭。

最小修复：chunk reader/iterator + 受管临时文件；流式 hash/byte budget；deadline 和 cancel 为生产硬约束。内存 bytes 仅为测试私有 adapter。

### P2.2 规定的 Python discover 命令发现 0 tests

`python -m unittest discover -s tools/music/material_intake -p "test_*.py"` 返回成功但 `Ran 0 tests`；实际 tests 在 `tests/python/test_material_intake_batch4a.py`。

最小修复：冻结能发现非零测试的正式命令或 wrapper；零发现必须失败。

### P2.3 Material rights ID 与 ProjectDocument UUID 尚无桥接合同

material rights ID 为 `material-rights-<hash>`，ProjectDocument asset/rights 身份要求 UUID；当前没有映射合同。

最小修复：本批冻结后续 bridge shape：应用层生成 ProjectDocument UUID，并保存 material rights ID/hash 引用；不得把 material ID 填进 UUID，也不得丢失来源 hash。本批不修改 ProjectDocument 或声称 bridge 已运行。

## 已独立验证通过

- registry 18 条全部为 `candidate_only/not_acquired/inspection_only`，policy disabled，pins null，`ready_count=0`；
- 未见 network client、subprocess/shell、PowerShell、`extractall` 或 archive 执行；
- traversal、UNC、NUL、device、ADS、尾点/尾空格、case/NFC collision、ZIP metadata symlink、nested ZIP、LFS、entry/unpacked/file/ratio/archive bytes、missing/escape/cycle、license tamper、target conflict 均按现有测试拒绝；
- 50 并发同 source 得到 `promoted=1`、`idempotent=49`；
- ZIP link metadata 分支实际执行；Windows filesystem symlink 因权限如实 skip；
- 普通 fixture 生成的 artifact 可经 Ajv；问题出在 adversarial schema boundary。

## 命令证据

- `python -m compileall tools/music/material_intake`：PASS；
- 原规定 Python discover：进程 PASS，但 **0 tests**；
- 额外 `python -m unittest tests.python.test_material_intake_batch4a`：12 PASS，1 skipped；
- `npm.cmd run check:workspace`：PASS；
- `npm.cmd test`：294 total，293 pass，0 fail，1 Windows symlink skip；
- scoped `git diff --check`：PASS。

本报告只评审框架。当前仍为 **0 acquired / 0 ready**，不授权真实素材获取或启用。
