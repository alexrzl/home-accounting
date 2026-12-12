<script setup lang="ts">
import Button from 'primevue/button'
import AppIcon from './AppIcon.vue'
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
      <AppIcon name="menu" :size="20" />
    </Button>
    <Button
      class="header-sidebar-button"
      text
      :aria-label="ui.sidebarOpen ? 'Скрыть сайдбар' : 'Показать сайдбар'"
      @click="ui.toggleSidebar()"
    >
      <AppIcon name="sidebar" :size="20" />
    </Button>
    <span class="app-title">Finance</span>
    <span class="header-spacer" />
    <Button
      text
      :aria-label="ui.theme === 'dark' ? 'Включить светлую тему' : 'Включить тёмную тему'"
      @click="ui.toggleTheme()"
    >
      <AppIcon :name="ui.theme === 'dark' ? 'sun' : 'moon'" :size="20" />
      <span>{{ ui.theme === 'dark' ? 'Светлая' : 'Тёмная' }}</span>
    </Button>
  </header>
</template>
