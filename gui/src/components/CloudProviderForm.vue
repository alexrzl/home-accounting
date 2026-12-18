<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Button from 'primevue/button'
import InputText from 'primevue/inputtext'
import Password from 'primevue/password'
import Select from 'primevue/select'
import { useToast } from 'primevue/usetoast'
import {
  cloudAdd,
  openExternalUrl,
  yandexOAuthAuthorizeUrl,
  yandexOAuthExchange,
} from '../services/backend'
import { errorMessage } from '../services/types'
import type { CloudConfigRow, CloudProviderKind } from '../services/types'
import {
  cloudAuthOptions,
  cloudProviderLabels,
  cloudProviderHints,
  cloudProviderOptions,
} from '../utils/cloud'

const props = withDefaults(
  defineProps<{
    initialProvider?: CloudProviderKind
    submitLabel?: string
    showCancel?: boolean
  }>(),
  {
    initialProvider: 'webdav',
    submitLabel: 'Сохранить',
    showCancel: false,
  }
)

const emit = defineEmits<{
  saved: [row: CloudConfigRow]
  cancel: []
}>()

const toast = useToast()

const form = ref({
  provider: props.initialProvider,
  url: props.initialProvider === 'yandex' ? 'https://cloud-api.yandex.net' : '',
  root: '',
  token: '',
  auth: 'basic' as 'basic' | 'oauth',
  clientId: '',
  clientSecret: '',
  code: '',
})

const saving = ref(false)
const oauthBusy = ref(false)
const oauthUrl = ref('')

const isYandexRest = computed<boolean>(() => form.value.provider === 'yandex')
const isYandexOAuth = computed<boolean>(
  () =>
    isYandexRest.value ||
    (form.value.provider === 'webdav' && form.value.auth === 'oauth')
)

const providerHint = computed<string>(() =>
  isYandexOAuth.value
    ? isYandexRest.value
      ? 'Доступ только к папке приложения: в настройках приложения Яндекс OAuth нужно право «Доступ к папке приложения на Диске» (cloud_api:disk.app_folder). Root — необязательная подпапка внутри папки приложения. Client secret не сохраняется.'
      : 'url — адрес WebDAV (для Яндекса: https://webdav.yandex.ru); E2E включено всегда. В приложении Яндекс OAuth нужны права cloud_api:disk.read и cloud_api:disk.write; Client secret не сохраняется.'
    : cloudProviderHints[form.value.provider]
)

const urlPlaceholder = computed<string>(() => {
  if (form.value.provider === 'local') return 'путь к папке синхронизации'
  if (form.value.provider === 's3') return 'https://s3.example.com'
  return isYandexOAuth.value ? 'https://webdav.yandex.ru' : 'https://disk.example.com/dav'
})

const rootPlaceholder = computed<string>(() =>
  form.value.provider === 'yandex'
    ? 'подпапка в папке приложения или пусто'
    : 'bucket/prefix или пусто'
)

// OAuth — только для WebDAV; при выборе Яндекс REST подставляем URL API.
watch(
  () => form.value.provider,
  (provider, previous) => {
    if (provider !== 'webdav') form.value.auth = 'basic'
    if (provider === 'yandex') {
      form.value.url = 'https://cloud-api.yandex.net'
    } else if (
      previous === 'yandex' &&
      form.value.url === 'https://cloud-api.yandex.net'
    ) {
      form.value.url = ''
    }
  }
)
watch(
  () => form.value.auth,
  (auth) => {
    if (auth === 'oauth' && form.value.url.trim().length === 0) {
      form.value.url = 'https://webdav.yandex.ru'
    }
  }
)

function showError(detail: string): void {
  toast.add({ severity: 'error', summary: 'Ошибка', detail, life: 5000 })
}

async function save(): Promise<void> {
  const url =
    form.value.provider === 'yandex'
      ? 'https://cloud-api.yandex.net'
      : form.value.url.trim()
  if (url.length === 0) {
    showError('Заполните url (адрес или путь провайдера)')
    return
  }
  let token = form.value.token.trim()
  if (isYandexOAuth.value) {
    if (token.length === 0) {
      showError('Получите OAuth-токен по коду подтверждения или вставьте готовый')
      return
    }
    if (!token.startsWith('oauth:')) token = `oauth:${token}`
  }
  saving.value = true
  try {
    const row = await cloudAdd({
      provider: form.value.provider,
      url,
      root: form.value.root.trim(),
      token: token.length > 0 ? token : null,
    })
    toast.add({
      severity: 'success',
      summary: 'Провайдер добавлен',
      detail: `${cloudProviderLabels[row.provider]} · ${url}`,
      life: 3000,
    })
    emit('saved', row)
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    saving.value = false
  }
}

async function startOAuth(): Promise<void> {
  if (form.value.clientId.trim().length === 0) {
    showError('Укажите ClientID приложения Яндекс OAuth')
    return
  }
  oauthBusy.value = true
  try {
    const url = await yandexOAuthAuthorizeUrl(form.value.clientId)
    oauthUrl.value = url
    await openExternalUrl(url)
    toast.add({
      severity: 'info',
      summary: 'Открыта страница Яндекс OAuth',
      detail: 'Подтвердите доступ и введите код подтверждения из браузера.',
      life: 5000,
    })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    oauthBusy.value = false
  }
}

