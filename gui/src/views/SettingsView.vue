<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import Button from 'primevue/button'
import Checkbox from 'primevue/checkbox'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import InputText from 'primevue/inputtext'
import Message from 'primevue/message'
import ProgressBar from 'primevue/progressbar'
import Select from 'primevue/select'
import Tag from 'primevue/tag'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import {
  appVersion,
  backupCreate,
  backupRestore,
  doctorRun,
  errorMessage,
  ocrAiClearKey,
  ocrAiSave,
  ocrAiSettings,
  ocrAiTest,
  onUpdateProgress,
  updateApply,
  updateCheck,
  updateSetSource,
} from '../services/backend'
import type { UpdateProgress } from '../services/backend'
import type {
  DoctorCheck,
  DoctorReport,
  OcrAiSettings,
  UpdateInfo,
  UpdateSourceName,
} from '../services/types'
import { currencyOptions } from '../utils/currencies'
import { useConfigStore } from '../stores/config'

const toast = useToast()
const confirm = useConfirm()
const configStore = useConfigStore()
const router = useRouter()

function openWizard(): void {
  void router.push({ name: 'wizard', query: { reopen: '1' } })
}

const baseCurrency = ref(configStore.config?.base_currency ?? 'RUB')
const savingBaseCurrency = ref(false)

const source = ref<UpdateSourceName>('github')
const savingSource = ref(false)
const sourceOptions: { label: string; value: UpdateSourceName }[] = [
  { label: 'GitHub Releases', value: 'github' },
  { label: 'Свой сервер (VPS)', value: 'vps' },
  { label: 'S3 / MinIO', value: 's3' },
]

const sourceLabels: Record<UpdateSourceName, string> = {
  github: 'GitHub Releases',
  vps: 'Свой сервер (VPS)',
  s3: 'S3 / MinIO',
  manual: 'Локальный файл',
}

const updateInfo = ref<UpdateInfo | null>(null)
const currentVersion = ref('')
const checking = ref(false)
const checkingFile = ref(false)
const applying = ref(false)
const downloadProgress = ref<UpdateProgress | null>(null)
const manifestPath = ref('')
const lastApplyPath = ref<string | null>(null)

const doctorReport = ref<DoctorReport | null>(null)
const doctorLoading = ref(false)
const doctorChecks = computed<DoctorCheck[]>(() => doctorReport.value?.checks ?? [])

const backupPath = ref<string | null>(null)
const backupLoading = ref(false)
const restorePath = ref('')
const restoreLoading = ref(false)
const restoreMessage = ref<string | null>(null)

const ocrAi = ref<OcrAiSettings | null>(null)
const aiEnabled = ref(false)
const aiBaseUrl = ref('')
const aiModel = ref('')
const aiTimeout = ref('120')
const aiApiKey = ref('')
const aiSaving = ref(false)
const aiTesting = ref(false)
const aiClearing = ref(false)

const versionTag = computed(() => {
  const info = updateInfo.value
  if (info !== null) {
    return `v${info.current_version}`
  }
  return currentVersion.value.length > 0 ? `v${currentVersion.value}` : 'версия неизвестна'
})

const downloadPercent = computed<number | null>(() => {
  const progress = downloadProgress.value
  if (progress === null || progress.total === null || progress.total <= 0) {
    return null
  }
  return Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
})

