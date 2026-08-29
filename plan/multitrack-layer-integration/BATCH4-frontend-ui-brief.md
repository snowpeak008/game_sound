# BATCH4 · P4 简单模式 UI(最后一批,Codex 执行简报)

你是执行 worker。严格按本简报,不改 plan。本批做 **P4 = 产品入口(简单模式)**:给简单模式加一个"叠加真实乐器层"开关 + 3 预设选择,**默认关闭**,勾选后 `generateMusic` 带上 `instrumentLayer`。这是纯前端接线,P1-P3b 后端全通过,做完这批功能端到端可用。**只改 `apps/desktop/src/`;不改 crates/*(红线层已就绪);不改 workers/*。**

## 先完整读

- `plan/multitrack-layer-integration/00-overview.md`(总览 + 红线)
- `crates/application/src/generation.rs`:`InstrumentLayer{preset, gain_db}`(`serde(rename_all = "camelCase")`)、`INSTRUMENT_LAYER_PRESETS = ["warm-underscore", "epic-orchestral", "atmospheric-shimmer"]`(唯一合法 preset 白名单,顺序即定义顺序)、`default_layer_gain_db() -> -6.0`、`MusicGenerationParams.instrument_layer: Option<InstrumentLayer>`(校验:preset 必须在白名单、gainDb 必须在 -24.0..=0.0)
- `apps/desktop/src/ipc/generation.ts`:`MusicGenerationParams` 接口(第 20-32 行),`generateMusic()` 直接 `invoke` 传参,字段是 camelCase,与 Rust DTO 一一对应,目前没有 `instrumentLayer` 字段
- `apps/desktop/src/presets/music-presets.ts`:`SimpleMusicSelection` 接口、`buildSimpleMusicParams()` 组装最终 `MusicGenerationParams`
- `apps/desktop/src/components/SimpleMusicPanel.tsx`:简单模式表单组件,风格/情绪/时长/人声音色四个下拉 + 提交

## 背景

- 后端(P1 层 worker、P2 DTO 契约、P3a 层 worker 产品混音模式、P3b infra 两段编排)全部完成并通过 leader 验收 + 用户耳验。
- `MusicGenerationParams.instrument_layer` 是可选字段,不传等于 `None`(单段路径,行为不变);传了且合法 → infra 走两段编排(AceStep→暂存 bed→层 worker 叠混→成品)。
- 只需前端在用户"勾选叠加"时构造这个可选字段,不勾选就完全不传,不影响任何现有路径。

## 做什么

### 1. `apps/desktop/src/ipc/generation.ts`
在 `MusicGenerationParams` 接口里加:
```ts
export interface InstrumentLayerParams {
  readonly preset: string;
  readonly gainDb: number;
}
```
并在 `MusicGenerationParams` 加 `readonly instrumentLayer?: InstrumentLayerParams | null;`(可选,不传时字段完全省略,不要传 `null`——Rust 端 `Option` 默认走 `#[serde(default)]`,省略字段即 `None`,构造时用 spread 条件式省略字段,不要显式赋 `undefined`/`null`)。

### 2. `apps/desktop/src/presets/music-presets.ts`
- 加一份前端预设常量,与 Rust `INSTRUMENT_LAYER_PRESETS` 顺序、id 逐字一致(硬编码即可,不必跨语言共享):
```ts
export const INSTRUMENT_LAYER_PRESETS = [
  { id: "warm-underscore", label: "温暖底衬", description: "钢琴+弦乐群 sustain+木管铺层,温暖场景铺底" },
  { id: "epic-orchestral", label: "史诗管弦叠层", description: "弦乐群+铜管群+定音鼓+镲,史诗场景加厚" },
  { id: "atmospheric-shimmer", label: "氛围光泽", description: "氛围 pad+竖琴+glockenspiel 点缀,氛围场景铺底" },
] as const;
export const INSTRUMENT_LAYER_DEFAULT_GAIN_DB = -6.0; // 必须与 Rust default_layer_gain_db() 一致
```
（三条描述可参考 `plan/phase2-expansion/BATCH6-instrument-enrich-brief.md` 的温暖/史诗/氛围三场景措辞,不必逐字照抄。）
- `SimpleMusicSelection` 加两个可选字段:`readonly instrumentLayerEnabled: boolean;`、`readonly instrumentLayerPreset: string;`(默认值在 `SimpleMusicPanel.tsx` 里给,`instrumentLayerEnabled` 默认 `false`,`instrumentLayerPreset` 默认 `INSTRUMENT_LAYER_PRESETS[0].id`)。
- `buildSimpleMusicParams()` 收尾组装返回对象时,若 `selection.instrumentLayerEnabled`,加上 `instrumentLayer: { preset: selection.instrumentLayerPreset, gainDb: INSTRUMENT_LAYER_DEFAULT_GAIN_DB }`;若未勾选,返回对象里完全不含 `instrumentLayer` 键(用条件展开 `...(enabled ? { instrumentLayer: {...} } : {})`,不要给 `undefined` 值的键——`invoke` 序列化可能仍会带上 key,DTO 是 `deny_unknown_fields` 但这里是可选字段的省略,行为上通常没问题,但优先用条件展开避免任何歧义)。

### 3. `apps/desktop/src/components/SimpleMusicPanel.tsx`
- `DEFAULT_SELECTION` 加 `instrumentLayerEnabled: false, instrumentLayerPreset: INSTRUMENT_LAYER_PRESETS[0].id`。
- 表单里加一个开关(checkbox 或等价控件)"叠加真实乐器层"+ 简短说明文案(例如"在 AI 音乐之上叠一层真实采样铺底,增强质感"),默认不勾选。
- 开关旁/下方加一个预设下拉(3 项,用 `INSTRUMENT_LAYER_PRESETS` 渲染 label),仅在开关勾选时可交互(`disabled={!selection.instrumentLayerEnabled || controlsDisabled}`,未勾选时可以置灰但仍显示,不必隐藏)。
- 两个控件的 `onChange` 都要更新 `selection` 对应字段并 `setSubmitState({ status: "idle" })`(与现有四个下拉的模式一致)。
- 不改任何现有字段/下拉的行为,不改风格/情绪/时长/人声音色四个既有控件。

### 4. `apps/desktop/src/components/SimpleMusicPanel.css`(如需要)
为新增开关+下拉补最小必要样式,复用现有 `.form-field` 之类既有 class 命名风格,不引入新的设计系统或大改版式。

## 红线(本批必须守)

- **不改 crates/*、workers/***(后端已就绪,契约不变)。
- **不改 ExpertMusicPanel.tsx**(专家模式 AI 自动选预设是未规划的后续,本批不做)。
- **默认关闭**:任何现有调用路径(不勾选开关)必须与改动前完全一致地不带 `instrumentLayer` 字段。
- preset id 必须逐字匹配 Rust `INSTRUMENT_LAYER_PRESETS` 三项,不得新增/改名/拼错(会被 DTO allowlist 拒绝)。
- gainDb 固定用 `-6.0`(与 Rust 默认值一致),本批不做 gain 的 UI 调节(超出范围)。
- 不碰 `apps/desktop/src-tauri/*`(Tauri 命令层已就绪,前端只是新增字段透传)。
- 不 commit,产物留 leader 验收。

## 验收(我会亲自跑)

1. `pnpm -C apps/desktop tsc --noEmit`(或项目既有类型检查命令)通过。
2. 手动/脚本验证:`buildSimpleMusicParams({ ...DEFAULT_SELECTION, instrumentLayerEnabled: false })` 返回对象不含 `instrumentLayer` 键;`instrumentLayerEnabled: true, instrumentLayerPreset: "epic-orchestral"` 时返回 `instrumentLayer: { preset: "epic-orchestral", gainDb: -6 }`。
3. 若项目有针对 `SimpleMusicPanel`/`music-presets` 的既有单测(非 App.tsx 结构快照那 101 个过时测试),跑一下相关测试确认不回归;新增测试可选但非强制。
4. 能启动桌面 dev 环境的话,实际点一下简单模式:不勾选→按钮生成→和之前行为一致;勾选+选预设→提交后确认走到了 `generate_music`(能看到 job 排队即可,不强求跑完整 AceStep+层 worker 真实生成——那已在 P3b 端到端验证过)。跑不动就如实说明,不要伪造截图/日志。

## 交付

- 产物不 commit,留我验收。
- PTY 报告:改动文件清单、`tsc`/测试结果、手动验证的 3 个组装场景结果、UI 是否实测跑通(或未跑的原因)。
- 遇 plan 与现状不符 → 停下报告,不擅改 plan、不碰后端红线、不放宽 preset allowlist。
