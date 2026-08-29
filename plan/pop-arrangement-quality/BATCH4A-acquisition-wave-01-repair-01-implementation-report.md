# Batch 4A Acquisition Wave 01A Repair-01 实现报告

> 状态：**Repair-01 与受限并发锁补充已实现并完成规定验证，等待原独立 reviewer 只读复验；实现者不作 PASS 或素材准入判断。**
>
> 本次仅关闭稳定 initial URL 身份闭包 P1，以及任务中发现并经 Amendment-01 授权的 Windows quarantine marker 有界释放竞态。
>
> 网络请求：**0**。未重新下载、未删除或复用 partial，未修改 registry/vendor/模型/音频/`outputs/**`/`evidence/**`/Rust/UI，也未放宽 archive 目录、XML、FLAC 或扩展 allowlist 门禁。

## 1. 开始状态与 RED 复现

开始前已完整读取根规则、AI 导读、最新 memory、主计划、Wave 01A 原 brief/Amendment/实现报告、独立复验材料、Repair-01 brief、现行代码/schema/manifest/proposal/tests，并盘点共享脏树；没有清理、覆盖或格式化无关修改。

先把独立 reviewer 的两类 P1 复现写成测试并保持生产实现不变运行。RED 结果为 3 个预期失败：

- stable `initial_url.exact_url_sha256` 改变后 proposal identity 仍相同；
- `https://github.com:443/...` 被当成可接受的等价 URL；
- `https://GitHub.com/...` 被当成可接受的等价 URL。

修复后这三项及扩充矩阵均转绿；负例均在 asset 请求前停止，fake transport 只观察到 tag/release metadata 请求。整个返修没有真实网络请求。

## 2. Canonical stable initial URL 与 proposal identity

### 2.1 唯一表示

`tools/music/material_intake/acquisition_wave01.py` 现在只从冻结字段生成下面的唯一字面值：

```text
https://github.com/{owner}/{repo}/releases/download/{tag}/{asset}
```

实现顺序为：先用受限 ASCII/NFC 组件构造 expected literal，再与官方 metadata 的 `browser_download_url` 做 exact string equality，最后才做通用 HTTPS/host allowlist 附加校验。显式端口、scheme/host case、query、fragment、userinfo、percent encoding、`.`/`..`、重复斜线、反斜线、owner/repo/tag/asset case 或字符变化、Unicode 变体全部拒绝，不能靠 URL parser 的“等价”语义进入请求或 proposal。

没有修改 proposal schema 形状或版本。现有 `frozen_source.owner/repository/release_tag/expected_asset_name` 加 `release.initial_url` 的严格 components 和 `exact_url_sha256` 已能无损重建并验证唯一 literal；语义 validator 额外闭合：

- frozen components 必须重建该 canonical URL；
- `release.asset_name` 必须等于 frozen expected asset；
- `release.initial_url` 必须精确等于 canonical observation/hash；
- redirect chain 首项必须是相同 stable initial observation，末项必须等于 final observation；
- proposal 读取和写入均须先通过 schema 与上述语义验证，非法 proposal 不会创建输出目录或文件。

### 2.2 Identity 规则

proposal identity 现在保留 stable initial URL 的完整 components 和 exact SHA-256；只剥离 `query_present=true` 的动态 signed final/redirect observation 的 `exact_url_sha256`。因此短期签名轮换不会制造假冲突，但 stable initial URL、final host/path/query presence、redirect 结构和 release/archive 身份仍受 identity 约束。

同一 archive/registry 下的既有 proposal 比较改为完整 immutable proposal identity；stable initial URL 改变会得到 `MATERIAL_WAVE01_PROMOTION_CONFLICT`，不再被误判为幂等。

## 3. Identity 差异矩阵结果

Repair-01 规定的九项全部有离线回归：

