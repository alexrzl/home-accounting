<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import Button from 'primevue/button'
import Skeleton from 'primevue/skeleton'
import { useToast } from 'primevue/usetoast'
import { useConfigStore } from '../stores/config'
import { useUiStore } from '../stores/ui'

interface WizardStep {
  key: string
  label: string
  hint: string
}

const steps: WizardStep[] = [
  { key: 'language', label: 'Язык', hint: 'Выбор языка интерфейса (заглушка спринта 0).' },
  { key: 'theme', label: 'Тема', hint: 'Выбор темы оформления (заглушка спринта 0).' },
  { key: 'currency', label: 'Валюта', hint: 'Базовая валюта учёта (заглушка спринта 0).' },
  { key: 'accounts', label: 'Счета', hint: 'Создание первых счетов (заглушка спринта 0).' },
  { key: 'cloud', label: 'Облако', hint: 'Настройка облачного транспорта (заглушка спринта 0).' },
  { key: 'pairing', label: 'Pairing', hint: 'Сопряжение с Android по QR (заглушка спринта 0).' },
  { key: 'demo', label: 'Демо-импорт', hint: 'Демонстрационный импорт (заглушка спринта 0).' },
]

const router = useRouter()
const toast = useToast()
const configStore = useConfigStore()
const ui = useUiStore()

const activeIndex = ref(0)
const finishing = ref(false)

const activeStep = computed<WizardStep>(() => steps[activeIndex.value])
const isLastStep = computed(() => activeIndex.value === steps.length - 1)

function back(): void {
  if (activeIndex.value > 0) {
    activeIndex.value -= 1
  }
}

function next(): void {
  if (!isLastStep.value) {
    activeIndex.value += 1
  }
}

async function chooseTheme(theme: 'light' | 'dark'): Promise<void> {
  ui.setTheme(theme)
  try {
    await configStore.set('theme', theme)
  } catch (cause: unknown) {
    toast.add({
      severity: 'error',
      summary: 'Не удалось сохранить тему',
      detail: cause instanceof Error ? cause.message : String(cause),
      life: 5000,
    })
  }
}

async function finish(): Promise<void> {
  finishing.value = true
  try {
    await configStore.set('first_run_done', 'true')
    toast.add({
      severity: 'success',
      summary: 'Настройка завершена',
      detail: 'Добро пожаловать в Finance.',
      life: 3000,
    })
    await router.replace({ name: 'dashboard' })
  } catch (cause: unknown) {
    toast.add({
      severity: 'error',
      summary: 'Не удалось завершить настройку',
      detail: cause instanceof Error ? cause.message : String(cause),
      life: 5000,
    })
  } finally {
    finishing.value = false
  }
}
</script>

<template>
  <section class="wizard">
    <h1>Первый запуск</h1>
    <ol class="wizard-stepper" aria-label="Шаги настройки">
      <li
        v-for="(step, index) in steps"
        :key="step.key"
        class="wizard-stepper-item"
        :class="{
          'wizard-stepper-active': index === activeIndex,
          'wizard-stepper-done': index < activeIndex,
        }"
        :aria-current="index === activeIndex ? 'step' : undefined"
      >
        <span class="wizard-stepper-number">{{ index + 1 }}</span>
        <span class="wizard-stepper-label">{{ step.label }}</span>
      </li>
    </ol>

    <div class="wizard-body">
      <h2>{{ activeStep.label }}</h2>
      <p class="wizard-hint">{{ activeStep.hint }}</p>
      <div v-if="activeStep.key === 'theme'" class="wizard-theme-choice">
        <Button
          :outlined="ui.theme !== 'light'"
          label="Светлая"
          @click="chooseTheme('light')"
        />
        <Button
          :outlined="ui.theme !== 'dark'"
          label="Тёмная"
          @click="chooseTheme('dark')"
        />
      </div>
      <div v-else class="wizard-placeholder">
        <Skeleton width="50%" height="1.25rem" />
        <Skeleton width="100%" height="5rem" />
        <Skeleton width="70%" height="1rem" />
      </div>
    </div>

    <div class="wizard-actions">
      <Button label="Назад" outlined :disabled="activeIndex === 0 || finishing" @click="back" />
      <Button
        v-if="!isLastStep"
        label="Далее"
        @click="next"
      />
      <Button
        v-else
        label="Завершить"
        :loading="finishing"
        @click="finish"
      />
    </div>
  </section>
</template>