# Batch 4 返修任务书：运行时预算、能力隔离与合同一致性

> 状态：待实现、待主 Agent 复审  
> 执行模型：`gpt-5.6-terra`，reasoning effort=`max`

## 1. 任务性质

本任务只修复 Batch 4 独立只读验收确认的 2 项 P1 和 2 项 P2。执行者负责实现与自测；主 Agent 负责计划、范围控制、代码审查和最终验收。

不得顺手重构其他模块，不得处理工作区中与本任务无关的既有脏改、删除或未跟踪文件。

## 2. 开始前必读

- `AGENTS.md`
- `AI_README.md`
- `knowledge/ai_memory/INDEX.md`
- `plan/model-runtime-separation/00-output-definition.md`
- `plan/model-runtime-separation/01-development-plan.md`
- `plan/model-runtime-separation/02-engineering-rules.md`
- Batch 1 至 Batch 4 的全部任务书
- Batch 4 独立验收确认的问题和当前相关源码/测试

## 3. 冻结边界

### 3.1 允许修改

- `crates/infrastructure/src/model_pack.rs`
- `crates/infrastructure/src/model_runtime.rs`
- `crates/infrastructure/src/runtime.rs`，仅限建立可测试且有文档的显式 portable 路径构造入口
- `schemas/modelpack/timbre-runtime.v1.schema.json`
- `crates/mcp-server/src/lib.rs`，仅限 portable 组合根测试或必要的测试缝
- `apps/desktop/src-tauri/src/lib.rs`，仅限抽取生产实际复用的可测试组合 helper 和 portable 空模型 smoke
- 与上述行为直接对应的 Rust 单元/集成测试
- 可新增 `tests/js/timbre-runtime-schema.test.mjs`，或在现有 schema 测试中加入等价覆盖

若必须超出此清单，先停止并报告主 Agent；不得自行扩大范围。

### 3.2 明确禁止

- 不修改 React 状态枚举、按钮门禁、文案或 IPC DTO。
- 不新增或删除 MCP 工具；现有 11 个工具加 `get_model_runtime_overview` 的总数保持 12。
- 不修改 Job、ledger、worker 协议、Prompt Writer 联网边界或真实模型执行逻辑。
- 不运行真实模型、GPU 测试或真实 Prompt Writer 网络请求。
- 不读取、扫描、修改、复制、移动或删除真实 `offline-cache/**`。
- 不写 `BBBBILD_SOUND/**`，不制作 RAR、安装器或发布物，不改根目录测试启动 EXE。
- 不新增依赖，除非现有标准库和依赖确实无法完成且主 Agent另行批准。

## 4. 必修项

### 4.1 P1：限制 pack identity 下的版本项数量

当前 `<modelpacks>/<pack-id>/` 会先无界 `collect`、排序并逐项检查。修复必须：

1. 在 `ModelPackLimits` 增加语义明确的版本项上限，例如 `max_versions`；默认值必须是保守的有限值。
2. 流式读取 `read_dir`，每取得一个目录项就先计数；超过上限立即 fail-closed，不能先收集全部内容。
3. 计数覆盖所有目录项，包括不安全名称、普通文件、链接或其他异常类型，避免攻击者用“不会进入有效版本列表”的条目绕过预算。
4. 最多只保留上限内的待排序数据；`invalid`/`incompatible` 诊断不得按版本数无界累积，只保留首个安全诊断即可。
5. 超限在 overview 中投影为该 pack 的 `invalid`，直接 admission/resolution 返回稳定 `MODELPACK_INVALID`。
6. 加入 N、N+1 和异常类型也计数的回归测试；测试通过注入很小的 limits 完成，不创建海量文件。

### 4.2 P1：隔离单个 pack 的 I/O 故障

冻结的前端状态仍只有 `installed | missing | invalid | incompatible`，不得扩展协议。修复必须：

1. overview 先对共享 inventory root 做一次最小、只读、有限的可访问性检查；共享根本身不可读时，overview 仍可返回顶层 `MODELPACK_IO_ERROR`。
2. music 与 SFX 分别评估；某个 identity/version/pack 内出现 I/O 错误时，只把该 capability 在 overview 中投影为 `invalid`，并提供安全、可操作且不泄露命令参数/凭据的 detail。
3. 另一 capability 已就绪时必须继续返回 `installed`，对应 `musicReady`/`soundEffectsReady` 保持真实值。
4. 直接 admission 和 engine 每 Job resolution 遇到同一 pack I/O 故障时，仍返回 `MODELPACK_IO_ERROR`；不得降级为 missing，也不得回退 source legacy。
5. 建议用内部 `Unreadable` assessment 或等价建模统一 overview 与 direct resolution，禁止通过解析错误 message 猜分类。
6. 测试必须确定性覆盖：共享根错误仍是顶层错误；单 pack I/O 只污染自身；直接 resolution 保留 I/O code。若跨平台 ACL 不稳定，可把“assessment 到 projection/error”的纯逻辑抽出测试，但生产路径必须实际调用该逻辑。
7. MCP `get_model_runtime_overview`/`get_capabilities` 至少增加一条部分可用状态回归，证明不会把另一能力连坐关闭。

