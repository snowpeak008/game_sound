# 纯乐器轨探针 v2 —— 免费分层 SFZ 库复测

> 第一版用免费 GM 库(GeneralUser GS)音色太假,尤其暴露独奏。v2 升级到**有真发音的免费分层 SFZ 库**,用开源引擎 **sfizz** 无头渲染,同曲同编排做 A/B,回答:免费分层库能否把暴露独奏救过可信及格线。
> 仍是探针,不建引擎。不碰 uv.toml/apps/crates,不 commit。

## 为什么是 SFZ + sfizz(架构约束,别偏离)

- 终极目标是"自动生成管线",所以库必须能被**代码无头驱动**。SFZ(sfizz 有命令行渲染)符合;VST 插件(LABS/BBCSO)进不了自动管线,**本次不碰**。
- sfizz 相比第一版 TinySoundFont 的升级点:能吃 velocity 分层、round-robin、legato/keyswitch 发音——这正是让暴露独奏可信的关键。

## 渲染引擎

- **sfizz**(开源 SFZ 引擎)。用其无头渲染 CLI(如 sfizz_render)把 MIDI→WAV。取 Windows 构建;直链下载,不走 uv。
- 装/下被挡就停下如实回报,别硬凑、别改离线配置。

## 采样库(免费、SFZ 格式、记录许可证+来源)

- **弱项复测(重点投入)**:**Virtual Playing Orchestra**(免费 SFZ,含 solo violin/cello 的 **legato 连奏 + sustain** 发音)。目标:救活上一版露馅的暴露独奏。
- **强项升级**:**Salamander Grand Piano**(CC-BY,16 层力度 + release 采样)。
- 体积控制:**只下需要的乐器子集**(独奏弦乐 + 钢琴),别拉整库,省时间和磁盘。

## 渲染内容(复用 v1 的 MIDI,做公平 A/B)

- `solo_v2.wav` = 复用 `spike/instrument-track/solo.mid`(暴露独奏旋律 + 轻钢琴伴奏),换 VPO legato 弦乐 + Salamander 钢琴渲染。
  - **关键**:要让 legato 真正触发(靠 keyswitch / CC / 库默认 legato 模式)。这是本次成败核心,重点调,并在回报里明说 legato 到底有没有生效。
- `strong_v2.wav` = 复用 `spike/instrument-track/strong.mid`,用 Salamander 钢琴 +(VPO 弦乐 section/群奏,没有 section 就分层叠 solo)渲染。
- 产物放 `spike/instrument-track-v2/`,**保留 v1 文件不动**,便于 A/B。

## 交付与回报

- 两个 WAV 绝对路径(v2),以及和 v1 对应文件的对照说明。
- sfizz 版本;每个库的名称 + 许可证 + 来源 URL(project license 纪律)。
- **legato 是否真触发**(有/无/部分),这决定结论。
- 下载体积、安装有无坑;若被挡在哪一步。
- 你自己听下来一句话:v2 vs v1,暴露独奏有没有过可信及格线。
- 不要 commit。拿不准就停下问 Leader。
