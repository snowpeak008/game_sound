# 块4｜专家模式 · AI 翻译层（人话 → job 参数）

> 专家模式的灵魂：把用户一句/多句人话，翻译成专业的 caption+lyrics+参数，全自动一键生成。
> 依赖块3（provider）+ 块1（instrumental 等字段）。

## 用户拍板的形态：全自动一键出
- 用户输入自然语言 → AI 翻译 → **直接生成，不展示/不给改中间 caption+lyrics**。
- 失败/不满意 → 用户重新描述（不做中间 prompt 编辑入口）。

## 核心资产：翻译 System Prompt（这是产品 IP）

新增 `crates/application/src/translation_prompt.rs`（或前端常量）。System prompt 把我们记忆里的 AceStep 官方写法固化成规则，让任意 AI 都能产出合格 job：

翻译 prompt 要点（内置，用户不可见）：
1. **caption 规则**：精炼高密度英文短段落（<512 字符），逗号分隔 genre/乐器/情绪/制作，不堆长句。（记忆 [[acestep-prompt-writing-method]]）
2. **lyrics 规则**：
   - 纯器乐 → 裸结构标签 `[Intro][Build][Drop][Climax][Outro]`，无英文句。
   - 要合唱 → 元音只放高潮段（Drop/Climax/Outro），其余留空。（记忆治乱经验）
   - **绝不在 lyrics 放可唱英文句**（除非用户明确要唱词，另属人声歌路线，需 lmThinking）。
3. **参数规则**：steps 64、guidance 8、bpm/key 按情绪推断、duration 按用户要求。
4. **instrumental 判定**：用户没说要人声 → true；要合唱/人声 → false。
5. **输出格式**：严格 JSON，字段对齐 `MusicGenerationParams`（prompt/lyrics/durationSeconds/steps/guidance/bpm/key/instrumental/lmThinking）。

## 翻译 use-case

新增 `crates/application/src/expert_generation.rs`：
```
fn translate_and_generate(user_text: &str, provider: &AiProvider) -> Result<JobId> {
    1. system = TRANSLATION_SYSTEM_PROMPT
    2. raw = ai_client.complete(provider, system, user_text)   // 块3 的 AiChatPort
    3. params: MusicGenerationParams = parse_json(raw)          // 容错解析
    4. params.validate()                                       // 块1 的校验兜底
    5. generation_service.generate_music(params)               // 复用现有生成链路
}
```
- **兜底**：AI 返回的 JSON 若缺字段/越界，用 `MusicGenerationParams` 的 serde 默认（块1 已改成好默认）+ validate 拦截。红线参数（dit/offload/vae）AI 根本碰不到（基础设施层写死），所以 AI 乱来也越不过红线——**安全**。

## 改动清单
- 新增 `crates/application/src/translation_prompt.rs`（system prompt 常量，产品 IP，精心写）
- 新增 `crates/application/src/expert_generation.rs`（translate_and_generate use-case）
- `apps/desktop/src-tauri/src/` 加 command `expert_generate_music(userText, providerId?)`
- 前端专家模式输入框 + 生成按钮（见块5）
- 错误处理：provider 未配置/请求失败/JSON 解析失败 → 明确报错给用户

## 关键设计点
- **翻译层产出的参数仍过块1 的 validate + 基础设施层红线**：AI 只能填"安全参数"（caption/lyrics/steps/guidance/instrumental），选不了 turbo、改不了 offload/vae。**AI 介入不破红线，这是架构保证。**
- 翻译 prompt 是**一次写好、全体用户复用**的资产——不是每次 AI 现编规则。质量由我们把关。

## 验收
- 用户输入"我要一首不屈灵魂的史诗战争交响，三分钟，带史诗合唱" → 一键出 ≈180s、sft、带合唱、结构清晰的曲子，质量接近我们手搓的 choir-v2。
- 用户输入"轻快的咖啡馆爵士，两分钟纯器乐" → 出对应风格纯器乐。
- provider 没配 → 友好提示"请先在设置里配置 AI"。
- AI 返回垃圾 JSON → validate 兜底，不崩、不越红线。
