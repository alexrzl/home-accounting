<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import Button from 'primevue/button'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import Message from 'primevue/message'
import Select from 'primevue/select'
import { useToast } from 'primevue/usetoast'
import CloudProviderForm from './CloudProviderForm.vue'
import PairingQr from './PairingQr.vue'
import {
  accountAdd,
  accountsList,
  cloudList,
  cloudTest,
  errorMessage,
  importRun,
} from '../services/backend'
import type {
  AccountDto,
  AccountKind,
  CloudConfigRow,
  ImportRunDto,
} from '../services/types'
import { accountKindLabels, formatMoney } from '../utils/format'
import { currencyOptions } from '../utils/currencies'
import { cloudProviderLabels } from '../utils/cloud'
import { useConfigStore } from '../stores/config'
import { useUiStore } from '../stores/ui'

interface WizardStep {
  key: string
  label: string
  hint: string
  optional?: boolean
}

// Язык интерфейса пока только русский — шаг выбора языка вернётся вместе с i18n.
const steps: WizardStep[] = [
  { key: 'theme', label: 'Тема', hint: 'Светлая или тёмная тема оформления. Применяется сразу.' },
  {
    key: 'currency',
    label: 'Валюта',
    hint: 'Базовая валюта учёта: в ней считаются итоги и общий баланс.',
  },
  {
    key: 'accounts',
    label: 'Счета',
    hint: 'Создайте первый счёт. Валюту счёта можно выбрать отдельно от базовой. Шаг необязательный.',
    optional: true,
  },
  {
    key: 'cloud',
    label: 'Облако',
    hint: 'Подключите облако для обмена чеками с Android: Яндекс Диск, WebDAV, S3 или локальная папка. Шаг необязательный — облако можно настроить позже в разделе «Облако».',
    optional: true,
  },
  {
    key: 'pairing',
    label: 'Android',
    hint: 'Сопрягите телефон с ПК по QR-коду, чтобы чеки с Android попадали в общий учёт. Шаг необязательный.',
    optional: true,
  },
  {
    key: 'import',
    label: 'Первый импорт',
    hint: 'Если телефон уже отправил чеки в облако, запустите импорт — результаты появятся в разделах «Чеки» и «Импорт». Шаг необязательный.',
    optional: true,
  },
]

const kindOptions = (Object.keys(accountKindLabels) as AccountKind[]).map((kind) => ({
  value: kind,
  label: accountKindLabels[kind],
}))

const route = useRoute()
const router = useRouter()
const toast = useToast()
const configStore = useConfigStore()
const ui = useUiStore()

const isReopened = computed<boolean>(() => route.query.reopen === '1')

const activeIndex = ref(0)
const finishing = ref(false)

const activeStep = computed<WizardStep>(() => steps[activeIndex.value])
const isLastStep = computed<boolean>(() => activeIndex.value === steps.length - 1)

const baseCurrency = ref(configStore.config?.base_currency ?? 'RUB')
const savingCurrency = ref(false)

const accounts = ref<AccountDto[]>([])
const accountsLoading = ref(false)
const savingAccount = ref(false)
const accountForm = ref<{
  name: string
  kind: AccountKind
  currency: string
  initial_balance: number | null
}>({
  name: '',
  kind: 'cash',
  currency: baseCurrency.value,
  initial_balance: 0,
})

interface CloudTestState {
  configId: string
  ok: boolean
  message: string
}

const cloudConfigs = ref<CloudConfigRow[]>([])
const cloudsLoading = ref(false)
const cloudsError = ref<string | null>(null)
const selectedCloudId = ref<string | null>(null)
const testingCloudId = ref<string | null>(null)
const cloudTestState = ref<CloudTestState | null>(null)
const addingCloud = ref(false)

const selectedCloud = computed<CloudConfigRow | null>(
  () => cloudConfigs.value.find((cloud) => cloud.id === selectedCloudId.value) ?? null
)
const selectedCloudTest = computed<CloudTestState | null>(() => {
  const state = cloudTestState.value
  return state !== null && state.configId === selectedCloudId.value ? state : null
})

const pairingShown = ref(false)

const importRunning = ref(false)
const importResult = ref<ImportRunDto | null>(null)
const importError = ref<string | null>(null)

