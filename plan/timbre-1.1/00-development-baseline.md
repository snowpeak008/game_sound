# Timbre 1.1 源码开发基线

> 日期：2026-08-08  
> 状态：本轮功能、全量回归与根目录测试启动程序均已完成。  
> 范围：源码开发；不制作安装包、MSI、签名包或发布材料。

## 用户确认的边界

1. 专家模式的联网能力只能写 Prompt。远端输入是用户的音乐描述，远端输出严格限定为 `prompt` 与 `lyrics` 文本。
2. 时长、BPM、调性、steps、guidance、seed、structure、instrumental、LM thinking、AceStep 模型和运行时全部由本地代码决定并校验。
3. 禁止远程音频生成、远程模型选择、音频/模型 URL、在线下载、网络 fallback 与遥测。
4. 当前开发身份为 Timbre `1.1.0`。
5. 8 种独唱、6 种合唱和真实乐器实验进入 1.1 产品代码。
6. 根目录只保留一个便于测试的 `Timbre.exe`；Tauri `bundle.active` 保持 `false`。

## 已实现

- Prompt Writer 端口替代泛化 AI chat 端口；远端响应使用 `deny_unknown_fields`，只有 `prompt`/`lyrics`。
- 专家生成在联网完成后由本地补齐全部生成参数；远端多余参数会被拒绝。
- Provider 列表 IPC 使用脱敏 DTO，只返回 `hasApiKey`；API Key 存入 Windows Credential Manager，元数据 JSON 不含密钥，并支持旧明文格式的一次性迁移。
- 简单模式提供 1 个纯器乐、8 个独唱和 6 个合唱选项；所有人声/合唱请求在 Rust 权威校验层强制 `lmThinking=true`。
- 本地支撑层提供 5 个封闭预设：`warm-underscore`、`epic-orchestral`、`atmospheric-shimmer`、`organic-rhythm`、`sacred-choral`。
- 5 套预设覆盖 16 件已授权映射乐器；调用方不能传 `instrument_id`、SFZ/可执行文件路径或命令。SSO 采样合唱只作为 `sacred-choral` 的非歌词背景层，所有 stem 均 `exposed_solo=false`。
- `organic-rhythm` 与 `sacred-choral` 已经真实本地 SFZ 渲染为 12 秒、48 kHz、立体声 PCM24 验证样音及审计清单。

## 收口门槛

- Rust workspace 测试、JS 测试、前端 TypeScript/Vite 构建全部通过。
- Prompt Writer 边界、API Key 不落盘/不出 IPC、人声 LM thinking、5 套支撑预设均有自动化回归。
- release 桌面二进制构建成功并复制到项目根目录 `Timbre.exe`；不调用 Tauri bundle。
- 更新 `AI_README.md`、`PROJECT.md` 与 `knowledge/ai_memory/INDEX.md`，使后续会话不会回退到 1.0 或“专家 AI 可控制参数”的旧结论。

## 2026-08-08 验证结果

- `cargo test --workspace --offline`：通过；唯一 ignored 项是需要空闲 NVIDIA GPU 的真实 SA3 集成测试。
- `npm.cmd test`：265 项，264 通过，0 失败，1 项因 Windows 符号链接环境跳过。
- `npm.cmd run check:workspace`：通过；`apps/desktop` 的 TypeScript/Vite release 前端构建通过。
- instrument-layer Python 单元测试：3/3 通过。
- 两套新增预设真实渲染通过：`organic-rhythm` SHA-256 `c16e5beb92b7cd91eff10932a709559488cc3e80146df15c3c98c88bc361ef70`；`sacred-choral` SHA-256 `700d08165b8ce14d5cd64f43883322f1a4586995fd273d9cba69abc056b72d3b`。
- `cargo build --release --offline -p timbre-desktop`：通过。桌面 crate 默认启用 `custom-protocol`，直接 release 构建会内嵌 `frontendDist`，不会访问 Vite `devUrl`。根目录 `Timbre.exe` 为 15,569,408 bytes，SHA-256 `56f2747f8d7a0c5b9f4d6efd39e2dab4a93f2114d0c64618cf1b20a86160fac7`，与 `target/release/timbre-desktop.exe` 完全一致。
- WebView 正文级 smoke：页面 URL `http://tauri.localhost/`，标题 `Timbre`，`readyState=complete`，1.1 主界面文本已渲染，`UsesViteDevServer=false`。
