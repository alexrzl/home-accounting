<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import InputText from 'primevue/inputtext'
import Password from 'primevue/password'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import { cloudAdd, cloudList, cloudPair, cloudRemove, cloudTest } from '../services/backend'
import { errorMessage } from '../services/types'
import type { CloudConfigRow, CloudProviderKind, PairDto } from '../services/types'

const toast = useToast()
const confirm = useConfirm()

const configs = ref<CloudConfigRow[]>([])
const loading = ref(true)
const testingId = ref<string | null>(null)
const pairingId = ref<string | null>(null)

const addVisible = ref(false)
const saving = ref(false)
const form = ref({
  provider: 'webdav' as CloudProviderKind,
  url: '',
  root: '',
  token: '',
})

const pairVisible = ref(false)
const pair = ref<PairDto | null>(null)

const providerOptions: { label: string; value: CloudProviderKind }[] = [
  { label: 'WebDAV', value: 'webdav' },
  { label: 'S3', value: 's3' },
  { label: 'Локальная папка', value: 'local' },
]

const providerLabels: Record<CloudProviderKind, string> = {
  webdav: 'WebDAV',
  s3: 'S3',
  local: 'local',
}

// Конвенции токенов по провайдерам (DECISIONS §10 / AI_SPEC §8)
const providerHints: Record<CloudProviderKind, string> = {
  local: 'url — путь к папке синхронизации; по умолчанию без шифрования (cloud.encrypt=true включает E2E).',
  webdav: 'url — адрес WebDAV; token в формате "user:password"; E2E включено всегда.',
  s3: 'url — endpoint; root — "bucket/prefix"; token в формате "access_key:secret_key"; E2E включено всегда.',
}

const providerHint = computed<string>(() => providerHints[form.value.provider])

const pairSrc = computed<string>(() =>
  pair.value === null ? '' : `data:image/svg+xml;base64,${pair.value.qr_svg_base64}`,
)

function showError(detail: string): void {
  toast.add({ severity: 'error', summary: 'Ошибка', detail, life: 5000 })
}

async function load(): Promise<void> {
  loading.value = true
  try {
    configs.value = await cloudList()
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    loading.value = false
  }
}

onMounted(load)

function openAdd(): void {
  form.value = { provider: 'webdav', url: '', root: '', token: '' }
  addVisible.value = true
}

async function saveAdd(): Promise<void> {
  const url = form.value.url.trim()
  if (url.length === 0) {
    showError('Заполните url (адрес или путь провайдера)')
    return
  }
  const token = form.value.token.trim()
  saving.value = true
  try {
    await cloudAdd({
      provider: form.value.provider,
      url,
      root: form.value.root.trim(),
      token: token.length > 0 ? token : null,
    })
    addVisible.value = false
    await load()
    toast.add({ severity: 'success', summary: 'Конфиг добавлен', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    saving.value = false
  }
}

async function runTest(row: CloudConfigRow): Promise<void> {
  testingId.value = row.id
  try {
    await cloudTest(row.id)
    toast.add({
      severity: 'success',
      summary: 'Провайдер доступен',
      detail: `${providerLabels[row.provider]} · ${row.url}`,
      life: 3000,
    })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    testingId.value = null
  }
}

function confirmDelete(row: CloudConfigRow): void {
  confirm.require({
    header: 'Удаление облачного конфига',
    message: `Удалить ${providerLabels[row.provider]} · ${row.url}? Токен будет стёрт из секретного хранилища.`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await cloudRemove(row.id)
        await load()
        toast.add({ severity: 'success', summary: 'Конфиг удалён', life: 3000 })
      } catch (cause: unknown) {
        showError(errorMessage(cause))
      }
    },
  })
}

async function openPair(row: CloudConfigRow): Promise<void> {
  pairingId.value = row.id
  try {
    pair.value = await cloudPair(row.id)
    pairVisible.value = true
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    pairingId.value = null
  }
}
</script>

