export type AccountKind = 'cash' | 'bank' | 'card' | 'invest'
export type CategoryKind = 'income' | 'expense'
export type TxnKind = 'income' | 'expense' | 'transfer'

export interface AccountDto {
  id: string
  name: string
  kind: AccountKind
  currency: string
  initial_balance: number
  is_archived: boolean
  balance: number
}

export interface CategoryDto {
  id: string
  name: string
  kind: CategoryKind
  parent_id: string | null
  color: string | null
}

export interface TagDto {
  id: string
  name: string
}

export interface PayeeDto {
  id: string
  name: string
  name_normalized: string
  inn: string | null
}

export interface TxnDto {
  id: string
  account_id: string
  account_name: string
  category_id: string | null
  category_name: string | null
  payee_id: string | null
  payee_name: string | null
  kind: TxnKind
  amount: number
  currency: string
  fx_rate: number | null
  date: string
  comment: string | null
  transfer_id: string | null
  tags: string[]
}

export interface TxnFilter {
  from: string | null
  to: string | null
  account_id: string | null
  category_id: string | null
  tag_id: string | null
  kind: string | null
  limit: number | null
  offset: number | null
}

export interface RateDto {
  date: string
  base: string
  quote: string
  rate: number
  source: string
}

export interface AccountBalanceDto {
  account_id: string
  name: string
  currency: string
  balance: number
  balance_base: number
}

export interface BalancesDto {
  base_currency: string
  total_base: number
  accounts: AccountBalanceDto[]
}

export interface AccountAddInput {
  name: string
  kind: AccountKind
  currency: string
  initial_balance: number
}

export interface AccountUpdateInput extends AccountAddInput {
  id: string
  is_archived: boolean
}

export interface CategoryAddInput {
  name: string
  kind: CategoryKind
  parent_id: string | null
  color: string | null
}

export interface CategoryUpdateInput extends CategoryAddInput {
  id: string
}

export interface PayeeAddInput {
  name: string
  inn: string | null
}

export interface PayeeUpdateInput extends PayeeAddInput {
  id: string
}

export interface NewTxn {
  account_id: string
  kind: 'income' | 'expense'
  amount: number
  currency: string
  date: string
  category_id: string | null
  payee_id: string | null
  comment: string | null
  tag_ids: string[]
}

export interface TxnUpdateInput {
  id: string
  date: string
  amount: number
  category_id: string | null
  payee_id: string | null
  comment: string | null
  tag_ids: string[]
}

export interface TransferInput {
  from_account_id: string
  to_account_id: string
  amount: number
  date: string
  comment: string | null
}

export interface RateSetInput {
  quote: string
  date: string
  rate: number
}

export type CloudProviderKind = 'local' | 'webdav' | 's3' | 'yandex'

export interface CloudConfigRow {
  id: string
  provider: CloudProviderKind
  url: string
  root: string
  token_ref: string | null
}

export interface CloudAddInput {
  provider: CloudProviderKind
  url: string
  root: string
  token: string | null
}

export interface OAuthTokensDto {
  access_token: string
  refresh_token?: string | null
  expires_in?: number | null
  token_type?: string | null
  scope?: string | null
}

export interface PairDto {
  payload: string
  qr_svg_base64: string
}

export type ReceiptStatus =
  | 'downloaded'
  | 'recognized'
  | 'ocr_failed'
  | 'needs_review'
  | 'new_item'
  | 'auto_committed'
  | 'committed'
  | 'duplicate'
  | 'rejected'
  | 'manual_entry'

export interface ReceiptDto {
  id: string
  image_sha256: string | null
  image_phash: string | null
  qr_fn: string | null
  qr_i: string | null
  qr_fp: string | null
  merchant: string | null
  inn: string | null
  purchased_at: string | null
  total: number | null
  currency: string | null
  status: ReceiptStatus
  source_device: string | null
  batch_id: string | null
  confidence: number | null
  created_at: string
  image_path: string | null
  payment_type: string | null
  error: string | null
  updated_at: string | null
  attempts: number
  dedup_key: string | null
  duplicate_of: string | null
  transaction_id: string | null
  match_json: string | null
  matched_at: string | null
}

export interface ReceiptItemDto {
  id: string
  receipt_id: string
  name_raw: string | null
  name_normalized: string | null
  qty: number | null
  price: number | null
  sum: number | null
  category_id: string | null
  confidence: number | null
  matched_transaction_id: string | null
}

export interface TxnCandidateDto {
  id: string
  date: string
  amount: number
  currency: string
  payee_name: string | null
  similarity: number
}

export type RuleMatchType = 'fuzzy' | 'regex' | 'exact'

export interface RuleDto {
  id: string
  pattern: string
  match_type: RuleMatchType
  category_id: string | null
  account_id: string | null
  priority: number
  created_from: string | null
  tag_ids: string[]
}

export interface NewRuleInput {
  pattern: string
  match_type: RuleMatchType
  category_id: string | null
  account_id: string | null
  priority: number
  tag_ids: string[]
  created_from: string | null
}

export interface ReceiptDetailDto {
  receipt: ReceiptDto
  items: ReceiptItemDto[]
  candidates: TxnCandidateDto[]
  suggested_rule: RuleDto | null
  suggested_account_id: string | null
  ocr: ReceiptOcrInfo | null
}

export interface ReceiptOcrInfo {
  engine: string | null
  ai_error: string | null
  warnings: string[]
}

export interface SplitInput {
  amount: number
  category_id: string | null
  new_category_name: string | null
  comment: string | null
  receipt_item_id: string | null
}

