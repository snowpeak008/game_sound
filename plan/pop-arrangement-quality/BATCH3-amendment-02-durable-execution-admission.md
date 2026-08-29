# Batch 3 Amendment-02：private execution admission与pre-spawn live复验

> 日期：2026-08-10  
> 适用：Batch 2 private music-arrangement submission之上的 Batch 3增量  
> 性质：按原任务书 §5.2/§5.3授权的破坏性private schema扩展；不新增公开请求字段

## 1. 持久化对象

在private `InternalMusicSubmissionV1`/raw envelope中新增required、versioned `execution_admission`（命名可按Rust风格），至少闭合：

- route requirement与initial assessment的contract/resolver version；
- resolved route ID及candidate/guarded含义；
- dependency fingerprint和实际verified/unverified component axes；
- reference scope、asset identity、rights/hash/review snapshot；`none`也必须有canonical snapshot；
- ProjectDocument/reference mapping的可比较identity/revision；
- bounded blockers/limitations只在必要时持久化，不含凭据或本机绝对路径。

它是“当时请求和证据的不可变闭包”，不是永久可信的`ready=true`。不得持久化调用方ready flag、绝对路径、worker命令、token、provider响应或音频内容。

该对象及其版本/route/reference事实必须进入request/internal/submission/persistent fingerprint与raw rehydrate validation。旧record缺字段、unknown字段、hash/snapshot不一致全部fail-closed，不静默升级。公开IPC/MCP request不能提供或覆盖此对象。

## 2. Pre-submit与pre-spawn

pre-submit在Prompt Writer、ProjectDocument CAS和dispatcher之前，以live trusted route/reference resolver生成initial snapshot。

pre-spawn不得只比较旧snapshot或读取`admitted=true`。它必须：

1. 由内部submission ID读取并严格验证private record；
2. 使用同一resolver语义重新inspect当前ModelPack/runtime component；
3. 对non-none reference重新读取ProjectDocument mapping、rights/review、safe path identity和streaming hash；
4. 将live assessment与持久化route requirement/reference identity闭合；
5. 只有当前仍ready且无identity/integrity变化才允许真实worker spawn。

reference `none`不得打开文件。rights/scope/route在前面失败时不得提前读取音频。绝对路径只在trusted adapter内短暂解析，不进入persistent/wire/error。

## 3. 失败与恢复

pre-spawn失败时：

- worker process spawn计数为0；
- Job进入稳定typed failed状态，保留安全route/reference blocker；
- 不伪造artifact、candidate hash、quality pass或新accepted receipt；
- restart不能用旧ready snapshot绕过；
- 环境恢复后只按既有durable retry/recovery继续同一submission/candidate/logical job，不创建第二job。

Batch 1 outbox的dispatcher accepted只表示任务已由GenerationService接收，不表示worker已通过pre-spawn或产生质量成功。

## 4. 实现seam

可以让dispatcher以内部submission ID/opaque validated admission handle把复验能力交给GenerationService，但不得：

- 让engine接收调用方路径/ready bool；
- 建立进程内request→admission map作为authority；
- 复制第二份ProjectDocument或route事实源；
- 在worker已经spawn后才检查ModelPack/reference；
- 绕过现有单logical job/outbox recovery。

## 5. 必测

- private schema正例及missing/unknown/version/hash/reference mismatch反例；
- IPC/MCP注入`executionAdmission`严格拒绝；
- pre-submit route/reference blocked时writer/persist/dispatcher均0；
- enqueue后删除/篡改ModelPack binding/component，pre-spawn worker=0；
- enqueue后asset mapping/rights/hash/path identity变化，worker=0；
- reference none全链file open/read=0；
- restart后旧ready snapshot不能放行；
- 环境恢复沿同submission/candidate/job恢复且无重复dispatch/spawn；
- typed error不泄露绝对路径或内部snapshot。

