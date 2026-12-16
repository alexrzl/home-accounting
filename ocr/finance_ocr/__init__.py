"""Finance OCR: распознавание чеков (OpenCV + QR ФНС + Tesseract),
опционально OpenAI-совместимый Vision API (с фолбэком на Tesseract).

Публичный вход для Rust/PyO3: `recognize_receipt(path, ...) -> str` (JSON).
Сетевые запросы — только к настроенному пользователем AI-эндпоинту.
"""

from .ai import test_ai_connection
from .pipeline import OcrError, recognize_receipt

__all__ = ["OcrError", "recognize_receipt", "test_ai_connection"]
