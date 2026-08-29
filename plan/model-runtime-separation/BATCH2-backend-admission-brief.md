# Batch 2 任务书：生成 Admission、Lazy Engine、IPC/MCP

## 执行条件

Batch 1 经主 Agent验收后才可开始。执行者必须使用 `gpt-5.6-terra`，reasoning effort=`max`。

## 开始前必读

读取 Batch 1 任务书列出的全部文件，再读取 Batch 1 实现的公开合同和主 Agent审查意见。

## 授权修改范围

- `crates/application/src/generation.rs`
- `crates/application/src/expert_generation.rs`
- `crates/application/src/model_runtime.rs`（仅 admission helper/port 合同所必需的兼容扩展）
- 必要的 application exports/tests
- `crates/infrastructure/src/generation_engine.rs`
- `crates/infrastructure/src/model_runtime.rs`（仅生产接线、每 Job 重验和测试注入所必需）
- 与 engine resolution 直接相关的 infrastructure tests
- `crates/ipc/src/lib.rs`
- `apps/desktop/src-tauri/src/lib.rs`
- `crates/mcp-server/src/lib.rs`
- `crates/mcp-server/tests/stdio_protocol.rs`

禁止修改 React/TypeScript UI、真实模型、RAR 和 `BBBBILD_SOUND`。

## 必须交付

1. 生产 composition 在模型全缺失时仍可构建服务并启动。
2. GenerationService 对 music/SFX 在入队和 ledger 写入前执行 application port admission。
3. ExpertGenerationService 在任何 Prompt Writer 请求前执行音乐 admission；Prompt Provider 测试不受影响。
4. Python engine 每个 Job 启动前从已验证 resolver 取得 runtime paths，不再由生产 composition 调用会 `expect` 模型存在的配置。
5. GUI IPC 命令 `get_model_runtime_overview`，使用 camelCase DTO 和稳定错误。
6. MCP 新增 `get_model_runtime_overview`；旧工具兼容，工具数相应更新。
7. `get_capabilities` 增加模型运行摘要，但不得删除已有字段。
8. ModelPack admission 错误正确映射到 GUI/MCP。

## 主审冻结补充

1. `GenerationError` 与 worker-stage `GenerationEngineError` 都必须保留四个 ModelPack 稳定 code；不得把它们降级为 `ENGINE_WORKER`、字符串解析或通用内部错误。
2. 参数本地校验先执行；随后 admission；只有通过后才允许生成新 `JobId`、写 ledger 或发送 dispatcher。匹配既有 request/payload 的幂等重试可以返回既有 Job，但不得创建新 Job、联网或启动 worker。
3. Expert 的所有实际 Prompt Writer 入口（含只写参数供外部 orchestration 使用的入口）都要在网络请求前做音乐 admission；`test_prompt_writer` 明确豁免。
4. 生产 composition 只构造 resolver/inspector，不在启动时解析某一 ModelPack、启动 worker、占用 GPU 或 `expect` 模型存在。外部信任 catalog 必须可注入；本轮不伪造真实发布 pin。
5. Python engine 每个 Job 都重新调用对应 resolver，并从该次验证结果构造 model-specific launch；portable 路线不得调用 `from_repository_root` 或读取 `offline-cache`。instrument-layer 等软件随附 worker 使用 runtime directory，不伪装成 ModelPack。
6. GUI、MCP 和 generation 必须共享同一状态来源；禁止各自复制目录判断。查询失败不得写 ProjectDocument 或改变 Job ledger。
7. 旧构造器若为测试兼容而保留，必须明确命名为测试/显式策略，生产接线不得走绕过 admission 的默认路径。

## 必须证明

- 缺音乐模型：普通、submit、专家生成都不产生 Job。
- 专家缺模型时 Mock Prompt Writer 调用数为 0。
- 缺 SFX 模型只阻断 SFX。
- Prompt Provider test 在模型缺失时仍可调用。
- 模型状态查询是只读操作，不写 ProjectDocument。
- 引擎运行时 resolver 再失败时 Job 以同一分类错误失败，不启动错误路径。
- external orchestration idempotency、artifact delivery 和 11 个旧 MCP 工具不回退。

## 完成命令

```powershell
cargo fmt --all
cargo test --locked --offline -p timbre-application -p timbre-infrastructure -p timbre-ipc -p timbre-mcp-server
cargo check --locked --offline -p timbre-desktop -p timbre-mcp-server
```

完成后只报告，等待主 Agent审查和返修指令。
