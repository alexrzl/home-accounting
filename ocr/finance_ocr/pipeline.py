"""OCR-конвейер: AI (если включён) → предобработка → QR → Tesseract → RecognizedReceipt."""

from __future__ import annotations

import hashlib
import os
import shutil
from pathlib import Path
from typing import Any

import pytesseract
from pytesseract import Output

from . import ai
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
from .preprocess import decode_image, dhash, prepare_image
from .qr import mask_qr, read_qr
from .receipt import finalize_receipt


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


def _field_confidence(lines: list[TextLine], predicate: Any) -> float:
    for line in lines:
        if predicate(line.text):
            return round(line.confidence, 4)
    return 0.0


def _recognize_tesseract(
    path: Path,
    image_sha256: str,
    *,
    lang: str,
    tesseract_cmd: str | None,
    psm: int,
    currency: str,
    min_confidence: float,
    ai_error: str | None = None,
) -> str:
    resolve_tesseract(tesseract_cmd)
    image = decode_image(str(path))
    prepared, steps = prepare_image(image)
    qr_payload, warnings, _ = read_qr(image)
    prepared_payload, prepared_warnings, prepared_boxes = read_qr(prepared)
    if qr_payload is None:
        qr_payload, warnings = prepared_payload, prepared_warnings
    if prepared_boxes:
        prepared = mask_qr(prepared, prepared_boxes)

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

    if ai_error:
        warnings = [*warnings, "ai_failed"]
    confidences = [float(value) for value in data.get("conf", []) if float(value) >= 0]
    overall = round(sum(confidences) / (len(confidences) * 100.0), 4) if confidences else 0.0
    item_conf = (
        round(sum(item["confidence"] for item in items) / len(items), 4) if items else 0.0
    )
    return finalize_receipt(
        merchant=merchant,
        inn=inn,
        purchased_at=purchased_at,
        total=total,
        currency=currency,
        payment_type=payment_type,
        qr_payload=qr_payload,
        items=items,
        image_sha256=image_sha256,
        image_phash=dhash(prepared),
        overall_confidence=overall,
        field_confidence={
            "merchant": round(merchant_conf, 4),
            "inn": round(inn_conf, 4),
            "purchased_at": round(date_conf, 4),
            "total": round(total_conf, 4),
            "items": item_conf,
        },
        warnings=warnings,
        preprocess_steps=steps,
        min_confidence=min_confidence,
        engine="tesseract",
        ai_error=ai_error,
    )


def recognize_receipt(
    image_path: str,
    *,
    lang: str = "rus+eng",
    tesseract_cmd: str | None = None,
    psm: int = 6,
    currency: str = "RUB",
    min_confidence: float = 0.6,
    ai_enabled: bool = False,
    ai_base_url: str = "",
    ai_model: str = "",
    ai_api_key: str = "",
    ai_timeout_secs: float = 120.0,
) -> str:
    """Распознать чек и вернуть JSON RecognizedReceipt (контракт §7.3).

    AI (OpenAI-совместимый Vision API) — первичный движок при `ai_enabled`;
    при ошибке/недоступности запрос уходит в Tesseract-фолбэк, а причина
    сохраняется в аддитивном поле `ai_error` и предупреждении `ai_failed`.
    """
    path = Path(image_path)
    if not path.is_file():
        raise OcrError(f"image not found: {image_path}")
    raw = path.read_bytes()
    if not raw:
        raise OcrError(f"image is empty: {image_path}")
    image_sha256 = hashlib.sha256(raw).hexdigest()

    ai_error: str | None = None
    if ai_enabled:
        try:
            return ai.recognize_receipt_ai(
                str(path),
                base_url=ai_base_url,
                model=ai_model,
                api_key=ai_api_key,
                timeout=float(ai_timeout_secs),
                currency=currency,
                min_confidence=min_confidence,
                image_sha256=image_sha256,
            )
        except ai.AiOcrError as error:
            ai_error = str(error)
    return _recognize_tesseract(
        path,
        image_sha256,
        lang=lang,
        tesseract_cmd=tesseract_cmd,
        psm=psm,
        currency=currency,
        min_confidence=min_confidence,
        ai_error=ai_error,
    )
