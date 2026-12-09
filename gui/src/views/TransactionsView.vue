<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import DatePicker from 'primevue/datepicker'
import Dialog from 'primevue/dialog'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import MultiSelect from 'primevue/multiselect'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import Textarea from 'primevue/textarea'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import {
  errorMessage,
  exportCsv,
  exportXlsx,
  transactionAdd,
  transactionUpdate,
  transactionsDelete,
  transactionsList,
  transactionsSetCategory,
  transferAdd,
} from '../services/backend'
import type { NewTxn, TxnDto, TxnFilter, TxnKind } from '../services/types'
import { emptyFilter } from '../services/types'
import { useFinanceStore } from '../stores/finance'
import {
  formatMoney,
  toDate,
  toDateString,
  todayString,
  txnDisplayAmount,
  txnKindLabels,
} from '../utils/format'
import { minorExponent } from '../utils/money'

const finance = useFinanceStore()
const toast = useToast()
const confirm = useConfirm()

const txns = ref<TxnDto[]>([])
const loading = ref(true)
const selection = ref<TxnDto[]>([])
const appliedFilter = ref<TxnFilter>(emptyFilter())

const filterForm = ref({
  from: null as Date | null,
  to: null as Date | null,
  account_id: null as string | null,
  category_id: null as string | null,
  tag_id: null as string | null,
  kind: null as string | null,
})

const addVisible = ref(false)
const addSaving = ref(false)
const addForm = ref({
  account_id: null as string | null,
  kind: 'expense' as 'income' | 'expense',
  amount: null as number | null,
  currency: 'RUB',
  date: toDate(todayString()) as Date | null,
  category_id: null as string | null,
  payee_id: null as string | null,
  comment: '',
  tag_ids: [] as string[],
})

const editVisible = ref(false)
const editSaving = ref(false)
const editingId = ref<string | null>(null)
const editingTxn = ref<TxnDto | null>(null)
const editForm = ref({
  date: null as Date | null,
  amount: null as number | null,
  category_id: null as string | null,
  payee_id: null as string | null,
  comment: '',
  tag_ids: [] as string[],
})

const transferVisible = ref(false)
const transferSaving = ref(false)
const transferForm = ref({
  from_account_id: null as string | null,
  to_account_id: null as string | null,
  amount: null as number | null,
  date: toDate(todayString()) as Date | null,
  comment: '',
})

const bulkVisible = ref(false)
const bulkSaving = ref(false)
const bulkCategoryId = ref<string | null>(null)
const exporting = ref(false)
const exportingXlsx = ref(false)

const kindOptions = (Object.keys(txnKindLabels) as TxnKind[]).map((kind) => ({
  value: kind,
  label: txnKindLabels[kind],
}))

const accountOptions = computed(() =>
  finance.accounts.map((account) => ({ value: account.id, label: account.name })),
)

const activeAccountOptions = computed(() =>
  finance.accounts
    .filter((account) => !account.is_archived)
    .map((account) => ({ value: account.id, label: `${account.name} (${account.currency})` })),
)

const categoryOptions = computed(() =>
  finance.categories.map((category) => ({
    value: category.id,
    label: `${category.name} (${category.kind === 'income' ? 'доход' : 'расход'})`,
  })),
)

const addCategoryOptions = computed(() =>
  finance.categories
    .filter((category) => category.kind === addForm.value.kind)
    .map((category) => ({ value: category.id, label: category.name })),
)

const tagOptions = computed(() => finance.tags.map((tag) => ({ value: tag.id, label: tag.name })))

const payeeOptions = computed(() =>
  finance.payees.map((payee) => ({ value: payee.id, label: payee.name })),
)

const isTransferEdit = computed(() => editingTxn.value?.kind === 'transfer')

const addFractionDigits = computed(() => minorExponent(addForm.value.currency))

const editFractionDigits = computed(() => minorExponent(editingTxn.value?.currency ?? ''))

const transferFractionDigits = computed(() => {
  const account = finance.accounts.find(
    (item) => item.id === transferForm.value.from_account_id,
  )
  return minorExponent(account?.currency ?? '')
})

watch(
  () => addForm.value.kind,
  () => {
    const valid = addCategoryOptions.value.some(
      (option) => option.value === addForm.value.category_id,
    )
    if (!valid) {
      addForm.value.category_id = null
    }
  },
)

