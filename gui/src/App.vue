<script setup lang="ts">
import { watch } from 'vue'
import { useRoute } from 'vue-router'
import Drawer from 'primevue/drawer'
import Message from 'primevue/message'
import Toast from 'primevue/toast'
import AppHeader from './components/AppHeader.vue'
import AppSidebar from './components/AppSidebar.vue'
import AppBottomNav from './components/AppBottomNav.vue'
import AppSprite from './components/AppSprite.vue'
import { isTauri } from './services/backend'
import { useUiStore } from './stores/ui'

const ui = useUiStore()
const route = useRoute()
const demoMode = !isTauri()

watch(
  () => route.fullPath,
  () => {
    ui.closeDrawer()
  },
)
</script>

<template>
  <div class="app-shell">
    <AppSprite />
    <Toast />
    <AppHeader />
    <div class="app-body">
      <aside v-if="ui.sidebarOpen" class="app-sidebar">
        <AppSidebar />
      </aside>
      <Drawer v-model:visible="ui.drawerVisible" header="Разделы" class="app-drawer">
        <AppSidebar />
      </Drawer>
      <main class="app-main">
        <Message v-if="demoMode" severity="info" :closable="false" class="demo-banner">
          Демо-режим: Rust-бэкенд не обнаружен, данные хранятся в localStorage браузера.
        </Message>
        <RouterView />
      </main>
    </div>
    <AppBottomNav />
  </div>
</template>