# Timbre

Timbre 0.2.0 是 Windows 本地音乐与音效生成工作台。音乐支持简单模板和专家描述两种入口；专家模式联网只写 Prompt，AceStep、Stable Audio 3、SFZ 支撑层和全部音频生成始终在本机执行。

它也可以作为总控制软件下属的音乐生成节点运行：控制器通过 stdio MCP 提交带幂等键的音乐任务、轮询进度，并让 Timbre 把最终 WAV 安全交付到进程启动时注册的输出根目录。

## 技术基线

- 产品与包版本统一为 `0.2.0`。
- 桌面端采用 Tauri、React 与 TypeScript；核心边界由 Rust workspace 承载。
- schema、worker 与工具链均在仓库内维护；音频生成链路以本地、可复现执行为约束。

## 固定边界

- 只处理音频，不包含视频功能。
- 仅专家模式 Prompt Writer 可访问用户配置的文本接口；禁止远程生成音频、下载模型、遥测、在线更新与网络 fallback。
- Prompt Provider API Key 存入 Windows Credential Manager，不写 JSON，不经 IPC 返回明文。
- 项目代码和 Unity UPM 包按专有软件管理。
- `ProjectDocument` 是编辑事实源；其他组件只能消费或投影。
- 当前只做源码开发；根目录 `Timbre.exe` 用于测试启动，不构建安装包。

## 本地校验

```powershell
cargo check --workspace --offline
npm run check:workspace
npm test
```

## 外部控制器调用

先构建源码阶段的 MCP server：

```powershell
cargo build --release --offline -p timbre-mcp-server
```

总控应把 `target\release\timbre-mcp-server.exe` 作为 stdio 子进程启动，并设置：

- `TIMBRE_CONTROLLER_OUTPUT_ROOT`：总控允许 Timbre 写入的绝对目录。
- `TIMBRE_DATA_DIRECTORY`：可选的 Timbre 数据绝对目录；默认是仓库根目录 `app-data`。

当前音乐入口为 `preview_music_arrangement_v2`、`submit_music_v2`、`submit_expert_music_v2` 和 `list_music_candidates_v2`；音效入口为 provider-neutral 的 `submit_sfx_production` 及其只读 review/route 查询。`get_capabilities` 返回当前能力边界，`tools/list` 返回精确输入输出 schema。旧 `submit_music_job`、`submit_expert_music_job`、`generate_music` 与 `generate_sfx` 已删除，不再提供兼容旁路。

同一数据目录同一时刻只能由一个 Timbre 进程持有。因此源码阶段运行 MCP server 时，应先退出占用相同数据目录的桌面端；未来常驻服务与 GUI/MCP 双客户端架构不在本轮范围内。

未经权利与许可证审查，不得向仓库提交模型权重、社区音色、用户音频或受限素材。
