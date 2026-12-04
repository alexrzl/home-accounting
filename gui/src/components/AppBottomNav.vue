<script setup lang="ts">
import { RouterLink } from 'vue-router'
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
      <span class="bottom-nav-symbol" aria-hidden="true">{{ item.symbol }}</span>
      <span>{{ item.shortLabel }}</span>
    </RouterLink>
    <button type="button" class="bottom-nav-link" @click="ui.drawerVisible = true">
      <span class="bottom-nav-symbol" aria-hidden="true">☰</span>
      <span>Меню</span>
    </button>
  </nav>
</template>