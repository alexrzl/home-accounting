<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import DataTable from 'primevue/datatable'
import DatePicker from 'primevue/datepicker'
import Dialog from 'primevue/dialog'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import Skeleton from 'primevue/skeleton'
import { useToast } from 'primevue/usetoast'
import { errorMessage, rateSet, ratesFetch, ratesList } from '../services/backend'
import type { RateDto } from '../services/types'
import { formatNumber, toDate, toDateString, todayString } from '../utils/format'

const toast = useToast()

const selectedDate = ref<Date | null>(toDate(todayString()))
const rates = ref<RateDto[]>([])
const loading = ref(true)
const fetching = ref(false)

const dialogVisible = ref(false)
const saving = ref(false)
const form = ref({
  quote: '',
  date: null as Date | null,
  rate: null as number | null,
})

const dateString = computed<string | null>(() => toDateString(selectedDate.value))

function showError(detail: string): void {
  toast.add({ severity: 'error', summary: 'Ошибка', detail, life: 5000 })
}

async function load(): Promise<void> {
  loading.value = true
  try {
    rates.value = await ratesList(dateString.value)
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    loading.value = false
  }
}

watch(dateString, load)
onMounted(load)

async function fetchRates(): Promise<void> {
  fetching.value = true
  try {
    rates.value = await ratesFetch(dateString.value)
    toast.add({ severity: 'success', summary: 'Курсы загружены', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    fetching.value = false
  }
}

function openManual(): void {
  form.value = { quote: '', date: toDate(dateString.value ?? todayString()), rate: null }
  dialogVisible.value = true
}

async function saveManual(): Promise<void> {
  const quote = form.value.quote.trim().toUpperCase()
  const date = toDateString(form.value.date)
  const rate = form.value.rate
  if (
    quote.length === 0 ||
    date === null ||
    rate === null ||
    !Number.isFinite(rate) ||
    rate <= 0
  ) {
    showError('Заполните валюту, дату и положительный курс')
    return
  }
  saving.value = true
  try {
    await rateSet({ quote, date, rate })
    dialogVisible.value = false
    if (date === dateString.value) {
      await load()
    } else {
      selectedDate.value = toDate(date)
    }
    toast.add({ severity: 'success', summary: 'Курс сохранён', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <section class="page">
    <div class="page-header">
      <h1>Курсы валют</h1>
      <div class="page-header-actions">
        <DatePicker
          v-model="selectedDate"
          date-format="yy-mm-dd"
          show-icon
          :manual-input="false"
          aria-label="Дата курсов"
        />
        <Button label="Загрузить курсы" :loading="fetching" @click="fetchRates" />
        <Button label="Ввести вручную" outlined @click="openManual" />
      </div>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 3" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable :value="rates" data-key="quote" striped-rows>
        <Column field="quote" header="Валюта" />
        <Column header="Курс">
          <template #body="{ data }: { data: RateDto }">
            {{ formatNumber(data.rate, 8) }}
          </template>
        </Column>
        <Column field="base" header="Базовая" />
        <Column field="date" header="Дата" />
        <Column field="source" header="Источник" />
        <template #empty>На выбранную дату курсов в кэше нет.</template>
      </DataTable>
    </div>

    <Dialog v-model:visible="dialogVisible" header="Ручной ввод курса" modal class="form-dialog">
      <div class="form-grid">
        <label class="form-field">
          <span>Валюта (quote)</span>
          <InputText v-model="form.quote" maxlength="3" placeholder="USD" autofocus />
        </label>
        <label class="form-field">
          <span>Дата</span>
          <DatePicker
            v-model="form.date"
            date-format="yy-mm-dd"
            show-icon
            :manual-input="false"
          />
        </label>
        <label class="form-field">
          <span>Курс за 1 единицу</span>
          <InputNumber
            v-model="form.rate"
            mode="decimal"
            :min-fraction-digits="2"
            :max-fraction-digits="8"
            :min="0.000001"
          />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="saving" @click="dialogVisible = false" />
        <Button label="Сохранить" :loading="saving" @click="saveManual" />
      </template>
    </Dialog>
  </section>
</template>
