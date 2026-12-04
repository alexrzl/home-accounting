<script setup lang="ts">
import Button from 'primevue/button'
import { useUiStore } from '../stores/ui'

const ui = useUiStore()
</script>

<template>
  <header class="app-header">
    <Button
      class="header-menu-button"
      text
      aria-label="Открыть меню"
      @click="ui.drawerVisible = true"
    >
      ☰
    </Button>
    <Button
      class="header-sidebar-button"
      text
      :aria-label="ui.sidebarOpen ? 'Скрыть сайдбар' : 'Показать сайдбар'"
      @click="ui.toggleSidebar()"
    >
      ⟨
    </Button>
    <span class="app-title">Finance</span>
    <span class="header-spacer" />
    <Button
      text
      :aria-label="ui.theme === 'dark' ? 'Включить светлую тему' : 'Включить тёмную тему'"
      @click="ui.toggleTheme()"
    >
      {{ ui.theme === 'dark' ? '☀ Светлая' : '☾ Тёмная' }}
    </Button>
  </header>
</template>