const importStats = computed<{ label: string; value: number }[]>(() => {
  const result = importResult.value
  if (result === null) {
    return []
  }
  const report = result.report
  const stats = [
    { label: 'Просканировано батчей', value: report.scanned_batches },
    { label: 'Обработано батчей', value: report.processed_batches },
    { label: 'Новых операций', value: report.imported_transactions },
    { label: 'Дубликатов', value: report.duplicates },
    { label: 'Ошибок', value: report.errors },
  ]
  if (result.ocr !== null) {
    stats.push({ label: 'Распознано чеков (OCR)', value: result.ocr.recognized })
    stats.push({ label: 'Чеков на проверку', value: result.ocr.needs_review })
  }
  return stats
})

const busy = computed<boolean>(
  () => savingCurrency.value || savingAccount.value || importRunning.value
)

function back(): void {
  if (activeIndex.value > 0) {
    activeIndex.value -= 1
  }
}

function next(): void {
  if (!isLastStep.value) {
    activeIndex.value += 1
  }
}

function skip(): void {
  if (isLastStep.value) {
    void finish()
  } else {
    next()
  }
}

function closeWizard(): void {
  void router.push({ name: 'settings' })
}

function showError(summary: string, cause: unknown): void {
  toast.add({
    severity: 'error',
    summary,
    detail: errorMessage(cause),
    life: 5000,
  })
}

async function chooseTheme(theme: 'light' | 'dark'): Promise<void> {
  ui.setTheme(theme)
  try {
    await configStore.set('theme', theme)
  } catch (cause: unknown) {
    showError('Не удалось сохранить тему', cause)
  }
}

async function chooseCurrency(value: string): Promise<void> {
  baseCurrency.value = value
  savingCurrency.value = true
  try {
    await configStore.set('base_currency', value)
    toast.add({
      severity: 'success',
      summary: 'Базовая валюта сохранена',
      detail: value,
      life: 2500,
    })
  } catch (cause: unknown) {
    showError('Не удалось сохранить базовую валюту', cause)
  } finally {
    savingCurrency.value = false
  }
}

function onCurrencyChange(value: unknown): void {
  const code = typeof value === 'string' ? value : baseCurrency.value
  void chooseCurrency(code)
}

async function loadAccounts(): Promise<void> {
  accountsLoading.value = true
  try {
    accounts.value = await accountsList()
  } catch (cause: unknown) {
    showError('Не удалось загрузить счета', cause)
  } finally {
    accountsLoading.value = false
  }
}

async function addAccount(): Promise<void> {
  const name = accountForm.value.name.trim()
  const currency = accountForm.value.currency.trim().toUpperCase()

  if (name.length === 0 || currency.length !== 3) {
    toast.add({
      severity: 'warn',
      summary: 'Проверьте поля',
      detail: 'Укажите название и трёхбуквенный код валюты, например RUB.',
      life: 4000,
    })
    return
  }

  savingAccount.value = true
  try {
    await accountAdd({
      name,
      kind: accountForm.value.kind,
      currency,
      initial_balance: accountForm.value.initial_balance ?? 0,
    })
    accountForm.value = {
      name: '',
      kind: 'cash',
      currency: baseCurrency.value,
      initial_balance: 0,
    }
    await loadAccounts()
    toast.add({ severity: 'success', summary: `Счёт «${name}» создан`, life: 3000 })
  } catch (cause: unknown) {
    showError('Не удалось создать счёт', cause)
  } finally {
    savingAccount.value = false
  }
}

async function loadClouds(): Promise<void> {
  cloudsLoading.value = true
  cloudsError.value = null
  try {
    cloudConfigs.value = await cloudList()
    if (cloudConfigs.value.length === 0) {
      selectedCloudId.value = null
      cloudTestState.value = null
      return
    }
    if (!cloudConfigs.value.some((cloud) => cloud.id === selectedCloudId.value)) {
      selectedCloudId.value = cloudConfigs.value[0].id
      cloudTestState.value = null
    }
  } catch (cause: unknown) {
    cloudsError.value = errorMessage(cause)
  } finally {
    cloudsLoading.value = false
  }
}

function selectCloud(cloud: CloudConfigRow): void {
  if (selectedCloudId.value !== cloud.id) {
    selectedCloudId.value = cloud.id
    cloudTestState.value = null
    pairingShown.value = false
  }
}

async function testCloud(configId: string): Promise<void> {
  testingCloudId.value = configId
  try {
    await cloudTest(configId)
    if (selectedCloudId.value === configId) {
      cloudTestState.value = {
        configId,
        ok: true,
        message: 'Подключение доступно — облако готово к обмену.',
      }
    }
  } catch (cause: unknown) {
    if (selectedCloudId.value === configId) {
      cloudTestState.value = {
        configId,
        ok: false,
        message: `Не удалось проверить подключение: ${errorMessage(cause)}. Подключение сохранено — можно продолжить или проверить позже.`,
      }
    }
  } finally {
    testingCloudId.value = null
  }
}

