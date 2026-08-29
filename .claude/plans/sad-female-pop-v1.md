# 悲情伤感女声流行歌 生成 — Codex 执行 Plan

> Leader: Claude(设计/规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 复用刚调好的 **v4 sft 采纳配置**(器乐 BGM 上验收过),首次用于**人声**生成。
> **禁止改本 plan;禁止下载/联网/换模型;不动 `.project-evidence/tests/P0-020/variants-v4/` 下 accepted 器乐产物。**

## 一、创作 brief(leader 设计,Codex 照此生成)

**曲目定位**:华语抒情悲伤流行慢歌(sad emotional Mandarin pop ballad),独唱**女声**,情绪**悲情、伤感、隐忍到爆发**。工作曲名《未寄出的信》。

**参考气质**:悲情伤感女声——温柔略带气声,主歌克制、副歌撕心而不吼,像深夜独白。

**音乐参数**:
- 速度 **68 BPM**(慢板);拍号 **4/4**;调 **A minor**(沿用 v4 已验证跑得干净的调)。
- 时长目标 **90 秒**(容纳 前奏→主歌→预副歌→副歌 一段完整起伏)。若 OOM 或超时,回退 **60 秒**重试并报告。
- 结构意图(供 caption/听感参照,不必逐段控制):短钢琴前奏 → 主歌(稀疏、气声) → 预副歌(渐强) → 副歌(弦乐铺满、情绪顶点) → 短收尾。

**编曲**:主奏**独奏三角钢琴**;暖色**弦乐组**;柔和**低频 sub bass**;克制的**软性打击**(刷鼓/心跳底鼓,不要重鼓);副歌可加远处**大提琴**对旋律;整体**电影感、忧郁**;人声挂适度混响。

**人声**:独唱女声,**普通话(mandarin)**,主歌气声、隐忍;副歌哀而有力。

**歌词**(直接作为 lyrics 输入,普通话):
```
[verse]
夜色淹没了窗台
你的名字还在徘徊
我数着雨点落下来
一滴一滴都是空白
[pre-chorus]
说好的未来 散落成尘埃
[chorus]
我还爱着 却说不出来
眼泪替我把话说完
如果时间能够倒回来
我宁愿从未 遇见你的温暖
```
(若脚本要求纯文本 lyrics 无结构标签,则去掉 `[verse]/[chorus]` 方括号标记后传入,结构信息改写进 caption。)

**caption(英文描述,ACE-Step 对英文 caption 效果好)**:
`sad emotional mandarin pop ballad, tender heartbroken female vocal, breathy restrained verses building to an aching powerful chorus, solo grand piano lead, warm string section, soft sub bass, gentle brushed percussion, distant cello counter-melody, cinematic melancholic arrangement, reverb, slow 68 bpm, A minor, female voice`

## 二、生成配置(复用 v4 sft accepted,只改人声相关字段)

以 `.project-evidence/tests/P0-020/variants-v4/warm-piano-strings/final-sft-nothinking/acestep-attempt.json` 的 `args` 为**配置基线**,保持不变的关键字段:
`dit_config_path=acestep-v15-sft`、`inference_steps=30`、`quantization=none`、`thinking=false`(不加载 LM)、`vae_device=gpu`、`offload_dit_to_cpu=false`。

**需改动的字段**:
- `instrumental=false`、`vocal_language=mandarin`(或脚本对应的中文/zh 取值,读脚本确认合法值)
- `lyrics=` 上面歌词、`bpm=68`、`keyscale="A minor"`、`timesignature=4`、`duration=90`
- `caption=` 上面 caption
- `seed`:跑 **3 个候选**,seed 分别 `20260801 / 20260802 / 20260803`
- `output`:`.project-evidence/tests/music-sad-female-pop-v1/seed-<seed>/`

用 `tools/music/run_acestep_v4.py`(ACE venv:`offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe`,`PYTHONUTF8=1`)。生成前先读该脚本确认人声/歌词相关 CLI 参数名(`--lyrics`/`--instrumental`/`--vocal-language` 等)与合法取值,别猜。

## 三、步骤

1. **T1 单首冒烟**:先只跑 seed=20260801 一首,确认人声能正常出(不是纯器乐、不是乱码噪声)。**若人声糊成噪声/听不出词/明显跑飞,立即停下 report_to_leader**(说明 sft 人声不可用,别浪费 GPU 连跑三首)。GPU 生成前 `nvidia-smi` 确认空闲,串行。
2. **T2 补齐候选**:T1 正常则再跑 seed=20260802、20260803(串行)。
3. **T3 后处理**:每首用确定性 FFmpeg 归一化为 `normalized-24bit.wav`(48kHz stereo PCM24,峰值 −3 dBFS),复用 v4 那套 normalize;并产 `audio-qa.json`(采样率/时长/未削顶断言)。
4. **T4 汇总**:写 `.project-evidence/tests/music-sad-female-pop-v1/summary.md`:三首的 seed/生成秒/RTF/显存峰值、master 路径、是否含清晰人声、有无削波/静音。**不下 green/yellow、不 commit。**

## 四、收尾
- 不要 open_folder(leader 来开给用户听)。
- 用 `update_task_binding(id=<WORKER_ID>)` + `report_to_leader(workerId=<WORKER_ID>)` 汇报:三首 metrics + master 路径 + 人声是否可用的判断 + 有无 OOM/回退。
- 遇 OOM/单首 >5min 无完成/人声不可用,**立即停下报 leader**,不反复烧 GPU。
