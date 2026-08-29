export type AiProviderType = "open_ai_compatible" | "anthropic";
export type AiProviderRequiredField = "apiKey" | "baseUrl" | "model";

export interface AiProviderPreset {
  readonly id: string;
  readonly name: string;
  readonly type: AiProviderType;
  readonly baseUrl: string;
  readonly defaultModel: string;
  readonly needs: readonly AiProviderRequiredField[];
}

export const AI_PROVIDER_PRESETS = [
  {
    id: "deepseek",
    name: "DeepSeek",
    type: "open_ai_compatible",
    baseUrl: "https://api.deepseek.com/v1",
    defaultModel: "deepseek-chat",
    needs: ["apiKey"],
  },
  {
    id: "openai",
    name: "OpenAI",
    type: "open_ai_compatible",
    baseUrl: "https://api.openai.com/v1",
    defaultModel: "gpt-4o",
    needs: ["apiKey"],
  },
  {
    id: "openrouter",
    name: "OpenRouter",
    type: "open_ai_compatible",
    baseUrl: "https://openrouter.ai/api/v1",
    defaultModel: "openai/gpt-4o",
    needs: ["apiKey"],
  },
  {
    id: "anthropic",
    name: "Claude (API)",
    type: "anthropic",
    baseUrl: "https://api.anthropic.com",
    defaultModel: "claude-sonnet-4-5",
    needs: ["apiKey"],
  },
  {
    id: "siliconflow",
    name: "SiliconFlow",
    type: "open_ai_compatible",
    baseUrl: "https://api.siliconflow.cn/v1",
    defaultModel: "deepseek-ai/DeepSeek-V3",
    needs: ["apiKey"],
  },
  {
    id: "moonshot",
    name: "Moonshot",
    type: "open_ai_compatible",
    baseUrl: "https://api.moonshot.cn/v1",
    defaultModel: "moonshot-v1-8k",
    needs: ["apiKey"],
  },
  {
    id: "one-api",
    name: "OneAPI",
    type: "open_ai_compatible",
    baseUrl: "",
    defaultModel: "",
    needs: ["apiKey", "baseUrl", "model"],
  },
  {
    id: "local-compatible",
    name: "本地 OpenAI 兼容服务",
    type: "open_ai_compatible",
    baseUrl: "http://127.0.0.1:8000/v1",
    defaultModel: "",
    needs: ["model"],
  },
  {
    id: "custom-proxy",
    name: "第三方中转",
    type: "open_ai_compatible",
    baseUrl: "",
    defaultModel: "",
    needs: ["apiKey", "baseUrl", "model"],
  },
] as const satisfies readonly AiProviderPreset[];