async function copyOAuthUrl(): Promise<void> {
  try {
    await navigator.clipboard.writeText(oauthUrl.value)
    toast.add({ severity: 'success', summary: 'Ссылка скопирована', life: 3000 })
  } catch {
    showError('Не удалось скопировать ссылку — выделите её вручную')
  }
}

async function exchangeOAuthCode(): Promise<void> {
  if (form.value.code.trim().length === 0) {
    showError('Введите код подтверждения из браузера')
    return
  }
  oauthBusy.value = true
  try {
    const tokens = await yandexOAuthExchange(
      form.value.clientId,
      form.value.clientSecret,
      form.value.code
    )
    form.value.token = `oauth:${tokens.access_token}`
    form.value.code = ''
    toast.add({
      severity: 'success',
      summary: 'OAuth-токен получен',
      detail: 'Теперь можно сохранить провайдер',
      life: 4000,
    })
  } catch (cause: unknown) {
    showError(errorMessage(cause))
  } finally {
    oauthBusy.value = false
  }
}
</script>

<template>
  <div class="cloud-form">
    <div class="form-grid">
      <label class="form-field">
        <span>Провайдер</span>
        <Select
          v-model="form.provider"
          :options="cloudProviderOptions"
          option-label="label"
          option-value="value"
        />
      </label>
      <label v-if="form.provider === 'webdav'" class="form-field">
        <span>Авторизация</span>
        <Select
          v-model="form.auth"
          :options="cloudAuthOptions"
          option-label="label"
          option-value="value"
        />
      </label>
      <label v-if="form.provider !== 'yandex'" class="form-field">
        <span>URL</span>
        <InputText v-model="form.url" :placeholder="urlPlaceholder" />
      </label>
      <label class="form-field">
        <span>Root (префикс)</span>
        <InputText v-model="form.root" :placeholder="rootPlaceholder" />
      </label>
      <template v-if="isYandexOAuth">
        <label class="form-field">
          <span>ClientID</span>
          <InputText v-model="form.clientId" placeholder="ClientID приложения Яндекс OAuth" />
        </label>
        <label class="form-field">
          <span>Client secret</span>
          <Password v-model="form.clientSecret" :feedback="false" toggle-mask fluid />
        </label>
        <div class="oauth-block">
          <span class="oauth-step-label">Шаг 1. Подтвердите доступ на странице Яндекса</span>
          <p class="oauth-redirect">
            Redirect URI приложения: <code>https://oauth.yandex.ru/verification_code</code>
          </p>
          <div class="oauth-actions">
            <Button
              size="small"
              label="Открыть Яндекс и получить код"
              :loading="oauthBusy"
              @click="startOAuth"
            />
            <Button
              v-if="oauthUrl.length > 0"
              size="small"
              text
              label="Копировать ссылку"
              @click="copyOAuthUrl"
            />
          </div>
          <InputText
            v-if="oauthUrl.length > 0"
            :model-value="oauthUrl"
            readonly
            class="oauth-url"
          />
          <span class="oauth-step-label">Шаг 2. Введите код из браузера и получите токен</span>
          <div class="oauth-actions">
            <InputText v-model="form.code" placeholder="код из браузера" class="oauth-code" />
            <Button
              size="small"
              label="Получить токен"
              :loading="oauthBusy"
              @click="exchangeOAuthCode"
            />
          </div>
        </div>
        <label class="form-field form-field-wide">
          <span>OAuth-токен</span>
          <Password
            v-model="form.token"
            :feedback="false"
            toggle-mask
            fluid
            placeholder="Заполнится после обмена кода; можно вставить готовый access token"
          />
        </label>
      </template>
      <label v-else class="form-field">
        <span>Токен (секрет)</span>
        <Password v-model="form.token" :feedback="false" toggle-mask fluid />
      </label>
    </div>
    <p class="form-hint">{{ providerHint }}</p>
    <div class="cloud-form-actions">
      <Button
        v-if="showCancel"
        label="Отмена"
        outlined
        :disabled="saving"
        @click="emit('cancel')"
      />
      <Button :label="submitLabel" :loading="saving" @click="save" />
    </div>
  </div>
</template>

<style scoped>
.cloud-form {
  display: flex;
  flex-direction: column;
}

.cloud-form-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
}

.oauth-block {
  grid-column: 1 / -1;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.oauth-step-label {
  font-size: 0.875rem;
  color: var(--p-text-muted-color);
}

.oauth-redirect {
  margin: 0;
  font-size: 0.8125rem;
  color: var(--p-text-muted-color);
  overflow-wrap: anywhere;
}

.oauth-redirect code {
  font-size: 0.75rem;
  word-break: break-all;
}

.oauth-actions {
  display: flex;
  gap: 0.5rem;
  align-items: center;
  flex-wrap: wrap;
}

.oauth-url {
  width: 100%;
  font-size: 0.75rem;
  font-family: monospace;
}

.oauth-code {
  max-width: 9rem;
}
</style>
