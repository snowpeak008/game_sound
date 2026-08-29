# Batch 4A 获取 Wave 01A Repair-02 实现报告

> 日期：2026-08-10
> 执行者：Wave 01A Repair-02 implementation lane
> 性质：关闭独立复验报告 02 的四项缺陷；不是素材准入、许可批准、运行兼容或质量 PASS
> 网络请求：0；未重新下载、未删除或复用 retained partial

## 1. 范围与前置复核

开始前完整读取了根规则、`AI_README.md`、最新 memory、主计划、Wave 01 原 brief、signed-URL Amendment-01、原实现报告、独立复验材料、Repair-01 brief、lock amendment、Repair-01 实现报告、独立复验报告 02、Repair-02 brief，以及现行代码、schema、manifest、六份 proposal 和测试。共享工作树在开始前已存在大量未提交/未跟踪修改；本次没有清理、覆盖或格式化无关内容。

本次写入范围只有：

- `tools/music/material_intake/acquisition_wave01.py`；
- `tools/music/material_intake/schema_contract.py`（最小补充 Draft 2020-12 `prefixItems`，使 Python validator 与 Ajv 都能冻结 chain 位置）；
- `schemas/music/material-acquisition-pin-proposal.v1.schema.json`；
- `tests/python/test_material_acquisition_wave01.py`；
- `tests/js/material-acquisition-wave01.test.mjs`；
- 本实现报告。

没有写入六份 proposal、Wave manifest、registry、`workers/instrument-render/vendor/**`、模型、音频、`outputs/**`、`evidence/**`、Rust、UI、IPC/MCP 或 `BBBBILD_SOUND/**`。

## 2. 四项独立复现：RED 到 green

在 production 修改前先固化独立复验报告 02 的四项复现。修正测试自身缺少 `stat` 导入后，正式 RED 输出为：

```text
RED_SUMMARY run=4 failures=4 errors=0
```

四项分别证明：

1. stable `github.com` final 伪造 `query_present=true` 可洗掉不同 hash；
2. path 验证结束后替换 marker，旧实现仍会 `Path.unlink` 删除 foreign replacement；
3. 注入恒定 monotonic 时，64×10 ms 结构下限实测约 0.672 秒；
4. `_stable_file_identity` 接受 `st_dev=0`。

修复后的同四项定向输出：

```text
GREEN_SUMMARY run=4 failures=0 errors=0 skipped=0
```

## 3. Signed release-asset URL 的单一冻结分类

### 3.1 当前 Wave 唯一合法证据结构

本地权威 classifier 只接受恰好两项：

```text
redirect_chain[0] = canonical stable github.com initial URL，query_present=false
redirect_chain[1] = strict ephemeral release-assets.githubusercontent.com URL，query_present=true
final_url         = redirect_chain[1]（逐字段相等）
```

signed final 必须同时满足：

- raw scheme/authority 精确小写 `https://release-assets.githubusercontent.com`；
- 无 userinfo、端口或 fragment；
- path 严格匹配 `/github-production-release-asset/{positive-decimal}/{lowercase-uuid}`；
- query 非空，但 query 原文继续零持久化；
- 不接受 `objects.githubusercontent.com`、`github-releases.githubusercontent.com` 或其他 fallback。

raw 网络边界在发起 signed-final 请求前执行同一冻结规则；大小写 host、`:443`、错误 prefix、非数字/零 ID、非小写 UUID、空 query、0/1/3 项 chain、额外 redirect 和 final/tail 不等均 fail-closed。若 GitHub 将来改变 redirect 结构，当前 Wave 会拒绝并要求另开计划。

### 3.2 Schema、semantic、writer 与 identity

proposal schema 将 stable initial 与 signed final 拆成两个严格定义，并用 `prefixItems` 冻结位置 0/1、`minItems=maxItems=2` 冻结长度。项目的离线 Python schema validator 最小增加标准 `prefixItems` 遍历，Node/Ajv 与 Python 对 reversed chain 都拒绝。

`_proposal_identity` 现在先调用完整 semantic validator；只有分类已证明为 `ephemeral_signed_release_asset` 后，才删除：

- `release.final_url.exact_url_sha256`；
- `release.redirect_chain[1].exact_url_sha256`。

stable initial hash 永不剥离。未通过 semantic 分类的 proposal 不会被静默归一化，也不会创建 proposal 目录。合法 signed final 仅 hash 轮换仍幂等；host/path/query/chain 变化则拒绝或冲突。

## 4. Windows marker 的同一 ownership handle 生命周期

### 4.1 创建与持有

Windows 正式分支使用一个极小、module-private 的 `ctypes` wrapper；只对调用方 quarantine root 下固定文件名 `.wave01-budget.lock` 操作，没有任意 URL/path/token/proxy 或新依赖入口。全部 Win32 函数均声明 `argtypes`/`restype`、检查返回值与 `GetLastError`，并在所有分支显式关闭 handle：

