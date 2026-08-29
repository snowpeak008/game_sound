# 《未寄出的信》完整流行歌(3–4 分钟)生成 — Codex 执行 Plan

> Leader: Claude(设计/规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 目标:一首**完整、连贯**的悲情伤感普通话女声流行歌,时长 **3–4 分钟**,以"完整歌曲"为标准(同一嗓音、连贯旋律、清晰曲式)。
> **禁止改 plan;禁止下载/联网/换模型;不动 P0-020 accepted 器乐产物。禁止"分段独立生成再首尾硬拼"(会成缝合怪)。**

## 一、连贯性铁律(最重要)

只允许两种产生长曲的方式,二者都保证同一嗓音/连贯:
1. **首选 单次长生成**:整首完整歌词一次喂入,模型一口气生成 ~210 秒。
2. **兜底 extend 续写**:若单次 OOM,用模型自带 audio2audio/repainting(`run_acestep_spike.py` 的 `--src-audio/--repainting-start/--repainting-end`),每段**基于前一段续写**,保持同一走向后再拼。
**绝不允许**:不同 seed/不同 prompt 各自独立生成后简单 concat。

## 二、创作 brief

- 定位:华语抒情悲伤流行慢歌,独唱女声,悲情隐忍到爆发。曲名《未寄出的信》。
- 参数:**68 BPM**、拍号 4/4、调 **A minor**(沿用已验证)、目标时长 **210 秒**(3.5 分钟)。
- 曲式:前奏 → 主歌1 → 预副歌 → 副歌 → 主歌2 → 副歌 → 桥段 → 尾副歌 → 收尾。
- 编曲:独奏钢琴主导 + 暖弦乐 + 软 sub bass + 克制刷鼓 + 副歌大提琴对旋律,电影感忧郁,人声挂适度混响。
- 人声:普通话女声,主歌气声隐忍、副歌哀而有力。

**完整歌词(结构标签驱动曲式;若脚本要求纯文本则去掉方括号标签、保留分行,结构信息写进 caption)**:
```
[intro]
[verse]
夜色淹没了窗台
你的名字还在徘徊
我数着雨点落下来
一滴一滴都是空白
[verse]
旧照片藏进抽屉里
却藏不住你的呼吸
街灯把影子拉得好长
长到我一个人走不回去
[pre-chorus]
说好的未来 散落成尘埃
你转身以后 世界就停摆
[chorus]
我还爱着 却说不出来
眼泪替我把话说完
如果时间能够倒回来
我宁愿从未 遇见你的温暖
[verse]
手机里最后一句晚安
我读了一遍又一遍
你说的珍重像一把刀
把思念割成两半
[chorus]
我还爱着 却说不出来
眼泪替我把话说完
如果时间能够倒回来
我宁愿从未 遇见你的温暖
[bridge]
也许爱本来 就该有遗憾
也许告别 才是最后的浪漫
可我还是 忍不住回头看
那盏为你留的灯 还亮着微弱的暖
[chorus]
我还爱着 从来没离开
眼泪终于把话说完
就算时间不能倒回来
谢谢你曾经 给过我的温暖
[outro]
```

## 三、生成配置(复用 v4 sft accepted,改人声+长度)

配置基线同 `.project-evidence/tests/P0-020/variants-v4/warm-piano-strings/final-sft-nothinking/acestep-attempt.json`:
`dit_config_path=acestep-v15-sft`、`inference_steps=30`、`quantization=none`、`vae_device=gpu`、`offload_dit_to_cpu=false`。
改动:`instrumental=false`、`vocal_language=mandarin`、`lyrics=`上面完整歌词、`bpm=68`、`keyscale="A minor"`、`timesignature=4`、`duration=210`、caption 见下、`thinking=false`(先不开 LM;结构由完整歌词提供)。
caption:`sad emotional mandarin pop ballad, full song structure with verses chorus and bridge, tender heartbroken female vocal, breathy restrained verses building to aching powerful choruses, solo grand piano lead, warm strings, soft sub bass, gentle brushed percussion, cello counter-melody, cinematic melancholic, reverb, 68 bpm, A minor, female voice, coherent single performance`

## 四、步骤(带 OOM 逐级降级,别烧 GPU)

1. **T1 单次长曲**:`duration=210` 单次生成 seed=20260811。生成前 `nvidia-smi` 确认空闲。
   - **成功** → 进 T3。
   - **OOM** → 进 T2 探底,不反复重试同参数。
2. **T2 探底/续写兜底**(仅 T1 OOM 时):
   - 先降 `duration` 找单次不 OOM 的最长值(试 180→150→120,一到成功即停,记录该上限)。
   - 若单次上限 < 200s(装不下完整曲式),改 **extend 续写**:用 `run_acestep_spike.py` 的 audio2audio,先生成前段(主歌1+副歌),再以其为 `--src-audio` 续写(主歌2+副歌+桥+尾副歌),重叠 ~4–8s 做连贯过渡;歌词按段切分对应喂入。**每段务必基于前段续写,保证同一嗓音。**
   - 单次尝试 wall >12 分钟或再次 OOM/卡死 → **停下 report_to_leader**,别硬扛(长任务可能撞 CLI 预算,由 leader 兜底后台跑)。
3. **T3 后处理**:整首归一化 `normalized-24bit.wav`(48kHz stereo PCM24,峰值 −3 dBFS);产 `audio-qa.json`(采样率/时长/未削顶);若走续写拼接,额外记录接缝时间点与 crossfade 参数。
4. **T4 可选第二候选**:若 T1 单次成功且 GPU 时间允许,再跑 seed=20260812 一首备选;续写路径则只做一首(成本高)。
5. **T5 汇总**:写 `.project-evidence/tests/music-sad-female-pop-fullsong-v2/summary.md`:实际时长、生成路径(单次/续写)、seed、生成秒/RTF/显存峰值、是否 OOM 降级、接缝信息、人声是否清晰(留 leader 实听)。**不下 green/yellow、不 commit、不 open_folder。**

## 五、收尾
- 用 `update_task_binding(id=<WORKER_ID>)` + `report_to_leader(workerId=<WORKER_ID>)` 汇报:成品路径、实际时长、走的哪条路径(单次/续写)、metrics、有无 OOM 降级、人声可用性判断。
- 遇 OOM 无法降到可用、单次 >12min、或续写接缝明显跳变,**停下报 leader**,别硬拼出缝合怪。
