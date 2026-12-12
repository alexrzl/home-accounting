import type {
  AccountAddInput,
  AccountDto,
  AccountTotal,
  AccountUpdateInput,
  BalancesDto,
  BatchReport,
  BudgetInput,
  BudgetOverview,
  BudgetProgress,
  BudgetRow,
  CategoryAddInput,
  CategoryDto,
  CategoryTotal,
  CategoryUpdateInput,
  CloudAddInput,
  CloudConfigRow,
  CloudProviderKind,
  CommitInput,
  CommitResultDto,
  DailyPoint,
  DoctorReport,
  ImportBatchRow,
  ImportRunDto,
  MatchingConfig,
  NewRuleInput,
  NewTxn,
  OutboxReport,
  OcrRunDto,
  PairDto,
  PayeeAddInput,
  PayeeDto,
  PayeeUpdateInput,
  RateDto,
  RateSetInput,
  ReceiptDetailDto,
  ReceiptDto,
  ReceiptItemDto,
  ReportFilter,
  ReportSummary,
  RuleDto,
  TagDto,
  TransferInput,
  TxnCandidateDto,
  TxnDto,
  TxnFilter,
  TxnUpdateInput,
  UpdateInfo,
  UpdateSourceName,
} from './types'
import { roundAmount, roundRate } from '../utils/money'

const DB_KEY = 'finance.mock.db'
const CONFIG_KEY = 'finance.config'
// Р’РµСЂСЃРёСЏ РґРµРјРѕ-СЃР±РѕСЂРєРё: update_check РІ Р±СЂР°СѓР·РµСЂРµ РІСЃРµРіРґР° В«РѕР±РЅРѕРІР»РµРЅРёР№ РЅРµС‚В».
const DEMO_VERSION = '0.8.6'

interface MockDb {
  accounts: AccountDto[]
  categories: CategoryDto[]
  tags: TagDto[]
  payees: PayeeDto[]
  transactions: TxnDto[]
  rates: RateDto[]
  receipts: ReceiptDto[]
  receiptItems: ReceiptItemDto[]
  rules: RuleDto[]
  budgets: BudgetRow[]
}

function newId(): string {
  return crypto.randomUUID()
}

function today(): string {
  const now = new Date()
  const month = String(now.getMonth() + 1).padStart(2, '0')
  const day = String(now.getDate()).padStart(2, '0')
  return `${now.getFullYear()}-${month}-${day}`
}

function normalizeName(name: string): string {
  return name.trim().replace(/\s+/g, ' ').toLowerCase()
}

function currentPeriod(): string {
  return today().slice(0, 7)
}

interface PeriodBounds {
  from: string
  to: string
}

function periodBounds(period: string): PeriodBounds {
  const match = /^(\d{4})-(0[1-9]|1[0-2])$/.exec(period)
  if (match === null) {
    throw new Error(`РќРµРєРѕСЂСЂРµРєС‚РЅС‹Р№ РїРµСЂРёРѕРґ: ${period} (РѕР¶РёРґР°РµС‚СЃСЏ YYYY-MM)`)
  }
  const year = Number(match[1])
  const month = Number(match[2])
  const lastDay = new Date(year, month, 0).getDate()
  const monthText = String(month).padStart(2, '0')
  return {
    from: `${match[1]}-${monthText}-01`,
    to: `${match[1]}-${monthText}-${String(lastDay).padStart(2, '0')}`,
  }
}

function seedBudgets(db: MockDb): BudgetRow[] {
  const period = currentPeriod()
  const now = new Date().toISOString()
  const groceries = db.categories.find(
    (category) => category.kind === 'expense' && normalizeName(category.name) === 'РїСЂРѕРґСѓРєС‚С‹',
  )
  const rows: BudgetRow[] = []
  if (groceries !== undefined) {
    rows.push({
      id: newId(),
      category_id: groceries.id,
      category_name: groceries.name,
      limit_amount: 15000,
      period,
      created_at: now,
      updated_at: null,
    })
  }
  rows.push({
    id: newId(),
    category_id: null,
    category_name: null,
    limit_amount: 60000,
    period,
    created_at: now,
    updated_at: null,
  })
  return rows
}

function seedDb(): MockDb {
  const cash: AccountDto = {
    id: newId(),
    name: 'РќР°Р»РёС‡РЅС‹Рµ',
    kind: 'cash',
    currency: 'RUB',
    initial_balance: 5000,
    is_archived: false,
    balance: 5000,
  }
  const card: AccountDto = {
    id: newId(),
    name: 'РљР°СЂС‚Р° Р±Р°РЅРєР°',
    kind: 'card',
    currency: 'RUB',
    initial_balance: 42000,
    is_archived: false,
    balance: 42000,
  }
  const usd: AccountDto = {
    id: newId(),
    name: 'Р’Р°Р»СЋС‚РЅС‹Р№ СЃС‡С‘С‚ (demo)',
    kind: 'bank',
    currency: 'USD',
    initial_balance: 300,
    is_archived: false,
    balance: 300,
  }
  const salary: CategoryDto = {
    id: newId(),
    name: 'Р—Р°СЂРїР»Р°С‚Р°',
    kind: 'income',
    parent_id: null,
    color: '#22c55e',
  }
  const food: CategoryDto = {
    id: newId(),
    name: 'Р•РґР°',
    kind: 'expense',
    parent_id: null,
    color: '#f97316',
  }
  const groceries: CategoryDto = {
    id: newId(),
    name: 'РџСЂРѕРґСѓРєС‚С‹',
    kind: 'expense',
    parent_id: food.id,
    color: null,
  }
  const transport: CategoryDto = {
    id: newId(),
    name: 'РўСЂР°РЅСЃРїРѕСЂС‚',
    kind: 'expense',
    parent_id: null,
    color: '#3b82f6',
  }
  const tagFood: TagDto = { id: newId(), name: 'РµРґР°' }
  const tagRegular: TagDto = { id: newId(), name: 'СЂРµРіСѓР»СЏСЂРЅС‹Рµ' }
  const payeeShop: PayeeDto = {
    id: newId(),
    name: 'РћРћРћ В«Р РѕРјР°С€РєР°В»',
    name_normalized: normalizeName('РћРћРћ В«Р РѕРјР°С€РєР°В»'),
    inn: '7701234567',
  }
  const date = today()
  const transferId = newId()
  const transactions: TxnDto[] = [
    {
      id: newId(),
      account_id: card.id,
      account_name: card.name,
      category_id: salary.id,
      category_name: salary.name,
      payee_id: null,
      payee_name: null,
      kind: 'income',
      amount: 150000,
      currency: 'RUB',
      fx_rate: null,
      date,
      comment: 'demo: Р°РІР°РЅСЃ',
      transfer_id: null,
      tags: [tagRegular.name],
    },
    {
      id: newId(),
      account_id: cash.id,
      account_name: cash.name,
      category_id: groceries.id,
      category_name: groceries.name,
      payee_id: payeeShop.id,
      payee_name: payeeShop.name,
      kind: 'expense',
      amount: 3200.5,
      currency: 'RUB',
      fx_rate: null,
      date,
      comment: 'demo: РїСЂРѕРґСѓРєС‚С‹ РЅР° РЅРµРґРµР»СЋ',
      transfer_id: null,
      tags: [tagFood.name],
    },
    {
      id: newId(),
      account_id: card.id,
      account_name: card.name,
      category_id: transport.id,
      category_name: transport.name,
      payee_id: null,
      payee_name: null,
      kind: 'expense',
      amount: 550,
      currency: 'RUB',
      fx_rate: null,
      date,
      comment: 'demo: РјРµС‚СЂРѕ',
      transfer_id: null,
      tags: [],
    },
    {
      id: newId(),
      account_id: card.id,
      account_name: card.name,
      category_id: null,
      category_name: null,
      payee_id: null,
      payee_name: null,
      kind: 'transfer',
      amount: -10000,
      currency: 'RUB',
      fx_rate: null,
      date,
      comment: 'demo: СЃРЅСЏС‚РёРµ РЅР°Р»РёС‡РЅС‹С…',
      transfer_id: transferId,
      tags: [],
    },
    {
      id: newId(),
      account_id: cash.id,
      account_name: cash.name,
      category_id: null,
      category_name: null,
      payee_id: null,
      payee_name: null,
      kind: 'transfer',
      amount: 10000,
      currency: 'RUB',
      fx_rate: null,
      date,
      comment: 'demo: СЃРЅСЏС‚РёРµ РЅР°Р»РёС‡РЅС‹С…',
      transfer_id: transferId,
      tags: [],
    },
  ]
  const rates: RateDto[] = [
    { date, base: 'RUB', quote: 'USD', rate: 92.5, source: 'demo' },
    { date, base: 'RUB', quote: 'EUR', rate: 100.2, source: 'demo' },
    { date, base: 'RUB', quote: 'CNY', rate: 12.7, source: 'demo' },
  ]
  const receipts: ReceiptDto[] = [
    {
      id: newId(),
      image_sha256: null,
      image_phash: null,
      qr_fn: '9289000100123456',
      qr_i: '12345',
      qr_fp: '1234567890',
      merchant: 'РћРћРћ В«РњР°РіРЅРёС‚В»',
      inn: '7700000000',
      purchased_at: `${date}T18:20:00`,
      total: 250.5,
      currency: 'RUB',
      status: 'new_item',
      source_device: 'device-local',
      batch_id: 'demo-batch-1',
      confidence: 0.93,
      created_at: `${date}T18:21:00Z`,
      image_path: null,
      payment_type: 'card',
      error: null,
      updated_at: null,
      attempts: 0,
      dedup_key: null,
      duplicate_of: null,
      transaction_id: null,
      match_json: null,
      matched_at: null,
    },
    {
      id: newId(),
      image_sha256: null,
      image_phash: null,
      qr_fn: null,
      qr_i: null,
      qr_fp: null,
      merchant: 'РџСЏС‚С‘СЂРѕС‡РєР°',
      inn: null,
      purchased_at: `${date}T12:05:00`,
      total: 89.9,
      currency: 'RUB',
      status: 'needs_review',
      source_device: 'device-local',
      batch_id: 'demo-batch-2',
      confidence: 0.41,
      created_at: `${date}T12:06:00Z`,
      image_path: null,
      payment_type: null,
      error: null,
      updated_at: null,
      attempts: 0,
      dedup_key: null,
      duplicate_of: null,
      transaction_id: null,
      match_json: null,
      matched_at: null,
    },
  ]
  const receiptItems: ReceiptItemDto[] = [
    {
      id: newId(),
      receipt_id: receipts[0].id,
      name_raw: 'РњРѕР»РѕРєРѕ 2.5%',
      name_normalized: 'РјРѕР»РѕРєРѕ 2.5%',
      qty: 1,
      price: 120.5,
      sum: 120.5,
      category_id: groceries.id,
      confidence: 0.91,
      matched_transaction_id: null,
    },
    {
      id: newId(),
      receipt_id: receipts[0].id,
      name_raw: 'РҐР»РµР± Р±РѕСЂРѕРґРёРЅСЃРєРёР№',
      name_normalized: 'С…Р»РµР± Р±РѕСЂРѕРґРёРЅСЃРєРёР№',
      qty: 1,
      price: 130,
      sum: 130,
      category_id: groceries.id,
      confidence: 0.88,
      matched_transaction_id: null,
    },
    {
      id: newId(),
      receipt_id: receipts[1].id,
      name_raw: 'РЎС‹СЂ',
      name_normalized: 'СЃС‹СЂ',
      qty: 1,
      price: 89.9,
      sum: 89.9,
      category_id: groceries.id,
      confidence: 0.4,
      matched_transaction_id: null,
    },
  ]
  const rules: RuleDto[] = [
    {
      id: newId(),
      pattern: 'РїСЏС‚С‘СЂРѕС‡РєР°',
      match_type: 'fuzzy',
      category_id: groceries.id,
      account_id: cash.id,
      priority: 10,
      created_from: 'demo',
      tag_ids: [tagFood.id],
    },
  ]
  const db: MockDb = {
    accounts: [cash, card, usd],
    categories: [salary, food, groceries, transport],
    tags: [tagFood, tagRegular],
    payees: [payeeShop],
    transactions,
    rates,
    receipts,
    receiptItems,
    rules,
    budgets: [],
  }
  db.budgets = seedBudgets(db)
  return db
}

