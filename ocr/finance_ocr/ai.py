"""AI-распознавание чека через OpenAI-совместимый Vision API.

Используется только стандартная библиотека (urllib), без внешних зависимостей
и без сетевых вызовов ФНС. Запросы идут на настроенный пользователем
`ocr.ai.base_url`; API-ключ передаётся из Rust (keyring/env).
"""

from __future__ import annotations

import base64
import hashlib
import io
import json
import math
import re
import time
import urllib.error
import urllib.request
from datetime import datetime
from pathlib import Path
from typing import Any

from .parse import normalize_name, parse_amount, parse_datetime
from .preprocess import decode_image, dhash, prepare_image
from .qr import mask_qr, read_qr
from .receipt import AI_CONFIDENCE, finalize_receipt

MAX_IMAGE_BYTES = 20 * 1024 * 1024
MAX_RESPONSE_BYTES = 2 * 1024 * 1024
MAX_ITEMS = 500
AI_MAX_ATTEMPTS = 3
AI_RETRY_BASE_DELAY = 0.5
AI_RETRYABLE_STATUS = (429, 500, 502, 503, 504)


class AiOcrError(Exception):
    """Ошибка AI-распознавания; повод перейти на Tesseract-фолбэк."""


SYSTEM_PROMPT = (
    "Ты — OCR-модуль для кассовых чеков. Извлекай только то, что реально видно "
    "на изображении, и не выдумывай данные. Ответь строго одним JSON-объектом "
    "без пояснений и без markdown."
)

USER_PROMPT = (
    "Распознай чек и верни JSON по схеме:\n"
    '{"merchant": string|null, "inn": string|null, '
    '"purchased_at": "YYYY-MM-DDTHH:MM:SS"|null, "total": number|null, '
    '"payment_type": "cash"|"card"|null, '
    '"items": [{"name": string, "qty": number, "price": number, "sum": number}]}\n'
    "Правила:\n"
    "- merchant — название магазина или продавца (не адрес и не ИНН);\n"
    "- inn — ИНН продавца из 10 или 12 цифр;\n"
    f"- purchased_at — локальные дата и время чека; год сейчас {datetime.now().year}, "
    "российские даты обычно ДД.ММ.ГГГГ; если времени нет — 00:00:00;\n"
    "- total — итоговая сумма к оплате (не НДС и не подытог);\n"
    "- payment_type — cash для наличных, card для карты/безналичной оплаты; "
    "иначе null;\n"
    "- items — все позиции чека: наименование, количество (если не указано — 1), "
    "цена за единицу и сумма позиции; скидки, НДС и итог в items не включай;\n"
    "- числа — без пробелов, символов валюты и запятых;\n"
    "- если поле не читается или отсутствует — null (для items — [])."
)


def _image_mime(raw: bytes) -> str:
    if raw.startswith(b"\x89PNG\r\n\x1a\n"):
        return "image/png"
    if raw.startswith(b"\xff\xd8\xff"):
        return "image/jpeg"
    if raw[:4] == b"RIFF" and raw[8:12] == b"WEBP":
        return "image/webp"
    if raw.startswith((b"GIF87a", b"GIF89a")):
        return "image/gif"
    if raw.startswith(b"BM"):
        return "image/bmp"
    if raw.startswith((b"II*\x00", b"MM\x00*")):
        return "image/tiff"
    return "image/jpeg"


def _redact(text: str, api_key: str) -> str:
    """Не дать ключу/заголовку провайдера попасть в ai_error и БД."""
    if api_key:
        text = text.replace(api_key, "***")
    return re.sub(r"(?i)(Bearer\s+)\S+", r"\1***", text)


def _chat_url(base_url: str) -> str:
    url = base_url.strip().rstrip("/")
    if url.endswith("/chat/completions"):
        return url
    return f"{url}/chat/completions"