- `CreateFileW`；
- `GetFileInformationByHandle`；
- `SetFilePointerEx`；
- bounded `ReadFile` / `WriteFile`；
- `FlushFileBuffers`；
- `SetFileInformationByHandle(FileDispositionInfo)`；
- `CloseHandle`。

ownership handle 以 `CREATE_NEW`、`GENERIC_READ | GENERIC_WRITE | DELETE`、`FILE_SHARE_READ`、`FILE_FLAG_OPEN_REPARSE_POINT` 创建。第三方不能 delete/rename/replace owner 对象；合法 waiter 通过内部 native reader 以 read desired access 和 read/write/delete share 打开。创建 handle 从 exclusive create 成功开始，贯穿随机 payload 写入、flush、完整 protected body、cleanup verify 与 delete commit，期间不关闭或按 path 重新取得所有权。

volume serial 与 file index 均须为非布尔正整数；directory/reparse、size、identity 或 exact payload 不符均 typed fail-closed。`_stable_file_identity` 同步拒绝 device/inode 的 0、负数、布尔或缺失值。

### 4.2 Handle-bound compare-and-delete

cleanup 每次尝试都从同一个 ownership handle：

1. 重新读取 type、volume/file identity 与 size；
2. seek 到 0 并 bounded read exact random payload；
3. 再次验证 identity/size；
4. 在同一 handle 上提交 `SetFileInformationByHandle(FileDispositionInfo)`；
5. disposition 成功后关闭该 handle，不再检查或删除 canonical path。

Windows production cleanup 明确禁用 `Path.unlink`/`os.unlink` fallback。reviewer hook 在“验证完成、delete disposition 前”尝试 `os.replace`，操作被 OS 以 WinError 5/32 拒绝，foreign 文件保留；真实 disposition 只作用于 owner handle 指向的对象。body 期间 unlink/replace 同样被 OS 拒绝。非 Windows 仍保留明确标注为非等价的 path fallback，本报告不声称它具备 Windows compare-and-delete 的原子保证。

真实 native reader 可与 owner 同时存在；owner 提交 delete disposition 后，reader 关闭，path 完成删除，下一 waiter 可正常取得新锁。若测试 hook 持续返回真实 sharing error，owner 保留同一 handle 有界重试；deadline 耗尽返回 `MATERIAL_WAVE01_LOCK_CLEANUP_FAILED`，关闭 owner handle并保留 exact marker，不假装成功。body error 与 cleanup error 同时出现时保留原 body error，附加 typed cleanup note。

### 4.3 Delete-pending handoff

20×50 回归暴露了 Windows disposition 已提交、最后一个合法 reader 尚未关闭时，新 `CreateFileW`/reader 可能短暂返回 WinError 5。该状态只在固定 marker acquisition handoff 上以独立真实时钟短重试，硬上限 0.5 秒、poll 10 ms；持续 ACL denial 到期仍返回 `MATERIAL_WAVE01_QUARANTINE_UNSAFE`，不会被接受为 owner，也不会触发 path 删除。

## 5. 独立真实 cleanup hard bound

cleanup 使用模块加载时封闭保存的真实 `time.monotonic` 与 `time.sleep`，调用者传入的业务/fake monotonic 不参与 cleanup deadline。固定值为：

- deadline：0.5 秒；
- poll：10 ms；
- deadline/poll 推导值再由更小硬上限封顶：48 attempts。

每次 verify/delete API 前与 sleep 前都检查真实 remaining，sleep 不超过 remaining。定向 fake-clock 测试为 48 attempts、47 次 poll、虚拟 elapsed 0.47 秒；真实持续 sharing 诊断输出为：

```text
cleanup_code=MATERIAL_WAVE01_LOCK_CLEANUP_FAILED attempts=47 elapsed_seconds=0.500000 retained=True
```

调用者传入恒定 monotonic 的原 reviewer 复现也在 0.58 秒测试容差内 typed 退出，marker 保留。

## 6. 六份 proposal、archive 与 blocked 事实

本次没有重建 proposal，因为合法 signed-final hash 剥离语义未改变六份有效 proposal 的 identity；六个文件名、bytes 与 file SHA-256 和 Repair-01 报告逐项相同。实际重新流式计算六个 ZIP 的 bytes/SHA-256，均与 proposal 声明一致。

| source ID | proposal（bytes / file SHA-256） | archive（bytes / SHA-256） | blocked field |
|---|---|---|---|
| `dsmolken-double-bass` | 2,940 / `1ef58c0bcde6c75baae9e99781bb1fac81092fb7b78fa5e8dfed54b2c2837ebf` | 265,232,156 / `380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb` | `archive.path` |
| `emilyguitar` | 2,920 / `72882ca86669b110cf5b9170c2aa3cded01cf020b3548262c2e05123c6fb8862` | 103,484,350 / `ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb` | `archive.path` |
| `growlybass` | 2,910 / `3a960a59d7f18426f5f9805eee1ad5e3339e448b828ef0bb644ca05a24538bf6` | 167,454,256 / `b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc` | `archive.path` |
| `swagbass` | 2,890 / `a421a141aa2c5cff9cd732d613c7a01203841688dab15df63269eafc0ba5dfbc` | 144,579,232 / `4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a` | `archive.path` |
| `swirly-drums` | 2,889 / `72f4daf8198c73d2806cc98fbbe882163e1b24b05d521884b0af8c7b21343a90` | 868,594,745 / `dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3` | `archive.extension` |
| `virtuosity-drums` | 2,909 / `decec26c70ce7765355d1f929706cfdd70f2eb72bcbd360a9391e13e017130f3` | 1,227,151,376 / `c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a` | `archive.extension` |

