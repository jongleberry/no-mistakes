import shop.pricing
import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def fixture(self, mocker):
        self.tools = mocker

    def test_price(self):
        self.tools.patch.object(shop.pricing, "price")
