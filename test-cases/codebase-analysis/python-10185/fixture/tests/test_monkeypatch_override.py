import pytest


@pytest.fixture
def monkeypatch():
    return other


def test_price(monkeypatch):
    monkeypatch.delattr("shop.pricing.price")
