import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def monkeypatch(self, monkeypatch):
        self.m = monkeypatch

    def test_price(self):
        self.m.setattr("shop.pricing.price", 2)