function checkSelectedCloud(): void {
  if (selectedCloudId.value !== null) {
    void testCloud(selectedCloudId.value)
  }
}

async function onCloudSaved(row: CloudConfigRow): Promise<void> {
  selectedCloudId.value = row.id
  addingCloud.value = false
  cloudTestState.value = null
  pairingShown.value = false
  await loadClouds()
  await testCloud(row.id)
}

async function runFirstImport(): Promise<void> {
  importRunning.value = true
  importError.value = null
  importResult.value = null
  try {
    const result = await importRun()
    importResult.value = result
    toast.add({
      severity: 'success',
      summary: 'Импорт выполнен',
      detail: `Батчей обработано: ${result.report.processed_batches}, операций: ${result.report.imported_transactions}`,
      life: 5000,
    })
  } catch (cause: unknown) {
    importError.value = errorMessage(cause)
  } finally {
    importRunning.value = false
  }
}

watch(
  () => activeStep.value.key,
  (key: string) => {
    if (key === 'accounts') {
      accountForm.value.currency = baseCurrency.value
      void loadAccounts()
    }
    if (key === 'cloud') {
      void loadClouds()
    }
    if (key === 'pairing') {
      pairingShown.value = false
    }
    if (key === 'import') {
      importError.value = null
    }
  },
  { immediate: true }
)

async function finish(): Promise<void> {
  finishing.value = true
  try {
    await configStore.set('first_run_done', 'true')
    toast.add({
      severity: 'success',
      summary: 'Настройка завершена',
      detail: 'Добро пожаловать в Finance.',
      life: 3000,
    })
    await router.replace({ name: 'dashboard' })
  } catch (cause: unknown) {
    showError('Не удалось завершить настройку', cause)
  } finally {
    finishing.value = false
  }
}
</script>

