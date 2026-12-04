<script setup lang="ts">
import { onMounted, ref } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import DataTable from 'primevue/datatable'
import Skeleton from 'primevue/skeleton'
import { useToast } from 'primevue/usetoast'
import { balances, errorMessage } from '../services/backend'
import type { AccountBalanceDto, BalancesDto } from '../services/types'
import { formatMoney } from '../utils/format'

const toast = useToast()

const loading = ref(true)
const data = ref<BalancesDto | null>(null)

async function load(): Promise<void> {
  loading.value = true
  try {
    data.value = await balances(null)
  } catch (cause: unknown) {
    toast.add({
      severity: 'error',
      summary: 'Не удалось загрузить балансы',
      detail: errorMessage(cause),
      life: 5000,
    })
  } finally {
    loading.value = false
  }
}

onMounted(load)
</script>

<template>
  <section class="page">
    <div class="page-header">
      <h1>Дашборд</h1>
      <Button label="Обновить" outlined :loading="loading" @click="load" />
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="6rem" />
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 3" :key="n" width="100%" height="2.5rem" />
    </div>

    <template v-else-if="data !== null">
      <div class="dashboard-total">
        <span class="dashboard-total-label">Общий баланс в базовой валюте</span>
        <span class="dashboard-total-value">
          {{ formatMoney(data.total_base, data.base_currency) }}
        </span>
      </div>

      <div class="table-scroll">
        <DataTable :value="data.accounts" data-key="account_id" striped-rows>
          <Column field="name" header="Счёт" />
          <Column field="currency" header="Валюта" />
          <Column header="Баланс">
            <template #body="{ data: row }: { data: AccountBalanceDto }">
              {{ formatMoney(row.balance, row.currency) }}
            </template>
          </Column>
          <Column header="В базовой валюте">
            <template #body="{ data: row }: { data: AccountBalanceDto }">
              <strong>{{ formatMoney(row.balance_base, data?.base_currency ?? '') }}</strong>
            </template>
          </Column>
          <template #empty>Счетов пока нет.</template>
        </DataTable>
      </div>
    </template>
  </section>
</template>
