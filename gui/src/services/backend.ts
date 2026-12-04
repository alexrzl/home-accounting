import { invoke } from '@tauri-apps/api/core'

export interface AppConfig {
  language: string
  theme: string
  base_currency: string
  first_run_done: boolean
}

export type ConfigKey = keyof AppConfig

const MOCK_STORAGE_KEY = 'finance.config'

const MOCK_DEFAULTS: Record<ConfigKey, string> = {
  language: 'ru',
  theme: 'light',
  base_currency: 'RUB',
  first_run_done: 'false',
}

export function isTauri(): boolean {
  return typeof window !== 'undefined' && window.__TAURI_INTERNALS__ !== undefined
}

function readMock(): Record<ConfigKey, string> {
  const raw = localStorage.getItem(MOCK_STORAGE_KEY)
  if (raw === null) {
    return { ...MOCK_DEFAULTS }
  }
  const parsed: unknown = JSON.parse(raw)
  const record = { ...MOCK_DEFAULTS }
  if (typeof parsed === 'object' && parsed !== null) {
    for (const key of Object.keys(MOCK_DEFAULTS) as ConfigKey[]) {
      const value = (parsed as Record<string, unknown>)[key]
      if (typeof value === 'string') {
        record[key] = value
      }
    }
  }
  return record
}

function writeMock(record: Record<ConfigKey, string>): void {
  localStorage.setItem(MOCK_STORAGE_KEY, JSON.stringify(record))
}

export async function getConfig(): Promise<AppConfig> {
  if (isTauri()) {
    return invoke<AppConfig>('get_config')
  }
  const record = readMock()
  return {
    language: record.language,
    theme: record.theme,
    base_currency: record.base_currency,
    first_run_done: record.first_run_done === 'true',
  }
}

export async function setConfig(key: ConfigKey, value: string): Promise<void> {
  if (isTauri()) {
    await invoke('set_config', { key, value })
    return
  }
  const record = readMock()
  record[key] = value
  writeMock(record)
}