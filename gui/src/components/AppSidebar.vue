<script setup lang="ts">
import { RouterLink } from 'vue-router'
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
      <span class="app-nav-symbol" aria-hidden="true">{{ item.symbol }}</span>
      <span>{{ item.label }}</span>
    </RouterLink>
  </nav>
</template>