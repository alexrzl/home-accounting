import { invoke } from '@tauri-apps/api/core'
import { mock } from './mock'

export { errorMessage } from './types'
import type {
  AccountAddInput,
  AccountDto,
  AccountUpdateInput,
  BalancesDto,
  BatchReport,
  BudgetInput,
  BudgetOverview,
  BudgetRow,
  CategoryAddInput,
  CategoryDto,
  CategoryUpdateInput,
  CloudAddInput,
  CloudConfigRow,
  CommitInput,
  CommitResultDto,
  DoctorReport,
  ImportBatchRow,
  ImportRunDto,
  MatchingConfig,
  NewRuleInput,
  NewTxn,
  OAuthTokensDto,
  OutboxReport,
  OcrRunDto,
  OcrAiSaveInput,
  OcrAiSettings,
  PairDto,
  PayeeAddInput,
  PayeeDto,
  PayeeUpdateInput,
  RateDto,
  RateSetInput,
  ReceiptDetailDto,
  ReceiptDto,
  ReportFilter,
  ReportSummary,
  RuleDto,
  TagDto,
  TransferInput,
  TxnDto,
  TxnFilter,
  TxnUpdateInput,
  UpdateInfo,
  UpdateSourceName,
} from './types'

export interface AppConfig {
  language: string
  theme: string
  base_currency: string
  first_run_done: boolean
}

export type ConfigKey = keyof AppConfig

const MOCK_STORAGE_KEY = 'finance.config'

const MOCK_DEFAULTS: Record<ConfigKey, string> = {
  language: 'ru',
  theme: 'light',
  base_currency: 'RUB',
  first_run_done: 'false',
}

export function isTauri(): boolean {
  return typeof window !== 'undefined' && window.__TAURI_INTERNALS__ !== undefined
}

function readMock(): Record<ConfigKey, string> {
  const raw = localStorage.getItem(MOCK_STORAGE_KEY)
  if (raw === null) {
    return { ...MOCK_DEFAULTS }
  }
  const parsed: unknown = JSON.parse(raw)
  const record = { ...MOCK_DEFAULTS }
  if (typeof parsed === 'object' && parsed !== null) {
    for (const key of Object.keys(MOCK_DEFAULTS) as ConfigKey[]) {
      const value = (parsed as Record<string, unknown>)[key]
      if (typeof value === 'string') {
        record[key] = value
      }
    }
  }
  return record
}

function writeMock(record: Record<ConfigKey, string>): void {
  localStorage.setItem(MOCK_STORAGE_KEY, JSON.stringify(record))
}

export async function getConfig(): Promise<AppConfig> {
  if (isTauri()) {
    return invoke<AppConfig>('get_config')
  }
  const record = readMock()
  return {
    language: record.language,
    theme: record.theme,
    base_currency: record.base_currency,
    first_run_done: record.first_run_done === 'true',
  }
}

export async function setConfig(key: ConfigKey, value: string): Promise<void> {
  if (isTauri()) {
    await invoke('set_config', { key, value })
    return
  }
  const record = readMock()
  record[key] = value
  writeMock(record)
}

export async function accountsList(): Promise<AccountDto[]> {
  return isTauri() ? invoke<AccountDto[]>('accounts_list', {}) : mock.accountsList()
}

export async function accountAdd(input: AccountAddInput): Promise<AccountDto> {
  return isTauri() ? invoke<AccountDto>('account_add', { input }) : mock.accountAdd(input)
}

export async function accountUpdate(input: AccountUpdateInput): Promise<void> {
  if (isTauri()) {
    await invoke('account_update', { input })
    return
  }
  mock.accountUpdate(input)
}

export async function categoriesList(): Promise<CategoryDto[]> {
  return isTauri() ? invoke<CategoryDto[]>('categories_list', {}) : mock.categoriesList()
}

export async function categoryAdd(input: CategoryAddInput): Promise<CategoryDto> {
  return isTauri() ? invoke<CategoryDto>('category_add', { input }) : mock.categoryAdd(input)
}

export async function categoryUpdate(input: CategoryUpdateInput): Promise<void> {
  if (isTauri()) {
    await invoke('category_update', { input })
    return
  }
  mock.categoryUpdate(input)
}

export async function categoryDelete(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('category_delete', { id })
    return
  }
  mock.categoryDelete(id)
}

export async function tagsList(): Promise<TagDto[]> {
  return isTauri() ? invoke<TagDto[]>('tags_list', {}) : mock.tagsList()
}

