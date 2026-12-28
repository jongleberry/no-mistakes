import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def mocker(self, mocker):
        self.m = mocker

    def test_price(self):
        self.m.patch("shop.pricing.price")
