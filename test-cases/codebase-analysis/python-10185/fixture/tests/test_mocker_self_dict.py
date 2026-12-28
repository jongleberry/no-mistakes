import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def fixture(self, mocker):
        self.tools = mocker

    def test_price(self):
        self.tools.patch.dict("shop.pricing.settings", {})
