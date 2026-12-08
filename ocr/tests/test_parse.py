from finance_ocr.parse import (
    TextLine,
    extract_items,
    find_inn,
    find_merchant,
    find_total,
    parse_datetime,
)


def line(text: str, confidence: float = 0.9, top: int = 0) -> TextLine:
    return TextLine(text=text, confidence=confidence, top=top)


def test_datetime_parsing() -> None:
    assert parse_datetime("08.12.2026 20:30") == "2026-12-08T20:30:00"
    assert parse_datetime("08/12/26 20:30:45") == "2026-12-08T20:30:45"
    assert parse_datetime("no date here") is None


def test_merchant_inn_total() -> None:
    lines = [
        line("ООО «Магнит»"),
        line("INN 7700000000"),
        line("TOTAL 250.00", 0.8),
    ]
    merchant, _ = find_merchant(lines)
    assert merchant == "ООО «Магнит»"
    inn, _ = find_inn(lines)
    assert inn == "7700000000"
    total, _ = find_total(lines)
    assert total == 250.00


def test_total_prefers_total_over_vat_breakdown() -> None:
    lines = [
        line("ИТОГО 250.00"),
        line("СУММА НДС 25.00"),
        line("НАЛИЧНЫМИ 250.00"),
    ]
    total, _ = find_total(lines)
    assert total == 250.00


def test_extract_items_quantity_and_single_sum() -> None:
    lines = [
        line("1. Молоко 2 x 100.00 200.00"),
        line("Хлеб 50.00"),
        line("ИТОГО 250.00"),
        line("ИНН 7700000000"),
    ]
    items = extract_items(lines)
    assert len(items) == 2
    assert items[0]["name_normalized"] == "молоко"
    assert items[0]["qty"] == 2
    assert items[0]["sum"] == 200.00
    assert items[1]["name_normalized"] == "хлеб"
    assert items[1]["sum"] == 50.00


def test_item_with_qty_and_price_without_sum() -> None:
    items = extract_items([line("MILK 2 x 100.00")])
    assert len(items) == 1
    assert items[0]["qty"] == 2
    assert items[0]["price"] == 100.00
    assert items[0]["sum"] == 200.00
