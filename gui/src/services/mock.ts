import type {
  AccountAddInput,
  AccountDto,
  AccountUpdateInput,
  BalancesDto,
  CategoryAddInput,
  CategoryDto,
  CategoryUpdateInput,
  CloudAddInput,
  CloudConfigRow,
  CloudProviderKind,
  NewTxn,
  PairDto,
  PayeeAddInput,
  PayeeDto,
  PayeeUpdateInput,
  RateDto,
  RateSetInput,
  TagDto,
  TransferInput,
  TxnDto,
  TxnFilter,
  TxnUpdateInput,
} from './types'
import { roundAmount, roundRate } from '../utils/money'

const DB_KEY = 'finance.mock.db'
const CONFIG_KEY = 'finance.config'

interface MockDb {
  accounts: AccountDto[]
  categories: CategoryDto[]
  tags: TagDto[]
  payees: PayeeDto[]
  transactions: TxnDto[]
  rates: RateDto[]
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

function seedDb(): MockDb {
  const cash: AccountDto = {
    id: newId(),
    name: 'Наличные',
    kind: 'cash',
    currency: 'RUB',
    initial_balance: 5000,
    is_archived: false,
    balance: 5000,
  }
  const card: AccountDto = {
    id: newId(),
    name: 'Карта банка',
    kind: 'card',
    currency: 'RUB',
    initial_balance: 42000,
    is_archived: false,
    balance: 42000,
  }
  const usd: AccountDto = {
    id: newId(),
    name: 'Валютный счёт (demo)',
    kind: 'bank',
    currency: 'USD',
    initial_balance: 300,
    is_archived: false,
    balance: 300,
  }
  const salary: CategoryDto = {
    id: newId(),
    name: 'Зарплата',
    kind: 'income',
    parent_id: null,
    color: '#22c55e',
  }
  const food: CategoryDto = {
    id: newId(),
    name: 'Еда',
    kind: 'expense',
    parent_id: null,
    color: '#f97316',
  }
  const groceries: CategoryDto = {
    id: newId(),
    name: 'Продукты',
    kind: 'expense',
    parent_id: food.id,
    color: null,
  }
  const transport: CategoryDto = {
    id: newId(),
    name: 'Транспорт',
    kind: 'expense',
    parent_id: null,
    color: '#3b82f6',
  }
  const tagFood: TagDto = { id: newId(), name: 'еда' }
  const tagRegular: TagDto = { id: newId(), name: 'регулярные' }
  const payeeShop: PayeeDto = {
    id: newId(),
    name: 'ООО «Ромашка»',
    name_normalized: normalizeName('ООО «Ромашка»'),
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
      comment: 'demo: аванс',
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
      comment: 'demo: продукты на неделю',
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
      comment: 'demo: метро',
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
      comment: 'demo: снятие наличных',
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
      comment: 'demo: снятие наличных',
      transfer_id: transferId,
      tags: [],
    },
  ]
  const rates: RateDto[] = [
    { date, base: 'RUB', quote: 'USD', rate: 92.5, source: 'demo' },
    { date, base: 'RUB', quote: 'EUR', rate: 100.2, source: 'demo' },
    { date, base: 'RUB', quote: 'CNY', rate: 12.7, source: 'demo' },
  ]
  return {
    accounts: [cash, card, usd],
    categories: [salary, food, groceries, transport],
    tags: [tagFood, tagRegular],
    payees: [payeeShop],
    transactions,
    rates,
  }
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
  // Старые версии mock-БД хранили expense отрицательным; core — положительным.
  for (const txn of db.transactions) {
    if (txn.kind === 'expense') {
      txn.amount = Math.abs(txn.amount)
    }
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
    throw new Error(`Счёт не найден: ${id}`)
  }
  return account
}

