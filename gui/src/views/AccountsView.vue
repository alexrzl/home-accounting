<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import ToggleSwitch from 'primevue/toggleswitch'
import { useToast } from 'primevue/usetoast'
import { accountAdd, accountUpdate, errorMessage } from '../services/backend'
import type { AccountDto, AccountKind } from '../services/types'
import { useFinanceStore } from '../stores/finance'
import { accountKindLabels, formatMoney } from '../utils/format'
import { minorExponent } from '../utils/money'

const finance = useFinanceStore()
const toast = useToast()

const loading = ref(true)
const dialogVisible = ref(false)
const saving = ref(false)
const editingId = ref<string | null>(null)

const form = ref({
  name: '',
  kind: 'cash' as AccountKind,
  currency: 'RUB',
  initial_balance: 0 as number | null,
})

const kindOptions = (Object.keys(accountKindLabels) as AccountKind[]).map((kind) => ({
  value: kind,
  label: accountKindLabels[kind],
}))

const balanceFractionDigits = computed(() => minorExponent(form.value.currency))

function showError(detail: string): void {
  toast.add({ severity: 'error', summary: 'Ошибка', detail, life: 5000 })
}

async function reload(): Promise<void> {
  try {
    await finance.loadAccounts()
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  }
}

onMounted(async () => {
  loading.value = true
  await reload()
  loading.value = false
})

function openAdd(): void {
  editingId.value = null
  form.value = { name: '', kind: 'cash', currency: 'RUB', initial_balance: 0 }
  dialogVisible.value = true
}

function openEdit(account: AccountDto): void {
  editingId.value = account.id
  form.value = {
    name: account.name,
    kind: account.kind,
    currency: account.currency,
    initial_balance: account.initial_balance,
  }
  dialogVisible.value = true
}

async function save(): Promise<void> {
  const name = form.value.name.trim()
  const currency = form.value.currency.trim().toUpperCase()
  if (name.length === 0 || currency.length === 0) {
    showError('Заполните название и валюту счёта')
    return
  }
  saving.value = true
  try {
    const input = {
      name,
      kind: form.value.kind,
      currency,
      initial_balance: form.value.initial_balance ?? 0,
    }
    if (editingId.value === null) {
      await accountAdd(input)
    } else {
      const existing = finance.accounts.find((item) => item.id === editingId.value)
      await accountUpdate({
        ...input,
        id: editingId.value,
        is_archived: existing?.is_archived ?? false,
      })
    }
    dialogVisible.value = false
    await reload()
    toast.add({ severity: 'success', summary: 'Счёт сохранён', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    saving.value = false
  }
}

async function toggleArchive(account: AccountDto): Promise<void> {
  try {
    await accountUpdate({
      id: account.id,
      name: account.name,
      kind: account.kind,
      currency: account.currency,
      initial_balance: account.initial_balance,
      is_archived: !account.is_archived,
    })
    await reload()
  } catch (cause: unknown) {
    showError(errorMessage(cause))
    await reload()
  }
}
</script>

<template>
  <section class="page">
    <div class="page-header">
      <h1>Счета</h1>
      <Button label="Добавить счёт" @click="openAdd" />
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 4" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable :value="finance.accounts" data-key="id" striped-rows>
        <Column field="name" header="Название" />
        <Column header="Тип">
          <template #body="{ data }: { data: AccountDto }">
            {{ accountKindLabels[data.kind] }}
          </template>
        </Column>
        <Column field="currency" header="Валюта" />
        <Column header="Начальный баланс">
          <template #body="{ data }: { data: AccountDto }">
            {{ formatMoney(data.initial_balance, data.currency) }}
          </template>
        </Column>
        <Column header="Текущий баланс">
          <template #body="{ data }: { data: AccountDto }">
            <strong>{{ formatMoney(data.balance, data.currency) }}</strong>
          </template>
        </Column>
        <Column header="Архив">
          <template #body="{ data }: { data: AccountDto }">
            <ToggleSwitch
              :model-value="data.is_archived"
              :aria-label="`Архив: ${data.name}`"
              @update:model-value="toggleArchive(data)"
            />
          </template>
        </Column>
        <Column header="Действия">
          <template #body="{ data }: { data: AccountDto }">
            <Button
              text
              size="small"
              label="Изменить"
              :aria-label="`Изменить счёт ${data.name}`"
              @click="openEdit(data)"
            />
          </template>
        </Column>
        <template #empty>Счетов пока нет.</template>
      </DataTable>
    </div>

    <Dialog
      v-model:visible="dialogVisible"
      :header="editingId === null ? 'Новый счёт' : 'Изменить счёт'"
      modal
      class="form-dialog"
    >
      <div class="form-grid">
        <label class="form-field">
          <span>Название</span>
          <InputText v-model="form.name" autofocus />
        </label>
        <label class="form-field">
          <span>Тип</span>
          <Select
            v-model="form.kind"
            :options="kindOptions"
            option-label="label"
            option-value="value"
          />
        </label>
        <label class="form-field">
          <span>Валюта</span>
          <InputText v-model="form.currency" maxlength="3" placeholder="RUB" />
        </label>
        <label class="form-field">
          <span>Начальный баланс</span>
          <InputNumber
            v-model="form.initial_balance"
            mode="decimal"
            :min-fraction-digits="balanceFractionDigits"
            :max-fraction-digits="balanceFractionDigits"
          />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="saving" @click="dialogVisible = false" />
        <Button label="Сохранить" :loading="saving" @click="save" />
      </template>
    </Dialog>
  </section>
</template>
