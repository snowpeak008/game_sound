import { invoke } from "@tauri-apps/api/core";

export interface AppInfoDto {
  readonly name: string;
  readonly version: string;
  readonly sampleRateHz: number;
}

export function getAppInfo(): Promise<AppInfoDto> {
  return invoke<AppInfoDto>("get_app_info");
}
