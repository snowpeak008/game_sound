# Timbre Portable Runtime + External ModelPack 开发计划

> 日期：2026-08-09  
> 状态：已完成（源码架构与验证；RAR/模型归档仍按范围延期）  
> 总负责人：主 Agent（只写计划、工程规则、派发、审查与返修）  
> 实现者：`gpt-5.6-terra`，reasoning effort=`max` 的子 Agent  
> 当前范围：源码解耦与验证；不生成 RAR，不向 `BBBBILD_SOUND` 写入，不制作安装包。

## 1. 目标

把 Timbre 改造成真正支持“软件无模型也能启动、模型独立放置后按能力启用”的源码架构：

```text
Portable Timbre 软件目录
├─ UI / Rust services / worker supervisor / 通用运行支撑
├─ app-data
└─ modelpacks
   ├─ acestep-1.5-music/<version>/...
   └─ stable-audio-3-small-sfx/<version>/...
```

软件和模型的关联由版本化 ModelPack manifest、runtime binding、bytes/SHA-256、协议、许可和硬件合同建立，不由仓库固定路径或“目录存在”猜测。

## 2. 当前差距

1. `PythonGenerationEngineConfig::from_repository_root` 直接拼接 `offline-cache/...`。
2. SFX composition 在启动阶段对 ModelPack `expect`，模型缺失时无法做到软件正常启动。
3. `ModelPackRegistry::for_repository_root` 默认绑定仓库并注入本地 staging fallback。
4. GUI/MCP 没有统一模型库存、健康状态和期望目录查询。
5. 专家模式会先调用 Prompt Writer，再由生成服务发现本地执行问题。
6. 当前 ModelPack 安装时会校验 ZIP，但人工解压后的目录没有完整运行时 hash/manifest 健康检查。
7. release EXE 仍依赖编译时仓库结构，不是可移动软件根。

## 3. 本轮范围

### 必须实现

- 可移动软件根、数据根、ModelPack 根的统一解析。
- 软件在音乐/SFX 模型全部缺失时正常启动。
- ACE-Step 与 Stable Audio 3 的独立 ModelPack 身份和运行绑定合同。
- 对人工解压 ModelPack 目录执行安全路径、manifest、签名/catalog pin、bytes、SHA-256、运行时和兼容性验证。
- 生成服务在入队前执行本地模型 admission。
- 专家生成在 Prompt Writer 联网前执行音乐模型 admission。
- GUI 显示模型状态、缺失原因和模型放置目录。
- MCP 暴露同一模型状态，并返回稳定机器错误。
- 保留源码开发模式下既有本地模型的显式 legacy adapter，portable 模式不得静默回退到仓库缓存。
- 无模型、安装有效 fixture、hash 损坏、版本不兼容、路径逃逸和专家不联网测试。

### 明确不做

- 不复制、移动、重排或删除真实 `offline-cache`。
- 不创建真实 ACE-Step/SA3 RAR，不调用 WinRAR/rar.exe。
- 不向 `BBBBILD_SOUND` 写入文件。
- 不实现模型在线下载、自动更新或网络 fallback。
- 不实现 MSI、Setup、签名、安装服务或公开发布。
- 不改变“专家模式只有 Prompt Writer 文本可联网”的边界。

## 4. 冻结合同

### 4.1 运行目录

保留现有：

- `TIMBRE_DATA_DIRECTORY`
- `TIMBRE_CONTROLLER_OUTPUT_ROOT`

新增：

- `TIMBRE_RUNTIME_DIRECTORY`：可选，绝对路径；软件/worker 运行根。
- `TIMBRE_MODEL_PACK_DIRECTORY`：可选，绝对路径；ModelPack 根。

解析优先级：

1. 显式环境变量。
2. 当前可执行文件所在目录中存在 portable runtime 标志/必需软件结构时，使用可执行文件目录。
3. 源码开发构建才允许回退到编译期仓库根；该事实必须在运行模式中显式标记为 `sourceDevelopment`。

默认 ModelPack 根是 `<runtime-directory>/modelpacks`。任何环境变量相对路径、文件路径、不可创建/不可读取目录都必须 fail closed。

### 4.2 产品 ModelPack ID

- 音乐：`acestep-1.5-music`
- 音效：`stable-audio-3-small-sfx`

