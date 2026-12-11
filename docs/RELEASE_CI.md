# CI release-workflow (без публикации)

Workflow: [`.github/workflows/release.yml`](../.github/workflows/release.yml).

## Что делает

Собирает **релизные артефакты** в artifacts текущего запуска GitHub Actions и
**ничего не публикует**: нет `gh release create`, нет upload на VPS/S3/GitHub
Releases, права workflow — `contents: read`.

| Job | Результат |
|---|---|
| `windows` | `Finance_<version>_x64-setup.exe` (NSIS, WebView2 offline, portable Python/Tesseract/OCR/CLI) |
| `linux` | `Finance_<version>_amd64.AppImage`, `Finance_<version>_amd64.deb` |
| `android` | `app-release.apk` (release-подпись, если задан keystore; иначе debug) |
| `manifest` | `release-signed` — `manifest.json` + `.sig`/`.sha256` (Ed25519); при отсутствии ключа — `release-unsigned` |

Артефакты хранятся 7 дней. Скачивать: Actions → run → Artifacts.

## Запуск

```bash
gh workflow run release.yml -f base_url=https://example.invalid/finance
gh run list --workflow release.yml --limit 1
gh run watch <run-id>
```

`base_url` попадает только в `manifest.json` (URL-ы артефактов); загрузки по
нему workflow не делает. Для реального релиза позже нужно вручную загрузить
`dist/release/<version>/` на хост и пересобрать manifest с боевым URL.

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

### Android release-подпись (опционально)

| Секрет | Значение |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | base64 от `android-release.jks` |
| `ANDROID_STORE_PASSWORD` | store password |
| `ANDROID_KEY_ALIAS` | alias (например `finance`) |
| `ANDROID_KEY_PASSWORD` | key password |

```powershell
$b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:USERPROFILE\.finance\keys\android-release.jks"))
gh secret set ANDROID_KEYSTORE_BASE64 --body $b64
gh secret set ANDROID_STORE_PASSWORD
gh secret set ANDROID_KEY_ALIAS
gh secret set ANDROID_KEY_PASSWORD
```

Без них Gradle использует debug-ключ (APK устанавливается, но это не
production-подпись).

## Что проверяет

- Windows: portable Python (pip-target allowlist) + Tesseract (choco + rus),
  сборка NSIS, ресурсы внутри инсталлятора.
- Linux: Tauri deb/AppImage на Ubuntu с WebKitGTK; GUI без PyO3 (OCR только CLI).
- Android: SDK 37.1/build-tools 37, `assembleRelease`.
- Manifest: `xtask release` подписывает version-bound Ed25519, проверяет
  наличие `windows-x86_64`/`linux-x86_64`/`android` в `manifest.json`.

## Проверка (2026-12-11)

Первый прогон [`48828665202`](https://github.com/alexrzl/home-accounting/actions/runs/48828665202) — все 4 job'а success **без** `FINANCE_UPDATE_KEY` (artifacts `release-unsigned`, 525.6 MB).

После настройки секрета — run [`48835104081`](https://github.com/alexrzl/home-accounting/actions/runs/48835104081): **4/4 success**, manifest job выполнил `Signed manifest (Ed25519)` и `Verify manifest`, artifact **`release-signed` 525.6 MB**.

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
  и пересобрать (workflow не бампает).
- Публикация намеренно отсутствует; это следующий шаг после проверки artifacts.