1. initial exact URL/component 变化：identity 不同；同 archive 的再次发布返回 promotion conflict。
2. initial URL SHA-256 变化：identity 不同；语义 validator 同时因 canonical hash 不一致拒绝。
3. initial components/hash 不一致：在 proposal 写入/提升前返回 `MATERIAL_WAVE01_PROPOSAL_INVALID`，不创建 proposal 输出。
4. 仅 signed final query 对应的 full-URL hash 变化：identity 相同，可幂等；raw query 仍不持久化。
5. final host 变化：identity 不同；真实获取路径仍受 release asset host allowlist 约束。
6. final path 变化：identity 不同。
7. final `query_present` 变化：identity 不同。
8. archive SHA、archive bytes、release ID、asset ID、asset name、resolved commit 任一变化：identity 不同。
9. 六份 Wave proposal 及相关仓库文本扫描不到 `sig=`、`jwt=`、`x-amz-`、`temporary-signature=`、`token=`、`cookie=` 等 raw signed credential 关键词。

## 4. 六份真实 proposal 的离线重建结果

使用现有 content-addressed ZIP、冻结 metadata 和已有 proposal 事实离线重建身份文件名；没有重新下载。恰好六份 `.v1.json` 均通过 Python strict schema、语义 validator 与 Node/Ajv 校验，均保持 `status=blocked`，release/asset/commit/archive SHA/bytes 和原 blocked 原因不变。

| source ID | proposal 文件（bytes / file SHA-256） | archive（bytes / SHA-256） | 精确 blocked field / reason |
|---|---|---|---|
| `dsmolken-double-bass` | `dsmolken-double-bass--380986bb52ee6b64--673b0d682bec2c69.v1.json`（2,940 / `1ef58c0bcde6c75baae9e99781bb1fac81092fb7b78fa5e8dfed54b2c2837ebf`） | 265,232,156 / `380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb` | `archive.path`：显式目录项 `dsmolken_double_bass/arco/` |
| `emilyguitar` | `emilyguitar--ffef3b2897276382--a42a85825c405556.v1.json`（2,920 / `72882ca86669b110cf5b9170c2aa3cded01cf020b3548262c2e05123c6fb8862`） | 103,484,350 / `ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb` | `archive.path`：显式目录项 `Emilyguitar/noises/` |
| `growlybass` | `growlybass--b92dca75494fa39d--71dd52f8432cbf0d.v1.json`（2,910 / `3a960a59d7f18426f5f9805eee1ad5e3339e448b828ef0bb644ca05a24538bf6`） | 167,454,256 / `b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc` | `archive.path`：显式目录项 `Growlybass/release/` |
| `swagbass` | `swagbass--4b4db964413be99a--3a14cdb90640a750.v1.json`（2,890 / `a421a141aa2c5cff9cd732d613c7a01203841688dab15df63269eafc0ba5dfbc`） | 144,579,232 / `4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a` | `archive.path`：显式目录项 `Swagbass/noises/` |
| `swirly-drums` | `swirly-drums--dbeb1ad04052da1b--2eac94138dcde268.v1.json`（2,889 / `72f4daf8198c73d2806cc98fbbe882163e1b24b05d521884b0af8c7b21343a90`） | 868,594,745 / `dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3` | `archive.extension`：首个拒绝项 `GUI/aria_info.xml`，`.xml` 不在现有 allowlist |
| `virtuosity-drums` | `virtuosity-drums--c6c5d0fe11a394e9--3a88edaa85a944ac.v1.json`（2,909 / `decec26c70ce7765355d1f929706cfdd70f2eb72bcbd360a9391e13e017130f3`） | 1,227,151,376 / `c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a` | `archive.extension`：首个拒绝项 `GUI/01-basic-kit.xml`，`.xml` 不在现有 allowlist |

六个 archive 合计 2,776,496,115 bytes。没有生成 root/license/sfizz/quality/ready pin，也没有重新解释显式目录项、XML 或其他扩展。

### 4.1 Retained full-size partial

`offline-cache/material-intake/quarantine/virtuosity-drums/c93a12af866a9e8e84b14e1469f3c26d.partial` 仍为 1,227,151,376 bytes：

- 它是非最终 `.partial`，不是 SHA-named archive；
- 本次未删除、未改写、未重命名、未复用、未提取；
- 它继续计入 quarantine 预算，不具有 proposal/registry/ready 含义。

当前隔离占用为 6 个正式 ZIP（2,776,496,115 bytes）+ 1 个 retained partial（1,227,151,376 bytes）= 4,003,647,491 bytes。

## 5. Windows quarantine marker 有界释放补充

