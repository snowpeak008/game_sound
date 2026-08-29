# Plan（第三版·无词史诗合唱）:《不屈灵魂·王从天降》— 加 wordless SATB 合唱层

> 角色: **Codex worker 执行, Claude leader 验收**。产出: **1 个约 3 分钟、带无词史诗合唱的版本**, 另存 `music\unbowed-soul-king-descends-choir.wav`。
>
> **保留现有两个 WAV 不动**（`unbowed-soul-king-descends.wav` 旧带词版、`unbowed-soul-king-descends-instrumental.wav` 纯器乐版）。本轮只新增第三个文件。
>
> 用户要的效果: 在原史诗战争交响之上，叠一层**高音/中音/低音声部群体哼同一元音**的史诗合唱（soprano/alto/tenor/bass 合唱团持续元音 aah/ooh），**不是唱词**。其余音乐内容（结构、乐器、情绪、参数）与纯器乐版一致。

## 🔧 v3b 修正（本轮，低成本治"乱"）
- **用户反馈**：合唱音色 OK，但**合唱出现的时机 + 乐器搭配/进出时间很乱**。诊断确认：**纯器乐版(v2)编排是好的，是加了合唱才把结构冲乱**。
- **根因**：v3 把元音撒进了**每一段**（Intro/Build/Drop/Bridge/Climax/Outro 全有），合唱**从头垫到尾、无处不在**，既无"进入"时机感又与乐器抢位 → 乱。
- **修法（不改源码）**：
  1. **合唱集中到高潮/爆发点**——元音**只放 Drop + Climax + Outro**，**Intro/Build/Bridge 留空（只保留乐器）**。给合唱一个刻意、戏剧性的进入时机（史诗合唱的正确用法=高潮涌现，非全程铺垫）。
  2. **提高 guidance→9、steps→80**，让模型更严格跟结构、少即兴乱进。
  3. caption 明确"克制渐进的编排、合唱只在高潮涌现"。
  4. 多 seed 选**合唱进得最干净、与乐器不打架**的那条。
- **输出**：另存 `music\unbowed-soul-king-descends-choir-v2.wav`；**现有 3 个 WAV 全部保留不动**。

## ⛔ 本版核心区别（相对纯器乐版的唯一翻转）
- **要人声，但只要"无词元音合唱"，绝不要任何可辨识的英文单词/句子。** 上上版翻车正因 lyrics 里有英文叙事句被唱出来。本版 lyrics **只允许元音音节（ah / aah / ooh / oh / mmm）和方括号结构标签，零英文词汇/句子**。
- 因此 **`instrumental = false`**（要出人声）——注意这与纯器乐版的 `instrumental=true` 相反，是本版有意为之。
- 走 **`workers/music/worker.py`** 路径（原生支持 instrumental 开关 + sft 档 + offload + GPU VAE）。

## ⛔ 沿用的红线（不可协商）
1. **DiT = `acestep-v15-sft`；turbo 永久禁用**（用了 turbo 作废）。dit_config_path 指 `acestep-v15-sft`（根 `offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/`）。
2. **GPU VAE，绝不 CPU VAE**（ACESTEP_VAE_ON_CPU=0；出现 "auto-enabling CPU VAE decode" 视为失败）。
3. **quantization=none**。
4. **3min 必开 `offload_to_cpu=true` + `offload_dit_to_cpu=true`**（否则撞 8GB 静态预检；合规降显存非红线）。

## 参数（与纯器乐版一致，除人声相关）
- duration≈180s（弹性 2:40–3:30）、**steps≈80、guidance≈9**（v3b 提高：更严格跟结构、少即兴乱进）、bpm~108、key D minor、seed 可微调。
- **thinking / LM**：**先 thinking=false 试**（无词元音无咬字，未必需要 LM；且 LM+3min+offload 很重、慢约3×）。若短试合唱严重糊/走音，worker **停下报 leader**，由 leader 决定是否开 thinking+1.7B LM 兜底（不擅自开，避免超时）。