### 4.3 P2：统一 runtime binding schema 与 Rust parser

本轮冻结为以下单一合同：

1. application version 是三个 ASCII 十进制组件，格式 `x.y.z`；每个组件长度为 1 至 19 位，允许前导零，不允许 `+`、`-`、空组件、Unicode 数字或第 4 个组件。
2. schema 的 `semanticVersion` 与 Rust parser 必须实现完全相同的上述边界；Rust 必须在整数解析前显式检查 ASCII digits 和长度。
3. `source_root` 缺省与显式 `null` 必须区分：music 缺省仍按业务规则 invalid；SFX 缺省合法；任一显式 `null` 都应在严格反序列化阶段 invalid，与 schema 一致。
4. JSON Schema 的 numeric `const: 1` 按 JSON 数值语义接受 `1`、`1.0`、`1e0`。Rust 对 `schema_version` 和 `worker_protocol_version` 必须接受这些数值等价表示，同时拒绝非数值或不等于 1 的值。不得错误地只加 schema `type: integer` 来假装解决词法差异。
5. 保持 `deny_unknown_fields`、路径安全、binding/manifest 身份与协议匹配检查不变。
6. 建立 schema 与 Rust 的双向表驱动回归，至少覆盖：`+1.0.0`、20 位组件、19 位组件、空组件、Unicode 数字、`source_root: null`、`source_root` 缺省，以及常量字段的 `1`/`1.0`/`1e0`/错误值。
7. Ajv 必须以 draft 2020-12 且 `strict: true` 编译 schema；不能只用 `ConvertFrom-Json` 证明语法可解析。

### 4.4 P2：补足 portable 空模型组合根证据

1. 为 `RuntimePaths` 提供最小、文档化、确定性的显式输入入口，使下游测试能构造“编译源码路径不存在、EXE 邻接 portable runtime 存在”的路径对象；生产默认解析行为不得改变。
2. MCP 的 production 组合 helper 必须使用空 portable fixture 构造成功，overview 为 `mode=portable` 且 music/SFX 都是 missing。
3. desktop 必须抽出被真实 Tauri `setup` 复用的组合 helper；测试调用同一 helper，而不是复制一份假组合逻辑。空 portable fixture 下服务构造成功，overview 双 missing。
4. 至少一条组合测试还要证明生成请求被 admission 以 `MODELPACK_NOT_INSTALLED` 阻断，且不创建 Job/不启动 worker。
5. 测试不得启动真实窗口、Vite、Python worker、模型或网络请求；临时目录必须原子占位、只清理自身，并在所有后台服务停止后再删除。

## 5. 保持不变的既有合同

- 软件在完全没有模型时仍可启动、配置并查询状态。
- portable 模式绝不读取源码仓库 `offline-cache`；source legacy 只在 `sourceDevelopment` 且外部 pack 为 missing 时生效。
- 普通/简单/高级/专家音乐和 SFX 均在 Job/ledger/worker 前 admission；专家在真实 Prompt Writer 联网前 admission。
- Provider“测试连接”不需要 ModelPack。
- engine 每 Job 重新检查绑定；IPC/MCP 的结构化 ModelPack 错误字段保持 `code/message/packId/capability/guidance`。
- 查询是只读操作；不得写 ProjectDocument、改变 Job ledger 或启动 worker。

## 6. 必跑验证

先跑定向测试并记录实际数量：

```powershell
cargo test --locked --offline -p timbre-infrastructure model_runtime
cargo test --locked --offline -p timbre-mcp-server
cargo test --locked --offline -p timbre-desktop
node --test tests/js/timbre-runtime-schema.test.mjs
```

若 schema 测试选择扩展现有文件，则用对应实际路径替换最后一条。

再跑完整验收：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
python -m compileall -q tools
git diff --check
```

真实 SA3 GPU 测试若仍为既有 `ignored`，必须如实报告“未执行”。本机不能创建 symlink/junction 时也必须如实报告具体跳过原因，不得记为真实安全分支通过。

## 7. 交付报告

完成后向主 Agent 报告：

- 实际修改文件清单；
- 四项缺陷各自的实现方式及合同证明；
- 新增/修改测试及实际结果；
- 完整命令结果和所有 ignored/skipped；
- 未触碰的禁止区域；
- 工作区原有非本轮脏改仍被保留的事实。

报告不等于验收通过；必须等待主 Agent 审查，若收到返修指令则继续修复直至重新验收。
