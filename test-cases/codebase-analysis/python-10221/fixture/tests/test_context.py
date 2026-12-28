import pytest


@pytest.fixture
def m(monkeypatch):
    with monkeypatch.context() as c:
        yield c


def test_price(m):
    m.setattr("shop.pricing.price", 2)
