# 块3｜专家模式 · Provider 配置体系（参考 CC-Panes，砍编排包袱）

> 用户配置多个 AI provider（DeepSeek/OpenAI/Claude/中转站），供专家模式的翻译层调用。
> 设计参考 CC-Panes 的 Provider 实体（已调查其安装包前端 bundle），**只搬通用部分，砍掉多 CLI 编排层**。

## 从 CC-Panes 借什么、砍什么（结论）

| CC-Panes 部分 | 处置 | 理由 |
|---|---|---|
| **Provider 单表 + `providerType` 判别式 + type→fields 映射** | ✅ 整套搬 | 一套扁平结构容纳订阅/api/中转，表单数据驱动，正好量身定做 |
| **Preset 目录**（DeepSeek/OpenRouter/OneAPI/SiliconFlow/Moonshot 等 baseUrl 清单）| ✅ 抄名单 | 现成的中转站清单 |
| **`proxy`（中转）+ `config_profile`（订阅）建模** | ✅ 借思路 | 覆盖你要的"中转站""Claude 订阅" |
| **env 变量注入子进程** | 🔧 换掉 | Timbre 是发 HTTP 请求，改成构造 HTTP client + 认证头 |
| **model 字段**（CC-Panes 没有）| ➕ 新增 | 文本生成必须指定模型 |
| **LaunchProfile 整层**（yolo/mcpPolicy/skillPolicy/多runtime/多CLI）| ✂️ 全砍 | 多 CLI 进程编排包袱，文本生成无意义 |
| **providerType→CLI 绑定、inherit/explicit/none 三态** | ✂️ 砍/简化 | 无多 CLI、无多层作用域；简化成"全局默认 + 每次可覆盖" |

## Provider 数据模型（Timbre 版）

新增 `crates/application/src/ai_provider.rs`：
```rust
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AiProvider {
    pub id: String,
    pub name: String,              // 显示名，如 "我的 DeepSeek"
    pub provider_type: AiProviderType,
    pub api_key: String,           // 可选，按 type 用
    pub base_url: String,          // 中转/自定义端点；官方留空用默认
    pub model: String,             // ← Timbre 新增：如 "deepseek-chat"/"gpt-4o"
    pub is_default: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderType {
    OpenAiCompatible,   // 覆盖 DeepSeek/OpenAI/中转站/本地兼容服务（绝大多数）
    Anthropic,          // Claude 原生 api（认证头/格式不同）
    // 可选后续: Gemini, Ollama
}
```

**关键决策：用 `OpenAiCompatible` 一种类型覆盖绝大多数 provider**（DeepSeek、OpenAI、OpenRouter、OneAPI、SiliconFlow、本地兼容服务全走 `base_url + api_key + model` 的 OpenAI Chat Completions 格式）。Claude 原生单列 `Anthropic`（认证头 `x-api-key` + `anthropic-version`，body 格式不同）。
→ 这就把 CC-Panes 的 12 种 type 压缩成 2 种，因为我们只需要"能发 chat 请求"，不需要区分启动哪个 CLI。

## Provider 的"消费端"（替换 CC-Panes 的 env 注入）

新增 `crates/infrastructure/src/ai_client.rs`：
- `trait AiChatPort { fn complete(&self, provider: &AiProvider, system: &str, user: &str) -> Result<String, AiError>; }`
- 实现：按 `provider_type` 构造 HTTP 请求
  - `OpenAiCompatible` → POST `{base_url}/chat/completions`，header `Authorization: Bearer {api_key}`，body OpenAI 格式，model=`provider.model`。
  - `Anthropic` → POST `{base_url}/v1/messages`，header `x-api-key: {api_key}` + `anthropic-version`，body Anthropic 格式。
- 依赖：加一个 HTTP client crate（`reqwest` 或项目已有的）。**这是与 CC-Panes 最大的实现差异**（它不发请求，只注入 env）。

## 持久化（参考 CC-Panes CRUD 契约）

- 存储：复用项目现有持久化机制（项目用 project document store；provider 是全局配置，建议单独存 app-data 下 `providers.json` 或加一张表）。
- Tauri commands（前端调用）：`list_ai_providers` / `add_ai_provider` / `update_ai_provider` / `remove_ai_provider` / `set_default_ai_provider`。
- 位置：`apps/desktop/src-tauri/src/` 加 command handlers；application 层加 `AiProviderService`。

## Preset 目录（抄 CC-Panes 名单）

前端内嵌 `apps/desktop/src/presets/ai-providers.ts`：
```ts
export const AI_PROVIDER_PRESETS = [
  { id:"deepseek", name:"DeepSeek", type:"open_ai_compatible", baseUrl:"https://api.deepseek.com/v1", defaultModel:"deepseek-chat", needs:["apiKey"] },
  { id:"openai",   name:"OpenAI",   type:"open_ai_compatible", baseUrl:"https://api.openai.com/v1", defaultModel:"gpt-4o", needs:["apiKey"] },
  { id:"openrouter", name:"OpenRouter", type:"open_ai_compatible", baseUrl:"https://openrouter.ai/api/v1", defaultModel:"...", needs:["apiKey"] },
  { id:"anthropic", name:"Claude (API)", type:"anthropic", baseUrl:"https://api.anthropic.com", defaultModel:"claude-sonnet-...", needs:["apiKey"] },
  { id:"custom-proxy", name:"第三方中转", type:"open_ai_compatible", baseUrl:"", defaultModel:"", needs:["apiKey","baseUrl","model"] },
  // 可续加 SiliconFlow / OneAPI / Moonshot / GLM ...
];
```
用户选 preset → 预填 baseUrl/model → 只需补 apiKey。选"第三方中转"→ 全手填。

## 改动清单汇总
- 新增 `crates/application/src/ai_provider.rs`（AiProvider/AiProviderType/AiProviderService/CRUD）
- 新增 `crates/infrastructure/src/ai_client.rs`（AiChatPort + HTTP 实现，加 http client 依赖）
- `apps/desktop/src-tauri/src/` 加 5 个 provider CRUD commands
- 新增 `apps/desktop/src/presets/ai-providers.ts`（preset 名单）
- 前端 Provider 设置页（见块4）

## 验收
- 能添加/编辑/删除多个 provider，设默认。
- 选 DeepSeek preset 填个 key 就能用；选中转站能自定义 baseUrl+model。
- Claude 原生 api 也能配（认证头正确）。
