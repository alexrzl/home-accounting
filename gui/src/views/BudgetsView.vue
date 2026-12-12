<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import ProgressBar from 'primevue/progressbar'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import {
  budgetAdd,
  budgetDelete,
  budgetUpdate,
  budgetsOverview,
  errorMessage,
} from '../services/backend'
import type { BudgetInput, BudgetOverview, BudgetProgress } from '../services/types'
import { useFinanceStore } from '../stores/finance'
import { formatMoney } from '../utils/format'

const GENERAL_VALUE = '__general__'

const finance = useFinanceStore()
const toast = useToast()
const confirm = useConfirm()

const overview = ref<BudgetOverview | null>(null)
const loading = ref(true)
const period = ref(currentPeriod())

const dialogVisible = ref(false)
const saving = ref(false)
const editingId = ref<string | null>(null)
const editingPeriod = ref(currentPeriod())
const form = ref({
  category_choice: GENERAL_VALUE,
  limit_amount: null as number | null,
})

const currency = computed(() => overview.value?.base_currency ?? 'RUB')

const overallBudget = computed<BudgetProgress | null>(
  () => overview.value?.budgets.find((row) => row.budget.category_id === null) ?? null,
)

const totalLimitDisplay = computed(() => {
  const data = overview.value
  if (data === null) {
    return 0
  }
  return overallBudget.value?.budget.limit_amount ?? data.total_limit
})

const totalRemaining = computed(() => {
  const data = overview.value
  if (data === null) {
    return 0
  }
  return overallBudget.value?.remaining ?? data.total_limit - data.total_spent
})

const categoryOptions = computed(() => [
  { value: GENERAL_VALUE, label: 'Общий лимит' },
  ...finance.categories
    .filter((category) => category.kind === 'expense')
    .map((category) => ({
      value: category.id,
      label: category.parent_id === null ? category.name : `${category.name} (подкатегория)`,
    })),
])

