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

export type CloudProviderKind = 'local' | 'webdav' | 's3'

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

export interface PairDto {
  payload: string
  qr_svg_base64: string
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
