import { createRouter, createWebHistory } from 'vue-router'
import { useConfigStore } from '../stores/config'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'dashboard', component: () => import('../views/DashboardView.vue') },
    { path: '/accounts', name: 'accounts', component: () => import('../views/AccountsView.vue') },
    {
      path: '/transactions',
      name: 'transactions',
      component: () => import('../views/TransactionsView.vue'),
    },
    { path: '/receipts', name: 'receipts', component: () => import('../views/ReceiptsView.vue') },
    { path: '/import', name: 'import', component: () => import('../views/ImportView.vue') },
    {
      path: '/categories',
      name: 'categories',
      component: () => import('../views/CategoriesView.vue'),
    },
    {
      path: '/directory',
      name: 'directory',
      component: () => import('../views/DirectoryView.vue'),
    },
    { path: '/rates', name: 'rates', component: () => import('../views/RatesView.vue') },
    { path: '/cloud', name: 'cloud', component: () => import('../views/CloudView.vue') },
    { path: '/budgets', name: 'budgets', component: () => import('../views/BudgetsView.vue') },
    { path: '/reports', name: 'reports', component: () => import('../views/ReportsView.vue') },
    { path: '/settings', name: 'settings', component: () => import('../views/SettingsView.vue') },
    { path: '/wizard', name: 'wizard', component: () => import('../views/WizardView.vue') },
  ],
})

router.beforeEach(async (to) => {
  const configStore = useConfigStore()
  if (!configStore.loaded) {
    await configStore.load()
  }
  const config = configStore.config
  if (config !== null && !config.first_run_done && to.name !== 'wizard') {
    return { name: 'wizard' }
  }
  if (
    config !== null &&
    config.first_run_done &&
    to.name === 'wizard' &&
    to.query.reopen !== '1'
  ) {
    return { name: 'dashboard' }
  }
  return true
})

export default router
