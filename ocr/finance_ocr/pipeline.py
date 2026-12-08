"""OCR-конвейер: preprocess → QR → Tesseract → RecognizedReceipt (ТЗ §7.3)."""

from __future__ import annotations

import hashlib
import json
import os
import shutil
from pathlib import Path
from typing import Any

import cv2
import numpy as np
import pytesseract
from pytesseract import Output

from .parse import (
    TextLine,
    extract_items,
    find_inn,
    find_merchant,
    find_payment_type,
    find_total,
    lines_from_tesseract_data,
    parse_datetime,
)
from .preprocess import decode_image, prepare_image
from .qr import QrBox, read_qr


class OcrError(Exception):
    """Ошибка OCR с понятным сообщением для Rust/CLI."""


def resolve_tesseract(command: str | None = None) -> str:
    candidates: list[str] = []
    if command:
        candidates.append(command)
    env_command = os.environ.get("TESSERACT_CMD")
    if env_command:
        candidates.append(env_command)
    found = shutil.which("tesseract")
    if found:
        candidates.append(found)
    local_appdata = os.environ.get("LOCALAPPDATA", "")
    if local_appdata:
        candidates.append(str(Path(local_appdata) / "Tesseract-OCR" / "tesseract.exe"))
    candidates.append(r"C:\Program Files\Tesseract-OCR\tesseract.exe")

    for candidate in candidates:
        if not candidate:
            continue
        path = Path(candidate)
        if path.is_file():
            pytesseract.pytesseract.tesseract_cmd = str(path)
            return str(path)
        resolved = shutil.which(candidate)
        if resolved:
            pytesseract.pytesseract.tesseract_cmd = resolved
            return resolved
    raise OcrError(
        "tesseract not found: install Tesseract OCR (rus+eng) or set ocr.tesseract_cmd"
    )


def _dhash(gray: np.ndarray) -> str:
    resized = cv2.resize(gray, (9, 8), interpolation=cv2.INTER_AREA)
    bits = 0
    differences = resized[:, 1:] > resized[:, :-1]
    for value in differences.flatten():
        bits = (bits << 1) | int(bool(value))
    return f"{bits:016x}"


def _mask_qr(gray: np.ndarray, boxes: list[QrBox]) -> np.ndarray:
    """Закрасить QR белым: его пиксели не должны портить overall confidence."""
    output = gray.copy()
    height, width = output.shape[:2]
    for left, top, box_width, box_height in boxes:
        padding = 12
        x0 = max(0, left - padding)
        y0 = max(0, top - padding)
        x1 = min(width - 1, left + box_width + padding)
        y1 = min(height - 1, top + box_height + padding)
        cv2.rectangle(output, (x0, y0), (x1, y1), 255, -1)
    return output


def _field_confidence(lines: list[TextLine], predicate: Any) -> float:
    for line in lines:
        if predicate(line.text):
            return round(line.confidence, 4)
    return 0.0


def recognize_receipt(
    image_path: str,
    *,
    lang: str = "rus+eng",
    tesseract_cmd: str | None = None,
    psm: int = 6,
    currency: str = "RUB",
    min_confidence: float = 0.6,
) -> str:
    """Распознать чек и вернуть JSON RecognizedReceipt (контракт §7.3)."""
    path = Path(image_path)
    if not path.is_file():
        raise OcrError(f"image not found: {image_path}")
    raw = path.read_bytes()
    if not raw:
        raise OcrError(f"image is empty: {image_path}")
    image_sha256 = hashlib.sha256(raw).hexdigest()

    resolve_tesseract(tesseract_cmd)
    image = decode_image(str(path))
    prepared, steps = prepare_image(image)
    qr_payload, warnings, _ = read_qr(image)
    prepared_payload, prepared_warnings, prepared_boxes = read_qr(prepared)
    if qr_payload is None:
        qr_payload, warnings = prepared_payload, prepared_warnings
    if prepared_boxes:
        prepared = _mask_qr(prepared, prepared_boxes)

    try:
        data = pytesseract.image_to_data(
            prepared,
            lang=lang,
            config=f"--oem 1 --psm {int(psm)}",
            output_type=Output.DICT,
        )
    except pytesseract.TesseractError as error:
        raise OcrError(f"tesseract failed: {error}") from error

    lines = lines_from_tesseract_data(data)
    if not lines:
        raise OcrError("no text recognized")

    text = "\n".join(line.text for line in lines)
    merchant, merchant_conf = find_merchant(lines)
    inn, inn_conf = find_inn(lines)
    total, total_conf = find_total(lines)
    purchased_at = parse_datetime(text)
    date_conf = _field_confidence(lines, lambda value: parse_datetime(value) is not None)
    items = extract_items(lines)
    payment_type = find_payment_type(text)

    if qr_payload is not None:
        if qr_payload.total is not None:
            if total is not None and abs(total - qr_payload.total) > 0.01:
                warnings.append("qr_total_mismatch")
            total = qr_payload.total
            total_conf = 0.99
        if qr_payload.purchased_at is not None:
            purchased_at = qr_payload.purchased_at
            date_conf = 0.99

    if total is None and items:
        total = round(sum(item["sum"] for item in items), 2)
        total_conf = round(min(item["confidence"] for item in items), 4)
        warnings.append("total_from_items")
    if total is None:
        warnings.append("total_missing")
    if purchased_at is None:
        warnings.append("date_missing")
    if merchant is None:
        warnings.append("merchant_missing")
    if not items:
        warnings.append("items_missing")

    confidences = [float(value) for value in data.get("conf", []) if float(value) >= 0]
    overall = round(sum(confidences) / (len(confidences) * 100.0), 4) if confidences else 0.0
    item_conf = (
        round(sum(item["confidence"] for item in items) / len(items), 4) if items else 0.0
    )
    field_confidence = {
        "merchant": round(merchant_conf, 4),
        "inn": round(inn_conf, 4),
        "purchased_at": round(date_conf, 4),
        "total": round(total_conf, 4),
        "items": item_conf,
    }
    for field, confidence in field_confidence.items():
        if confidence and confidence < min_confidence:
            warnings.append(f"low_confidence_{field}")
    warnings = list(dict.fromkeys(warnings))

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
            "image_phash": _dhash(prepared),
            "overall_confidence": overall,
            "field_confidence": field_confidence,
            "warnings": warnings,
            "preprocess_steps": steps,
        },
    }
    return json.dumps(receipt, ensure_ascii=False)
