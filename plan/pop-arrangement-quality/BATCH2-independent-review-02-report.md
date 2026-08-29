# Batch 2 Repair-01：第二次独立复验报告

> 日期：2026-08-10  
> Reviewer：与实现者不同、且执行第一次审查的 Codex 5.6 Terra（max）子 Agent  
> 性质：只读 production-composition 复验；未修改仓库  
> 最终裁决：**PASS（P0=0，P1=0，P2=0）**

## 1. 裁决

第一次独立审查的两项 P1 和一项 P2 均已关闭，未发现新的阻断问题。Batch 2 的破坏性 v2 入口、durable provider provenance、vocal execution closure、object-only typed error、route fail-closed 与 MCP 并发边界可以进入 Batch 3 前置基线。

本 PASS 不表示 guarded arranger、section/layer、base/stem、reference isolation、代理质量分析或人工最终听审已经实现；这些仍由后续批次负责。

## 2. Vocal execution closure

独立 production-composition harness 验证：

- Prompt Writer 返回 `lyrics=null`、空串、纯空白或 `[Instrumental]` 时，vocal请求统一返回 `ARRANGEMENT_PLAN_INVALID`，`field=lyrics`；
- 每个拒绝案例的 ProjectDocument bytes/revision、candidate/outbox、ledger/job、dispatcher、engine均为0；
- 同request ID在writer修正后可正常accepted并形成一个candidate，证明失败前没有持久化毒身份；
- 四类raw poison record均在load时报`PROJECT_DOCUMENT_PERSISTENCE_FAILED`，0 dispatch且不自动改写；
- instrumental的durable lyrics仍为null，legacy sentinel只存在于最终adapter投影。

实现保持双重防线：Prompt Writer文本回写后先校验，Batch 1 durable submission入口再次校验，raw rehydrate再验证persisted execution facts。

## 3. Resolved provider成为durable provenance

独立重放确认：

- 首次caller `providerId=None`时，实际canonical provider ID进入private internal/raw/execution projection、request/submission/persistent fingerprint和load validation；
- 完全相同draft分别解析writer-a/writer-b会持久化不同resolved ID并得到不同expert draft fingerprint；
- accepted后默认a→b，caller None replay不增加provider lookup、writer或dispatcher，继续使用writer-a record；
- pending后重启并切换默认，仍恢复stored writer-a、同candidate/logical attempt；
- 显式writer-a→writer-b在lookup/network/writer/dispatcher前稳定conflict；
- missing/mutated/unpaired/unknown private provider facts全部raw load fail-closed；
- IPC/MCP不能注入或读取`resolvedPromptProviderId`。

并发首次同ID/None的补测允许两个远端writer调用；即使两者返回不同文本，也只有一个accepted、一个conflict、一个durable binding、一次dispatcher ensure和一个logical job。现冻结合同没有承诺first-flight single-flight，因此这只是外部调用成本限制，不列P finding；后续如要消除成本，应另开明确计划，不能借本批改写durable语义。

## 4. Desktop object-only error trust

前端已删除message/string JSON typed parser。独立Node矩阵确认：

- 合法plain object保留bounded code/pack/capability/guidance/profile/route/policy/scope；
- JSON string、`Error(JSON string)`、普通string/Error、array/null、unknown field/enum全部降级为generic bounded `IPC_ERROR`；
- 非可信文本不能伪造ModelPack或route typed context；
- 正常Tauri object error路径继续工作。

## 5. 入口、压力与完整回归

- Production Tauri仅注册四个v2 music command；旧入口只在负例/test seam；
- Production MCP不广告旧工具，旧名实际调用为`MCP_TOOL_NOT_FOUND`；
- 四类blocked route均writer/dispatcher/candidate=0，本地preview返回8 sections且无持久化/网络；
- MCP accepted-path 50×8共400 calls收敛为一个logical job并清理自有temp；
- 实际production MCP binary 50×8共400请求全部`MODELPACK_NOT_INSTALLED`，candidate/jobs=0；
- Rust fmt/check、各crate与workspace全量、29项Repair JS、workspace check、307项npm、desktop production build和scoped diff全部通过。

精确例外：

- Rust唯一ignored为需要idle NVIDIA与本地SA3 runtime的真实WAV GPU E2E，按禁令未运行；
- npm唯一skip为Windows环境`EPERM`无法创建symlink；
- 未联网，未运行GPU/模型/ACE/sfizz/FFmpeg或真实音频。

Reviewer复用了第一次审查已披露的系统temp根，没有新增仓库temp。该temp根此前的受控递归清理被执行策略拦截，仍保留；未绕过策略。

## 6. 后续门槛

Batch 2 现可标记独立验收PASS。Batch 3只能按已冻结任务书实现请求级route resolver、双阶段ModelPack/reference复验和只读capability投影；不得把本PASS解释为guarded、section/layer、base/stem、support-layer或任何reference scope已ready。

