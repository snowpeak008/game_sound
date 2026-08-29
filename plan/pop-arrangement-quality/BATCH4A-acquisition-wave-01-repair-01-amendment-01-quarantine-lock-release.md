# Batch 4A Wave 01A Repair-01 Amendment 01：并发 quarantine marker 的有界释放

> 日期：2026-08-10  
> 触发：原实现者在重复 50-thread 离线压力回归中发现 Windows marker read/unlink 竞态。  
> 关系：这是 Repair-01 的受限可靠性补充；不改变素材准入、archive 安全门禁或网络范围。

## 1. 已确认现象

当前 global quarantine budget lock 使用 `O_CREAT|O_EXCL` 创建带随机 token 的 module-owned marker。waiter 会短暂读取 marker 判断其是否完整；owner 在 `finally` 中验证 exact payload 后 `unlink`。

Windows 上，waiter 的短暂 read handle 偶尔会令 owner 的 `unlink` 返回 sharing error。当前实现吞掉该错误并永久保留完整 marker；全部 waiter 随后把它当成仍在持有的锁继续等待，导致重复 50-thread 测试极少数长时间卡住，并可能让未来 acquisition 一直 fail-closed。

该问题不是来源身份 P1，也不得通过删除 unknown/foreign marker来“解决”；但已知并发挂起不能随 Repair-01 一起放行。

## 2. 授权的最小修复

只允许修改：

- `tools/music/material_intake/acquisition_wave01.py` 的本模块 quarantine marker创建/释放 helper；
- `tests/python/test_material_acquisition_wave01.py` 的定向并发/清理测试；
- Repair-01 实现报告。

其余范围继续受 `BATCH4A-acquisition-wave-01-repair-01-brief.md` 约束。

## 3. 冻结语义

1. 创建 marker 时记录当前 invocation 的随机 payload，并从创建 handle记录稳定文件身份（至少 device/file identity；不能只记录path、size或mtime）。
2. 释放时只处理同时满足下列条件的文件：
   - canonical module-owned lock path；
   - 普通、非 symlink/reparse/special文件；
   - 当前身份等于创建 handle记录的身份；
   - size与bytes逐字等于本 invocation 的随机payload。
3. 任一身份、类型、size或payload不一致：立即保留并 fail-closed，绝不删除或“修复”。
4. 对 Windows sharing violation/`PermissionError` 允许短小、固定上限的 unlink retry；每次重试都重新校验文件身份和exact payload，不能只在第一次检查。
5. retry必须有独立、明确且很短的 cleanup deadline与poll上限；不得无限等待，也不得复用300秒网络deadline制造长挂起。
6. reader释放后，owner应在deadline内删除自己的exact marker；若deadline耗尽，调用不得假装完整成功，必须返回稳定typed清理错误并保留marker。
7. 下一调用者仍不得自动删除上一调用留下的complete/stale/foreign marker；无当前invocation身份与payload证明即保留。
8. 不改global budget计算、archive publish commit point、partial保留、proposal identity或registry状态。

## 4. 必测

- 使用barrier让一个waiter实际保持marker read handle，owner进入release；waiter关闭后owner在有界时间内删除exact-owned marker；
- identity相同但payload不同、payload相同但identity不同、symlink/reparse/special、marker被替换：全部保留且不误删；
- sharing error持续到cleanup deadline：在严格上限内返回typed error，无无限等待，marker保留；
- 50-thread同source测试重复至少20轮，每轮设置外层完成时限；0 hang、恰好1 archive、1 proposal、1非幂等发布、0 partial、0遗留budget marker；
- malformed/foreign/stale marker原fail-closed测试继续通过；
- 完整Repair-01规定命令继续通过，真实网络请求仍为0。

## 5. 退出标准

修复不得靠放宽marker所有权判断、后台删除、递归清理、延长总体等待或减少并发掩盖问题。实现者在报告中单列压力轮数、最长耗时、cleanup deadline、typed error与所有保留/删除分支；最终仍交同一独立reviewer复验。

