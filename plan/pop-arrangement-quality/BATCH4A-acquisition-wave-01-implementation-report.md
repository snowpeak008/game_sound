# Batch 4A Acquisition Wave 01A 实现报告

> 状态：**实现完成，等待独立只读复核；不是准入批准。**
>
> 执行范围：冻结的六个官方 GitHub CC0 release 的隔离获取与 pin proposal。
>
> 明确不做：不改 registry、不写 vendor、不运行 sfizz/worker/模型/音频、不作许可、兼容性、听感、角色或 ready 结论。

## 1. 交付内容与边界

新增了一个封闭的 Wave 01A 获取工具：

- `tools/music/material_intake/acquisition_wave01.py`
  - 公共操作只有 `probe_wave01_source(source_id)`、`acquire_wave01_source(source_id)`、`acquire_wave01_all()`；调用者不能传入 URL、host、repo、tag、asset、路径、输出根、header、cookie、token、proxy、证书开关或 timeout。
  - 仅允许六个冻结 source ID；元数据仅 `api.github.com`，初始下载仅 `github.com`，重定向仅显式列出的 GitHub release asset hosts，HTTPS、默认端口、无 userinfo/IP/fragment，最多五跳。
  - 使用直连的标准库 HTTPS、系统证书校验和不可变 GitHub 所需 `User-Agent`/JSON `Accept`；不读取代理环境变量，不带认证或 cookie。
  - 所有 archive 先写入 gitignored 的 `offline-cache/material-intake/quarantine/`，流式 SHA-256/bytes 校验后才以同卷、不可覆盖发布为 `<sha256>.zip`。
  - 复用既有 Batch 4A ZIP/path/link/NUL/collision/bomb/LFS/extension/resource-limit 检查；没有复制一套更宽松的解压或媒体解析逻辑。
  - proposal 只可能是 `requires_independent_review` 或 `blocked`，并且含显式 non-claims；它不能改变正式 registry。

- 新增严格 schema：
  - `schemas/music/material-acquisition-wave-manifest.v1.schema.json`
  - `schemas/music/material-acquisition-pin-proposal.v1.schema.json`

- 冻结清单：
  - `workers/instrument-render/intake/material-acquisition-wave-01.v1.json`

- 六份实际、schema-valid 的 blocked proposal：
  - `workers/instrument-render/intake/wave-01-proposals/*.v1.json`

本波次没有修改 `workers/instrument-render/intake/material-source-registry.v1.json`。实际复核统计仍为：18 sources、`enabled=0`、`acquired=0`、`ready=0`、archive/layout/license pins=0。

## 2. 隔离预算与并发安全补强

真实下载中出现了“流已经完整写入但进程外层超时”的情形。该文件按 policy 保留为非最终 `.partial`，这暴露出一个必须在独立复核前关闭的风险：若只统计完成 ZIP，反复失败的完整 partial 可以绕过 12 GiB 隔离预算。

实现已收紧为：

1. `<sha256>.zip` 和 module-owned `<nonce>.partial` 都计入固定 12 GiB 预算；任何未知条目、链接、reparse point、special file、未知 source 目录都 fail-closed。
2. 固定的、marker-checked 的跨进程预算锁串行化“预算检查 → 受控下载 → 原子发布”。因此多个 CLI 进程不能同时把同一份剩余容量视为可用。
3. 竞争中落败但验证为与已发布 archive 相同的临时 partial，会以单文件操作退役；未知、失败、超时、或不匹配的 partial 绝不自动清理。
4. 崩溃后残留的预算锁或 partial 均保留并阻断后续不安全推断，而不是递归删除共享状态。

对应 Python 覆盖包括 retained partial 预算、foreign entry、全局锁 marker、50 个并发相同 source 的 no-overwrite/idempotency 情况。

## 3. 官方元数据与实际 archive 结果

最终版本再次进行了仅元数据的官方 API probe，六个 release/tag/完整 commit/asset ID 与 proposal 一致。实际 archive 获取均只来自冻结官方 release 流程，且所有 proposal 均在 archive inspection 阶段 **blocked**。`blocked` 在这里不是“下载或系统失败”，而是现有安全门禁正确拒绝继续猜测 root、license 或兼容性。

