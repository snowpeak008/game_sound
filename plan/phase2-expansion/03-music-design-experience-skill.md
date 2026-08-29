# W3 · 音乐设计经验 skill(本地沉淀)

## 目标

让 Codex 把音乐设计经验**沉淀成本地知识库/skill**,适配各种风格,用于:①组建/优化 prompt(caption+lyrics+参数);②指导模型使用。这是 W1/W2 组 prompt 的**权威依据来源**。

## 现状(在此基础上扩,不从零起)

`knowledge/music_design_experience/` 已有:
- `INDEX.md`
- `genre_playbooks.md`(风格 playbook 雏形)
- `music_director_contract.md`
另有 `knowledge/music_arrangement/war_multitrack_arrangement_notes.md`、`knowledge/ai_memory/INDEX.md`。

## 具体任务

1. **风格 playbook 扩容**:为一批目标风格各写一份可执行 playbook,每份含:
   - 典型乐器编制 / 织体;
   - 结构模版(段落时间轴,呼应 AceStep 靠 lyrics 方括号标签铺结构的正解,见记忆 acestep-prompt-writing-method);
   - **caption 配方**(<512 字符,逗号分隔 genre/乐器/情绪/制作,精炼非越长越好);
   - **lyrics/结构标签**写法([Intro][Build][Drop][Outro] 带描述符);
   - 参数建议(sft/步数/guidance 等,遵守全局红线);
   - 器乐 vs 人声差异(人声开 thinking)。
   - 覆盖风格建议:管弦/史诗、流行、民谣、电子/EDM、Lo-fi、氛围/ambient、摇滚、国风、爵士、影视配乐等(可分批)。
2. **沉淀成可复用结构**:playbook 用统一模板 + INDEX 索引,做到"给定风格 → 取出一份可直接组 prompt 的配方"。明确它既是人读文档,也是**生成层可引用的数据源**(为将来简单预设/专家翻译层取用留接口约定)。
3. **与真实乐器轨/人声联动**:playbook 里标注哪些风格适合挂**真实乐器叠层**(钢琴/拨弦/群奏,遵守 W1 无独奏),哪些人声音色配哪些风格(喂 W2)。
4. **经验来源**:从既有记忆(acestep-prompt-writing-method、war_multitrack_arrangement_notes 等)+ 已跑通的成功配方(如 epic-war-symphony)提炼,不空造。

## 交付物

- `knowledge/music_design_experience/` 下扩充的多风格 playbook(统一模板)+ 更新的 INDEX。
- 一份"生成层如何取用 playbook"的约定说明。

## 验收

- 覆盖多个主流风格,每份 playbook 都能直接推导出一条可跑的 caption+lyrics+参数。
- 配方遵守全局红线(sft、人声 thinking、无禁用字段)。
- 与 W1(乐器)/W2(人声)有明确联动标注。
