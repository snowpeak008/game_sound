# W2 · 人声音色扩容

## 目标

当前 `music-presets.ts` 的 vocalMode 只有 `instrumental | choir` 两档,太少。扩成一套覆盖更多用户需求的人声音色模版。

## 关键认知(先明确,别做错方向)

- **AceStep 的人声音色是 prompt/caption 驱动的,本地没有离散"声库"**。所以"增加音色"= 增加一批**精心调好的人声描述模版**(性别/音区/唱法/情绪/质感),写进 caption + lyrics 规划,让 AceStep 唱出不同音色。
- **人声必须开 LM/thinking**(记忆 acestep-vocals-need-lm-thinking),否则填词/音色规划差。W2 的音色模版必须走开 thinking 的人声生成路径。
- 不碰基础设施红线:模版只影响 caption/lyrics/描述,不引入 dit/turbo/vae/offload 字段。

## 具体任务

1. **音色分类体系**:定义一套人声音色维度并列出模版,如:
   - 性别/音区:男低/男高/女低/女高/童声/中性。
   - 唱法/风格:流行、民谣、美声/歌剧、说唱/rap、气声/whisper、力量/belting、吟唱/chant、合唱群声。
   - 质感/情绪修饰:温暖、清亮、沙哑、空灵、magnetic 等。
2. **两处落地**:
   - **简单模式**:把 vocalMode 从二元扩成一个"人声音色"选择项(枚举 + 每档对应的 caption/lyrics 描述片段)。放 `apps/desktop/src/presets/music-presets.ts`(或拆独立 presets 文件)。
   - **专家模式**:在翻译层 `crates/application/src/translation_prompt.rs` 增补"人声音色"识别与映射规则,让用户一句话里的音色意图翻译成对应描述。
3. **每档验证**:每个音色模版跑一小段人声 demo(开 thinking),汇成试听清单给用户抽验音色是否可辨、可用。
4. **与 W3 联动**:音色描述用词从 W3 的设计经验 playbook 取权威写法(什么词能稳定引出什么音色),别拍脑袋。

## 交付物

- 人声音色分类体系 + 模版表(每档 caption/lyrics 描述片段)。
- 简单模式选择项扩容 + 专家模式翻译规则增补(先出 diff 方案,实装按用户节奏)。
- 每档人声 demo 试听清单。

## 验收

- 音色档位明显多于原来的 2 档,覆盖常见用户需求。
- 每档有可辨认的 demo,走开 thinking 的人声路径。
- 未碰基础设施红线,未引入禁用字段。
