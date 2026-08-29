# 纯乐器轨探针 v2

本目录是一次性探针，不是产品音频引擎。它复用 v1 的 `solo.mid` / `strong.mid`，
通过 Windows 版 `sfizz_render` 离线渲染 SFZ，再生成 48 kHz、立体声、24-bit PCM WAV。
v1 的 MIDI 和 WAV 哈希在渲染前后相同；完整证据见 `render-report.json`。

## 产物

- `solo_v2.wav`：20.000 s，5,760,044 bytes，SHA-256
  `fff92ace8ad1028262d26755b380bc8870ca748199620fcaebb944e7005cb7a9`
- `strong_v2.wav`：20.000 s，5,760,044 bytes，SHA-256
  `2b244d310325d01f374c2ca96dc16e6ceb2ad4a57a600de88af3da3d6734f383`
- 两个文件均为 48,000 Hz / stereo / PCM 24-bit；峰值 -1 dBFS，检测到的削波样本为 0。

## 渲染器

- sfizz release：`1.2.3`
- Windows 构建直链：
  <https://github.com/sfztools/sfizz/releases/download/1.2.3/sfizz-1.2.3-win64.zip>
- release 页面：<https://github.com/sfztools/sfizz/releases/tag/1.2.3>
- 使用的 CLI：`vendor/sfizz-1.2.3-win64/bin/Release/sfizz_render.exe`
- CLI SHA-256：
  `655a7a0da623bedbe67687b2d9f6fc7d257406733160e1b3bca13a09d6e496fd`
- sfizz 许可证：BSD 2-Clause；固定版本许可证原文：
  <https://raw.githubusercontent.com/sfztools/sfizz/1.2.3/LICENSE>
- 下载使用系统 HTTPS 直链；未使用 uv，也未修改 `uv.toml`。

`sfizz_render.exe` 没有 `--version` 选项，因此版本由官方 release/tag、下载文件名及下载
SHA-256 固定；`--help` 和四次无头渲染均成功。

## 音色库、许可证与来源

### Virtual Playing Orchestra

- 程序脚本版本 `3.3`、wave 包版本 `3.2`。
- 官方页：<https://virtualplaying.com/virtual-playing-orchestra/>
- Standard scripts：
  <https://virtualplaying.com/vp-downloads/Virtual-Playing-Orchestra3-3-standard-scripts.zip>
- wave 包官方链接：
  <https://archive.org/download/virtual-playing-orchestra-3-2-wave-files/Virtual-Playing-Orchestra3-2-wave-files.zip>
- 实际程序：`Strings/cello-SOLO-KS-C6.sfz`（solo）及
  `Strings/all-strings-SEC-sustain.sfz`（strong）。
- 本地仅保留目标弦乐器目录的子集：245 files / 86,753,725 bytes（82.73 MiB）；
  三个实际 SFZ 共引用 152 个唯一 sample，校验缺失数为 0。官方完整 wave ZIP
  是 616,114,842 bytes，未整包下载。

VPO 不是单一许可证库，而是复合授权。其官方授权说明表示“用该库创作音乐”不设限制，
包括商业用途；但重打包/再分发必须逐来源处理。VPO 3.3 随包的来源矩阵列出：

- Sonatina Symphonic Orchestra：CC Sampling Plus 1.0
- Mattias Westlund additional samples：CC BY-SA 3.0；本次 ViolaSect 随包说明另标
  CC BY-SA 4.0
- No Budget Orchestra：CC BY-SA 4.0；本次 SoloCello 随包说明还列出 Sampling+、
  CC0、CC BY 3.0、CC BY-NC 3.0 的混合来源
- VSCO 2 Community Edition：CC0 1.0
- University of Iowa Electronic Music：其来源声明为可用于任何项目、无限制

授权原文与本次实际来源的 notices 保存在
`vendor/Virtual-Playing-Orchestra3/Documentation/license.htm` 及各 `libs` 子目录；
不要把 VPO 简化标成一个 SPDX license 后再分发。

### Salamander Grand Piano v3

