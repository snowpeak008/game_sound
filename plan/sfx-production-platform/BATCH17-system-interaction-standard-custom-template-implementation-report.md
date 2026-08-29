# Batch 17 — 系统互动音效标准/自定义模板实施报告

## 1. 结果

标准模板和自定义模板的第一版可运行闭包已完成。

- 标准模板：选择 4 类内容之一和 16 个已批准风格之一，直接在 Rust 内生成 WAV；
- 自定义模板：描述内容与风格，先解析为 event/style，再调用同一 renderer；
- Desktop 在应用内直接播放；导出必须由用户显式点击；
- 不依赖 Python、虚拟环境、CUDA、音效模型或网络。

## 2. 实现边界

Rust `SystemInteractionTemplateService` 固定 qualification registry hash，并仅接受 16 个 `--balanced` style ID。renderer 使用与 Batch 16 正式矩阵一致的事件 grammar、Style DNA 声源/瞬态/包络/调制/空间/尾音结构，输出 48 kHz stereo PCM24 WAV。

自定义入口当前默认使用 `deterministic_text_v1` bounded resolver；同时已经实现可注入 `SystemInteractionAiResolverPort`。配置 AI 后，AI 只能建议 event/style，Rust 再次检查 style 是否 production-ready。测试确认 AI 建议 `luxury_glass--spacious` 等未获资格 palette 会被拒绝。

## 3. Desktop

`SfxProductionPanel` 新增独立系统互动模板区域：

- 标准模板 tab：内容和风格下拉选择；
- 自定义模板 tab：语言和自然语言描述；
- “直接生成 WAV”同时获取严格 resolution 和 raw WAV bytes；
- bytes 只转换为内存 `audio/wav` Blob；
- 页面显示播放器和“主动导出 WAV”，不自动浏览器下载。

旧的 model-independent candidate 表单保留，系统互动 deterministic route 不再受未获资格生成模型 provider blocker 影响。

## 4. 合同与测试

- application full：155 passed（136 unit + 19 integration）；
- IPC full：15 passed；
- Batch 17 Ajv/Desktop/Tauri Node：3 passed；
- 64 个 standard 组合全部 unique、byte-stable；
- custom local resolution、AI structured resolution、ambiguous/unsafe/unqualified mutations 通过；
- `cargo check --workspace --locked --offline`：PASS；
- `npm run check:workspace`：PASS；
- Desktop production build：PASS，55 modules transformed；
- `git diff --check`：PASS。

## 5. 当前未完成内容

- 尚未把用户配置的真实 AI provider composition 注入 `SystemInteractionAiResolverPort`；当前自定义模式可用的是本地 bounded resolver；
- 112 个非 balanced palette 尚未取得 production qualification；
- 标准内容当前仅四类系统事件，后续可版本化增加 hover、toggle、open、close、delete、progress、achievement 等事件；
- 还未新增项目素材库的 durable asset 保存；当前是内存试听和用户主动 WAV 导出。
