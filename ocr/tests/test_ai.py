import base64
import hashlib
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

import pytest
from PIL import Image

from finance_ocr import pipeline, recognize_receipt
from finance_ocr.ai import (
    AiOcrError,
    _as_datetime,
    _as_inn,
    _chat_url,
    extract_json_object,
    recognize_receipt_ai,
    request_chat_completion,
)
from finance_ocr.ai import (
    test_ai_connection as check_ai_connection,
)

FIXTURE = Path(__file__).parent / "fixtures" / "receipt.jpg"


class _MockServer:
    def __init__(
        self,
        status: int = 200,
        body: dict[str, Any] | None = None,
        responses: list[tuple[int, dict[str, Any]]] | None = None,
    ) -> None:
        self.responses = responses if responses is not None else [(status, body or {})]
        self.requests: list[dict[str, Any]] = []
        owner = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self) -> None:  # noqa: N802 - stdlib API
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length)
                owner.requests.append(
                    {
                        "path": self.path,
                        "headers": {key.lower(): value for key, value in self.headers.items()},
                        "body": json.loads(raw.decode("utf-8")),
                    }
                )
                index = min(len(owner.requests) - 1, len(owner.responses) - 1)
                response_status, response_body = owner.responses[index]
                payload = json.dumps(response_body).encode("utf-8")
                self.send_response(response_status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            def log_message(self, *args: Any) -> None:
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def __enter__(self) -> "_MockServer":
        self.thread.start()
        return self

    def __exit__(self, *exc: Any) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=5)

    @property
    def base_url(self) -> str:
        return f"http://127.0.0.1:{self.server.server_address[1]}/v1"


def _chat_response(content: str) -> dict[str, Any]:
    return {"choices": [{"message": {"role": "assistant", "content": content}}]}


def _ai_content(**overrides: Any) -> str:
    payload: dict[str, Any] = {
        "merchant": "Магнит",
        "inn": "7700000000",
        "purchased_at": "08.12.2026 20:30",
        "total": 250.0,
        "payment_type": "card",
        "items": [
            {"name": "MILK", "qty": 2, "price": 100.0, "sum": 200.0},
            {"name": "BREAD", "qty": 1, "price": 50.0, "sum": 50.0},
        ],
    }
    payload.update(overrides)
    return json.dumps(payload, ensure_ascii=False)


def test_ai_first_recognizes_and_sends_vision_request() -> None:
    with _MockServer(200, _chat_response(_ai_content())) as server:
        result = json.loads(
            recognize_receipt(
                str(FIXTURE),
                lang="eng",
                currency="RUB",
                ai_enabled=True,
                ai_base_url=server.base_url,
                ai_model="mock-vision",
                ai_api_key="sk-test",
                ai_timeout_secs=30,
            )
        )
        receipt = result["receipt"]
        assert receipt["engine"] == "ai"
        assert receipt["ai_error"] is None
        assert receipt["merchant"] == "Магнит"
        assert receipt["inn"] == "7700000000"
        assert receipt["purchased_at"] == "2026-12-08T20:30:00"
        assert receipt["total"] == 250.0
        assert receipt["payment_type"] == "card"
        assert [item["name_raw"] for item in receipt["items"]] == ["MILK", "BREAD"]
        assert receipt["items"][0]["qty"] == 2.0
        assert receipt["items"][0]["confidence"] == 0.85
        assert receipt["qr"]["fn"] == "9289000100123456"
        assert receipt["overall_confidence"] == 0.85
        assert receipt["image_sha256"] == hashlib.sha256(FIXTURE.read_bytes()).hexdigest()
        assert len(receipt["image_phash"]) == 16
        assert "total_missing" not in receipt["warnings"]
        assert "ai_failed" not in receipt["warnings"]

    assert len(server.requests) == 1
    request = server.requests[0]
    assert request["path"] == "/v1/chat/completions"
    assert request["headers"]["authorization"] == "Bearer sk-test"
    assert request["body"]["model"] == "mock-vision"
    messages = request["body"]["messages"]
    assert messages[0]["role"] == "system"
    image_part = messages[1]["content"][1]
    assert image_part["type"] == "image_url"
    expected = base64.b64encode(FIXTURE.read_bytes()).decode("ascii")
    assert image_part["image_url"]["url"] == f"data:image/jpeg;base64,{expected}"


