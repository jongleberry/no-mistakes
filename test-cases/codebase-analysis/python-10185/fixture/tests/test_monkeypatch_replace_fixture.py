import pytest


@pytest.fixture
def m(monkeypatch):
    return monkeypatch


def test_price(m):
    m = other
    m.delattr("shop.pricing.price")