function findCategory(db: MockDb, id: string): CategoryDto {
  const category = db.categories.find((item) => item.id === id)
  if (category === undefined) {
    throw new Error(`Категория не найдена: ${id}`)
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

// --- Облако (Спринт 2): конфиги только в памяти, токены не в localStorage ---

interface MockPairingPayload {
  schema_version: number
  provider: CloudProviderKind
  url: string
  root: string
  token?: string
  family_key_b64: string
}

// 64 hex-символа — заглушка семейного ключа (в core это base64 32B)
const DEMO_FAMILY_KEY = '0123456789abcdef'.repeat(4)

const mockCloud: { seq: number; rows: CloudConfigRow[]; tokens: Map<string, string> } = {
  seq: 0,
  rows: [],
  tokens: new Map(),
}

function findCloudRow(id: string): CloudConfigRow {
  const row = mockCloud.rows.find((item) => item.id === id)
  if (row === undefined) {
    throw new Error(`Облачный конфиг не найден: ${id}`)
  }
  return row
}

// Курс НА ДАТУ из кэша mock (как cache_get в core); без курса — понятная ошибка.
function rateOn(db: MockDb, quote: string, base: string, date: string): number {
  if (quote === base) {
    return 1
  }
  const row = db.rates.find(
    (rate) => rate.base === base && rate.quote === quote && rate.date === date,
  )
  if (row === undefined) {
    throw new Error(
      `Нет курса ${quote} к ${base} на ${date}: загрузите курсы или введите курс вручную`,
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
        throw new Error('Родительская категория должна быть того же типа')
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
      throw new Error('Категория не может быть родителем самой себя')
    }
    if (input.parent_id !== null) {
      const parent = findCategory(db, input.parent_id)
      if (parent.kind !== input.kind) {
        throw new Error('Родительская категория должна быть того же типа')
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
      throw new Error('Нельзя удалить категорию с подкатегориями')
    }
    if (db.transactions.some((txn) => txn.category_id === id)) {
      throw new Error('Категория используется в операциях')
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
      throw new Error('Название тега не может быть пустым')
    }
    if (db.tags.some((tag) => normalizeName(tag.name) === normalizeName(trimmed))) {
      throw new Error('Такой тег уже существует')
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
      throw new Error(`Тег не найден: ${id}`)
    }
    const trimmed = name.trim()
    if (trimmed.length === 0 || trimmed.includes(';')) {
      throw new Error('Название тега не может быть пустым или содержать «;»')
    }
    if (
      db.tags.some(
        (item) => item.id !== id && normalizeName(item.name) === normalizeName(trimmed),
      )
    ) {
      throw new Error('Такой тег уже существует')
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
      throw new Error(`Тег не найден: ${id}`)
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
      throw new Error(`Получатель не найден: ${input.id}`)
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
      throw new Error(`Получатель не найден: ${id}`)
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
      throw new Error('Нельзя добавить операцию по архивному счёту')
    }
    if (!Number.isFinite(input.amount) || input.amount <= 0) {
      throw new Error('Сумма операции должна быть положительным конечным числом')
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
      throw new Error('Счёт отправителя и получателя должны различаться')
    }
    if (!Number.isFinite(input.amount) || input.amount <= 0) {
      throw new Error('Сумма перевода должна быть положительным конечным числом')
    }
    const from = findAccount(db, input.from_account_id)
    const to = findAccount(db, input.to_account_id)
    if (from.is_archived || to.is_archived) {
      throw new Error('Нельзя перевести на архивный счёт или с него')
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
      throw new Error(`Операция не найдена: ${input.id}`)
    }
    if (txn.kind === 'transfer') {
      if (Math.abs(input.amount - Math.abs(txn.amount)) > 1e-9 || input.date !== txn.date) {
        throw new Error('У перевода можно изменить только комментарий и теги')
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
      throw new Error('Сумма операции должна быть положительным конечным числом')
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
      throw new Error('Курс должен быть положительным конечным числом')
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
      throw new Error('провайдер недоступен')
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
}