本轮不把 SFZ instrument layer 当作“大模型”。其 worker/封闭资源仍属于软件运行支撑；请求支撑层时继续执行已有本地校验。未来如资源体积需要独立分发，再新增 ResourcePack 决策，不能假装成上述两个 ModelPack。

### 4.3 Runtime binding

每个可执行 ModelPack 除现有 `modelpack.json` / `modelpack.sig.json` 外，必须有一个版本化、被 manifest 文件清单覆盖的 Timbre runtime binding。合同使用 snake_case JSON，禁止未知字段，所有路径只能是安全相对路径。

建议文件名：`timbre-runtime.v1.json`。

音乐 binding 至少声明：

- `schema_version=1`
- `pack_id`
- `engine=acestep-1.5`
- `worker_protocol_version=1`
- `python_executable`
- `worker_entrypoint`
- `source_root`
- `model_root`

音效 binding 至少声明：

- `schema_version=1`
- `pack_id`
- `engine=stable-audio-3`
- `worker_protocol_version=1`
- `python_executable`
- `worker_entrypoint`
- `model_root`

binding 的文件路径必须在 ModelPack manifest 中声明；目录路径解析后必须仍位于 canonical pack root。禁止 symlink、junction/reparse escape、绝对路径、UNC、盘符、`..` 和 shell 命令。

### 4.4 状态 DTO

应用层建立与文件系统无关的模型运行合同：

```text
ModelRuntimeOverview
├─ mode: sourceDevelopment | portable
├─ modelPackDirectory
├─ musicReady
├─ soundEffectsReady
└─ packs[]
   ├─ packId
   ├─ displayName
   ├─ capability: music | soundEffects
   ├─ status: installed | missing | invalid | incompatible
   ├─ version?
   ├─ expectedDirectory
   └─ detail?
```

不要把 license、hash 或 runtime 检查失败降级为 `missing`；状态必须保留分类。

### 4.5 稳定错误

- `MODELPACK_NOT_INSTALLED`
- `MODELPACK_INVALID`
- `MODELPACK_INCOMPATIBLE`
- `MODELPACK_IO_ERROR`

错误至少包含 `packId`、能力和可操作说明。不得泄露 API Key、Prompt Provider secret 或任意命令行。

### 4.6 生成 admission

- 普通/高级/简单音乐：参数本地校验后、写入 Job ledger 前检查音乐 ModelPack。
- 音效：参数本地校验后、写入 Job ledger 前检查 SFX ModelPack。
- 专家音乐：验证用户输入与本地时长后，先检查音乐 ModelPack，再选择/调用 Prompt Writer。
- Prompt Provider 的“测试连接”不需要模型，仍可独立使用。
- admission 失败不得创建 Job、启动 worker、占用 GPU、写生成资产或发出 Prompt Writer 请求。
- 引擎运行前必须再次解析/验证对应运行绑定，防止 preflight 与 worker 启动之间文件被替换。

## 5. 批次

### Batch 1：运行根、ModelPack inspection 与应用合同

- [x] 新增 application 模型状态/错误/port 合同。
- [x] 扩展 `RuntimePaths` 支持 runtime/modelpack roots 和显式运行模式。
- [x] 新增 `timbre-runtime.v1` schema 与严格解析。
- [x] 对人工解压目录实现完整 ModelPack inspection。
- [x] 实现 portable resolver 与显式 source-development legacy resolver。
- [x] 完成路径、manifest、hash、版本、缺失和 runtime binding 单元测试。

任务书：`BATCH1-core-runtime-modelpack-brief.md`

### Batch 2：生成门禁、lazy engine、GUI/MCP 后端

- [x] 生产 composition 不再要求模型在启动时存在。
- [x] GenerationService 在所有音乐/SFX 入队前调用 admission。
- [x] ExpertGenerationService 在 Prompt Writer 前调用 admission。
- [x] Python engine 在每个 Job 启动前解析已验证 runtime binding。
- [x] GUI IPC 新增 `get_model_runtime_overview`。
- [x] MCP 新增同名工具并扩展 `get_capabilities` 模型状态。
- [x] 加入无 Job/无网络/无 worker 的失败测试。

任务书：`BATCH2-backend-admission-brief.md`

