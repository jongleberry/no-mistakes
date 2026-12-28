import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def _setup(self, mocker):
        self.mocker = mocker

    def test_price(self):
        self.mocker.patch("shop.pricing.price")
