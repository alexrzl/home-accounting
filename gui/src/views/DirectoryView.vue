<script setup lang="ts">
import { onMounted, ref } from 'vue'
import Button from 'primevue/button'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import InputText from 'primevue/inputtext'
import Skeleton from 'primevue/skeleton'
import Tab from 'primevue/tab'
import TabList from 'primevue/tablist'
import TabPanel from 'primevue/tabpanel'
import TabPanels from 'primevue/tabpanels'
import Tabs from 'primevue/tabs'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import {
  errorMessage,
  payeeAdd,
  payeeDelete,
  payeeUpdate,
  tagAdd,
  tagDelete,
  tagUpdate,
} from '../services/backend'
import type { PayeeDto, TagDto } from '../services/types'
import { useFinanceStore } from '../stores/finance'

const finance = useFinanceStore()
const toast = useToast()
const confirm = useConfirm()

const loading = ref(true)
const newTagName = ref('')
const addingTag = ref(false)

const tagDialogVisible = ref(false)
const savingTag = ref(false)
const editingTagId = ref<string | null>(null)
const tagForm = ref({ name: '' })

const payeeDialogVisible = ref(false)
const savingPayee = ref(false)
const editingPayeeId = ref<string | null>(null)
const payeeForm = ref({ name: '', inn: '' })

function showError(detail: string): void {
  toast.add({ severity: 'error', summary: 'Ошибка', detail, life: 5000 })
}

async function reload(): Promise<void> {
  try {
    await Promise.all([finance.loadTags(), finance.loadPayees()])
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  }
}

onMounted(async () => {
  loading.value = true
  await reload()
  loading.value = false
})

