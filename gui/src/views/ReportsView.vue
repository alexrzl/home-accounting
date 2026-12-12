<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { ChartData, ChartOptions } from 'chart.js'
import Button from 'primevue/button'
import Chart from 'primevue/chart'
import Column from 'primevue/column'
import DataTable from 'primevue/datatable'
import DatePicker from 'primevue/datepicker'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import { useToast } from 'primevue/usetoast'
import { errorMessage, reportsSummary } from '../services/backend'
import type {
  AccountTotal,
  CategoryTotal,
  ReportFilter,
  ReportSummary,
} from '../services/types'
import { useFinanceStore } from '../stores/finance'
import { formatMoney, toDate, toDateString, todayString } from '../utils/format'

const PIE_COLORS = [
  '#f97316',
  '#3b82f6',
  '#22c55e',
  '#eab308',
  '#a855f7',
  '#ef4444',
  '#14b8a6',
  '#f59e0b',
  '#6366f1',
  '#84cc16',
  '#ec4899',
  '#06b6d4',
]

const finance = useFinanceStore()
const toast = useToast()

const summary = ref<ReportSummary | null>(null)
const loading = ref(false)

const filterForm = ref({
  from: firstOfMonth() as Date | null,
  to: toDate(todayString()) as Date | null,
  account_id: null as string | null,
  category_id: null as string | null,
  tag_id: null as string | null,
})

const accountOptions = computed(() =>
  finance.accounts.map((account) => ({
    value: account.id,
    label: `${account.name} (${account.currency})`,
  })),
)

const categoryOptions = computed(() =>
  finance.categories.map((category) => ({
    value: category.id,
    label: `${category.name} (${category.kind === 'income' ? 'доход' : 'расход'})`,
  })),
)

const tagOptions = computed(() => finance.tags.map((tag) => ({ value: tag.id, label: tag.name })))

const expenseCategories = computed<CategoryTotal[]>(
  () => (summary.value?.by_category ?? []).filter((row) => row.kind === 'expense'),
)

const pieData = computed<ChartData<'pie'>>(() => ({
  labels: expenseCategories.value.map((row) => row.name),
  datasets: [
    {
      data: expenseCategories.value.map((row) => row.total),
      backgroundColor: PIE_COLORS,
      borderWidth: 1,
    },
  ],
}))

const pieOptions = computed<ChartOptions<'pie'>>(() => ({
  responsive: true,
  maintainAspectRatio: false,
  plugins: {
    legend: { position: 'bottom' },
  },
}))

const lineData = computed<ChartData<'line'>>(() => ({
  labels: (summary.value?.daily ?? []).map((point) => point.date.slice(5)),
  datasets: [
    {
      label: 'Баланс',
      data: (summary.value?.daily ?? []).map((point) => point.balance),
      borderColor: '#3b82f6',
      backgroundColor: 'rgba(59, 130, 246, 0.15)',
      fill: true,
      tension: 0.25,
      pointRadius: 0,
      borderWidth: 2,
    },
  ],
}))

const lineOptions = computed<ChartOptions<'line'>>(() => ({
  responsive: true,
  maintainAspectRatio: false,
  plugins: {
    legend: { display: false },
  },
  scales: {
    x: { grid: { display: false } },
    y: { ticks: { maxTicksLimit: 6 } },
  },
}))

function firstOfMonth(): Date {
  const now = new Date()
  return new Date(now.getFullYear(), now.getMonth(), 1)
}

function showError(summaryText: string, cause: unknown): void {
  toast.add({
    severity: 'error',
    summary: summaryText,
    detail: errorMessage(cause),
    life: 5000,
  })
}

function kindLabel(kind: string): string {
  if (kind === 'income') return 'Доход'
  if (kind === 'expense') return 'Расход'
  return kind
}

function kindSeverity(kind: string): 'success' | 'danger' | 'secondary' {
  if (kind === 'income') return 'success'
  if (kind === 'expense') return 'danger'
  return 'secondary'
}

function buildFilter(): ReportFilter {
  return {
    from: toDateString(filterForm.value.from),
    to: toDateString(filterForm.value.to),
    account_id: filterForm.value.account_id,
    category_id: filterForm.value.category_id,
    tag_id: filterForm.value.tag_id,
  }
}

async function build(): Promise<void> {
  loading.value = true
  try {
    summary.value = await reportsSummary(buildFilter())
  } catch (cause: unknown) {
    summary.value = null
    showError('Не удалось построить отчёт', cause)
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  try {
    await finance.loadAll()
  } catch (cause: unknown) {
    showError('Не удалось загрузить справочники', cause)
  }
  await build()
})
</script>

