export interface CurrencyOption {
    label: string
    value: string
}

/** Валюты, которые предлагаются в визарде первого запуска и в «Настройках». */
export const currencyOptions: CurrencyOption[] = [
    { label: 'RUB — российский рубль', value: 'RUB' },
    { label: 'USD — доллар США', value: 'USD' },
    { label: 'EUR — евро', value: 'EUR' },
    { label: 'KZT — тенге', value: 'KZT' },
    { label: 'BYN — белорусский рубль', value: 'BYN' },
    { label: 'UAH — гривна', value: 'UAH' },
    { label: 'GEL — лари', value: 'GEL' },
    { label: 'AMD — драм', value: 'AMD' },
    { label: 'TRY — лира', value: 'TRY' },
    { label: 'CNY — юань', value: 'CNY' },
    { label: 'GBP — фунт', value: 'GBP' },
    { label: 'CHF — франк', value: 'CHF' },
]