watch(
  () => addForm.value.account_id,
  (accountId) => {
    const account = finance.accounts.find((item) => item.id === accountId)
    if (account !== undefined) {
      addForm.value.currency = account.currency
    }
  },
)

function showError(summary: string, cause: unknown): void {
  toast.add({ severity: 'error', summary, detail: errorMessage(cause), life: 5000 })
}

function buildFilter(): TxnFilter {
  return {
    from: toDateString(filterForm.value.from),
    to: toDateString(filterForm.value.to),
    account_id: filterForm.value.account_id ?? null,
    category_id: filterForm.value.category_id ?? null,
    tag_id: filterForm.value.tag_id ?? null,
    kind: filterForm.value.kind ?? null,
    limit: null,
    offset: null,
  }
}

function passesFilter(txn: TxnDto, filter: TxnFilter): boolean {
  if (filter.from !== null && txn.date < filter.from) return false
  if (filter.to !== null && txn.date > filter.to) return false
  if (filter.account_id !== null && txn.account_id !== filter.account_id) return false
  if (filter.category_id !== null && txn.category_id !== filter.category_id) return false
  if (filter.kind !== null && txn.kind !== filter.kind) return false
  if (filter.tag_id !== null) {
    const tag = finance.tags.find((item) => item.id === filter.tag_id)
    if (tag === undefined || !txn.tags.includes(tag.name)) return false
  }
  return true
}

async function load(): Promise<void> {
  loading.value = true
  try {
    txns.value = await transactionsList(appliedFilter.value)
  } catch (cause: unknown) {
    showError('Не удалось загрузить операции', cause)
  } finally {
    loading.value = false
  }
}

async function applyFilter(): Promise<void> {
  appliedFilter.value = buildFilter()
  selection.value = []
  await load()
}

async function resetFilter(): Promise<void> {
  filterForm.value = {
    from: null,
    to: null,
    account_id: null,
    category_id: null,
    tag_id: null,
    kind: null,
  }
  appliedFilter.value = emptyFilter()
  selection.value = []
  await load()
}

onMounted(async () => {
  try {
    await finance.loadAll()
  } catch (cause: unknown) {
    showError('Не удалось загрузить справочники', cause)
  }
  await load()
})

function openAdd(): void {
  addForm.value = {
    account_id: null,
    kind: 'expense',
    amount: null,
    currency: 'RUB',
    date: toDate(todayString()),
    category_id: null,
    payee_id: null,
    comment: '',
    tag_ids: [],
  }
  addVisible.value = true
}

async function saveAdd(): Promise<void> {
  const form = addForm.value
  const date = toDateString(form.date)
  const account = finance.accounts.find((item) => item.id === form.account_id)
  if (
    account === undefined ||
    form.amount === null ||
    !Number.isFinite(form.amount) ||
    form.amount <= 0 ||
    date === null
  ) {
    showError('Проверьте поля', 'Выберите счёт, дату и положительную сумму')
    return
  }
  const amount = Math.abs(form.amount)
  const comment = form.comment.trim()
  const input: NewTxn = {
    account_id: account.id,
    kind: form.kind,
    amount,
    currency: form.currency.trim().toUpperCase() || account.currency,
    date,
    category_id: form.category_id,
    payee_id: form.payee_id,
    comment: comment.length === 0 ? null : comment,
    tag_ids: form.tag_ids,
  }
  const category = finance.categories.find((item) => item.id === input.category_id)
  const payee = finance.payees.find((item) => item.id === input.payee_id)
  const tempId = `temp-${crypto.randomUUID()}`
  const optimistic: TxnDto = {
    id: tempId,
    account_id: account.id,
    account_name: account.name,
    category_id: input.category_id,
    category_name: category?.name ?? null,
    payee_id: input.payee_id,
    payee_name: payee?.name ?? null,
    kind: input.kind,
    amount: input.kind === 'expense' ? -amount : amount,
    currency: input.currency,
    fx_rate: null,
    date,
    comment: input.comment,
    transfer_id: null,
    tags: finance.tags.filter((tag) => input.tag_ids.includes(tag.id)).map((tag) => tag.name),
  }
  if (passesFilter(optimistic, appliedFilter.value)) {
    txns.value = [optimistic, ...txns.value]
  }
  addVisible.value = false
  addSaving.value = true
  try {
    const created = await transactionAdd(input)
    const index = txns.value.findIndex((txn) => txn.id === tempId)
    if (index >= 0) {
      txns.value.splice(index, 1, created)
    } else if (passesFilter(created, appliedFilter.value)) {
      txns.value = [created, ...txns.value]
    }
    toast.add({ severity: 'success', summary: 'Операция добавлена', life: 3000 })
    await finance.loadAccounts()
  } catch (cause: unknown) {
    txns.value = txns.value.filter((txn) => txn.id !== tempId)
    showError('Не удалось добавить операцию', cause)
  } finally {
    addSaving.value = false
  }
}

