"""Декодирование QR и разбор фискального QR ФНС (FR-OCR-02).

QR чека содержит t/s/fn/i/fp/n; позиций в нём нет. Значения могут быть
как query-string (`t=...&s=...`), так и в URL (`https://...?t=...`).
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from datetime import datetime
from typing import Any
from urllib.parse import parse_qs, urlparse

import cv2
import numpy as np
from pyzbar.pyzbar import decode as zbar_decode


@dataclass
class QrPayload:
    fn: str | None = None
    receipt_id: str | None = None  # i
    fp: str | None = None
    total: float | None = None  # s
    purchased_at: str | None = None  # t, ISO8601
    item_count: int | None = None  # n

    @property
    def complete(self) -> bool:
        return bool(self.fn and self.receipt_id and self.fp)

    def to_dict(self) -> dict[str, Any]:
        return {
            "fn": self.fn,
            "i": self.receipt_id,
            "fp": self.fp,
            "s": self.total,
            "t": self.purchased_at,
            "n": self.item_count,
        }


QrBox = tuple[int, int, int, int]


def _bbox_from_points(points: np.ndarray) -> QrBox:
    flattened = np.asarray(points, dtype="float32").reshape(-1, 2)
    left = int(flattened[:, 0].min())
    top = int(flattened[:, 1].min())
    width = int(flattened[:, 0].max()) - left
    height = int(flattened[:, 1].max()) - top
    return left, top, max(0, width), max(0, height)


def decode_qr_entries(image: np.ndarray) -> list[tuple[str, QrBox | None]]:
    """pyzbar + OpenCV QRCodeDetector: тексты и bounding-box для маскирования."""
    entries: list[tuple[str, QrBox | None]] = []
    texts: set[str] = set()
    candidates = [image]
    if image.ndim == 3:
        candidates.append(cv2.cvtColor(image, cv2.COLOR_BGR2GRAY))

    for candidate in candidates:
        try:
            for decoded in zbar_decode(candidate):
                text = decoded.data.decode("utf-8", errors="replace").strip()
                if text and text not in texts:
                    rect = decoded.rect
                    box = (int(rect.left), int(rect.top), int(rect.width), int(rect.height))
                    entries.append((text, box))
                    texts.add(text)
        except Exception:  # noqa: BLE001 - pyzbar может бросить на нестандартном изображении
            pass

        try:
            detector = cv2.QRCodeDetector()
            if hasattr(detector, "detectAndDecodeMulti"):
                ok, decoded_texts, points, _ = detector.detectAndDecodeMulti(candidate)
                if ok and points is not None:
                    for index, text in enumerate(decoded_texts):
                        text = (text or "").strip()
                        if text and text not in texts:
                            qr_box: QrBox | None = None
                            if index < len(points):
                                qr_box = _bbox_from_points(points[index])
                            entries.append((text, qr_box))
                            texts.add(text)
            text, points, _ = detector.detectAndDecode(candidate)
            text = (text or "").strip()
            if text and text not in texts:
                box = _bbox_from_points(points) if points is not None else None
                entries.append((text, box))
                texts.add(text)
        except Exception:  # noqa: BLE001
            pass
    return entries


def decode_qr_texts(image: np.ndarray) -> list[str]:
    return [text for text, _ in decode_qr_entries(image)]


def _parse_time(value: str) -> str | None:
    value = value.strip()
    # strptime слишком лоялен: %H%M%S принимает 4-значное "2030" как 20:03:00,
    # поэтому выбираем формат по длине/форме, а не перебором.
    formats: list[str] = []
    if re.fullmatch(r"\d{8}T\d{6}", value):
        formats.append("%Y%m%dT%H%M%S")
    elif re.fullmatch(r"\d{8}T\d{4}", value):
        formats.append("%Y%m%dT%H%M")
    elif re.fullmatch(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}", value):
        formats.append("%Y-%m-%dT%H:%M:%S")
    elif re.fullmatch(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}", value):
        formats.append("%Y-%m-%dT%H:%M")
    for fmt in formats:
        try:
            return datetime.strptime(value, fmt).isoformat(timespec="seconds")
        except ValueError:
            continue
    return None


def _parse_amount(value: str | None) -> float | None:
    if value is None:
        return None
    cleaned = value.replace("\u00a0", "").replace(" ", "").replace(",", ".")
    try:
        amount = float(cleaned)
    except ValueError:
        return None
    return amount if amount >= 0 else None


def parse_fns_qr(text: str) -> QrPayload | None:
    """Разобрать FNS QR; вернуть None, если это не фискальный QR."""
    raw = text.strip()
    if not raw:
        return None

    queries: list[dict[str, list[str]]] = []
    if "?" in raw:
        queries.append(parse_qs(urlparse(raw).query, keep_blank_values=True))
    if "&" in raw or "=" in raw:
        queries.append(parse_qs(raw, keep_blank_values=True))

    for query in queries:
        fn = _first_value(query, "fn")
        receipt_id = _first_value(query, "i")
        fp = _first_value(query, "fp")
        if not (fn and receipt_id and fp):
            continue
        purchased_at = None
        raw_time = _first_value(query, "t")
        if raw_time:
            purchased_at = _parse_time(raw_time)
        raw_count = _first_value(query, "n")
        item_count = int(raw_count) if raw_count and raw_count.isdigit() else None
        return QrPayload(
            fn=fn,
            receipt_id=receipt_id,
            fp=fp,
            total=_parse_amount(_first_value(query, "s")),
            purchased_at=purchased_at,
            item_count=item_count,
        )
    return None


def _first_value(query: dict[str, list[str]], key: str) -> str | None:
    values = query.get(key)
    return values[0].strip() if values and values[0].strip() else None


def read_qr(
    image: np.ndarray,
) -> tuple[QrPayload | None, list[str], list[QrBox]]:
    """Найти первый валидный фискальный QR: payload, warnings, все QR-боксы."""
    warnings: list[str] = []
    entries = decode_qr_entries(image)
    if not entries:
        return None, ["qr_not_found"], []
    boxes = [box for _, box in entries if box is not None]
    for text, _ in entries:
        payload = parse_fns_qr(text)
        if payload is not None:
            if not payload.complete:
                warnings.append("qr_incomplete")
            if payload.total is None:
                warnings.append("qr_total_missing")
            if payload.purchased_at is None:
                warnings.append("qr_date_missing")
            return payload, warnings, boxes
    return None, ["qr_not_fns"], boxes


def mask_qr(gray: np.ndarray, boxes: list[QrBox], padding: int = 12) -> np.ndarray:
    """Закрасить QR белым: его пиксели не должны портить dHash/confidence."""
    output = gray.copy()
    height, width = output.shape[:2]
    for left, top, box_width, box_height in boxes:
        x0 = max(0, left - padding)
        y0 = max(0, top - padding)
        x1 = min(width - 1, left + box_width + padding)
        y1 = min(height - 1, top + box_height + padding)
        cv2.rectangle(output, (x0, y0), (x1, y1), 255, -1)
    return output
