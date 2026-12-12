<script setup lang="ts">
import { RouterLink } from 'vue-router'
import AppIcon from './AppIcon.vue'
import { bottomNavItems } from '../navigation'
import { useUiStore } from '../stores/ui'

const ui = useUiStore()
</script>

<template>
  <nav class="bottom-nav" aria-label="Быстрая навигация">
    <RouterLink
      v-for="item in bottomNavItems"
      :key="item.path"
      :to="item.path"
      class="bottom-nav-link"
      active-class="bottom-nav-link-active"
    >
      <AppIcon class="bottom-nav-icon" :name="item.icon" :size="18" />
      <span>{{ item.shortLabel }}</span>
    </RouterLink>
    <button type="button" class="bottom-nav-link" @click="ui.drawerVisible = true">
      <AppIcon class="bottom-nav-icon" name="menu" :size="18" />
      <span>Меню</span>
    </button>
  </nav>
</template>