function readDb(): MockDb {
  const raw = localStorage.getItem(DB_KEY)
  if (raw === null) {
    const db = seedDb()
    writeDb(db)
    return db
  }
  const parsed: unknown = JSON.parse(raw)
  if (typeof parsed !== 'object' || parsed === null) {
    const db = seedDb()
    writeDb(db)
    return db
  }
  const db = parsed as MockDb
  db.accounts ??= []
  db.categories ??= []
  db.tags ??= []
  db.payees ??= []
  db.transactions ??= []
  db.rates ??= []
  db.receipts ??= []
  db.receiptItems ??= []
  db.rules ??= []
  const needsBudgetSeed = !Array.isArray((parsed as Partial<MockDb>).budgets)
  if (needsBudgetSeed) {
    db.budgets = seedBudgets(db)
  }
  // РЎС‚Р°СЂС‹Рµ РІРµСЂСЃРёРё mock-Р‘Р” С…СЂР°РЅРёР»Рё expense РѕС‚СЂРёС†Р°С‚РµР»СЊРЅС‹Рј; core вЂ” РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј.
  for (const txn of db.transactions) {
    if (txn.kind === 'expense') {
      txn.amount = Math.abs(txn.amount)
    }
  }
  if (needsBudgetSeed) {
    writeDb(db)
  }
  return db
}

function writeDb(db: MockDb): void {
  localStorage.setItem(DB_KEY, JSON.stringify(db))
}

function baseCurrency(): string {
  const raw = localStorage.getItem(CONFIG_KEY)
  if (raw !== null) {
    const parsed: unknown = JSON.parse(raw)
    if (typeof parsed === 'object' && parsed !== null) {
      const value = (parsed as Record<string, unknown>).base_currency
      if (typeof value === 'string' && value.length > 0) {
        return value
      }
    }
  }
  return 'RUB'
}

function recalcBalances(db: MockDb): void {
  for (const account of db.accounts) {
    let balance = account.initial_balance
    for (const txn of db.transactions) {
      if (txn.account_id === account.id) {
        balance += txn.kind === 'expense' ? -txn.amount : txn.amount
      }
    }
    account.balance = roundAmount(balance, account.currency)
  }
}

function findAccount(db: MockDb, id: string): AccountDto {
  const account = db.accounts.find((item) => item.id === id)
  if (account === undefined) {
    throw new Error(`РЎС‡С‘С‚ РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
  }
  return account
}

function findCategory(db: MockDb, id: string): CategoryDto {
  const category = db.categories.find((item) => item.id === id)
  if (category === undefined) {
    throw new Error(`РљР°С‚РµРіРѕСЂРёСЏ РЅРµ РЅР°Р№РґРµРЅР°: ${id}`)
  }
  return category
}

function tagNames(db: MockDb, ids: string[]): string[] {
  const names: string[] = []
  for (const id of ids) {
    const tag = db.tags.find((item) => item.id === id)
    if (tag !== undefined) {
      names.push(tag.name)
    }
  }
  return names
}

function enrichTxn(
  db: MockDb,
  txn: Omit<TxnDto, 'account_name' | 'category_name' | 'payee_name'>,
): TxnDto {
  const account = findAccount(db, txn.account_id)
  const category =
    txn.category_id === null ? null : findCategory(db, txn.category_id)
  const payee =
    txn.payee_id === null
      ? null
      : db.payees.find((item) => item.id === txn.payee_id) ?? null
  return {
    ...txn,
    account_name: account.name,
    category_name: category === null ? null : category.name,
    payee_name: payee === null ? null : payee.name,
  }
}

function filterTxns(db: MockDb, filter: TxnFilter): TxnDto[] {
  let tagName: string | null = null
  if (filter.tag_id !== null) {
    const tag = db.tags.find((item) => item.id === filter.tag_id)
    tagName = tag === undefined ? '' : tag.name
  }
  const rows = db.transactions.filter((txn) => {
    if (filter.from !== null && txn.date < filter.from) return false
    if (filter.to !== null && txn.date > filter.to) return false
    if (filter.account_id !== null && txn.account_id !== filter.account_id) return false
    if (filter.category_id !== null && txn.category_id !== filter.category_id) return false
    if (filter.kind !== null && txn.kind !== filter.kind) return false
    if (tagName !== null && !txn.tags.includes(tagName)) return false
    return true
  })
  rows.sort((a, b) => (a.date === b.date ? a.id.localeCompare(b.id) : b.date.localeCompare(a.date)))
  const offset = filter.offset ?? 0
  const limited =
    filter.limit === null ? rows.slice(offset) : rows.slice(offset, offset + filter.limit)
  return limited
}

function csvEscape(value: string): string {
  if (/[",\n\r]/.test(value)) {
    return `"${value.replace(/"/g, '""')}"`
  }
  return value
}

const DEMO_FX: Record<string, number> = {
  USD: 92.5,
  EUR: 100.2,
  CNY: 12.7,
  GBP: 118.4,
}

function demoFx(db: MockDb, quote: string, base: string, date: string): number {
  if (quote === base) {
    return 1
  }
  const exact = db.rates.find(
    (rate) => rate.quote === quote && rate.base === base && rate.date === date,
  )
  if (exact !== undefined) {
    return exact.rate
  }
  const cached = db.rates
    .filter((rate) => rate.quote === quote && rate.base === base)
    .sort((a, b) => b.date.localeCompare(a.date))[0]
  if (cached !== undefined) {
    return cached.rate
  }
  return DEMO_FX[quote] ?? 1
}

function categorySubtree(db: MockDb, rootId: string): Set<string> {
  const ids = new Set<string>([rootId])
  let changed = true
  while (changed) {
    changed = false
    for (const category of db.categories) {
      if (
        category.parent_id !== null &&
        ids.has(category.parent_id) &&
        !ids.has(category.id)
      ) {
        ids.add(category.id)
        changed = true
      }
    }
  }
  return ids
}

