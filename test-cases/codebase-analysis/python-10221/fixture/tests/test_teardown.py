import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def prepare(self, mocker):
        self.mocker = mocker
        yield
        self.mocker = None

    def test_price(self):
        self.mocker.patch("shop.pricing.price")