function currentPeriod(): string {
  const now = new Date()
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`
}

function showError(summary: string, cause: unknown): void {
  toast.add({ severity: 'error', summary, detail: errorMessage(cause), life: 5000 })
}

function budgetLabel(row: BudgetProgress): string {
  return row.budget.category_name ?? 'Общий лимит'
}

function progressValue(row: BudgetProgress): number {
  return Math.max(0, Math.min(row.percent, 100))
}

function warningSeverity(warning: '80' | '100'): 'warn' | 'danger' {
  return warning === '100' ? 'danger' : 'warn'
}

function warningLabel(warning: '80' | '100'): string {
  return warning === '100' ? 'Лимит превышен' : '80% лимита'
}

async function load(): Promise<void> {
  const target = period.value.trim()
  if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(target)) {
    showError('Проверьте период', 'Период должен быть в формате YYYY-MM')
    return
  }
  loading.value = true
  try {
    overview.value = await budgetsOverview(target)
  } catch (cause: unknown) {
    overview.value = null
    showError('Не удалось загрузить бюджеты', cause)
  } finally {
    loading.value = false
  }
}

async function reload(): Promise<void> {
  await Promise.all([load(), finance.loadCategories()])
}

function openAdd(): void {
  editingId.value = null
  editingPeriod.value = period.value
  form.value = { category_choice: GENERAL_VALUE, limit_amount: null }
  dialogVisible.value = true
}

function openEdit(row: BudgetProgress): void {
  editingId.value = row.budget.id
  editingPeriod.value = row.budget.period
  form.value = {
    category_choice: row.budget.category_id ?? GENERAL_VALUE,
    limit_amount: row.budget.limit_amount,
  }
  dialogVisible.value = true
}

async function save(): Promise<void> {
  const limit = form.value.limit_amount
  if (limit === null || !Number.isFinite(limit) || limit <= 0) {
    showError('Проверьте поля', 'Укажите положительный лимит')
    return
  }
  const input: BudgetInput = {
    category_id:
      form.value.category_choice === GENERAL_VALUE ? null : form.value.category_choice,
    limit_amount: limit,
    period: editingPeriod.value,
  }
  saving.value = true
  try {
    if (editingId.value === null) {
      await budgetAdd(input)
      toast.add({ severity: 'success', summary: 'Бюджет добавлен', life: 3000 })
    } else {
      await budgetUpdate(editingId.value, input)
      toast.add({ severity: 'success', summary: 'Бюджет сохранён', life: 3000 })
    }
    dialogVisible.value = false
    period.value = input.period
    await reload()
  } catch (cause: unknown) {
    showError('Не удалось сохранить бюджет', cause)
  } finally {
    saving.value = false
  }
}

function askDelete(row: BudgetProgress): void {
  confirm.require({
    header: 'Удаление бюджета',
    message: `Удалить бюджет «${budgetLabel(row)}» за ${row.budget.period}?`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await budgetDelete(row.budget.id)
        toast.add({ severity: 'success', summary: 'Бюджет удалён', life: 3000 })
        await load()
      } catch (cause: unknown) {
        showError('Не удалось удалить бюджет', cause)
      }
    },
  })
}

watch(period, () => {
  void load()
})

onMounted(async () => {
  try {
    await finance.loadCategories()
  } catch (cause: unknown) {
    showError('Не удалось загрузить категории', cause)
  }
  await load()
})
</script>

<template>
  <section class="page">
    <ConfirmDialog />

    <div class="page-header">
      <div>
        <h1>Бюджеты</h1>
        <p class="budget-subtitle">
          Месячные лимиты по категориям расходов и общий лимит. Прогресс предупреждает на
          80% и 100% лимита.
        </p>
      </div>
      <div class="page-header-actions">
        <Button label="Добавить бюджет" @click="openAdd" />
      </div>
    </div>

    <div class="filter-panel">
      <label class="form-field">
        <span>Период</span>
        <InputText v-model="period" type="month" />
      </label>
      <div class="filter-actions">
        <Button label="Обновить" outlined :loading="loading" @click="load" />
      </div>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="5rem" />
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 4" :key="n" width="100%" height="2.5rem" />
    </div>

    <template v-else-if="overview !== null">
      <div class="budget-cards">
        <div class="budget-card">
          <span class="budget-card-label">Общий лимит</span>
          <span class="budget-card-value">
            {{ formatMoney(totalLimitDisplay, currency) }}
          </span>
        </div>
        <div class="budget-card">
          <span class="budget-card-label">Потрачено</span>
          <span class="budget-card-value amount-expense">
            {{ formatMoney(overview.total_spent, currency) }}
          </span>
        </div>
        <div class="budget-card">
          <span class="budget-card-label">Остаток</span>
          <span
            class="budget-card-value"
            :class="totalRemaining < 0 ? 'amount-expense' : 'amount-income'"
          >
            {{ formatMoney(totalRemaining, currency) }}
          </span>
        </div>
      </div>

      <div class="table-scroll">
        <DataTable :value="overview.budgets" striped-rows>
          <Column header="Категория">
            <template #body="{ data }: { data: BudgetProgress }">
              <span :class="data.budget.category_id === null ? 'budget-general' : ''">
                {{ budgetLabel(data) }}
              </span>
            </template>
          </Column>
          <Column header="Лимит">
            <template #body="{ data }: { data: BudgetProgress }">
              {{ formatMoney(data.budget.limit_amount, currency) }}
            </template>
          </Column>
          <Column header="Потрачено">
            <template #body="{ data }: { data: BudgetProgress }">
              <span class="amount">{{ formatMoney(data.spent, currency) }}</span>
            </template>
          </Column>
          <Column header="Остаток">
            <template #body="{ data }: { data: BudgetProgress }">
              <span
                class="amount"
                :class="data.remaining < 0 ? 'amount-expense' : 'amount-income'"
              >
                {{ formatMoney(data.remaining, currency) }}
              </span>
            </template>
          </Column>
          <Column header="Прогресс">
            <template #body="{ data }: { data: BudgetProgress }">
              <div class="budget-progress">
                <ProgressBar :value="progressValue(data)" />
                <span class="budget-progress-label">{{ data.percent.toFixed(1) }}%</span>
              </div>
            </template>
          </Column>
          <Column header="Предупреждение">
            <template #body="{ data }: { data: BudgetProgress }">
              <Tag
                v-if="data.warning !== null"
                :value="warningLabel(data.warning)"
                :severity="warningSeverity(data.warning)"
              />
              <span v-else class="budget-muted">—</span>
            </template>
          </Column>
          <Column header="Действия">
            <template #body="{ data }: { data: BudgetProgress }">
              <div class="row-actions">
                <Button text size="small" label="Изменить" @click="openEdit(data)" />
                <Button
                  text
                  size="small"
                  severity="danger"
                  label="Удалить"
                  @click="askDelete(data)"
                />
              </div>
            </template>
          </Column>
          <template #empty>Бюджетов за этот период нет.</template>
        </DataTable>
      </div>
    </template>

    <Dialog
      v-model:visible="dialogVisible"
      :header="editingId === null ? 'Новый бюджет' : 'Изменить бюджет'"
      modal
      class="form-dialog"
    >
      <div class="form-grid">
        <label class="form-field">
          <span>Категория</span>
          <Select
            v-model="form.category_choice"
            :options="categoryOptions"
            option-label="label"
            option-value="value"
            filter
          />
        </label>
        <label class="form-field">
          <span>Период</span>
          <InputText v-model="editingPeriod" type="month" />
        </label>
        <label class="form-field">
          <span>Лимит</span>
          <InputNumber
            v-model="form.limit_amount"
            mode="decimal"
            :min="0"
            :max-fraction-digits="2"
          />
        </label>
      </div>
      <p class="form-hint">
        Для категории расходов учитываются и её подкатегории. «Общий лимит» — все расходы
        периода в базовой валюте.
      </p>
      <template #footer>
        <Button label="Отмена" outlined :disabled="saving" @click="dialogVisible = false" />
        <Button label="Сохранить" :loading="saving" @click="save" />
      </template>
    </Dialog>
  </section>
</template>

<style scoped>
.budget-subtitle {
  margin: 0.25rem 0 0;
  max-width: 60rem;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.budget-cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr));
  gap: 1rem;
}

.budget-card {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 1.25rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.budget-card-label {
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.budget-card-value {
  font-size: 1.5rem;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.budget-progress {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-width: 10rem;
}

.budget-progress :deep(.p-progressbar) {
  flex: 1;
}

.budget-progress-label {
  min-width: 3.5rem;
  text-align: right;
  font-size: 0.75rem;
  font-variant-numeric: tabular-nums;
}

.budget-general {
  font-weight: 600;
}

.budget-muted {
  color: var(--p-text-muted-color);
}
</style>
