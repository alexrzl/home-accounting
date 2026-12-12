<script setup lang="ts">
import { RouterLink } from 'vue-router'
import AppIcon from './AppIcon.vue'
import { navItems } from '../navigation'
import { useUiStore } from '../stores/ui'

const ui = useUiStore()

function onNavigate(): void {
  ui.closeDrawer()
}
</script>

<template>
  <nav class="app-nav" aria-label="Разделы">
    <RouterLink
      v-for="item in navItems"
      :key="item.path"
      :to="item.path"
      class="app-nav-link"
      active-class="app-nav-link-active"
      @click="onNavigate"
    >
      <AppIcon class="app-nav-icon" :name="item.icon" :size="20" />
      <span>{{ item.label }}</span>
    </RouterLink>
  </nav>
</template>
