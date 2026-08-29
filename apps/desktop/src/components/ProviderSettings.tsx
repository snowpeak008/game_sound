import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";

import {
  addAiProvider,
  listAiProviders,
  normalizeCommandError,
  removeAiProvider,
  setDefaultAiProvider,
  testPromptProvider,
  updateAiProvider,
  type AiProviderDto,
  type AiProviderInputDto,
  type AiProviderType,
} from "../ipc/generation";
import {
  AI_PROVIDER_PRESETS,
  type AiProviderPreset,
  type AiProviderRequiredField,
} from "../presets/ai-providers";
import "./ProviderSettings.css";

interface ProviderSettingsProps {
  readonly onProvidersChanged: () => void;
}

interface ProviderDraft {
  readonly id: string;
  readonly name: string;
  readonly providerType: AiProviderType;
  readonly apiKey: string;
  readonly baseUrl: string;
  readonly model: string;
  readonly isDefault: boolean;
}

const FIRST_PRESET = AI_PROVIDER_PRESETS[0]!;

function draftFromPreset(presetId: string, providers: readonly AiProviderDto[]): ProviderDraft {
  const preset = AI_PROVIDER_PRESETS.find((candidate) => candidate.id === presetId) ?? FIRST_PRESET;
  return {
    id: availableProviderId(preset.id, providers),
    name: preset.name,
    providerType: preset.type,
    apiKey: "",
    baseUrl: preset.baseUrl,
    model: preset.defaultModel,
    isDefault: providers.length === 0,
  };
}

