from backend.config import settings


def test_price():
    assert settings["currency"] == "EUR"