// Core С…СЂР°РЅРёС‚ expense РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј; Р·РЅР°Рє РїРѕСЏРІР»СЏРµС‚СЃСЏ С‚РѕР»СЊРєРѕ РІ РїРѕС‚РѕРєРµ Р±Р°Р»Р°РЅСЃР°.
function txnBaseSigned(db: MockDb, txn: TxnDto, base: string): number {
  const rate = txn.fx_rate ?? demoFx(db, txn.currency, base, txn.date)
  const signed = txn.kind === 'expense' ? -Math.abs(txn.amount) : txn.amount
  return roundAmount(signed * rate, base)
}

function txnBaseAmount(db: MockDb, txn: TxnDto, base: string): number {
  return Math.abs(txnBaseSigned(db, txn, base))
}

function listBudgets(db: MockDb, period: string | null): BudgetRow[] {
  const rows = period === null ? db.budgets : db.budgets.filter((row) => row.period === period)
  return rows
    .map((row) => ({
      ...row,
      category_name:
        row.category_id === null
          ? null
          : db.categories.find((category) => category.id === row.category_id)?.name ??
            row.category_name,
    }))
    .sort((a, b) => {
      if (a.period !== b.period) {
        return b.period.localeCompare(a.period)
      }
      if ((a.category_id === null) !== (b.category_id === null)) {
        return a.category_id === null ? -1 : 1
      }
      return (a.category_name ?? '').localeCompare(b.category_name ?? '')
    })
}

function budgetSpent(
  db: MockDb,
  base: string,
  categoryId: string | null,
  from: string,
  to: string,
): number {
  const subtree = categoryId === null ? null : categorySubtree(db, categoryId)
  let total = 0
  for (const txn of db.transactions) {
    if (txn.kind !== 'expense' || txn.date < from || txn.date > to) {
      continue
    }
    if (subtree !== null && (txn.category_id === null || !subtree.has(txn.category_id))) {
      continue
    }
    total += txnBaseAmount(db, txn, base)
  }
  return roundAmount(total, base)
}

function validateBudgetInput(db: MockDb, input: BudgetInput): void {
  periodBounds(input.period)
  if (!Number.isFinite(input.limit_amount) || input.limit_amount <= 0) {
    throw new Error('Р›РёРјРёС‚ Р±СЋРґР¶РµС‚Р° РґРѕР»Р¶РµРЅ Р±С‹С‚СЊ РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј РєРѕРЅРµС‡РЅС‹Рј С‡РёСЃР»РѕРј')
  }
  if (input.category_id !== null) {
    const category = findCategory(db, input.category_id)
    if (category.kind !== 'expense') {
      throw new Error('Р‘СЋРґР¶РµС‚ РјРѕР¶РЅРѕ Р·Р°РґР°С‚СЊ С‚РѕР»СЊРєРѕ РґР»СЏ РєР°С‚РµРіРѕСЂРёРё СЂР°СЃС…РѕРґРѕРІ')
    }
  }
}

function addDay(date: string): string {
  const [year, month, day] = date.split('-').map(Number)
  const next = new Date(Date.UTC(year, month - 1, day + 1))
  return next.toISOString().slice(0, 10)
}

function assertIsoDate(value: string, label: string): void {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    throw new Error(`РќРµРєРѕСЂСЂРµРєС‚РЅР°СЏ РґР°С‚Р° ${label}: ${value} (РѕР¶РёРґР°РµС‚СЃСЏ YYYY-MM-DD)`)
  }
}

/// Р”РёРЅР°РјРёРєР° Р±Р°Р»Р°РЅСЃР° РєР°Рє РІ core: РЅР°С‡Р°Р»СЊРЅС‹Р№ РѕСЃС‚Р°С‚РѕРє РЅР° `from` + РѕРїРµСЂР°С†РёРё РґРѕ `from`,
/// Р·Р°С‚РµРј РµР¶РµРґРЅРµРІРЅС‹Р№ РєСѓРјСѓР»СЏС‚РёРІ (РєР°С‚РµРіРѕСЂРёСЏ/С‚РµРі РЅР° Р±Р°Р»Р°РЅСЃ РЅРµ РІР»РёСЏСЋС‚).
function dailySeries(
  db: MockDb,
  base: string,
  from: string,
  to: string,
  accountId: string | null,
): DailyPoint[] {
  const accounts =
    accountId === null ? db.accounts : db.accounts.filter((account) => account.id === accountId)
  let opening = 0
  for (const account of accounts) {
    opening += roundAmount(
      account.initial_balance * demoFx(db, account.currency, base, from),
      base,
    )
  }
  for (const txn of db.transactions) {
    if (txn.date >= from) {
      continue
    }
    if (accountId !== null && txn.account_id !== accountId) {
      continue
    }
    opening += txnBaseSigned(db, txn, base)
  }
  opening = roundAmount(opening, base)

  const flows = new Map<string, { income: number; expense: number; delta: number }>()
  for (const txn of db.transactions) {
    if (txn.date < from || txn.date > to) {
      continue
    }
    if (accountId !== null && txn.account_id !== accountId) {
      continue
    }
    const entry = flows.get(txn.date) ?? { income: 0, expense: 0, delta: 0 }
    const value = txnBaseAmount(db, txn, base)
    if (txn.kind === 'income') {
      entry.income += value
      entry.delta += value
    } else if (txn.kind === 'expense') {
      entry.expense += value
      entry.delta -= value
    } else {
      entry.delta += txnBaseSigned(db, txn, base)
    }
    flows.set(txn.date, entry)
  }

  const points: DailyPoint[] = []
  let balance = opening
  let cursor = from
  while (cursor <= to) {
    const flow = flows.get(cursor) ?? { income: 0, expense: 0, delta: 0 }
    balance = roundAmount(balance + flow.delta, base)
    points.push({
      date: cursor,
      income: roundAmount(flow.income, base),
      expense: roundAmount(flow.expense, base),
      balance,
    })
    const next = addDay(cursor)
    if (next <= cursor) {
      break
    }
    cursor = next
  }
  return points
}

// --- РћР±Р»Р°РєРѕ (РЎРїСЂРёРЅС‚ 2): РєРѕРЅС„РёРіРё С‚РѕР»СЊРєРѕ РІ РїР°РјСЏС‚Рё, С‚РѕРєРµРЅС‹ РЅРµ РІ localStorage ---

interface MockPairingPayload {
  schema_version: number
  provider: CloudProviderKind
  url: string
  root: string
  token?: string
  family_key_b64: string
}

// 64 hex-СЃРёРјРІРѕР»Р° вЂ” Р·Р°РіР»СѓС€РєР° СЃРµРјРµР№РЅРѕРіРѕ РєР»СЋС‡Р° (РІ core СЌС‚Рѕ base64 32B)
const DEMO_FAMILY_KEY = '0123456789abcdef'.repeat(4)

const mockCloud: { seq: number; rows: CloudConfigRow[]; tokens: Map<string, string> } = {
  seq: 0,
  rows: [],
  tokens: new Map(),
}

