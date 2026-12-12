<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { RouterLink } from 'vue-router'
import AppIcon from './AppIcon.vue'
import { navItems } from '../navigation'
import { appVersion } from '../services/backend'
import { useUiStore } from '../stores/ui'

const ui = useUiStore()
const version = ref('')

function onNavigate(): void {
  ui.closeDrawer()
}

onMounted(async () => {
  try {
    version.value = await appVersion()
  } catch {
    // версия — вспомогательная подпись, без тоста
  }
})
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
    <div v-if="version.length > 0" class="app-nav-version">Finance v{{ version }}</div>
  </nav>
</template>
