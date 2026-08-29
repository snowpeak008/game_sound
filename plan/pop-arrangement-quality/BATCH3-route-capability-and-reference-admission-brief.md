# Batch 3 任务书：路线级能力、参考音频准入与启动前复验

> 状态：**已授权实施**；Batch 2 已于 2026-08-10 经同一独立 Reviewer 第二次复验 `PASS（P0=0/P1=0/P2=0）`。  
> 执行者：Codex 5.6 Terra（max）子 Agent。  
> 本批只建立 truthful route capability、参考准入和 worker 启动前复验；不实现七风格 arranger、不获取素材、不运行模型或音频。
>
> ModelPack组件证据的命名与推断边界另见 `BATCH3-amendment-01-modelpack-component-evidence.md`；该amendment是本任务书的强制组成部分。
>
> Batch 2 private submission中的`execution_admission`与pre-spawn live复验边界另见 `BATCH3-amendment-02-durable-execution-admission.md`，同样为强制组成部分。
>
> 当前Expert默认LM导致公开route fail-closed的阶段性结论另见 `BATCH3-amendment-03-current-expert-lm-default.md`；本批不得通过静默改默认或路径推断绕过。
>
> 既有accepted-path回归使用test authority的边界另见 `BATCH3-amendment-04-test-route-authority.md`；禁止新增production bypass。

## 1. 目标

把现有粗粒度 `musicReady` 拆成“某个具体请求所需的具体路线是否能够兑现”的后端权威判断，并在两个时间点使用同一 resolver：

1. facade 提交前：在 Expert Prompt Writer联网、ProjectDocument pending提交和dispatcher之前 fail-closed；
2. job 已排队、worker启动前：重新检查本地模型/组件/路线和参考资产，防止排队后目录、文件或权利状态变化。

同时实现本地 `ReferenceUsePolicy`：调用方只能引用 ProjectDocument已登记、hash/rights/质量 scope闭合且执行路线能兑现所声明继承范围的资产。当前 ACE `reference_audio` 是全局影响，不能把“降低 strength”冒充 `timbre_only` 隔离能力。

## 2. 非目标

- 不实现 `popular-music-arranger-v1`、section/layer渲染、base/stem/lego/complete/extract；
- 不启用现有五套 `support_layer_v1` 作为 guarded路线；
- 不获取、解压、准入或修改任何素材/模型/ModelPack；
- 不运行 ACE、sfizz、FFmpeg、GPU、模型或真实音频分析；
- 不修改 `outputs/**`、`evidence/**`、`offline-cache/**`、`workers/**`；
- 不实现自动编曲代理分析、人工最终听审或 source-quality-90 transition；
- 不开发总控客户端、不打包、不制作 RAR/安装包；
- 不用本机“目前能跑”硬编码所有用户/portable环境的 readiness。

## 3. 前置阅读与共享工作树

完整阅读：

1. 根规则、AI_README、memory INDEX、主计划；
2. Batch 0合同/ADR与Batch 1全部repair/独立PASS报告；
3. Batch 2任务书、最终实现报告和独立PASS报告；
4. model-runtime separation全部计划/任务/审查报告；
5. 当前 `model_runtime.rs`、`model_pack.rs`、runtime binding schema、generation engine/worker adapter；
6. Batch 1 `ReferenceUseAdmissionPort`、ProjectDocument asset schema、rights/material bridge合同；
7. desktop/MCP capability和model runtime projection。

先盘点完整 dirty tree。只修改本任务授权区域，不清理、回滚或覆盖用户与其他批次改动。发现 Batch 2 尚未PASS或生产入口仍绕行时立即停止，不得在Batch 3掩盖。

## 4. 允许与禁止修改范围

允许的最小范围：

- `crates/application`：versioned route DTO、resolver/admission ports、typed errors、reference policy；
- `crates/infrastructure`：基于现有 ModelPack inspector 的route resolver、ProjectDocument/rights/hash reference resolver、engine启动前adapter；
- `crates/domain`：仅在无法复用现有安全 asset accessor时增加受限只读访问器；
- `crates/ipc`、`crates/mcp-server`：route overview/capabilities只读投影和错误字段；
- `apps/desktop/src`：只读路线状态/阻断说明，不在前端做resolver；
- 相关 schema、fixture、Rust/JS tests与本批实现报告。