| source ID | full commit | release / asset ID | archive bytes | SHA-256 | 结果 |
|---|---|---:|---:|---|---|
| `virtuosity-drums` | `9f04cf9a734527edfbb0a4eee1f674e45bbf71bc` | 311891190 / 402813829 | 1,227,151,376 | `c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a` | `MATERIAL_WAVE01_ARCHIVE_UNSAFE` / `archive.extension`; first rejected `GUI/01-basic-kit.xml` (`.xml` 不在现有 allowlist) |
| `swirly-drums` | `c40dafe0011cb2e54c0c220ff0fa308a11fc60f5` | 101374929 / 105932649 | 868,594,745 | `dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3` | `MATERIAL_WAVE01_ARCHIVE_UNSAFE` / `archive.extension`; first rejected `GUI/aria_info.xml` (`.xml` 不在现有 allowlist) |
| `growlybass` | `4f483268fc66b5a6d5781d421c0d11b8d08d3fc6` | 82057354 / 83416481 | 167,454,256 | `b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc` | `MATERIAL_WAVE01_ARCHIVE_UNSAFE` / `archive.path`; 显式目录项 `Growlybass/release/` |
| `swagbass` | `9d10fcae71af1975988ddecd5af1c95d372c7355` | 82056493 / 83415177 | 144,579,232 | `4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a` | `MATERIAL_WAVE01_ARCHIVE_UNSAFE` / `archive.path`; 显式目录项 `Swagbass/noises/` |
| `dsmolken-double-bass` | `c2985eb647109d2a8f30a70071e3e163339d7396` | 82054859 / 83413233 | 265,232,156 | `380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb` | `MATERIAL_WAVE01_ARCHIVE_UNSAFE` / `archive.path`; 显式目录项 `dsmolken_double_bass/arco/` |
| `emilyguitar` | `b4920dc662fd9cad6dcaccdeecffdd91c8725d8c` | 82055079 / 83413459 | 103,484,350 | `ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb` | `MATERIAL_WAVE01_ARCHIVE_UNSAFE` / `archive.path`; 显式目录项 `Emilyguitar/noises/` |

由于所有六项在既有 archive 安全策略前置门禁处停止，本波次没有为任何一项宣称 root、license text、sfizz compatibility、素材质量或角色可用性。

### signed final URL 的记录边界

初始 release URL 是固定的 `github.com` release path。GitHub 最终 asset URL 带短期 signed query；将其原文提交到源代码会把临时 query credential 写入可复制的 proposal。因此 proposal 记录 `scheme`、`host`、`path`、`query_present` 和**精确 URL 的 SHA-256**，而不是持久化 query 原文。独立 reviewer 应确认这一安全取舍是否满足任务书所需的可审计性；若需要保留完整现场 URL，应使用不进入仓库的受控审计证据位置，而不是放入 proposal JSON。

## 4. full-size partial 的明确状态

`offline-cache/material-intake/quarantine/virtuosity-drums/c93a12af866a9e8e84b14e1469f3c26d.partial` 为 **1,227,151,376 bytes**。它来自一次进程外层超时：

- 文件名仍是 `.partial`，不是 `<sha256>.zip`；工具不把它当完成 archive、不复用、不提取；
- 它没有 registry pin 或 ready 含义；
- 它按 `retain-unresumable-partials-v1` 保留，未做自动清理；
- 新预算逻辑已把它计入隔离容量。

正式 SHA-named ZIP 与该 partial 分开，proposal 仍因 `.xml` allowlist gate 而 blocked。

## 5. 验证记录

最终安全补丁后执行：

```powershell
python -m compileall tools/music/material_intake
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"
node --test tests/js/material-intake-batch4a.test.mjs
node --test tests/js/material-acquisition-wave01.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality
```

结果：

- Batch 4A Python runner：42 passed，3 个 Windows symlink privilege skip；
- Wave 01 Python：16 passed；
- Batch 4A Node/Ajv：4 passed；Wave 01 Node/Ajv：1 passed；
- workspace check：2 manifests passed；
- `npm.cmd test`：300 passed，1 skipped，0 failed；
- 另外用 Python schema validator 与 Node/Ajv 逐一验证实际 6 份 proposal；全部通过，且全为 `blocked`；
- scoped `git diff --check` 通过；registry 的 scoped diff 为空。

没有运行 sfizz、FFmpeg、模型、worker 或音频生成。没有向 `workers/instrument-render/vendor/**`、`outputs/**`、`evidence/**`、模型目录或 `BBBBILD_SOUND/**` 写入本波次内容。

## 6. 交接给独立 reviewer

请按 `BATCH4A-acquisition-wave-01-independent-review-brief.md` 进行只读复核。实现者不对本波次作 `PASS` 或准入裁决。独立 reviewer 特别应检查：

1. 公共 API 是否确实没有任意网络、路径、凭据、proxy 或 shell 输入面；
2. redirect/host/HTTPS、预算锁、partial retention、并发发布与错误语义是否 fail-closed；
3. 六项官方 release 身份、archive SHA/bytes 与 proposal 是否一致；
4. signed final URL 的摘要化记录是否足以满足审计任务书，或是否需要一份不入库的受控现场审计记录；
5. registry/vendor/ready/pin 状态是否仍完全未提升。

