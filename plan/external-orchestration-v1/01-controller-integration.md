# Timbre 外部控制器接入说明 V1

> 日期：2026-08-09  
> 传输：stdio MCP / newline-delimited JSON-RPC 2.0  
> 编排 API：`1.0`

## 角色与生命周期

总控制软件是 MCP Host。它启动 `target\release\timbre-mcp-server.exe` 子进程、持有 stdin/stdout、提交任务、轮询状态并消费最终产物地址。Timbre 是音乐生成节点，负责本地校验、本地 GPU 串行生成、ProjectDocument 记录和受控 WAV 交付。

总控启动子进程前设置：

- `TIMBRE_CONTROLLER_OUTPUT_ROOT`：总控接入时应显式设置的绝对输出根，工具参数不能更改它；未设置时仅为源码调试回退到数据根下的 `exports`。
- `TIMBRE_DATA_DIRECTORY`：可选的绝对数据根；未设置时为仓库根目录 `app-data`。

同一数据根同一时刻只能被一个 Timbre GUI 或 MCP 进程占用。总控退出时应关闭 stdin 并等待子进程退出；需要强制停止时，应终止自己创建的子进程，不扫描或结束其他 Timbre 进程。

## 调用顺序

1. 发送 MCP `initialize`，再发送 `notifications/initialized`。
2. 调用 `get_capabilities`，确认 `apiVersion=1.0`、`managedArtifactDelivery=true` 且 `deliveryRootIds` 包含 `controller`。
3. 调用 `submit_music_job` 或 `submit_expert_music_job`，保存返回的 `jobId`。
4. 用 `get_job({jobId})` 轮询，直到 `succeeded`、`failed` 或 `cancelled`。
5. 成功时消费 `result.deliveredArtifact`；失败时记录 `error.code` 和 `error.message`。

所有 MCP 工具结果都同时提供：

- `structuredContent`：总控优先读取的 JSON 对象或数组。
- `content[0].text`：与前者内容相同的 JSON 文本，用于兼容旧 Host。

## 专业参数提交

`submit_music_job` 的 `arguments`：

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

- `requestId`：1–128 字节，只允许 ASCII 字母、数字、`.`、`_`、`-`；它是幂等键。
- `workflowId`：可选，格式同上，用于总控归组。
- `params`：Timbre 本地音乐参数；不能包含模型路径、运行时或输出地址。
- `delivery.rootId`：V1 只能使用能力查询公开的 `controller`。
- `delivery.relativePath`：不超过 512 字符的安全相对 `.wav` 路径；禁止绝对路径、盘符、UNC、`..`、Windows 设备名和非法字符。
- `conflictPolicy`：`fail`（默认，不覆盖）或由总控明确指定的 `replace`。

相同 `requestId`、工作流、参数和交付请求会返回第一次的 `jobId`，不会重复排队。相同 ID 搭配任何不同负载会返回 `GENERATION_REQUEST_CONFLICT`。

## 专家描述提交

`submit_expert_music_job` 的业务字段改为：

```json
{
  "requestId": "workflow-42-expert-01",
  "workflowId": "workflow-42",
  "userText": "写一段克制、温暖、无歌词的管弦氛围音乐",
  "durationSeconds": 60,
  "providerId": "optional-provider-id",
  "delivery": {
    "rootId": "controller",
    "relativePath": "audio/background/expert-theme.wav"
  }
}
```

专家模式的联网边界没有扩大：只把用户文字交给已配置 Prompt Writer，并且只接受远端 `prompt`/`lyrics` 文本。时长、seed、steps、guidance、模型、运行时、支撑层、文件地址和音频生成全部由 Timbre 本地控制。相同专家请求会在联网前命中幂等记录，避免重复调用 Prompt Writer。

## 成功结果

`get_job` 成功状态的关键结构：

```json
{
  "jobId": "music-...",
  "context": {
    "requestId": "workflow-42-music-01",
    "workflowId": "workflow-42",
    "delivery": {
      "rootId": "controller",
      "relativePath": "audio/background/theme.wav",
      "conflictPolicy": "fail"
    }
  },
  "kind": "music",
  "status": "succeeded",
  "progress": 1.0,
  "stage": "complete",
  "result": {
    "wavPath": "...Timbre internal generated WAV...",
    "deliveredArtifact": {
      "rootId": "controller",
      "relativePath": "audio/background/theme.wav",
      "path": "D:\\ControllerOutput\\audio\\background\\theme.wav",
      "bytes": 17280044,
      "sha256": "...64 lowercase hex characters..."
    }
  },
  "error": null
}
```

总控应把 `deliveredArtifact.path` 视为最终交付地址，同时保存 `bytes` 与 `sha256` 做资产登记。`wavPath` 是 Timbre 内部事实源产物，不应替代交付地址。交付失败时整个 Job 状态为 `failed`，不会伪报生成成功。

## 可运行示例

构建：

```powershell
cargo build --release --offline -p timbre-mcp-server
```

专业模式调用：

```powershell
python tools/mcp/timbre_stdio_client.py `
  --output-root D:\TimbreControllerOutput `
  --prompt "cinematic ambient orchestral music" `
  --relative-path "audio/background/theme.wav" `
  --duration-seconds 60
```

专家模式在上述命令后添加 `--expert`；如不使用默认 Prompt Provider，再添加 `--provider-id <id>`。示例客户端只使用 Python 标准库，并负责 initialize、提交、轮询、超时取消和子进程退出。

## 当前明确未实现

- HTTP、网络监听、多机器传输和身份认证。
- 常驻 Named Pipe 服务及 GUI/MCP 同时连接一个服务进程。
- 由调用方传任意绝对输出路径、模型路径、SFZ 路径、命令或可执行文件。
- 安装包、服务安装、自启动、签名与发布运维。