禁止：

- 修改真实 worker、模型、素材、vendor、audio runner或生成参数以“让测试通过”；
- 读取或改写 `outputs/double-channel/**` 的音频/证据；
- 用进程内 map、环境变量或 UI boolean充当route authority；
- 给旧 `musicReady` 增加特殊分支后继续绕过 resolver；
- 将计划存在、素材名字存在、LM存在或技术QA通过解释为arranger/guarded ready。

## 5. 路线能力权威合同

### 5.1 Route identity

新增本地versioned route contract。命名可按项目风格调整，但必须稳定、有限枚举，至少区分：

- ACE single-mix full-song candidate；
- popular-music arranger guarded full-song；
- section candidate；
- layer candidate。

base/stem、LM thinking、support layer、reference isolation是依赖/能力轴，不得混成一个全局music boolean。未知route ID、version或依赖字段严格拒绝。

每个只读 route state至少包含：

- `routeId`、`contractVersion`；
- `status=ready|blocked`；只有`ready`可admit；
- 允许的product mode、profile、quality policy、render scope、density profile；
- 必需ModelPack及组件角色、可选组件；
- `limitations[]`与`blockers[]`的稳定code、安全guidance；
- reference scope能力；
- 是否只产candidate、是否能声称guarded；
- 当前resolver版本/依赖fingerprint，不含凭据、绝对命令或可执行参数。

不得使用含糊的`degraded`自动放行；有限能力应为ready candidate route + 明确limitations，不能兑现请求则blocked。

### 5.2 请求级 assessment

`ArrangementRouteResolver`输入必须来自Batch 1已验证的内部execution projection，不能接收调用方传入的ready flag/model path/worker ID。输出要把请求与选中route闭合，至少包含：

- profile/policy/scope/density/target/vocal/advanced/LM/reference scope；
- resolved route ID/version；
- dependency fingerprint；
- candidate-only/guarded含义；
- typed blocker/limitation。

route ID/version/dependency requirement必须进入private internal submission与persistent fingerprint；调用方不得直接提供。旧记录缺字段fail-closed，不静默升级。

### 5.3 两阶段复验

同一resolver必须用于：

1. **pre-submit**：Batch 2 frozen顺序中的ModelPack检查后、Prompt Writer/持久化/dispatcher前；
2. **pre-spawn**：generation engine将要启动真实worker之前重新inspect ModelPack、组件和reference closure。

pre-spawn失败时：

- worker process spawn计数必须为0；
- job进入稳定failed状态并保留typed route/ModelPack blocker；
- 不伪造artifact、candidate SHA、quality pass或accepted receipt；
- restart重放不能因旧的ready snapshot绕过当前状态；
- readiness恢复后只能按既有durable retry策略继续同一logical job，不能创建重复job。

## 6. 冻结的当前能力矩阵

当前源码阶段必须如实报告：

| 请求 | 当前route结果 |
|---|---|
| Expert + candidate_only + full_song + balanced/minimal + reference none | 只有ACE single-mix所需ModelPack/组件实际通过inspection时可ready；产物仍是candidate |
| Expert candidate section/layer | blocked：尚无section/layer execution route |
| Expert guarded full-song | blocked：尚无可观测的完整角色/结构arranger闭包 |
| Simple/Advanced guarded full-song | blocked：同上 |
| 任意请求引用现有五support preset证明完整编曲 | blocked：support layer不能证明完整六角色 |
| 需要base/stem但本地只有turbo | blocked：不得从turbo/LM推断base/stem |
| LM thinking开启但所需LM未通过当前ModelPack component inspection | blocked |
| LM存在但请求guarded arranger | 仍blocked：LM不证明器乐角色/结构真实出现 |

本机已存在并曾成功使用`acestep-5Hz-lm-1.7B + acestep-v15-turbo`是可核验环境事实，不是portable默认值。旧memory中“LM缺失”不能覆盖当前inspection；同样，1.7B存在不能让base、stem、section/layer或guarded route ready。

