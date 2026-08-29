# Batch 3 Amendment-03：当前Expert默认LM与公开route状态

> 日期：2026-08-10  
> 触发：Batch 2冻结的Expert request不接受`advanced_controls`，而七profile本地render defaults全部为`lm_thinking=true`；现行ModelPack binding又不能证明LM组件

## 1. 当前结论

Batch 3不修改Batch 2公开request DTO、Expert defaults或fingerprint语义，也不把`lm_thinking`静默改为false。

因此在当前可信组件证据下：

- 所有合法公开Expert full-song candidate请求都会投影`lm_thinking=true`；
- LM组件没有显式可信metadata；
- 请求级resolver必须以稳定`LM component unverified` blocker fail-closed；
- Prompt Writer、ProjectDocument CAS、dispatcher和worker均不得因此发生；
- 当前公开route/capability不能显示ready。

这是有意的安全中间状态，不是从历史“LM缺失”推断。即使本机曾成功使用1.7B LM，也不能替代portable、hash-bound component authority。

## 2. Generic runtime与公开可调用性必须分开

纯resolver可以保留`lm_thinking=false + AceSingleMixRuntime`的Ready正例，证明generic ACE candidate substrate的合同；该分支只用于内部/未来受控投影，不能由当前IPC/MCP/UI构造，也不能宣传为当前用户可调用ready。

overview可以分别表达：

- generic ACE single-mix substrate是否通过inspection；
- 当前公开Expert request是否因LM component未验证而blocked。

不得把基础`musicReady=true`、generic substrate ready或本机模型目录存在映射为public route ready。

## 3. 恢复公开可用性的后续门槛

后续只能通过单独计划中的一种方式恢复：

1. 新增可信、versioned、hash-bound ModelPack component metadata，明确证明对应LM payload和runtime兼容；或
2. 经用户明确产品决策，破坏性修改Expert公开控制/default，使用户可以选择不需要LM的execution plan，并重新冻结schema/fingerprint/UI/MCP。

Batch 3不授权这两项，不得用目录名、pack ID、fixture、source-development hardcode或历史运行结果代替。

## 4. 必测

- 七profile的当前公开Expert request全部因LM unverified blocked；
- blocked发生在Prompt Writer/persist/dispatcher前，计数均0；
- IPC/MCP不能注入`advancedControls`或内部`lm_thinking=false`；
- generic internal Ready分支不会被capability误报为public ready；
- overview明确generic substrate与public route的差异；
- source-development/portable结果都来自同一component authority，不能以本机路径特判。

