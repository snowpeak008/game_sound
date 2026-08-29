import darkNeutral from "./dark-neutral.json";

export const THEME_SCHEMA_VERSION = 1 as const;
export const DEFAULT_THEME_ID = "dark-neutral" as const;

export const REQUIRED_THEME_TOKENS = [
  "surface.canvas",
  "surface.panel",
  "surface.raised",
  "surface.border",
  "text.primary",
  "text.secondary",
  "text.muted",
  "accent.primary",
  "accent.soft",
  "status.safe",
  "focus.ring",
  "waveform.primary",
  "meter.safe",
] as const;

export type ThemeTokenKey = (typeof REQUIRED_THEME_TOKENS)[number];
export type ThemeMode = "dark" | "light" | "high-contrast";
export type ThemeTokenMap = Record<string, string> & Record<ThemeTokenKey, string>;
export type ThemePack = {
  readonly "schema.version": typeof THEME_SCHEMA_VERSION;
  readonly "theme.id": string;
  readonly "theme.name": string;
  readonly "theme.mode": ThemeMode;
  readonly tokens: ThemeTokenMap;
};
export type ThemePackErrorCode =
  | "THEME_SCHEMA_UNSUPPORTED"
  | "THEME_PACK_INVALID"
  | "THEME_TOKEN_MISSING"
  | "THEME_TOKEN_INVALID";

export interface ThemePackErrorDetails {
  readonly themeId?: string;
  readonly token?: string;
}

export interface ThemeApplyResult {
  readonly appliedThemeId: string;
  readonly fallbackUsed: boolean;
  readonly errorCode?: ThemePackErrorCode;
  readonly tokensApplied: number;
}

export interface ThemeDataset {
  theme?: string;
  themeMode?: string;
  themeFallback?: string;
  themeFallbackReason?: string;
  [name: string]: string | undefined;
}

export interface ThemeRoot {
  readonly style: Pick<CSSStyleDeclaration, "setProperty">;
  readonly dataset: ThemeDataset;
}

export class ThemePackError extends Error {
  readonly code: ThemePackErrorCode;
  readonly details: ThemePackErrorDetails;

  constructor(code: ThemePackErrorCode, message: string, details: ThemePackErrorDetails = {}) {
    super(message);
    this.name = "ThemePackError";
    this.code = code;
    this.details = details;
  }
}

const THEME_ID_PATTERN = /^[a-z][a-z0-9-]{2,63}$/u;
const TOKEN_KEY_PATTERN = /^(surface|text|accent|status|focus|waveform|meter)\.[a-z][a-z0-9-]*$/u;
const COLOR_PATTERN = /^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/u;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function requireString(pack: Record<string, unknown>, key: string): string {
  const value = pack[key];
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new ThemePackError("THEME_PACK_INVALID", `Invalid ThemePack field: ${key}`);
  }
  return value;
}

function requireThemeMode(pack: Record<string, unknown>): ThemeMode {
  const value = pack["theme.mode"];
  if (value === "dark" || value === "light" || value === "high-contrast") {
    return value;
  }
  throw new ThemePackError("THEME_PACK_INVALID", "Invalid ThemePack field: theme.mode");
}

function validateTokenValue(themeId: string, token: string, value: unknown): string {
  if (!TOKEN_KEY_PATTERN.test(token) || typeof value !== "string" || !COLOR_PATTERN.test(value)) {
    throw new ThemePackError("THEME_TOKEN_INVALID", `Invalid ThemePack token: ${token}`, {
      themeId,
      token,
    });
  }
  return value;
}

export function validateThemePack(candidate: unknown): ThemePack {
  if (!isRecord(candidate)) {
    throw new ThemePackError("THEME_PACK_INVALID", "ThemePack must be an object.");
  }

  const version = candidate["schema.version"];
  if (version !== THEME_SCHEMA_VERSION) {
    const code = typeof version === "number" && version > THEME_SCHEMA_VERSION
      ? "THEME_SCHEMA_UNSUPPORTED"
      : "THEME_PACK_INVALID";
    throw new ThemePackError(code, `Unsupported ThemePack schema version: ${String(version)}`);
  }

  const themeId = requireString(candidate, "theme.id");
  if (!THEME_ID_PATTERN.test(themeId)) {
    throw new ThemePackError("THEME_PACK_INVALID", `Invalid ThemePack id: ${themeId}`, {
      themeId,
    });
  }
  requireString(candidate, "theme.name");
  requireThemeMode(candidate);

  const tokens = candidate.tokens;
  if (!isRecord(tokens)) {
    throw new ThemePackError("THEME_PACK_INVALID", "ThemePack tokens must be an object.", {
      themeId,
    });
  }

  for (const token of REQUIRED_THEME_TOKENS) {
    if (!(token in tokens)) {
      throw new ThemePackError("THEME_TOKEN_MISSING", `Missing required ThemePack token: ${token}`, {
        themeId,
        token,
      });
    }
  }

  for (const [token, value] of Object.entries(tokens)) {
    validateTokenValue(themeId, token, value);
  }

  return candidate as ThemePack;
}

function cssVariableName(token: string): string {
  return `--${token.replaceAll(".", "-")}`;
}

function writeTheme(root: ThemeRoot, pack: ThemePack): void {
  for (const [token, value] of Object.entries(pack.tokens)) {
    root.style.setProperty(cssVariableName(token), value);
  }
  root.dataset.theme = pack["theme.id"];
  root.dataset.themeMode = pack["theme.mode"];
}

function normalizeThemeError(error: unknown): ThemePackError {
  if (error instanceof ThemePackError) {
    return error;
  }
  return new ThemePackError("THEME_PACK_INVALID", "ThemePack validation failed.");
}

export function getDefaultThemePack(): ThemePack {
  return validateThemePack(darkNeutral);
}

export function applyThemePack(
  candidate: unknown,
  root: ThemeRoot = document.documentElement,
): ThemeApplyResult {
  let pack: ThemePack;
  let failure: ThemePackError | undefined;
  try {
    pack = validateThemePack(candidate);
  } catch (error) {
    failure = normalizeThemeError(error);
    pack = getDefaultThemePack();
  }

  writeTheme(root, pack);
  if (failure) {
    root.dataset.themeFallback = DEFAULT_THEME_ID;
    root.dataset.themeFallbackReason = failure.code;
  } else {
    delete root.dataset.themeFallback;
    delete root.dataset.themeFallbackReason;
  }

  return {
    appliedThemeId: pack["theme.id"],
    fallbackUsed: failure !== undefined,
    errorCode: failure?.code,
    tokensApplied: Object.keys(pack.tokens).length,
  };
}

export function applyDefaultTheme(root: ThemeRoot = document.documentElement): ThemeApplyResult {
  return applyThemePack(darkNeutral, root);
}