const downloadLabel = computed(() => {
  const progress = downloadProgress.value
  if (progress === null) {
    return 'Скачивание…'
  }
  if (progress.total === null) {
    return `Скачано ${formatBytes(progress.downloaded)}`
  }
  return `${formatBytes(progress.downloaded)} из ${formatBytes(progress.total)} · ${downloadPercent.value ?? 0}%`
})

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} Б`
  }
  const units = ['КБ', 'МБ', 'ГБ']
  let value = bytes / 1024
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit += 1
  }
  return `${value.toFixed(value >= 10 ? 0 : 1)} ${units[unit]}`
}

onMounted(async () => {
  void loadOcrAi()
  try {
    currentVersion.value = await appVersion()
  } catch {
    // версия — вспомогательная информация, без тоста
  }
})

function applyOcrAi(settings: OcrAiSettings): void {
  ocrAi.value = settings
  aiEnabled.value = settings.enabled
  aiBaseUrl.value = settings.base_url
  aiModel.value = settings.model
  aiTimeout.value = String(settings.timeout_secs)
  aiApiKey.value = ''
}

async function loadOcrAi(): Promise<void> {
  try {
    applyOcrAi(await ocrAiSettings())
  } catch {
    // Настройки AI-OCR — вспомогательный блок; остальной экран должен работать.
  }
}

async function saveOcrAi(): Promise<void> {
  const timeout = Number(aiTimeout.value)
  if (!Number.isFinite(timeout)) {
    showError('Настройки AI-OCR', 'Таймаут должен быть числом')
    return
  }
  aiSaving.value = true
  try {
    const key = aiApiKey.value.trim()
    const settings = await ocrAiSave({
      enabled: aiEnabled.value,
      base_url: aiBaseUrl.value,
      model: aiModel.value,
      timeout_secs: timeout,
      api_key: key.length > 0 ? key : null,
    })
    applyOcrAi(settings)
    showSuccess(
      'Настройки AI-OCR сохранены',
      settings.enabled ? 'AI используется первым, Tesseract — фолбэк' : 'AI выключен',
    )
  } catch (cause: unknown) {
    showError('Не удалось сохранить настройки AI-OCR', cause)
  } finally {
    aiSaving.value = false
  }
}

async function clearOcrAiKey(): Promise<void> {
  aiClearing.value = true
  try {
    applyOcrAi(await ocrAiClearKey())
    showSuccess('API-ключ удалён')
  } catch (cause: unknown) {
    showError('Не удалось удалить API-ключ', cause)
  } finally {
    aiClearing.value = false
  }
}

async function testOcrAi(): Promise<void> {
  const timeout = Number(aiTimeout.value)
  if (!Number.isFinite(timeout)) {
    showError('Проверка AI-модели', 'Таймаут должен быть числом')
    return
  }
  if (!aiEnabled.value) {
    showError('Проверка AI-модели', 'Сначала включите AI-распознавание')
    return
  }
  aiTesting.value = true
  try {
    const key = aiApiKey.value.trim()
    const saved = await ocrAiSave({
      enabled: true,
      base_url: aiBaseUrl.value,
      model: aiModel.value,
      timeout_secs: timeout,
      api_key: key.length > 0 ? key : null,
    })
    applyOcrAi(saved)
  } catch (cause: unknown) {
    showError('Не удалось сохранить настройки AI-OCR', cause)
    aiTesting.value = false
    return
  }
  try {
    const answer = await ocrAiTest()
    showSuccess('AI-модель доступна', answer)
  } catch (cause: unknown) {
    showError('AI-модель недоступна', cause)
  } finally {
    aiTesting.value = false
  }
}

const canApply = computed(() => updateInfo.value !== null && updateInfo.value.available)

function sourceLabel(name: string): string {
  return name in sourceLabels ? sourceLabels[name as UpdateSourceName] : name
}

function checkSeverity(status: string): 'success' | 'danger' | 'secondary' {
  if (status === 'ok') {
    return 'success'
  }
  if (status === 'fail') {
    return 'danger'
  }
  return 'secondary'
}

function formatDateTime(value: string): string {
  if (value.length === 0) {
    return '—'
  }
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) {
    return value
  }
  return parsed.toLocaleString('ru-RU', { dateStyle: 'short', timeStyle: 'short' })
}

function showError(summary: string, cause: unknown): void {
  toast.add({ severity: 'error', summary, detail: errorMessage(cause), life: 6000 })
}

function showSuccess(summary: string, detail?: string): void {
  toast.add({ severity: 'success', summary, detail, life: 5000 })
}

async function saveBaseCurrency(): Promise<void> {
  savingBaseCurrency.value = true
  try {
    await configStore.set('base_currency', baseCurrency.value)
    showSuccess('Базовая валюта сохранена', baseCurrency.value)
  } catch (cause: unknown) {
    showError('Не удалось сохранить базовую валюту', cause)
  } finally {
    savingBaseCurrency.value = false
  }
}

watch(source, async (value: UpdateSourceName) => {
  savingSource.value = true
  try {
    await updateSetSource(value)
    showSuccess('Источник обновлений сохранён', sourceLabel(value))
  } catch (cause: unknown) {
    showError('Не удалось сохранить источник обновлений', cause)
  } finally {
    savingSource.value = false
  }
})

async function runUpdateCheck(fromFile: boolean): Promise<void> {
  const path = manifestPath.value.trim()
  if (fromFile && path.length === 0) {
    showError('Проверка манифеста', 'Укажите путь к локальному manifest.json')
    return
  }
  if (fromFile) {
    checkingFile.value = true
  } else {
    checking.value = true
  }
  try {
    const info = await updateCheck(fromFile ? path : null)
    updateInfo.value = info
    lastApplyPath.value = null
    toast.add({
      severity: info.available ? 'success' : 'info',
      summary: info.available ? 'Доступно обновление' : 'Обновлений нет',
      detail: `Текущая версия ${info.current_version}, в манифесте ${info.manifest.version}`,
      life: 5000,
    })
  } catch (cause: unknown) {
    showError('Не удалось проверить обновления', cause)
  } finally {
    checking.value = false
    checkingFile.value = false
  }
}

function confirmApply(): void {
  const info = updateInfo.value
  if (info === null) {
    showError('Нет данных об обновлении', 'Сначала нажмите «Проверить»')
    return
  }
  if (!info.available) {
    toast.add({
      severity: 'info',
      summary: 'Обновление не требуется',
      detail: `Текущая версия ${info.current_version}`,
      life: 4000,
    })
    return
  }
  confirm.require({
    header: 'Скачать и установить обновление',
    message:
      `Будет скачан и запущен установщик версии ${info.manifest.version}. ` +
      'Сохраните данные и закройте приложение после запуска установщика.',
    acceptLabel: 'Скачать и установить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      applying.value = true
      downloadProgress.value = null
      const unlisten = await onUpdateProgress((progress) => {
        downloadProgress.value = progress
      })
      try {
        const path = await updateApply(null)
        lastApplyPath.value = path
        showSuccess('Установщик запущен', path)
      } catch (cause: unknown) {
        showError('Не удалось установить обновление', cause)
      } finally {
        unlisten()
        downloadProgress.value = null
        applying.value = false
      }
    },
  })
}

async function runDoctor(): Promise<void> {
  doctorLoading.value = true
  try {
    const report = await doctorRun()
    doctorReport.value = report
    toast.add({
      severity: report.ok ? 'success' : 'warn',
      summary: report.ok ? 'Диагностика пройдена' : 'Найдены проблемы',
      detail: `Проверок: ${report.checks.length}`,
      life: 5000,
    })
  } catch (cause: unknown) {
    showError('Не удалось выполнить диагностику', cause)
  } finally {
    doctorLoading.value = false
  }
}

async function createBackup(): Promise<void> {
  backupLoading.value = true
  try {
    const path = await backupCreate()
    backupPath.value = path
    showSuccess('Бэкап создан', path)
  } catch (cause: unknown) {
    showError('Не удалось создать бэкап', cause)
  } finally {
    backupLoading.value = false
  }
}

function confirmRestore(): void {
  const path = restorePath.value.trim()
  if (path.length === 0) {
    showError('Восстановление из файла', 'Укажите путь к файлу бэкапа')
    return
  }
  confirm.require({
    header: 'Восстановление из бэкапа',
    message:
      `Файл ${path} будет подготовлен к восстановлению. Текущая база сохранится как ` +
      'safety-бэкап, а выбранный бэкап применится после перезапуска приложения.',
    acceptLabel: 'Подготовить восстановление',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      restoreLoading.value = true
      try {
        restoreMessage.value = await backupRestore(path)
        showSuccess('Восстановление подготовлено', 'Перезапустите приложение')
      } catch (cause: unknown) {
        showError('Не удалось подготовить восстановление', cause)
      } finally {
        restoreLoading.value = false
      }
    },
  })
}
</script>

<template>
  <section class="page">
    <ConfirmDialog />

    <div class="page-header">
      <div>
        <h1>Настройки</h1>
        <p class="settings-subtitle">
          Базовая валюта учёта, обновления приложения, диагностика окружения и резервные копии базы
          данных.
        </p>
      </div>
      <div class="page-header-actions">
        <Button label="Мастер настройки" outlined @click="openWizard" />
      </div>
    </div>

    <div class="settings-card">
      <div class="settings-card-header">
        <div>
          <h2>Распознавание чеков (AI)</h2>
          <p class="settings-hint">
            OpenAI-совместимый Vision API: если AI недоступен или вернул ошибку, чек распознаётся
            прежним конвейером Tesseract + QR.
          </p>
        </div>
        <Tag
          :value="aiEnabled ? 'AI первым' : 'Tesseract'"
          :severity="aiEnabled ? 'success' : 'secondary'"
        />
      </div>

      <label class="settings-check">
        <Checkbox v-model="aiEnabled" binary />
        <span>Использовать AI-модель для распознавания чеков</span>
      </label>

      <div class="settings-row">
        <label class="form-field settings-grow">
          <span>Base URL API</span>
          <InputText
            v-model="aiBaseUrl"
            placeholder="https://api.openai.com/v1 или http://127.0.0.1:1234/v1"
          />
        </label>
        <label class="form-field settings-grow">
          <span>Модель (vision)</span>
          <InputText v-model="aiModel" placeholder="gpt-4o-mini / qwen2.5-vl-7b-instruct" />
        </label>
        <label class="form-field settings-timeout">
          <span>Таймаут, с</span>
          <InputText v-model="aiTimeout" placeholder="120" />
        </label>
      </div>

      <div class="settings-row">
        <label class="form-field settings-grow">
          <span>API-ключ</span>
          <InputText
            v-model="aiApiKey"
            type="password"
            autocomplete="new-password"
            :placeholder="
              ocrAi?.has_api_key
                ? 'Ключ сохранён — оставьте пустым, чтобы не менять'
                : 'Необязателен для локальных моделей'
            "
          />
        </label>
        <div class="filter-actions">
          <Button label="Сохранить" :loading="aiSaving" @click="saveOcrAi" />
          <Button
            label="Проверить подключение"
            outlined
            :loading="aiTesting"
            :disabled="!aiEnabled"
            @click="testOcrAi"
          />
          <Button
            label="Удалить ключ"
            outlined
            :loading="aiClearing"
            :disabled="!ocrAi?.has_api_key"
            @click="clearOcrAiKey"
          />
        </div>
      </div>

      <Message severity="info" :closable="false">
        Примеры: OpenAI — <code>https://api.openai.com/v1</code>, LM Studio —
        <code>http://127.0.0.1:1234/v1</code>. API-ключ хранится в системном хранилище (keyring),
        а не в config.toml. Фото чека отправляется на выбранный AI-эндпоинт. «Проверить
        подключение» делает реальный мини-запрос с картинкой к модели.
      </Message>
    </div>

    <div class="settings-card">
      <div class="settings-card-header">
        <div>
          <h2>Основные</h2>
          <p class="settings-hint">
            Базовая валюта, в которой считаются итоги, бюджеты и общий баланс.
          </p>
        </div>
        <Tag :value="baseCurrency" severity="secondary" />
      </div>

      <div class="settings-row">
        <label class="form-field settings-grow">
          <span>Базовая валюта</span>
          <Select
            v-model="baseCurrency"
            :options="currencyOptions"
            option-label="label"
            option-value="value"
          />
        </label>
        <div class="filter-actions">
          <Button
            label="Сохранить"
            :loading="savingBaseCurrency"
            @click="saveBaseCurrency"
          />
        </div>
      </div>

      <Message severity="info" :closable="false">
        Валюта отдельного счёта задаётся при его создании в разделе «Счета» и может отличаться от
        базовой.
      </Message>
    </div>

    <div class="settings-card">
      <div class="settings-card-header">
        <div>
          <h2>Обновления</h2>
          <p class="settings-hint">
            Проверка манифеста и подписи, выбор источника и установка новой версии.
          </p>
        </div>
        <Tag :value="versionTag" severity="secondary" />
      </div>

      <div class="filter-panel">
        <label class="form-field">
          <span>Источник обновлений</span>
          <Select
            v-model="source"
            :options="sourceOptions"
            option-label="label"
            option-value="value"
            :loading="savingSource"
          />
        </label>
        <div class="filter-actions">
          <Button label="Проверить" :loading="checking" @click="runUpdateCheck(false)" />
          <Button
            label="Скачать и установить"
            outlined
            :loading="applying"
            :disabled="!canApply || applying"
            @click="confirmApply"
          />
        </div>
      </div>

      <div v-if="applying" class="settings-download">
        <ProgressBar
          :value="downloadPercent ?? 0"
          :mode="downloadPercent === null ? 'indeterminate' : 'determinate'"
          :show-value="false"
        />
        <span class="settings-hint">{{ downloadLabel }}</span>
      </div>

      <div class="settings-row">
        <label class="form-field settings-grow">
          <span>Локальный manifest</span>
          <InputText v-model="manifestPath" placeholder="C:\path\to\manifest.json" />
        </label>
        <div class="filter-actions">
          <Button
            label="Проверить файл"
            outlined
            :loading="checkingFile"
            @click="runUpdateCheck(true)"
          />
        </div>
      </div>

      <Message severity="info" :closable="false">
        Выбранный источник становится первым в <code>update.sources</code> и сохраняется в конфиг
        приложения.
      </Message>

      <div class="settings-grid">
        <div class="settings-stat">
          <span class="settings-stat-label">Текущая версия</span>
          <span class="settings-stat-value">
            {{ currentVersion.length > 0 ? `v${currentVersion}` : '—' }}
          </span>
        </div>
        <div class="settings-stat">
          <span class="settings-stat-label">Проверка обновлений</span>
          <span class="settings-stat-value">
            {{ updateInfo === null ? 'не выполнялась' : 'выполнена' }}
          </span>
        </div>
      </div>

      <div v-if="updateInfo !== null" class="settings-grid">
        <div class="settings-stat">
          <span class="settings-stat-label">Доступно</span>
          <Tag
            v-if="updateInfo.available"
            value="Доступно обновление"
            severity="success"
          />
          <Tag v-else value="Обновлений нет" severity="secondary" />
        </div>
        <div class="settings-stat">
          <span class="settings-stat-label">Версия в манифесте</span>
          <span class="settings-stat-value">{{ updateInfo.manifest.version }}</span>
        </div>
        <div class="settings-stat">
          <span class="settings-stat-label">Источник</span>
          <span class="settings-stat-value">{{ sourceLabel(updateInfo.source) }}</span>
        </div>
        <div class="settings-stat">
          <span class="settings-stat-label">Опубликован</span>
          <span class="settings-stat-value">
            {{ formatDateTime(updateInfo.manifest.pub_date) }}
          </span>
        </div>
        <div class="settings-stat settings-stat-wide">
          <span class="settings-stat-label">Заметки к выпуску</span>
          <span class="settings-stat-value settings-notes">
            {{ updateInfo.manifest.notes.length > 0 ? updateInfo.manifest.notes : '—' }}
          </span>
        </div>
      </div>

      <Message v-if="lastApplyPath !== null" severity="success" :closable="false">
        Установщик запущен: <code>{{ lastApplyPath }}</code>
      </Message>
    </div>

    <div class="settings-card">
      <div class="settings-card-header">
        <div>
          <h2>Диагностика</h2>
          <p class="settings-hint">
            Проверка базы, каталога данных, конфига, облака, OCR, курсов и обновлений.
          </p>
        </div>
        <Button label="Запустить doctor" :loading="doctorLoading" @click="runDoctor" />
      </div>

      <Message
        v-if="doctorReport !== null"
        :severity="doctorReport.ok ? 'success' : 'warn'"
        :closable="false"
      >
        {{ doctorReport.ok ? 'Все проверки пройдены' : 'Есть проблемные проверки' }}:
        {{ doctorReport.checks.length }}.
      </Message>

      <div class="table-scroll">
        <DataTable :value="doctorChecks" size="small" striped-rows>
          <Column field="name" header="Проверка" />
          <Column header="Статус">
            <template #body="{ data }: { data: DoctorCheck }">
              <Tag :value="data.status" :severity="checkSeverity(data.status)" />
            </template>
          </Column>
          <Column header="Детали">
            <template #body="{ data }: { data: DoctorCheck }">
              <span class="settings-details">{{ data.details }}</span>
            </template>
          </Column>
          <template #empty>Диагностика ещё не запускалась.</template>
        </DataTable>
      </div>
    </div>

    <div class="settings-card">
      <div class="settings-card-header">
        <div>
          <h2>Бэкапы</h2>
          <p class="settings-hint">
            Копия базы и восстановление из файла при закрытом приложении.
          </p>
        </div>
        <Button label="Создать бэкап" :loading="backupLoading" @click="createBackup" />
      </div>

      <Message v-if="backupPath !== null" severity="success" :closable="false">
        Бэкап создан: <code>{{ backupPath }}</code>
      </Message>

      <Message severity="warn" :closable="false">
        Восстановление нельзя выполнить при открытом соединении с базой: выбранный файл копируется
        в <code>restore-pending.db</code> и применяется после перезапуска приложения. Текущая база
        сохраняется как safety-бэкап.
      </Message>

      <div class="settings-row">
        <label class="form-field settings-grow">
          <span>Восстановить из файла</span>
          <InputText v-model="restorePath" placeholder="C:\path\to\finance-backup.db" />
        </label>
        <div class="filter-actions">
          <Button
            label="Восстановить"
            outlined
            :loading="restoreLoading"
            @click="confirmRestore"
          />
        </div>
      </div>

      <Message v-if="restoreMessage !== null" severity="info" :closable="false">
        {{ restoreMessage }}
      </Message>
    </div>
  </section>
</template>

<style scoped>
.settings-download {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
}

.settings-download :deep(.p-progressbar) {
  height: 0.5rem;
}

.settings-subtitle {
  margin: 0.25rem 0 0;
  max-width: 60rem;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.settings-card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding: 1rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.settings-card-header {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 0.75rem;
}

.settings-card h2 {
  margin: 0;
  font-size: 1.125rem;
}

.settings-hint {
  margin: 0.25rem 0 0;
  max-width: 48rem;
  color: var(--p-text-muted-color);
  font-size: 0.8125rem;
}

.settings-row {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 0.75rem;
}

.settings-grow {
  flex: 1 1 18rem;
}

.settings-check {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.875rem;
}

.settings-timeout {
  flex: 0 1 9rem;
}

.settings-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
  gap: 0.75rem;
}

.settings-stat {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding: 0.625rem 0.75rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.5rem;
}

.settings-stat-wide {
  grid-column: 1 / -1;
}

.settings-stat-label {
  color: var(--p-text-muted-color);
  font-size: 0.75rem;
}

.settings-stat-value {
  font-size: 0.9375rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.settings-notes {
  font-weight: 400;
  white-space: pre-wrap;
}

.settings-details {
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}

code {
  padding: 0 0.25rem;
  border-radius: 0.25rem;
  background: var(--p-content-hover-background);
  font-family: ui-monospace, monospace;
  font-size: 0.8125rem;
}
</style>
