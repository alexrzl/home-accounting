import { defineStore } from 'pinia'
import { ref } from 'vue'
import { getConfig, setConfig } from '../services/backend'
import type { AppConfig, ConfigKey } from '../services/backend'

export const useConfigStore = defineStore('config', () => {
  const config = ref<AppConfig | null>(null)
  const loaded = ref(false)
  const error = ref<string | null>(null)

  async function load(): Promise<void> {
    try {
      config.value = await getConfig()
      error.value = null
    } catch (cause: unknown) {
      config.value = null
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      loaded.value = true
    }
  }

  async function set(key: ConfigKey, value: string): Promise<void> {
    await setConfig(key, value)
    if (config.value !== null) {
      if (key === 'first_run_done') {
        config.value.first_run_done = value === 'true'
      } else {
        config.value[key] = value
      }
    }
  }

  return { config, loaded, error, load, set }
})