50-thread 离线压力回归暴露 Windows reader handle 与 owner `unlink` 的 sharing race 后，按 `BATCH4A-acquisition-wave-01-repair-01-amendment-01-quarantine-lock-release.md` 做了最小修复：

- 创建 marker 的 handle 记录稳定 `(st_dev, st_ino)` 文件身份和本 invocation 的随机 exact payload；不以 path/size/mtime 代替所有权。
- 释放的每次尝试都重新 `lstat`，要求 canonical marker path 当前仍是普通、非 symlink/reparse/special 文件，身份、size、opened-handle identity 和 exact bytes 全部匹配；读取后再次 `lstat` 防止替换竞态。
- 仅 Windows sharing `PermissionError` 可以重试；cleanup deadline 固定 0.5 秒、poll 0.01 秒、最多 64 次，独立于网络 deadline。
- identity/type/size/payload 任一不匹配立即返回 typed `MATERIAL_WAVE01_LOCK_CLEANUP_FAILED`（field=`quarantine.lock_cleanup`）并保留当前 marker；foreign/stale/malformed marker 仍由原门禁 fail-closed，绝不后台清理。
- persistent sharing 到 deadline/attempt bound 时返回相同 typed error、保留 marker，不伪装成功。
- `unlink` 成功即为 exact-owned marker 的 commit point；不再二次检查或删除该 canonical path，避免误碰随后由 waiter 创建的新 marker。

确定性测试覆盖：真实 reader handle barrier、sharing 后 payload 再校验、同 identity/异 payload、同 payload/替换 identity、special file、symlink/reparse（权限不足时明确 skip）、persistent sharing 上限，以及 50 worker 同 source 20 轮进程外层硬时限。

压力结果：20/20 轮通过；每轮 50 个可审阅结果、恰好 1 次非幂等发布、1 archive、1 proposal、0 partial、0 遗留 budget marker；每轮外层 12 秒硬时限，最终复跑最长 3.343 秒。

## 6. 零准入与未改范围

- registry：18 sources，`enabled=0`、`acquired=0`、`ready=0`、pins=0；文件 40,874 bytes，SHA-256=`82af8c90e41b56fb16fc4ad4344133221ab0c95d041bbae52b08a65c83e8b977`，本任务零写入。
- vendor：本任务零新增/修改；当前含 hidden/ignored 内容的只读快照为 883 files / 100 directories，scoped diff 为空。
- 没有写入模型目录、音频、`outputs/**`、`evidence/**`、`BBBBILD_SOUND/**`；没有运行 worker、sfizz、FFmpeg、模型、GPU 或音频生成。
- 没有修改 manifest、两个 Wave schema、registry、通用 Batch 4A intake framework、Rust、桌面 UI、IPC/MCP。
- 真实 HTTP 请求为 0；测试只使用内存 fake transport 或 localhost-only fixture。

## 7. 最终规定验证

在最终实现和测试变更后执行：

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

- Python compileall：通过。
- Batch 4A Python：42 tests，39 passed、3 skipped、0 failed；三个 skip 的精确原因分别为：
  - `filesystem symlink privilege unavailable: OSError`
  - `directory symlink privilege unavailable: OSError`
  - `marker symlink privilege unavailable: OSError`
- Wave 01 Python：26 tests，25 passed、1 skipped、0 failed；skip 精确原因为 `lock symlink privilege unavailable: OSError`。
- Batch 4A Node/Ajv：4 passed；Wave 01 Node/Ajv：2 passed。
- workspace check：2 JavaScript manifests passed。
- 全仓 `npm.cmd test`：302 tests，301 passed、1 skipped、0 failed；skip 为 `P2-004 blocks symlink entries in directory ModelPack installs`，原因 `symlink creation is not available in this environment: EPERM`。
- scoped `git diff --check`：通过，无 whitespace error。
- 六份 proposal：Python schema + semantic validator + Node/Ajv 全部通过，数量精确为 6，状态全部 `blocked`。

## 8. 交接

请把本报告、修复代码、六份重新身份化 proposal 和测试交回执行原独立复验的同一 reviewer，按 Repair-01 与 lock Amendment-01 做只读复验。实现者明确不对该波次作 PASS、不批准素材、不提升 registry，也不把 schema/格式测试通过解释为许可、运行兼容性、角色、质量或听感结论。