七profile可在single-mix candidate route中表达风格意图，但这不代表七风格arranger已通过。capabilities文案必须区分“prompt/profile accepted”和“guarded arrangement verified”。

## 7. ReferenceUsePolicy

### 7.1 不信任调用方

`assetId`只能解析到当前ProjectDocument的真实asset。resolver必须从可信本地状态取得：

- asset kind、safe relative path、48 kHz frame metadata、media SHA-256；
- `rights_record_id`对应的可信rights记录；
- 来源/许可/用途限制；
- scope所需的人工review/质量证据；
- 当前文件identity/hash与ProjectDocument记录一致。

不得接受调用方自报rights、hash、review、absolute path或任意sidecar。rights resolver unavailable、record缺失、unknown license、hash不一致、路径逃逸/reparse/special file均fail-closed。

### 7.2 校验顺序与最小读取

冻结顺序：

```text
strict ReferenceUse shape
  -> ProjectDocument asset存在/唯一
  -> rights record与用途允许
  -> scope所需review evidence
  -> route确实能隔离/兑现scope
  -> safe project-root path resolution
  -> streaming media hash/identity复验
  -> 只读execution reference projection
```

前四步失败时不得打开或读取音频文件；尤其无权利/无review或route不支持时不能“先分析一下”。hash阶段只做bounded streaming bytes，不解码音频、不执行外部工具。

### 7.3 Scope矩阵

| scope | 必须证明 | 当前默认production行为 |
|---|---|---|
| `none` | `assetId=null` | 可继续，无文件读取 |
| `timbre_only` | rights/hash + route能隔离音色/空间 | 当前ACE全局reference不可隔离，blocked |
| `vocal_character` | 上述 + 明确人工同意 + 无真人模仿/克隆风险 + 可控路线 | trusted consent/anti-clone闭包未实现，blocked |
| `groove` | rights/hash + 节奏人工review通过 + route仅继承groove | review/隔离未闭合，blocked |
| `arrangement` | rights/hash + arrangement_density与structure_progression人工通过 | Batch 6前blocked |
| `full_acoustic` | 所有相关维度通过 + 用户明确同意 + route全局引用语义匹配 | Batch 6前blocked |

生产状态初始只允许`none`是正确结果。可以用可信fake resolver测试未来正路径，但不得把测试fixture接到production或将现有候选C标为通过。

### 7.4 双次reference复验

pre-submit admission后，pre-spawn必须重新验证asset仍存在、ProjectDocument mapping/rights ID/hash未变、路径仍在受控root且route仍支持scope。中途变化时worker spawn=0并产生typed失败。不得把已持久化的旧“admitted=true”当永久授权。

## 8. runtime overview、IPC、MCP与Desktop

### 8.1 Application/runtime overview

扩展或并列新增route overview，保持现有music/sfx pack状态彼此独立。单个route/pack IO错误不得让其他能力全部查询失败；错误只落到受影响route/pack，inventory root整体不可读才允许overview级错误。

`musicReady`如为兼容显示字段，只能表示基础music ModelPack状态，不能用于admit route。所有生成准入必须调用请求级resolver。

### 8.2 IPC/MCP

- IPC使用显式camelCase DTO/mapper，不污染application snake_case持久化；
- `ARRANGEMENT_ROUTE_UNAVAILABLE`保留Batch 2字段，并可增加`routeContractVersion/blockers/limitations`；字段来自typed error，不解析message；
- MCP `get_capabilities`返回每条route的真实状态和candidate/guarded区别；
- MCP submit不能传ready flag/dependency fingerprint/path；
- text JSON与structuredContent一致；
- SFX/runtime其他工具无回归。

### 8.3 Desktop

设置/音乐面板展示只读route状态与安全guidance。前端不访问文件系统、不计算readiness、不把`musicReady=true`改写为guarded可用。刷新使用epoch/unmount保护；错误时fail-closed但表单仍可编辑。

## 9. 稳定错误

至少提供：

