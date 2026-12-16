<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import Button from 'primevue/button'
import Checkbox from 'primevue/checkbox'
import Column from 'primevue/column'
import ConfirmDialog from 'primevue/confirmdialog'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import InputNumber from 'primevue/inputnumber'
import InputText from 'primevue/inputtext'
import Message from 'primevue/message'
import MultiSelect from 'primevue/multiselect'
import Select from 'primevue/select'
import Skeleton from 'primevue/skeleton'
import Tag from 'primevue/tag'
import Textarea from 'primevue/textarea'
import { useConfirm } from 'primevue/useconfirm'
import { useToast } from 'primevue/usetoast'
import {
  errorMessage,
  matchingConfig,
  receiptCommit,
  receiptDetail,
  receiptImage,
  receiptLink,
  receiptReocr,
  receiptsList,
  receiptReject,
  ruleAdd,
  ruleDelete,
  rulesList,
} from '../services/backend'
import type {
  CommitInput,
  CommitResultDto,
  NewRuleInput,
  ReceiptDetailDto,
  ReceiptDto,
  ReceiptItemDto,
  ReceiptStatus,
  RuleDto,
  RuleMatchType,
  SplitInput,
  TxnCandidateDto,
} from '../services/types'
import { useFinanceStore } from '../stores/finance'
import { formatMoney, todayString } from '../utils/format'
import { minorExponent } from '../utils/money'

type TagSeverity = 'secondary' | 'success' | 'info' | 'warn' | 'danger'
type StatusFilter = ReceiptStatus | ''
type CommitKind = CommitInput['kind']

interface SplitRow {
  key: number
  amount: number | null
  category_id: string | null
  receipt_item_id: string | null
}

interface CommitFormState {
  kind: CommitKind
  account_id: string | null
  to_account_id: string | null
  amount: number | null
  date: string
  merchant: string
  comment: string
  tag_ids: string[]
  category_id: string | null
  new_category_name: string
  split_enabled: boolean
  split_rows: SplitRow[]
  create_rule: boolean
  rule_pattern: string
  rule_match_type: RuleMatchType
}

interface RuleFormState {
  pattern: string
  match_type: RuleMatchType
  category_id: string | null
  account_id: string | null
  priority: number | null
  tag_ids: string[]
}

const finance = useFinanceStore()
const toast = useToast()
const confirm = useConfirm()

const receipts = ref<ReceiptDto[]>([])
const loading = ref(true)
const statusFilter = ref<StatusFilter>('')
const amountTolerance = ref(0.01)

const rules = ref<RuleDto[]>([])
const rulesLoading = ref(true)
const ruleSaving = ref(false)

const dialogVisible = ref(false)
const selectedReceipt = ref<ReceiptDto | null>(null)
const detail = ref<ReceiptDetailDto | null>(null)
const detailLoading = ref(false)
const imageData = ref<string | null>(null)
const imageLoading = ref(false)
const commitSaving = ref(false)
const linkingId = ref<string | null>(null)
const reprocessingId = ref<string | null>(null)
const commitForm = ref<CommitFormState>(emptyCommitForm())
const ruleForm = ref<RuleFormState>(emptyRuleForm())

const receiptStatusLabels: Record<ReceiptStatus, string> = {
  downloaded: 'Загружен',
  recognized: 'Распознаны',
  ocr_failed: 'Ошибка OCR',
  needs_review: 'Требуют проверки',
  new_item: 'Новые позиции',
  auto_committed: 'Авто-коммит',
  committed: 'Проведены',
  duplicate: 'Дубликаты',
  rejected: 'Отклонены',
  manual_entry: 'Ручной ввод',
}

const receiptStatusSeverity: Record<ReceiptStatus, TagSeverity> = {
  downloaded: 'secondary',
  recognized: 'info',
  ocr_failed: 'danger',
  needs_review: 'danger',
  new_item: 'warn',
  auto_committed: 'success',
  committed: 'success',
  duplicate: 'secondary',
  rejected: 'danger',
  manual_entry: 'info',
}

const ruleMatchLabels: Record<RuleMatchType, string> = {
  fuzzy: 'Нечёткий',
  regex: 'Регулярное выражение',
  exact: 'Точный',
}

const reviewStatuses: ReceiptStatus[] = ['new_item', 'needs_review', 'recognized', 'ocr_failed']
const reprocessStatuses: ReceiptStatus[] = [
  'downloaded',
  'ocr_failed',
  'needs_review',
  'recognized',
]

const filterStatuses: ReceiptStatus[] = [
  'new_item',
  'needs_review',
  'recognized',
  'auto_committed',
  'committed',
  'duplicate',
  'rejected',
  'ocr_failed',
]

const statusFilterOptions: { value: StatusFilter; label: string }[] = [
  { value: '', label: 'Все' },
  ...filterStatuses.map((status) => ({ value: status, label: receiptStatusLabels[status] })),
]

const commitKindOptions: { value: CommitKind; label: string }[] = [
  { value: 'expense', label: 'Расход' },
  { value: 'income', label: 'Доход' },
  { value: 'transfer', label: 'Перевод' },
]

const matchTypeOptions = (Object.keys(ruleMatchLabels) as RuleMatchType[]).map((matchType) => ({
  value: matchType,
  label: ruleMatchLabels[matchType],
}))

const activeAccountOptions = computed(() =>
  finance.accounts
    .filter((account) => !account.is_archived)
    .map((account) => ({ value: account.id, label: `${account.name} (${account.currency})` })),
)

const tagOptions = computed(() => finance.tags.map((tag) => ({ value: tag.id, label: tag.name })))

const ruleCategoryOptions = computed(() =>
  finance.categories.map((category) => ({
    value: category.id,
    label: `${category.name} (${category.kind === 'income' ? 'доход' : 'расход'})`,
  })),
)

