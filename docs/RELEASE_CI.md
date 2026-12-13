# CI release-workflow: сборка и публикация в GitHub Releases

Workflow: [`.github/workflows/release.yml`](../.github/workflows/release.yml).

## Что делает

Собирает релизные артефакты для Windows/Linux/Android, подписывает **каждый
артефакт** ключом Ed25519 (подпись привязана к версии: `version || '\n' || bytes`)
и **публикует всё в GitHub Releases** — это основной канал обновлений приложения
(FR-UPD-01). Тег — `v<version>` из workspace `Cargo.toml`, релиз помечается
`latest`.

Модель доверия по §7.6 ТЗ: `pubkey` вшит в приложение, `signature` и `sha256`
лежат в `manifest.json`, проверяются до записи файла на диск и до запуска
установщика. Сам `manifest.json` не подписывается — он доставляется по HTTPS с
неподменяемого GitHub-хоста; подмена содержимого манифеста не даёт выполнить
чужой код, потому что артефакт всё равно должен сойтись с подписью (привязка к
версии ловит и подмену файла от другой версии).

| Job | Результат |
|---|---|
| `windows` | `Finance_<version>_x64-setup.exe` (NSIS, WebView2 offline, portable Python/Tesseract/OCR/CLI) |
| `linux` | `Finance_<version>_amd64.AppImage`, `Finance_<version>_amd64.deb` |
| `android` | `app-release.apk` (release-подпись, если задан keystore; иначе debug) |
| `manifest` | `release-signed` — `manifest.json` + `.sig`/`.sha256` (Ed25519); при отсутствии ключа — `release-unsigned` |
| `publish` | GitHub Release `v<version>` с assets + проверка `releases/latest/download/manifest.json` |

Права: все job'ы читают репозиторий (`contents: read`), пишет только `publish`
(`contents: write`). Artifacts запуска дополнительно хранятся 7 дней
(Actions → run → Artifacts).

## Откуда приложение берёт обновления

- Манифест: `https://github.com/alexrzl/home-accounting/releases/latest/download/manifest.json`
  (это же значение по умолчанию в Android `UPDATE_MANIFEST_URL` и в
  `update.github.repo` десктопа).
- Артефакты: `https://github.com/<repo>/releases/download/v<version>/<file>` —
  пин на тег, а не `latest`, чтобы содержимое манифеста и файлы не разъезжались
  при выпуске следующей версии.
- `mirrors` в манифесте: пин-тег и `latest` друг друга подстраховывают.

## Запуск

```bash
# полный релиз: сборка + подпись + публикация в GitHub Releases
gh workflow run release.yml -f publish=true

# только сборка и artifacts, без релиза
gh workflow run release.yml -f publish=false

gh run list --workflow release.yml --limit 1
gh run watch <run-id>
```

Публикацию можно перенаправить на свой хост (VPS/S3), не меняя сборку:
`-f base_url=https://example.org/finance` — тогда URL-ы артефактов в манифесте
будут указывать туда, а GitHub останется зеркалом. Загрузки на VPS workflow в
этом случае не делает (её нужно сделать вручную из `dist/release/<version>/`).

`.sig`/`.sha256` публикуются рядом с артефактами: ими можно проверить скачанный
файл вручную, приложение проверяет sha256 и Ed25519 само.

## Секреты

### Обязательный для подписи

`FINANCE_UPDATE_KEY` — **содержимое** файла `~/.finance/keys/update-signing.key`
(base64 seed, одна строка), не путь:

```powershell
gh secret set FINANCE_UPDATE_KEY --body (Get-Content "$env:USERPROFILE\.finance\keys\update-signing.key" -Raw).Trim()
```

Без секрета workflow всё равно собирает Windows/Linux/Android и выкладывает
`release-unsigned`, но `manifest` не создаётся (job завершится успешно с
предупреждением).

### Android release-подпись (задана 2026-12-13)