- 官方仓库：<https://github.com/sfzinstruments/SalamanderGrandPiano>
- 固定 revision：`3382bf9496bba2486f5ab0de55a264d1dfc38404`
- 原 SFZ：
  <https://raw.githubusercontent.com/sfzinstruments/SalamanderGrandPiano/3382bf9496bba2486f5ab0de55a264d1dfc38404/Salamander%20Grand%20Piano%20V3.sfz>
- 许可证：Creative Commons Attribution 3.0 Unported（CC BY 3.0）；原文：
  <https://github.com/sfzinstruments/SalamanderGrandPiano/blob/3382bf9496bba2486f5ab0de55a264d1dfc38404/LICENSE>
- 根据 v1 两个 MIDI 的实际 note/velocity，只取 68 个 FLAC、44,177,226 bytes
  （42.13 MiB），覆盖上游 16 层中的第 2/3/4/8/9/10 层；包含对应击槌与弦共鸣
  release samples。文件 SHA-256 和逐文件固定来源在
  `vendor/SalamanderGrandPiano/subset-manifest.json`。
- `Salamander Grand Piano V3 Timbre subset.sfz` 是本探针从固定上游 SFZ 派生的最小映射，
  保留 CC BY 3.0 注记。

## legato 结论

VPO 的 **C6 sustain keyswitch 已真实触发**：派生的 cello MIDI 在开头发送 note 84（C6），
程序内同时存在 `sw_default=c6` 和 `sw_last=c6`。20 个旋律 note-on 与 v1 完全相同；
19 个相邻音的 note-off 延长 32 ticks（80 BPM 下约 50 ms）以形成重叠。

但这不是“采样式真 legato”。该程序仅把慢速 release 明写为 `legato effect`，没有
`trigger=legato` opcode，也没有检测到 interval/transition regions 或过渡 samples。
因此严谨分类是：**sustain keyswitch + 重叠驱动的模拟连奏已生效；真实采样连奏未生效。**

A/B 实听一句话：v2 的 Salamander 钢琴和弦乐空间/尾音都明显摆脱了 v1 的 GM 塑料感，
但裸露的 solo cello 仍能听出循环 sustain、音高拉伸和缺少真实换弓过渡，**独奏没有越过可信及格线**。

## 体积与安装坑

- 保留的独立下载件：9,219,610 bytes（8.79 MiB）；其中 sfizz ZIP 8,286,178 bytes。
- VPO performance scripts（361,503 bytes）只用于核对 articulation 方案，最终渲染采用
  Standard C6 keyswitch 程序；样本没有重复下载。
- 解包后的 sfizz Windows 发布包：31,087,639 bytes（29.65 MiB）。
- VPO 子集：86,753,725 bytes（82.73 MiB）；Salamander 子集：44,269,487 bytes
  （42.22 MiB，含 SFZ、Data、license、manifest）。
- VPO 只提供 616 MB 总 wave ZIP。第一次串行 Range 抽取在 10 分钟命令超时后留下可校验
  的部分文件；脚本随后按 size+CRC 断点复用，并行 8 路完成，未改走第三方镜像。
- Salamander 固定 revision 的 `media.githubusercontent.com` URL 返回官方 404；改用同一
  GitHub revision 的官方 `raw.githubusercontent.com` 直链后成功。
- `sfizz_render --use-eot` 不把纯静默的 EOT delta 算进 WAV 长度；派生 stem MIDI 末尾加入
  不影响音乐的 CC119 no-op，把四个 stem 固定到 20.000 s。

## 复现与核验

- `fetch_zip_subset.py`：对官方 VPO ZIP 做 Range 子集提取，校验 size/CRC。
- `prepare_salamander_subset.py`：分析 v1 MIDI，固定 Git revision，下载最小钢琴样本并写 manifest。
- `render_spike_v2.py`：拆分 v1 MIDI、触发 keyswitch、调用 sfizz、混音并写 `render-report.json`。
- `logs/*.log`：四次 sfizz 渲染日志；当前 error/warning/missing/failed 命中均为 0。
