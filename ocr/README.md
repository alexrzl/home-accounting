# finance-ocr

Python-пакет OCR для PC-импорта (Спринт 5). Rust вызывает его через PyO3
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

`recognize_receipt(path, lang="rus+eng", tesseract_cmd=None, psm=6, currency="RUB", min_confidence=0.6) -> str`
возвращает JSON:

```json
{"schema_version": 1, "receipt": {"merchant": null, "inn": null, "purchased_at": null,
 "total": 0.0, "currency": "RUB", "payment_type": null,
 "qr": {"fn": null, "i": null, "fp": null, "s": null, "t": null, "n": null},
 "items": [], "image_sha256": "...", "image_phash": "...",
 "overall_confidence": 0.0, "field_confidence": {}, "warnings": [],
 "preprocess_steps": []}}
```

Аддитивные поля (`payment_type`, `field_confidence`, `preprocess_steps`) не меняют
обязательные поля §7.3; см. `docs/DECISIONS.md` §17.
