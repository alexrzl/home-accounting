"""Парсинг текста чека (FR-OCR-04): продавец/ИНН/дата/итог/позиции/оплата."""

from __future__ import annotations

import re
from dataclasses import dataclass
from datetime import datetime
from typing import Any

AMOUNT = r"(?:\d{1,3}(?:[ \u00a0]\d{3})*[.,]\d{2}|\d+[.,]\d{2})"
DATE_RE = re.compile(r"(\d{1,2})[./-](\d{1,2})[./-](\d{2,4})")
TIME_RE = re.compile(r"(\d{1,2}):(\d{2})(?::(\d{2}))?")
INN_RE = re.compile(r"(?:ИНН|INN)\s*[:№]?\s*(\d{10,12})", re.IGNORECASE)
# Сильные метки итога; НДС/VAT после метки — это разбивка, а не итог.
STRONG_TOTAL_RE = re.compile(
    rf"(?:ИТОГО|ИТОГ|К\s*ОПЛАТЕ|TOTAL|AMOUNT\s+DUE)(?!\w)(?!\s*(?:НДС|VAT))[^\d]{{0,16}}({AMOUNT})",
    re.IGNORECASE,
)
WEAK_TOTAL_RE = re.compile(
    rf"(?:СУММА|ВСЕГО|SUBTOTAL)[^\d]{{0,16}}({AMOUNT})", re.IGNORECASE
)
ORG_RE = re.compile(r"\b(ООО|ИП|АО|ПАО|ЗАО|ОАО|НКО)\b", re.IGNORECASE)
SKIP_RE = re.compile(
    r"ИНН|КПП|АДРЕС|ТЕЛЕФОН|ТЕЛ\.|КАССИР|СМЕНА|ДОКУМЕНТ|ОФД|ФН\s|ФП\s|"
    r"QR|САЙТ|WWW\.|СПАСИБО|КАССОВЫЙ|ПРИХОД|РАСХОД|ЭЛЕКТРОН|НАЛИЧН|КАРТ[АОЙ]|"
    r"ИТОГ|ИТОГО|К\s*ОПЛАТЕ|СУММА|ВСЕГО|TOTAL|SUBTOTAL|CASH|CARD|CHANGE|"
    r"VAT|RECEIPT|THANK|INN|TAX",
    re.IGNORECASE,
)
MONEY_RE = re.compile(AMOUNT)


@dataclass
class TextLine:
    text: str
    confidence: float
    top: int = 0

    @property
    def letters(self) -> int:
        return sum(character.isalpha() for character in self.text)


def lines_from_tesseract_data(data: dict[str, list[Any]]) -> list[TextLine]:
    """Склеить слова Tesseract в строки с confidence (0..1)."""
    grouped: dict[tuple[int, int, int], list[tuple[str, float, int]]] = {}
    texts = data.get("text", [])
    confs = data.get("conf", [])
    tops = data.get("top", [])
    blocks = data.get("block_num", [])
    paragraphs = data.get("par_num", [])
    line_numbers = data.get("line_num", [])
    for index, raw_text in enumerate(texts):
        text = str(raw_text).strip()
        if not text:
            continue
        try:
            confidence = float(confs[index]) if index < len(confs) else -1.0
        except (TypeError, ValueError):
            confidence = -1.0
        if confidence < 0:
            continue
        key = (
            int(blocks[index]) if index < len(blocks) else 0,
            int(paragraphs[index]) if index < len(paragraphs) else 0,
            int(line_numbers[index]) if index < len(line_numbers) else 0,
        )
        grouped.setdefault(key, []).append(
            (text, confidence, int(tops[index]) if index < len(tops) else 0)
        )
    lines: list[TextLine] = []
    for words in grouped.values():
        text = " ".join(word for word, _, _ in words).strip()
        if not text:
            continue
        confidence = sum(value for _, value, _ in words) / (len(words) * 100.0)
        top = min(top for _, _, top in words)
        lines.append(TextLine(text=text, confidence=max(0.0, min(1.0, confidence)), top=top))
    lines.sort(key=lambda line: line.top)
    return lines


def parse_amount(value: str | None) -> float | None:
    if not value:
        return None
    cleaned = value.replace("\u00a0", "").replace(" ", "").replace(",", ".")
    try:
        amount = float(cleaned)
    except ValueError:
        return None
    return round(amount, 2) if amount >= 0 else None


