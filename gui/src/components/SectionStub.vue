<script setup lang="ts">
import Skeleton from 'primevue/skeleton'

defineProps<{
  title: string
  description: string
}>()
</script>

<template>
  <section class="section-stub">
    <h1>{{ title }}</h1>
    <p class="section-stub-description">{{ description }}</p>
    <div class="section-stub-grid">
      <div v-for="n in 3" :key="n" class="section-stub-card">
        <Skeleton width="60%" height="1.25rem" />
        <Skeleton width="100%" height="4rem" />
        <Skeleton width="40%" height="1rem" />
      </div>
    </div>
    <Skeleton width="100%" height="8rem" />
  </section>
</template>