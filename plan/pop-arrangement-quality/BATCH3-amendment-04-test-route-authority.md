# Batch 3 Amendment-04：测试route authority不是production bypass

> 日期：2026-08-10  
> 原因：Amendment-03使当前公开Expert请求全部blocked，但Batch 1/2既有持久化、outbox、restart与并发测试仍必须保留accepted-path覆盖

## 1. 允许方式

既有accepted-path测试可以通过正常trusted-port依赖注入提供test authority：

- application module tests使用`#[cfg(test)]` helper；
- integration/MCP tests在测试composition内实现正式admission/resolver port；
- fake resolver必须返回完整、versioned、经production validator闭合的route assessment、dependency fingerprint和reference snapshot；
- 需要LM Ready正例时，fixture必须显式提供`test-only verified LM evidence`，不能靠路径名或默认值；
- 测试必须继续覆盖原有persistence/outbox/restart/CAS/50×8语义。

这是composition authority替身，不是请求绕过。

## 2. 禁止方式

不得新增：

- `bypass=true`、`skip_admission`、环境变量或全局开关；
- wire可传的ready/component/dependency snapshot；
- production constructor可选择test resolver的参数；
- 进程内request ID白名单；
- 删除accepted-path测试或全部改成blocked来维持测试通过。

Desktop/MCP production composition必须固定真实`ModelPackArrangementRouteResolver + ReferenceUsePolicy`或其最终等价实现。测试fixture不能进入production default、capability overview或发布配置。

## 3. 必测

- test authority的完整Ready assessment可继续走一个logical job；
- missing/unknown/malformed test assessment仍被production validator拒绝；
- production当前七profile Expert全部因LM unverified blocked，writer/persist/dispatcher=0；
- raw persisted record缺`execution_admission` fail-closed；
- IPC/MCP注入ready/evidence/snapshot/authority字段严格拒绝；
- source search证明production composition不引用test helper或fixture。