function findCloudRow(id: string): CloudConfigRow {
  const row = mockCloud.rows.find((item) => item.id === id)
  if (row === undefined) {
    throw new Error(`РћР±Р»Р°С‡РЅС‹Р№ РєРѕРЅС„РёРі РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
  }
  return row
}

// РљСѓСЂСЃ РќРђ Р”РђРўРЈ РёР· РєСЌС€Р° mock (РєР°Рє cache_get РІ core); Р±РµР· РєСѓСЂСЃР° вЂ” РїРѕРЅСЏС‚РЅР°СЏ РѕС€РёР±РєР°.
function rateOn(db: MockDb, quote: string, base: string, date: string): number {
  if (quote === base) {
    return 1
  }
  const row = db.rates.find(
    (rate) => rate.base === base && rate.quote === quote && rate.date === date,
  )
  if (row === undefined) {
    throw new Error(
      `РќРµС‚ РєСѓСЂСЃР° ${quote} Рє ${base} РЅР° ${date}: Р·Р°РіСЂСѓР·РёС‚Рµ РєСѓСЂСЃС‹ РёР»Рё РІРІРµРґРёС‚Рµ РєСѓСЂСЃ РІСЂСѓС‡РЅСѓСЋ`,
    )
  }
  return row.rate
}

export const mock = {
  accountsList(): AccountDto[] {
    const db = readDb()
    recalcBalances(db)
    writeDb(db)
    return db.accounts
  },

  accountAdd(input: AccountAddInput): AccountDto {
    const db = readDb()
    const account: AccountDto = {
      id: newId(),
      name: input.name,
      kind: input.kind,
      currency: input.currency,
      initial_balance: input.initial_balance,
      is_archived: false,
      balance: input.initial_balance,
    }
    db.accounts.push(account)
    writeDb(db)
    return account
  },

  accountUpdate(input: AccountUpdateInput): void {
    const db = readDb()
    const account = findAccount(db, input.id)
    account.name = input.name
    account.kind = input.kind
    account.currency = input.currency
    account.initial_balance = input.initial_balance
    account.is_archived = input.is_archived
    recalcBalances(db)
    writeDb(db)
  },

  categoriesList(): CategoryDto[] {
    return readDb().categories
  },

  categoryAdd(input: CategoryAddInput): CategoryDto {
    const db = readDb()
    if (input.parent_id !== null) {
      const parent = findCategory(db, input.parent_id)
      if (parent.kind !== input.kind) {
        throw new Error('Р РѕРґРёС‚РµР»СЊСЃРєР°СЏ РєР°С‚РµРіРѕСЂРёСЏ РґРѕР»Р¶РЅР° Р±С‹С‚СЊ С‚РѕРіРѕ Р¶Рµ С‚РёРїР°')
      }
    }
    const category: CategoryDto = {
      id: newId(),
      name: input.name,
      kind: input.kind,
      parent_id: input.parent_id,
      color: input.color,
    }
    db.categories.push(category)
    writeDb(db)
    return category
  },

  categoryUpdate(input: CategoryUpdateInput): void {
    const db = readDb()
    const category = findCategory(db, input.id)
    if (input.parent_id === input.id) {
      throw new Error('РљР°С‚РµРіРѕСЂРёСЏ РЅРµ РјРѕР¶РµС‚ Р±С‹С‚СЊ СЂРѕРґРёС‚РµР»РµРј СЃР°РјРѕР№ СЃРµР±СЏ')
    }
    if (input.parent_id !== null) {
      const parent = findCategory(db, input.parent_id)
      if (parent.kind !== input.kind) {
        throw new Error('Р РѕРґРёС‚РµР»СЊСЃРєР°СЏ РєР°С‚РµРіРѕСЂРёСЏ РґРѕР»Р¶РЅР° Р±С‹С‚СЊ С‚РѕРіРѕ Р¶Рµ С‚РёРїР°')
      }
    }
    category.name = input.name
    category.kind = input.kind
    category.parent_id = input.parent_id
    category.color = input.color
    for (const txn of db.transactions) {
      if (txn.category_id === category.id) {
        txn.category_name = category.name
      }
    }
    writeDb(db)
  },

  categoryDelete(id: string): void {
    const db = readDb()
    findCategory(db, id)
    if (db.categories.some((item) => item.parent_id === id)) {
      throw new Error('РќРµР»СЊР·СЏ СѓРґР°Р»РёС‚СЊ РєР°С‚РµРіРѕСЂРёСЋ СЃ РїРѕРґРєР°С‚РµРіРѕСЂРёСЏРјРё')
    }
    if (db.transactions.some((txn) => txn.category_id === id)) {
      throw new Error('РљР°С‚РµРіРѕСЂРёСЏ РёСЃРїРѕР»СЊР·СѓРµС‚СЃСЏ РІ РѕРїРµСЂР°С†РёСЏС…')
    }
    db.categories = db.categories.filter((item) => item.id !== id)
    writeDb(db)
  },

  tagsList(): TagDto[] {
    return readDb().tags
  },

  tagAdd(name: string): TagDto {
    const db = readDb()
    const trimmed = name.trim()
    if (trimmed.length === 0) {
      throw new Error('РќР°Р·РІР°РЅРёРµ С‚РµРіР° РЅРµ РјРѕР¶РµС‚ Р±С‹С‚СЊ РїСѓСЃС‚С‹Рј')
    }
    if (db.tags.some((tag) => normalizeName(tag.name) === normalizeName(trimmed))) {
      throw new Error('РўР°РєРѕР№ С‚РµРі СѓР¶Рµ СЃСѓС‰РµСЃС‚РІСѓРµС‚')
    }
    const tag: TagDto = { id: newId(), name: trimmed }
    db.tags.push(tag)
    writeDb(db)
    return tag
  },

  tagUpdate(id: string, name: string): TagDto {
    const db = readDb()
    const tag = db.tags.find((item) => item.id === id)
    if (tag === undefined) {
      throw new Error(`РўРµРі РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    const trimmed = name.trim()
    if (trimmed.length === 0 || trimmed.includes(';')) {
      throw new Error('РќР°Р·РІР°РЅРёРµ С‚РµРіР° РЅРµ РјРѕР¶РµС‚ Р±С‹С‚СЊ РїСѓСЃС‚С‹Рј РёР»Рё СЃРѕРґРµСЂР¶Р°С‚СЊ В«;В»')
    }
    if (
      db.tags.some(
        (item) => item.id !== id && normalizeName(item.name) === normalizeName(trimmed),
      )
    ) {
      throw new Error('РўР°РєРѕР№ С‚РµРі СѓР¶Рµ СЃСѓС‰РµСЃС‚РІСѓРµС‚')
    }
    const oldName = tag.name
    tag.name = trimmed
    for (const txn of db.transactions) {
      txn.tags = txn.tags.map((tagName) => (tagName === oldName ? trimmed : tagName))
    }
    writeDb(db)
    return tag
  },

  tagDelete(id: string): void {
    const db = readDb()
    const tag = db.tags.find((item) => item.id === id)
    if (tag === undefined) {
      throw new Error(`РўРµРі РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    db.tags = db.tags.filter((item) => item.id !== id)
    for (const txn of db.transactions) {
      txn.tags = txn.tags.filter((name) => name !== tag.name)
    }
    writeDb(db)
  },

  payeesList(): PayeeDto[] {
    return readDb().payees
  },

  payeeAdd(input: PayeeAddInput): PayeeDto {
    const db = readDb()
    const payee: PayeeDto = {
      id: newId(),
      name: input.name,
      name_normalized: normalizeName(input.name),
      inn: input.inn,
    }
    db.payees.push(payee)
    writeDb(db)
    return payee
  },

  payeeUpdate(input: PayeeUpdateInput): void {
    const db = readDb()
    const payee = db.payees.find((item) => item.id === input.id)
    if (payee === undefined) {
      throw new Error(`РџРѕР»СѓС‡Р°С‚РµР»СЊ РЅРµ РЅР°Р№РґРµРЅ: ${input.id}`)
    }
    payee.name = input.name
    payee.name_normalized = normalizeName(input.name)
    payee.inn = input.inn
    for (const txn of db.transactions) {
      if (txn.payee_id === payee.id) {
        txn.payee_name = payee.name
      }
    }
    writeDb(db)
  },

  payeeDelete(id: string): void {
    const db = readDb()
    if (!db.payees.some((item) => item.id === id)) {
      throw new Error(`РџРѕР»СѓС‡Р°С‚РµР»СЊ РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    db.payees = db.payees.filter((item) => item.id !== id)
    for (const txn of db.transactions) {
      if (txn.payee_id === id) {
        txn.payee_id = null
        txn.payee_name = null
      }
    }
    writeDb(db)
  },

  transactionsList(filter: TxnFilter): TxnDto[] {
    const db = readDb()
    recalcBalances(db)
    return filterTxns(db, filter)
  },

  transactionAdd(input: NewTxn): TxnDto {
    const db = readDb()
    const account = findAccount(db, input.account_id)
    if (account.is_archived) {
      throw new Error('РќРµР»СЊР·СЏ РґРѕР±Р°РІРёС‚СЊ РѕРїРµСЂР°С†РёСЋ РїРѕ Р°СЂС…РёРІРЅРѕРјСѓ СЃС‡С‘С‚Сѓ')
    }
    if (!Number.isFinite(input.amount) || input.amount <= 0) {
      throw new Error('РЎСѓРјРјР° РѕРїРµСЂР°С†РёРё РґРѕР»Р¶РЅР° Р±С‹С‚СЊ РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј РєРѕРЅРµС‡РЅС‹Рј С‡РёСЃР»РѕРј')
    }
    const txn = enrichTxn(db, {
      id: newId(),
      account_id: input.account_id,
      category_id: input.category_id,
      payee_id: input.payee_id,
      kind: input.kind,
      amount: roundAmount(input.amount, input.currency),
      currency: input.currency,
      fx_rate: null,
      date: input.date,
      comment: input.comment,
      transfer_id: null,
      tags: tagNames(db, input.tag_ids),
    })
    db.transactions.push(txn)
    recalcBalances(db)
    writeDb(db)
    return txn
  },

  transferAdd(input: TransferInput): TxnDto[] {
    const db = readDb()
    if (input.from_account_id === input.to_account_id) {
      throw new Error('РЎС‡С‘С‚ РѕС‚РїСЂР°РІРёС‚РµР»СЏ Рё РїРѕР»СѓС‡Р°С‚РµР»СЏ РґРѕР»Р¶РЅС‹ СЂР°Р·Р»РёС‡Р°С‚СЊСЃСЏ')
    }
    if (!Number.isFinite(input.amount) || input.amount <= 0) {
      throw new Error('РЎСѓРјРјР° РїРµСЂРµРІРѕРґР° РґРѕР»Р¶РЅР° Р±С‹С‚СЊ РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј РєРѕРЅРµС‡РЅС‹Рј С‡РёСЃР»РѕРј')
    }
    const from = findAccount(db, input.from_account_id)
    const to = findAccount(db, input.to_account_id)
    if (from.is_archived || to.is_archived) {
      throw new Error('РќРµР»СЊР·СЏ РїРµСЂРµРІРµСЃС‚Рё РЅР° Р°СЂС…РёРІРЅС‹Р№ СЃС‡С‘С‚ РёР»Рё СЃ РЅРµРіРѕ')
    }
    const base = baseCurrency()
    const x = roundAmount(input.amount, from.currency)
    const rateFrom = rateOn(db, from.currency, base, input.date)
    const rateTo = rateOn(db, to.currency, base, input.date)
    const y = roundAmount(x * (rateFrom / rateTo), to.currency)
    const transferId = newId()
    const out = enrichTxn(db, {
      id: newId(),
      account_id: from.id,
      category_id: null,
      payee_id: null,
      kind: 'transfer',
      amount: -x,
      currency: from.currency,
      fx_rate: roundRate(rateFrom),
      date: input.date,
      comment: input.comment,
      transfer_id: transferId,
      tags: [],
    })
    const incoming = enrichTxn(db, {
      id: newId(),
      account_id: to.id,
      category_id: null,
      payee_id: null,
      kind: 'transfer',
      amount: y,
      currency: to.currency,
      fx_rate: roundRate(rateTo),
      date: input.date,
      comment: input.comment,
      transfer_id: transferId,
      tags: [],
    })
    db.transactions.push(out, incoming)
    recalcBalances(db)
    writeDb(db)
    return [out, incoming]
  },

  transactionUpdate(input: TxnUpdateInput): void {
    const db = readDb()
    const txn = db.transactions.find((item) => item.id === input.id)
    if (txn === undefined) {
      throw new Error(`РћРїРµСЂР°С†РёСЏ РЅРµ РЅР°Р№РґРµРЅР°: ${input.id}`)
    }
    if (txn.kind === 'transfer') {
      if (Math.abs(input.amount - Math.abs(txn.amount)) > 1e-9 || input.date !== txn.date) {
        throw new Error('РЈ РїРµСЂРµРІРѕРґР° РјРѕР¶РЅРѕ РёР·РјРµРЅРёС‚СЊ С‚РѕР»СЊРєРѕ РєРѕРјРјРµРЅС‚Р°СЂРёР№ Рё С‚РµРіРё')
      }
      const legs = db.transactions.filter(
        (item) => item.transfer_id !== null && item.transfer_id === txn.transfer_id,
      )
      for (const leg of legs) {
        leg.comment = input.comment
        leg.tags = tagNames(db, input.tag_ids)
      }
      writeDb(db)
      return
    }
    if (!Number.isFinite(input.amount) || input.amount <= 0) {
      throw new Error('РЎСѓРјРјР° РѕРїРµСЂР°С†РёРё РґРѕР»Р¶РЅР° Р±С‹С‚СЊ РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј РєРѕРЅРµС‡РЅС‹Рј С‡РёСЃР»РѕРј')
    }
    txn.date = input.date
    txn.amount = roundAmount(input.amount, txn.currency)
    txn.category_id = input.category_id
    txn.payee_id = input.payee_id
    txn.comment = input.comment
    txn.tags = tagNames(db, input.tag_ids)
    const enriched = enrichTxn(db, txn)
    Object.assign(txn, enriched)
    recalcBalances(db)
    writeDb(db)
  },

  transactionsDelete(ids: string[]): void {
    const db = readDb()
    const idSet = new Set(ids)
    db.transactions = db.transactions.filter((txn) => !idSet.has(txn.id))
    recalcBalances(db)
    writeDb(db)
  },

  transactionsSetCategory(ids: string[], categoryId: string | null): void {
    const db = readDb()
    const category = categoryId === null ? null : findCategory(db, categoryId)
    const idSet = new Set(ids)
    for (const txn of db.transactions) {
      if (idSet.has(txn.id)) {
        txn.category_id = categoryId
        txn.category_name = category === null ? null : category.name
      }
    }
    writeDb(db)
  },

  ratesList(date: string | null): RateDto[] {
    const db = readDb()
    const rows = date === null ? db.rates : db.rates.filter((rate) => rate.date === date)
    return [...rows].sort((a, b) =>
      a.date === b.date ? a.quote.localeCompare(b.quote) : b.date.localeCompare(a.date),
    )
  },

  ratesFetch(date: string | null): RateDto[] {
    const db = readDb()
    const target = date ?? today()
    const base = baseCurrency()
    for (const [quote, rate] of Object.entries(DEMO_FX)) {
      if (quote === base) continue
      const existing = db.rates.find((item) => item.date === target && item.quote === quote)
      if (existing === undefined) {
        db.rates.push({ date: target, base, quote, rate, source: 'demo' })
      } else {
        existing.rate = rate
        existing.source = 'demo'
      }
    }
    writeDb(db)
    return mock.ratesList(target)
  },

  rateSet(input: RateSetInput): void {
    const db = readDb()
    if (!Number.isFinite(input.rate) || input.rate <= 0) {
      throw new Error('РљСѓСЂСЃ РґРѕР»Р¶РµРЅ Р±С‹С‚СЊ РїРѕР»РѕР¶РёС‚РµР»СЊРЅС‹Рј РєРѕРЅРµС‡РЅС‹Рј С‡РёСЃР»РѕРј')
    }
    const quote = input.quote.trim().toUpperCase()
    const existing = db.rates.find(
      (item) => item.date === input.date && item.quote === quote,
    )
    if (existing === undefined) {
      db.rates.push({
        date: input.date,
        base: baseCurrency(),
        quote,
        rate: input.rate,
        source: 'manual',
      })
    } else {
      existing.rate = input.rate
      existing.source = 'manual'
    }
    writeDb(db)
  },

  exportCsv(filter: TxnFilter): string {
    const db = readDb()
    const rows = filterTxns(db, filter)
    const header = 'date,account,kind,amount,currency,category,payee,comment,tags'
    const lines = rows.map((txn) =>
      [
        txn.date,
        txn.account_name,
        txn.kind,
        String(txn.amount),
        txn.currency,
        txn.category_name ?? '',
        txn.payee_name ?? '',
        txn.comment ?? '',
        txn.tags.join('; '),
      ]
        .map(csvEscape)
        .join(','),
    )
    return [header, ...lines].join('\r\n')
  },

  balances(date: string | null = null): BalancesDto {
    const db = readDb()
    recalcBalances(db)
    writeDb(db)
    const base = baseCurrency()
    const target = date ?? today()
    const accounts = db.accounts.map((account) => ({
      account_id: account.id,
      name: account.name,
      currency: account.currency,
      balance: account.balance,
      balance_base: roundAmount(
        account.balance * demoFx(db, account.currency, base, target),
        base,
      ),
    }))
    const total = roundAmount(
      accounts.reduce((sum, account) => sum + account.balance_base, 0),
      base,
    )
    return { base_currency: base, total_base: total, accounts }
  },

  budgetsList(period: string | null = null): BudgetRow[] {
    return listBudgets(readDb(), period)
  },

  budgetsOverview(period: string | null = null): BudgetOverview {
    const target = period ?? currentPeriod()
    const { from, to } = periodBounds(target)
    const db = readDb()
    const base = baseCurrency()
    const rows = listBudgets(db, target)
    const budgets: BudgetProgress[] = rows.map((budget) => {
      const spent = budgetSpent(db, base, budget.category_id, from, to)
      const percent = budget.limit_amount > 0 ? (spent / budget.limit_amount) * 100 : 0
      const warning: BudgetProgress['warning'] =
        percent >= 100 ? '100' : percent >= 80 ? '80' : null
      return {
        budget,
        spent,
        remaining: roundAmount(budget.limit_amount - spent, base),
        percent: Math.round(percent * 100) / 100,
        warning,
      }
    })
    const totalLimit = roundAmount(
      rows.reduce((sum, row) => sum + row.limit_amount, 0),
      base,
    )
    return {
      base_currency: base,
      period: target,
      total_limit: totalLimit,
      total_spent: budgetSpent(db, base, null, from, to),
      budgets,
    }
  },

  budgetAdd(input: BudgetInput): BudgetRow {
    const db = readDb()
    validateBudgetInput(db, input)
    if (db.budgets.some((row) => row.period === input.period && row.category_id === input.category_id)) {
      throw new Error('Р‘СЋРґР¶РµС‚ РґР»СЏ СЌС‚РѕР№ РєР°С‚РµРіРѕСЂРёРё Рё РїРµСЂРёРѕРґР° СѓР¶Рµ СЃСѓС‰РµСЃС‚РІСѓРµС‚')
    }
    const category =
      input.category_id === null ? null : findCategory(db, input.category_id)
    const now = new Date().toISOString()
    const row: BudgetRow = {
      id: newId(),
      category_id: input.category_id,
      category_name: category === null ? null : category.name,
      limit_amount: roundAmount(input.limit_amount, baseCurrency()),
      period: input.period,
      created_at: now,
      updated_at: null,
    }
    db.budgets.push(row)
    writeDb(db)
    return { ...row }
  },

  budgetUpdate(id: string, input: BudgetInput): BudgetRow {
    const db = readDb()
    const row = db.budgets.find((item) => item.id === id)
    if (row === undefined) {
      throw new Error(`Р‘СЋРґР¶РµС‚ РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    validateBudgetInput(db, input)
    if (
      db.budgets.some(
        (item) =>
          item.id !== id &&
          item.period === input.period &&
          item.category_id === input.category_id,
      )
    ) {
      throw new Error('Р‘СЋРґР¶РµС‚ РґР»СЏ СЌС‚РѕР№ РєР°С‚РµРіРѕСЂРёРё Рё РїРµСЂРёРѕРґР° СѓР¶Рµ СЃСѓС‰РµСЃС‚РІСѓРµС‚')
    }
    const category =
      input.category_id === null ? null : findCategory(db, input.category_id)
    row.category_id = input.category_id
    row.category_name = category === null ? null : category.name
    row.limit_amount = roundAmount(input.limit_amount, baseCurrency())
    row.period = input.period
    row.updated_at = new Date().toISOString()
    writeDb(db)
    return { ...row }
  },

  budgetDelete(id: string): void {
    const db = readDb()
    if (!db.budgets.some((row) => row.id === id)) {
      throw new Error(`Р‘СЋРґР¶РµС‚ РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    db.budgets = db.budgets.filter((row) => row.id !== id)
    writeDb(db)
  },

  reportsSummary(filter: ReportFilter): ReportSummary {
    const db = readDb()
    const base = baseCurrency()
    const todayValue = today()
    const from = filter.from ?? `${todayValue.slice(0, 7)}-01`
    const to = filter.to ?? todayValue
    assertIsoDate(from, 'РЅР°С‡Р°Р»Р° РїРµСЂРёРѕРґР°')
    assertIsoDate(to, 'РѕРєРѕРЅС‡Р°РЅРёСЏ РїРµСЂРёРѕРґР°')
    if (to < from) {
      throw new Error(`Р”Р°С‚Р° РЅР°С‡Р°Р»Р° ${from} РїРѕР·Р¶Рµ РґР°С‚С‹ РѕРєРѕРЅС‡Р°РЅРёСЏ ${to}`)
    }
    if (filter.account_id !== null) {
      findAccount(db, filter.account_id)
    }
    const categoryIds =
      filter.category_id === null ? null : categorySubtree(db, filter.category_id)
    let tagName: string | null = null
    if (filter.tag_id !== null) {
      const tag = db.tags.find((item) => item.id === filter.tag_id)
      if (tag === undefined) {
        throw new Error(`РўРµРі РЅРµ РЅР°Р№РґРµРЅ: ${filter.tag_id}`)
      }
      tagName = tag.name
    }

    const matched = db.transactions.filter((txn) => {
      if (txn.date < from || txn.date > to) return false
      if (filter.account_id !== null && txn.account_id !== filter.account_id) return false
      if (
        categoryIds !== null &&
        (txn.category_id === null || !categoryIds.has(txn.category_id))
      ) {
        return false
      }
      if (tagName !== null && !txn.tags.includes(tagName)) return false
      return true
    })

    let income = 0
    let expense = 0
    const categoryMap = new Map<string, CategoryTotal>()
    const accountMap = new Map<string, AccountTotal>()
    for (const txn of matched) {
      const amount = txnBaseAmount(db, txn, base)
      const account = accountMap.get(txn.account_id) ?? {
        account_id: txn.account_id,
        name: txn.account_name,
        currency: txn.currency,
        income: 0,
        expense: 0,
        net: 0,
      }
      if (txn.kind === 'income') {
        income += amount
        account.income += amount
        account.net += amount
      } else if (txn.kind === 'expense') {
        expense += amount
        account.expense += amount
        account.net -= amount
      }
      accountMap.set(txn.account_id, account)
      if (txn.kind !== 'income' && txn.kind !== 'expense') {
        continue
      }
      const key = `${txn.category_id ?? ''}|${txn.kind}`
      const category = categoryMap.get(key) ?? {
        category_id: txn.category_id,
        name: txn.category_name ?? 'Р‘РµР· РєР°С‚РµРіРѕСЂРёРё',
        kind: txn.kind,
        total: 0,
      }
      category.total += amount
      categoryMap.set(key, category)
    }

    const byCategory = [...categoryMap.values()]
      .map((row) => ({ ...row, total: roundAmount(row.total, base) }))
      .sort((a, b) => b.total - a.total)
    const byAccount = [...accountMap.values()]
      .map((row) => ({
        ...row,
        income: roundAmount(row.income, base),
        expense: roundAmount(row.expense, base),
        net: roundAmount(row.net, base),
      }))
      .sort((a, b) => a.name.localeCompare(b.name))
    const daily = dailySeries(db, base, from, to, filter.account_id)
    return {
      from,
      to,
      base_currency: base,
      income: roundAmount(income, base),
      expense: roundAmount(expense, base),
      net: roundAmount(income - expense, base),
      by_category: byCategory,
      by_account: byAccount,
      daily,
    }
  },

  exportXlsx(_filter: TxnFilter): string {
    return ''
  },

  matchingConfig(): MatchingConfig {
    return {
      amount_tolerance: 0.01,
      fuzzy_threshold: 0.85,
      phash_distance: 8,
      auto_commit: true,
    }
  },

  importBatches(): ImportBatchRow[] {
    return []
  },

  importRun(): ImportRunDto {
    throw new Error('РРјРїРѕСЂС‚ РЅРµРґРѕСЃС‚СѓРїРµРЅ РІ demo-СЂРµР¶РёРјРµ: РѕР±Р»Р°РєРѕ РЅРµ РЅР°СЃС‚СЂРѕРµРЅРѕ')
  },

  ocrAvailable(): boolean {
    return false
  },

  ocrRun(): OcrRunDto {
    throw new Error('OCR РЅРµРґРѕСЃС‚СѓРїРµРЅ РІ demo-СЂРµР¶РёРјРµ (Windows-СЃР±РѕСЂРєР° СЃ Python)')
  },

  importFinalize(): BatchReport[] {
    return []
  },

  outboxPublish(): OutboxReport {
    throw new Error('РџСѓР±Р»РёРєР°С†РёСЏ outbox РЅРµРґРѕСЃС‚СѓРїРЅР° РІ demo-СЂРµР¶РёРјРµ: РѕР±Р»Р°РєРѕ РЅРµ РЅР°СЃС‚СЂРѕРµРЅРѕ')
  },

  cloudList(): CloudConfigRow[] {
    return mockCloud.rows.map((row) => ({ ...row }))
  },

  cloudAdd(input: CloudAddInput): CloudConfigRow {
    mockCloud.seq += 1
    const id = `mock-cloud-${mockCloud.seq}`
    const token = input.token === null ? '' : input.token.trim()
    if (token.length > 0) {
      mockCloud.tokens.set(id, token)
    }
    const row: CloudConfigRow = {
      id,
      provider: input.provider,
      url: input.url.trim(),
      root: input.root.trim(),
      token_ref: token.length > 0 ? `cloud-${id}` : null,
    }
    mockCloud.rows.push(row)
    return { ...row }
  },

  cloudRemove(id: string): void {
    findCloudRow(id)
    mockCloud.rows = mockCloud.rows.filter((row) => row.id !== id)
    mockCloud.tokens.delete(id)
  },

  async cloudTest(id: string): Promise<void> {
    const row = findCloudRow(id)
    await new Promise<void>((resolve) => setTimeout(resolve, 300))
    if (row.url.trim().length === 0) {
      throw new Error('РїСЂРѕРІР°Р№РґРµСЂ РЅРµРґРѕСЃС‚СѓРїРµРЅ')
    }
  },

  cloudPair(id: string): PairDto {
    const row = findCloudRow(id)
    const payload: MockPairingPayload = {
      schema_version: 1,
      provider: row.provider,
      url: row.url,
      root: row.root,
      family_key_b64: DEMO_FAMILY_KEY,
    }
    const token = mockCloud.tokens.get(id)
    if (token !== undefined) {
      payload.token = token
    }
    const svg =
      '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320" viewBox="0 0 320 320">' +
      '<rect width="320" height="320" fill="#ffffff"/>' +
      '<rect x="20" y="20" width="280" height="280" fill="none" stroke="#000000" stroke-width="8"/>' +
      '<text x="160" y="168" text-anchor="middle" font-family="monospace" font-size="24" ' +
      'fill="#000000">QR demo</text></svg>'
    return { payload: JSON.stringify(payload), qr_svg_base64: btoa(svg) }
  },

  receiptsList(status: string | null = null): ReceiptDto[] {
    const db = readDb()
    const rows =
      status === null || status.length === 0
        ? db.receipts
        : db.receipts.filter((receipt) => receipt.status === status)
    return [...rows]
      .sort((a, b) => b.created_at.localeCompare(a.created_at))
      .map((receipt) => ({ ...receipt }))
  },

  receiptDetail(id: string): ReceiptDetailDto {
    const db = readDb()
    const receipt = db.receipts.find((item) => item.id === id)
    if (receipt === undefined) {
      throw new Error(`Р§РµРє РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    return {
      receipt: { ...receipt },
      items: db.receiptItems.filter((item) => item.receipt_id === id).map((item) => ({ ...item })),
      candidates: mockCandidates(db, receipt),
      suggested_rule: mockSuggestedRule(db, receipt),
      suggested_account_id:
        db.accounts.find(
          (account) => !account.is_archived && account.currency === (receipt.currency ?? 'RUB'),
        )?.id ?? null,
    }
  },

  receiptCommit(input: CommitInput): CommitResultDto {
    const db = readDb()
    const receipt = db.receipts.find((item) => item.id === input.receipt_id)
    if (receipt === undefined) {
      throw new Error(`Р§РµРє РЅРµ РЅР°Р№РґРµРЅ: ${input.receipt_id}`)
    }
    if (!RECEIPT_PENDING.includes(receipt.status)) {
      throw new Error(`Р§РµРє СѓР¶Рµ РѕР±СЂР°Р±РѕС‚Р°РЅ: ${receipt.status}`)
    }
    const kind = input.kind
    const date = input.date ?? receiptDate(receipt)
    const total = input.amount ?? receipt.total
    if (total === null || !Number.isFinite(total) || total <= 0) {
      throw new Error('РќРµ СѓРєР°Р·Р°РЅР° СЃСѓРјРјР°: СЂСѓС‡РЅРѕР№ РІРІРѕРґ РѕР±СЏР·Р°С‚РµР»РµРЅ (FR-MAT-08)')
    }
    let account: AccountDto | null = null
    if (input.account_id !== null) {
      account = findAccount(db, input.account_id)
    }
    if (kind !== 'transfer' && account === null) {
      throw new Error('Р’С‹Р±РµСЂРёС‚Рµ СЃС‡С‘С‚ РґР»СЏ СЂР°СЃС…РѕРґР°/РґРѕС…РѕРґР°')
    }
    const currency = receipt.currency ?? account?.currency ?? baseCurrency()
    const payeeId = mockPayeeId(db, input.payee_name ?? receipt.merchant)
    const tags = tagNames(db, input.tag_ids)
    const transactionIds: string[] = []
    const transferId = kind === 'transfer' ? newId() : null

    const pushTxn = (
      txnAccountId: string,
      amount: number,
      categoryId: string | null,
      comment: string | null,
      receiptItemId: string | null,
      txnKind: 'expense' | 'income' | 'transfer',
    ): string => {
      const txn = enrichTxn(db, {
        id: newId(),
        account_id: txnAccountId,
        category_id: categoryId,
        payee_id: payeeId,
        kind: txnKind,
        amount,
        currency,
        fx_rate: null,
        date,
        comment,
        transfer_id: transferId,
        tags,
      })
      db.transactions.push(txn)
      transactionIds.push(txn.id)
      if (receiptItemId !== null) {
        const item = db.receiptItems.find(
          (row) => row.id === receiptItemId && row.receipt_id === receipt.id,
        )
        if (item !== undefined) {
          item.matched_transaction_id = txn.id
        }
      }
      return txn.id
    }

    if (kind === 'transfer') {
      if (input.account_id === null || input.to_account_id === null) {
        throw new Error('Р”Р»СЏ РїРµСЂРµРІРѕРґР° РЅСѓР¶РЅС‹ СЃС‡С‘С‚-РёСЃС‚РѕС‡РЅРёРє Рё СЃС‡С‘С‚-РїРѕР»СѓС‡Р°С‚РµР»СЊ')
      }
      const from = findAccount(db, input.account_id)
      const to = findAccount(db, input.to_account_id)
      if (from.id === to.id) {
        throw new Error('РЎС‡РµС‚Р° РїРµСЂРµРІРѕРґР° РґРѕР»Р¶РЅС‹ СЂР°Р·Р»РёС‡Р°С‚СЊСЃСЏ')
      }
      pushTxn(from.id, -roundAmount(total, from.currency), null, input.comment, null, 'transfer')
      const rateFrom = rateOn(db, from.currency, baseCurrency(), date)
      const rateTo = rateOn(db, to.currency, baseCurrency(), date)
      const converted =
        from.currency === to.currency
          ? roundAmount(total, to.currency)
          : roundAmount(total * (rateFrom / rateTo), to.currency)
      pushTxn(to.id, converted, null, input.comment, null, 'transfer')
    } else if (input.splits.length > 0) {
      let sum = 0
      for (const split of input.splits) {
        const categoryId = mockCategoryId(db, split.category_id, split.new_category_name, kind)
        pushTxn(
          account!.id,
          roundAmount(split.amount, currency),
          categoryId,
          split.comment ?? input.comment,
          split.receipt_item_id,
          kind,
        )
        sum += split.amount
      }
      if (Math.abs(sum - total) > 0.01 * input.splits.length) {
        throw new Error(`РЎСѓРјРјР° СЃРїР»РёС‚Р° ${sum.toFixed(2)} в‰  РёС‚РѕРі С‡РµРєР° ${total.toFixed(2)}`)
      }
    } else {
      const categoryId = mockCategoryId(db, input.category_id, input.new_category_name, kind)
      const transactionId = pushTxn(account!.id, roundAmount(total, currency), categoryId, input.comment, null, kind)
      receipt.transaction_id = transactionId
      for (const item of db.receiptItems.filter((row) => row.receipt_id === receipt.id)) {
        item.matched_transaction_id = transactionId
      }
    }
    receipt.status = 'committed'
    receipt.total = roundAmount(total, currency)
    receipt.currency = currency
    receipt.purchased_at = date
    if (input.payee_name !== null && input.payee_name.trim().length > 0) {
      receipt.merchant = input.payee_name.trim()
    }
    receipt.transaction_id ??= transactionIds[0] ?? null
    receipt.match_json = JSON.stringify({ reason: 'manual_commit', transaction_ids: transactionIds })
    receipt.matched_at = new Date().toISOString()

    let ruleId: string | null = null
    if (input.create_rule) {
      const firstCategory = input.splits.length > 0
        ? mockCategoryId(db, input.splits[0].category_id, input.splits[0].new_category_name, kind)
        : kind === 'transfer'
          ? null
          : input.category_id
      const pattern =
        input.rule_pattern ??
        (input.payee_name !== null ? normalizeName(input.payee_name) : normalizeName(receipt.merchant ?? ''))
      if (pattern.length === 0) {
        throw new Error('РќРµР»СЊР·СЏ СЃРѕР·РґР°С‚СЊ РїСЂР°РІРёР»Рѕ Р±РµР· С€Р°Р±Р»РѕРЅР°/РїСЂРѕРґР°РІС†Р°')
      }
      const rule: RuleDto = {
        id: newId(),
        pattern,
        match_type: input.rule_match_type ?? 'fuzzy',
        category_id: firstCategory,
        account_id: input.account_id,
        priority: 10,
        created_from: receipt.id,
        tag_ids: [...input.tag_ids],
      }
      db.rules.push(rule)
      ruleId = rule.id
    }
    recalcBalances(db)
    writeDb(db)
    return {
      receipt_id: receipt.id,
      status: receipt.status,
      transaction_ids: transactionIds,
      rule_id: ruleId,
      batch: receipt.batch_id === null
        ? null
        : { batch_id: receipt.batch_id, status: 'committed', cloud_deleted: false, error: null },
      cloud_deleted: false,
      warnings: [],
    }
  },

  receiptReject(id: string): CommitResultDto {
    const db = readDb()
    const receipt = db.receipts.find((item) => item.id === id)
    if (receipt === undefined) {
      throw new Error(`Р§РµРє РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    receipt.status = 'rejected'
    receipt.match_json = JSON.stringify({ reason: 'rejected' })
    receipt.matched_at = new Date().toISOString()
    writeDb(db)
    return {
      receipt_id: id,
      status: 'rejected',
      transaction_ids: [],
      rule_id: null,
      batch: receipt.batch_id === null
        ? null
        : { batch_id: receipt.batch_id, status: 'committed', cloud_deleted: false, error: null },
      cloud_deleted: false,
      warnings: [],
    }
  },

  receiptImage(_id: string): string | null {
    return null
  },

  receiptLink(id: string, transactionId: string): CommitResultDto {
    const db = readDb()
    const receipt = db.receipts.find((item) => item.id === id)
    if (receipt === undefined) {
      throw new Error(`Р§РµРє РЅРµ РЅР°Р№РґРµРЅ: ${id}`)
    }
    const transaction = db.transactions.find((item) => item.id === transactionId)
    if (transaction === undefined) {
      throw new Error(`РћРїРµСЂР°С†РёСЏ РЅРµ РЅР°Р№РґРµРЅР°: ${transactionId}`)
    }
    if (transaction.kind !== 'expense') {
      throw new Error('РЎРІСЏР·Р°С‚СЊ С‡РµРє РјРѕР¶РЅРѕ С‚РѕР»СЊРєРѕ СЃ СЂР°СЃС…РѕРґРѕРј')
    }
    receipt.status = 'committed'
    receipt.transaction_id = transaction.id
    receipt.match_json = JSON.stringify({ reason: 'manual_link', transaction_id: transaction.id })
    receipt.matched_at = new Date().toISOString()
    for (const item of db.receiptItems.filter((row) => row.receipt_id === receipt.id)) {
      item.matched_transaction_id = transaction.id
    }
    writeDb(db)
    return {
      receipt_id: id,
      status: 'committed',
      transaction_ids: [transaction.id],
      rule_id: null,
      batch: receipt.batch_id === null
        ? null
        : { batch_id: receipt.batch_id, status: 'committed', cloud_deleted: false, error: null },
      cloud_deleted: false,
      warnings: [],
    }
  },

  rulesList(): RuleDto[] {
    const db = readDb()
    return [...db.rules].sort((a, b) => b.priority - a.priority).map((rule) => ({ ...rule }))
  },

  ruleAdd(input: NewRuleInput): RuleDto {
    const db = readDb()
    if (input.pattern.trim().length === 0) {
      throw new Error('РЁР°Р±Р»РѕРЅ РїСЂР°РІРёР»Р° РїСѓСЃС‚')
    }
    const rule: RuleDto = {
      id: newId(),
      pattern: input.pattern.trim(),
      match_type: input.match_type,
      category_id: input.category_id,
      account_id: input.account_id,
      priority: input.priority,
      created_from: input.created_from,
      tag_ids: [...input.tag_ids],
    }
    db.rules.push(rule)
    writeDb(db)
    return { ...rule }
  },

  ruleDelete(id: string): void {
    const db = readDb()
    db.rules = db.rules.filter((rule) => rule.id !== id)
    writeDb(db)
  },

  // --- РЎРїСЂРёРЅС‚ 8: РѕР±РЅРѕРІР»РµРЅРёСЏ, РґРёР°РіРЅРѕСЃС‚РёРєР°, Р±СЌРєР°РїС‹ (demo) ---

  appVersion(): string {
    return DEMO_VERSION
  },

  updateCheck(fromFile: string | null): UpdateInfo {
    const manual = fromFile !== null && fromFile.trim().length > 0
    return {
      available: false,
      current_version: DEMO_VERSION,
      manifest: {
        version: DEMO_VERSION,
        pub_date: new Date().toISOString(),
        notes: 'demo: РѕР±РЅРѕРІР»РµРЅРёР№ РЅРµС‚, СѓСЃС‚Р°РЅРѕРІРєР° РІ Р±СЂР°СѓР·РµСЂРµ РЅРµРґРѕСЃС‚СѓРїРЅР°',
        platforms: {
          'windows-x86_64': {
            url: 'https://example.invalid/finance-setup.exe',
            signature: '',
            sha256: '0'.repeat(64),
          },
        },
        mirrors: [],
      },
      source: manual ? 'manual' : 'github',
    }
  },

  updateApply(_fromFile: string | null): string {
    return 'demo: СѓСЃС‚Р°РЅРѕРІС‰РёРє РЅРµ Р·Р°РїСѓСЃРєР°Р»СЃСЏ (Р±СЂР°СѓР·РµСЂРЅС‹Р№ СЂРµР¶РёРј)'
  },

  updateSetSource(_name: UpdateSourceName): void {
    // demo: РєРѕРЅС„РёРі С…СЂР°РЅРёС‚СЃСЏ РІ localStorage, РїРѕСЂСЏРґРѕРє РёСЃС‚РѕС‡РЅРёРєРѕРІ РЅРµ РІР°Р¶РµРЅ
  },

  doctorRun(): DoctorReport {
    return {
      ok: true,
      checks: [
        { name: 'database', status: 'ok', details: 'integrity_check: ok (demo)' },
        { name: 'data_dir', status: 'ok', details: 'demo: localStorage РІРјРµСЃС‚Рѕ С„Р°Р№Р»РѕРІРѕР№ Р‘Р”' },
        { name: 'config', status: 'ok', details: `base_currency=${baseCurrency()}` },
        { name: 'cloud', status: 'ok', details: '0 config(s)' },
        { name: 'ocr_enabled', status: 'ok', details: 'demo: feature=false' },
        { name: 'tesseract', status: 'ok', details: 'demo: OCR РЅРµРґРѕСЃС‚СѓРїРµРЅ РІ Р±СЂР°СѓР·РµСЂРµ' },
        { name: 'ocr_package', status: 'ok', details: 'demo: finance_ocr РЅРµ С‚СЂРµР±СѓРµС‚СЃСЏ' },
        { name: 'rates', status: 'ok', details: `demo: 3 cached rate(s), latest ${today()}` },
        { name: 'update', status: 'ok', details: 'sources=github,vps,manual auto=false' },
        { name: 'backups', status: 'ok', details: 'demo: Р±СЌРєР°РїС‹ РЅРµРґРѕСЃС‚СѓРїРЅС‹ РІ Р±СЂР°СѓР·РµСЂРµ' },
      ],
    }
  },

  backupCreate(): string {
    const stamp = new Date().toISOString().replace(/[:.]/g, '-')
    return `backups/finance-backup-${stamp}.db (demo)`
  },

  backupRestore(path: string): string {
    const trimmed = path.trim()
    if (trimmed.length === 0) {
      throw new Error('РЈРєР°Р¶РёС‚Рµ РїСѓС‚СЊ Рє С„Р°Р№Р»Сѓ Р±СЌРєР°РїР°')
    }
    return (
      `Р‘СЌРєР°Рї ${trimmed} РїРѕРґРіРѕС‚РѕРІР»РµРЅ Рє РІРѕСЃСЃС‚Р°РЅРѕРІР»РµРЅРёСЋ (demo). ` +
      'Р’РѕСЃСЃС‚Р°РЅРѕРІР»РµРЅРёРµ РїСЂРёРјРµРЅРёС‚СЃСЏ РїСЂРё СЃР»РµРґСѓСЋС‰РµРј Р·Р°РїСѓСЃРєРµ вЂ” РїРµСЂРµР·Р°РїСѓСЃС‚РёС‚Рµ РїСЂРёР»РѕР¶РµРЅРёРµ.'
    )
  },
}

const RECEIPT_PENDING = ['recognized', 'needs_review', 'new_item', 'ocr_failed']

function receiptDate(receipt: ReceiptDto): string {
  const raw = receipt.purchased_at ?? receipt.created_at
  return raw.slice(0, 10)
}

function dayDistance(left: string, right: string): number {
  const a = Date.parse(`${left}T00:00:00Z`)
  const b = Date.parse(`${right}T00:00:00Z`)
  if (Number.isNaN(a) || Number.isNaN(b)) {
    return Number.POSITIVE_INFINITY
  }
  return Math.abs(a - b) / 86_400_000
}

function mockCandidates(db: MockDb, receipt: ReceiptDto): TxnCandidateDto[] {
  if (receipt.total === null) {
    return []
  }
  const total = receipt.total
  const date = receiptDate(receipt)
  const merchant = normalizeName(receipt.merchant ?? '')
  return db.transactions
    .filter(
      (txn) =>
        txn.kind === 'expense' &&
        txn.currency === (receipt.currency ?? 'RUB') &&
        Math.abs(txn.amount - total) <= 0.01 &&
        dayDistance(txn.date, date) <= 3,
    )
    .map((txn) => ({
      id: txn.id,
      date: txn.date,
      amount: txn.amount,
      currency: txn.currency,
      payee_name: txn.payee_name,
      similarity:
        merchant.length > 0 && txn.payee_name !== null
          ? normalizeName(txn.payee_name).includes(merchant) ||
            merchant.includes(normalizeName(txn.payee_name))
            ? 0.95
            : 0.3
          : 0,
    }))
    .sort((a, b) => b.similarity - a.similarity)
}

function mockSuggestedRule(db: MockDb, receipt: ReceiptDto): RuleDto | null {
  const merchant = normalizeName(receipt.merchant ?? '')
  if (merchant.length === 0) {
    return null
  }
  const rule = db.rules.find((item) => {
    const pattern = normalizeName(item.pattern)
    return pattern.length > 0 && (merchant.includes(pattern) || pattern.includes(merchant))
  })
  return rule === undefined ? null : { ...rule }
}

function mockPayeeId(db: MockDb, name: string | null): string | null {
  if (name === null || name.trim().length === 0) {
    return null
  }
  const normalized = normalizeName(name)
  const existing = db.payees.find((payee) => payee.name_normalized === normalized)
  if (existing !== undefined) {
    return existing.id
  }
  const payee: PayeeDto = {
    id: newId(),
    name: name.trim(),
    name_normalized: normalized,
    inn: null,
  }
  db.payees.push(payee)
  return payee.id
}

function mockCategoryId(
  db: MockDb,
  categoryId: string | null,
  newCategoryName: string | null,
  kind: 'expense' | 'income' | 'transfer',
): string | null {
  if (categoryId !== null) {
    return categoryId
  }
  if (newCategoryName === null || newCategoryName.trim().length === 0) {
    return null
  }
  if (kind === 'transfer') {
    throw new Error('РџРµСЂРµРІРѕРґ РЅРµ РјРѕР¶РµС‚ РёРјРµС‚СЊ РєР°С‚РµРіРѕСЂРёСЋ')
  }
  const name = newCategoryName.trim()
  const existing = db.categories.find(
    (category) => category.name.toLowerCase() === name.toLowerCase() && category.kind === kind,
  )
  if (existing !== undefined) {
    return existing.id
  }
  const category: CategoryDto = {
    id: newId(),
    name,
    kind,
    parent_id: null,
    color: null,
  }
  db.categories.push(category)
  return category.id
}
