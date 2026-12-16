# finance-ocr

Python-пакет OCR для PC-импорта (Спринт 5) + опциональное AI-распознавание
через OpenAI-совместимый Vision API. Rust вызывает его через PyO3
(`core/src/ocr/mod.rs`), получая JSON `RecognizedReceipt` (ТЗ §7.3).

## Зависимости

- Tesseract OCR 5.x с `rus.traineddata` и `eng.traineddata`.
  Windows: `%LOCALAPPDATA%\Tesseract-OCR` (автопоиск) или `ocr.tesseract_cmd`.
- Python 3.11+:
  `py -3.13 -m pip install --user "opencv-python-headless>=4.10,<5" numpy pillow pyzbar pytesseract`
- pytest для тестов, ruff/mypy — по NFR.

## Запуск тестов

```powershell
py -3.13 -m pytest ocr/tests -q
```

## Контракт

`recognize_receipt(path, lang="rus+eng", tesseract_cmd=None, psm=6, currency="RUB", min_confidence=0.6, ai_enabled=False, ai_base_url="", ai_model="", ai_api_key="", ai_timeout_secs=120.0) -> str`
возвращает JSON:

```json
{"schema_version": 1, "receipt": {"merchant": null, "inn": null, "purchased_at": null,
 "total": 0.0, "currency": "RUB", "payment_type": null,
 "qr": {"fn": null, "i": null, "fp": null, "s": null, "t": null, "n": null},
 "items": [], "image_sha256": "...", "image_phash": "...",
  "overall_confidence": 0.0, "field_confidence": {}, "warnings": [],
  "preprocess_steps": [], "engine": "tesseract", "ai_error": null}}
```

Аддитивные поля (`payment_type`, `field_confidence`, `preprocess_steps`) не меняют
обязательные поля §7.3; см. `docs/DECISIONS.md` §17.

## AI-распознавание

При `ai_enabled=True` чек сначала отправляется в
`POST {ai_base_url}/chat/completions` (OpenAI-совместимый Vision API, например
OpenAI, OpenRouter, LM Studio/Ollama). Модель возвращает JSON с полями
`merchant/inn/purchased_at/total/payment_type/items`; `ai.py` валидирует и
нормализует значения. При любой проблеме (сеть, HTTP, невалидный JSON, пустой
ответ) конвейер переходит на Tesseract + QR, а причина пишется в `ai_error` и
`warnings: ["ai_failed"]`. QR ФНС приоритетнее текста и AI. API-ключ
необязателен (локальные серверы) и передаётся Rust-обвязкой из keyring/env
`FINANCE_OCR_AI_API_KEY`.

Если итог AI не подтверждён фискальным QR, ответ получает предупреждение
`ai_total_unverified` и `overall_confidence=0.55` — такой чек уходит в
`needs_review` и не проводится автоматически.

Настройки — `ocr.ai.{enabled,base_url,model,timeout_secs}` (см. GUI «Настройки» и
`docs/DECISIONS.md` §45); примеры: `https://api.openai.com/v1` +
`gpt-4o-mini`, `http://127.0.0.1:1234/v1` + `qwen2.5-vl-7b-instruct`.

Для проверки подключения из GUI/ядра есть `test_ai_connection(base_url=..., model=..., api_key=..., timeout=...)`:
отправляет мини-запрос с PNG 96×48 («OK») и возвращает текст ответа модели
(ошибка — `AiOcrError`). Пере-распознавание уже обработанных чеков доступно
через Rust-функции `receipts::reprocess`/`process_review` и CLI
`finance receipts ocr --id <id>|--review`.

Временные сбои AI-запроса (транспорт, кроме таймаута, и HTTP 429/5xx) повторяются
до 3 попыток с паузой 0,5/1 с; после этого работает Tesseract-фолбэк.
