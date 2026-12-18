<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Button from 'primevue/button'
import Message from 'primevue/message'
import Skeleton from 'primevue/skeleton'
import { cloudPair } from '../services/backend'
import { errorMessage } from '../services/types'
import type { PairDto } from '../services/types'

const props = defineProps<{
  configId: string
}>()

const pair = ref<PairDto | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)

const pairSrc = computed<string>(() =>
  pair.value === null ? '' : `data:image/svg+xml;base64,${pair.value.qr_svg_base64}`
)

async function load(): Promise<void> {
  loading.value = true
  error.value = null
  pair.value = null
  try {
    pair.value = await cloudPair(props.configId)
  } catch (cause: unknown) {
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

watch(
  () => props.configId,
  () => {
    void load()
  },
  { immediate: true }
)
</script>

<template>
  <div class="pair-body">
    <div v-if="loading" class="pair-loading">
      <Skeleton width="20rem" height="20rem" border-radius="0.5rem" />
      <p class="pair-hint">Готовим QR-код…</p>
    </div>
    <template v-else-if="error !== null">
      <Message severity="error" :closable="false">
        Не удалось получить QR-код: {{ error }}
      </Message>
      <Button label="Повторить" size="small" outlined @click="load" />
    </template>
    <template v-else-if="pair !== null">
      <img
        :src="pairSrc"
        alt="QR-код для сопряжения с Android"
        class="pair-qr"
      />
      <p class="pair-hint">
        Payload содержит семейный ключ E2E и токен провайдера — это секрет. Показывайте QR только
        своему Android-устройству и не пересылайте его третьим лицам.
      </p>
      <details class="pair-details">
        <summary>Показать payload (секрет)</summary>
        <pre class="pair-payload">{{ pair.payload }}</pre>
      </details>
    </template>
  </div>
</template>

<style scoped>
.pair-body {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  align-items: center;
  width: 100%;
}

.pair-loading {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.5rem;
  width: 100%;
}

.pair-qr {
  width: 320px;
  max-width: 100%;
  height: auto;
  background: #ffffff;
  border: 1px solid var(--p-content-border-color, #d4d4d8);
  border-radius: 8px;
}

.pair-hint {
  margin: 0;
  font-size: 0.875rem;
  color: var(--p-text-muted-color);
}

.pair-details {
  width: 100%;
  font-size: 0.8125rem;
}

.pair-details summary {
  cursor: pointer;
  color: var(--p-text-muted-color);
}

.pair-payload {
  width: 100%;
  max-height: 12rem;
  overflow: auto;
  margin: 0.5rem 0 0;
  padding: 0.5rem 0.75rem;
  font-size: 0.75rem;
  white-space: pre-wrap;
  word-break: break-all;
  background: var(--p-content-hover-background);
  border-radius: 8px;
}
</style>
