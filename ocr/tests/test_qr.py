from finance_ocr.qr import parse_fns_qr


def test_parse_raw_fns_qr() -> None:
    payload = parse_fns_qr(
        "t=20261208T2030&s=1234.56&fn=9289000100123456&i=12345&fp=1234567890&n=3"
    )
    assert payload is not None
    assert payload.fn == "9289000100123456"
    assert payload.receipt_id == "12345"
    assert payload.fp == "1234567890"
    assert payload.total == 1234.56
    assert payload.purchased_at == "2026-12-08T20:30:00"
    assert payload.item_count == 3


def test_parse_url_and_percent_encoding() -> None:
    payload = parse_fns_qr(
        "https://check.ofd.ru/rec?t=20261208T203045&s=99.90&fn=1&i=2&fp=3&n=1"
    )
    assert payload is not None
    assert payload.total == 99.90
    assert payload.purchased_at == "2026-12-08T20:30:45"


def test_parse_rejects_non_fns_qr() -> None:
    assert parse_fns_qr("https://example.com/product/42") is None
    assert parse_fns_qr("") is None
