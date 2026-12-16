"""Сборка JSON RecognizedReceipt (ТЗ §7.3) из результатов любого движка.

Общая финализация для Tesseract- и AI-конвейеров: QR ФНС приоритетнее
текста, итог из позиций при отсутствии явного, предупреждения и confidence.
"""

from __future__ import annotations

import json
from typing import Any

from .qr import QrPayload

# Confidence AI-полей: модель не калибрует уверенность, поэтому успешный
# разбор JSON даёт фиксированную оценку выше дефолтного порога 0.6.
AI_CONFIDENCE = 0.85


def finalize_receipt(
    *,
    merchant: str | None,
    inn: str | None,
    purchased_at: str | None,
    total: float | None,
    currency: str,
    payment_type: str | None,
    qr_payload: QrPayload | None,
    items: list[dict[str, Any]],
    image_sha256: str,
    image_phash: str,
    overall_confidence: float,
    field_confidence: dict[str, float],
    warnings: list[str],
    preprocess_steps: list[str],
    min_confidence: float,
    engine: str,
    ai_error: str | None = None,
) -> str:
    """Вернуть JSON `{"schema_version": 1, "receipt": {...}}`."""
    output_warnings = list(warnings)
    confidence = dict(field_confidence)

    if qr_payload is not None:
        if qr_payload.total is not None:
            if total is not None and abs(total - qr_payload.total) > 0.01:
                output_warnings.append("qr_total_mismatch")
            total = qr_payload.total
            confidence["total"] = 0.99
        if qr_payload.purchased_at is not None:
            purchased_at = qr_payload.purchased_at
            confidence["purchased_at"] = 0.99

    if total is None and items:
        total = round(sum(item["sum"] for item in items), 2)
        confidence["total"] = round(min(item["confidence"] for item in items), 4)
        output_warnings.append("total_from_items")
    if total is None:
        output_warnings.append("total_missing")
    if purchased_at is None:
        output_warnings.append("date_missing")
    if merchant is None:
        output_warnings.append("merchant_missing")
    if not items:
        output_warnings.append("items_missing")

    for field, value in confidence.items():
        if value and value < min_confidence:
            output_warnings.append(f"low_confidence_{field}")
    output_warnings = list(dict.fromkeys(output_warnings))

    receipt = {
        "schema_version": 1,
        "receipt": {
            "merchant": merchant,
            "inn": inn,
            "purchased_at": purchased_at,
            "total": float(total or 0.0),
            "currency": currency.upper(),
            "payment_type": payment_type,
            "qr": qr_payload.to_dict() if qr_payload is not None else None,
            "items": items,
            "image_sha256": image_sha256,
            "image_phash": image_phash,
            "overall_confidence": round(float(overall_confidence), 4),
            "field_confidence": {key: round(float(value), 4) for key, value in confidence.items()},
            "warnings": output_warnings,
            "preprocess_steps": preprocess_steps,
            "engine": engine,
            "ai_error": ai_error[:500] if ai_error else None,
        },
    }
    return json.dumps(receipt, ensure_ascii=False)
