# Batch 2 桌面、IPC 与 MCP v2 音乐入口统一：独立验收任务书

> 状态：待实现者完成 `BATCH2-entry-unification-brief.md`、写出精确实现报告并停止写入后派发。  
> 执行者：不同于实现者的 Codex 5.6 Terra（max）子 Agent。  
> 性质：只读独立验收；不修改仓库、不联网、不运行 GPU/模型/ACE/sfizz/FFmpeg、不生成或改写音频。  
> 裁决：最终必须给出 `PASS|FAIL`、P0/P1/P2 计数、每项 finding 的文件/行号、独立复现、影响和最小修复；任一 P0/P1/P2 未闭合即 `FAIL`。

## 1. 前置与必读

开始前完整阅读：

1. 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `00-development-plan.md`、Batch 0 ADR/schema/fixture/tests；
3. Batch 1 原任务书、Repair-01/02/03 brief、实现报告、四次独立报告，尤其最终 `BATCH1-independent-review-04-report.md`；
4. `BATCH2-entry-unification-brief.md` 与实现者最终实现报告；
5. 当前完整 scoped diff、未跟踪文件、共享工作树状态；
6. application arrangement/entry/prompt-writer、generation ledger、infrastructure dispatcher/delivery、IPC、MCP、desktop/Tauri composition 与相关 tests。

不得复用实现者的结论代替审查。报告中的测试数字、入口清单和“无绕行”声明均须由 reviewer 独立重算。

## 2. 生产入口与绕行审计

逐一从真实 production composition root 追踪以下入口到唯一 `PrepareAndSubmitMusicGeneration`：

- Desktop Simple；
- Desktop Advanced；
- Desktop Expert；
- IPC v2 四命令；
- MCP v2 音乐工具。

必须证明：

1. production Tauri invoke handler 不再注册旧 `generate_music`、`expert_generate_music`；
2. MCP `tools/list` 不再广告 `generate_music`、`submit_music_job`、`submit_expert_music_job`，旧名字稳定 unknown-tool；
3. 新音乐入口没有直接调用旧 `GenerationService::generate_music` 或复制第二套 arrangement compiler；
4. SFX、app info、job query、model runtime 等非音乐合同未被破坏；
5. Prompt Writer 只存在于 Expert 文本路径，只能影响 prompt/lyrics；不得写 profile、policy、scope、target、vocal、advanced、delivery 或 plan；
6. UI、IPC、MCP 都不能构造或反序列化 Batch 1 的 private authoritative disposition/internal submission/source90 类型。

使用 `rg`、编译期负例和真实 command/tool list 交叉证明；只看源码命名不算完成。

## 3. 路由、联网顺序与零副作用

用独立 fake ports/counters 或系统 temp harness 调真实 application facade。冻结矩阵必须逐格验证：

| 请求 | 预期 |
|---|---|
| Expert + candidate_only + full_song + balanced/minimal | 唯一可派发 ACE single-mix candidate |
| Expert + candidate_only + section/layer | `ARRANGEMENT_ROUTE_UNAVAILABLE` |
| Expert + guarded + full_song | `ARRANGEMENT_ROUTE_UNAVAILABLE` |
| Simple/Advanced + guarded + full_song | `ARRANGEMENT_ROUTE_UNAVAILABLE` |
| Simple/Advanced candidate/minimal/section/layer | 权限或参数 typed error，绝不升级 |

每个 blocked 路径必须同时证明：Prompt Writer 网络调用 0、ProjectDocument revision/arrangement extension变化 0、generation ledger/job 0、dispatcher调用 0、delivery写入 0。ModelPack 缺失优先于 Expert Prompt Writer；provider缺失/禁用在联网前失败；route unavailable 不得先写 pending。

`test_prompt_writer` 只测试 provider 的 prompt/lyrics 文本，不要求音乐 ModelPack、不排队、不形成 candidate；其 UI/IPC/MCP 文案不得宣称可以生成音乐。

## 4. durable dispatcher、持久化闭包与 delivery

不要只运行单元测试。用真实 ProjectDocument store 的系统 temp harness独立重放：

1. 首次提交成功；
2. 相同 submission ID + fingerprint 的同进程重放；
3. application/dispatcher/store 重建后的重启重放；
4. outbox pending 后 dispatcher 首次失败，重启恢复为同一 logical job；
5. dispatcher accepted 但 arrangement ack CAS 前崩溃，重启后补 ack、不重复 job；
6. generation ledger save失败不能返回 accepted；
7. 相同 ID、不同 fingerprint稳定 conflict；
8. 至少 100 个并发相同请求只形成一个 logical job；
9. arrangement 与 generation extension 并发更新不丢任一方；
10. 所有 receipt 的 submission ID、fingerprint、job reference 与持久化 raw envelope一致。

managed delivery 必须由 production 注册 root authority 校验，而不是字符串或内存 map：

- 未注册 root、绝对路径、`..`、设备名、ADS、URL、命令字符均在 pending 前拒绝；
- 合法 context进入 private internal submission与 persistent fingerprint；
- 重启恢复得到相同 delivery；
- 同 request ID 换 root/path 必须 conflict；
- desktop no-delivery 默认不伪造 root；
- MCP 不得把 controller 任意路径提升为已注册 root。

## 5. 执行投影与持久化防篡改

独立解码/篡改 raw `timbre.music-arrangement` extension，确认以下事实都 required、bounded、unknown-field fail-closed，并进入 canonical persistent fingerprint：