def _build_payload(
    raw: bytes,
    model: str,
    *,
    system_prompt: str = SYSTEM_PROMPT,
    user_prompt: str = USER_PROMPT,
) -> dict[str, Any]:
    data_url = f"data:{_image_mime(raw)};base64,{base64.b64encode(raw).decode('ascii')}"
    return {
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {
                "role": "user",
                "content": [
                    {"type": "text", "text": user_prompt},
                    {"type": "image_url", "image_url": {"url": data_url}},
                ],
            },
        ],
    }


def _response_text(payload: Any) -> str:
    if not isinstance(payload, dict):
        raise AiOcrError("ai response is not a JSON object")
    choices = payload.get("choices")
    if not isinstance(choices, list) or not choices:
        error = payload.get("error")
        if isinstance(error, dict) and isinstance(error.get("message"), str):
            raise AiOcrError(f"ai error: {error['message']}")
        raise AiOcrError("ai response has no choices")
    first = choices[0]
    message = first.get("message") if isinstance(first, dict) else None
    content = message.get("content") if isinstance(message, dict) else None
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        parts: list[str] = []
        for part in content:
            if isinstance(part, dict) and isinstance(part.get("text"), str):
                parts.append(part["text"])
            elif isinstance(part, str):
                parts.append(part)
        if parts:
            return "".join(parts)
    raise AiOcrError("ai response has no message content")


def request_chat_completion(
    *,
    base_url: str,
    model: str,
    raw_image: bytes,
    api_key: str = "",
    timeout: float = 120.0,
    system_prompt: str = SYSTEM_PROMPT,
    user_prompt: str = USER_PROMPT,
) -> str:
    """POST /chat/completions и вернуть текст ответа модели."""
    url = _chat_url(base_url)
    body = json.dumps(
        _build_payload(
            raw_image,
            model,
            system_prompt=system_prompt,
            user_prompt=user_prompt,
        ),
        ensure_ascii=False,
    ).encode("utf-8")
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    if api_key:
        headers["Authorization"] = f"Bearer {api_key}"
    chunk = b""
    last_error: AiOcrError | None = None
    for attempt in range(AI_MAX_ATTEMPTS):
        request = urllib.request.Request(url, data=body, headers=headers, method="POST")
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                chunk = response.read(MAX_RESPONSE_BYTES + 1)
            break
        except urllib.error.HTTPError as error:
            try:
                detail = error.read(2000).decode("utf-8", "replace").strip()
            except Exception:  # noqa: BLE001 - тело ошибки может быть недоступно
                detail = ""
            detail = _redact(detail, api_key)
            suffix = f": {detail}" if detail else ""
            last_error = AiOcrError(f"ai http {error.code}{suffix}")
            if error.code in AI_RETRYABLE_STATUS and attempt < AI_MAX_ATTEMPTS - 1:
                time.sleep(AI_RETRY_BASE_DELAY * (2**attempt))
                continue
            raise last_error from error
        except (urllib.error.URLError, TimeoutError, OSError) as error:
            reason = getattr(error, "reason", error)
            last_error = AiOcrError(f"ai request failed: {_redact(str(reason), api_key)}")
            timed_out = isinstance(error, TimeoutError) or isinstance(reason, TimeoutError)
            if not timed_out and attempt < AI_MAX_ATTEMPTS - 1:
                time.sleep(AI_RETRY_BASE_DELAY * (2**attempt))
                continue
            raise last_error from error
    else:
        raise last_error or AiOcrError("ai request failed")
    if len(chunk) > MAX_RESPONSE_BYTES:
        raise AiOcrError("ai response is too large")
    try:
        payload = json.loads(chunk.decode("utf-8", "replace"))
    except json.JSONDecodeError as error:
        raise AiOcrError(f"ai response is not JSON: {error}") from error
    return _response_text(payload)


