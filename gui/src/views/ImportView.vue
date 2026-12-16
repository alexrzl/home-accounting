<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { RouterLink } from 'vue-router'
import Button from 'primevue/button'
import Column from 'primevue/column'
import DataTable from 'primevue/datatable'
import Message from 'primevue/message'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import { useToast } from 'primevue/usetoast'
import {
  errorMessage,
  importBatches,
  importFinalize,
  importRun,
  ocrAvailable,
  ocrRun,
  outboxPublish,
} from '../services/backend'
import type {
  BatchReport,
  ImportBatchRow,
  ImportRunDto,
  MatchOutcome,
  OcrReport,
  OcrRunDto,
  OutboxReport,
  ReceiptOcrOutcome,
} from '../services/types'

type Severity = 'secondary' | 'success' | 'info' | 'warn' | 'danger'

const toast = useToast()

const batches = ref<ImportBatchRow[]>([])
const loading = ref(true)
const running = ref(false)
const finalizing = ref(false)
const publishing = ref(false)
const runResult = ref<ImportRunDto | null>(null)
const finalizedReports = ref<BatchReport[] | null>(null)
const lastOutbox = ref<OutboxReport | null>(null)
const ocrEnabled = ref(false)
const ocrRunning = ref(false)
const ocrResult = ref<OcrRunDto | null>(null)

const statusLabels: Record<string, string> = {
  uploaded: 'Загружен',
  downloaded: 'Скачан',
  recognized: 'Распознан',
  needs_review: 'Нужна проверка',
  new_item: 'Новые позиции',
  committed: 'Проведён',
  cloud_deleted: 'Удалён из облака',
  retry_queue: 'Очередь повтора',
  manual_entry: 'Ручной ввод',
  error: 'Ошибка',
}

const statusSeverity: Record<string, Severity> = {
  uploaded: 'info',
  downloaded: 'info',
  recognized: 'info',
  needs_review: 'warn',
  new_item: 'warn',
  committed: 'success',
  cloud_deleted: 'success',
  retry_queue: 'warn',
  manual_entry: 'secondary',
  error: 'danger',
}

const reportStats = computed(() => {
  const report = runResult.value?.report
  if (report === undefined) {
    return []
  }
  return [
    { label: 'Просканировано', value: report.scanned_batches },
    { label: 'Обработано', value: report.processed_batches },
    { label: 'Пропущено', value: report.skipped_batches },
    { label: 'Новых операций', value: report.imported_transactions },
    { label: 'Дубликатов', value: report.duplicates },
    { label: 'Отложено фото', value: report.deferred_photos },
    { label: 'Удалено батчей', value: report.deleted_batches },
    { label: 'Ошибок', value: report.errors },
  ]
})

const matchingStats = computed(() => {
  const report = runResult.value?.matching
  if (report === undefined || report === null) {
    return []
  }
  return [
    { label: 'Проверено чеков', value: report.scanned },
    { label: 'Сопоставлено', value: report.matched_transactions },
    { label: 'Авто-коммит', value: report.auto_committed },
    { label: 'Новые позиции', value: report.new_items },
    { label: 'Дубликаты', value: report.duplicates },
    { label: 'Нужна проверка', value: report.needs_review },
    { label: 'Отклонено', value: report.rejected },
    { label: 'Ошибок', value: report.errors },
  ]
})

function ocrStats(report: OcrReport): { label: string; value: number }[] {
  return [
    { label: 'Проверено чеков', value: report.scanned },
    { label: 'Распознано', value: report.recognized },
    { label: 'Нужна проверка', value: report.needs_review },
    { label: 'Ошибок', value: report.failed },
  ]
}

const lastOcrReport = computed<OcrReport | null>(() => {
  if (ocrResult.value !== null) {
    return ocrResult.value.report
  }
  return runResult.value?.ocr ?? null
})

function showError(summary: string, cause: unknown): void {
  toast.add({
    severity: 'error',
    summary,
    detail: errorMessage(cause),
    life: 6000,
  })
}

function statusLabel(status: string): string {
  return statusLabels[status] ?? status
}

function severityOf(status: string): Severity {
  return statusSeverity[status] ?? 'secondary'
}

function formatDateTime(value: string | null): string {
  if (value === null || value.length === 0) {
    return '—'
  }
  if (value.length >= 16) {
    return value.slice(0, 16).replace('T', ' ')
  }
  return value
}

