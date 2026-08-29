# Batch 4A Intake Framework 返修 03 任务书

> 执行者：原 Batch 4A intake 实现子 Agent（Codex 5.6 Terra，max）。
> 本轮只修一个 commit-point P1 与一个测试调度 P2；完成后交同一 reviewer。

## 1. 原子 commit 语义

- `os.rename(staging, destination)` 之前保留紧邻的 mandatory abort 检查；
- rename 成功即为 commit point；此后本次调用不再执行可能把结果改成 cancel/timeout 的 abort check；
- rename 后代码只构造确定性成功结果并尽快让 caller 清除本地 staging ownership；
- 若需要 `cancel_observed_after_commit`，只能是成功结果中非阻断 metadata；首版可以不提供；
- destination 已存在的 exact-idempotent 分支没有新 commit，可继续在验证阶段响应 cancel/deadline，但不得修改 existing target；
- 添加定向测试：在 rename commit hook/紧邻时设置 cancel 或使 deadline 到达，结果仍 `promoted=true`，target完整且只有一个；rename 前 cancel仍 timeout/cancel且无target。

不得通过删除/回滚 target 修复；production 仍无递归删除。

## 2. 确定性 deadline tests

- 将“adapter 收到绝对 deadline 与 tool-owned Event”测试设为宽裕 deadline，并用 `threading.Event` 明确等待 reader 已进入；
- 将“阻塞 reader 在 core deadline 返回”作为独立测试，只断言耗时上限、稳定错误、无target、owned staging retained、reader daemon；不断言 reader 必然先运行；
- 5ms 级测试不得依赖 OS 调度；使用合理短时上限与充足容差，不引入长 sleep；
- 正式 runner 连续至少 20 次 0 failure；记录总耗时与 skip，不得只单跑一次。

## 3. 保留回归与验证

不得改回：无递归删除、owned/unknown 分类、bounded daemon queue、post-processing abort、strict material schemas、legal hash/NOTICE/SFZ/WAV、真实 rights_record_id bridge、0 acquired/ready。

必跑：

```powershell
python -m compileall tools/music/material_intake
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_intake_batch4a.py"
node --test tests/js/material-intake-batch4a.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- schemas/music tools/music/material_intake workers/instrument-render/intake workers/instrument-render/tests tests/python tests/js plan/pop-arrangement-quality
```

另外连续运行正式 Python runner 20 次。完成报告列 P1/P2 旧复现的新结果、20 次统计、全部命令、skip 和禁止区域。仍不得联网、下载、写真实 vendor、运行模型/音频或标 ready。