- `ARRANGEMENT_ROUTE_UNAVAILABLE`：请求与当前路线不匹配；
- `REFERENCE_ASSET_NOT_FOUND`；
- `REFERENCE_RIGHTS_UNAVAILABLE`；
- `REFERENCE_SCOPE_NOT_APPROVED`；
- `REFERENCE_ROUTE_UNSUPPORTED`；
- `REFERENCE_INTEGRITY_MISMATCH`；
- `REFERENCE_PATH_UNSAFE`。

错误携带安全、bounded metadata：route/profile/policy/scope/referenceScope/assetId/guidance。不得包含本机绝对路径、signed URL、token、命令、原始provider响应或音频内容。

## 10. 测试矩阵

### 10.1 Route resolver

- 当前矩阵逐格正/反例；
- turbo、LM、base、stem、support-layer各能力不相互推断；
- LM 1.7B ready但guarded仍blocked；
- per-profile独立状态，未知profile/version fail-closed；
- pre-submit blocked时network/persist/dispatcher均0；
- queued后删除/篡改ModelPack component，pre-spawn worker=0；
- 恢复组件后的durable retry不重复logical job；
- overview局部IO错误不连坐另一route/SFX。

### 10.2 Reference policy

- none/null正例及none+asset、non-none+null反例；
- missing/duplicate asset、rights缺失/unknown/不允许用途；
- scope review缺失、错误candidate/hash/reviewer evidence；
- timbre_only在ACE global reference上blocked；
- arrangement/full acoustic在Batch 6前blocked；
- absolute/traversal/device/ADS/case/NFC/reparse/symlink/special file拒绝；
- metadata/rights/route失败时文件open/read计数0；
- hash exact/+1、文件替换、pre-submit后pre-spawn篡改；
- ProjectDocument与rights resolver restart一致、unknown extension保留。

### 10.3 Wire/UI

- route overview schema strict/unknown/max+1；
- IPC camelCase golden/error字段；
- MCP capabilities/submit strict且不能自报ready；
- Desktop loading/error/retry/乱序fail-closed；
- blocked guidance不宣称模型安装即可自动解决arranger缺失；
- Simple/Advanced/Expert当前门禁与Batch 2无回退；
- production desktop build通过。

## 11. 规定命令

至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-domain --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test -p timbre-mcp-server --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/domain crates/infrastructure crates/ipc crates/mcp-server apps/desktop schemas tests plan/pop-arrangement-quality
```

额外用系统temp构造portable/source-development ModelPack矩阵和reference project root；不得读取真实outputs或运行worker。列出所有skip/ignored与禁止区域审计。

## 12. 实施阶段与退出标准

### 阶段 A：合同与纯resolver

冻结DTO/schema/error/capability axes和当前矩阵；纯测试全部通过后再接production。

### 阶段 B：ModelPack与reference adapters

复用现有inspector/path/hash budgets，接入trusted rights/reference resolver；production保持非none reference blocked，除非真实证据链已经存在且本任务书允许。

### 阶段 C：双阶段composition

接入Batch 2 facade pre-submit与generation engine pre-spawn；验证restart/模型变化/asset变化。

### 阶段 D：只读wire/UI

更新overview/capabilities/status面板及完整回归。

只有以下全部成立才退出：

1. 所有音乐请求按具体route而非`musicReady`准入；
2. 当前只有实际闭合的Expert ACE full-song candidate可ready；
3. guarded/section/layer/base/stem/support-layer不存在能力借用；
4. queued后环境变化在worker spawn前阻断；
5. 所有non-none reference按scope/rights/hash/route fail-closed，当前ACE不冒充timbre-only；
6. ModelPack/reference失败不产生worker、伪artifact或质量成功；
7. IPC/MCP/Desktop如实显示route与candidate限制；
8. 全量离线测试/build/范围审计通过；
9. 实现者写报告后停止写入，由不同Terra/max reviewer独立验收且P0/P1/P2均为0。

Batch 3 PASS只证明路线与参考准入边界正确，不代表Batch 4B arranger、Batch 5代理分析或Batch 6人工最终状态已经完成。