async function loadBatches(): Promise<void> {
  loading.value = true
  try {
    batches.value = await importBatches()
  } catch (cause: unknown) {
    showError('Не удалось загрузить батчи', cause)
  } finally {
    loading.value = false
  }
}

async function runImport(): Promise<void> {
  running.value = true
  runResult.value = null
  lastOutbox.value = null
  finalizedReports.value = null
  try {
    const result = await importRun()
    runResult.value = result
    toast.add({
      severity: 'success',
      summary: 'Импорт выполнен',
      detail: `Батчей обработано: ${result.report.processed_batches}, операций: ${result.report.imported_transactions}`,
      life: 6000,
    })
    if (result.ocr !== null) {
      toast.add({
        severity: result.ocr.failed > 0 ? 'warn' : 'info',
        summary: 'OCR чеков',
        detail: `Распознано: ${result.ocr.recognized}, нужна проверка: ${result.ocr.needs_review}, ошибок: ${result.ocr.failed}`,
        life: 7000,
      })
    }
    if (result.ocr_error !== null) {
      toast.add({
        severity: 'warn',
        summary: 'OCR не выполнен',
        detail: result.ocr_error,
        life: 8000,
      })
    }
    if (result.outbox_error !== null) {
      toast.add({
        severity: 'warn',
        summary: 'Outbox не опубликован',
        detail: result.outbox_error,
        life: 7000,
      })
    }
    await loadBatches()
  } catch (cause: unknown) {
    showError('Не удалось запустить импорт', cause)
  } finally {
    running.value = false
  }
}

async function finalizeCommitted(): Promise<void> {
  finalizing.value = true
  try {
    const reports = await importFinalize()
    finalizedReports.value = reports
    toast.add({
      severity: 'success',
      summary: 'Дочистка выполнена',
      detail: `Батчей дочищено: ${reports.length}`,
      life: 5000,
    })
    await loadBatches()
  } catch (cause: unknown) {
    showError('Не удалось дочистить committed-батчи', cause)
  } finally {
    finalizing.value = false
  }
}

async function publishOutbox(): Promise<void> {
  publishing.value = true
  try {
    const report = await outboxPublish()
    lastOutbox.value = report
    toast.add({
      severity: 'success',
      summary: 'Outbox опубликован',
      detail: `Опубликовано: ${report.published}, пропущено: ${report.skipped}, ошибок: ${report.failed}`,
      life: 6000,
    })
    await loadBatches()
  } catch (cause: unknown) {
    showError('Не удалось опубликовать outbox', cause)
  } finally {
    publishing.value = false
  }
}

async function runOcr(): Promise<void> {
  ocrRunning.value = true
  ocrResult.value = null
  try {
    const result = await ocrRun(100)
    ocrResult.value = result
    toast.add({
      severity: result.report.failed > 0 ? 'warn' : 'success',
      summary: 'OCR выполнен',
      detail: `Проверено: ${result.report.scanned}, распознано: ${result.report.recognized}, нужна проверка: ${result.report.needs_review}, ошибок: ${result.report.failed}`,
      life: 7000,
    })
    if (result.outbox_error !== null) {
      toast.add({
        severity: 'warn',
        summary: 'Outbox не опубликован',
        detail: result.outbox_error,
        life: 7000,
      })
    }
    await loadBatches()
  } catch (cause: unknown) {
    showError('Не удалось распознать чеки', cause)
  } finally {
    ocrRunning.value = false
  }
}

async function loadOcrAvailability(): Promise<void> {
  try {
    ocrEnabled.value = await ocrAvailable()
  } catch {
    ocrEnabled.value = false
  }
}

onMounted(async () => {
  await Promise.all([loadOcrAvailability(), loadBatches()])
})
</script>