const isTransfer = computed(() => commitForm.value.kind === 'transfer')

const categoryOptions = computed(() => {
  const kind = commitForm.value.kind
  if (kind === 'transfer') {
    return []
  }
  return finance.categories
    .filter((category) => category.kind === kind)
    .map((category) => ({ value: category.id, label: category.name }))
})

const receiptPositionOptions = computed(() =>
  (detail.value?.items ?? []).map((item) => ({
    value: item.id,
    label: item.name_raw ?? item.name_normalized ?? 'Позиция без названия',
  })),
)

const commitCurrency = computed(() => detail.value?.receipt.currency ?? 'RUB')

const amountFractionDigits = computed(() => minorExponent(commitCurrency.value))

const effectiveTotal = computed<number | null>(
  () => commitForm.value.amount ?? detail.value?.receipt.total ?? null,
)

const splitSum = computed(() =>
  commitForm.value.split_rows.reduce((sum, row) => sum + (row.amount ?? 0), 0),
)

// Допуск сплита: matching.amount_tolerance × кол-во строк (как в core).
const splitTolerance = computed(() => amountTolerance.value * commitForm.value.split_rows.length)

const splitDiff = computed<number | null>(() => {
  const total = effectiveTotal.value
  return total === null ? null : splitSum.value - total
})

const splitBalanced = computed(() => {
  if (!commitForm.value.split_enabled) {
    return true
  }
  if (commitForm.value.split_rows.length === 0) {
    return false
  }
  const total = effectiveTotal.value
  if (total === null) {
    return false
  }
  return Math.abs(splitSum.value - total) <= splitTolerance.value + 1e-9
})

let splitRowKey = 0

watch(
  () => commitForm.value.kind,
  (kind) => {
    if (kind === 'transfer') {
      commitForm.value.split_enabled = false
      commitForm.value.create_rule = false
      commitForm.value.category_id = null
      commitForm.value.new_category_name = ''
      return
    }
    const category = finance.categories.find((item) => item.id === commitForm.value.category_id)
    if (category !== undefined && category.kind !== kind) {
      commitForm.value.category_id = null
    }
  },
)

watch(
  () => commitForm.value.split_enabled,
  (enabled) => {
    if (enabled && commitForm.value.split_rows.length === 0) {
      addSplitRow()
    }
  },
)

function emptyCommitForm(): CommitFormState {
  return {
    kind: 'expense',
    account_id: null,
    to_account_id: null,
    amount: null,
    date: todayString(),
    merchant: '',
    comment: '',
    tag_ids: [],
    category_id: null,
    new_category_name: '',
    split_enabled: false,
    split_rows: [],
    create_rule: false,
    rule_pattern: '',
    rule_match_type: 'fuzzy',
  }
}

function emptyRuleForm(): RuleFormState {
  return {
    pattern: '',
    match_type: 'fuzzy',
    category_id: null,
    account_id: null,
    priority: 10,
    tag_ids: [],
  }
}

function activeAccountId(id: string | null): string | null {
  if (id === null) {
    return null
  }
  const account = finance.accounts.find((item) => item.id === id)
  return account !== undefined && !account.is_archived ? account.id : null
}

function buildCommitForm(loaded: ReceiptDetailDto): CommitFormState {
  const receipt = loaded.receipt
  const merchant = receipt.merchant ?? ''
  const rule = loaded.suggested_rule
  const suggestedCategory = finance.categories.find(
    (category) => category.id === rule?.category_id && category.kind === 'expense',
  )
  return {
    ...emptyCommitForm(),
    account_id: activeAccountId(rule?.account_id ?? loaded.suggested_account_id),
    amount: receipt.total,
    date: receiptCommitDate(receipt),
    merchant,
    category_id: suggestedCategory?.id ?? null,
    tag_ids: rule?.tag_ids !== undefined ? [...rule.tag_ids] : [],
    rule_pattern: rule?.pattern ?? normalizeMerchant(merchant),
  }
}

