import pytest


class Base:
    @pytest.fixture(autouse=True)
    def fixture(self, monkeypatch):
        self.tools = monkeypatch


class TestPrice(Base):
    def test_price(self):
        self.tools.delattr("shop.pricing.price")
