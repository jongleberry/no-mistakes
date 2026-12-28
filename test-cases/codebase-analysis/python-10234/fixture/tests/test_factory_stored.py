import pytest


class PriceBase:
    @pytest.fixture(autouse=True)
    def prepare(self, monkeypatch):
        self.mp = monkeypatch


def make_base():
    return PriceBase


Base = make_base()


class TestPrice(Base):
    def test_price(self):
        self.mp.setattr("shop.pricing.price", 2)