export interface CommitInput {
  receipt_id: string
  kind: 'expense' | 'income' | 'transfer'
  account_id: string | null
  to_account_id: string | null
  category_id: string | null
  new_category_name: string | null
  date: string | null
  payee_name: string | null
  comment: string | null
  tag_ids: string[]
  splits: SplitInput[]
  create_rule: boolean
  rule_pattern: string | null
  rule_match_type: RuleMatchType | null
  amount: number | null
}

export interface BatchOutcomeDto {
  batch_id: string
  status: string
  cloud_deleted: boolean
  error: string | null
}

export interface CommitResultDto {
  receipt_id: string
  status: string
  transaction_ids: string[]
  rule_id: string | null
  batch: BatchOutcomeDto | null
  cloud_deleted: boolean
  warnings: string[]
}

export interface BudgetRow {
  id: string
  category_id: string | null
  category_name: string | null
  limit_amount: number
  period: string
  created_at: string | null
  updated_at: string | null
}

export interface BudgetInput {
  category_id: string | null
  limit_amount: number
  period: string
}

export interface BudgetProgress {
  budget: BudgetRow
  spent: number
  remaining: number
  percent: number
  warning: '80' | '100' | null
}

export interface BudgetOverview {
  base_currency: string
  period: string
  total_limit: number
  total_spent: number
  budgets: BudgetProgress[]
}

export interface ReportFilter {
  from: string | null
  to: string | null
  account_id: string | null
  category_id: string | null
  tag_id: string | null
}

export interface CategoryTotal {
  category_id: string | null
  name: string
  kind: string
  total: number
}

export interface AccountTotal {
  account_id: string
  name: string
  currency: string
  income: number
  expense: number
  net: number
}

export interface DailyPoint {
  date: string
  income: number
  expense: number
  balance: number
}

export interface ReportSummary {
  from: string
  to: string
  base_currency: string
  income: number
  expense: number
  net: number
  by_category: CategoryTotal[]
  by_account: AccountTotal[]
  daily: DailyPoint[]
}

export interface ImportBatchRow {
  batch_id: string
  device_id: string
  status: string
  received_at: string
  updated_at: string | null
  attempts: number
  error: string | null
}

export interface BatchReport {
  batch_id: string
  device_id: string
  status: string
  transactions: number
  duplicates: number
  photos: number
  deferred_photos: number
  error: string | null
}

export interface ImportReport {
  scanned_batches: number
  skipped_batches: number
  processed_batches: number
  imported_transactions: number
  duplicates: number
  deferred_photos: number
  errors: number
  deleted_batches: number
  batches: BatchReport[]
}

export interface MatchOutcome {
  receipt_id: string
  status: string
  reason: string
  duplicate_of: string | null
  transaction_ids: string[]
  candidate_count: number
  error: string | null
}

export interface MatchBatchOutcome {
  batch_id: string
  status: string
  cloud_deleted: boolean
  error: string | null
}

export interface MatchReport {
  scanned: number
  matched_transactions: number
  auto_committed: number
  new_items: number
  duplicates: number
  needs_review: number
  rejected: number
  cloud_deleted: number
  errors: number
  receipts: MatchOutcome[]
  batches: MatchBatchOutcome[]
}

export interface OutboxReport {
  published: number
  skipped: number
  failed: number
  errors: string[]
}

export interface ImportRunDto {
  report: ImportReport
  ocr: OcrReport | null
  ocr_error: string | null
  matching: MatchReport
  outbox: OutboxReport | null
  outbox_error: string | null
}

export interface ReceiptOcrOutcome {
  receipt_id: string
  status: string
  confidence: number | null
  error: string | null
}

export interface OcrReport {
  scanned: number
  recognized: number
  needs_review: number
  failed: number
  outcomes: ReceiptOcrOutcome[]
}

export interface OcrRunDto {
  report: OcrReport
  outbox: OutboxReport | null
  outbox_error: string | null
}

export interface OcrAiSettings {
  enabled: boolean
  base_url: string
  model: string
  timeout_secs: number
  has_api_key: boolean
}

export interface OcrAiSaveInput {
  enabled: boolean
  base_url: string
  model: string
  timeout_secs: number
  api_key?: string | null
}

export interface MatchingConfig {
  amount_tolerance: number
  fuzzy_threshold: number
  phash_distance: number
  auto_commit: boolean
}

// --- Спринт 8: обновления, диагностика, бэкапы ---

export type UpdateSourceName = 'github' | 'vps' | 's3' | 'manual'

/** Контракт 7.6 ТЗ: артефакт платформы в update-манифесте. */
export interface PlatformArtifact {
  url: string
  signature: string
  sha256: string
}

export interface UpdateManifest {
  version: string
  pub_date: string
  notes: string
  platforms: Record<string, PlatformArtifact>
  mirrors: string[]
}

export interface UpdateInfo {
  available: boolean
  current_version: string
  manifest: UpdateManifest
  source: string
}

export interface DoctorCheck {
  name: string
  status: string
  details: string
}

export interface DoctorReport {
  ok: boolean
  checks: DoctorCheck[]
}

export interface RestoreOutcome {
  restored_from: string
  safety_backup: string | null
}

export function emptyReportFilter(): ReportFilter {
  return {
    from: null,
    to: null,
    account_id: null,
    category_id: null,
    tag_id: null,
  }
}

export function emptyFilter(): TxnFilter {
  return {
    from: null,
    to: null,
    account_id: null,
    category_id: null,
    tag_id: null,
    kind: null,
    limit: null,
    offset: null,
  }
}

export function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause)
}
