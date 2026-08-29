# 纯乐器轨探针(最短验证)

> 目的:用最短路径产出可试听的 ~20s **纯真实乐器** WAV,让用户判断"采样渲染的真实乐器轨能到什么程度"。
> 这是探针,不是建引擎。只测**一个变量:采样音色的真实度天花板**。不碰 app 源码,不 commit。

## 方法论红线(必须遵守)

- **隔离变量**:20s 编排用**代码写死的固定 MIDI**(手写和弦+旋律),**不做自动作曲**。用户听到的好坏必须能归因到"采样音色",不能被作曲质量污染。
- **不 cherry-pick**:渲**两段**,给用户看真实范围:
  1. **强项段**:钢琴 + 弦乐群(+ 轻低音),简单情绪化和声进行(采样最能装真)。
  2. **弱项段**:独奏暴露乐器(独奏大提琴或小提琴)走一条旋律 + 轻伴奏(采样恐怖谷重灾区)。
- 全部产物放 `spike/instrument-track/` 下,别动 apps/crates。

## 技术路径(Codex 自选能在本机 Windows 真跑起来的那条)

`代码生成 20s MIDI → soundfont 合成 → WAV`

- **MIDI 生成**:python(mido / pretty_midi),via uv 环境。
- **渲染引擎**:优先选**能在这台 Windows 上真正装上并跑通**的那条:
  - 选项A:fluidsynth 二进制 + pyfluidsynth / midi2audio;
  - 选项B:`tinysoundfont`(自带合成器,免装原生 fluidsynth,可能更省事);
  - 哪个先跑通用哪个,别在装不上的那条上耗。
- **音色库(SF2/SF3)**:选**许可宽松、可商用**的,如 FluidR3_GM(MIT 类)或 GeneralUser GS。**必须记录所选 soundfont 的名称+许可证+来源**(本项目 license 纪律)。
- 本机现状:无 fluidsynth、无 soundfont、无 mido/pretty_midi,均需安装/下载。若下载被网络/gate 阻断,**停下如实回报**,别硬凑。

## 参数

- 时长每段 ~20s;44.1kHz;立体声 WAV。
- 拍速/调性任选一个悦耳的(如 ~72–90 BPM,小调情绪)。
- 两段可用同一和声骨架,只换配器,便于对比。

## 交付与回报

- 输出:`spike/instrument-track/strong.wav`、`spike/instrument-track/solo.wav`(命名随意但要能分清强项/弱项)。
- 一份简短 README:用了什么引擎+什么 soundfont+许可证+来源、怎么播放、每段配器是什么。
- 回报给 Leader:两个 WAV 路径、引擎/音色库/许可证、安装过程有无坑、以及你自己听下来的一句话评价。
- **不要 commit**。不要碰 AI/生成源码。拿不准就停下问 Leader。