<template>
  <section class="wizard">
    <div class="wizard-head">
      <h1>{{ isReopened ? 'Мастер настройки' : 'Первый запуск' }}</h1>
      <Button
        v-if="isReopened"
        label="Закрыть"
        text
        size="small"
        :disabled="finishing || busy"
        @click="closeWizard"
      />
    </div>
    <ol class="wizard-stepper" aria-label="Шаги настройки">
      <li
        v-for="(step, index) in steps"
        :key="step.key"
        class="wizard-stepper-item"
        :class="{
          'wizard-stepper-active': index === activeIndex,
          'wizard-stepper-done': index < activeIndex,
        }"
        :aria-current="index === activeIndex ? 'step' : undefined"
      >
        <span class="wizard-stepper-number">{{ index + 1 }}</span>
        <span class="wizard-stepper-label">{{ step.label }}</span>
      </li>
    </ol>

    <div class="wizard-body">
      <h2>{{ activeStep.label }}</h2>
      <p class="wizard-hint">{{ activeStep.hint }}</p>

      <div v-if="activeStep.key === 'theme'" class="wizard-theme-choice">
        <Button
          :outlined="ui.theme !== 'light'"
          label="Светлая"
          @click="chooseTheme('light')"
        />
        <Button
          :outlined="ui.theme !== 'dark'"
          label="Тёмная"
          @click="chooseTheme('dark')"
        />
      </div>

      <div v-else-if="activeStep.key === 'currency'" class="wizard-step">
        <label class="wizard-field">
          <span>Базовая валюта</span>
          <Select
            v-model="baseCurrency"
            :options="currencyOptions"
            option-label="label"
            option-value="value"
            :loading="savingCurrency"
            @update:model-value="onCurrencyChange"
          />
        </label>
        <Message severity="info" :closable="false">
          Базовая валюта используется для итогов и общего баланса. Поменять её можно позже в
          «Настройках», валюты отдельных счетов задаются при создании счёта.
        </Message>
      </div>

      <div v-else-if="activeStep.key === 'accounts'" class="wizard-step">
        <p class="wizard-note">
          Необязательный шаг: счёт можно создать и позже в разделе «Счета».
        </p>
        <div class="wizard-form">
          <label class="wizard-field">
            <span>Название</span>
            <InputText v-model="accountForm.name" placeholder="Наличные" />
          </label>
          <label class="wizard-field">
            <span>Тип</span>
            <Select
              v-model="accountForm.kind"
              :options="kindOptions"
              option-label="label"
              option-value="value"
            />
          </label>
          <label class="wizard-field">
            <span>Валюта</span>
            <InputText v-model="accountForm.currency" maxlength="3" placeholder="RUB" />
          </label>
          <label class="wizard-field">
            <span>Начальный баланс</span>
            <InputNumber
              v-model="accountForm.initial_balance"
              mode="decimal"
              :min-fraction-digits="2"
              :max-fraction-digits="2"
            />
          </label>
          <div class="wizard-form-action">
            <Button
              label="Добавить счёт"
              :loading="savingAccount"
              @click="addAccount"
            />
          </div>
        </div>

        <ul v-if="accounts.length > 0" class="wizard-accounts">
          <li v-for="account in accounts" :key="account.id">
            <strong>{{ account.name }}</strong>
            <span>
              {{ accountKindLabels[account.kind] }} · {{ account.currency }}</span
            >
            <span class="wizard-account-balance">
              {{ formatMoney(account.balance, account.currency) }}
            </span>
          </li>
        </ul>
        <p v-else-if="!accountsLoading" class="wizard-note">Счетов пока нет.</p>
      </div>

      <div v-else-if="activeStep.key === 'cloud'" class="wizard-step">
        <p class="wizard-note">
          Облако нужно для обмена чеками с Android. Подключение можно настроить и позже в разделе
          «Облако».
        </p>
        <Message v-if="cloudsError !== null" severity="warn" :closable="false">
          Не удалось загрузить подключения: {{ cloudsError }}
        </Message>
        <p v-if="cloudsLoading" class="wizard-note">Загружаем подключения…</p>
        <template v-else>
          <div v-if="cloudConfigs.length > 0" class="wizard-clouds">
            <p class="wizard-note">Сохранённые подключения:</p>
            <ul class="wizard-cloud-list">
              <li
                v-for="cloud in cloudConfigs"
                :key="cloud.id"
                class="wizard-cloud-item"
                :class="{ 'wizard-cloud-item-active': cloud.id === selectedCloudId }"
              >
                <label class="wizard-cloud-choice">
                  <input
                    type="radio"
                    name="wizard-cloud"
                    :checked="cloud.id === selectedCloudId"
                    @change="selectCloud(cloud)"
                  />
                  <span class="wizard-cloud-main">
                    <strong>{{ cloudProviderLabels[cloud.provider] }}</strong>
                    <span class="wizard-cloud-url">
                      {{ cloud.url }}<template v-if="cloud.root.length > 0"> · {{ cloud.root }}</template>
                    </span>
                  </span>
                </label>
              </li>
            </ul>
            <div class="wizard-cloud-actions">
              <Button
                size="small"
                outlined
                label="Проверить подключение"
                :loading="testingCloudId === selectedCloudId"
                :disabled="selectedCloudId === null"
                @click="checkSelectedCloud"
              />
              <Button
                size="small"
                text
                :label="addingCloud ? 'Скрыть форму' : 'Добавить ещё подключение'"
                @click="addingCloud = !addingCloud"
              />
            </div>
          </div>
          <CloudProviderForm
            v-if="addingCloud || cloudConfigs.length === 0"
            initial-provider="yandex"
            submit-label="Сохранить и проверить"
            @saved="onCloudSaved"
          />
          <Message
            v-if="selectedCloudTest !== null"
            :severity="selectedCloudTest.ok ? 'success' : 'warn'"
            :closable="false"
          >
            {{ selectedCloudTest.message }}
          </Message>
        </template>
      </div>

      <div v-else-if="activeStep.key === 'pairing'" class="wizard-step">
        <Message v-if="selectedCloud === null" severity="info" :closable="false">
          Облако не настроено — сопрягать телефон не с чем. Вернитесь на шаг «Облако» или настройте
          подключение позже в разделе «Облако».
        </Message>
        <template v-else>
          <p class="wizard-note">
            Облако: <strong>{{ cloudProviderLabels[selectedCloud.provider] }}</strong> ·
            {{ selectedCloud.url }}
          </p>
          <p class="wizard-note">
            На Android откройте Finance, перейдите на вкладку «Синк» и нажмите «Сканировать QR с
            ПК», затем отсканируйте код.
          </p>
          <p class="wizard-note">
            QR-код также доступен позже: раздел «Облако» → «Pairing QR».
          </p>
          <div class="wizard-pairing-actions">
            <Button
              v-if="!pairingShown"
              label="Показать QR-код"
              @click="pairingShown = true"
            />
            <Button
              v-else
              label="Скрыть QR-код"
              outlined
              size="small"
              @click="pairingShown = false"
            />
          </div>
          <PairingQr v-if="pairingShown" :config-id="selectedCloud.id" />
        </template>
      </div>

      <div v-else class="wizard-step">
        <p class="wizard-note">
          Импорт загрузит чеки, которые Android уже отправил в облако, распознает их и покажет итог.
          Позже импорт доступен в разделе «Импорт».
        </p>
        <Message v-if="selectedCloud === null" severity="info" :closable="false">
          Облако не настроено — импортировать пока нечего. Настройте облако или пропустите шаг.
        </Message>
        <div v-else class="wizard-import-actions">
          <Button label="Запустить импорт" :loading="importRunning" @click="runFirstImport" />
        </div>
        <Message v-if="importError !== null" severity="warn" :closable="false">
          Не удалось запустить импорт: {{ importError }}. Можно продолжить и повторить позже в
          разделе «Импорт».
        </Message>
        <div v-if="importResult !== null" class="wizard-import-result">
          <h3>Импорт выполнен</h3>
          <ul class="wizard-import-stats">
            <li v-for="stat in importStats" :key="stat.label">
              <span>{{ stat.label }}</span>
              <strong>{{ stat.value }}</strong>
            </li>
          </ul>
          <Message v-if="importResult.ocr_error !== null" severity="warn" :closable="false">
            OCR не выполнен: {{ importResult.ocr_error }}
          </Message>
          <Message v-if="importResult.outbox_error !== null" severity="warn" :closable="false">
            Outbox не опубликован: {{ importResult.outbox_error }}
          </Message>
          <p class="wizard-note">
            Новые операции и чеки можно посмотреть в разделах «Чеки», «Операции» и «Импорт».
          </p>
        </div>
        <p
          v-if="
            selectedCloud !== null &&
            !importRunning &&
            importResult === null &&
            importError === null
          "
          class="wizard-note"
        >
          Если телефон ещё ничего не отправил, импорт просто не найдёт новых батчей — это нормально.
        </p>
      </div>
    </div>

    <div class="wizard-actions">
      <div class="wizard-actions-left">
        <Button
          label="Назад"
          outlined
          :disabled="activeIndex === 0 || finishing || busy"
          @click="back"
        />
        <Button
          v-if="activeStep.optional"
          label="Пропустить"
          text
          :disabled="finishing || busy"
          @click="skip"
        />
      </div>
      <Button v-if="!isLastStep" label="Далее" :disabled="finishing || busy" @click="next" />
      <Button v-else label="Завершить" :loading="finishing" :disabled="busy" @click="finish" />
    </div>
  </section>