| Секрет | Значение |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | base64 от `android-release.jks` (keystore вне репозитория) |
| `ANDROID_STORE_PASSWORD` | store password |
| `ANDROID_KEY_ALIAS` | alias (`finance`) |
| `ANDROID_KEY_PASSWORD` | key password |

```powershell
$b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:USERPROFILE\.finance\keys\android-release.jks"))
$b64 | gh secret set ANDROID_KEYSTORE_BASE64
"<store-password>" | gh secret set ANDROID_STORE_PASSWORD
"finance" | gh secret set ANDROID_KEY_ALIAS
"<key-password>" | gh secret set ANDROID_KEY_PASSWORD
```

Сертификат: `CN=Finance, O=Home Accounting, C=RU`, SHA-256
`96:D7:B3:FC:50:E9:D6:96:9A:92:CD:5E:A9:FB:04:AC:80:84:D7:22:CC:93:55:11:A4:7B:05:C6:3D:24:76:F3`
(действует до 2054). **Keystore и пароли обязательно бэкапить:** Android не
пустит APK с другим сертификатом поверх установленного — смена ключа означает
только удаление и повторную установку.

Без секретов Gradle падает на debug-ключ (локальная сборка без env-переменных).

## Что проверяет

- Windows: portable Python (pip-target allowlist) + Tesseract (choco + rus),
  сборка NSIS, ресурсы внутри инсталлятора.
- Linux: Tauri deb/AppImage на Ubuntu с WebKitGTK; GUI без PyO3 (OCR только CLI).
- Android: SDK 37.1/build-tools 37, `assembleRelease`.
- Manifest: `xtask release` подписывает каждый артефакт version-bound Ed25519,
  проверяет наличие `windows-x86_64`/`linux-x86_64`/`android` в `manifest.json`.
- Publish: релиз помечен `latest`, assets на месте, а
  `https://github.com/<repo>/releases/latest/download/manifest.json` отдаёт
  опубликованную версию (с ретраями: GitHub отдаёт новую `latest` не мгновенно).

## Проверка (2026-12-13, production-подпись Android)