- request/submission/candidate identity；
- seed、prompt、nullable lyrics、instrumental；
- 48 kHz `duration_frames`；
- mode/profile/policy/scope/target/density；
- vocal、advanced controls、steps、guidance_milli、BPM/key/time signature、LM thinking；
- section/role projection、plan hash；
- orchestration/delivery context；
- Expert draft fingerprint。

验证旧 Batch 1 internal record 缺新增字段时稳定 fail-closed，不能用默认值“升级”。验证 frame→seconds只在最后 legacy adapter边界转换，必须先整除并满足 worker边界；`guidance_milli`固定点身份不被浮点 round-trip改变。

特别独立检查 instrumental：持久化 v2 projection与fingerprint中 `lyrics`仍为 null；若旧 ACE validator需要 sentinel，它只能在最后一次性 legacy projection出现，且 `instrumental=true`、`use_cot_lyrics=false`。vocal缺歌词必须 fail-closed，绝不能套 sentinel。

## 6. Expert 防重放与 Prompt Writer 权限

用同一 request ID重试 Expert：

- provider、完整 strict draft、delivery、origin、contract相同：加载并复用已验证持久化 prompt/lyrics，不二次联网；
- 任一上述字段变化：在联网前 stable fingerprint conflict；
- persisted internal submission缺字段、unknown、plan hash/context篡改：fail-closed，不读取为可信文本；
- Expert draft fingerprint只在本地计算，不暴露为调用方可写 wire字段；
- fenced JSON、malformed JSON、provider transport错误、远端越权字段、duration/worker redline分别有稳定 typed error。

## 7. preview、IPC/MCP wire 与 schema

### 7.1 Preview

`preview_music_arrangement_v2` 必须纯本地：ModelPack 0、provider 0、持久化 0、attempt/seed 0、dispatcher 0。返回 section ID/function/frame range与六角色安全投影；section/layer submit必须由后端重新编译并验证真实 target。未知 target/role、畸形 DTO、旧响应乱序均 fail-closed。

### 7.2 IPC

验证显式 camelCase mapper，而非给 authoritative snake_case 类型加共享 rename。做 request/response/error golden fixtures，覆盖 route错误的 `profileId/route/qualityPolicy/renderScope/guidance` 与 ModelPack字段；不得从 message解析 typed字段。

### 7.3 MCP

验证新 inputSchema strict、完整 nullable required、`additionalProperties:false`，old payload不能靠default升级。MCP text JSON与 structuredContent错误必须一致。`get_capabilities` 如实广告 `musicContractVersion=2`、七 profiles、模式权限、当前 route readiness与 candidate/final差异，不宣称总控已实现。

真实 stdio 进行至少 50 轮 × 8 test threads 压力：0 failure、0自有temp残留、无后台dispatcher清理竞态。

## 8. Desktop 产品行为

静态测试、组件测试和 production build共同证明：

- Simple/Advanced固定 guarded/full/balanced，仅字段可编辑，route未就绪时提交 disabled；
- Simple精确七 profiles，不再有 instrument-layer checkbox或五 support preset质量开关；
- Advanced仅受限 BPM/key/time/steps/guidance/LM，不暴露 seed/model/path/worker/layer；
- Expert默认 candidate/full，可选 balanced/minimal，minimal reason必填，section/layer来自后端 preview；
- route/ModelPack/provider错误后保留所有用户字段；
- preview乱序、error、unmount不覆盖新状态；
- 音乐 job succeeded只显示“候选已渲染”，不显示最终成功、人审通过或 source-quality-90；SFX文案不受影响；
- “再生成一个”产生新的安全 request ID且不删除旧 candidate；同一次传输重试复用原 ID；
- production UI无旧 IPC wrapper或 fallback。

## 9. 独立命令与压力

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
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/infrastructure crates/ipc crates/mcp-server apps/desktop tests schemas plan/pop-arrangement-quality
```

另外单列：

- MCP stdio 50×8统计与自有临时目录清理统计；
- production command/tool清单；
- blocked-route四类副作用计数；
- dispatcher重启/崩溃/并发统计；
-所有 skipped/ignored 的精确原因；
-禁止区域审计：`workers/**`、ModelPack/model、素材、offline-cache、`outputs/**`、`evidence/**`均未被本批修改。

共享工作树若有无关失败，必须先用 scoped/独立复现证明归因；不得因此忽略本批失败，也不得越界修复无关文件。

## 10. 最终裁决门槛

只有同时满足以下条件才能 `PASS`：

1. 所有音乐 production入口只能进入同一 Batch 1 authority；
2. legacy desktop/IPC/MCP音乐入口与payload不存在可调用绕行；
3. 当前只有 Expert candidate/full可派发，其他路线在网络、持久化和dispatcher前失败；
4. Prompt Writer只写文本且同request重放不二次联网；
5. delivery、outbox、ledger、restart、fingerprint形成durable闭包；
6. preview纯本地，IPC/MCP schema/wire严格一致；
7. Desktop只把渲染结果称为候选，不伪造人审/最终质量；
8. 全量离线测试、desktop build、MCP压力和范围审计通过；
9. P0/P1/P2均为0。

`PASS`只表示入口统一与当前路线的fail-closed合同成立，不表示 guarded arranger、section/layer route、自动编曲质量门禁、人审/source90或总控客户端已经完成。
