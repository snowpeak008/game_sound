# Plan（重做 v3）: 《不屈灵魂 · 王从天降》— 详细结构化 prompt 治"乱"

> 角色: **Codex worker 执行, Claude leader 验收**。产出: **1 个约 3 分钟、真·无人声纯器乐 WAV**, 另存 `music\unbowed-soul-king-descends-instrumental.wav`（**保留旧版 unbowed-soul-king-descends.wav 不动**，用户要留）。
>
> ⚠️⚠️ 本轮头号目标 = **彻底消除人声**。上一版描述符英文句被模型唱了出来。根治 = `instrumental=true` + 走 worker.py + lyrics 裸标签无英文句（详见红线 4 与方法 2）。
>
> ⚠️ 本次核心改进: 前两版"乱"的一个真正可修根因是 **lyrics 只填了一个 `[Instrumental]` 标签, 没铺时间结构**, 模型 3 分钟自由发挥→乱。本版按 AceStep 官方音乐人指南, **用带描述符的段落标签铺完整纯器乐时间轴** 来治乱（不砍编制）。

## ⛔ 红线（不可协商，违反直接判不合格重做）
1. **DiT 档必须 = `acestep-v15-sft`；turbo 永久禁用**（用了 turbo 直接作废）。dit_config_path 指向 `acestep-v15-sft`（checkpoints 根 `offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/`）。
2. **VAE 必须在 GPU 解码；绝不 CPU VAE**（ACESTEP_VAE_ON_CPU 必须为 0；CPU VAE 会卡死不出声）。若引擎日志出现 "auto-enabling CPU VAE decode" 视为失败。
3. **quantization=none、thinking=false、不加载 1.7B LM**（本版纯器乐，LM/CoT 只会更差更慢）。
4. **【新增·治人声】必须 `instrumental=true` 且走 `workers/music/worker.py` 路径。** 上一版用 `run_acestep_v4.py`（无 instrumental 参数 → pipeline 默认 False）导致 lyrics 里的英文描述符被模型**唱了出来**——用户实听到英文句子，判为缺陷。worker.py 原生支持 `instrumental`（默认 True）+ `dit_config_path`（可指 sft）+ offload + GPU VAE，一条路全满足，**禁止再用 v4 脚本**。lyrics 里也**不许出现任何可唱的英文句子/词**（见下）。

## ✅ offload 不是红线——是 8GB 跑 3min 的必备合规手段（本版修正）
- 前两版卡死的真因：`offload_to_cpu=False` 时引擎会跑一个**静态显存预检**（`generate_music.py:_vram_preflight_check`），公式 `needed = 0.6×batch×(duration/60) + 0.5`，180s 算出需 2.3GiB，而 sft 模型驻留后仅余 ~1.5GiB → 被拦。
- **解法（引擎为低显存长时长设计的正路）：设 `offload_to_cpu = true`。** 此时引擎"模型逐个进显存"（扩散时只驻留 DiT、跑完移出、再单独装 VAE 用 tiled GPU decode），静态预检**直接跳过**，真实峰值也更低；且 VAE 解码前 free≈6GiB，绝不会触发 CPU-VAE 回退。
- **offload 只影响速度不影响音质**（还是 sft、还是 GPU VAE）。v4 当初关 offload 纯为求快，做 3min 必须打开。**worker 必须开 `offload_to_cpu=true`，这是本版明确授权、不算违规。**
- 纯器乐、无人声。约 3 分钟（弹性 2:40–3:30，音乐完整性优先）。

## 本版关键方法（按官方指南）
### 1. caption = 精炼高密度短段落（英文，< 512 字符，逗号分隔，别堆长句）
覆盖: genre(epic cinematic orchestral, film-score battle music) + 点名乐器(war military snare drum ostinato, low brass, roaring trumpets/horns, soaring strings, timpani, bass drum) + 情绪(defiant, ferocious, heroic, dark-to-triumphant) + 制作(orchestral, powerful, wide dynamic)。核心 hook 写进去: driving marching snare motif。**不写成长篇小说，信息密度高即可。**

