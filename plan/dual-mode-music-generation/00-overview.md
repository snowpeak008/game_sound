# Timbre 双模式音乐生成 — 开发设计总览

> 1.1 实施修订（2026-08-08）：专家模式联网能力仅为 Prompt Writer，远端只允许返回 `prompt`/`lyrics` 文本；时长、BPM、调性、steps、guidance、模型、运行时与音频全部由 Timbre 本地控制。下方“AI 翻译成参数”的旧设计表述仅作历史背景，不能作为当前实现依据。当前权威基线见 `plan/timbre-1.1/00-development-baseline.md`。

> 目标：让**普通用户自助生成**我们手搓那种高质量交响乐，不再必须 AI（Claude/Codex）介入手搓 job 参数。
> 产出粒度：到"改哪些文件、加哪些字段"级，可直接分批派实现。
> 本轮只出设计，不写代码。

## 背景结论（来自代码调查，2026-08-04）

1. **质量地基已现成**：Rust 基础设施层已把 `dit=acestep-v15-sft`、`offload_to_cpu=true`、`GPU VAE`、`quantization=none`、CoT 全开**写死为默认**（`crates/infrastructure/src/generation_engine.rs` worker_request 行 155-201）。turbo 永远进不来（符合硬红线 [[music-must-use-sft-not-turbo]]）。
2. **用户差的不是配置，是"会不会写 prompt"**：GUI 能填 caption/lyrics/steps/guidance，但普通用户不会写"高密度英文 caption + 铺时间轴的段落标签 + 合唱放高潮"（正是我们手搓的价值 B 类）。
3. **两个真实短板**：
   - GUI 默认 **steps=8、guidance=1**（快出垃圾档），不是我们验证的 60-80 / 8-9。
   - `instrumental` 被 lyrics 文本绑架（必须 lyrics 恰好 `[Instrumental]` 才纯器乐），无独立开关——用户会踩我们踩过的坑。

## 双模式定义（用户已拍板）

| 模式 | 交互 | 是否需外部 AI | 面向 |
|---|---|---|---|
| **简单模式** | 用户做选择题（风格×情绪×时长×要不要人声/合唱）→ 出**模板音乐** | ❌ 不需要 | 完全不懂的小白 |
| **专家模式** | 用户说一句/多句话 → **AI 翻译**成专业 caption/lyrics/参数 → **全自动一键生成**（不展示中间 prompt，用户已定） | ✅ 需要，接用户自配的 AI provider | 想自由描述的人 |

> 专家模式 = **全自动一键出**（用户拍板：AI 翻译完直接生成，不展示/不给改中间 caption+lyrics）。

## 四大工作块（依赖顺序）

```
[块1] 参数地基修正 ──┬──> [块2] 简单模式(预设库)
 (两模式共同地基)    └──> [块3] 专家模式(Provider配置 + AI翻译层)
                                      │
                    [块4] 前端双模式 UI 重构 <──┘
```

- **块1｜参数地基**：把写死的关键参数提升为可传字段 + 修默认值 + instrumental 独立开关 + offload 随时长联动。**这是两模式的共同地基，必须先做。** 详见 `01-param-foundation.md`。
- **块2｜简单模式**：预设库（风格模板 = 调好的 caption+lyrics 结构+参数），用户选择题 → 填模板 → 走块1的生成。**零外部 AI 依赖。** 详见 `02-simple-mode.md`。
- **块3｜专家模式**：Provider 配置体系（参考 CC-Panes，砍编排包袱）+ AI 翻译层（人话→job 参数）。详见 `03-expert-mode-provider.md` + `04-ai-translation-layer.md`。
- **块4｜UI**：前端模式切换 + 简单模式选择器 + 专家模式输入框 + Provider 设置页。详见 `05-frontend-ui.md`。

## 现有架构分层（改动都落在这些层）

```
apps/desktop/src/App.tsx (前端表单)         ← 块2/3/4 加 UI
apps/desktop/src/ipc/generation.ts (IPC契约) ← 块1 扩 MusicGenerationParams
crates/application/src/generation.rs         ← 块1 扩 struct；块3 加翻译 use-case
crates/infrastructure/src/generation_engine.rs ← 块1 解除硬编码
crates/mcp-server/src/lib.rs                 ← 块1 扩 MCP schema
[新] crates/*/provider.rs                    ← 块3 Provider 实体+持久化+HTTP调用
[新] presets/*.json (或 crate 内嵌)          ← 块2 预设库
```

## 分批建议（每批可独立派 Codex）

1. **批1 = 块1 参数地基**（最小改动、立刻让手动 GUI 能出好曲、解 instrumental 坑）——建议先做，见 `01`。
2. **批2 = 块2 简单模式**（依赖批1）。
3. **批3 = 块3 Provider 体系**（独立，可与批2并行）。
4. **批4 = 块3 AI 翻译层**（依赖批3 + 批1）。
5. **批5 = 块4 UI 整合**（依赖前面全部）。

各块详细"改哪些文件加哪些字段"见同目录分文件。
