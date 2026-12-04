import type { AccountKind, CategoryKind, TxnKind } from '../services/types'
import { minorExponent } from './money'

export const accountKindLabels: Record<AccountKind, string> = {
  cash: 'Наличные',
  bank: 'Банковский счёт',
  card: 'Карта',
  invest: 'Инвестиции',
}

export const categoryKindLabels: Record<CategoryKind, string> = {
  income: 'Доход',
  expense: 'Расход',
}

export const txnKindLabels: Record<TxnKind, string> = {
  income: 'Доход',
  expense: 'Расход',
  transfer: 'Перевод',
}

export function formatMoney(value: number, currency: string): string {
  const digits = minorExponent(currency)
  const formatted = value.toLocaleString('ru-RU', {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  })
  return `${formatted} ${currency}`
}

// Core хранит expense положительным; знак «−» появляется только при отображении.
// Math.abs покрывает и оптимистичную строку (уже отрицательную), и DTO сервера.
export function txnDisplayAmount(kind: TxnKind, amount: number): number {
  return kind === 'expense' ? -Math.abs(amount) : amount
}

export function formatNumber(value: number, maxDigits = 2): string {
  return value.toLocaleString('ru-RU', {
    minimumFractionDigits: 2,
    maximumFractionDigits: maxDigits,
  })
}

export function todayString(): string {
  return toDateString(new Date()) ?? ''
}

export function toDate(value: string | null): Date | null {
  if (value === null || value.length === 0) {
    return null
  }
  const [year, month, day] = value.split('-').map(Number)
  return new Date(year, month - 1, day)
}

export function toDateString(value: Date | null): string | null {
  if (value === null || Number.isNaN(value.getTime())) {
    return null
  }
  const month = String(value.getMonth() + 1).padStart(2, '0')
  const day = String(value.getDate()).padStart(2, '0')
  return `${value.getFullYear()}-${month}-${day}`
}