### 2. lyrics = 纯结构段落标签，**不带任何英文描述句**（治乱 + 治人声）
⚠️ 上一版把情绪/乐器描述写进方括号里（`[Drop - ...the king descends, furious]`），这些英文句子被模型**唱了出来**。本版**只保留裸结构标签**铺时间轴，所有情绪/乐器/力度指引**全部放进 caption**（caption 永远不会被唱）:
```
[Intro]
[Build]
[Drop]
[Bridge]
[Climax]
[Outro]
```
- 多段裸标签依然给模型完整"压迫→蓄力→爆发→升华"时间轴（官方指南 line 558：裸标签即 energy/dynamics roadmap），但**没有任何可唱文字**。
- 双保险：配合红线 4 的 `instrumental=true`，即使标签里有词也不会被唱；两者叠加，人声彻底归零。
- 严禁在 lyrics 里写任何英文句子/单词（除方括号结构关键词本身）。

### 3. 参数
- steps: **提高到 60–80**（前版 30，提高步数让结构/音色更收敛，配合 sft）。worker 先短试跑确认 8GB 不 OOM、耗时可接受。
- guidance: 6–9（higher = 更严格跟随 prompt/结构，有助减乱；仅非 turbo 支持，sft 支持）。
- bpm ~100–112，key 小调（D minor / A minor）。duration ~180。

## 任务
- **T1 GPU 门禁**：nvidia-smi 自检，仅空闲启动，绝不抢占。GPU VAE 必须。
- **T2 短试跑校准**：sft + 上述 caption/lyrics + 一个 seed + 短时长(40s)，确认不 OOM、GPU VAE 出声、结构标签生效（能听出分段），据此定 steps/guidance。
- **T3 生成（sft，多 seed）**：定稿配置，同 caption/lyrics 跑 3 个 seed，各出 ~3 分钟。**每首必须 sft 档。**
- **T4 选最佳**：**第一硬门槛 = 全程无人声/无任何被唱的英文词**（有一句人声即淘汰重做）。再听 **结构是否清晰不乱**（压迫→蓄力→爆发→升华 分段可辨）+ 无破音/削波/截断 + 时长≈目标 + 48kHz。军鼓 hook 清晰、高潮有爆发。A/B 选唯一最佳。音色合成感可接受（用户当电子音乐听没问题）。
- **T5 交付**：**保留旧版 `unbowed-soul-king-descends.wav` 不动**（用户明确要留）。选中的新纯器乐版另存 `music\unbowed-soul-king-descends-instrumental.wav`。music/ 最终 = 这两个 WAV，其余中间产物清掉。
- **T6 报告（仅终端）**：最终 WAV 路径/时长/采样率/**实际 DiT 档(写明 sft)**/seed/steps/guidance/bpm/key/GPU峰值耗时/**用的完整 caption 与 lyrics 段落标签**/选它原因（尤其结构清晰度对比）。不写任何 evidence/md/json 文件。

## 授权 / 约束
- 授权自主调 caption 措辞、lyrics 标签描述符、steps(≥60)、guidance、seed、duration 达最佳"不乱"效果；**dit 档锁死 sft，绝不碰 turbo**。
- 只做这一件事：交付 1 个**无人声**、结构清晰不乱的 sft 档 WAV。不改源码（用现有 worker.py text2music + instrumental=true）、不动 C1–C6b、不碰 offline-cache 模型文件、不建报告文件、不联网。不删/不覆盖旧版 WAV。
- GPU 忙停下报 leader 不抢占；steps 高导致太慢(>30min/首)则停下报数据由 leader 定（可降 steps/时长，但不许换 turbo）；失败调参重试，连续失败停下报完整现象。

## 验收（leader 侧独立核对）
- 核对实际 dit_config_path = `acestep-v15-sft`（非 turbo，否则打回）。
- 核对 lyrics 确实用了**多段带描述符标签**（不是单个 [Instrumental]）——这是本版方法的核心。
- **实听确认全程无人声/无被唱英文词**（第一验收项，有人声打回）；核对 job 确实 `instrumental=true` 且走 worker.py（非 v4 脚本）、lyrics 为裸结构标签无英文句。
- `music/` = 旧版 + 新 `-instrumental` 版共 2 个 WAV，新版 ≈3 分钟、48kHz、无破音截断。
- 听感对比前版：**结构应更清晰、分段可辨、不那么乱**（音色合成感不作否决项）。