### Batch 3：桌面模型状态与用户提示

- [x] 前端 DTO/IPC wrapper 接入模型概览。
- [x] 设置页增加 ModelPack 状态面板、期望目录、刷新操作。
- [x] 音乐/SFX 页面显示对应模型缺失/损坏/不兼容原因。
- [x] 不可生成时禁用前端生成动作，同时保留后端权威门禁。
- [x] 专家页明确“模型检查通过后才会调用 Prompt Writer”。
- [x] TypeScript build 和 JS UI 契约测试通过。

任务书：`BATCH3-desktop-model-status-brief.md`

### Batch 4：总验收与返修

- [x] 无模型临时 portable 根：桌面/MCP 能启动，生成被阻断。
- [x] 小型 fixture ModelPack：只解锁对应能力。
- [x] fixture 被篡改：状态转 invalid，生成被阻断。
- [x] 专家缺音乐模型：Prompt Writer 调用计数为 0。
- [x] source-development legacy 路线保持现有本机开发体验。
- [x] Rust workspace、JS、前端和 Python 回归通过。
- [x] 主 Agent 审查所有 diff；确认问题已回派新实现 Agent 返修，并由另一全新只读 Agent 复验。

独立验收任务书：`BATCH4-final-validation-brief.md`

返修与复验任务书：

- `BATCH4-repair-runtime-hardening-brief.md`
- `BATCH4-post-repair-revalidation-brief.md`

## 6. 验收标准

1. 从没有 `modelpacks` 内容的 portable 根启动不会 panic 或退出。
2. GUI/MCP 都能报告两个产品 ModelPack 的独立状态与期望目录。
3. 缺 ACE-Step 时所有音乐入口稳定返回 `MODELPACK_NOT_INSTALLED`，且不存在 Job/worker/Prompt Writer 副作用。
4. 缺 SA3 时 SFX 稳定返回同类错误，但音乐能力不被错误阻断；反之亦然。
5. ModelPack 只有目录但 manifest/signature/binding/hash 不完整时不能标记 installed。
6. runtime binding 绝对路径、遍历、symlink/junction escape 或未声明文件全部被拒绝。
7. portable 模式不读取编译期仓库 `offline-cache`；source-development legacy 模式必须显式可观测。
8. 有效 binding 解析出的 python/worker/model/source 路径全部位于受信软件根或对应 canonical pack root。
9. 既有 external orchestration 幂等、产物交付和 Prompt-only 网络红线不回退。
10. 本轮不产生 RAR、安装器、模型副本或 `BBBBILD_SOUND` 输出。

## 7. 完成定义

只有在三批实现、主 Agent diff 审查、所有要求测试和最终无模型 portable smoke 全部通过后，本计划才能改为“已完成”。子 Agent 自报完成不等于验收完成。

## 8. 最终验收记录（2026-08-09）

- Batch 4 初次独立验收发现 2 个 P1 与 2 个 P2：版本目录枚举无上限、单 pack I/O 连坐、runtime binding schema/parser 边界不一致、portable desktop/MCP 组合证据不足。
- 返修后增加有限 `max_versions`、单能力 I/O 隔离、严格 runtime binding 数值/`source_root`/SemVer 合同，以及生产组合 helper 复用的 portable 空模型 smoke。
- 主 Agent 逐文件复审后，再由全新的 `gpt-5.6-terra + max` 只读 Agent 复验；最终 P0/P1/P2 均为 0。
- Rust workspace 共 174 项通过；真实 SA3 GPU e2e 1 项保持 `ignored`，未执行。Rust symlink 逃逸测试因 Windows 1314 无创建权限，真实 symlink 分支未执行。
- Node 共 273 项通过、1 项因环境 `EPERM` 跳过；workspace check、desktop production build、Python compileall、strict Ajv runtime schema 和 `git diff --check` 均通过。
- Clippy 对当前 `1.96.1-x86_64-pc-windows-msvc` 工具链报告组件 `not applicable`，未联网更换工具链。
- 根目录既有 `Timbre.exe` 未重建或覆盖；隐藏启动 5 秒持续响应且无 1420 连接，测试后无进程残留。
- 本轮未写 `BBBBILD_SOUND`、未制作 RAR/安装器、未移动或运行真实模型，也未联网调用 Prompt Writer。