<template>
  <section class="page">
    <ConfirmDialog />
    <div class="page-header">
      <h1>Облако</h1>
      <div class="page-header-actions">
        <Button label="Добавить провайдер" @click="openAdd" />
      </div>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 3" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable :value="configs" data-key="id" striped-rows>
        <Column header="Провайдер">
          <template #body="{ data }: { data: CloudConfigRow }">
            <Tag :value="providerLabels[data.provider]" severity="info" />
          </template>
        </Column>
        <Column field="url" header="URL / путь" />
        <Column header="Root">
          <template #body="{ data }: { data: CloudConfigRow }">
            {{ data.root.length > 0 ? data.root : '—' }}
          </template>
        </Column>
        <Column header="Токен">
          <template #body="{ data }: { data: CloudConfigRow }">
            <Tag
              v-if="data.token_ref !== null"
              value="в хранилище"
              severity="success"
            />
            <span v-else>—</span>
          </template>
        </Column>
        <Column header="Действия">
          <template #body="{ data }: { data: CloudConfigRow }">
            <div class="row-actions">
              <Button
                text
                size="small"
                label="Проверить"
                :loading="testingId === data.id"
                @click="runTest(data)"
              />
              <Button
                text
                size="small"
                label="Pairing QR"
                :loading="pairingId === data.id"
                @click="openPair(data)"
              />
              <Button
                text
                size="small"
                severity="danger"
                label="Удалить"
                @click="confirmDelete(data)"
              />
            </div>
          </template>
        </Column>
        <template #empty>Облачные провайдеры ещё не настроены.</template>
      </DataTable>
    </div>

    <Dialog v-model:visible="addVisible" header="Новый облачный провайдер" modal class="form-dialog">
      <div class="form-grid">
        <label class="form-field">
          <span>Провайдер</span>
          <Select
            v-model="form.provider"
            :options="providerOptions"
            option-label="label"
            option-value="value"
          />
        </label>
        <label class="form-field">
          <span>URL</span>
          <InputText v-model="form.url" autofocus placeholder="https://disk.example.com/dav" />
        </label>
        <label class="form-field">
          <span>Root (префикс)</span>
          <InputText v-model="form.root" placeholder="bucket/prefix или пусто" />
        </label>
        <label class="form-field">
          <span>Токен (секрет)</span>
          <Password v-model="form.token" :feedback="false" toggle-mask fluid />
        </label>
      </div>
      <p class="form-hint">{{ providerHint }}</p>
      <template #footer>
        <Button label="Отмена" outlined :disabled="saving" @click="addVisible = false" />
        <Button label="Сохранить" :loading="saving" @click="saveAdd" />
      </template>
    </Dialog>

    <Dialog v-model:visible="pairVisible" header="Pairing QR" modal class="form-dialog">
      <div class="pair-body">
        <img
          v-if="pair !== null"
          :src="pairSrc"
          alt="QR-код для сопряжения с Android"
          class="pair-qr"
        />
        <p class="form-hint">
          Payload содержит семейный ключ E2E и токен провайдера — это секрет. Показывайте QR только
          своему Android-устройству и не пересылайте его третьим лицам.
        </p>
        <pre v-if="pair !== null" class="pair-payload">{{ pair.payload }}</pre>
      </div>
      <template #footer>
        <Button label="Закрыть" outlined @click="pairVisible = false" />
      </template>
    </Dialog>
  </section>
</template>

<style scoped>
.pair-body {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  align-items: center;
}

.pair-qr {
  width: 320px;
  max-width: 100%;
  height: auto;
  background: #ffffff;
  border: 1px solid var(--p-content-border-color, #d4d4d8);
  border-radius: 8px;
}

.pair-payload {
  width: 100%;
  max-height: 12rem;
  overflow: auto;
  margin: 0;
  padding: 0.5rem 0.75rem;
  font-size: 0.75rem;
  white-space: pre-wrap;
  word-break: break-all;
  background: var(--p-content-hover-background);
  border-radius: 8px;
}
</style>