def test_ai_accepts_fenced_json() -> None:
    content = "Вот результат:\n```json\n" + _ai_content() + "\n```"
    with _MockServer(200, _chat_response(content)) as server:
        result = json.loads(
            recognize_receipt_ai(
                str(FIXTURE),
                base_url=server.base_url,
                model="mock-vision",
                currency="RUB",
            )
        )
    receipt = result["receipt"]
    assert receipt["engine"] == "ai"
    assert receipt["total"] == 250.0
    assert receipt["items"][0]["name_normalized"] == "milk"


def test_ai_http_error_surfaces_status_and_message() -> None:
    body = {"error": {"message": "invalid api key sk-secret-123"}}
    with _MockServer(401, body) as server:
        with pytest.raises(AiOcrError) as caught:
            request_chat_completion(
                base_url=server.base_url,
                model="mock-vision",
                raw_image=FIXTURE.read_bytes(),
                api_key="sk-secret-123",
                timeout=10,
            )
    assert "401" in str(caught.value)
    assert "invalid api key" in str(caught.value)
    assert "sk-secret-123" not in str(caught.value)
    assert "***" in str(caught.value)


def test_ai_invalid_json_raises() -> None:
    with _MockServer(200, _chat_response("это не JSON")) as server:
        with pytest.raises(AiOcrError, match="invalid JSON"):
            recognize_receipt_ai(
                str(FIXTURE),
                base_url=server.base_url,
                model="mock-vision",
            )


def test_extract_json_object_variants() -> None:
    assert extract_json_object('{"total": 1}') == {"total": 1}
    assert extract_json_object('```json\n{"merchant": "X"}\n```') == {"merchant": "X"}
    assert extract_json_object('Пояснение: {"items": []} — готово') == {"items": []}
    with pytest.raises(AiOcrError):
        extract_json_object("no braces here")


def test_ai_date_and_payment_normalization() -> None:
    content = _ai_content(
        purchased_at="2026-12-08T20:30:15+03:00",
        payment_type="наличные",
        items=[{"name": "Хлеб", "sum": "50,50"}],
    )
    with _MockServer(200, _chat_response(content)) as server:
        result = json.loads(
            recognize_receipt_ai(
                str(FIXTURE),
                base_url=server.base_url,
                model="mock-vision",
                currency="RUB",
            )
        )
    receipt = result["receipt"]
    # QR ФНС приоритетнее текста/AI и содержит своё время.
    assert receipt["purchased_at"] == "2026-12-08T20:30:00"
    assert receipt["payment_type"] == "cash"
    assert receipt["items"][0]["qty"] == 1.0
    assert receipt["items"][0]["sum"] == 50.5
    assert _as_datetime("2026-12-08T20:30:15+03:00") == "2026-12-08T20:30:15"
    assert _as_inn("ИНН 7700000000") == "7700000000"
    assert _as_inn("123") is None
    assert _chat_url("http://127.0.0.1:1234/v1/") == "http://127.0.0.1:1234/v1/chat/completions"
    assert (
        _chat_url("https://example.test/v1/chat/completions")
        == "https://example.test/v1/chat/completions"
    )


def test_ai_without_qr_requires_review(tmp_path: Path) -> None:
    image = tmp_path / "no-qr.jpg"
    Image.new("RGB", (400, 300), "white").save(image, format="JPEG")
    with _MockServer(200, _chat_response(_ai_content())) as server:
        result = json.loads(
            recognize_receipt(
                str(image),
                ai_enabled=True,
                ai_base_url=server.base_url,
                ai_model="mock-vision",
                currency="RUB",
            )
        )
    receipt = result["receipt"]
    assert receipt["engine"] == "ai"
    assert receipt["qr"] is None
    assert "ai_total_unverified" in receipt["warnings"]
    assert receipt["overall_confidence"] == 0.55


