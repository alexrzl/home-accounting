import type { CloudProviderKind } from '../services/types'

export const cloudProviderOptions: { label: string; value: CloudProviderKind }[] = [
  { label: 'WebDAV', value: 'webdav' },
  { label: 'Яндекс Диск (REST, папка приложения)', value: 'yandex' },
  { label: 'S3', value: 's3' },
  { label: 'Локальная папка', value: 'local' },
]

export const cloudProviderLabels: Record<CloudProviderKind, string> = {
  webdav: 'WebDAV',
  yandex: 'Яндекс Диск',
  s3: 'S3',
  local: 'Локальная папка',
}

export const cloudAuthOptions: { label: string; value: 'basic' | 'oauth' }[] = [
  { label: 'Логин и пароль (Basic)', value: 'basic' },
  { label: 'OAuth (Яндекс Диск)', value: 'oauth' },
]

// Конвенции токенов по провайдерам (DECISIONS §10 / AI_SPEC §8)
export const cloudProviderHints: Record<CloudProviderKind, string> = {
  local:
    'url — путь к папке синхронизации; по умолчанию без шифрования (cloud.encrypt=true включает E2E).',
  webdav: 'url — адрес WebDAV; token в формате "user:password"; E2E включено всегда.',
  yandex:
    'REST API Яндекс Диска: доступ только к папке приложения /Приложения/<название приложения> (право cloud_api:disk.app_folder); URL — https://cloud-api.yandex.net; E2E включено всегда.',
  s3: 'url — endpoint; root — "bucket/prefix"; token в формате "access_key:secret_key"; E2E включено всегда.',
}