function normalizeMerchant(value: string | null): string {
  if (value === null) {
    return ''
  }
  return value
    .toLowerCase()
    .replace(/[«»"'`]/g, ' ')
    .replace(/(?:^|\s)(?:ооо|оао|зао|пао|ао|ип)(?=\s|$)/g, ' ')
    .replace(/[.,]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

function showError(summary: string, cause: unknown): void {
  toast.add({ severity: 'error', summary, detail: errorMessage(cause), life: 5000 })
}

function showResultNotices(result: CommitResultDto): void {
  if (result.cloud_deleted) {
    toast.add({
      severity: 'info',
      summary: 'Облако очищено',
      detail: 'Файлы чека и батча удалены из облачного хранилища',
      life: 5000,
    })
  }
  for (const warning of result.warnings) {
    toast.add({ severity: 'info', summary: 'Предупреждение', detail: warning, life: 6000 })
  }
}

function receiptDisplayDate(receipt: ReceiptDto): string {
  const raw =
    receipt.purchased_at !== null && receipt.purchased_at.length >= 10
      ? receipt.purchased_at
      : receipt.created_at
  return raw.slice(0, 10)
}

function receiptDateTime(receipt: ReceiptDto): string {
  const raw = receipt.purchased_at ?? receipt.created_at
  if (raw.length >= 16) {
    return raw.slice(0, 16).replace('T', ' ')
  }
  return raw.slice(0, 10)
}

function receiptCommitDate(receipt: ReceiptDto): string {
  if (receipt.purchased_at !== null && receipt.purchased_at.length >= 10) {
    return receipt.purchased_at.slice(0, 10)
  }
  return todayString()
}

function formatPercent(value: number | null): string {
  if (value === null || !Number.isFinite(value)) {
    return '—'
  }
  return `${Math.round(value * 100)}%`
}

function qrSummary(receipt: ReceiptDto): string {
  const parts: string[] = []
  if (receipt.qr_fn !== null) {
    parts.push(`ФН ${receipt.qr_fn}`)
  }
  if (receipt.qr_i !== null) {
    parts.push(`ФД ${receipt.qr_i}`)
  }
  if (receipt.qr_fp !== null) {
    parts.push(`ФП ${receipt.qr_fp}`)
  }
  return parts.length === 0 ? '—' : parts.join(' · ')
}

function itemMoney(value: number | null): string {
  if (value === null) {
    return '—'
  }
  return formatMoney(value, detail.value?.receipt.currency ?? 'RUB')
}

function categoryLabel(id: string | null): string {
  if (id === null) {
    return '—'
  }
  return finance.categories.find((category) => category.id === id)?.name ?? id
}

function accountLabel(id: string | null): string {
  if (id === null) {
    return '—'
  }
  return finance.accounts.find((account) => account.id === id)?.name ?? id
}

function tagLabel(id: string): string {
  return finance.tags.find((tag) => tag.id === id)?.name ?? id
}

function canReview(status: ReceiptStatus): boolean {
  return reviewStatuses.includes(status)
}

function canReprocess(status: ReceiptStatus): boolean {
  return reprocessStatuses.includes(status)
}

function rejectMessage(receipt: ReceiptDto): string {
  const merchant = receipt.merchant ?? 'без продавца'
  return `Отклонить чек «${merchant}» от ${receiptDisplayDate(receipt)}?`
}

async function loadReceipts(): Promise<void> {
  loading.value = true
  try {
    receipts.value = await receiptsList(statusFilter.value === '' ? null : statusFilter.value)
  } catch (cause: unknown) {
    showError('Не удалось загрузить чеки', cause)
  } finally {
    loading.value = false
  }
}

async function reprocessReceipt(receipt: ReceiptDto): Promise<void> {
  reprocessingId.value = receipt.id
  try {
    const result = await receiptReocr(receipt.id)
    const outcome = result.report.outcomes[0]
    if (outcome === undefined) {
      showError('Распознавание чека', 'Сервер не вернул результат OCR')
    } else if (outcome.status === 'ocr_failed') {
      showError('Не удалось распознать чек', outcome.error ?? 'ошибка OCR')
    } else {
      toast.add({
        severity: outcome.status === 'recognized' ? 'success' : 'warn',
        summary: 'Чек распознан заново',
        detail:
          outcome.status === 'recognized'
            ? 'Статус: распознан'
            : 'Статус: требует проверки',
        life: 5000,
      })
    }
    await loadReceipts()
    if (dialogVisible.value && selectedReceipt.value?.id === receipt.id) {
      await loadDetail(receipt.id)
    }
  } catch (cause: unknown) {
    showError('Не удалось распознать чек заново', cause)
  } finally {
    reprocessingId.value = null
  }
}

async function loadRules(): Promise<void> {
  rulesLoading.value = true
  try {
    rules.value = await rulesList()
  } catch (cause: unknown) {
    showError('Не удалось загрузить правила матчинга', cause)
  } finally {
    rulesLoading.value = false
  }
}

function openReceipt(receipt: ReceiptDto): void {
  selectedReceipt.value = receipt
  detail.value = null
  imageData.value = null
  commitForm.value = emptyCommitForm()
  detailLoading.value = true
  imageLoading.value = true
  dialogVisible.value = true
  void loadDetail(receipt.id)
  void loadImage(receipt.id)
}

async function loadDetail(id: string): Promise<void> {
  try {
    const loaded = await receiptDetail(id)
    if (selectedReceipt.value?.id !== id) {
      return
    }
    detail.value = loaded
    commitForm.value = buildCommitForm(loaded)
  } catch (cause: unknown) {
    if (selectedReceipt.value?.id === id) {
      showError('Не удалось загрузить чек', cause)
      dialogVisible.value = false
    }
  } finally {
    if (selectedReceipt.value?.id === id) {
      detailLoading.value = false
    }
  }
}

async function loadImage(id: string): Promise<void> {
  try {
    const image = await receiptImage(id)
    if (selectedReceipt.value?.id === id) {
      imageData.value = image
    }
  } catch (cause: unknown) {
    if (selectedReceipt.value?.id === id) {
      imageData.value = null
      showError('Не удалось загрузить фото чека', cause)
    }
  } finally {
    if (selectedReceipt.value?.id === id) {
      imageLoading.value = false
    }
  }
}

function onDialogHide(): void {
  if (dialogVisible.value) {
    return
  }
  detail.value = null
  imageData.value = null
  selectedReceipt.value = null
}

function addSplitRow(): void {
  const total = effectiveTotal.value
  const assigned = commitForm.value.split_rows.reduce((sum, row) => sum + (row.amount ?? 0), 0)
  const remaining = total === null ? null : Math.max(0, total - assigned)
  splitRowKey += 1
  commitForm.value.split_rows.push({
    key: splitRowKey,
    amount: remaining,
    category_id: commitForm.value.category_id,
    receipt_item_id: null,
  })
}

function removeSplitRow(key: number): void {
  commitForm.value.split_rows = commitForm.value.split_rows.filter((row) => row.key !== key)
}

async function linkCandidate(candidate: TxnCandidateDto): Promise<void> {
  const current = detail.value
  if (current === null) {
    return
  }
  linkingId.value = candidate.id
  try {
    const result = await receiptLink(current.receipt.id, candidate.id)
    dialogVisible.value = false
    await loadReceipts()
    toast.add({ severity: 'success', summary: 'Чек связан с операцией', life: 3000 })
    showResultNotices(result)
    try {
      await finance.loadAccounts()
    } catch (cause: unknown) {
      showError('Не удалось обновить счета', cause)
    }
  } catch (cause: unknown) {
    showError('Не удалось связать чек с операцией', cause)
  } finally {
    linkingId.value = null
  }
}

async function submitCommit(): Promise<void> {
  const current = detail.value
  if (current === null) {
    return
  }
  const form = commitForm.value
  const receipt = current.receipt
  const amount = form.amount

  if (form.kind === 'transfer') {
    if (
      form.account_id === null ||
      form.to_account_id === null ||
      form.account_id === form.to_account_id
    ) {
      showError('Проверьте поля', 'Выберите разные счета для перевода')
      return
    }
    if (amount === null || !Number.isFinite(amount) || amount <= 0) {
      showError('Проверьте поля', 'Укажите положительную сумму перевода')
      return
    }
  } else if (form.account_id === null) {
    showError('Проверьте поля', 'Выберите счёт для расхода или дохода')
    return
  }

  if (form.kind !== 'transfer') {
    const total = amount ?? receipt.total
    if (total === null || !Number.isFinite(total) || total <= 0) {
      showError(
        'Проверьте поля',
        receipt.status === 'ocr_failed'
          ? 'Для чека с ошибкой OCR сумма обязательна'
          : 'Укажите положительную сумму',
      )
      return
    }
  }

  if (form.date.length === 0) {
    showError('Проверьте поля', 'Укажите дату операции')
    return
  }

  if (form.kind !== 'transfer' && form.split_enabled) {
    if (form.split_rows.length === 0) {
      showError('Проверьте сплит', 'Добавьте хотя бы одну строку сплита')
      return
    }
    const invalidRow = form.split_rows.some(
      (row) => row.amount === null || !Number.isFinite(row.amount) || row.amount <= 0,
    )
    if (invalidRow) {
      showError('Проверьте сплит', 'У каждой строки должна быть положительная сумма')
      return
    }
    if (!splitBalanced.value) {
      const diff = splitDiff.value
      const detailText =
        diff === null
          ? 'Не удалось определить итог чека'
          : `Сумма строк ${formatMoney(splitSum.value, commitCurrency.value)} ≠ итог ${formatMoney(
              effectiveTotal.value ?? 0,
              commitCurrency.value,
            )} (расхождение ${formatMoney(diff, commitCurrency.value)})`
      showError('Проверьте сплит', detailText)
      return
    }
  }

  const pattern = form.rule_pattern.trim()
  if (form.kind !== 'transfer' && form.create_rule && pattern.length === 0) {
    showError('Проверьте правило', 'Укажите шаблон правила')
    return
  }

  const newCategory = form.kind === 'transfer' ? '' : form.new_category_name.trim()
  const categoryId =
    form.kind === 'transfer' || newCategory.length > 0 ? null : form.category_id
  const merchant = form.merchant.trim()
  const comment = form.comment.trim()
  const splits: SplitInput[] =
    form.kind !== 'transfer' && form.split_enabled
      ? form.split_rows.map((row) => ({
          amount: row.amount ?? 0,
          category_id: row.category_id,
          new_category_name: null,
          comment: null,
          receipt_item_id: row.receipt_item_id,
        }))
      : []

  const input: CommitInput = {
    receipt_id: receipt.id,
    kind: form.kind,
    account_id: form.account_id,
    to_account_id: form.kind === 'transfer' ? form.to_account_id : null,
    category_id: categoryId,
    new_category_name: newCategory.length === 0 ? null : newCategory,
    date: form.date,
    payee_name: merchant.length === 0 ? null : merchant,
    comment: comment.length === 0 ? null : comment,
    tag_ids: form.tag_ids,
    splits,
    create_rule: form.kind !== 'transfer' && form.create_rule,
    rule_pattern: form.kind !== 'transfer' && form.create_rule ? pattern : null,
    rule_match_type: form.kind !== 'transfer' && form.create_rule ? form.rule_match_type : null,
    amount,
  }

  commitSaving.value = true
  try {
    const result = await receiptCommit(input)
    dialogVisible.value = false
    toast.add({ severity: 'success', summary: 'Чек проведён', life: 3000 })
    showResultNotices(result)
    await loadReceipts()
    try {
      await finance.loadAll()
    } catch (cause: unknown) {
      showError('Не удалось обновить справочники', cause)
    }
    if (result.rule_id !== null) {
      await loadRules()
    }
  } catch (cause: unknown) {
    showError('Не удалось провести чек', cause)
  } finally {
    commitSaving.value = false
  }
}

function askReject(receipt: ReceiptDto): void {
  confirm.require({
    header: 'Отклонение чека',
    message: rejectMessage(receipt),
    acceptLabel: 'Отклонить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        const result = await receiptReject(receipt.id)
        dialogVisible.value = false
        await loadReceipts()
        toast.add({ severity: 'success', summary: 'Чек отклонён', life: 3000 })
        showResultNotices(result)
      } catch (cause: unknown) {
        showError('Не удалось отклонить чек', cause)
      }
    },
  })
}

function askRejectSelected(): void {
  if (detail.value !== null) {
    askReject(detail.value.receipt)
  }
}

async function saveRule(): Promise<void> {
  const form = ruleForm.value
  const pattern = form.pattern.trim()
  const priority = form.priority
  if (pattern.length === 0) {
    showError('Проверьте правило', 'Укажите шаблон правила')
    return
  }
  if (priority === null || !Number.isFinite(priority)) {
    showError('Проверьте правило', 'Укажите приоритет числом')
    return
  }
  ruleSaving.value = true
  try {
    const input: NewRuleInput = {
      pattern,
      match_type: form.match_type,
      category_id: form.category_id,
      account_id: form.account_id,
      priority: Math.trunc(priority),
      tag_ids: form.tag_ids,
      created_from: null,
    }
    await ruleAdd(input)
    ruleForm.value = emptyRuleForm()
    await loadRules()
    toast.add({ severity: 'success', summary: 'Правило добавлено', life: 3000 })
  } catch (cause: unknown) {
    showError('Не удалось добавить правило', cause)
  } finally {
    ruleSaving.value = false
  }
}

function askDeleteRule(rule: RuleDto): void {
  confirm.require({
    header: 'Удаление правила',
    message: `Удалить правило «${rule.pattern}»?`,
    acceptLabel: 'Удалить',
    rejectLabel: 'Отмена',
    acceptProps: { severity: 'danger' },
    accept: async () => {
      try {
        await ruleDelete(rule.id)
        await loadRules()
        toast.add({ severity: 'success', summary: 'Правило удалено', life: 3000 })
      } catch (cause: unknown) {
        showError('Не удалось удалить правило', cause)
      }
    },
  })
}

onMounted(async () => {
  try {
    await finance.loadAll()
  } catch (cause: unknown) {
    showError('Не удалось загрузить справочники', cause)
  }
  try {
    const config = await matchingConfig()
    amountTolerance.value = config.amount_tolerance
  } catch {
    amountTolerance.value = 0.01
  }
  await Promise.all([loadReceipts(), loadRules()])
})
</script>

<template>
  <section class="page">
    <ConfirmDialog />

    <div class="page-header">
      <div>
        <h1>Чеки</h1>
        <p class="receipt-page-subtitle">
          Чеки приходят с Android-устройства и после OCR требуют решения: провести, связать с
          похожей операцией или отклонить.
        </p>
      </div>
      <div class="page-header-actions">
        <Button label="Обновить" :loading="loading" @click="loadReceipts" />
      </div>
    </div>

    <div class="filter-panel">
      <label class="form-field">
        <span>Статус</span>
        <Select
          v-model="statusFilter"
          :options="statusFilterOptions"
          option-label="label"
          option-value="value"
          @change="loadReceipts"
        />
      </label>
    </div>

    <div v-if="loading" class="page-skeleton">
      <Skeleton width="100%" height="2.5rem" />
      <Skeleton v-for="n in 6" :key="n" width="100%" height="2.5rem" />
    </div>

    <div v-else class="table-scroll">
      <DataTable
        :value="receipts"
        data-key="id"
        striped-rows
        paginator
        :rows="25"
        :rows-per-page-options="[25, 50, 100]"
      >
        <Column header="Дата">
          <template #body="{ data }: { data: ReceiptDto }">
            {{ receiptDisplayDate(data) }}
          </template>
        </Column>
        <Column header="Продавец">
          <template #body="{ data }: { data: ReceiptDto }">
            {{ data.merchant ?? 'Без продавца' }}
          </template>
        </Column>
        <Column header="Сумма">
          <template #body="{ data }: { data: ReceiptDto }">
            <span class="amount">
              {{
                data.total === null ? '—' : formatMoney(data.total, data.currency ?? 'RUB')
              }}
            </span>
          </template>
        </Column>
        <Column header="Уверенность">
          <template #body="{ data }: { data: ReceiptDto }">
            {{ formatPercent(data.confidence) }}
          </template>
        </Column>
        <Column header="Статус">
          <template #body="{ data }: { data: ReceiptDto }">
            <Tag
              :value="receiptStatusLabels[data.status]"
              :severity="receiptStatusSeverity[data.status]"
            />
          </template>
        </Column>
        <Column header="Батч / устройство">
          <template #body="{ data }: { data: ReceiptDto }">
            <span class="receipt-muted">
              {{ data.batch_id ?? '—' }} · {{ data.source_device ?? '—' }}
            </span>
          </template>
        </Column>
        <Column header="Действия">
          <template #body="{ data }: { data: ReceiptDto }">
            <div class="row-actions">
              <Button
                v-if="canReprocess(data.status)"
                text
                size="small"
                label="Распознать"
                :loading="reprocessingId === data.id"
                @click="reprocessReceipt(data)"
              />
              <Button
                v-if="canReview(data.status)"
                text
                size="small"
                label="Разобрать"
                @click="openReceipt(data)"
              />
              <Button
                v-if="canReview(data.status)"
                text
                size="small"
                severity="danger"
                label="Отклонить"
                @click="askReject(data)"
              />
            </div>
          </template>
        </Column>
        <template #empty>Чеков не найдено.</template>
      </DataTable>
    </div>

    <div class="receipt-card">
      <div>
        <h2>Правила матчинга</h2>
        <p class="receipt-muted">
          Правила применяются к будущим чекам: шаблон сравнивается с продавцом и подставляет
          категорию, счёт и теги.
        </p>
      </div>

      <div class="filter-panel">
        <label class="form-field">
          <span>Шаблон</span>
          <InputText v-model="ruleForm.pattern" placeholder="например, магнит" />
        </label>
        <label class="form-field">
          <span>Тип совпадения</span>
          <Select
            v-model="ruleForm.match_type"
            :options="matchTypeOptions"
            option-label="label"
            option-value="value"
          />
        </label>
        <label class="form-field">
          <span>Категория</span>
          <Select
            v-model="ruleForm.category_id"
            :options="ruleCategoryOptions"
            option-label="label"
            option-value="value"
            placeholder="Без категории"
            show-clear
            filter
          />
        </label>
        <label class="form-field">
          <span>Счёт</span>
          <Select
            v-model="ruleForm.account_id"
            :options="activeAccountOptions"
            option-label="label"
            option-value="value"
            placeholder="Без счёта"
            show-clear
          />
        </label>
        <label class="form-field">
          <span>Приоритет</span>
          <InputNumber v-model="ruleForm.priority" :min="1" :max="1000" show-buttons />
        </label>
        <label class="form-field">
          <span>Теги</span>
          <MultiSelect
            v-model="ruleForm.tag_ids"
            :options="tagOptions"
            option-label="label"
            option-value="value"
            placeholder="Без тегов"
            display="chip"
          />
        </label>
        <div class="filter-actions">
          <Button label="Добавить правило" :loading="ruleSaving" @click="saveRule" />
        </div>
      </div>

      <div v-if="rulesLoading" class="page-skeleton">
        <Skeleton width="100%" height="2.5rem" />
        <Skeleton v-for="n in 3" :key="n" width="100%" height="2.5rem" />
      </div>

      <div v-else class="table-scroll">
        <DataTable :value="rules" data-key="id" striped-rows>
          <Column field="pattern" header="Шаблон" />
          <Column header="Тип">
            <template #body="{ data }: { data: RuleDto }">
              {{ ruleMatchLabels[data.match_type] }}
            </template>
          </Column>
          <Column header="Категория">
            <template #body="{ data }: { data: RuleDto }">
              {{ categoryLabel(data.category_id) }}
            </template>
          </Column>
          <Column header="Счёт">
            <template #body="{ data }: { data: RuleDto }">
              {{ accountLabel(data.account_id) }}
            </template>
          </Column>
          <Column field="priority" header="Приоритет" />
          <Column header="Теги">
            <template #body="{ data }: { data: RuleDto }">
              <span class="tag-cell">
                <Tag v-for="tagId in data.tag_ids" :key="tagId" :value="tagLabel(tagId)" />
              </span>
            </template>
          </Column>
          <Column header="Действия">
            <template #body="{ data }: { data: RuleDto }">
              <Button
                text
                size="small"
                severity="danger"
                label="Удалить"
                @click="askDeleteRule(data)"
              />
            </template>
          </Column>
          <template #empty>Правил пока нет.</template>
        </DataTable>
      </div>
    </div>

    <Dialog
      v-model:visible="dialogVisible"
      header="Новая позиция"
      modal
      class="receipt-dialog"
      :style="{ width: 'min(64rem, calc(100vw - 2rem))' }"
      @hide="onDialogHide"
    >
      <div v-if="detailLoading || selectedReceipt === null" class="page-skeleton">
        <Skeleton width="100%" height="2rem" />
        <Skeleton width="100%" height="14rem" />
        <Skeleton width="100%" height="2.5rem" />
      </div>

      <div v-else-if="detail !== null" class="receipt-wizard">
        <div class="receipt-preview">
          <div v-if="imageLoading" class="receipt-photo-placeholder">
            <Skeleton width="100%" height="18rem" />
          </div>
          <img
            v-else-if="imageData !== null && imageData.length > 0"
            :src="imageData"
            alt="Фото чека"
            class="receipt-photo"
          />
          <div v-else class="receipt-photo-placeholder">
            <svg
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              aria-hidden="true"
            >
              <rect x="3" y="4" width="18" height="16" rx="2" />
              <circle cx="9" cy="10" r="1.5" />
              <path d="M21 16l-5-5-4 4-2-2-4 4" />
            </svg>
            <span>Фото недоступно</span>
            <span class="receipt-muted">Скан чека не найден на устройстве</span>
          </div>
        </div>

        <div class="receipt-main">
          <section class="receipt-section">
            <h3>Распознанные данные</h3>
            <dl class="receipt-meta">
              <div>
                <dt>Продавец</dt>
                <dd>{{ detail.receipt.merchant ?? 'Без продавца' }}</dd>
              </div>
              <div>
                <dt>Дата и время</dt>
                <dd>{{ receiptDateTime(detail.receipt) }}</dd>
              </div>
              <div>
                <dt>Итог</dt>
                <dd>
                  {{
                    detail.receipt.total === null
                      ? '—'
                      : formatMoney(
                          detail.receipt.total,
                          detail.receipt.currency ?? 'RUB',
                        )
                  }}
                </dd>
              </div>
              <div>
                <dt>ИНН</dt>
                <dd>{{ detail.receipt.inn ?? '—' }}</dd>
              </div>
              <div>
                <dt>QR ФНС</dt>
                <dd>{{ qrSummary(detail.receipt) }}</dd>
              </div>
              <div>
                <dt>Уверенность OCR</dt>
                <dd>{{ formatPercent(detail.receipt.confidence) }}</dd>
              </div>
              <div v-if="detail.ocr !== null && detail.ocr.engine !== null">
                <dt>Движок OCR</dt>
                <dd>{{ detail.ocr.engine === 'ai' ? 'AI-модель' : 'Tesseract' }}</dd>
              </div>
            </dl>
            <div>
              <Tag
                :value="receiptStatusLabels[detail.receipt.status]"
                :severity="receiptStatusSeverity[detail.receipt.status]"
              />
              <Button
                v-if="canReprocess(detail.receipt.status)"
                text
                size="small"
                label="Распознать заново"
                :loading="reprocessingId === detail.receipt.id"
                @click="reprocessReceipt(detail.receipt)"
              />
            </div>
            <Message
              v-if="detail.receipt.error !== null && detail.receipt.error.length > 0"
              severity="warn"
              :closable="false"
            >
              {{ detail.receipt.error }}
            </Message>
            <Message v-if="detail.ocr?.ai_error" severity="warn" :closable="false">
              AI не сработал, использован Tesseract: {{ detail.ocr.ai_error }}
            </Message>
          </section>

          <section class="receipt-section">
            <h3>Позиции чека</h3>
            <div class="table-scroll">
              <DataTable :value="detail.items" data-key="id" size="small" striped-rows>
                <Column header="Название">
                  <template #body="{ data }: { data: ReceiptItemDto }">
                    {{ data.name_raw ?? data.name_normalized ?? '—' }}
                  </template>
                </Column>
                <Column header="Кол-во">
                  <template #body="{ data }: { data: ReceiptItemDto }">
                    {{ data.qty ?? '—' }}
                  </template>
                </Column>
                <Column header="Цена">
                  <template #body="{ data }: { data: ReceiptItemDto }">
                    {{ itemMoney(data.price) }}
                  </template>
                </Column>
                <Column header="Сумма">
                  <template #body="{ data }: { data: ReceiptItemDto }">
                    {{ itemMoney(data.sum) }}
                  </template>
                </Column>
                <Column header="Уверенность">
                  <template #body="{ data }: { data: ReceiptItemDto }">
                    {{ formatPercent(data.confidence) }}
                  </template>
                </Column>
                <Column header="Категория">
                  <template #body="{ data }: { data: ReceiptItemDto }">
                    {{ categoryLabel(data.category_id) }}
                  </template>
                </Column>
                <template #empty>Позиции не распознаны.</template>
              </DataTable>
            </div>
          </section>

          <section v-if="detail.candidates.length > 0" class="receipt-section">
            <h3>Похожие операции</h3>
            <div class="table-scroll">
              <DataTable :value="detail.candidates" data-key="id" size="small">
                <Column field="date" header="Дата" />
                <Column header="Сумма">
                  <template #body="{ data }: { data: TxnCandidateDto }">
                    {{ formatMoney(data.amount, data.currency) }}
                  </template>
                </Column>
                <Column header="Продавец">
                  <template #body="{ data }: { data: TxnCandidateDto }">
                    {{ data.payee_name ?? '—' }}
                  </template>
                </Column>
                <Column header="Совпадение">
                  <template #body="{ data }: { data: TxnCandidateDto }">
                    {{ formatPercent(data.similarity) }}
                  </template>
                </Column>
                <Column header="">
                  <template #body="{ data }: { data: TxnCandidateDto }">
                    <Button
                      size="small"
                      label="Связать"
                      :loading="linkingId === data.id"
                      @click="linkCandidate(data)"
                    />
                  </template>
                </Column>
              </DataTable>
            </div>
          </section>

          <section class="receipt-section">
            <h3>Проведение</h3>
            <div class="form-grid">
              <label class="form-field">
                <span>Тип</span>
                <Select
                  v-model="commitForm.kind"
                  :options="commitKindOptions"
                  option-label="label"
                  option-value="value"
                />
              </label>
              <label class="form-field">
                <span>{{ isTransfer ? 'Счёт-источник' : 'Счёт' }}</span>
                <Select
                  v-model="commitForm.account_id"
                  :options="activeAccountOptions"
                  option-label="label"
                  option-value="value"
                  placeholder="Выберите счёт"
                />
              </label>
              <label v-if="isTransfer" class="form-field">
                <span>Счёт-получатель</span>
                <Select
                  v-model="commitForm.to_account_id"
                  :options="activeAccountOptions"
                  option-label="label"
                  option-value="value"
                  placeholder="Выберите счёт"
                />
              </label>
              <label class="form-field">
                <span>
                  Сумма{{ detail.receipt.status === 'ocr_failed' ? ' (обязательно)' : '' }}
                </span>
                <InputNumber
                  v-model="commitForm.amount"
                  mode="decimal"
                  :min-fraction-digits="amountFractionDigits"
                  :max-fraction-digits="amountFractionDigits"
                  :min="0"
                />
              </label>
              <label class="form-field">
                <span>Дата</span>
                <InputText v-model="commitForm.date" type="date" />
              </label>
              <label class="form-field">
                <span>Продавец</span>
                <InputText v-model="commitForm.merchant" placeholder="Без продавца" />
              </label>
              <label class="form-field">
                <span>Теги</span>
                <MultiSelect
                  v-model="commitForm.tag_ids"
                  :options="tagOptions"
                  option-label="label"
                  option-value="value"
                  placeholder="Без тегов"
                  display="chip"
                />
              </label>
              <label v-if="!isTransfer && !commitForm.split_enabled" class="form-field">
                <span>Категория</span>
                <Select
                  v-model="commitForm.category_id"
                  :options="categoryOptions"
                  option-label="label"
                  option-value="value"
                  placeholder="Без категории"
                  show-clear
                  filter
                />
              </label>
              <label v-if="!isTransfer" class="form-field">
                <span>Новая категория</span>
                <InputText
                  v-model="commitForm.new_category_name"
                  placeholder="Если задана, категория игнорируется"
                />
              </label>
              <label class="form-field form-field-wide">
                <span>Комментарий</span>
                <Textarea v-model="commitForm.comment" rows="2" auto-resize />
              </label>
            </div>

            <label v-if="!isTransfer" class="receipt-check">
              <Checkbox v-model="commitForm.split_enabled" binary />
              <span>Сплит по позициям</span>
            </label>

            <div
              v-if="!isTransfer && commitForm.split_enabled"
              class="receipt-split form-field-wide"
            >
              <div class="receipt-split-header">
                <span class="receipt-muted">
                  Каждая строка станет отдельной операцией; категория берётся из строки.
                </span>
                <Button size="small" outlined label="Добавить строку" @click="addSplitRow" />
              </div>
              <div class="table-scroll">
                <DataTable :value="commitForm.split_rows" data-key="key" size="small">
                  <Column header="Сумма">
                    <template #body="{ data }: { data: SplitRow }">
                      <InputNumber
                        v-model="data.amount"
                        mode="decimal"
                        :min-fraction-digits="amountFractionDigits"
                        :max-fraction-digits="amountFractionDigits"
                        :min="0"
                      />
                    </template>
                  </Column>
                  <Column header="Категория">
                    <template #body="{ data }: { data: SplitRow }">
                      <Select
                        v-model="data.category_id"
                        :options="categoryOptions"
                        option-label="label"
                        option-value="value"
                        placeholder="Без категории"
                        show-clear
                      />
                    </template>
                  </Column>
                  <Column header="Позиция чека">
                    <template #body="{ data }: { data: SplitRow }">
                      <Select
                        v-model="data.receipt_item_id"
                        :options="receiptPositionOptions"
                        option-label="label"
                        option-value="value"
                        placeholder="Без позиции"
                        show-clear
                      />
                    </template>
                  </Column>
                  <Column header="">
                    <template #body="{ data }: { data: SplitRow }">
                      <Button
                        text
                        size="small"
                        severity="danger"
                        label="Удалить"
                        @click="removeSplitRow(data.key)"
                      />
                    </template>
                  </Column>
                  <template #empty>Добавьте хотя бы одну строку.</template>
                </DataTable>
              </div>
              <p
                class="receipt-balance"
                :class="splitBalanced ? 'receipt-balance-ok' : 'receipt-balance-error'"
              >
                <span>Сумма строк: {{ formatMoney(splitSum, commitCurrency) }}</span>
                <span v-if="effectiveTotal !== null">
                  Итог: {{ formatMoney(effectiveTotal, commitCurrency) }}
                </span>
                <span v-if="splitDiff !== null">
                  Расхождение: {{ formatMoney(splitDiff, commitCurrency) }}
                </span>
                <span v-if="!splitBalanced">
                  — суммы не совпадают, проведение заблокировано.
                </span>
              </p>
            </div>

            <div v-if="!isTransfer" class="receipt-rule-block">
              <label class="receipt-check">
                <Checkbox v-model="commitForm.create_rule" binary />
                <span>Создать правило</span>
              </label>
              <div v-if="commitForm.create_rule" class="form-grid">
                <label class="form-field">
                  <span>Шаблон</span>
                  <InputText v-model="commitForm.rule_pattern" placeholder="например, магнит" />
                </label>
                <label class="form-field">
                  <span>Тип совпадения</span>
                  <Select
                    v-model="commitForm.rule_match_type"
                    :options="matchTypeOptions"
                    option-label="label"
                    option-value="value"
                  />
                </label>
              </div>
            </div>
          </section>
        </div>
      </div>

      <template #footer>
        <Button
          label="Отмена"
          outlined
          :disabled="commitSaving"
          @click="dialogVisible = false"
        />
        <Button
          label="Отклонить"
          outlined
          severity="danger"
          :disabled="commitSaving || detail === null"
          @click="askRejectSelected"
        />
        <Button
          label="Провести"
          :loading="commitSaving"
          :disabled="detail === null || (commitForm.split_enabled && !splitBalanced)"
          @click="submitCommit"
        />
      </template>
    </Dialog>
  </section>
</template>

<style scoped>
.receipt-page-subtitle {
  margin: 0.25rem 0 0;
  max-width: 60rem;
  color: var(--p-text-muted-color);
  font-size: 0.875rem;
}

.receipt-card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding: 1rem;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
}

.receipt-card h2 {
  margin: 0;
  font-size: 1.125rem;
}

.receipt-card p {
  margin: 0.25rem 0 0;
}

.receipt-muted {
  color: var(--p-text-muted-color);
  font-size: 0.75rem;
}

.receipt-wizard {
  display: grid;
  grid-template-columns: minmax(0, 0.85fr) minmax(0, 1.15fr);
  gap: 1.25rem;
  align-items: start;
}

.receipt-preview {
  position: sticky;
  top: 1rem;
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
}

.receipt-photo {
  width: 100%;
  max-height: 32rem;
  object-fit: contain;
  border: 1px solid var(--p-content-border-color);
  border-radius: 0.75rem;
  background: var(--p-content-hover-background);
}

.receipt-photo-placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  min-height: 14rem;
  padding: 1rem;
  border: 1px dashed var(--p-content-border-color);
  border-radius: 0.75rem;
  color: var(--p-text-muted-color);
  text-align: center;
}