export async function tagAdd(name: string): Promise<TagDto> {
  return isTauri() ? invoke<TagDto>('tag_add', { name }) : mock.tagAdd(name)
}

export async function tagUpdate(id: string, name: string): Promise<TagDto> {
  return isTauri() ? invoke<TagDto>('tag_update', { id, name }) : mock.tagUpdate(id, name)
}

export async function tagDelete(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('tag_delete', { id })
    return
  }
  mock.tagDelete(id)
}

export async function payeesList(): Promise<PayeeDto[]> {
  return isTauri() ? invoke<PayeeDto[]>('payees_list', {}) : mock.payeesList()
}

export async function payeeAdd(input: PayeeAddInput): Promise<PayeeDto> {
  return isTauri() ? invoke<PayeeDto>('payee_add', { input }) : mock.payeeAdd(input)
}

export async function payeeUpdate(input: PayeeUpdateInput): Promise<void> {
  if (isTauri()) {
    await invoke('payee_update', { input })
    return
  }
  mock.payeeUpdate(input)
}

export async function payeeDelete(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('payee_delete', { id })
    return
  }
  mock.payeeDelete(id)
}

export async function transactionsList(filter: TxnFilter): Promise<TxnDto[]> {
  return isTauri() ? invoke<TxnDto[]>('transactions_list', { filter }) : mock.transactionsList(filter)
}

export async function transactionAdd(input: NewTxn): Promise<TxnDto> {
  return isTauri() ? invoke<TxnDto>('transaction_add', { input }) : mock.transactionAdd(input)
}

export async function transferAdd(input: TransferInput): Promise<TxnDto[]> {
  return isTauri() ? invoke<TxnDto[]>('transfer_add', { input }) : mock.transferAdd(input)
}

export async function transactionUpdate(input: TxnUpdateInput): Promise<void> {
  if (isTauri()) {
    await invoke('transaction_update', { input })
    return
  }
  mock.transactionUpdate(input)
}

export async function transactionsDelete(ids: string[]): Promise<void> {
  if (isTauri()) {
    await invoke('transactions_delete', { ids })
    return
  }
  mock.transactionsDelete(ids)
}

export async function transactionsSetCategory(
  ids: string[],
  categoryId: string | null,
): Promise<void> {
  if (isTauri()) {
    await invoke('transactions_set_category', { ids, categoryId })
    return
  }
  mock.transactionsSetCategory(ids, categoryId)
}

export async function ratesList(date: string | null): Promise<RateDto[]> {
  return isTauri() ? invoke<RateDto[]>('rates_list', { date }) : mock.ratesList(date)
}

export async function ratesFetch(date: string | null): Promise<RateDto[]> {
  return isTauri() ? invoke<RateDto[]>('rates_fetch', { date }) : mock.ratesFetch(date)
}

export async function rateSet(input: RateSetInput): Promise<void> {
  if (isTauri()) {
    await invoke('rate_set', { input })
    return
  }
  mock.rateSet(input)
}

export async function exportCsv(filter: TxnFilter): Promise<string> {
  return isTauri() ? invoke<string>('export_csv', { filter }) : mock.exportCsv(filter)
}

export async function exportXlsx(filter: TxnFilter): Promise<string> {
  return isTauri() ? invoke<string>('export_xlsx', { filter }) : mock.exportXlsx(filter)
}

export async function budgetsList(period: string | null = null): Promise<BudgetRow[]> {
  return isTauri() ? invoke<BudgetRow[]>('budgets_list', { period }) : mock.budgetsList(period)
}

export async function budgetsOverview(period: string | null = null): Promise<BudgetOverview> {
  return isTauri()
    ? invoke<BudgetOverview>('budgets_overview', { period })
    : mock.budgetsOverview(period)
}

export async function budgetAdd(input: BudgetInput): Promise<BudgetRow> {
  return isTauri() ? invoke<BudgetRow>('budget_add', { input }) : mock.budgetAdd(input)
}

export async function budgetUpdate(id: string, input: BudgetInput): Promise<BudgetRow> {
  return isTauri()
    ? invoke<BudgetRow>('budget_update', { id, input })
    : mock.budgetUpdate(id, input)
}

export async function budgetDelete(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('budget_delete', { id })
    return
  }
  mock.budgetDelete(id)
}

export async function reportsSummary(filter: ReportFilter): Promise<ReportSummary> {
  return isTauri()
    ? invoke<ReportSummary>('reports_summary', { filter })
    : mock.reportsSummary(filter)
}