<template>
  <section class="page">
    <div class="page-header">
      <div>
        <h1>Импорт</h1>
        <p class="import-subtitle">
          Батчи с Android-устройства: импорт расходов, фото чеков, матчинг и публикация
          статусов в облако.
        </p>
      </div>
      <div class="page-header-actions">
        <Button
          v-if="ocrEnabled"
          label="Распознать чеки"
          outlined
          :loading="ocrRunning"
          @click="runOcr"
        />
        <Button label="Запустить импорт" :loading="running" @click="runImport" />
        <Button
          label="Дочистить committed"
          outlined
          :loading="finalizing"
          @click="finalizeCommitted"
        />
        <Button
          label="Опубликовать outbox"
          outlined
          :loading="publishing"
          @click="publishOutbox"
        />
      </div>
    </div>

    <Message v-if="ocrEnabled" severity="info" :closable="false">
      OCR доступен: AI-модель (если включена в «Настройках») или portable Python +
      Tesseract как фолбэк. «Распознать чеки» обработает скачанные фото и обновит
      статусы; импорт запускает OCR автоматически. Уже распознанные чеки можно
      перераспознать кнопкой «Распознать» в разделе
      <RouterLink to="/receipts">«Чеки»</RouterLink>.
    </Message>
    <Message v-else severity="warn" :closable="false">
      OCR в этой сборке недоступен (Linux/демо) — распознавание выполняет CLI
      <code>finance import</code> (или Android-устройство). Уже распознанные чеки
      разбираются в разделе
      <RouterLink to="/receipts">«Чеки»</RouterLink>.
    </Message>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 5" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable :value="batches" striped-rows>
        <Column field="batch_id" header="Батч" />
        <Column field="device_id" header="Устройство" />
        <Column header="Статус">
          <template #body="{ data }: { data: ImportBatchRow }">
            <Tag :value="statusLabel(data.status)" :severity="severityOf(data.status)" />
          </template>
        </Column>
        <Column header="Получен">
          <template #body="{ data }: { data: ImportBatchRow }">
            {{ formatDateTime(data.received_at) }}
          </template>
        </Column>
        <Column header="Обновлён">
          <template #body="{ data }: { data: ImportBatchRow }">
            {{ formatDateTime(data.updated_at) }}
          </template>
        </Column>
        <Column field="attempts" header="Попытки" />
        <Column header="Ошибка">
          <template #body="{ data }: { data: ImportBatchRow }">
            <span class="import-error">{{ data.error ?? '—' }}</span>
          </template>
        </Column>
        <template #empty>Батчей пока нет.</template>
      </DataTable>
    </div>

    <Message v-if="finalizedReports !== null" severity="success" :closable="false">
      Дочистка committed: обработано батчей — {{ finalizedReports.length }}.
    </Message>

    <div v-if="lastOutbox !== null" class="import-card">
      <h2>Публикация outbox</h2>
      <div class="import-stats">
        <div class="import-stat">
          <span class="import-stat-label">Опубликовано</span>
          <span class="import-stat-value">{{ lastOutbox.published }}</span>
        </div>
        <div class="import-stat">
          <span class="import-stat-label">Пропущено</span>
          <span class="import-stat-value">{{ lastOutbox.skipped }}</span>
        </div>
        <div class="import-stat">
          <span class="import-stat-label">Ошибок</span>
          <span class="import-stat-value">{{ lastOutbox.failed }}</span>
        </div>
      </div>
      <ul v-if="lastOutbox.errors.length > 0" class="import-errors">
        <li v-for="(error, index) in lastOutbox.errors" :key="index">{{ error }}</li>
      </ul>
    </div>

    <template v-if="runResult !== null">
      <div class="import-card">
        <h2>Результат импорта</h2>
        <div class="import-stats">
          <div v-for="stat in reportStats" :key="stat.label" class="import-stat">
            <span class="import-stat-label">{{ stat.label }}</span>
            <span class="import-stat-value">{{ stat.value }}</span>
          </div>
        </div>

        <div class="table-scroll">
          <DataTable :value="runResult.report.batches" size="small" striped-rows>
            <Column field="batch_id" header="Батч" />
            <Column field="device_id" header="Устройство" />
            <Column header="Статус">
              <template #body="{ data }: { data: BatchReport }">
                <Tag :value="statusLabel(data.status)" :severity="severityOf(data.status)" />
              </template>
            </Column>
            <Column field="transactions" header="Операции" />
            <Column field="duplicates" header="Дубликаты" />
            <Column field="photos" header="Фото" />
            <Column field="deferred_photos" header="Отложено фото" />
            <Column header="Ошибка">
              <template #body="{ data }: { data: BatchReport }">
                <span class="import-error">{{ data.error ?? '—' }}</span>
              </template>
            </Column>
            <template #empty>Обработанных батчей нет.</template>
          </DataTable>
        </div>
      </div>

      <Message
        v-if="runResult !== null && runResult.ocr_error !== null"
        severity="warn"
        :closable="false"
      >
        OCR не выполнен: {{ runResult.ocr_error }}
      </Message>

      <div v-if="lastOcrReport !== null" class="import-card">
        <h2>OCR чеков</h2>
        <div class="import-stats">
          <div v-for="stat in ocrStats(lastOcrReport)" :key="stat.label" class="import-stat">
            <span class="import-stat-label">{{ stat.label }}</span>
            <span class="import-stat-value">{{ stat.value }}</span>
          </div>
        </div>

        <div v-if="lastOcrReport.outcomes.length > 0" class="table-scroll">
          <DataTable :value="lastOcrReport.outcomes" size="small" striped-rows>
            <Column field="receipt_id" header="Чек" />
            <Column header="Статус">
              <template #body="{ data }: { data: ReceiptOcrOutcome }">
                <Tag :value="statusLabel(data.status)" :severity="severityOf(data.status)" />
              </template>
            </Column>
            <Column header="Уверенность">
              <template #body="{ data }: { data: ReceiptOcrOutcome }">
                {{ data.confidence === null ? '—' : data.confidence.toFixed(3) }}
              </template>
            </Column>
            <Column header="Ошибка">
              <template #body="{ data }: { data: ReceiptOcrOutcome }">
                <span class="import-error">{{ data.error ?? '—' }}</span>
              </template>
            </Column>
          </DataTable>
        </div>
        <p v-else class="import-muted">Нет чеков, ожидающих OCR.</p>
      </div>

      <div class="import-card">
        <h2>Матчинг чеков</h2>
        <div class="import-stats">
          <div v-for="stat in matchingStats" :key="stat.label" class="import-stat">
            <span class="import-stat-label">{{ stat.label }}</span>
            <span class="import-stat-value">{{ stat.value }}</span>
          </div>
        </div>

        <div v-if="runResult.matching.receipts.length > 0" class="table-scroll">
          <DataTable :value="runResult.matching.receipts" size="small" striped-rows>
            <Column field="receipt_id" header="Чек" />
            <Column header="Статус">
              <template #body="{ data }: { data: MatchOutcome }">
                <Tag :value="statusLabel(data.status)" :severity="severityOf(data.status)" />
              </template>
            </Column>
            <Column field="reason" header="Причина" />
            <Column field="candidate_count" header="Кандидатов" />
            <Column header="Ошибка">
              <template #body="{ data }: { data: MatchOutcome }">
                <span class="import-error">{{ data.error ?? '—' }}</span>
              </template>
            </Column>
          </DataTable>
        </div>
        <p v-else class="import-muted">Матчинг не нашёл чеков для обработки.</p>
      </div>

      <div class="import-card">
        <h2>Публикация outbox после импорта</h2>
        <Message v-if="runResult.outbox_error !== null" severity="warn" :closable="false">
          {{ runResult.outbox_error }}
        </Message>
        <div v-else-if="runResult.outbox !== null" class="import-stats">
          <div class="import-stat">
            <span class="import-stat-label">Опубликовано</span>
            <span class="import-stat-value">{{ runResult.outbox.published }}</span>
          </div>
          <div class="import-stat">
            <span class="import-stat-label">Пропущено</span>
            <span class="import-stat-value">{{ runResult.outbox.skipped }}</span>
          </div>
          <div class="import-stat">
            <span class="import-stat-label">Ошибок</span>
            <span class="import-stat-value">{{ runResult.outbox.failed }}</span>
          </div>
        </div>
        <p v-else class="import-muted">Outbox не публиковался.</p>
      </div>
    </template>
  </section>
</template>

<style scoped>
.import-subtitle {
  margin: 0.25rem 0 0;
  max-width: 60rem;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.import-card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding: 1rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.import-card h2 {
  margin: 0;
  font-size: 1.125rem;
}

.import-stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr));
  gap: 0.75rem;
}

.import-stat {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  padding: 0.625rem 0.75rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.5rem;
}

.import-stat-label {
  color: var(--p-text-muted-color);
  font-size: 0.75rem;
}

.import-stat-value {
  font-size: 1.25rem;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.import-error {
  color: var(--p-red-600, #dc2626);
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}

.import-errors {
  margin: 0;
  padding-left: 1.25rem;
  color: var(--p-red-600, #dc2626);
  font-size: 0.8125rem;
}

.import-muted {
  margin: 0;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

code {
  padding: 0 0.25rem;
  border-radius: 0.25rem;
  background: var(--p-content-hover-background);
  font-family: ui-monospace, monospace;
  font-size: 0.8125rem;
}
</style>
