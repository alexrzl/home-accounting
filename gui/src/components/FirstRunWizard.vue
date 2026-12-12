<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import Button from 'primevue/button'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import Message from 'primevue/message'
import Select from 'primevue/select'
import { useToast } from 'primevue/usetoast'
import { accountAdd, accountsList, errorMessage } from '../services/backend'
import type { AccountDto, AccountKind } from '../services/types'
import { accountKindLabels, formatMoney } from '../utils/format'
import { currencyOptions } from '../utils/currencies'
import { useConfigStore } from '../stores/config'
import { useUiStore } from '../stores/ui'

interface WizardStep {
  key: string
  label: string
  hint: string
}

const steps: WizardStep[] = [
  {
    key: 'language',
    label: 'Язык',
    hint: 'Выбор языка интерфейса появится в следующих версиях — сейчас интерфейс на русском.',
  },
  { key: 'theme', label: 'Тема', hint: 'Светлая или тёмная тема оформления. Применяется сразу.' },
  {
    key: 'currency',
    label: 'Валюта',
    hint: 'Базовая валюта учёта: в ней считаются итоги и общий баланс.',
  },
  {
    key: 'accounts',
    label: 'Счета',
    hint: 'Создайте первый счёт. Валюту счёта можно выбрать отдельно от базовой.',
  },
  {
    key: 'cloud',
    label: 'Облако',
    hint: 'Настройка облачного транспорта (WebDAV/S3) появится в следующих версиях — раздел «Облако» уже доступен.',
  },
  {
    key: 'pairing',
    label: 'Pairing',
    hint: 'Сопряжение с Android по QR настраивается в разделе «Облако» в любой момент.',
  },
  {
    key: 'demo',
    label: 'Демо-импорт',
    hint: 'Демонстрационные данные не нужны: импорт и чеки доступны в обычных разделах.',
  },
]

const kindOptions = (Object.keys(accountKindLabels) as AccountKind[]).map((kind) => ({
  value: kind,
  label: accountKindLabels[kind],
}))

const router = useRouter()
const toast = useToast()
const configStore = useConfigStore()
const ui = useUiStore()

const activeIndex = ref(0)
const finishing = ref(false)

const activeStep = computed<WizardStep>(() => steps[activeIndex.value])
const isLastStep = computed(() => activeIndex.value === steps.length - 1)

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

watch(
  () => activeStep.value.key,
  (key: string) => {
    if (key === 'accounts') {
      accountForm.value.currency = baseCurrency.value
      void loadAccounts()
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
    <h1>Первый запуск</h1>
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

      <div v-else class="wizard-step">
        <Message severity="secondary" :closable="false">
          Этот шаг появится в следующих версиях. Нажмите «Далее», чтобы продолжить настройку.
        </Message>
      </div>
    </div>

    <div class="wizard-actions">
      <Button label="Назад" outlined :disabled="activeIndex === 0 || finishing" @click="back" />
      <Button v-if="!isLastStep" label="Далее" @click="next" />
      <Button v-else label="Завершить" :loading="finishing" @click="finish" />
    </div>
  </section>
</template>

<style scoped>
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
</style>
