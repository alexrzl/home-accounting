import { defineStore } from 'pinia'
import { ref } from 'vue'

export type UiTheme = 'light' | 'dark'

const THEME_KEY = 'finance.ui.theme'
const SIDEBAR_KEY = 'finance.ui.sidebar'

function readTheme(): UiTheme {
  return localStorage.getItem(THEME_KEY) === 'dark' ? 'dark' : 'light'
}

function readSidebar(): boolean {
  return localStorage.getItem(SIDEBAR_KEY) !== 'closed'
}

function applyThemeClass(theme: UiTheme): void {
  document.documentElement.classList.toggle('app-dark', theme === 'dark')
}

export const useUiStore = defineStore('ui', () => {
  const theme = ref<UiTheme>(readTheme())
  const sidebarOpen = ref<boolean>(readSidebar())
  const drawerVisible = ref(false)

  applyThemeClass(theme.value)

  function setTheme(next: UiTheme): void {
    theme.value = next
    localStorage.setItem(THEME_KEY, next)
    applyThemeClass(next)
  }

  function toggleTheme(): void {
    setTheme(theme.value === 'dark' ? 'light' : 'dark')
  }

  function toggleSidebar(): void {
    sidebarOpen.value = !sidebarOpen.value
    localStorage.setItem(SIDEBAR_KEY, sidebarOpen.value ? 'open' : 'closed')
  }

  function closeDrawer(): void {
    drawerVisible.value = false
  }

  return { theme, sidebarOpen, drawerVisible, setTheme, toggleTheme, toggleSidebar, closeDrawer }
})