function openEdit(txn: TxnDto): void {
  editingId.value = txn.id
  editingTxn.value = txn
  editForm.value = {
    date: toDate(txn.date),
    amount: Math.abs(txn.amount),
    category_id: txn.category_id,
    payee_id: txn.payee_id,
    comment: txn.comment ?? '',
    tag_ids: finance.tags.filter((tag) => txn.tags.includes(tag.name)).map((tag) => tag.id),
  }
  editVisible.value = true
}

async function saveEdit(): Promise<void> {
  const date = toDateString(editForm.value.date)
  const amount = editForm.value.amount
  if (
    editingId.value === null ||
    editingTxn.value === null ||
    date === null ||
    amount === null ||
    !Number.isFinite(amount) ||
    (!isTransferEdit.value && amount <= 0)
  ) {
    showError('Проверьте поля', 'Укажите дату и положительную сумму')
    return
  }
  editSaving.value = true
  try {
    const comment = editForm.value.comment.trim()
    await transactionUpdate({
      id: editingId.value,
      date,
      amount: Math.abs(amount),
      category_id: editForm.value.category_id,
      payee_id: editForm.value.payee_id,
      comment: comment.length === 0 ? null : comment,
      tag_ids: editForm.value.tag_ids,
    })
    editVisible.value = false
    await load()
    await finance.loadAccounts()
    toast.add({ severity: 'success', summary: 'Операция сохранена', life: 3000 })
  } catch (cause: unknown) {
    showError('Не удалось сохранить операцию', cause)
  } finally {
    editSaving.value = false
  }
}

function openTransfer(): void {
  transferForm.value = {
    from_account_id: null,
    to_account_id: null,
    amount: null,
    date: toDate(todayString()),
    comment: '',
  }
  transferVisible.value = true
}

async function saveTransfer(): Promise<void> {
  const form = transferForm.value
  const date = toDateString(form.date)
  if (
    form.from_account_id === null ||
    form.to_account_id === null ||
    form.from_account_id === form.to_account_id ||
    form.amount === null ||
    !Number.isFinite(form.amount) ||
    form.amount <= 0 ||
    date === null
  ) {
    showError('Проверьте поля', 'Выберите разные счета, дату и положительную сумму')
    return
  }
  transferSaving.value = true
  try {
    const comment = form.comment.trim()
    await transferAdd({
      from_account_id: form.from_account_id,
      to_account_id: form.to_account_id,
      amount: form.amount,
      date,
      comment: comment.length === 0 ? null : comment,
    })
    transferVisible.value = false
    await load()
    await finance.loadAccounts()
    toast.add({ severity: 'success', summary: 'Перевод выполнен', life: 3000 })
  } catch (cause: unknown) {
    showError('Не удалось выполнить перевод', cause)
  } finally {
    transferSaving.value = false
  }
}

function confirmDeleteSelected(): void {
  const ids = selection.value.map((txn) => txn.id)
  if (ids.length === 0) return
  confirm.require({
    header: 'Удаление операций',
    message: `Удалить выбранные операции (${ids.length} шт.)?`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await transactionsDelete(ids)
        selection.value = []
        await load()
        await finance.loadAccounts()
        toast.add({ severity: 'success', summary: 'Операции удалены', life: 3000 })
      } catch (cause: unknown) {
        showError('Не удалось удалить операции', cause)
      }
    },
  })
}

