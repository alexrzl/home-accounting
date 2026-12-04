<script setup lang="ts">
import ProgressBar from 'primevue/progressbar'
import Skeleton from 'primevue/skeleton'
</script>

<template>
  <section class="section-stub">
    <h1>Дашборд</h1>
    <p class="section-stub-description">
      Заглушка спринта 0. Метрики за месяц появятся в спринте 7.
    </p>
    <div class="section-stub-grid">
      <div v-for="n in 3" :key="n" class="section-stub-card">
        <Skeleton width="60%" height="1.25rem" />
        <Skeleton width="100%" height="4rem" />
        <Skeleton width="40%" height="1rem" />
      </div>
    </div>
    <div class="dashboard-progress-demo">
      <h2>Демо ProgressBar</h2>
      <p class="section-stub-description">
        Демонстрация компонента PrimeVue (не финансовые данные).
      </p>
      <ProgressBar :value="40" />
    </div>
    <Skeleton width="100%" height="8rem" />
  </section>
</template>