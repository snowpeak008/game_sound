# Timbre 外部编排接口 V1 开发计划

> 日期：2026-08-09  
> 状态：已完成  
> 范围：源码开发；不制作安装包、MSI、签名或发布材料。

## 目标

把 Timbre 从“具有 MCP 调用入口的独立生成程序”补齐为“可由总控制软件稳定调度的音乐生成节点”。总控负责汇总命令、请求关联和最终产物地址；Timbre 负责本地 Prompt 参数校验、本地模型执行、GPU 串行队列、WAV 验证、ProjectDocument 记录和安全产物交付。

## 不可突破的边界

1. 普通/专业生成完全本地执行。
2. 专家模式唯一允许联网的步骤仍是 Prompt Writer：只发送用户文字，只接收 `prompt`/`lyrics`。
3. MCP 调用方不能提交模型路径、SFZ 路径、可执行文件、命令或任意绝对输出路径。
4. `ProjectDocument` 继续作为 Timbre 编辑事实源；交付文件是受控导出物，不反向改写生成事实。
5. 保持旧 `generate_music`、`generate_sfx` 等工具兼容；新能力使用版本化工具和可选字段。
6. 当前只维护源码运行和根目录测试用 `Timbre.exe`，不启动打包工作。

## V1 调用合同

新增 `submit_music_job`：

```json
{
  "requestId": "workflow-42-music-01",
  "workflowId": "workflow-42",
  "params": {
    "prompt": "cinematic ambient orchestral music",
    "instrumental": true,
    "durationSeconds": 60
  },
  "delivery": {
    "rootId": "controller",
    "relativePath": "audio/background/theme.wav",
    "conflictPolicy": "fail"
  }
}
```

语义：

- `requestId` 是总控提供的幂等键；相同键和相同负载返回原 `jobId`。
- 相同 `requestId` 配不同负载必须稳定失败，禁止静默生成重复资产。
- `workflowId` 用于总控归组，可选，不参与文件路径计算。
- `rootId` 只能引用进程启动时注册的根；V1 固定公开 `controller`。
- `relativePath` 必须是无遍历、无绝对前缀、无设备名风险的 `.wav` 相对路径。
- 默认冲突策略为 `fail`；`replace` 必须使用同目录 staging、备份和失败恢复。
- Job 成功结果同时保留 Timbre 内部 `wavPath` 和总控交付 `deliveredArtifact`。

新增 `submit_expert_music_job`：请求信封与交付规则相同，但业务输入为 `userText`、可选 `providerId` 和本地 `durationSeconds`。Prompt Writer 不得返回或控制时长、模型、seed、steps、guidance、运行时或文件地址。

## 运行目录与进程规则

- GUI 与 MCP 默认统一使用仓库根目录 `app-data`。
- 总控可在启动 MCP 子进程时通过 `TIMBRE_DATA_DIRECTORY` 覆盖数据根目录，通过 `TIMBRE_CONTROLLER_OUTPUT_ROOT` 注册交付根目录；两者必须是绝对路径。
- 同一数据根目录只允许一个 Timbre 运行实例持有，避免两个 ProjectDocument 写者和两套 GPU 调度器并存。
- 本轮不实现 HTTP/公网监听；stdio MCP 仍是外部入口。

## 实施顺序

### 1. 应用合同与恢复语义

- [x] 增加 `MusicJobSubmission`、`JobContext`、`ArtifactDeliveryRequest`、`DeliveredArtifact`。
- [x] 增加字段长度、ID、相对 WAV 路径和冲突策略校验。
- [x] 增加 `requestId` 幂等与冲突检测。
- [x] 重启时把遗留 `queued/running` 任务收敛为稳定的 `JOB_INTERRUPTED` 失败状态并持久化。

### 2. 安全产物交付

- [x] 在 application 定义产物交付 port，在 infrastructure 实现文件系统 adapter。
- [x] 根目录由可信进程配置注册；工具参数只引用 `rootId` 和相对路径。
- [x] 使用同目录临时文件、WAV 来源指纹复核和原子提交；失败清理 staging。
- [x] 覆盖成功、路径穿越、未知根、冲突和 replace 回滚测试。

### 3. 统一 composition root 与实例边界

- [x] 提供统一运行路径解析，GUI/MCP 默认共同使用 `app-data`。
- [x] 支持两个源码阶段环境变量覆盖，并拒绝相对根目录。
- [x] 增加同数据根单实例文件句柄保护，进程退出自动释放。
- [x] MCP 与 GUI 使用同一 Prompt Provider 元数据和 Windows Credential Manager 密钥。

### 4. MCP 外部编排 V1

- [x] 新增 `submit_music_job`、`submit_expert_music_job`、`get_capabilities`。
- [x] 补齐 `instrumentLayer` 输入 Schema 和新工具 output Schema。
- [x] 所有工具同时返回兼容文本 `content` 与机器可直接读取的 `structuredContent`。
- [x] 能力结果明确本地生成、Prompt-only 网络边界、轮询进度、交付根和预设。

### 5. 示例、文档和验证

- [x] 增加一个无第三方依赖的 stdio 总控调用示例。
- [x] 更新项目说明、1.1 本地记忆和本计划状态。
- [x] 运行 Rust 格式化、workspace 测试、JS/workspace 检查和 Python 语法检查。
- [x] 构建 release desktop 与 MCP server，刷新根目录测试用 `Timbre.exe`；不调用 bundle。

## 验收标准

1. 总控可提交带 `requestId/workflowId` 的专业或专家音乐任务并取得 `jobId`。
2. 重复相同请求不会重复生成；同 ID 不同负载稳定失败。
3. 总控只能写入启动时注册根目录中的安全相对 `.wav` 路径。
4. 成功结果含最终交付地址、SHA-256 和 bytes；交付失败不报告生成成功。
5. GUI/MCP 不再默认写入两套不同数据目录；同一数据根不能被两个进程同时持有。
6. 异常退出遗留任务重启后不会永久卡在 `queued/running`。
7. 专家调用测试证明远端仍只能返回 `prompt/lyrics`，所有生成和地址参数均由本地控制。
8. 既有 MCP 工具、桌面简单/专家模式和本地生成回归保持通过。

## 明确延后

- Named Pipe 常驻 `TimbreService` 与 GUI/MCP 双客户端架构。
- Streamable HTTP、多机器调用、身份认证和公网部署。
- 安装包、服务安装、签名、自启动和发布级运维。
- 由 AI 自动决定覆盖现有文件或执行任意文件管理操作。

## 完成记录

- `cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`cargo test --workspace --locked --offline` 通过；新增产物交付回滚定向测试随后通过。
- `npm.cmd run check:workspace`、265 项 JS 测试、桌面前端生产构建和 Python 示例语法检查通过。
- release MCP 进程 smoke 通过：11 个工具，编排 API `1.0`，公开 `controller` 交付根，专家网络边界为 `prompt-writer-text-only`。
- 根目录 `Timbre.exe` 已刷新并完成 5 秒启动/响应 smoke；大小 15,618,560 bytes，SHA-256 `da6b3e219a18cbe4aaa113611e67c4b8536cf6eac00f4239b330622386f6dcf5`。
- `target/release/timbre-mcp-server.exe` 大小 7,920,640 bytes，SHA-256 `d21ba08d7079ec954b1747c871a5a7e4bdf30462ce487f5d54aeab8597360ecd`。
- 本机 Rust 1.96.1 工具链没有适用的 `cargo-clippy` 组件，因此未擅自联网安装；这不影响上述格式化、编译和测试结果。
- 未执行 Tauri bundle、安装包、签名或发布流程。