function openBulkCategory(): void {
  bulkCategoryId.value = null
  bulkVisible.value = true
}

async function saveBulkCategory(): Promise<void> {
  const ids = selection.value.map((txn) => txn.id)
  if (ids.length === 0) return
  bulkSaving.value = true
  try {
    await transactionsSetCategory(ids, bulkCategoryId.value)
    bulkVisible.value = false
    selection.value = []
    await load()
    toast.add({ severity: 'success', summary: 'Категория обновлена', life: 3000 })
  } catch (cause: unknown) {
    showError('Не удалось сменить категорию', cause)
  } finally {
    bulkSaving.value = false
  }
}

async function downloadCsv(): Promise<void> {
  exporting.value = true
  try {
    const csv = await exportCsv(appliedFilter.value)
    const blob = new Blob([`\uFEFF${csv}`], { type: 'text/csv;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = 'finance-transactions.csv'
    document.body.appendChild(link)
    link.click()
    link.remove()
    URL.revokeObjectURL(url)
  } catch (cause: unknown) {
    showError('Не удалось экспортировать CSV', cause)
  } finally {
    exporting.value = false
  }
}

async function downloadXlsx(): Promise<void> {
  exportingXlsx.value = true
  try {
    const base64 = await exportXlsx(appliedFilter.value)
    if (base64.length === 0) {
      toast.add({
        severity: 'info',
        summary: 'Excel недоступен в demo',
        detail: 'В демо-режиме .xlsx не формируется — используйте экспорт CSV.',
        life: 5000,
      })
      return
    }
    const binary = atob(base64)
    const bytes = new Uint8Array(binary.length)
    for (let index = 0; index < binary.length; index += 1) {
      bytes[index] = binary.charCodeAt(index)
    }
    const blob = new Blob([bytes], {
      type: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = 'finance-transactions.xlsx'
    document.body.appendChild(link)
    link.click()
    link.remove()
    URL.revokeObjectURL(url)
  } catch (cause: unknown) {
    showError('Не удалось экспортировать Excel', cause)
  } finally {
    exportingXlsx.value = false
  }
}
</script>

<template>
  <section class="page">
    <ConfirmDialog />
    <div class="page-header">
      <h1>Операции</h1>
      <div class="page-header-actions">
        <Button label="Добавить" @click="openAdd" />
        <Button label="Перевод" outlined @click="openTransfer" />
        <Button label="Экспорт CSV" outlined :loading="exporting" @click="downloadCsv" />
        <Button
          label="Экспорт Excel"
          outlined
          :loading="exportingXlsx"
          @click="downloadXlsx"
        />
      </div>
    </div>

    <div class="filter-panel">
      <label class="form-field">
        <span>Период с</span>
        <DatePicker
          v-model="filterForm.from"
          date-format="yy-mm-dd"
          :manual-input="false"
          show-clear
        />
      </label>
      <label class="form-field">
        <span>Период по</span>
        <DatePicker
          v-model="filterForm.to"
          date-format="yy-mm-dd"
          :manual-input="false"
          show-clear
        />
      </label>
      <label class="form-field">
        <span>Счёт</span>
        <Select
          v-model="filterForm.account_id"
          :options="accountOptions"
          option-label="label"
          option-value="value"
          placeholder="Все"
          show-clear
        />
      </label>
      <label class="form-field">
        <span>Категория</span>
        <Select
          v-model="filterForm.category_id"
          :options="categoryOptions"
          option-label="label"
          option-value="value"
          placeholder="Все"
          show-clear
          filter
        />
      </label>
      <label class="form-field">
        <span>Тег</span>
        <Select
          v-model="filterForm.tag_id"
          :options="tagOptions"
          option-label="label"
          option-value="value"
          placeholder="Все"
          show-clear
        />
      </label>
      <label class="form-field">
        <span>Тип</span>
        <Select
          v-model="filterForm.kind"
          :options="kindOptions"
          option-label="label"
          option-value="value"
          placeholder="Все"
          show-clear
        />
      </label>
      <div class="filter-actions">
        <Button label="Применить" @click="applyFilter" />
        <Button label="Сбросить" outlined @click="resetFilter" />
      </div>
    </div>

    <div v-if="selection.length > 0" class="bulk-bar">
      <span>Выбрано: {{ selection.length }}</span>
      <Button size="small" label="Сменить категорию" @click="openBulkCategory" />
      <Button size="small" severity="danger" label="Удалить" @click="confirmDeleteSelected" />
      <Button size="small" text label="Снять выделение" @click="selection = []" />
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 6" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable
        v-model:selection="selection"
        :value="txns"
        data-key="id"
        striped-rows
        paginator
        :rows="50"
        :rows-per-page-options="[25, 50, 100]"
      >
        <Column selection-mode="multiple" header-style="width: 3rem" />
        <Column field="date" header="Дата" sortable />
        <Column field="account_name" header="Счёт" />
        <Column header="Тип">
          <template #body="{ data }: { data: TxnDto }">
            {{ txnKindLabels[data.kind] }}
          </template>
        </Column>
        <Column header="Сумма">
          <template #body="{ data }: { data: TxnDto }">
            <span :class="`amount amount-${data.kind}`">
              {{ formatMoney(txnDisplayAmount(data.kind, data.amount), data.currency) }}
            </span>
          </template>
        </Column>
        <Column header="Категория">
          <template #body="{ data }: { data: TxnDto }">
            {{ data.category_name ?? '—' }}
          </template>
        </Column>
        <Column header="Получатель">
          <template #body="{ data }: { data: TxnDto }">
            {{ data.payee_name ?? '—' }}
          </template>
        </Column>
        <Column header="Комментарий">
          <template #body="{ data }: { data: TxnDto }">
            <span class="comment-cell">{{ data.comment ?? '' }}</span>
          </template>
        </Column>
        <Column header="Теги">
          <template #body="{ data }: { data: TxnDto }">
            <span class="tag-cell">
              <Tag v-for="name in data.tags" :key="name" :value="name" />
            </span>
          </template>
        </Column>
        <Column header="Действия">
          <template #body="{ data }: { data: TxnDto }">
            <Button text size="small" label="Изменить" @click="openEdit(data)" />
          </template>
        </Column>
        <template #empty>Операций не найдено.</template>
      </DataTable>
    </div>

    <Button
      class="txn-fab"
      label="+"
      aria-label="Быстрое добавление операции"
      @click="openAdd"
    />

    <Dialog v-model:visible="addVisible" header="Новая операция" modal class="form-dialog">
      <div class="form-grid">
        <label class="form-field">
          <span>Счёт</span>
          <Select
            v-model="addForm.account_id"
            :options="activeAccountOptions"
            option-label="label"
            option-value="value"
            placeholder="Выберите счёт"
          />
        </label>
        <label class="form-field">
          <span>Тип</span>
          <Select
            v-model="addForm.kind"
            :options="[
              { value: 'expense', label: 'Расход' },
              { value: 'income', label: 'Доход' },
            ]"
            option-label="label"
            option-value="value"
          />
        </label>
        <label class="form-field">
          <span>Сумма</span>
          <InputNumber
            v-model="addForm.amount"
            mode="decimal"
            :min-fraction-digits="addFractionDigits"
            :max-fraction-digits="addFractionDigits"
            :min="0"
          />
        </label>
        <label class="form-field">
          <span>Валюта</span>
          <InputText v-model="addForm.currency" maxlength="3" />
        </label>
        <label class="form-field">
          <span>Дата</span>
          <DatePicker
            v-model="addForm.date"
            date-format="yy-mm-dd"
            show-icon
            :manual-input="false"
          />
        </label>
        <label class="form-field">
          <span>Категория</span>
          <Select
            v-model="addForm.category_id"
            :options="addCategoryOptions"
            option-label="label"
            option-value="value"
            placeholder="Без категории"
            show-clear
            filter
          />
        </label>
        <label class="form-field">
          <span>Получатель</span>
          <Select
            v-model="addForm.payee_id"
            :options="payeeOptions"
            option-label="label"
            option-value="value"
            placeholder="Не указан"
            show-clear
            filter
          />
        </label>
        <label class="form-field">
          <span>Теги</span>
          <MultiSelect
            v-model="addForm.tag_ids"
            :options="tagOptions"
            option-label="label"
            option-value="value"
            placeholder="Без тегов"
            display="chip"
          />
        </label>
        <label class="form-field form-field-wide">
          <span>Комментарий</span>
          <Textarea v-model="addForm.comment" rows="2" auto-resize />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined @click="addVisible = false" />
        <Button label="Добавить" :loading="addSaving" @click="saveAdd" />
      </template>
    </Dialog>

    <Dialog v-model:visible="editVisible" header="Изменить операцию" modal class="form-dialog">
      <p v-if="isTransferEdit" class="form-hint">
        У перевода можно изменить только комментарий и теги — они обновятся у обеих ног.
      </p>
      <div class="form-grid">
        <label class="form-field">
          <span>Дата</span>
          <DatePicker
            v-model="editForm.date"
            date-format="yy-mm-dd"
            show-icon
            :manual-input="false"
            :disabled="isTransferEdit"
          />
        </label>
        <label class="form-field">
          <span>Сумма</span>
          <InputNumber
            v-model="editForm.amount"
            mode="decimal"
            :min-fraction-digits="editFractionDigits"
            :max-fraction-digits="editFractionDigits"
            :min="0"
            :disabled="isTransferEdit"
          />
        </label>
        <label class="form-field">
          <span>Категория</span>
          <Select
            v-model="editForm.category_id"
            :options="categoryOptions"
            option-label="label"
            option-value="value"
            placeholder="Без категории"
            show-clear
            filter
            :disabled="isTransferEdit"
          />
        </label>
        <label class="form-field">
          <span>Получатель</span>
          <Select
            v-model="editForm.payee_id"
            :options="payeeOptions"
            option-label="label"
            option-value="value"
            placeholder="Не указан"
            show-clear
            filter
            :disabled="isTransferEdit"
          />
        </label>
        <label class="form-field">
          <span>Теги</span>
          <MultiSelect
            v-model="editForm.tag_ids"
            :options="tagOptions"
            option-label="label"
            option-value="value"
            placeholder="Без тегов"
            display="chip"
          />
        </label>
        <label class="form-field form-field-wide">
          <span>Комментарий</span>
          <Textarea v-model="editForm.comment" rows="2" auto-resize />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="editSaving" @click="editVisible = false" />
        <Button label="Сохранить" :loading="editSaving" @click="saveEdit" />
      </template>
    </Dialog>

    <Dialog v-model:visible="transferVisible" header="Перевод между счетами" modal class="form-dialog">
      <div class="form-grid">
        <label class="form-field">
          <span>Со счёта</span>
          <Select
            v-model="transferForm.from_account_id"
            :options="activeAccountOptions"
            option-label="label"
            option-value="value"
            placeholder="Выберите счёт"
          />
        </label>
        <label class="form-field">
          <span>На счёт</span>
          <Select
            v-model="transferForm.to_account_id"
            :options="activeAccountOptions"
            option-label="label"
            option-value="value"
            placeholder="Выберите счёт"
          />
        </label>
        <label class="form-field">
          <span>Сумма</span>
          <InputNumber
            v-model="transferForm.amount"
            mode="decimal"
            :min-fraction-digits="transferFractionDigits"
            :max-fraction-digits="transferFractionDigits"
            :min="0"
          />
        </label>
        <label class="form-field">
          <span>Дата</span>
          <DatePicker
            v-model="transferForm.date"
            date-format="yy-mm-dd"
            show-icon
            :manual-input="false"
          />
        </label>
        <label class="form-field form-field-wide">
          <span>Комментарий</span>
          <Textarea v-model="transferForm.comment" rows="2" auto-resize />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="transferSaving" @click="transferVisible = false" />
        <Button label="Перевести" :loading="transferSaving" @click="saveTransfer" />
      </template>
    </Dialog>

    <Dialog
      v-model:visible="bulkVisible"
      header="Сменить категорию у выбранных"
      modal
      class="form-dialog"
    >
      <div class="form-grid">
        <label class="form-field">
          <span>Категория</span>
          <Select
            v-model="bulkCategoryId"
            :options="categoryOptions"
            option-label="label"
            option-value="value"
            placeholder="Без категории"
            show-clear
            filter
          />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="bulkSaving" @click="bulkVisible = false" />
        <Button label="Применить" :loading="bulkSaving" @click="saveBulkCategory" />
      </template>
    </Dialog>
  </section>
</template>