.receipt-photo-placeholder svg {
  width: 3rem;
  height: 3rem;
}

.receipt-main {
  display: flex;
  flex-direction: column;
  gap: 1.25rem;
  min-width: 0;
}

.receipt-section {
  display: flex;
  flex-direction: column;
  gap: 0.625rem;
}

.receipt-section h3 {
  margin: 0;
  font-size: 1rem;
}

.receipt-meta {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
  gap: 0.5rem 0.875rem;
  margin: 0;
}

.receipt-meta > div {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  min-width: 0;
}

.receipt-meta dt {
  color: var(--p-text-muted-color);
  font-size: 0.75rem;
}

.receipt-meta dd {
  margin: 0;
  font-size: 0.875rem;
  overflow-wrap: anywhere;
}

.receipt-check {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.875rem;
}

.receipt-split {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.receipt-split-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
}

.receipt-balance {
  display: flex;
  flex-wrap: wrap;
  gap: 0.25rem 0.75rem;
  margin: 0;
  font-size: 0.875rem;
}

.receipt-balance-ok {
  color: var(--p-green-600, #16a34a);
}

.receipt-balance-error {
  color: var(--p-red-600, #dc2626);
}

.receipt-rule-block {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--p-content-border-color);
}

@media (max-width: 900px) {
  .receipt-wizard {
    grid-template-columns: minmax(0, 1fr);
  }

  .receipt-preview {
    position: static;
  }
}
</style>
