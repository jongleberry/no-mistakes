import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def fixture(self, monkeypatch):
        self.tools = monkeypatch

    def test_price(self):
        self.tools.setattr("shop.pricing.price", 2)
