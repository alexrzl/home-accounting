export interface NavItem {
  path: string
  label: string
  shortLabel: string
  /** id иконки без префикса: рендерится как <AppIcon :name="item.icon" /> (#fi-…). */
  icon: string
}

export const navItems: NavItem[] = [
  { path: '/', label: 'Дашборд', shortLabel: 'Главная', icon: 'dashboard' },
  { path: '/accounts', label: 'Счета', shortLabel: 'Счета', icon: 'accounts' },
  { path: '/transactions', label: 'Операции', shortLabel: 'Операции', icon: 'transactions' },
  { path: '/receipts', label: 'Чеки', shortLabel: 'Чеки', icon: 'receipt' },
  { path: '/import', label: 'Импорт', shortLabel: 'Импорт', icon: 'import' },
  { path: '/categories', label: 'Категории', shortLabel: 'Категории', icon: 'categories' },
  { path: '/directory', label: 'Справочники', shortLabel: 'Справочники', icon: 'directory' },
  { path: '/rates', label: 'Курсы валют', shortLabel: 'Курсы', icon: 'rates' },
  { path: '/cloud', label: 'Облако', shortLabel: 'Облако', icon: 'cloud' },
  { path: '/budgets', label: 'Бюджеты', shortLabel: 'Бюджеты', icon: 'budgets' },
  { path: '/reports', label: 'Отчёты', shortLabel: 'Отчёты', icon: 'reports' },
  { path: '/settings', label: 'Настройки', shortLabel: 'Настройки', icon: 'settings' },
]

export const bottomNavItems: NavItem[] = navItems.filter((item) =>
  ['/', '/transactions', '/receipts', '/accounts', '/cloud', '/reports'].includes(item.path),
)
