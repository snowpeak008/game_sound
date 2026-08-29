# Timbre 0.1 AI 项目导读

> 本文件是 AI 助手进入 Timbre 仓库后的通用入口。

## 会话入口

1. 先阅读本文件和根 `AGENTS.md`。
2. 若 `knowledge/ai_memory/INDEX.md` 存在，再读取其中的跨会话记忆；当前仓库可能不包含该可选目录。
3. 工作区可能包含用户或迁移留下的未提交内容；只修改当前任务范围内文件，不重置、不覆盖、不删除不明内容。

## 项目说明

- 项目名称：Timbre。
- 当前身份版本：`0.1.0`（源码开发阶段，不做安装包）。
- 项目用途：Windows 本地音乐与音效生成工具，也可作为总控制软件下属的 stdio MCP 音乐生成节点。简单模式使用内置模板，专家模式可调用用户配置的 Prompt Writer；AceStep、Stable Audio 3、SFZ 支撑层和全部音频生成始终在本地运行。
- 技术入口：`apps/desktop`、`crates/`、`packages/`、`schemas/`、`workers/`、`tools/` 和 `unity/`。
- 历史与法务区域：`.project-evidence/`、`.claude/`、`licenses/`；除任务明确授权外不得改写。
- 缓存与工具链：`offline-cache/` 及既有本地运行时资产不得擅自更新或下载。
- 基础校验：`cargo check --workspace --offline`、`npm run check:workspace`、`npm test`。
- 外部编排 V1：`submit_music_job` / `submit_expert_music_job` 使用 `requestId` 幂等，产物只能交付到进程注册根目录下的安全相对 `.wav` 路径；合同见 `plan/external-orchestration-v1/01-controller-integration.md`。

## 开发规则

- 项目代码和 Unity UPM 包按专有软件管理；不要引入未审批的许可证、模型权重、社区音色、用户音频或受限素材。
- 联网边界只允许专家模式的 Prompt Writer 发送用户描述并接收 `prompt`/`lyrics` 文本。严禁远程音频、远程模型、运行参数控制、在线下载或网络 fallback。
- Prompt Provider 的 API Key 只存入 Windows Credential Manager；JSON 与 IPC 只能暴露 `hasApiKey`，不得序列化、日志输出或回传明文。
- `ProjectDocument` 是编辑事实源；UI、SQLite、worker 和 Unity 只能消费或投影，不得形成第二事实源。
- 时间统一使用 48 kHz integer sample frame；所有公开合同需 schema 化并做跨语言 round-trip。
- FFmpeg 调用必须使用 argv/staging/验证/原子提交；不经 shell 拼接用户路径。
- AI worker 串行加载，模型/权重/运行环境必须记录 revision、bytes、SHA-256、SBOM 和许可结论。
- 模型下载、探测和可复现运行环境只能放在项目内 `offline-cache/staging/` 或正式外部 ModelPack 根；不得再创建项目外的 `model-runtime-staging` 或把项目运行所需模型散落在其他工作目录。
- 英文 TTS 禁止 eSpeak/GPL fallback；OOV 必须阻断并给出位置，不得猜读或跳词。
- 人工门禁不可由 AI 代办：gated 条款、盲听、法律审批、管理员网络规则、签名和发布都必须停下等用户操作。
- 不修改历史证据、法务快照、模型缓存、离线缓存或既有运行时工具链，除非任务明确授权。
