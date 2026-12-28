import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def _setup(self, monkeypatch):
        self.monkeypatch = other

    def test_price(self):
        self.monkeypatch.delattr("shop.pricing.price")
