# Plan C6b: 数据闭合收口 — Document 投影 + Peak Cache + ModelPack 收敛

> 角色: **Codex worker 执行, Claude leader 验收**。C6 的**第二批**(收尾批), 完成后 C 阶段 Done, 并回 main。目标: 在 C6a 持久化基座上收口三件事 —— (1) GUI/MCP 经统一投影 command 读同一份 ProjectDocument(job/结果/草稿), (2) peak/preview 缓存收口(波形不每次重算), (3) SA3 模型定位从 hard-code staging 收敛为经正式 ModelPack 解析(promotion 闭合)。架构依据 `.claude/design/target-architecture.md` D4(数据层权威 Rust)/§3(双入口结果一致)。

## 现状(来自 leader 探查)
- **C6a 已就绪**: ProjectDocument 聚合 + 磁盘 store + job/结果持久化到 `extensions["timbre.generation"]` + 重启恢复。desktop/mcp 共用 `project_document_path`。
- **缺双入口投影 command**: 目前没有 `get_project`/`list_jobs` 之类让 GUI/MCP 读整份持久化 document 的 command。`get_job` 只查单个 job。
- **peak 无缓存**: `WaveformService`/`PcmWavPeakReader`(C4)每次调用现算, 无缓存层。
- **SA3 hard-code staging**: `crates/infrastructure/src/generation_engine.rs` 直接读 `offline-cache/staging/stable-audio-3-small-sfx`(约 line 52)。`model_pack.rs` 有 `install_model_pack`(签名校验 staging→正式安装)但运行时未接入。

## Leader 已定的关键决策(照此)
1. **投影 command(必做, 低风险, 优先)**: 新增只读用例 + command, 让 GUI/MCP 读持久化状态投影:
   - `list_jobs() -> Vec<JobState>`(从 ProjectDocument 恢复的全部 job, 含历史)。
   - `get_project_overview()`(或类似): 返回 document 的可投影摘要(display_name/revision/生成 assets 列表/最近 job)。字段以对 GUI 有用为准, 类型安全 DTO。
   - 两入口都加(ipc command + capabilities 授权; mcp tools/list 对应 tool)。**复用同一 application 用例**, 不在两处各写一遍。
   - 前端**可选**接一个"历史/结果列表"最小展示(若 C4 UI 好接就接, 不强求大改; 至少 command 就绪 + 测试证明可读)。
2. **peak cache 收口(必做, 中低风险)**: 在 `WaveformService` 或 infrastructure 加缓存: 同一 WAV(按路径 + 尺寸/mtime 或内容 hash 为 key)+ 同 buckets 数, 第二次调用命中缓存不重算。缓存可落 `$APPLOCALDATA/com.timbre.desktop/cache/peaks/`(磁盘)或进程内 + 磁盘二级, 任选其一但要有**失效策略**(key 变则重算)。加单测: 命中/未命中/失效。
3. **ModelPack 收敛(务实收口, 带降级)**: 目标是让 SA3 模型定位**不再是散落 hard-code**, 而是经一个**统一的 ModelPack 解析层**得到 `sfx_model_root`:
   - **首选**: 若 `offline-cache` 下存在已安装的正式 ModelPack(经 `install_model_pack` 产物 / registry 可解析), 运行时经 registry/lease 解析出模型路径, 不再直读 staging。
   - **降级(允许)**: 若当前只有 staging 目录、无签名 modelpack 包可安装(离线拿不到签名包), **不要联网下载**。改为: 建一个**薄 registry/解析封装**把"当前 staging 目录"登记为一个已解析的本地 pack(带 manifest/来源标注), SA3 经这个封装拿路径。即"收敛访问路径 + 留出 promotion 接口", 而非强行跑签名安装。**在报告里说明走了首选还是降级, 及原因。**
   - **不许**: 为跑通 promotion 去联网下载模型 / 伪造签名 / 动 `offline-cache` 里的模型文件。
   - 若你判断连降级封装都会牵动过多、或与现有 model_pack.rs 签名逻辑冲突, **停下报 leader** 说明, 我可能把 ModelPack 收敛降为"仅登记 + 留接口"或移出 C6b。

## 任务
- **T1 投影用例 + 双入口 command**(决策1)。
- **T2 peak cache**(决策2)。
- **T3 ModelPack 收敛**(决策3, 按首选/降级择一, 报告说明)。
- **T4 验证 gate**(不绿不提交):
  1. `cargo build --workspace --offline` 绿。
  2. `cargo test --workspace --offline` 绿, 含新增: list_jobs/overview 投影测试(证明读到 C6a 持久化的 job)、peak cache 命中/失效测试、ModelPack 解析测试(SA3 经统一层拿到路径)。
  3. `apps/desktop` 下 `npm run build` 绿(注意: build 脚本在 `apps/desktop`, 不在仓库根 —— C6a 已证实; 从正确目录跑)。若接了前端历史列表, tsc 也要绿。
  4. **可选真实手验**(GPU 空闲): 真跑一次 SA3(经收敛后的模型定位)→确认仍出 WAV、job 落 document、`list_jobs` 能读到、波形第二次走缓存。GPU 忙则跳过, 用 mock/单测覆盖并说明, 不抢占。
- **T5 收尾**: commit 到 `cleanup/phase-b`, message `feat(c6b): document projection, peak cache, and model pack closure`, 末尾加:
  `Co-Authored-By: Claude Opus 4.8 (1M context) <noreply@anthropic.com>`
  `update_task_binding` 标 completed + `report_to_leader`(401/leader 未找到就打印终端): 新增 command/tool、cache 位置与失效策略、ModelPack 走首选还是降级及原因、build/test 结果、C1–C6a 契约未破说明。

## 授权(避免来回拉锯)
**授权你自主修复所有你在 C6b 引入的琐碎不一致**(缺 feature/import/组装处连带更新/lint 小错等), 一路修到全部 gate 绿, 不逐错停工。只有三种才停下报 leader:
(a) 需要**改动 C1–C6a 对外 command/DTO 契约签名**(新增 command 可以; 改已有签名不可);
(b) 需要联网(装依赖 / 下载模型 / 拿签名包);
(c) ModelPack 收敛与现有签名逻辑真实冲突、或牵动过大, 或 GPU 忙无法做可选真实手验。

## 硬约束
- **离线**: 不联网; 不下载模型 / 不拿签名包; 不加需联网依赖。
- **Timbre 1.0 身份**: `timbre-*` 命名, 注释不引旧 phase/P 编号 / 旧项目名; 不复活 dialogue。
- **Rust 权威 · 薄 adapter · 双入口一致**: 投影用例在 application, GUI/MCP 复用同一用例零重复; 不改 C1–C6a 已有对外契约签名(只新增)。
- **不碰模型文件**: 不动 `offline-cache/` 里的模型内容(只可读取/登记路径); 不碰 `.project-evidence/`、`.claude/`、`licenses/`。
- 任一 gate 不绿或遇上述停止情形, 立即停下贴完整错误, 不硬改契约、不联网、不强行提交。

## 验收(leader 侧独立核对)
- git 看 commit 新增投影 command/tool + peak cache + ModelPack 收敛; C1–C6a 已有对外签名未破。
- leader 侧重跑 `cargo build/test --workspace --offline` 复核绿; 确认投影测试真读到持久化 job、cache 测试真断言命中、ModelPack 测试真经统一层解析。
- 确认**无联网依赖**混入、`offline-cache` 模型文件未被改动。
- 双入口: `list_jobs`/overview 在 GUI 与 MCP 走同一用例。
- **全绿即 C 阶段 Done** → leader 评估并回 main 供用户审查。