六个 ZIP 合计 2,776,496,115 bytes。六份 proposal 均为 `status=blocked`、chain 长度恰好 2；没有放宽显式目录项、XML、FLAC 或任何 archive 扩展/结构门禁。

### 6.1 Retained full-size partial

`offline-cache/material-intake/quarantine/virtuosity-drums/c93a12af866a9e8e84b14e1469f3c26d.partial` 仍为 1,227,151,376 bytes。它继续明确标记为：

- 非最终 `.partial`，不是 SHA-named archive；
- 本次未删除、未改写、未重命名、未复用、未提取；
- 继续计入 quarantine 预算；
- 不具有 proposal、registry、license、runtime、quality 或 ready 含义。

## 7. 零准入与共享状态审计

- registry：18 sources，`enabled=0`、`acquired=0`、`ready=0`、pins=0；40,874 bytes，SHA-256=`82af8c90e41b56fb16fc4ad4344133221ab0c95d041bbae52b08a65c83e8b977`，与任务前基线完全相同；
- `workers/instrument-render/vendor/**`：只读快照仍为 883 files / 100 directories，本次零写入；
- 六份 proposal：文件 bytes/SHA-256 与 Repair-01 基线完全相同；
- retained partial：路径与 1,227,151,376 bytes 大小不变；
- 真实 HTTP 请求：0；测试只使用内存 fake transport 或 localhost-only fixture；
- 没有 registry promotion、vendor promotion、模型/音频执行、ready/pin 生成或许可/质量结论。

## 8. 最终验证矩阵

执行结果：

- `python -m compileall tools/music/material_intake`：通过；
- `python tools/music/material_intake/run_batch4a_tests.py`：42 tests，39 passed，3 skipped，0 failed；
- `python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"`：35/35 passed；
- Wave 01 20×50：20/20 轮通过，0 hang；每轮 50 个 reviewable 结果、1 archive、1 proposal、1 non-idempotent publish、0 partial、0 marker；最终最长轮次 2.485 秒，小于 12 秒外层硬时限；
- `node --test tests/js/material-intake-batch4a.test.mjs`：4/4 passed；
- `node --test tests/js/material-acquisition-wave01.test.mjs`：2/2 passed；
- `npm.cmd run check:workspace`：PASS 2 manifests；
- scoped `git diff --check`：通过（报告写入后再次执行）；
- 六份 proposal：Python schema + semantic validator + Node/Ajv 全部通过，全部 blocked。

Batch 4A 的 3 个 skip 均为环境没有 symlink privilege：

- `filesystem symlink privilege unavailable: OSError`；
- `directory symlink privilege unavailable: OSError`；
- `marker symlink privilege unavailable: OSError`。

### 8.1 全仓 `npm.cmd test` 的共享中间失败

按任务书执行了全仓命令，结果稳定为 302 tests、299 passed、1 skipped、2 failed。唯一 skip 是既有 ModelPack symlink 权限：`symlink creation is not available in this environment: EPERM`。

两项失败均位于共享脏树的 `tests/js/pop-arrangement-contracts-batch0.test.mjs`：

1. `Batch 1 arrangement extension schema freezes record/outbox shape and planned-only quality`；
2. `ProjectDocument resolves the exact strict arrangement extension schema`。

精确原因是该并发 lane 的旧 `internal_submission.description` fixture 与当前 arrangement extension schema 已要求的 `prompt`、`duration_frames`、`product_mode`、`style_profile_id`、`quality_policy`、`render_scope`、`density_profile_id`、`vocal_performance`、`advanced_controls`、`section_arrangement_plan`、`expert_draft_fingerprint_sha256`、`orchestration_context` 不同步。它不涉及本任务的 Wave 01 source、pin proposal schema、URL classifier、Windows lock 或测试；按共享脏树和授权范围规则，本任务没有修改该 fixture/schema。根协调者将等待对应并发 lane 恢复后，让同一 reviewer 在第三审重跑全量。

## 9. 交接

本实现者不自判 PASS，不批准六项素材，不改变其 blocked 状态。请把本报告与上述受限实现交给执行前两次复验的同一独立 reviewer 做第三次只读复验；复验应重点重跑 fake-query laundering、strict URL matrix、replacement hook、native reader、persistent sharing、fake clock、device/file identity、20×50 与届时已恢复的全仓测试。
