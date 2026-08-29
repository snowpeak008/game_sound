# Batch 4A Intake Framework 返修 02 任务书

> 执行者：原 Batch 4A intake 实现子 Agent（Codex 5.6 Terra，max）。
> 依据：`BATCH4A-intake-independent-review-02-report.md`。
> 本轮只关闭 P0=1、P2=2；首轮已关闭的边界必须全部保留。

## 1. 范围与红线

允许范围仍为 material schemas、`tools/music/material_intake/**`、intake docs/registry、自制 fixtures、对应 Python/Node tests。禁止联网、下载、写真实 vendor、运行模型/sfizz/audio、修改 worker/engine/UI/MCP/model/outputs/evidence，也不得把候选标为 ready。

开始前重读原 framework brief、Repair-01 brief、两轮独立报告与当前实现。共享树很脏，只改授权文件。

## 2. P0：停止自动递归删除

### 2.1 冻结取舍

在纯 Python/Windows 环境中，路径级 `lstat/marker/tree check -> shutil.rmtree(path)` 不能证明校验对象与删除对象始终相同。本版本选择 fail-safe：

- production recovery 不自动删除任何 staging；
- error、cancel、timeout、idempotent-existing-target 路径也不调用 `shutil.rmtree`、`rmdir` 或其他递归/树删除；
- 保留自有 marker、diagnostic 与相对目录名，返回/记录 `cleanup_required` 或 `retained_owned`；
- foreign/malformed/unknown 继续 `retained_unknown`，不得把它们误报为 owned；
- promotion 仍可把新 staging 原子 rename 为最终 target；这不是 cleanup；
- 不允许用“再检查一次”或随机 rename 后继续按路径递归删除冒充对象绑定；
- README 明确：后续只有经过独立评审的 native handle/file-ID 删除实现，才能恢复自动 cleanup。

不得为了保持旧测试的 `removed=1` 而保留任何生产 `shutil.rmtree`。测试 `TemporaryDirectory` 自身退出时的测试框架清理不属于生产工具，但 production module 静态审计必须无递归删除路径。

### 2.2 状态与测试

建议 recovery 返回：

```json
{
  "removed": [],
  "retained_owned": ["..."],
  "retained_unknown": ["..."]
}
```

具体字段可调整，但必须可区分且不泄露绝对路径。

测试：

- exact-owned、foreign owner、wrong schema、extra/missing key、name/nonce mismatch、link/reparse 全部仍存在；
- exact-owned 被列为 retained-owned，foreign/malformed 为 retained-unknown；
- invalid archive、cancel、timeout、reader failure、artifact validation failure、existing exact retry 均不递归删除，不 promote 半成品；
- production source 静态拒绝 `shutil.rmtree`/`os.removedirs`/递归 delete helper；
- 50 并发仍只有一个 promote、49 exact idempotent；允许留下 marker-owned retained staging，测试临时根最终由测试 harness 自己回收，不把此行为写成 production cleanup。

## 3. P2.1：可执行的 core hard deadline

### 3.1 阻塞 reader 隔离

生产 core 不能直接在主流程调用一个可能无限阻塞的 iterator。使用标准库实现有界隔离，例如：

- 一个 daemon reader thread 只负责从 adapter 取 chunk，并写入 `Queue(maxsize=1)`；
- 主流程用剩余 deadline 做 `queue.get(timeout=remaining)`；到期立即设置 cancel event、返回稳定 timeout，且不会进入 inspection/promotion；
- reader 的 queue put 也必须有 timeout/cancel，主流程退出后不能无限堆积内存；
- reader 不接触 vendor/staging 文件，只传 bounded bytes/EOF/error；即使 adapter 不合作，最多留下一个不持有项目文件资源的 daemon，不阻止进程退出；
- adapter port 仍必须接收 absolute deadline/cancel，并要求真实 I/O 自身配置 connect/read timeout；本批没有真实网络 adapter，不能声称已验证网络取消。

如实现者选择其他标准库方案，必须证明任意测试 adapter 在取下一 chunk 时不返回，core 仍在短测试 deadline 内返回、无 promotion、无递归 cleanup、进程可结束。不得新增 subprocess/shell/network dependency。

### 3.2 Deadline/cancel 贯穿后处理

把 mandatory abort context 传入并在有界频率检查：

- ZIP entry inspection/extraction；
- include/SFZ token与引用遍历；
- 所有 WAV/RF64 chunk scan；
- 每个文件/每个 hash chunk；
- license/NOTICE/rights closure；
- artifact serialization/write 前后；
- existing-target verification；
- atomic promotion **之前立即再检查一次**。

任何 deadline/cancel：稳定错误、无 target promote、staging retained-owned。单个不可中断的原子 filesystem call 可完成，但其前后必须检查，且不得随后 promote。

### 3.3 测试

- adapter 在 next/read 阶段不返回：core 于短 deadline 内返回；
- queue满/reader error/callback error/cancel；
- deadline 在 SFZ、WAV scan、hash closure、artifact write 前与 promotion 前分别触发；
- exact byte/+1、empty/oversized chunk、普通快速路径继续通过；
- 无非 daemon 残留线程阻止测试进程结束；测试不使用长 sleep。

## 4. P2.2：真实 ProjectDocument rights bridge

- schema/document/test 的字段统一为 `project_document.rights_record_id`；删除自造 `rights_id`；
- `asset_id` 与 `rights_record_id` 均为稳定 UUIDv5，分别由冻结 namespace + canonical material hash 输入派生；
- material 部分继续保存 `material.rights_record_id`（`material-rights-...`）与 `rights_record_sha256`，两层身份不可互换；
- 文档明确 mapping 目标是 `ProjectDocument.assets[asset_id].rights_record_id`；本批仍不实际写 ProjectDocument；
- Node/Ajv 组合测试构造完整最小 ProjectDocument asset：bridge UUID 填入 `asset_id/rights_record_id`，media/frame/path等其他字段合法，真实 project schema必须接受；
- 将 material ID 填入 project UUID、将 asset UUID/rights UUID互换、hash/UUID derivation tamper 都拒绝；
- Python schema validator 与 Ajv 对 bridge min/max/unknown/UUIDv5 条件一致。

## 5. 必跑验证

```powershell
python -m compileall tools/music/material_intake
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_intake_batch4a.py"
node --test tests/js/material-intake-batch4a.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- schemas/music tools/music/material_intake workers/instrument-render/intake workers/instrument-render/tests tests/python tests/js plan/pop-arrangement-quality
```

另运行短时、无网络的 blocking-reader 与 post-processing deadline 定向测试，以及 50 并发同 source。报告测试数、pass/fail/skip；Windows symlink 无权限可如实 skip，但 ZIP link metadata 不可 skip。

## 6. 完成报告

逐项说明 P0 cleanup、P2 deadline、P2 bridge 的旧行为与新结果；列出生产 module 无递归删除证据、阻塞 reader 实际耗时上限、真实 ProjectDocument Ajv 组合结果、全量命令与 skip。再次明确 18 sources、0 acquired、0 ready，且真实下载/兼容/render/人工听审均未发生。完成后交回同一 reviewer，不自判最终 PASS。
