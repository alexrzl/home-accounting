# Linux VM (Kubuntu 26.04) — проверенный контур

Обновлено: 2026-12-09. VM: VirtualBox `Kubuntu-LTS` (4 vCPU, 8 ГБ RAM, диск 50 ГБ).
Хост: Windows, Hyper-V включён (VirtualBox работает поверх него).

## Доступ

- SSH: `ssh -i %USERPROFILE%\.ssh\finance_vm_ed25519 -p 2222 raziel@127.0.0.1`
- Проброс NAT: `127.0.0.1:2222 → guest:22`; `ssh` включён в автозапуск.
- Пароль для sudo знает пользователь; в репозиторий и логи он не попадает.
- `PYO3_PYTHON` на Linux: `python3` (в `.cargo/config.toml` лежит Windows-значение `py`,
  переменная окружения имеет приоритет).

## Что установлено в госте

`build-essential`, `pkg-config`, `libssl-dev`, `python3-dev/venv/pip`, Tesseract 5.5
(`eng`, `osd`, `rus`), `libzbar0`, WebKitGTK 4.1, GTK3, `libayatana-appindicator3-dev`,
`librsvg2-dev`, `patchelf`, `xvfb`, `dbus-x11`, `gnome-keyring`, `libsecret-1-dev`,
`libfuse2t64`, Node 22.22, npm 9.2, Rust 1.100.1/clippy/rustfmt, python-пакеты OCR
(opencv-headless 4.14, numpy, Pillow, pyzbar, pytesseract, qrcode, pytest, ruff, mypy).

## Синхронизация исходников

Чистое дерево → архив `git archive` (LF, без `target/` и `.git/`) → scp → распаковка:

```powershell
$archive = Join-Path $env:TEMP 'finance-src.tar.gz'
git archive --format=tar.gz -o $archive HEAD
scp -i $env:USERPROFILE\.ssh\finance_vm_ed25519 -P 2222 $archive raziel@127.0.0.1:/tmp/finance-src.tar.gz
ssh -i $env:USERPROFILE\.ssh\finance_vm_ed25519 -p 2222 raziel@127.0.0.1 `
  'rm -rf ~/finance-src && mkdir -p ~/finance-src && tar -xzf /tmp/finance-src.tar.gz -C ~/finance-src'
```

Незакоммиченные правки нужно сначала закоммитить (или собирать их отдельным tar).

## Проверки (2026-12-09, фактические результаты)

```bash
source "$HOME/.cargo/env"
cd "$HOME/finance-src"
export PYO3_PYTHON=python3
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Результат: fmt ✅, clippy **0**, `cargo test --workspace` — **100/100** (включая
`pyo3`-мост, OCR-тесты с fake-распознавателем и `ocr_dir`).
Реальный OCR: `FINANCE_OCR_TEST=1 cargo test -p finance-core ocr::tests::real_python_ocr_smoke` — PASS.
Python: `pytest ocr/tests` — **9/9**, `ruff` — 0, `mypy` — 0.
CLI e2e: `finance init` → local cloud → фото-батч → `import --headless` дал
`recognized` (confidence 0.9507), QR `fn=9289000100123456`, 2 позиции, БД корректна;
`finance ocr` работает до `init`.
Frontend/Tauri: `npm ci && npm run build` ✅, `cargo build -p finance-gui` ✅.
GUI headless smoke: `timeout 20s xvfb-run -a dbus-run-session -- ./target/debug/finance-gui`
→ процесс жив 20 с (exit 124), создан `finance.db`/household, паники нет.

## Спринт 8 — deb + AppImage (2026-12-10)

Синхронизация: tar рабочего дерева без `target/`, `node_modules/`, `gui/src-tauri/resources/`, `.git`; `~/finance-s8`.
Сборка: `export PYO3_PYTHON=python3; cargo test --workspace` — **150/150**; `cd gui && npm ci && npm run build`;
`npx tauri build --bundles deb,appimage`.

- deb: `target/release/bundle/deb/Finance_0.8.0_amd64.deb` — 8.0 MiB; `dpkg-deb -c/-I` OK
  (`Package: finance`, `Version: 0.8.0`, `Depends: libwebkit2gtk-4.1-0, libgtk-3-0`,
  `usr/bin/finance-gui`, `.desktop`, иконки, gstreamer-плагин). Установка через sudo не выполнялась.
- AppImage: `target/release/bundle/appimage/Finance_0.8.0_amd64.AppImage` — 87.3 MiB;
  `APPIMAGE_EXTRACT_AND_RUN=1 xvfb-run -a dbus-run-session --` → процесс жив 25 с (exit 124),
  паник нет, `FINANCE_DATA_DIR` содержит `finance.db`/`-wal`/`-shm`.
- GUI на Linux собирается без PyO3 (`finance-core` OCR-feature только для Windows),
  поэтому deb/AppImage не тянут libpython; OCR на Linux — CLI с системным Python/Tesseract.
- `gui/src-tauri/resources/` должен существовать (в git добавлен `.gitkeep`), иначе
  `tauri-build` падает на `resource path 'resources' doesn't exist`.

## Ограничения

- GUI-проверка headless (Xvfb), не визуальный UI; реальный UI — через консоль VirtualBox/RDP.
- Живой keyring на headless-Linux и живые WebDAV/S3 по-прежнему unverified.
- Tesseract в VM 5.5 против 5.4 на Windows; OCR-confidence может отличаться.
- Guest Additions 6.0.0 (ISO 7.2.22 примонтирован, обновление — при необходимости).
- Один диск 50 ГБ; чистить `target/` при сборке Tauri/AppImage.