async function addTag(): Promise<void> {
  const name = newTagName.value.trim()
  if (name.length === 0) {
    showError('Введите название тега')
    return
  }
  addingTag.value = true
  try {
    await tagAdd(name)
    newTagName.value = ''
    await finance.loadTags()
    toast.add({ severity: 'success', summary: 'Тег добавлен', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    addingTag.value = false
  }
}

function openTagEdit(tag: TagDto): void {
  editingTagId.value = tag.id
  tagForm.value = { name: tag.name }
  tagDialogVisible.value = true
}

async function saveTag(): Promise<void> {
  const name = tagForm.value.name.trim()
  if (editingTagId.value === null || name.length === 0) {
    showError('Введите название тега')
    return
  }
  savingTag.value = true
  try {
    await tagUpdate(editingTagId.value, name)
    tagDialogVisible.value = false
    await finance.loadTags()
    toast.add({ severity: 'success', summary: 'Тег переименован', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    savingTag.value = false
  }
}

function confirmDeleteTag(tag: TagDto): void {
  confirm.require({
    header: 'Удаление тега',
    message: `Удалить тег «${tag.name}»? Он будет снят со всех операций.`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await tagDelete(tag.id)
        await finance.loadTags()
        toast.add({ severity: 'success', summary: 'Тег удалён', life: 3000 })
      } catch (cause: unknown) {
        showError(errorMessage(cause))
      }
    },
  })
}

function openPayeeAdd(): void {
  editingPayeeId.value = null
  payeeForm.value = { name: '', inn: '' }
  payeeDialogVisible.value = true
}

function openPayeeEdit(payee: PayeeDto): void {
  editingPayeeId.value = payee.id
  payeeForm.value = { name: payee.name, inn: payee.inn ?? '' }
  payeeDialogVisible.value = true
}

async function savePayee(): Promise<void> {
  const name = payeeForm.value.name.trim()
  if (name.length === 0) {
    showError('Введите название получателя')
    return
  }
  const inn = payeeForm.value.inn.trim()
  savingPayee.value = true
  try {
    const input = { name, inn: inn.length === 0 ? null : inn }
    if (editingPayeeId.value === null) {
      await payeeAdd(input)
    } else {
      await payeeUpdate({ ...input, id: editingPayeeId.value })
    }
    payeeDialogVisible.value = false
    await finance.loadPayees()
    toast.add({ severity: 'success', summary: 'Получатель сохранён', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    savingPayee.value = false
  }
}

function confirmDeletePayee(payee: PayeeDto): void {
  confirm.require({
    header: 'Удаление получателя',
    message: `Удалить получателя «${payee.name}»?`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await payeeDelete(payee.id)
        await finance.loadPayees()
        toast.add({ severity: 'success', summary: 'Получатель удалён', life: 3000 })
      } catch (cause: unknown) {
        showError(errorMessage(cause))
      }
    },
  })
}
</script>

<template>
  <section class="page">
    <ConfirmDialog />
    <div class="page-header">
      <h1>Справочники</h1>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 3" :key="n" width="100%" height="2.5rem" />
    </div>

    <Tabs v-else value="tags">
      <TabList>
        <Tab value="tags">Теги</Tab>
        <Tab value="payees">Получатели</Tab>
      </TabList>
      <TabPanels>
        <TabPanel value="tags">
          <div class="inline-add">
            <InputText
              v-model="newTagName"
              placeholder="Новый тег"
              aria-label="Название нового тега"
              @keyup.enter="addTag"
            />
            <Button label="Добавить" :loading="addingTag" @click="addTag" />
          </div>
          <div class="table-scroll">
            <DataTable :value="finance.tags" data-key="id" striped-rows>
              <Column field="name" header="Название" />
              <Column header="Действия">
                <template #body="{ data }: { data: TagDto }">
                  <div class="row-actions">
                    <Button text size="small" label="Изменить" @click="openTagEdit(data)" />
                    <Button
                      text
                      size="small"
                      severity="danger"
                      label="Удалить"
                      @click="confirmDeleteTag(data)"
                    />
                  </div>
                </template>
              </Column>
              <template #empty>Тегов пока нет.</template>
            </DataTable>
          </div>
        </TabPanel>
        <TabPanel value="payees">
          <div class="inline-add">
            <Button label="Добавить получателя" @click="openPayeeAdd" />
          </div>
          <div class="table-scroll">
            <DataTable :value="finance.payees" data-key="id" striped-rows>
              <Column field="name" header="Название" />
              <Column field="name_normalized" header="Нормализованное имя" />
              <Column header="ИНН">
                <template #body="{ data }: { data: PayeeDto }">
                  {{ data.inn ?? '—' }}
                </template>
              </Column>
              <Column header="Действия">
                <template #body="{ data }: { data: PayeeDto }">
                  <div class="row-actions">
                    <Button text size="small" label="Изменить" @click="openPayeeEdit(data)" />
                    <Button
                      text
                      size="small"
                      severity="danger"
                      label="Удалить"
                      @click="confirmDeletePayee(data)"
                    />
                  </div>
                </template>
              </Column>
              <template #empty>Получателей пока нет.</template>
            </DataTable>
          </div>
        </TabPanel>
      </TabPanels>
    </Tabs>

    <Dialog
      v-model:visible="payeeDialogVisible"
      :header="editingPayeeId === null ? 'Новый получатель' : 'Изменить получателя'"
      modal
      class="form-dialog"
    >
      <div class="form-grid">
        <label class="form-field">
          <span>Название</span>
          <InputText v-model="payeeForm.name" autofocus />
        </label>
        <label class="form-field">
          <span>ИНН (необязательно)</span>
          <InputText v-model="payeeForm.inn" maxlength="12" />
        </label>
      </div>
      <template #footer>
        <Button
          label="Отмена"
          outlined
          :disabled="savingPayee"
          @click="payeeDialogVisible = false"
        />
        <Button label="Сохранить" :loading="savingPayee" @click="savePayee" />
      </template>
    </Dialog>

    <Dialog
      v-model:visible="tagDialogVisible"
      header="Переименовать тег"
      modal
      class="form-dialog"
    >
      <div class="form-grid">
        <label class="form-field form-field-wide">
          <span>Название</span>
          <InputText v-model="tagForm.name" autofocus @keyup.enter="saveTag" />
        </label>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="savingTag" @click="tagDialogVisible = false" />
        <Button label="Сохранить" :loading="savingTag" @click="saveTag" />
      </template>
    </Dialog>
  </section>
</template>