</template>

<style scoped>
.wizard-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
}

.wizard-step {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.wizard-note {
  margin: 0;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.wizard-form {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
  gap: 0.75rem;
  align-items: end;
}

.wizard-field {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  font-size: 0.875rem;
}

.wizard-form-action {
  display: flex;
  align-items: end;
}

.wizard-accounts {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.wizard-accounts li {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.5rem;
  font-size: 0.875rem;
}

.wizard-account-balance {
  margin-left: auto;
  font-weight: 600;
}

.wizard-clouds {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.wizard-cloud-list {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.wizard-cloud-item {
  padding: 0.5rem 0.75rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.5rem;
}

.wizard-cloud-item-active {
  border-color: var(--p-primary-color);
}

.wizard-cloud-choice {
  display: flex;
  align-items: flex-start;
  gap: 0.5rem;
  cursor: pointer;
}

.wizard-cloud-choice input {
  margin-top: 0.2rem;
}

.wizard-cloud-main {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  min-width: 0;
  font-size: 0.875rem;
}

.wizard-cloud-url {
  color: var(--p-text-muted-color);
  overflow-wrap: anywhere;
}

.wizard-cloud-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: center;
}

.wizard-pairing-actions,
.wizard-import-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: center;
}

.wizard-import-result {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.wizard-import-result h3 {
  margin: 0;
  font-size: 1rem;
}

.wizard-import-stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr));
  gap: 0.375rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.wizard-import-stats li {
  display: flex;
  justify-content: space-between;
  gap: 0.75rem;
  padding: 0.5rem 0.75rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.5rem;
  font-size: 0.875rem;
}

.wizard-actions {
  align-items: center;
}

.wizard-actions-left {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: center;
}
</style>
