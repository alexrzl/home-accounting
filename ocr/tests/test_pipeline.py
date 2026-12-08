import json
from pathlib import Path

import qrcode
from PIL import Image, ImageDraw, ImageFont

from finance_ocr import recognize_receipt


def _synthetic_receipt(path: Path) -> None:
    image = Image.new("RGB", (1000, 900), "white")
    draw = ImageDraw.Draw(image)
    qr = qrcode.make(
        "t=20261208T2030&s=250.00&fn=9289000100123456&i=12345&fp=1234567890&n=2",
        box_size=8,
        border=4,
    ).convert("RGB")
    image.paste(qr, (610, 30))

    font = ImageFont.load_default(size=34)
    draw.text((30, 40), "MAGNIT", fill="black", font=font)
    draw.text((30, 90), "INN 7700000000", fill="black", font=font)
    draw.text((30, 140), "08.12.2026 20:30", fill="black", font=font)
    draw.text((30, 220), "MILK 2 x 100.00 200.00", fill="black", font=font)
    draw.text((30, 280), "BREAD 50.00", fill="black", font=font)
    draw.text((30, 380), "TOTAL 250.00", fill="black", font=font)
    draw.text((30, 450), "CASH", fill="black", font=font)
    image.save(path, format="JPEG", quality=95)


def test_recognize_synthetic_receipt(tmp_path: Path) -> None:
    image_path = tmp_path / "receipt.jpg"
    _synthetic_receipt(image_path)
    result = json.loads(
        recognize_receipt(
            str(image_path), lang="eng", tesseract_cmd=None, psm=6
        )
    )
    receipt = result["receipt"]
    assert result["schema_version"] == 1
    assert receipt["qr"]["fn"] == "9289000100123456"
    assert receipt["total"] == 250.00
    assert receipt["purchased_at"] == "2026-12-08T20:30:00"
    assert len(receipt["image_sha256"]) == 64
    assert len(receipt["image_phash"]) == 16
    assert receipt["overall_confidence"] > 0
    assert "qr_not_found" not in receipt["warnings"]
    assert "total_missing" not in receipt["warnings"]
