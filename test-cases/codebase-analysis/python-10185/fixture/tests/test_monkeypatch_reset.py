import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def _setup(self, monkeypatch):
        self.monkeypatch = monkeypatch

    def test_price(self):
        self.monkeypatch = other
        self.monkeypatch.delattr("shop.pricing.price")
