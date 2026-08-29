# Batch 4A Intake Framework 独立审查 03 报告

> 结论：**FAIL — P0=0，P1=1，P2=1**。

Repair-02 的无递归删除、阻塞 reader、后处理 abort 和真实 ProjectDocument rights bridge 均成立；首轮七项无回归。剩余：

## P1：原子 promotion 后仍可改报取消/超时

实现紧邻 `os.rename` 前检查 abort，rename 完成后又检查一次。如果 cancel/deadline 在 commit 附近被观察，调用方会收到错误，但目标目录已经存在。

修复：原子 rename 是不可回退 commit point。保留 rename 前检查；rename 成功后不得再抛本次 cancel/timeout，必须返回 `promoted=true`。提交后观察到的取消只能作为成功结果附加信息，不能改变结果。

## P2：5ms reader 测试依赖线程调度顺序

正式 runner 一次出现 40 tests / 1 failure / 3 skips：测试断言后台 reader 必须已经写入 `received_deadline`，但主线程可在 reader 获得调度前先超时。直接 discovery 随后通过，说明 gate 非确定。

修复：把 adapter 参数传递与 deadline 及时返回拆成两个测试；参数测试用事件握手及宽裕 deadline，超时测试不假设 reader 一定先运行。

其余命令：compileall、discovery 40、Node 4、workspace、npm 297/1 skip、diff 均通过；registry 仍 18 sources / 0 acquired / 0 ready / 0 pins。