## caption（高密度英文短段落 <512 字符，把合唱指引写进来；caption 永不被唱）
```
Epic cinematic orchestral, film-score battle music, clear restrained arrangement building gradually, driving marching war snare motif and military snare ostinato, low brass, roaring trumpets and horns, soaring strings, timpani and bass drum, grand epic wordless choir swelling only at the climax, full SATB choir soprano alto tenor bass sustaining vowel aahs and oohs, cinematic vocalise, defiant, ferocious, heroic, dark-to-triumphant, powerful, wide dynamics.
```

## lyrics（**只元音 + 结构标签，零英文词**；这是治"唱词"的关键）
**v3b 关键：元音只放高潮/爆发点，其余段落留空（只出乐器）**，给合唱一个刻意的进入时机。裸结构标签铺时间轴，只在 Drop/Climax/Outro 放元音（worker 可微调元音数量，但严禁任何英文单词/句子）:
```
[Intro]
[Build]
[Drop]
Ah ah ah
[Bridge]
[Climax]
Ah ah ah ah ah
[Outro]
Ooh
```
- **Intro/Build/Bridge 无元音 = 这些段纯器乐**，合唱在 Drop 首次轰然进入、Climax 达到顶点、Outro 轻哼收尾 → 有清晰的"进入—顶点—收束"弧线，不再全程糊。
- 元音承载"群体发同一个音"的合唱感；结构标签保持 压迫→蓄力→爆发→升华 时间轴。
- ⚠️ 严禁出现任何英文单词/句子（如 king/soul/rising 等）——一旦被唱出可辨词即判失败。

## 任务 T1–T6
- **T1 GPU 门禁**：nvidia-smi 空闲才启动，GPU VAE 必须。
- **T2 短试（关键验证）**：sft + 上述 caption/lyrics + instrumental=false + 一个 seed + **短时长 40–60s**，确认：不 OOM、GPU VAE、**产出是"哼元音的合唱"而不是"唱英文词"**、无破音。若冒出可辨英文词或合唱糊成噪音 → 调元音写法/报 leader，别硬铺 3 分钟。
- **T3 定稿**：短试 OK 后同配置跑 2–3 seed，各 ~180s。
- **T4 选最佳**：① **必须无可辨英文词**（有词即淘汰）② **合唱进入时机是否干净**——Intro/Build 应基本无合唱、Drop/Climax 合唱涌现、与乐器不抢位不糊（这是 v3b 第一改善目标）③ 有"高低声部群体元音"的史诗感 ④ 无破音/削波/截断、时长≈180s、48kHz。选唯一最佳。
- **T5 交付**：选中版另存 `music\unbowed-soul-king-descends-choir-v2.wav`。**现有 3 个 WAV（旧带词版 / 纯器乐版 / 旧合唱版 choir.wav）全部保留不动。** 中间产物清掉。music/ 最终 = 4 个 WAV。
- **T6 报告（仅终端，不建任何文件）**：新 WAV 路径/时长/采样率/DiT档(写明sft)/instrumental=false/走worker.py/seed/steps/guidance/thinking值/GPU峰值+耗时/完整caption与lyrics/合唱效果与融合度描述/是否有可辨词。

## 授权 / 边界
- 授权自主调元音写法、seed、guidance 求最像"干净无词合唱"；**dit 锁 sft、绝不 turbo、lyrics 绝不出英文词**。
- 不改源码、不动 C1–C6b、不碰 offline-cache 模型、**不删/不覆盖现有两个 WAV**、不联网、不建报告文件。
- GPU 忙 / 单首>30min / 合唱质量差需上 LM / 连续失败 → 停下报 leader 数据，不擅自换 turbo、不擅自开 LM。

## 验收（leader 侧）
- 核对 job 实际 `instrumental=false`、走 worker.py、dit=sft、lyrics 只有元音+结构标签无英文词。
- 实听：有无词合唱层、**无可辨英文词**（有词打回）、**合唱进入时机干净（Intro/Build 基本无合唱、Drop/Climax 涌现）**；无破音截断、≈3min、48kHz。
- music/ = 4 个 WAV（现有 3 个哈希不变 + 新 choir-v2 版）。