export async function balances(date: string | null = null): Promise<BalancesDto> {
  return isTauri() ? invoke<BalancesDto>('balances', { date }) : mock.balances(date)
}

export async function cloudList(): Promise<CloudConfigRow[]> {
  return isTauri() ? invoke<CloudConfigRow[]>('cloud_list', {}) : mock.cloudList()
}

export async function cloudAdd(input: CloudAddInput): Promise<CloudConfigRow> {
  return isTauri() ? invoke<CloudConfigRow>('cloud_add', { input }) : mock.cloudAdd(input)
}

export async function cloudRemove(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('cloud_remove', { id })
    return
  }
  mock.cloudRemove(id)
}

export async function cloudTest(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('cloud_test', { id })
    return
  }
  return mock.cloudTest(id)
}

export async function cloudPair(id: string): Promise<PairDto> {
  return isTauri() ? invoke<PairDto>('cloud_pair', { id }) : mock.cloudPair(id)
}

/// Ссылка авторизации Яндекс OAuth (поток «код подтверждения»).
export async function yandexOAuthAuthorizeUrl(clientId: string): Promise<string> {
  const id = clientId.trim()
  if (id.length === 0) {
    throw new Error('Укажите ClientID приложения Яндекс OAuth')
  }
  if (isTauri()) {
    return invoke<string>('yandex_oauth_authorize_url', { clientId: id })
  }
  const params = new URLSearchParams({
    response_type: 'code',
    client_id: id,
    redirect_uri: 'https://oauth.yandex.ru/verification_code',
  })
  return `https://oauth.yandex.ru/authorize?${params.toString()}`
}

/// Открыть ссылку авторизации в системном браузере (в демо — новая вкладка).
export async function openExternalUrl(url: string): Promise<void> {
  if (isTauri()) {
    await invoke('open_external_url', { url })
    return
  }
  window.open(url, '_blank', 'noopener')
}

/// Обмен кода подтверждения на OAuth-токен Яндекса (в демо-режиме недоступен).
export async function yandexOAuthExchange(
  clientId: string,
  clientSecret: string,
  code: string,
): Promise<OAuthTokensDto> {
  const id = clientId.trim()
  const secret = clientSecret.trim()
  const verificationCode = code.trim()
  if (id.length === 0) throw new Error('Укажите ClientID приложения Яндекс OAuth')
  if (secret.length === 0) throw new Error('Укажите Client secret приложения Яндекс OAuth')
  if (verificationCode.length === 0) throw new Error('Введите код подтверждения из браузера')
  if (!isTauri()) {
    throw new Error('Обмен кода на токен доступен только в приложении Finance')
  }
  return invoke<OAuthTokensDto>('yandex_oauth_exchange', {
    clientId: id,
    clientSecret: secret,
    code: verificationCode,
  })
}

export async function receiptsList(status: string | null = null): Promise<ReceiptDto[]> {
  return isTauri() ? invoke<ReceiptDto[]>('receipts_list', { status }) : mock.receiptsList(status)
}

export async function receiptDetail(id: string): Promise<ReceiptDetailDto> {
  return isTauri() ? invoke<ReceiptDetailDto>('receipt_detail', { id }) : mock.receiptDetail(id)
}

export async function receiptCommit(input: CommitInput): Promise<CommitResultDto> {
  return isTauri() ? invoke<CommitResultDto>('receipt_commit', { input }) : mock.receiptCommit(input)
}

export async function receiptReject(id: string): Promise<CommitResultDto> {
  return isTauri() ? invoke<CommitResultDto>('receipt_reject', { id }) : mock.receiptReject(id)
}

export async function receiptLink(
  id: string,
  transactionId: string,
): Promise<CommitResultDto> {
  return isTauri()
    ? invoke<CommitResultDto>('receipt_link', { id, transactionId })
    : mock.receiptLink(id, transactionId)
}

export async function receiptImage(id: string): Promise<string | null> {
  return isTauri() ? invoke<string | null>('receipt_image', { id }) : mock.receiptImage(id)
}

export async function rulesList(): Promise<RuleDto[]> {
  return isTauri() ? invoke<RuleDto[]>('rules_list', {}) : mock.rulesList()
}

export async function ruleAdd(input: NewRuleInput): Promise<RuleDto> {
  return isTauri() ? invoke<RuleDto>('rule_add', { input }) : mock.ruleAdd(input)
}