- **Run [`49100175795`](https://github.com/alexrzl/home-accounting/actions/runs/49100175795)** — **5/5 success**, релиз `v0.8.11`; job `android` выполнил `Decode release keystore` (секреты заданы) и собрал подписанный APK.
- `app-release.apk` из релиза, `apksigner verify --print-certs`: **V2 Signer** `CN=Finance, O=Home Accounting, C=RU`, SHA-256 `96d7b3fc50e9d6969a92cd5ea9fb04ac8084d722cc935511a47b05c63d2476f3` — совпадает с сертификатом keystore (до 0.8.11 в APK был debug-сертификат); `aapt dump badging` → `versionCode=19`, `versionName=0.8.11`.
- APK установлен на эмулятор `Medium_Phone_API_37.0` (после `adb uninstall` старой debug-сборки): приложение запускается, in-app «Проверить обновление» → «Обновлений нет. Текущая версия: 0.8.11. Последняя версия: 0.8.11».

## Проверка (2026-12-12, публикация)

- **Run [`49008859149`](https://github.com/alexrzl/home-accounting/actions/runs/49008859149)** — **5/5 success** (windows, linux, android, manifest, **publish**): релиз `v0.8.5` создан с `--latest`, 13 assets: `Finance_0.8.5_x64-setup.exe` 399.7 MB, `Finance_0.8.5_amd64.AppImage` 91.4 MB, `Finance_0.8.5_amd64.deb` 8.5 MB, `app-release.apk` 39.2 MB (debug-подпись), `manifest.json` + `.sig`/`.sha256` каждого артефакта.
- `https://github.com/alexrzl/home-accounting/releases/latest/download/manifest.json` отдаёт `version: 0.8.5`; `gh api .../releases/latest` → `v0.8.5`.
- **Установка из релиза:** установщик скачан обычным HTTPS (curl), sha256 совпал с манифестом (`5692125e…`), тихая установка `/S` → GUI/CLI `0.8.5`, БД открылась, `doctor` — `ok: true`.
- **Обновление с 0.8.3:** после `config set update.github.repo alexrzl/home-accounting` команда `update check` на 0.8.3 вернула `available: true`, `source: github`, URL-ы пинованы к `v0.8.4`; `--verify` на 0.8.3 **упал на 30-секундном таймауте** скачивания 388 MB — именно этот дефект закрыт в 0.8.4+ (download-клиент на 30 минут).
- **Скачивание+проверка на 0.8.5:** `update check --verify` против локальной HTTP-копии релиза — `verified: true`, sha256 и Ed25519 сошлись. С GitHub на этой машине большие файлы рвутся провайдером (`error sending request` после ~10 с, curl тоже потребовал 8 ретраев) — это сеть, не код; в 0.8.5 ретраев скачивания нет (кандидаты только меняют URL), см. «Ограничения».
- **Инцидент:** Windows-сборка `v0.8.4` вшивала CRLF-миграции (autocrlf) и не открывала существующую БД — релиз удалён, публикуется `v0.8.5` с `.gitattributes`; детали — `DECISIONS.md` §32. Перед этим run `49005126065` (0.8.4) собрал и **опубликовал** релиз, но упал на verify-шаге: `gh release view --json isLatest` — несуществующее поле в gh раннера (заменено на `gh api .../releases/latest`).

## Проверка (2026-12-11, без публикации)

Первый прогон [`48828665202`](https://github.com/alexrzl/home-accounting/actions/runs/48828665202) — все 4 job'а success **без** `FINANCE_UPDATE_KEY` (artifacts `release-unsigned`, 525.6 MB).

После настройки секрета — run [`48835104081`](https://github.com/alexrzl/home-accounting/actions/runs/48835104081): **4/4 success**, manifest job выполнил `Signed manifest (Ed25519)` (переименован в `Signed artifacts + manifest (Ed25519)`) и `Verify manifest`, artifact **`release-signed` 525.6 MB**.

| Artifact | Размер |
|---|---:|
| `windows-installer` | 399.6 MB |
| `linux-appimage` | 91.3 MB |
| `linux-deb` | 8.4 MB |
| `android-apk` | 26.8 MB (debug-подпись: Android keystore-секреты не заданы) |
| `release-signed` | 525.6 MB |

Signed-путь проверен локально с inline-ключом: manifest содержит `windows-x86_64`/`linux-x86_64`/`android`, подписи version-bound, pubkey совпадает.

Android SDK: `android-actions/setup-android@v3` больше не работает (пакет `tools` удалён из SDK-репозитория), workflow использует предустановленный SDK раннера + `sdkmanager` напрямую.

## Ограничения

- Сборка требует сети: WebView2 offline installer, choco Tesseract,
  pip-пакеты, linuxdeploy/AppImage tooling.
- Windows-сборка использует CI Python 3.13 и pip-пакеты, а не локальный
  `C:\Python313`; версия Tesseract — из choco (может отличаться от локальной 5.4).
- Версия берётся из workspace `Cargo.toml`; при выпуске нужно поднять версию
  и пересобрать (workflow не бампает). Повторный запуск на ту же версию
  перезаливает assets в существующий релиз (`--clobber`), новых тегов не плодит.
- GitHub отдаёт `releases/latest` с задержкой в несколько секунд после создания
  релиза — шаг `Verify published assets and latest manifest` делает до 6 попыток.
- APK подписан production-ключом (секреты заданы 2026-12-13); при их отсутствии
  локальная сборка падает на debug-ключ, но CI без секретов соберёт debug-APK.
- Ограничение GitHub на файл — 2 GB; текущий установщик 388 MiB, лимит не близко.
- **Скачивание обновления:** с 0.8.7 — до 5 попыток с докачкой `Range`, с 0.8.8 —
  повтор запроса манифеста (3 попытки). Остались только известные ограничения:
  progress-bar считается по `Content-Length` и при его отсутствии показывается
  без процента.

