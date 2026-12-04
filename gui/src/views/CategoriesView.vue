<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import Button from 'primevue/button'
import Checkbox from 'primevue/checkbox'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import InputText from 'primevue/inputtext'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import { categoryAdd, categoryDelete, categoryUpdate, errorMessage } from '../services/backend'
import type { CategoryDto, CategoryKind } from '../services/types'
import { useFinanceStore } from '../stores/finance'
import { categoryKindLabels } from '../utils/format'

interface CategoryRow extends CategoryDto {
  depth: number
  parent_name: string | null
}

const finance = useFinanceStore()
const toast = useToast()
const confirm = useConfirm()

const loading = ref(true)
const kindFilter = ref<CategoryKind | null>(null)
const dialogVisible = ref(false)
const saving = ref(false)
const editingId = ref<string | null>(null)

const form = ref({
  name: '',
  kind: 'expense' as CategoryKind,
  parent_id: null as string | null,
  colorEnabled: false,
  colorValue: '#f97316',
})

const kindFilterOptions = [
  { value: null, label: 'Все типы' },
  { value: 'income', label: categoryKindLabels.income },
  { value: 'expense', label: categoryKindLabels.expense },
]

const kindOptions = (Object.keys(categoryKindLabels) as CategoryKind[]).map((kind) => ({
  value: kind,
  label: categoryKindLabels[kind],
}))

const parentOptions = computed(() => {
  const excluded = new Set<string>()
  if (editingId.value !== null) {
    excluded.add(editingId.value)
    let grew = true
    while (grew) {
      grew = false
      for (const category of finance.categories) {
        if (
          category.parent_id !== null &&
          excluded.has(category.parent_id) &&
          !excluded.has(category.id)
        ) {
          excluded.add(category.id)
          grew = true
        }
      }
    }
  }
  return finance.categories
    .filter((category) => category.kind === form.value.kind && !excluded.has(category.id))
    .map((category) => ({ value: category.id, label: category.name }))
})

const rows = computed<CategoryRow[]>(() => {
  const source =
    kindFilter.value === null
      ? finance.categories
      : finance.categories.filter((category) => category.kind === kindFilter.value)
  const nameById = new Map(finance.categories.map((category) => [category.id, category.name]))
  const result: CategoryRow[] = []
  function walk(parentId: string | null, depth: number): void {
    const children = source
      .filter((category) => category.parent_id === parentId)
      .sort((a, b) => a.name.localeCompare(b.name, 'ru'))
    for (const category of children) {
      result.push({
        ...category,
        depth,
        parent_name: category.parent_id === null ? null : nameById.get(category.parent_id) ?? null,
      })
      walk(category.id, depth + 1)
    }
  }
  const roots = source.filter(
    (category) =>
      category.parent_id === null || !source.some((item) => item.id === category.parent_id),
  )
  for (const root of roots.sort(
    (a, b) => a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name, 'ru'),
  )) {
    result.push({
      ...root,
      depth: 0,
      parent_name: root.parent_id === null ? null : nameById.get(root.parent_id) ?? null,
    })
    walk(root.id, 1)
  }
  return result
})

watch(
  () => form.value.kind,
  () => {
    const stillValid = parentOptions.value.some((option) => option.value === form.value.parent_id)
    if (!stillValid) {
      form.value.parent_id = null
    }
  },
)

function showError(detail: string): void {
  toast.add({ severity: 'error', summary: 'Ошибка', detail, life: 5000 })
}

async function reload(): Promise<void> {
  try {
    await finance.loadCategories()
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
  form.value = {
    name: '',
    kind: kindFilter.value ?? 'expense',
    parent_id: null,
    colorEnabled: false,
    colorValue: '#f97316',
  }
  dialogVisible.value = true
}

function openEdit(category: CategoryDto): void {
  editingId.value = category.id
  form.value = {
    name: category.name,
    kind: category.kind,
    parent_id: category.parent_id,
    colorEnabled: category.color !== null,
    colorValue: category.color ?? '#f97316',
  }
  dialogVisible.value = true
}

async function save(): Promise<void> {
  const name = form.value.name.trim()
  if (name.length === 0) {
    showError('Введите название категории')
    return
  }
  saving.value = true
  try {
    const input = {
      name,
      kind: form.value.kind,
      parent_id: form.value.parent_id,
      color: form.value.colorEnabled ? form.value.colorValue : null,
    }
    if (editingId.value === null) {
      await categoryAdd(input)
    } else {
      await categoryUpdate({ ...input, id: editingId.value })
    }
    dialogVisible.value = false
    await reload()
    toast.add({ severity: 'success', summary: 'Категория сохранена', life: 3000 })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    saving.value = false
  }
}

function confirmDelete(category: CategoryDto): void {
  confirm.require({
    header: 'Удаление категории',
    message: `Удалить категорию «${category.name}»?`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await categoryDelete(category.id)
        await reload()
        toast.add({ severity: 'success', summary: 'Категория удалена', life: 3000 })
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
      <h1>Категории</h1>
      <div class="page-header-actions">
        <Select
          v-model="kindFilter"
          :options="kindFilterOptions"
          option-label="label"
          option-value="value"
          class="kind-filter"
          aria-label="Фильтр по типу"
        />
        <Button label="Добавить категорию" @click="openAdd" />
      </div>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 4" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable :value="rows" data-key="id" striped-rows>
        <Column header="Название">
          <template #body="{ data }: { data: CategoryRow }">
            <span class="category-name" :style="{ paddingLeft: `${data.depth * 1.25}rem` }">
              <span
                v-if="data.color !== null"
                class="color-swatch"
                :style="{ background: data.color }"
                aria-hidden="true"
              />
              {{ data.name }}
            </span>
          </template>
        </Column>
        <Column header="Тип">
          <template #body="{ data }: { data: CategoryRow }">
            {{ categoryKindLabels[data.kind] }}
          </template>
        </Column>
        <Column field="parent_name" header="Родитель">
          <template #body="{ data }: { data: CategoryRow }">
            {{ data.parent_name ?? '—' }}
          </template>
        </Column>
        <Column header="Действия">
          <template #body="{ data }: { data: CategoryRow }">
            <div class="row-actions">
              <Button text size="small" label="Изменить" @click="openEdit(data)" />
              <Button
                text
                size="small"
                severity="danger"
                label="Удалить"
                @click="confirmDelete(data)"
              />
            </div>
          </template>
        </Column>
        <template #empty>Категорий пока нет.</template>
      </DataTable>
    </div>

    <Dialog
      v-model:visible="dialogVisible"
      :header="editingId === null ? 'Новая категория' : 'Изменить категорию'"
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
          <span>Родительская категория</span>
          <Select
            v-model="form.parent_id"
            :options="parentOptions"
            option-label="label"
            option-value="value"
            placeholder="Нет (корневая)"
            show-clear
          />
        </label>
        <div class="form-field">
          <span>Цвет</span>
          <div class="color-field">
            <Checkbox v-model="form.colorEnabled" :binary="true" input-id="category-color" />
            <label for="category-color">Задать цвет</label>
            <input
              v-model="form.colorValue"
              type="color"
              class="color-input"
              :disabled="!form.colorEnabled"
              aria-label="Цвет категории"
            />
          </div>
        </div>
      </div>
      <template #footer>
        <Button label="Отмена" outlined :disabled="saving" @click="dialogVisible = false" />
        <Button label="Сохранить" :loading="saving" @click="save" />
      </template>
    </Dialog>
  </section>
</template>