def parse_datetime(text: str) -> str | None:
    date_match = DATE_RE.search(text)
    if not date_match:
        return None
    day, month, year = (int(part) for part in date_match.groups())
    if year < 100:
        year += 2000
    time_match = TIME_RE.search(text)
    hour = minute = second = 0
    if time_match:
        hour, minute = int(time_match.group(1)), int(time_match.group(2))
        second = int(time_match.group(3) or 0)
    try:
        return datetime(year, month, day, hour, minute, second).isoformat(timespec="seconds")
    except ValueError:
        return None


def normalize_name(raw: str) -> str:
    text = re.sub(r"^\s*\d+[.)]\s*", "", raw)
    text = text.replace("*", " ").replace("|", " ").replace("_", " ")
    text = re.sub(r"\s+", " ", text).strip().lower()
    return text


def find_merchant(lines: list[TextLine]) -> tuple[str | None, float]:
    candidates = [
        line
        for line in lines[:12]
        if line.letters >= 2 and not SKIP_RE.search(line.text)
    ]
    for line in candidates:
        if ORG_RE.search(line.text):
            return line.text.strip(), line.confidence
    for line in candidates:
        if len(line.text.strip()) >= 3:
            return line.text.strip(), line.confidence
    return None, 0.0


def find_inn(lines: list[TextLine]) -> tuple[str | None, float]:
    for line in lines:
        match = INN_RE.search(line.text)
        if match:
            return match.group(1), line.confidence
    return None, 0.0


def find_total(lines: list[TextLine]) -> tuple[float | None, float]:
    weak: tuple[float | None, float] = (None, 0.0)
    for line in lines:
        match = STRONG_TOTAL_RE.search(line.text)
        if match:
            amount = parse_amount(match.group(1))
            if amount is not None:
                # первый сильный итог сверху: НДС/разбивка ниже не перетирают его
                return amount, line.confidence
        match = WEAK_TOTAL_RE.search(line.text)
        if match:
            amount = parse_amount(match.group(1))
            if amount is not None:
                weak = (amount, line.confidence)
    return weak


def find_payment_type(text: str) -> str | None:
    if re.search(r"НАЛИЧН|CASH", text, re.IGNORECASE):
        return "cash"
    if re.search(r"КАРТ[АОЙ]|БЕЗНАЛИЧ|ЭЛЕКТРОН|CARD|NON-?CASH", text, re.IGNORECASE):
        return "card"
    return None


def extract_items(lines: list[TextLine]) -> list[dict[str, Any]]:
    """Позиции: берём имя до первой суммы и до трёх чисел в строке.

    OCR часто оставляет мусор в конце строки, поэтому не полагаемся на
    якорные regex вида `name qty x price sum` — извлекаем любые суммы.
    """
    items: list[dict[str, Any]] = []
    for line in lines:
        raw = " ".join(line.text.strip().split())
        if len(raw) < 4 or line.letters < 2 or SKIP_RE.search(raw):
            continue
        if DATE_RE.search(raw) and len(raw) < 32:
            continue
        amounts: list[tuple[int, float]] = []
        for match in MONEY_RE.finditer(raw):
            value = parse_amount(match.group(0))
            if value is not None:
                amounts.append((match.start(), value))
        if not amounts:
            continue

        name = raw[: amounts[0][0]].strip()
        qty_match = re.search(r"(\d+(?:[.,]\d+)?)\s*[xX×*]\s*", raw)
        qty = 1.0
        if qty_match:
            qty = parse_amount(qty_match.group(1)) or 1.0
            if qty <= 0:
                qty = 1.0
            # "MILK 2 x " → "MILK"
            name = re.sub(r"\s+\d+(?:[.,]\d+)?\s*[xX×*]\s*$", "", name).strip()
        name = re.sub(r"^\s*\d+[.)]\s*", "", name).strip()
        if len(name) < 2 or not re.search(r"[A-Za-zА-Яа-яЁё]", name):
            continue

        values = [value for _, value in amounts]
        if len(values) >= 2:
            # "NAME 2 x 100.00 200.00" или "NAME 100.00 200.00"
            price = values[-2]
            total = values[-1]
        elif qty != 1.0:
            # OCR потерял сумму: есть только цена за единицу
            price = values[0]
            total = round(qty * price, 2)
        else:
            total = values[0]
            price = total
        if total <= 0:
            continue
        items.append(
            {
                "name_raw": name,
                "name_normalized": normalize_name(name),
                "qty": round(qty, 3),
                "price": round(price if price is not None else total, 2),
                "sum": round(total, 2),
                "confidence": round(line.confidence, 4),
            }
        )
    return items