def extract_json_object(text: str) -> dict[str, Any]:
    """Достать JSON-объект из ответа модели (markdown/текст вокруг допустимы)."""
    if not isinstance(text, str) or not text.strip():
        raise AiOcrError("ai returned empty response")
    candidates: list[str] = []
    fenced = re.search(r"```(?:json)?\s*(.*?)```", text, re.DOTALL | re.IGNORECASE)
    if fenced:
        candidates.append(fenced.group(1).strip())
    candidates.append(text.strip())
    decoder = json.JSONDecoder()
    for candidate in candidates:
        try:
            direct = json.loads(candidate)
            if isinstance(direct, dict):
                return direct
        except json.JSONDecodeError:
            pass
        index = candidate.find("{")
        while index != -1:
            try:
                parsed, _ = decoder.raw_decode(candidate[index:])
            except json.JSONDecodeError:
                index = candidate.find("{", index + 1)
                continue
            if isinstance(parsed, dict):
                return parsed
            index = candidate.find("{", index + 1)
    raise AiOcrError("ai returned invalid JSON")


def _as_text(value: Any, limit: int = 500) -> str | None:
    if value is None or isinstance(value, bool):
        return None
    if isinstance(value, (str, int, float)):
        text = str(value).strip()
        return text[:limit] if text else None
    return None


def _as_amount(value: Any) -> float | None:
    if isinstance(value, bool):
        return None
    amount: float | None = None
    if isinstance(value, (int, float)):
        amount = float(value)
    elif isinstance(value, str):
        amount = parse_amount(value)
    if amount is None or not math.isfinite(amount) or amount < 0:
        return None
    return round(amount, 2)


def _as_datetime(value: Any) -> str | None:
    text = _as_text(value, limit=64)
    if not text:
        return None
    cleaned = text.replace("Z", "+00:00")
    try:
        parsed = datetime.fromisoformat(cleaned)
    except ValueError:
        return parse_datetime(text)
    # Время чека — локальное: offset из ответа модели не сдвигаем.
    parsed = parsed.replace(tzinfo=None)
    return parsed.isoformat(timespec="seconds")


def _as_inn(value: Any) -> str | None:
    text = _as_text(value, limit=64)
    if not text:
        return None
    digits = re.sub(r"\D", "", text)
    return digits if len(digits) in (10, 12) else None


def _as_payment_type(value: Any) -> str | None:
    text = (_as_text(value, limit=32) or "").lower()
    if not text:
        return None
    if any(word in text for word in ("card", "карт", "безнал", "электрон")):
        return "card"
    if any(word in text for word in ("cash", "налич")):
        return "cash"
    return None


def _as_items(value: Any) -> list[dict[str, Any]]:
    if not isinstance(value, list):
        return []
    items: list[dict[str, Any]] = []
    for entry in value:
        if len(items) >= MAX_ITEMS:
            break
        if not isinstance(entry, dict):
            continue
        name = _as_text(entry.get("name") or entry.get("name_raw"))
        if not name:
            continue
        qty = _as_amount(entry.get("qty", entry.get("quantity")))
        if qty is None or qty <= 0:
            qty = 1.0
        price = _as_amount(entry.get("price"))
        total = _as_amount(entry.get("sum", entry.get("total", entry.get("amount"))))
        if total is None and price is not None:
            total = round(price * qty, 2)
        if price is None and total is not None:
            price = round(total / qty, 2)
        if total is None or total <= 0 or price is None:
            continue
        items.append(
            {
                "name_raw": name,
                "name_normalized": normalize_name(name),
                "qty": round(qty, 3),
                "price": round(price, 2),
                "sum": round(total, 2),
                "confidence": AI_CONFIDENCE,
            }
        )
    return items


def _confidence(present: bool) -> float:
    return AI_CONFIDENCE if present else 0.0