<template>
  <section class="page">
    <div class="page-header">
      <div>
        <h1>Отчёты</h1>
        <p class="report-subtitle">
          Доходы, расходы и динамика баланса за период. Суммы пересчитаны в базовую валюту
          по курсу на дату операции.
        </p>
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
          placeholder="Все счета"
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
          placeholder="Все категории"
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
          placeholder="Все теги"
          show-clear
        />
      </label>
      <div class="filter-actions">
        <Button label="Построить" :loading="loading" @click="build" />
      </div>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="5rem" />
      <Skeleton width="100%" height="16rem" />
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 4" :key="n" width="100%" height="2.5rem" />
    </div>

    <template v-else-if="summary !== null">
      <div class="report-cards">
        <div class="report-card">
          <span class="report-card-label">Доходы</span>
          <span class="report-card-value amount-income">
            {{ formatMoney(summary.income, summary.base_currency) }}
          </span>
        </div>
        <div class="report-card">
          <span class="report-card-label">Расходы</span>
          <span class="report-card-value amount-expense">
            {{ formatMoney(summary.expense, summary.base_currency) }}
          </span>
        </div>
        <div class="report-card">
          <span class="report-card-label">Сальдо</span>
          <span
            class="report-card-value"
            :class="summary.net < 0 ? 'amount-expense' : 'amount-income'"
          >
            {{ formatMoney(summary.net, summary.base_currency) }}
          </span>
        </div>
      </div>

      <div class="report-charts">
        <div class="report-chart-card">
          <h2>Расходы по категориям</h2>
          <div v-if="expenseCategories.length > 0" class="report-chart">
            <Chart type="pie" :data="pieData" :options="pieOptions" />
          </div>
          <p v-else class="report-empty">Нет расходов за выбранный период.</p>
        </div>
        <div class="report-chart-card">
          <h2>Динамика баланса</h2>
          <div v-if="summary.daily.length > 0" class="report-chart">
            <Chart type="line" :data="lineData" :options="lineOptions" />
          </div>
          <p v-else class="report-empty">Нет операций за выбранный период.</p>
          <p class="report-note">
            Баланс учитывает все категории и переводы; фильтры категории/тега влияют
            только на карточки и таблицы.
          </p>
        </div>
      </div>

      <div class="report-tables">
        <div class="report-table-card">
          <h2>По категориям</h2>
          <div class="table-scroll">
            <DataTable :value="summary.by_category" striped-rows>
              <Column field="name" header="Категория" />
              <Column header="Тип">
                <template #body="{ data }: { data: CategoryTotal }">
                  <Tag :value="kindLabel(data.kind)" :severity="kindSeverity(data.kind)" />
                </template>
              </Column>
              <Column header="Сумма">
                <template #body="{ data }: { data: CategoryTotal }">
                  <span class="amount">
                    {{ formatMoney(data.total, summary?.base_currency ?? '') }}
                  </span>
                </template>
              </Column>
              <template #empty>Категорий за период нет.</template>
            </DataTable>
          </div>
        </div>

        <div class="report-table-card">
          <h2>По счетам</h2>
          <div class="table-scroll">
            <DataTable :value="summary.by_account" striped-rows>
              <Column field="name" header="Счёт" />
              <Column field="currency" header="Валюта счёта" />
              <Column header="Доход">
                <template #body="{ data }: { data: AccountTotal }">
                  <span class="amount amount-income">
                    {{ formatMoney(data.income, summary?.base_currency ?? '') }}
                  </span>
                </template>
              </Column>
              <Column header="Расход">
                <template #body="{ data }: { data: AccountTotal }">
                  <span class="amount amount-expense">
                    {{ formatMoney(data.expense, summary?.base_currency ?? '') }}
                  </span>
                </template>
              </Column>
              <Column header="Сальдо">
                <template #body="{ data }: { data: AccountTotal }">
                  <span
                    class="amount"
                    :class="data.net < 0 ? 'amount-expense' : 'amount-income'"
                  >
                    {{ formatMoney(data.net, summary?.base_currency ?? '') }}
                  </span>
                </template>
              </Column>
              <template #empty>Операций по счетам нет.</template>
            </DataTable>
          </div>
        </div>
      </div>
    </template>

    <p v-else class="report-empty">
      Выберите период и нажмите «Построить», чтобы увидеть отчёт.
    </p>
  </section>
</template>

<style scoped>
.report-subtitle {
  margin: 0.25rem 0 0;
  max-width: 60rem;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.report-cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr));
  gap: 1rem;
}

.report-card {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 1.25rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.report-card-label {
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.report-card-value {
  font-size: 1.5rem;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.report-charts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(20rem, 1fr));
  gap: 1rem;
}

.report-chart-card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
  padding: 1rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.report-chart-card h2,
.report-table-card h2 {
  margin: 0;
  font-size: 1.125rem;
}

.report-chart {
  position: relative;
  height: 18rem;
}

.report-tables {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(24rem, 1fr));
  gap: 1rem;
}

.report-table-card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
  padding: 1rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.report-empty {
  margin: 0;
  padding: 1rem;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.report-note {
  margin: 0.5rem 0 0;
  color: var(--p-text-muted-color);
  font-size: 0.75rem;
}
</style>
