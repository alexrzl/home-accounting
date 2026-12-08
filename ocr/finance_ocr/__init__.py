"""Finance OCR: локальное распознавание чеков (OpenCV + QR ФНС + Tesseract).

Публичный вход для Rust/PyO3: `recognize_receipt(path, ...) -> str` (JSON).
Никаких сетевых вызовов и внешних API ФНС.
"""

from .pipeline import OcrError, recognize_receipt

__all__ = ["OcrError", "recognize_receipt"]