export function ProviderSettings({ onProvidersChanged }: ProviderSettingsProps) {
  const [providers, setProviders] = useState<readonly AiProviderDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [presetId, setPresetId] = useState<string>(FIRST_PRESET.id);
  const [draft, setDraft] = useState<ProviderDraft>(() => draftFromPreset(FIRST_PRESET.id, []));
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const nextProviders = await listAiProviders();
      setProviders(nextProviders);
      return nextProviders;
    } catch (reason) {
      const normalized = normalizeCommandError(reason);
      setError(`${normalized.code}: ${normalized.message}`);
      return null;
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load().then((nextProviders) => {
      if (nextProviders) setDraft(draftFromPreset(FIRST_PRESET.id, nextProviders));
    });
  }, [load]);

  const activePreset = useMemo<AiProviderPreset | null>(
    () => AI_PROVIDER_PRESETS.find((candidate) => candidate.id === presetId) ?? null,
    [presetId],
  );

  const resetForAdd = (nextProviders: readonly AiProviderDto[] = providers, nextPresetId = presetId) => {
    const validPresetId = AI_PROVIDER_PRESETS.some((preset) => preset.id === nextPresetId)
      ? nextPresetId
      : FIRST_PRESET.id;
    setEditingId(null);
    setPresetId(validPresetId);
    setDraft(draftFromPreset(validPresetId, nextProviders));
  };

  const choosePreset = (nextPresetId: string) => {
    setMessage(null);
    setError(null);
    resetForAdd(providers, nextPresetId);
  };

  const editProvider = (provider: AiProviderDto) => {
    setEditingId(provider.id);
    setPresetId(AI_PROVIDER_PRESETS.some((preset) => preset.id === provider.id) ? provider.id : "");
    setDraft({ ...provider, apiKey: "" });
    setMessage(null);
    setError(null);
  };

  const validateDraft = () => {
    const required: readonly AiProviderRequiredField[] = activePreset?.needs ?? [];
    const fields: Array<[string, string]> = [
      ["Provider ID", draft.id],
      ["显示名称", draft.name],
      ["模型", draft.model],
    ];
    const existing = editingId ? providers.find((provider) => provider.id === editingId) : null;
    if (required.includes("apiKey") && !existing?.hasApiKey) fields.push(["API Key", draft.apiKey]);
    if (required.includes("baseUrl")) fields.push(["Base URL", draft.baseUrl]);
    for (const [label, value] of fields) {
      if (!value.trim()) throw new Error(`${label}不能为空`);
    }
  };

  const save = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    try {
      validateDraft();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
      return;
    }

    setBusyId(editingId ?? "__new__");
    setMessage(null);
    setError(null);
    const provider: AiProviderInputDto = {
      ...draft,
      id: draft.id.trim(),
      name: draft.name.trim(),
      apiKey: draft.apiKey.trim(),
      baseUrl: draft.baseUrl.trim(),
      model: draft.model.trim(),
    };
    try {
      if (editingId) {
        await updateAiProvider(provider);
      } else {
        await addAiProvider(provider);
      }
      const nextProviders = await load();
      if (nextProviders) resetForAdd(nextProviders);
      setMessage(editingId ? "Provider 已更新。" : "Provider 已添加。第一个配置会自动成为默认项。");
      onProvidersChanged();
    } catch (reason) {
      const normalized = normalizeCommandError(reason);
      setError(`${normalized.code}: ${normalized.message}`);
    } finally {
      setBusyId(null);
    }
  };

  const makeDefault = async (id: string) => {
    setBusyId(id);
    setMessage(null);
    setError(null);
    try {
      await setDefaultAiProvider(id);
      await load();
      setMessage("默认 Provider 已更新。");
      onProvidersChanged();
    } catch (reason) {
      const normalized = normalizeCommandError(reason);
      setError(`${normalized.code}: ${normalized.message}`);
    } finally {
      setBusyId(null);
    }
  };

  const testProvider = async (provider: AiProviderDto) => {
    setBusyId(provider.id);
    setMessage(null);
    setError(null);
    try {
      await testPromptProvider(provider.id);
      setMessage(`Prompt 服务“${provider.name}”连接及文本契约验证通过；未生成任何音频。`);
    } catch (reason) {
      const normalized = normalizeCommandError(reason);
      setError(`${normalized.code}: ${normalized.message}`);
    } finally {
      setBusyId(null);
    }
  };

  const remove = async (provider: AiProviderDto) => {
    if (!window.confirm(`确定删除 Prompt 服务“${provider.name}”吗？`)) return;
    setBusyId(provider.id);
    setMessage(null);
    setError(null);
    try {
      await removeAiProvider(provider.id);
      const nextProviders = await load();
      if (editingId === provider.id && nextProviders) resetForAdd(nextProviders);
      setMessage("Provider 已删除。");
      onProvidersChanged();
    } catch (reason) {
      const normalized = normalizeCommandError(reason);
      setError(`${normalized.code}: ${normalized.message}`);
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="provider-settings">
      <section className="panel provider-list-panel" aria-labelledby="provider-settings-title">
        <div className="panel-heading">
          <div>
            <span className="eyebrow">PROMPT SERVICES</span>
            <h2 id="provider-settings-title">Prompt 服务设置</h2>
          </div>
          <span className="provider-lock">{providers.length} 个配置</span>
        </div>
        <p className="panel-subtitle">专家模式只调用所选服务编写 Prompt；音频、模型和全部生成步骤始终在本地。密钥由 Windows 凭据系统保存。</p>

        <div className="provider-list">
          {loading && providers.length === 0 && <p className="provider-empty">正在读取配置…</p>}
          {!loading && providers.length === 0 && <p className="provider-empty">尚未配置 Prompt 服务，请使用右侧预设添加。</p>}
          {providers.map((provider) => (
            <article className="provider-card" key={provider.id} data-default={provider.isDefault}>
              <div className="provider-card-copy">
                <div>
                  <strong>{provider.name}</strong>
                  {provider.isDefault && <span>默认</span>}
                </div>
                <code>{provider.model}</code>
                <small>{provider.baseUrl || "无 Base URL"} · {provider.providerType}</small>
                <small>{provider.hasApiKey ? "API Key 已安全保存" : "未保存 API Key"}</small>
              </div>
              <div className="provider-card-actions">
                <button className="secondary-button compact-button" type="button" disabled={busyId !== null} onClick={() => void testProvider(provider)}>测试 Prompt</button>
                <button className="secondary-button compact-button" type="button" disabled={busyId !== null} onClick={() => editProvider(provider)}>编辑</button>
                <button className="secondary-button compact-button" type="button" disabled={busyId !== null || provider.isDefault} onClick={() => void makeDefault(provider.id)}>设为默认</button>
                <button className="secondary-button compact-button danger" type="button" disabled={busyId !== null} onClick={() => void remove(provider)}>删除</button>
              </div>
            </article>
          ))}
        </div>
      </section>

      <section className="panel provider-form-panel" aria-labelledby="provider-form-title">
        <div className="panel-heading">
          <div>
            <span className="eyebrow">{editingId ? "EDIT" : "ADD"}</span>
            <h2 id="provider-form-title">{editingId ? "编辑 Prompt 服务" : "添加 Prompt 服务"}</h2>
          </div>
          {editingId && <button className="secondary-button compact-button" type="button" disabled={busyId !== null} onClick={() => resetForAdd()}>取消编辑</button>}
        </div>

        <form className="provider-form" onSubmit={(event) => void save(event)}>
          <label className="form-field" data-wide="true">
            <span>Prompt 服务预设</span>
            <select value={presetId} disabled={editingId !== null || busyId !== null} onChange={(event) => choosePreset(event.target.value)}>
              {editingId && !activePreset && <option value="">现有自定义配置</option>}
              {AI_PROVIDER_PRESETS.map((preset) => <option key={preset.id} value={preset.id}>{preset.name}</option>)}
            </select>
          </label>

          <label className="form-field">
            <span>服务 ID</span>
            <input value={draft.id} maxLength={128} required disabled={editingId !== null || busyId !== null} onChange={(event) => setDraft({ ...draft, id: event.target.value })} />
          </label>
          <label className="form-field">
            <span>显示名称</span>
            <input value={draft.name} maxLength={256} required disabled={busyId !== null} onChange={(event) => setDraft({ ...draft, name: event.target.value })} />
          </label>
          <label className="form-field" data-wide="true">
            <span>Base URL</span>
            <input value={draft.baseUrl} type="url" placeholder="https://…/v1" required={activePreset?.needs.includes("baseUrl")} disabled={busyId !== null} onChange={(event) => setDraft({ ...draft, baseUrl: event.target.value })} />
          </label>
          <label className="form-field" data-wide="true">
            <span>模型</span>
            <input value={draft.model} maxLength={256} required disabled={busyId !== null} onChange={(event) => setDraft({ ...draft, model: event.target.value })} />
          </label>
          <label className="form-field" data-wide="true">
            <span>API Key</span>
            <input value={draft.apiKey} type="password" autoComplete="off" placeholder={editingId && providers.find((provider) => provider.id === editingId)?.hasApiKey ? "已安全保存；留空保持不变" : activePreset?.needs.includes("apiKey") ? "必填" : "可选"} required={activePreset?.needs.includes("apiKey") && !(editingId && providers.find((provider) => provider.id === editingId)?.hasApiKey)} disabled={busyId !== null} onChange={(event) => setDraft({ ...draft, apiKey: event.target.value })} />
          </label>

          {error && <p className="inline-error provider-form-message" role="alert">{error}</p>}
          {message && <p className="provider-form-message success" role="status">{message}</p>}

          <button className="primary-button provider-save" type="submit" disabled={busyId !== null}>
            {busyId !== null ? "正在保存…" : editingId ? "保存修改" : "保存 Provider"}
          </button>
        </form>
      </section>
    </div>
  );
}

function availableProviderId(baseId: string, providers: readonly AiProviderDto[]): string {
  if (!providers.some((provider) => provider.id === baseId)) return baseId;
  let suffix = 2;
  while (providers.some((provider) => provider.id === `${baseId}-${suffix}`)) suffix += 1;
  return `${baseId}-${suffix}`;
}

export default ProviderSettings;
