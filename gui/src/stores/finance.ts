import { defineStore } from 'pinia'
import { ref } from 'vue'
import { accountsList, categoriesList, payeesList, tagsList } from '../services/backend'
import type { AccountDto, CategoryDto, PayeeDto, TagDto } from '../services/types'

export const useFinanceStore = defineStore('finance', () => {
  const accounts = ref<AccountDto[]>([])
  const categories = ref<CategoryDto[]>([])
  const tags = ref<TagDto[]>([])
  const payees = ref<PayeeDto[]>([])

  async function loadAccounts(): Promise<void> {
    accounts.value = await accountsList()
  }

  async function loadCategories(): Promise<void> {
    categories.value = await categoriesList()
  }

  async function loadTags(): Promise<void> {
    tags.value = await tagsList()
  }

  async function loadPayees(): Promise<void> {
    payees.value = await payeesList()
  }

  async function loadAll(): Promise<void> {
    await Promise.all([loadAccounts(), loadCategories(), loadTags(), loadPayees()])
  }

  return { accounts, categories, tags, payees, loadAccounts, loadCategories, loadTags, loadPayees, loadAll }
})
