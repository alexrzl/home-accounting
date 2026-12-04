<script setup lang="ts">
import { watch } from 'vue'
import { useRoute } from 'vue-router'
import Drawer from 'primevue/drawer'
import Toast from 'primevue/toast'
import AppHeader from './components/AppHeader.vue'
import AppSidebar from './components/AppSidebar.vue'
import AppBottomNav from './components/AppBottomNav.vue'
import { useUiStore } from './stores/ui'

const ui = useUiStore()
const route = useRoute()

watch(
  () => route.fullPath,
  () => {
    ui.closeDrawer()
  },
)
</script>

<template>
  <div class="app-shell">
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
        <RouterView />
      </main>
    </div>
    <AppBottomNav />
  </div>
</template>