def test_ai_total_mismatch_with_qr_is_flagged() -> None:
    content = _ai_content(total=999.0)
    with _MockServer(200, _chat_response(content)) as server:
        result = json.loads(
            recognize_receipt(
                str(FIXTURE),
                ai_enabled=True,
                ai_base_url=server.base_url,
                ai_model="mock-vision",
                currency="RUB",
            )
        )
    receipt = result["receipt"]
    assert receipt["total"] == 250.0
    assert "qr_total_mismatch" in receipt["warnings"]
    assert "ai_total_unverified" not in receipt["warnings"]


def test_ai_not_configured_raises() -> None:
    with pytest.raises(AiOcrError, match="not configured"):
        recognize_receipt_ai(str(FIXTURE), base_url="", model="")


def test_test_ai_connection_sends_tiny_vision_request() -> None:
    with _MockServer(200, _chat_response("OK")) as server:
        answer = check_ai_connection(
            base_url=server.base_url,
            model="mock-vision",
            api_key="sk-test",
            timeout=10,
        )
    assert answer == "OK"
    request = server.requests[0]
    assert request["headers"]["authorization"] == "Bearer sk-test"
    assert request["body"]["model"] == "mock-vision"
    image_url = request["body"]["messages"][1]["content"][1]["image_url"]["url"]
    assert image_url.startswith("data:image/png;base64,")


def test_test_ai_connection_not_configured() -> None:
    with pytest.raises(AiOcrError, match="not configured"):
        check_ai_connection(base_url="", model="")


def test_ai_retries_transient_server_errors() -> None:
    responses = [
        (503, {"error": {"message": "busy"}}),
        (503, {"error": {"message": "busy"}}),
        (200, _chat_response("OK")),
    ]
    with _MockServer(responses=responses) as server:
        answer = check_ai_connection(
            base_url=server.base_url,
            model="mock-vision",
            timeout=10,
        )
        assert answer == "OK"
        assert len(server.requests) == 3


def test_pipeline_ai_fallback_dispatches_with_error(monkeypatch: pytest.MonkeyPatch) -> None:
    captured: dict[str, Any] = {}

    def fake_ai(*args: Any, **kwargs: Any) -> str:
        raise AiOcrError("network down")

    def fake_tesseract(path: Path, image_sha256: str, **kwargs: Any) -> str:
        captured["ai_error"] = kwargs.get("ai_error")
        return json.dumps({"schema_version": 1, "receipt": {"engine": "tesseract"}})

    monkeypatch.setattr(pipeline.ai, "recognize_receipt_ai", fake_ai)
    monkeypatch.setattr(pipeline, "_recognize_tesseract", fake_tesseract)
    result = json.loads(
        recognize_receipt(
            str(FIXTURE),
            ai_enabled=True,
            ai_base_url="http://127.0.0.1:1/v1",
            ai_model="mock-vision",
        )
    )
    assert captured["ai_error"] == "network down"
    assert result["receipt"]["engine"] == "tesseract"


def test_pipeline_ai_failure_falls_back_to_real_tesseract() -> None:
    result = json.loads(
        recognize_receipt(
            str(FIXTURE),
            lang="eng",
            ai_enabled=True,
            ai_base_url="http://127.0.0.1:1/v1",
            ai_model="mock-vision",
            ai_timeout_secs=2,
        )
    )
    receipt = result["receipt"]
    assert receipt["engine"] == "tesseract"
    assert receipt["ai_error"]
    assert "ai_failed" in receipt["warnings"]
    assert receipt["total"] == 250.0
    assert receipt["qr"]["fn"] == "9289000100123456"
