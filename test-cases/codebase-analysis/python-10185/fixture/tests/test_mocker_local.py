import pytest


class Base:
    @pytest.fixture(autouse=True)
    def fixture(self, mocker):
        self.tools = mocker


class TestPrice(Base):
    def test_price(self):
        self.tools.patch("shop.pricing.price")
