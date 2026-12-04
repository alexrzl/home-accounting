// Зеркало core/src/money.rs (docs/DECISIONS.md §2): экспоненты ISO 4217,
// ROUND_HALF_UP с epsilon-коррекцией (double хранит 2.675 как 2.6749999…).

const MINOR_EXPONENTS: Record<string, number> = {
  RUB: 2,
  USD: 2,
  EUR: 2,
  JPY: 0,
  KWD: 3,
  BHD: 3,
}

export function minorExponent(currency: string): number {
  return MINOR_EXPONENTS[currency.trim().toUpperCase()] ?? 2
}

export function roundAmount(value: number, currency: string): number {
  const factor = 10 ** minorExponent(currency)
  const scaled = value * factor
  const magnitude = Math.floor(Math.abs(scaled) + 0.5 + 1e-9 * factor)
  return (scaled < 0 ? -magnitude : magnitude) / factor
}

export function roundRate(rate: number): number {
  const scaled = rate * 1e8
  const magnitude = Math.floor(Math.abs(scaled) + 0.5 + 1e-7)
  return (scaled < 0 ? -magnitude : magnitude) / 1e8
}