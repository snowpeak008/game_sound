# Batch 4A 获取 Wave 01A 独立复验报告 01

> 日期：2026-08-10  
> 结论：`FAIL`  
> 分级：P0=0，P1=1，P2=0  
> 性质：不同于实现者的子 Agent 独立只读复验；未修改实现、registry、vendor、模型、音频、`outputs/**` 或 `evidence/**`。

## 1. 结论摘要

六个官方 release 的身份、归档 SHA-256、字节数和当前 `blocked` 原因均已独立复核；实现没有把任何素材写入 vendor，也没有改变 registry 的零准入状态。GitHub signed final URL 只保存摘要而不持久化短期签名 query 的 Amendment-01 决策正确。

但稳定 initial URL 没有进入 proposal identity 的完整冲突闭包，而且 initial URL 校验仍接受无法由持久化摘要无损表达的非 canonical 形式。因此本轮不能通过，必须在 Wave 01B 或任何 registry pin 之前完成返修。

## 2. P1：稳定 initial URL 被错误排除在 proposal identity 之外

涉及位置：

- `tools/music/material_intake/acquisition_wave01.py:798-805`
- `tools/music/material_intake/acquisition_wave01.py:1316-1328`
- `tools/music/material_intake/acquisition_wave01.py:1465-1478`
- `tools/music/material_intake/acquisition_wave01.py:1663-1706`

### 2.1 独立复现

`_proposal_identity()` 在剥离短期 signed final URL 的动态 hash 时，也删除了稳定 `release.initial_url.exact_url_sha256`。把真实 proposal 的 initial URL SHA-256 改为另一个合法 64 位小写十六进制值后，identity 仍相同：

```text
identity_equal_after_initial_full_url_hash_change = True
```

此外，URL validator 接受 `https://github.com:443/...` 和 host 大小写变体，而持久化 observation 只保留 lower-case host、path、query flag 和 hash，没有保留显式端口或原始 host 拼写。该输入无法由持久化字段无损重建；当 initial URL hash 又被 identity 忽略时，两个不同稳定来源表示可被误判为幂等。

### 2.2 影响

该问题不会开放任意 URL、SSRF、自动准入或 ready 提升；但会破坏冻结 release 来源的长期 provenance 和差异检测。稳定 initial URL 变化本应触发 proposal conflict，却可能被当作同一 proposal 接受。

### 2.3 必须修复

1. initial asset URL 必须严格等于由冻结 manifest 派生的 canonical literal：

   ```text
   https://github.com/{owner}/{repo}/releases/download/{tag}/{asset}
   ```

2. 拒绝显式端口（包括 `:443`）、host/scheme 大小写变体、userinfo、query、fragment、路径转义或 percent-encoding 歧义、重复斜线和任何不等于 canonical literal 的表示。
3. proposal identity 必须保留稳定 initial URL 的精确字符串或其 full-URL SHA-256；任一变化必须构成差异/冲突。
4. identity 只可剥离 signed final URL / redirect 中会自然变化的完整 URL hash 或 query 证据；final host、path、`query_present` 仍必须参与身份。
5. 增加正反例，证明 initial URL/hash 变化会冲突，而仅 signed final query/hash 变化仍幂等。

## 3. Amendment-01 复核

Amendment-01 的安全决策通过复验：

- proposal 中未发现 `sig=`、`jwt=`、`x-amz-`、token、cookie 或 raw signed query；
- 六份 proposal 均可由持久化 initial scheme/host/path 重构当前稳定 URL，其 SHA-256 与记录一致；
- 新的官方 HEAD 均落到记录的 `release-assets.githubusercontent.com` host/path；短期 signed query 每次变化属预期；
- 长期身份应由 release/asset identity、canonical initial URL、archive SHA-256/bytes 组成，不应提交短期 bearer query。

## 4. 六个来源的独立结果

| source | archive SHA-256 / bytes | 当前状态与真实阻断 |
|---|---:|---|
| `virtuosity-drums` | `c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a` / 1,227,151,376 | `blocked`：`archive.extension`，首项 `GUI/01-basic-kit.xml` |
| `swirly-drums` | `dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3` / 868,594,745 | `blocked`：`archive.extension`，首项 `GUI/aria_info.xml` |
| `growlybass` | `b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc` / 167,454,256 | `blocked`：显式目录项 `Growlybass/release/` |
| `swagbass` | `4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a` / 144,579,232 | `blocked`：显式目录项 `Swagbass/noises/` |
| `dsmolken-double-bass` | `380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb` / 265,232,156 | `blocked`：显式目录项 `dsmolken_double_bass/arco/` |
| `emilyguitar` | `ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb` / 103,484,350 | `blocked`：显式目录项 `Emilyguitar/noises/` |

全部归档已重新流式计算 SHA-256/bytes，并与 proposal 一致；tag、完整 commit、release ID、唯一 ZIP asset ID/name/API size 均由官方 GitHub 来源核对。六包均识别到 strict UTF-8 CC0 1.0 文本，但当前检查在安全门禁之前停止，因此没有伪造 license、root、sfizz、音色或 ready 结论。

正式 ZIP 合计 2,776,496,115 bytes；另有一个保留的 Virtuosity 非最终 partial 1,227,151,376 bytes，总计 4,003,647,491 bytes，低于 12 GiB 隔离预算。partial 不是 archive，不得自动复用或删除。

## 5. 禁止状态复核

- registry：18 sources；`enabled=0`、`acquired=0`、`ready=0`；archive/root/license pins 均为 0；
- 六份 proposal 全部为 `blocked`；
- `workers/instrument-render/vendor/**` 没有本波次新增目录；
- 未新增模型或音频，未写 `outputs/**`、`evidence/**`、`BBBBILD_SOUND/**`；
- 未登录、未接受条款、未使用镜像或认证，也未下载新的完整 archive。

## 6. 独立验证结果

- `python -m compileall tools/music/material_intake`：PASS
- `python tools/music/material_intake/run_batch4a_tests.py`：42 PASS；3 个 Windows symlink privilege skip
- `python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"`：16 PASS
- `node --test tests/js/material-intake-batch4a.test.mjs`：4 PASS
- `node --test tests/js/material-acquisition-wave01.test.mjs`：1 PASS
- `npm.cmd run check:workspace`：PASS
- `npm.cmd test`：300 PASS；1 个 symlink privilege skip
- scoped `git diff --check`：PASS

本轮结论保持 `FAIL`，直到同一实现者完成 P1 返修，并由同一独立 reviewer 再次只读复验为 P0/P1/P2 全 0。

