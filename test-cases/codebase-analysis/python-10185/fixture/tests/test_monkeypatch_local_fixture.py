import pytest


@pytest.fixture
def m(monkeypatch):
    return monkeypatch


def test_price(m):
    m.setattr("shop.pricing.price", 2)
