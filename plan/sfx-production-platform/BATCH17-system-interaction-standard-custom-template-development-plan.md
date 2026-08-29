# Batch 17 — 系统互动音效标准模板与自定义模板开发计划

## 1. 目标

在现有系统互动音效 Style DNA 与 qualification 之上提供两个正式入口：

1. **标准模板**：用户直接选择事件内容和已获资格风格，离线生成 WAV；
2. **自定义模板**：用户用自然语言描述内容和风格，解析为同一份结构化 event/style 后再生成 WAV。

两个入口必须共享同一 renderer、registry、qualification 和输出标准，不允许形成“标准模板稳定、自定义模板绕过质量门禁”的双栈。

## 2. 冻结范围

- 内容：`confirm`、`error`、`warning`、`notification`；
- 风格：16 个已取得 system-interaction production-ready 资格的 `--balanced` profile；
- 输出：48 kHz、双声道、24-bit PCM WAV、-8 dBFS peak；
- renderer：纯 Rust、离线、无 Python/CUDA、无模型和网络依赖；
- 当前形成 4 × 16 = 64 个稳定组合。

其余 112 个 palette profile 仍为 `registered_unqualified`，不得由标准、自定义或 AI 入口提前使用。

## 3. 严格 tagged contract

请求固定为 `mode=standard|custom`：

- standard：`standard` 必填、`custom=null`；
- custom：`standard=null`、`custom` 必填；
- unknown、遗漏、错误 casing、双 payload、非 nullable null、未来字段全部拒绝；
- public request 不包含 seed、steps、CFG、provider/model path 或 DSP 参数。

## 4. 自定义与 AI 边界

首版离线 fallback 使用 bounded semantic resolver，从描述中解析四类事件和 16 个已批准 archetype。正式 `SystemInteractionAiResolverPort` 同时建立：AI 只能返回 `{event_id, style_id}` suggestion，application 必须重新验证 qualification；AI 不生成音频、不控制 oscillator、包络、滤波、seed 或 runtime。

未知内容、多事件冲突、多风格冲突和未获资格 palette 均 fail-closed。未来接入已配置 AI provider 时，只替换结构化 resolver port，不更改 renderer 和质量合同。

## 5. Desktop 输出行为

- 标准和自定义使用同一面板及应用内 `<audio>` 播放器；
- Tauri raw IPC 返回 WAV bytes，在内存 Blob 中试听；
- 不自动打开浏览器、不写浏览器下载目录；
- 只有用户主动点击“导出 WAV”才触发下载；
- result 显示 resolved event、style、resolution engine 和 production-ready 状态。

## 6. 退出条件

1. Rust 64 组合全部生成唯一、byte-stable PCM24 WAV；
2. standard/custom strict DTO、Ajv 与 application 语义一致；
3. 本地 resolver 与 injected AI resolver 均只能选择已获资格 style；
4. raw audio IPC 返回 `application/octet-stream` bytes，不做 JSON byte array；
5. Desktop build 与 Tauri workspace check 通过；
6. 未接入的 AI provider 和 112 个 palette 不得被声称已完成。

