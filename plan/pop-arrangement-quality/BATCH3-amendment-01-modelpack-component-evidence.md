# Batch 3 Amendment-01：ModelPack组件证据与ACE single-mix命名边界

> 日期：2026-08-10  
> 适用：`BATCH3-route-capability-and-reference-admission-brief.md`  
> 原因：现行 ModelPack/runtime binding 只证明 engine/task/runtime/model root，不含 turbo、LM、base、stem 或 support-layer 的语义组件字段

## 1. 冻结事实

现行可信 inspection 可以证明：

- pack identity/version/hash与任务声明；
- `engine=acestep-1.5`；
- `music-generation` task；
- worker/runtime/application version闭包；
- declared、hashed且safe的worker entrypoint、runtime/source root和model root。

它不能仅凭model root目录名、文件名、历史运行记录或本机存在情况证明：

- turbo model variant；
- base model；
- 1.7B LM或任何LM variant；
- stem/section/layer组件；
- instrument/support-layer素材或完整arranger。

## 2. Route resolver规则

允许把第一组已验证事实命名为窄义的 `AceSingleMixRuntime`（最终枚举名可按Rust风格），不得命名为`AceSingleMixTurbo`或把它投影成`turbo=true`。

ACE full-song candidate route只有在其真实adapter合同只依赖generic ACE model root时，才可使用`AceSingleMixRuntime`作为必需closure并标记ready；同时必须在limitations中明确：

- model variant未由当前binding证明；
- 不证明turbo/base/stem/LM；
- 只产single-mix candidate，不证明guarded arrangement。

如果现行execution adapter实际硬依赖turbo variant而非generic ACE root，则该route必须blocked，错误说明缺少可信component metadata；不能通过路径或fixture猜测来制造ready。

组件轴至少应区分`verified`与`unverified/unavailable`。未知不能当present；absence和unverified如内部枚举不同，应在wire guidance中保持安全且bounded。任何`LM thinking=true`请求在LM没有显式可信metadata时必须blocked；LM本机曾成功使用只是环境历史，不是portable authority。

## 3. Schema与未来兼容

本批不得为了让测试出现ready而破坏性修改ModelPack v1并伪造现有pack组件声明。可以定义versioned application route/component evidence接口，为未来ModelPack新版本预留typed输入；production当前只投影inspection实际能够证明的事实。

未来若新增ModelPack component schema，必须单独冻结：component ID/version、payload role/hash/path绑定、互斥variant、runtime adapter兼容、旧pack fail-closed迁移及独立审查。本amendment不授权该扩展。

## 4. Fingerprint与两阶段复验

pre-submit与pre-spawn必须使用同一component evidence语义。dependency fingerprint只能包含实际verified事实及明确的unverified axes，不能包含目录猜测。排队后pack identity、binding、runtime/model root hash或component evidence变化时，pre-spawn必须阻止worker；旧ready snapshot不能绕过。

## 5. 必测

- generic ACE engine/task/root可证明`AceSingleMixRuntime`，但turbo/base/stem/LM/support均非verified；
- model/root路径含`turbo`、`base`、`1.7B`字样不会改变组件状态；
-历史“曾成功运行”或source-development默认值不会改变portable readiness；
- LM thinking在LM unverified时blocked，Prompt Writer/persist/dispatcher均0；
- guarded/section/layer仍blocked；
- capability overview不把generic single-mix文案写成turbo或arranger ready；
- pre-submit/pre-spawn fingerprint和blocker一致，环境变化worker spawn=0。

