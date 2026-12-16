"""Препроцессинг чека (FR-OCR-01): perspective, deskew, denoise, contrast.

Возвращаем grayscale-изображение, пригодное для Tesseract. Все шаги
best-effort: если контур/угол не найден, изображение не портится.
"""

from __future__ import annotations

import cv2
import numpy as np


def decode_image(path: str) -> np.ndarray:
    """Чтение с Unicode-путём (Windows): imdecode, а не imread."""
    buffer = np.fromfile(path, dtype=np.uint8)
    if buffer.size == 0:
        raise ValueError(f"empty image: {path}")
    image = cv2.imdecode(buffer, cv2.IMREAD_COLOR)
    if image is None:
        raise ValueError(f"cannot decode image: {path}")
    return image


def _resize_max(image: np.ndarray, max_side: int = 2400) -> np.ndarray:
    height, width = image.shape[:2]
    longest = max(height, width)
    if longest <= max_side:
        return image
    scale = max_side / longest
    return cv2.resize(
        image, (int(width * scale), int(height * scale)), interpolation=cv2.INTER_AREA
    )


def _order_points(points: np.ndarray) -> np.ndarray:
    rect = np.zeros((4, 2), dtype="float32")
    sums = points.sum(axis=1)
    rect[0] = points[np.argmin(sums)]
    rect[2] = points[np.argmax(sums)]
    diffs = np.diff(points, axis=1).ravel()
    rect[1] = points[np.argmin(diffs)]
    rect[3] = points[np.argmax(diffs)]
    return rect


def _warp_perspective(image: np.ndarray) -> np.ndarray | None:
    gray = cv2.cvtColor(image, cv2.COLOR_BGR2GRAY)
    blurred = cv2.GaussianBlur(gray, (5, 5), 0)
    edges = cv2.Canny(blurred, 50, 150)
    edges = cv2.dilate(edges, np.ones((3, 3), np.uint8), iterations=1)
    contours, _ = cv2.findContours(edges, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    image_area = float(image.shape[0] * image.shape[1])
    best: np.ndarray | None = None
    best_area = 0.0
    for contour in contours:
        area = cv2.contourArea(contour)
        if area < image_area * 0.20:
            continue
        perimeter = cv2.arcLength(contour, True)
        approx = cv2.approxPolyDP(contour, 0.02 * perimeter, True)
        if len(approx) != 4 or not cv2.isContourConvex(approx):
            continue
        if area > best_area:
            best_area = area
            best = approx
    if best is None:
        return None
    points = _order_points(best.reshape(4, 2).astype("float32"))
    top_left, top_right, bottom_right, bottom_left = points
    width = int(
        max(np.linalg.norm(bottom_right - bottom_left), np.linalg.norm(top_right - top_left))
    )
    height = int(
        max(np.linalg.norm(top_right - bottom_right), np.linalg.norm(top_left - bottom_left))
    )
    if width < 200 or height < 200:
        return None
    destination = np.array(
        [[0, 0], [width - 1, 0], [width - 1, height - 1], [0, height - 1]], dtype="float32"
    )
    matrix = cv2.getPerspectiveTransform(points, destination)
    warped = cv2.warpPerspective(image, matrix, (width, height))
    if warped.shape[0] * warped.shape[1] < image_area * 0.20:
        return None
    return warped


def _deskew(gray: np.ndarray) -> np.ndarray:
    _, binary = cv2.threshold(gray, 0, 255, cv2.THRESH_BINARY_INV + cv2.THRESH_OTSU)
    coords = np.column_stack(np.where(binary > 0)).astype("float32")
    if coords.shape[0] < 100:
        return gray
    angle = cv2.minAreaRect(coords[:, ::-1])[2]
    if angle < -45:
        angle += 90
    if angle > 45:
        angle -= 90
    if abs(angle) < 0.3 or abs(angle) > 15:
        return gray
    height, width = gray.shape[:2]
    matrix = cv2.getRotationMatrix2D((width / 2, height / 2), angle, 1.0)
    return cv2.warpAffine(
        gray, matrix, (width, height), flags=cv2.INTER_CUBIC, borderValue=255
    )


def _enhance(gray: np.ndarray) -> np.ndarray:
    denoised = cv2.fastNlMeansDenoising(gray, None, h=7, templateWindowSize=7, searchWindowSize=21)
    clahe = cv2.createCLAHE(clipLimit=2.0, tileGridSize=(8, 8))
    enhanced = clahe.apply(denoised)
    height, width = enhanced.shape[:2]
    if width < 1200:
        scale = 1200 / width
        enhanced = cv2.resize(
            enhanced,
            (int(width * scale), int(height * scale)),
            interpolation=cv2.INTER_CUBIC,
        )
    return enhanced


def prepare_image(image: np.ndarray) -> tuple[np.ndarray, list[str]]:
    """Вернуть обработанный grayscale и список выполненных шагов."""
    steps: list[str] = []
    working = _resize_max(image)
    if working.shape[1] != image.shape[1]:
        steps.append("resize")
    warped = _warp_perspective(working)
    if warped is not None:
        working = warped
        steps.append("perspective")
    gray = cv2.cvtColor(working, cv2.COLOR_BGR2GRAY)
    deskewed = _deskew(gray)
    if deskewed is not gray:
        steps.append("deskew")
    enhanced = _enhance(deskewed)
    steps.append("denoise")
    steps.append("clahe")
    return enhanced, steps


def dhash(gray: np.ndarray) -> str:
    """dHash 9x8 (64 бита) для дедупа фото; та же функция, что у Tesseract-конвейера."""
    resized = cv2.resize(gray, (9, 8), interpolation=cv2.INTER_AREA)
    bits = 0
    differences = resized[:, 1:] > resized[:, :-1]
    for value in differences.flatten():
        bits = (bits << 1) | int(bool(value))
    return f"{bits:016x}"