export async function ruleDelete(id: string): Promise<void> {
  if (isTauri()) {
    await invoke('rule_delete', { id })
    return
  }
  mock.ruleDelete(id)
}

export async function matchingConfig(): Promise<MatchingConfig> {
  return isTauri() ? invoke<MatchingConfig>('matching_config') : mock.matchingConfig()
}

export async function importBatches(): Promise<ImportBatchRow[]> {
  return isTauri() ? invoke<ImportBatchRow[]>('import_batches') : mock.importBatches()
}

export async function importRun(): Promise<ImportRunDto> {
  return isTauri() ? invoke<ImportRunDto>('import_run') : mock.importRun()
}

export async function ocrAvailable(): Promise<boolean> {
  return isTauri() ? invoke<boolean>('ocr_available') : mock.ocrAvailable()
}

export async function ocrRun(limit = 100): Promise<OcrRunDto> {
  return isTauri() ? invoke<OcrRunDto>('ocr_run', { limit }) : mock.ocrRun()
}

export async function ocrAiSettings(): Promise<OcrAiSettings> {
  return isTauri() ? invoke<OcrAiSettings>('ocr_ai_settings') : mock.ocrAiSettings()
}

export async function ocrAiSave(input: OcrAiSaveInput): Promise<OcrAiSettings> {
  if (isTauri()) {
    return invoke<OcrAiSettings>('ocr_ai_save', {
      enabled: input.enabled,
      baseUrl: input.base_url,
      model: input.model,
      timeoutSecs: input.timeout_secs,
      apiKey: input.api_key ?? null,
    })
  }
  return mock.ocrAiSave(input)
}

export async function ocrAiClearKey(): Promise<OcrAiSettings> {
  return isTauri() ? invoke<OcrAiSettings>('ocr_ai_clear_key') : mock.ocrAiClearKey()
}

export async function ocrAiTest(): Promise<string> {
  return isTauri() ? invoke<string>('ocr_ai_test') : mock.ocrAiTest()
}

export async function receiptReocr(id: string): Promise<OcrRunDto> {
  return isTauri() ? invoke<OcrRunDto>('receipt_reocr', { id }) : mock.receiptReocr()
}

export async function importFinalize(): Promise<BatchReport[]> {
  return isTauri() ? invoke<BatchReport[]>('import_finalize') : mock.importFinalize()
}

export async function outboxPublish(): Promise<OutboxReport> {
  return isTauri() ? invoke<OutboxReport>('outbox_publish') : mock.outboxPublish()
}

// --- Спринт 8: обновления, диагностика, бэкапы ---

/** Текущая версия приложения без сетевых запросов (Настройки/футер). */
export async function appVersion(): Promise<string> {
  return isTauri() ? invoke<string>('app_version') : mock.appVersion()
}

export interface UpdateProgress {
  downloaded: number
  total: number | null
}

/**
 * Подписка на прогресс скачивания обновления (событие `update-progress`
 * из `update_apply`). Возвращает функцию отписки; в браузере — пустая.
 */
export async function onUpdateProgress(
  handler: (progress: UpdateProgress) => void,
): Promise<() => void> {
  if (!isTauri()) {
    return () => {}
  }
  const { listen } = await import('@tauri-apps/api/event')
  return listen<UpdateProgress>('update-progress', (event) => handler(event.payload))
}

export async function updateCheck(fromFile: string | null = null): Promise<UpdateInfo> {
  return isTauri()
    ? invoke<UpdateInfo>('update_check', { fromFile })
    : mock.updateCheck(fromFile)
}

export async function updateApply(fromFile: string | null = null): Promise<string> {
  return isTauri()
    ? invoke<string>('update_apply', { fromFile })
    : mock.updateApply(fromFile)
}

export async function updateSetSource(name: UpdateSourceName): Promise<void> {
  if (isTauri()) {
    await invoke('update_set_source', { name })
    return
  }
  mock.updateSetSource(name)
}

export async function doctorRun(): Promise<DoctorReport> {
  return isTauri() ? invoke<DoctorReport>('doctor_run', {}) : mock.doctorRun()
}

export async function backupCreate(): Promise<string> {
  return isTauri() ? invoke<string>('backup_create', {}) : mock.backupCreate()
}

export async function backupRestore(path: string): Promise<string> {
  return isTauri() ? invoke<string>('backup_restore', { path }) : mock.backupRestore(path)
}
