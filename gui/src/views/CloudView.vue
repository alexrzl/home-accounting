<script setup lang="ts">
import { onMounted, ref } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import CloudProviderForm from '../components/CloudProviderForm.vue'
import PairingQr from '../components/PairingQr.vue'
import { cloudList, cloudRemove, cloudTest } from '../services/backend'
import { errorMessage } from '../services/types'
import type { CloudConfigRow } from '../services/types'
import { cloudProviderLabels as providerLabels } from '../utils/cloud'

const toast = useToast()
const confirm = useConfirm()

const configs = ref<CloudConfigRow[]>([])
const loading = ref(true)
const testingId = ref<string | null>(null)

const addVisible = ref(false)
const pairVisible = ref(false)
const pairConfigId = ref<string | null>(null)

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
  addVisible.value = true
}

async function onProviderSaved(): Promise<void> {
  addVisible.value = false
  await load()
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

function openPair(row: CloudConfigRow): void {
  pairConfigId.value = row.id
  pairVisible.value = true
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
              <Button text size="small" label="Pairing QR" @click="openPair(data)" />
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
      <CloudProviderForm
        v-if="addVisible"
        show-cancel
        @saved="onProviderSaved"
        @cancel="addVisible = false"
      />
    </Dialog>

    <Dialog
      v-model:visible="pairVisible"
      header="Pairing QR"
      modal
      class="form-dialog"
      @hide="pairConfigId = null"
    >
      <PairingQr v-if="pairConfigId !== null" :config-id="pairConfigId" />
      <template #footer>
        <Button label="Закрыть" outlined @click="pairVisible = false" />
      </template>
    </Dialog>
  </section>
</template>