def recognize_receipt_ai(
    image_path: str,
    *,
    base_url: str,
    model: str,
    api_key: str = "",
    timeout: float = 120.0,
    currency: str = "RUB",
    min_confidence: float = 0.6,
    image_sha256: str | None = None,
) -> str:
    """Распознать чек Vision-моделью; при любой проблеме — `AiOcrError`."""
    if not base_url.strip() or not model.strip():
        raise AiOcrError("ai ocr is not configured: set ocr.ai.base_url and ocr.ai.model")
    path = Path(image_path)
    if not path.is_file():
        raise AiOcrError(f"image not found: {image_path}")
    raw = path.read_bytes()
    if not raw:
        raise AiOcrError(f"image is empty: {image_path}")
    if len(raw) > MAX_IMAGE_BYTES:
        raise AiOcrError(f"image is too large for ai ocr (> {MAX_IMAGE_BYTES // (1024 * 1024)} MB)")

    content = request_chat_completion(
        base_url=base_url,
        model=model,
        raw_image=raw,
        api_key=api_key,
        timeout=timeout,
    )
    parsed = extract_json_object(content)

    merchant = _as_text(parsed.get("merchant"))
    inn = _as_inn(parsed.get("inn"))
    purchased_at = _as_datetime(parsed.get("purchased_at"))
    total = _as_amount(parsed.get("total"))
    payment_type = _as_payment_type(parsed.get("payment_type"))
    items = _as_items(parsed.get("items"))
    if not any((merchant, inn, purchased_at, total is not None, items)):
        raise AiOcrError("ai returned no receipt fields")

    image = decode_image(str(path))
    prepared, steps = prepare_image(image)
    qr_payload, warnings, _ = read_qr(image)
    prepared_payload, prepared_warnings, boxes = read_qr(prepared)
    if qr_payload is None:
        qr_payload, warnings = prepared_payload, prepared_warnings
    if boxes:
        prepared = mask_qr(prepared, boxes)

    sha = image_sha256 or hashlib.sha256(raw).hexdigest()
    # Сумма, не подтверждённая фискальным QR, не должна уходить в автопроводку:
    # фиксированная уверенность модели некалибрована, поэтому такой чек — needs_review.
    qr_confirms_total = qr_payload is not None and qr_payload.total is not None
    if not qr_confirms_total:
        warnings = [*warnings, "ai_total_unverified"]
    field_confidence = {
        "merchant": _confidence(merchant is not None),
        "inn": _confidence(inn is not None),
        "purchased_at": _confidence(purchased_at is not None),
        "total": _confidence(total is not None),
        "items": _confidence(bool(items)),
    }
    return finalize_receipt(
        merchant=merchant,
        inn=inn,
        purchased_at=purchased_at,
        total=total,
        currency=currency,
        payment_type=payment_type,
        qr_payload=qr_payload,
        items=items,
        image_sha256=sha,
        image_phash=dhash(prepared),
        overall_confidence=AI_CONFIDENCE if qr_confirms_total else 0.55,
        field_confidence=field_confidence,
        warnings=warnings,
        preprocess_steps=steps,
        min_confidence=min_confidence,
        engine="ai",
    )


def test_ai_connection(
    *,
    base_url: str,
    model: str,
    api_key: str = "",
    timeout: float = 120.0,
) -> str:
    """Проверить эндпоинт/ключ/модель реальным tiny vision-запросом."""
    if not base_url.strip() or not model.strip():
        raise AiOcrError("ai ocr is not configured: set ocr.ai.base_url and ocr.ai.model")
    from PIL import Image, ImageDraw

    image = Image.new("RGB", (96, 48), "white")
    ImageDraw.Draw(image).text((8, 14), "OK", fill="black")
    buffer = io.BytesIO()
    image.save(buffer, format="PNG")
    content = request_chat_completion(
        base_url=base_url,
        model=model,
        raw_image=buffer.getvalue(),
        api_key=api_key,
        timeout=timeout,
        system_prompt="Ты проверяешь доступность vision-модели. Ответь коротко.",
        user_prompt="Что написано на изображении? Ответь одним словом.",
    )
    text = " ".join(content.split())
    if not text:
        return "ok"
    return text[:200] + ("…" if len(text) > 200 else "")


__all__ = [
    "AI_CONFIDENCE",
    "AiOcrError",
    "extract_json_object",
    "recognize_receipt_ai",
    "request_chat_completion",
    "test_ai_connection",
]
