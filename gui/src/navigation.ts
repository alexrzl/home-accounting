export interface NavItem {
  path: string
  label: string
  shortLabel: string
  symbol: string
}

export const navItems: NavItem[] = [
  { path: '/', label: 'Дашборд', shortLabel: 'Главная', symbol: '◧' },
  { path: '/accounts', label: 'Счета', shortLabel: 'Счета', symbol: '▤' },
  { path: '/transactions', label: 'Операции', shortLabel: 'Операции', symbol: '⇄' },
  { path: '/receipts', label: 'Чеки', shortLabel: 'Чеки', symbol: '🧾' },
  { path: '/import', label: 'Импорт', shortLabel: 'Импорт', symbol: '⇪' },
  { path: '/categories', label: 'Категории', shortLabel: 'Категории', symbol: '❖' },
  { path: '/directory', label: 'Справочники', shortLabel: 'Справочники', symbol: '⚏' },
  { path: '/rates', label: 'Курсы валют', shortLabel: 'Курсы', symbol: '¤' },
  { path: '/cloud', label: 'Облако', shortLabel: 'Облако', symbol: '☁' },
  { path: '/budgets', label: 'Бюджеты', shortLabel: 'Бюджеты', symbol: '◔' },
  { path: '/reports', label: 'Отчёты', shortLabel: 'Отчёты', symbol: '◫' },
  { path: '/settings', label: 'Настройки', shortLabel: 'Настройки', symbol: '⚙' },
]

export const bottomNavItems: NavItem[] = navItems.filter((item) =>
  ['/', '/transactions', '/receipts', '/accounts', '/cloud', '/reports'].includes(item.path),
)